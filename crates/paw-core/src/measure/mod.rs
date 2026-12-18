//! Measuring the mix: `paw.api.measure*`.
//!
//! The project (or a stretch of it, or one part's share of it) is rendered by
//! a private engine in a job of the session and measured as it is rendered, so the
//! interface keeps running; an audio file is decoded and measured the same
//! way, by the analyzer of the `paw-measure` crate, which `paw-mcp` shares.
//! What comes back is plain data: see [`paw_measure::Analysis`] and the
//! per-part peaks added here.
//!
//!   measure_start(opts) -> id      start measuring
//!   measure_poll(id) -> status     { done, progress, elapsed, result | error }
//!   measure_cancel(id)
//!   measure(opts) -> result        the same, waiting for the answer
//!
//! Options: `start`, `end` (beats), `tail` (seconds, default 1), `sample_rate`,
//! `part` (measure only this part's contribution), `file` (measure an audio
//! file instead of the project).
//!
//!   measure_onsets(opts) -> id     start to find the onsets of a file or clip
//!   measure_tempo(opts) -> id      start to find its onsets and tempo
//!
//! `measure_poll` and `measure_cancel` take their ids too (see [`rhythm`]).
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use paw_engine::{AudioData, Engine, EngineHandle, MAX_BLOCK, PartSlot};
use mlua::{Lua, Table, Value as LuaValue};
use paw_measure::{Analysis, Analyzer, FLOOR_DB};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::{LuaResult, Shared, from_lua, guarded, to_lua};
use crate::doorbell::Woken;
use crate::jobs::Handle;
use crate::model::Id;
use crate::session::offline::Offline;
use crate::session::render::{Progress, Span, Waits, Work};
use crate::session::{RenderOpts, Session};

mod rhythm;

use rhythm::{Find, Request, RhythmOpts};

/// What `paw.api.measure` takes: `start` and `end` in beats, `tail` in
/// seconds. `part` measures the share of that part, and `file` a sound file
/// in place of the project.
#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "MeasureOptions")]
struct MeasureOpts {
    start: f64,
    end: Option<f64>,
    tail: Option<f64>,
    sample_rate: Option<u32>,
    part: Option<Id>,
    file: Option<PathBuf>,
}

/// Peak of one part's output, after its fader, from the engine's meters.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PartPeak {
    pub id: Id,
    /// dBFS, and where, in seconds from the start of the render: the end of
    /// the block of the span (about 11 ms at 48 kHz) it happened in.
    pub peak: f64,
    pub peak_at: f64,
    /// Where the part first went over full scale, if it did.
    pub over_at: Option<f64>,
}

/// A measurement of the mix or of a file's loudness: the engine, to be
/// dropped on the main thread after its controllers, and the measurements.
struct Mixed {
    engine: Option<(Engine, EngineHandle)>,
    analysis: Analysis,
    parts: Vec<PartPeak>,
}

/// What the worker thread hands back.
enum Made {
    Mix(Box<Mixed>),
    /// The onsets, and the tempo when it was asked for, as plain data.
    Rhythm(Value),
}

type Outcome = Result<Made>;

/// What a job measures, and so the field of `measure_poll` that gives its result.
#[derive(Clone, Copy)]
enum Kind {
    Mix,
    Rhythm(Find),
}

impl Kind {
    fn field(self) -> &'static str {
        match self {
            Kind::Mix => "result",
            Kind::Rhythm(Find::Onsets) => "onsets",
            Kind::Rhythm(Find::Tempo) => "tempo",
        }
    }
}

struct Job {
    kind: Kind,
    /// The fraction done, and the cancel of the thread.
    progress: Arc<Progress>,
    work: Handle<Outcome>,
    /// For a project: the main side of its span, which holds its devices
    /// and answers what its thread asks.
    waits: Option<Rc<RefCell<Waits>>>,
    started: Instant,
    /// Set for a project render.
    context: Value,
}

