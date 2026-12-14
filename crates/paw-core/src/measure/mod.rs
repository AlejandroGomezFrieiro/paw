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
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::cell::RefCell;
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

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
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

/// What the worker thread hands back: the engine, to be dropped on the main
/// thread after its controllers, and the measurements.
type Outcome = Result<(Option<(Engine, EngineHandle)>, Analysis, Vec<PartPeak>)>;

struct Job {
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
        let (engine, analysis, parts) = match outcome {
            Ok(done) => done,
            Err(err) => {
                drop(live);
                return Err(err);
            }
        };
        // As in a render: controllers first, then the devices.
        drop(live);
        drop(engine);
        let mut value = serde_json::to_value(&analysis)?;
        value["parts"] = serde_json::to_value(&parts)?;
        value["elapsed"] = json!(elapsed);
        value["floor"] = json!(FLOOR_DB);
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
        let total = data.frames().max(1) as f64;
        let mut analyzer = Analyzer::new(data.sample_rate as f64);
        let [left, right] = &data.channels;
        let mut at = 0;
        for (l, r) in left.chunks(1 << 16).zip(right.chunks(1 << 16)) {
            if done.cancelled() {
                bail!("cancelled");
            }
            analyzer.push(l, r);
            at += l.len();
            done.set(at as f64 / total);
        }
        Ok((None, analyzer.finish(), Vec::new()))
    })?;
    Ok(Job { progress, work, waits: None, started, context: json!({ "file": path }) })
}

/// Start to measure the project, or a part's share of it: its span plays
/// on a thread of its own, as a render does, and the turn of the session
/// serves what the thread asks.
#[expect(clippy::disallowed_methods, reason = "the seconds that a measure took are a measure of work")]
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
    let started = Instant::now();
    let Offline { mut engine, mut handle, span, waits, slots, start, tempo } = session.borrow_mut().offline(&render)?;
    let progress = span.progress.clone();
    let token = running.enter();
    let work = session.borrow().jobs().beside(Woken::MEASURES, "measure", move || -> Outcome {
        let _token = token;
        span.start_playing(&mut engine, &mut handle)?;
        let (analysis, parts) = measure_span(&mut engine, &handle, &span, &slots)?;
        Ok((Some((engine, handle)), analysis, parts))
    })?;
    waits.borrow_mut().set_end(work.end_wait());
    let context = json!({
        "start": start, "tempo": tempo, "end": render.end, "tail": render.tail,
        "part": solo, "edits": session.borrow().doc.changes(),
    });
    Ok(Job { progress, work, waits: Some(waits), started, context })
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
            let (l, r) = handle.shared.meter(*slot);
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

/// Add the `measure*` functions to the `paw.api` table.
pub(crate) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    let jobs: Rc<RefCell<HashMap<u64, Job>>> = Rc::default();
    let next = Rc::new(std::cell::Cell::new(0u64));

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
            let job = start(&sh, opts).lua()?;
            let id = next.get() + 1;
            next.set(id);
            js.borrow_mut().insert(id, job);
            Ok(id)
        }))?,
    )?;

    let (sh, js) = (shared.clone(), jobs.clone());
    // @return types.MeasureStatus
    api.set(
        "measure_poll",
        lua.create_function(guarded!("measure_poll", move |lua, id: u64| {
            let finished = match js.borrow().get(&id) {
                None => return Err(mlua::Error::runtime(format!("no measurement {id}"))),
                Some(job) => job.work.is_done(),
            };
            if !finished {
                let jobs = js.borrow();
                let job = &jobs[&id];
                let status = json!({
                    "done": false,
                    "progress": job.progress.get(),
                    "elapsed": job.started.elapsed().as_secs_f64(),
                });
                return to_lua(lua, &status);
            }
            let job = js.borrow_mut().remove(&id).expect("present");
            let status = match job.join(&sh.session) {
                Ok(result) => json!({ "done": true, "progress": 1.0, "result": result }),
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
            js.borrow_mut().remove(&id);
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

    use super::*;
    use crate::doorbell::Waiter;
    use crate::jobs::Mode;
    use crate::session::fake_plugin::setup_with;

    /// The looks of the main thread that the thread of the fake plugin
    /// works for before its sound is there.
    const LOOKS: u32 = 40;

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

    #[test]
    fn a_measurement_waits_for_the_threads_of_its_plugins_and_measures_what_a_render_of_the_span_writes() {
        let mut s = setup_with("slow");
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mix.wav");
        s.values.work.store(LOOKS, Ordering::Relaxed);
        let render = RenderOpts { end: Some(1.0), tail: 0.0, bits: 32, ..RenderOpts::default() };
        s.session.render_start(&path, &render).unwrap();
        turn_until(&mut s.session, &waiter, |session| !session.rendering());
        let data = AudioData::load(&path).unwrap();
        let mut analyzer = Analyzer::new(f64::from(data.sample_rate));
        analyzer.push(&data.channels[0], &data.channels[1]);
        let Value::Object(rendered) = serde_json::to_value(analyzer.finish()).unwrap() else { panic!("an analysis is an object") };

        s.values.work.store(LOOKS, Ordering::Relaxed);
        let session = RefCell::new(s.session);
        let opts = MeasureOpts { end: Some(1.0), tail: Some(0.0), ..MeasureOpts::default() };
        let job = start_project(&session, &Running::default(), &opts).unwrap();
        turn_until(&mut session.borrow_mut(), &waiter, |_| job.work.is_done());
        let measured = job.join(&session).unwrap();

        assert!(rendered["sample_peak"].as_f64().unwrap() > -20.0, "the sound of the plugin is in the file: {}", rendered["sample_peak"]);
        for (key, value) in &rendered {
            assert_eq!(&measured[key], value, "the {key} of the measurement and of the rendered file");
        }
        assert!(session.borrow().doc.warnings.is_empty(), "{:?}", session.borrow().doc.warnings);
    }
}