impl Job {
    /// Wait for the work and turn what it made into plain data. While the
    /// thread of a project's span runs, this serves what it asks.
    fn join(mut self, session: &RefCell<Session>) -> Result<Value> {
        if let Some(waits) = &self.waits {
            let late = waits.borrow_mut().run_out();
            session.borrow_mut().warn_late(&late, Work::Measure);
        }
        let outcome = self
            .work
            .wait()
            .context("the measurement was taken before")?
            .map_err(|_| anyhow!("the measuring thread panicked"))?;
        let elapsed = self.started.elapsed().as_secs_f64();
        let live = self.waits.take().and_then(|waits| waits.borrow_mut().take_live());
        // As in a render: controllers first, then the devices.
        drop(live);
        let mut value = match outcome? {
            Made::Mix(mix) => {
                let Mixed { engine, analysis, parts } = *mix;
                drop(engine);
                let mut value = serde_json::to_value(&analysis)?;
                value["parts"] = serde_json::to_value(&parts)?;
                value["floor"] = json!(FLOOR_DB);
                value
            }
            Made::Rhythm(value) => value,
        };
        value["elapsed"] = json!(elapsed);
        if let (Value::Object(out), Value::Object(context)) = (&mut value, &self.context) {
            out.extend(context.clone());
        }
        Ok(value)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.progress.cancel();
        let _ = self.work.wait();
        drop(self.waits.take());
    }
}

/// The measurements whose job did not end: `paw.api.pending()` counts
/// them, so that a wait of the tests waits for them.
#[derive(Clone, Default)]
pub(crate) struct Running(Arc<AtomicUsize>);

impl Running {
    pub(crate) fn count(&self) -> usize {
        self.0.load(Relaxed)
    }

    /// Count one more until the token that it gives is dropped, at the end
    /// of the job (also when it fails). The job rings after it.
    fn enter(&self) -> RunningToken {
        self.0.fetch_add(1, Relaxed);
        RunningToken(self.clone())
    }
}

struct RunningToken(Running);

impl Drop for RunningToken {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Relaxed);
    }
}

#[expect(clippy::disallowed_methods, reason = "the seconds that a measure took are a measure of work")]
fn start(shared: &Shared, opts: MeasureOpts) -> Result<Job> {
    let Some(path) = opts.file else {
        return start_project(&shared.session, &shared.measures, &opts);
    };
    if opts.part.is_some() {
        bail!("`file` and `part` cannot be measured together");
    }
    let progress = Arc::new(Progress::default());
    let (done, file) = (progress.clone(), path.clone());
    let token = shared.measures.enter();
    let started = Instant::now();
    let work = shared.session.borrow().jobs().submit(Woken::MEASURES, "measure", move || -> Outcome {
        let _token = token;
        let data = AudioData::load(&file)?;
        let mut analyzer = Analyzer::new(data.sample_rate as f64);
        let [left, right] = &data.channels;
        in_pieces(left, right, &done, |l, r| analyzer.push(l, r))?;
        Ok(Made::Mix(Box::new(Mixed { engine: None, analysis: analyzer.finish(), parts: Vec::new() })))
    })?;
    Ok(Job { kind: Kind::Mix, progress, work, waits: None, started, context: json!({ "file": path }) })
}

/// Give a decoded sound to `push` in pieces, and set the fraction done
/// after each piece, until the end or a cancel of `progress`.
fn in_pieces(left: &[f32], right: &[f32], progress: &Progress, mut push: impl FnMut(&[f32], &[f32])) -> Result<()> {
    const PIECE: usize = 1 << 16;
    let total = left.len().max(1) as f64;
    let mut at = 0;
    for (l, r) in left.chunks(PIECE).zip(right.chunks(PIECE)) {
        if progress.cancelled() {
            bail!("cancelled");
        }
        push(l, r);
        at += l.len();
        progress.set(at as f64 / total);
    }
    Ok(())
}

/// Start to find the onsets, and the tempo for [`Find::Tempo`], of a file
/// or of an audio clip's file.
#[expect(clippy::disallowed_methods, reason = "the seconds that a measure took are a measure of work")]
fn start_rhythm(shared: &Shared, find: Find, opts: RhythmOpts) -> Result<Job> {
    let request = Request::new(&shared.session, find, opts)?;
    let context = request.context();
    let progress = Arc::new(Progress::default());
    let done = progress.clone();
    let token = shared.measures.enter();
    let started = Instant::now();
    let work = shared.session.borrow().jobs().submit(Woken::MEASURES, "measure", move || -> Outcome {
        let _token = token;
        Ok(Made::Rhythm(request.run(&done)?))
    })?;
    Ok(Job { kind: Kind::Rhythm(find), progress, work, waits: None, started, context })
}

/// Start to measure the project, or a part's share of it.
fn start_project(session: &RefCell<Session>, running: &Running, opts: &MeasureOpts) -> Result<Job> {
    let master = session.borrow().doc.project.master.id();
    let solo = opts.part.filter(|id| *id != master);
    let render = RenderOpts {
        start: opts.start,
        end: opts.end,
        tail: opts.tail.unwrap_or(1.0),
        sample_rate: opts.sample_rate,
        bits: 32,
        parts: solo.into_iter().collect(),
        ..RenderOpts::default()
    };
    start_span(session, running, &render, solo)
}

/// Start to measure the span of the project that `render` gives: it plays
/// on a thread of its own, as a render does, and the turn of the session
/// serves what the thread asks.
#[expect(clippy::disallowed_methods, reason = "the seconds that a measure took are a measure of work")]
fn start_span(session: &RefCell<Session>, running: &Running, render: &RenderOpts, solo: Option<Id>) -> Result<Job> {
    let started = Instant::now();
    let Offline { mut engine, mut handle, span, waits, slots, start, tempo } = session.borrow_mut().offline(render)?;
    let progress = span.progress.clone();
    let token = running.enter();
    let work = session.borrow().jobs().beside(Woken::MEASURES, "measure", move || -> Outcome {
        let _token = token;
        span.start_playing(&mut engine, &mut handle)?;
        let (analysis, parts) = measure_span(&mut engine, &handle, &span, &slots)?;
        Ok(Made::Mix(Box::new(Mixed { engine: Some((engine, handle)), analysis, parts })))
    })?;
    waits.borrow_mut().set_end(work.end_wait());
    let context = json!({
        "start": start, "tempo": tempo, "end": render.end, "tail": render.tail,
        "part": solo, "edits": session.borrow().doc.changes(),
    });
    Ok(Job { kind: Kind::Mix, progress, work, waits: Some(waits), started, context })
}

/// Play a span through on its thread, and measure what comes out: the
/// analysis of the mix, and the peak of each part of `slots`. The analysis
/// runs beside the span on a thread of its own, a few pieces behind it.
fn measure_span(
    engine: &mut Engine,
    handle: &EngineHandle,
    span: &Span,
    slots: &[(Id, PartSlot)],
) -> Result<(Analysis, Vec<PartPeak>)> {
    const PIECE: usize = 32 * MAX_BLOCK;
    let rate = f64::from(span.sample_rate);
    let (tx, rx) = std::sync::mpsc::sync_channel::<(Vec<f32>, Vec<f32>)>(4);
    let analysis = std::thread::Builder::new()
        .name("measure-analysis".into())
        .spawn(move || {
            let mut analyzer = Analyzer::new(rate);
            for (l, r) in rx {
                analyzer.push(&l, &r);
            }
            analyzer.finish()
        })?;
    let mut peaks: Vec<(f32, usize, Option<usize>)> = vec![(0.0, 0, None); slots.len()];
    let mut piece = (Vec::with_capacity(PIECE), Vec::with_capacity(PIECE));
    let mut at = 0;
    let played = span.play(engine, false, (0.0, 1.0), &mut |left, right| {
        piece.0.extend_from_slice(left);
        piece.1.extend_from_slice(right);
        if piece.0.len() >= PIECE {
            let full = std::mem::replace(&mut piece, (Vec::with_capacity(PIECE), Vec::with_capacity(PIECE)));
            // The receiver only goes away if it panicked; join reports that.
            let _ = tx.send(full);
        }
        at += left.len();
        // Each meter reading is this block's peak or the falling hold of
        // an earlier, higher one: the largest reading is the part's peak,
        // in its own block. A block is placed by its end, so that an over
        // just after a bar line is not put in the bar before.
        for ((_, slot), peak) in slots.iter().zip(peaks.iter_mut()) {
            let (l, r) = handle.shared.peak(*slot);
            let level = l.max(r);
            if level > peak.0 {
                peak.0 = level;
                peak.1 = at;
            }
            if level > 1.0 && peak.2.is_none() {
                peak.2 = Some(at);
            }
        }
        Ok(())
    });
    let _ = tx.send(piece);
    drop(tx);
    let analysis = analysis.join().map_err(|_| anyhow!("the analysis thread panicked"))?;
    played?;
    let parts = slots
        .iter()
        .zip(peaks)
        .map(|((id, _), (peak, peak_at, over))| PartPeak {
            id: *id,
            peak: analysis_db(peak),
            peak_at: peak_at as f64 / rate,
            over_at: over.map(|f| f as f64 / rate),
        })
        .collect();
    Ok((analysis, parts))
}

fn analysis_db(level: f32) -> f64 {
    if level > 0.0 {
        (20.0 * (level as f64).log10()).max(FLOOR_DB)
    } else {
        FLOOR_DB
    }
}

/// The measurements that `measure_poll` has not given back yet, by id.
#[derive(Default)]
struct Jobs {
    running: RefCell<HashMap<u64, Job>>,
    next: Cell<u64>,
}

impl Jobs {
    fn add(&self, job: Job) -> u64 {
        let id = self.next.get() + 1;
        self.next.set(id);
        self.running.borrow_mut().insert(id, job);
        id
    }
}

/// The options of a rhythm measurement, or the error of a missing table.
fn rhythm_opts(lua: &Lua, opts: LuaValue) -> mlua::Result<RhythmOpts> {
    if opts.is_nil() {
        return Err(mlua::Error::runtime("give the `file` or the `clip` to measure"));
    }
    from_lua(lua, opts)
}

/// Add the `measure*` functions to the `paw.api` table.
/// The records that the doc lines of this area name (`types.MeasureOptions`).
pub(crate) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<MeasureOpts>();
    generator.subschema_for::<RhythmOpts>();
}

pub(crate) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    let jobs: Rc<Jobs> = Rc::default();

    let (sh, js) = (shared.clone(), jobs.clone());
    // @param opts? types.MeasureOptions
    // @return integer
    api.set(
        "measure_start",
        lua.create_function(guarded!("measure_start", move |lua, opts: LuaValue| {
            let opts: MeasureOpts = if opts.is_nil() {
                MeasureOpts::default()
            } else {
                from_lua(lua, opts)?
            };
            Ok(js.add(start(&sh, opts).lua()?))
        }))?,
    )?;

    let (sh, js) = (shared.clone(), jobs.clone());
    // Start to find the onsets of a sound file or of an audio clip's file
    // (`file` or `clip`), in a job: a key never waits for it. Gives the id
    // for `measure_poll`, whose `onsets` field holds the result, and for
    // `measure_cancel`. `from` and `to` limit the measurement to a stretch
    // of the file, in seconds. `sensitivity` goes from 0 (only the
    // strongest hits) to 1 (hits down to 60 dB below the strongest), and
    // is 0.5 when not given.
    // Each onset has a `strength` from 0 to 1, and a `foot`, in seconds of
    // the file: where its sound starts to rise, in the 250 ms before it and
    // after the onset before it. The onsets at a sensitivity
    // `s` are the onsets at sensitivity 1 with a strength of at least
    // `10 ^ (-3 * s)`, so a script that changes the sensitivity can measure
    // once with sensitivity 1 and keep the strong enough onsets.
    // @param opts types.RhythmOptions
    // @return integer
    api.set(
        "measure_onsets",
        lua.create_function(guarded!("measure_onsets", move |lua, opts: LuaValue| {
            let opts = rhythm_opts(lua, opts)?;
            Ok(js.add(start_rhythm(&sh, Find::Onsets, opts).lua()?))
        }))?,
    )?;

    let (sh, js) = (shared.clone(), jobs.clone());
    // Start to find the tempo of a sound file or of an audio clip's file,
    // from its onsets, in a job as `measure_onsets` does. It takes the
    // options of `measure_onsets`, and `min_bpm` and `max_bpm` (60 and 200
    // when not given): the tempo is in that range. `measure_poll` gives
    // the result in its `tempo` field.
    // @param opts types.RhythmOptions
    // @return integer
    api.set(
        "measure_tempo",
        lua.create_function(guarded!("measure_tempo", move |lua, opts: LuaValue| {
            let opts = rhythm_opts(lua, opts)?;
            Ok(js.add(start_rhythm(&sh, Find::Tempo, opts).lua()?))
        }))?,
    )?;

    let (sh, js) = (shared.clone(), jobs.clone());
    // @return types.MeasureStatus
    api.set(
        "measure_poll",
        lua.create_function(guarded!("measure_poll", move |lua, id: u64| {
            let finished = match js.running.borrow().get(&id) {
                None => return Err(mlua::Error::runtime(format!("no measurement {id}"))),
                Some(job) => job.work.is_done(),
            };
            if !finished {
                let running = js.running.borrow();
                let job = &running[&id];
                let status = json!({
                    "done": false,
                    "progress": job.progress.get(),
                    "elapsed": job.started.elapsed().as_secs_f64(),
                });
                return to_lua(lua, &status);
            }
            let job = js.running.borrow_mut().remove(&id).expect("present");
            let field = job.kind.field();
            let status = match job.join(&sh.session) {
                Ok(result) => json!({ "done": true, "progress": 1.0, field: result }),
                Err(err) => json!({ "done": true, "error": format!("{err:#}") }),
            };
            to_lua(lua, &status)
        }))?,
    )?;

    let js = jobs;
    // @return nil
    api.set(
        "measure_cancel",
        lua.create_function(guarded!("measure_cancel", move |_, id: u64| {
            // Dropping the job stops the thread and waits for it.
            js.running.borrow_mut().remove(&id);
            Ok(())
        }))?,
    )?;

    let sh = shared.clone();
    // @param opts? types.MeasureOptions
    // @return types.Measurement
    api.set(
        "measure",
        lua.create_function(guarded!("measure", move |lua, opts: LuaValue| {
            let opts: MeasureOpts = if opts.is_nil() {
                MeasureOpts::default()
            } else {
                from_lua(lua, opts)?
            };
            let _outside = crate::watchdog::outside();
            let result = start(&sh, opts).and_then(|job| job.join(&sh.session)).lua()?;
            to_lua(lua, &result)
        }))?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as BASE64;
    use serde_json::Map;

    use super::*;
    use crate::doorbell::Waiter;
    use crate::jobs::Mode;
    use crate::model::LaneState;
    use crate::session::fake_plugin::{Setup, setup_with};
    use crate::session::{LaneKind, LaneOpts};

    /// The looks of the main thread that the thread of the fake plugin
    /// works for before its sound is there.
    const LOOKS: u8 = 40;

    /// One beat of the project, as a 32-bit file holds it.
    fn one_beat() -> RenderOpts {
        RenderOpts { end: Some(1.0), tail: 0.0, bits: 32, ..RenderOpts::default() }
    }

    /// A session with the fake plugin `kind`, whose jobs run on threads
    /// and ring the doorbell of the waiter.
    fn threads(kind: &str) -> (Setup, Waiter) {
        let mut s = setup_with(kind);
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        (s, waiter)
    }

    /// Turn the session as its loop does until `done`: the turn takes in
    /// what the threads of the spans did, and the loop sleeps until a ring
    /// when no plugin gets ready, else looks again on the next tick.
    fn turn_until(session: &mut Session, waiter: &Waiter, done: impl Fn(&Session) -> bool) {
        loop {
            session.render_poll();
            session.spans_poll();
            if done(session) {
                return;
            }
            if session.render_agenda().tick.is_none() && session.spans_agenda().tick.is_none() {
                waiter.wait(None).unwrap();
                waiter.doorbell().take();
            }
        }
    }

    /// Render the span of `opts` to a file, and analyze the file.
    fn rendered(s: &mut Setup, waiter: &Waiter, opts: &RenderOpts) -> Map<String, Value> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mix.wav");
        s.session.render_start(&path, opts).unwrap();
        turn_until(&mut s.session, waiter, |session| !session.rendering());
        let data = AudioData::load(&path).unwrap();
        let mut analyzer = Analyzer::new(f64::from(data.sample_rate));
        analyzer.push(&data.channels[0], &data.channels[1]);
        let Value::Object(analysis) = serde_json::to_value(analyzer.finish()).unwrap() else { panic!("an analysis is an object") };
        analysis
    }

    /// Measure the span of `opts`, with the turns of the loop.
    fn measured(session: &RefCell<Session>, waiter: &Waiter, opts: &RenderOpts) -> Value {
        let job = start_span(session, &Running::default(), opts, None).unwrap();
        turn_until(&mut session.borrow_mut(), waiter, |_| job.work.is_done());
        job.join(session).unwrap()
    }

    fn assert_same(measured: &Value, rendered: &Map<String, Value>) {
        for (key, value) in rendered {
            assert_eq!(&measured[key], value, "the {key} of the measurement and of the rendered file");
        }
    }

    #[test]
    fn a_measurement_waits_for_the_threads_of_its_plugins_and_measures_what_a_render_of_the_span_writes() {
        let (mut s, waiter) = threads("slow");
        s.values.work.store(LOOKS.into(), Ordering::Relaxed);
        let rendered = rendered(&mut s, &waiter, &one_beat());
        s.values.work.store(LOOKS.into(), Ordering::Relaxed);
        let session = RefCell::new(s.session);
        let measured = measured(&session, &waiter, &one_beat());

        assert!(rendered["sample_peak"].as_f64().unwrap() > -20.0, "the sound of the plugin is in the file: {}", rendered["sample_peak"]);
        assert_same(&measured, &rendered);
        assert!(session.borrow().doc.warnings.is_empty(), "{:?}", session.borrow().doc.warnings);
    }

    #[test]
    fn a_measurement_stops_at_a_state_of_a_lane_until_the_plugin_is_ready_as_a_render_does() {
        let (mut s, waiter) = threads("slow");
        let state = |name: &str, looks: u8, quieter: u8| LaneState {
            name: name.into(),
            state: Some(BASE64.encode([looks, quieter])),
            ..LaneState::default()
        };
        let lane = LaneOpts {
            target: Some(LaneKind::State),
            device: Some(s.id),
            points: vec![(0.0, 0.0), (0.5, 1.0)],
            states: vec![state("ready", 0, 0), state("quiet model", LOOKS, 50)],
            ..LaneOpts::default()
        };
        s.session.lane_add(s.part, lane).unwrap();
        s.session.flush();
        s.session.checkpoint();
        let rendered = rendered(&mut s, &waiter, &one_beat());
        let session = RefCell::new(s.session);
        let measured = measured(&session, &waiter, &one_beat());

        let (sound_end, seconds) = (rendered["sound_end"].as_f64().unwrap(), rendered["seconds"].as_f64().unwrap());
        assert!(sound_end > 0.75 * seconds, "the sound goes on after the stop at the half: it ends at {sound_end} of {seconds} s");
        let peaks = rendered["series"]["sample_peak"].as_array().unwrap();
        let (first, last) = (peaks[0].as_f64().unwrap(), peaks[peaks.len() - 1].as_f64().unwrap());
        assert!(last < first - 3.0, "the quiet model plays after the stop: {first} dB, then {last} dB");
        assert_same(&measured, &rendered);
    }

    /// Each look of a stepped turn waits for a frame tick, so the plugin
    /// works for few looks here.
    #[test]
    fn on_the_manual_clock_the_turn_after_the_start_ends_the_measurement_with_what_a_render_writes() {
        let (mut s, waiter) = threads("slow");
        s.values.work.store(LOOKS.into(), Ordering::Relaxed);
        let rendered = rendered(&mut s, &waiter, &one_beat());
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Stepped);
        s.values.work.store(3, Ordering::Relaxed);
        let session = RefCell::new(s.session);
        let job = start_span(&session, &Running::default(), &one_beat(), None).unwrap();
        session.borrow_mut().spans_poll();

        assert!(job.work.is_done(), "the turn after the start waits for the end of the measurement");
        assert_same(&job.join(&session).unwrap(), &rendered);
    }

    #[test]
    fn a_plugin_that_still_works_after_the_settle_time_is_named_and_the_measurement_goes_on() {
        let (s, waiter) = threads("late");
        s.values.busy.store(true, Ordering::Relaxed);
        let session = RefCell::new(s.session);
        let opts = RenderOpts { settle: 0.0, ..one_beat() };
        measured(&session, &waiter, &opts);

        assert_eq!(session.borrow().doc.warnings, ["Late was still busy when the measurement went on"]);
    }

    #[test]
    fn a_cancel_while_the_measurement_waits_for_its_plugins_ends_its_thread() {
        let (s, waiter) = threads("late");
        s.values.busy.store(true, Ordering::Relaxed);
        let session = RefCell::new(s.session);
        let running = Running::default();
        let opts = RenderOpts { settle: 600.0, ..one_beat() };
        let job = start_span(&session, &running, &opts, None).unwrap();
        while !session.borrow_mut().spans_poll() {
            waiter.wait(None).unwrap();
            waiter.doorbell().take();
        }
        assert!(session.borrow().spans_agenda().tick.is_some(), "the plugin works: the span waits");

        drop(job);
        assert_eq!(running.count(), 0, "the thread of the measurement ended");
        assert!(session.borrow().spans_agenda().tick.is_none(), "the session forgets the span");
    }
}
