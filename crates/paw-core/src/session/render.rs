//! Rendering the project to a file.
//!
//! A render takes a snapshot of the project and builds a private engine from
//! it on the main thread (plugins included), then hands that engine to a
//! thread of its own, which plays it as fast as it can and encodes what comes
//! out. The session goes on meanwhile: edits made during a render change the
//! project, not the render. The file is written under a temporary name in the
//! same directory and renamed when it is complete, so that a cancelled or
//! failed render leaves nothing under the name asked for.
//!
//! Normalizing (to a peak level or a loudness) needs the whole song before
//! the first sample can be written: the engine's output goes to a raw
//! temporary file first, is measured, and is then encoded from there with
//! the gain applied, which gives the same samples as playing the song twice.

#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use crate::events::{KernelEvent as E, Nothing, RenderEnd};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::clock::Agenda;
use crate::doorbell::Woken;
use crate::jobs::Mode;

use anyhow::{Context, Result, anyhow, bail};
use paw_engine::device::DeviceFormat;
use paw_engine::{Engine, Msg};
use serde::Deserialize;
use serde_json::{Value, json};

use super::encode::{self, Quality};
use super::file_marks::FileMarks;
use super::tags::Tags;
use super::statelanes::{self, Stop};
use super::Session;
use super::engine::check_sample_rate;
use super::freezing::Target;
use crate::bake::scheduler::{Made, Task};
use crate::model::freeze::{Fader, Subprojects};
use crate::model::nest::Place;
use crate::model::{DeviceInst, Id, Project};
use crate::sync::{LiveDevices, Mapper, Mirror, SyncTarget};

mod controllers;
mod format;
mod job;
mod levels;
mod needs;
mod repeat;
mod returns;
pub(super) mod scope;
mod score;
mod span;
mod thread;
mod unheard;
mod words;

pub(crate) use format::{Format, RenderFormat, format_of, formats};
pub(crate) use returns::Returns;
pub(super) use job::Job;
pub(crate) use needs::{Failed, Kind, Load, Look, Missing, Need, Preparation, Refusal, State};
pub(crate) use repeat::Repeats;
use repeat::{Played, SpanKey};
pub(crate) use span::{PartPeak, Progress, Ready, Span, Spans, Waits};
use needs::PreparationStart;
use scope::Scope;
use job::{Ended, JobStart, Owner, Polled};
use span::{SpanPart, SpanParts};
use thread::{Encode, Plan, run};
use words::Makes;

/// Seconds a render goes on after its end at most: ten minutes is more
/// than any reverb or delay rings for.
const MAX_TAIL: f64 = 600.0;

/// What `paw.api.render` and `render_start` take: `start` and `end` in
/// beats, `tail` and `settle` in seconds.
#[derive(Clone, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "RenderOptions")]
pub(crate) struct RenderOpts {
    pub start: f64,
    /// Beat to stop at. Defaults to the end of the last clip.
    pub end: Option<f64>,
    /// Extra seconds after `end`, for release and delay tails.
    pub tail: f64,
    pub sample_rate: Option<u32>,
    /// 16 or 24 for integer PCM, 32 for float.
    pub bits: u16,
    /// Only these parts, heard at `tap`: a stem. All when empty.
    pub parts: Vec<Id>,
    /// This part and what feeds it, before its fader, and nothing else:
    /// what freezing it plays (see [`crate::model::freeze::alone`]).
    pub freeze: Option<Id>,
    /// This block of a subproject (a nest clip) as it plays into its row,
    /// and nothing else: what freezing the block plays (see
    /// [`crate::model::freeze::block_alone`]).
    pub block: Option<Id>,
    /// For a `block` or `parts` inside a subproject: the blocks that place it
    /// in the song, where it has more than one place (see
    /// [`crate::model::freeze::block_path`]). Without them, `parts` sound in
    /// each of their places, and a `block` in its first one.
    pub through: Vec<Id>,
    /// Add dither when writing 16 or 24 bits.
    pub dither: bool,
    /// Bring the loudest sample to this level in dB.
    pub normalize: Option<f64>,
    /// Bring the integrated loudness to this level in LUFS. With `normalize`
    /// as well, the peak level is a ceiling the loudness gives way to.
    pub loudness: Option<f64>,
    /// Raise or lower the whole file by this many dB, as measured
    /// elsewhere: one gain for each file of a set of stems, so that the
    /// set still adds up to the mix. It does not go with `normalize` or
    /// `loudness`.
    pub gain: Option<f64>,
    /// How many channels the file has: see [`Channels`].
    pub channels: Channels,
    /// Where in the signal the render listens: see [`Tap`]. `master`
    /// when not given.
    pub tap: Option<Tap>,
    /// What a stem does with the returns that its sends reach: see
    /// [`Returns`]. `tap=groups` and `tap=master` only.
    pub returns: Returns,
    /// The older word for `tap`: false is `tap = groups`. `paw.render`
    /// still takes it.
    pub master: bool,
    /// Threads to render on, when not as many as the session uses. The file
    /// is the same whatever the number.
    pub threads: Option<usize>,
    /// Whether devices at rest sleep through silence, when not as the
    /// session has it. The file is the same either way.
    pub sleep: Option<bool>,
    /// For MP3, Ogg Vorbis and Opus: "low", "medium", "high" (the default)
    /// or "best"; or a bitrate in kbit/s instead. They need ffmpeg, which is
    /// `ffmpeg` when it is not on the PATH.
    pub quality: Option<String>,
    pub bitrate: Option<u32>,
    pub ffmpeg: Option<String>,
    /// What the file is tagged with, over the project's own
    /// (`project.meta.tags`): see [`Tags`].
    pub tags: Tags,
    /// Write the marks of the song into the file: in a WAV, a cue point for
    /// each mark and region; in a FLAC, MP3, Ogg or Opus file, a chapter
    /// for each mark of the kind `chapter`. When not given, a WAV has no
    /// cue points and the other formats have their chapters.
    pub marks: Option<bool>,
    /// The most seconds a render waits for plugins to be ready: at its
    /// start, and after a state lane gives one a saved state. It waits
    /// until no thread of a plugin's own works and no plugin says that it
    /// is busy (`paw.busy`).
    pub settle: f64,
    /// What the render does when a device does not load or a sound is not
    /// ready: see [`Missing`].
    pub missing: Missing,
}

impl Default for RenderOpts {
    fn default() -> Self {
        Self {
            start: 0.0,
            end: None,
            tail: 1.0,
            sample_rate: None,
            bits: 24,
            parts: Vec::new(),
            freeze: None,
            block: None,
            through: Vec::new(),
            dither: false,
            normalize: None,
            loudness: None,
            gain: None,
            channels: Channels::Stereo,
            tap: None,
            returns: Returns::In,
            master: true,
            threads: None,
            sleep: None,
            quality: None,
            bitrate: None,
            ffmpeg: None,
            tags: Tags::default(),
            marks: None,
            settle: 5.0,
            missing: Missing::Stop,
        }
    }
}

/// An engine built for a span, with what the span needs from the sync:
/// the devices that start apart are stand-ins, which its preparation makes.
struct BuiltEngine {
    engine: Engine,
    handle: paw_engine::EngineHandle,
    live: LiveDevices,
    mirror: Mirror,
    target: SyncTarget,
    /// The devices that the sync gave a stand-in.
    deferred: Vec<Id>,
    /// The devices that the sync could not make, with why.
    unmade: Vec<(Id, paw_engine::device::LoadFailure)>,
    /// Every part that has a slot in the engine, the master included.
    parts: Vec<SpanPart>,
    /// The modifiers that the render plays unchanged, as messages.
    unchanged: Vec<String>,
}

/// What plays an offline span of the project: a render to a file, or a
/// measurement of the mix. The words of its messages name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Work {
    Render,
    Measure,
}

impl Work {
    pub(super) fn noun(self) -> &'static str {
        match self {
            Work::Render => "render",
            Work::Measure => "measurement",
        }
    }

    pub(super) fn verb(self) -> &'static str {
        match self {
            Work::Render => "render",
            Work::Measure => "measure",
        }
    }
}

/// A span of the project, built: its engine and the thread side, which go
/// to the thread of the span, and the main side.
pub(crate) struct SpanStart {
    pub(crate) engine: Engine,
    pub(crate) handle: paw_engine::EngineHandle,
    pub(crate) span: Span,
    pub(crate) waits: Waits,
    /// The modifiers that the span plays unchanged, as messages.
    pub(crate) unchanged: Vec<String>,
}

/// The point in the signal where a render listens (`tap=`). Each point
/// holds all the points before it:
///
/// ```text
/// clips -> devices -> [pre] -> fader, pan, mute -> [post] -> groups, returns -> [groups] -> master -> [master]
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "RenderTap")]
pub(crate) enum Tap {
    /// The parts' clips and devices, and the parts that feed them.
    Pre,
    /// `Pre`, and the parts' faders, pans and mutes.
    Post,
    /// The parts as when they are soloed: through their groups, with the
    /// returns that their sends reach. The stems at this point add up to
    /// the mix before the master.
    Groups,
    /// `Groups`, and the master's devices, fader and pan. The stems at this
    /// point add up to the mix.
    Master,
}

impl Tap {
    fn name(self) -> &'static str {
        match self {
            Tap::Pre => "pre",
            Tap::Post => "post",
            Tap::Groups => "groups",
            Tap::Master => "master",
        }
    }
}

/// The channels of a rendered file (`channels=`). paw is stereo inside, so
/// each choice starts from the two sides that the render hears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "RenderChannels")]
pub(crate) enum Channels {
    /// Two channels, as you hear it.
    #[default]
    Stereo,
    /// One channel: (left + right) / 2, a sum at -6 dB. A sound that is the
    /// same on both sides keeps its level.
    Mono,
    /// One channel when the two sides are equal to the bit over the whole
    /// file, else two. It looks at the sound, not at the clips.
    Auto,
}

impl Channels {
    /// The most channels that the file can have.
    fn most(self) -> u16 {
        match self {
            Channels::Mono => 1,
            Channels::Stereo | Channels::Auto => 2,
        }
    }
}

impl RenderOpts {
    /// Where the render listens: `tap`, else `groups` for the older word
    /// `master = false`.
    fn listen_at(&self) -> Result<Tap> {
        match (self.tap, self.master) {
            (Some(Tap::Master), false) => {
                bail!("tap=master and master=false disagree: give tap= alone")
            }
            (Some(tap), _) => Ok(tap),
            (None, true) => Ok(Tap::Master),
            (None, false) => Ok(Tap::Groups),
        }
    }
}

/// Turn a copy of the project into what a render hears: a frozen part
/// alone, a frozen block alone, or the parts of `opts.parts` (all of them
/// when it is empty) at the point of the signal that `opts.tap` names.
pub(super) fn select_render_parts(project: &mut Project, opts: &RenderOpts) -> Result<()> {
    let alone = [opts.freeze.is_some(), opts.block.is_some(), !opts.parts.is_empty()];
    if alone.iter().filter(|a| **a).count() > 1 {
        bail!("a render is of a frozen part, of a frozen block or of a list of parts: one of them");
    }
    // A freeze plays in place of the part or the block, so its file
    // holds no master.
    if opts.freeze.is_some() || opts.block.is_some() {
        if opts.tap.is_some() {
            bail!("a freeze renders before the fader: it takes no tap=");
        }
        if opts.returns != Returns::In {
            bail!("a freeze renders before the fader: it takes no returns=");
        }
        if let Some(id) = opts.freeze {
            crate::model::freeze::alone(project, id)?;
        }
        if let Some(clip) = opts.block {
            crate::model::freeze::block_alone(project, clip, &opts.through)?;
        }
        bypass_master(project);
        return Ok(());
    }
    let tap = opts.listen_at()?;
    if opts.returns == Returns::Own && matches!(tap, Tap::Pre | Tap::Post) {
        bail!("returns=own is for tap=groups and tap=master: tap={} hears no returns", tap.name());
    }
    let parts = project.sounding_parts(&opts.parts);
    if parts.is_empty() && !opts.parts.is_empty() {
        bail!("the folders to render hold no parts");
    }
    match tap {
        Tap::Pre | Tap::Post if parts.is_empty() => {
            bail!("tap={} is a point on a part: name the parts with parts=", tap.name())
        }
        Tap::Pre | Tap::Post => {
            let fader = if tap == Tap::Pre { Fader::Out } else { Fader::In };
            let paths = paths_of(project, &parts, opts);
            crate::model::freeze::parts_alone(project, &parts, fader, Subprojects::Sound { paths: &paths })?;
        }
        Tap::Groups | Tap::Master if parts.is_empty() => {}
        // As when they are soloed.
        Tap::Groups | Tap::Master => {
            if let Some(id) = parts.iter().find(|id| project.part(**id).is_none()) {
                bail!("no part {id} to render");
            }
            let soloed = match opts.returns {
                Returns::In => parts,
                Returns::Own => returns::own(project, &parts),
            };
            for part in project.parts.iter_mut() {
                let wanted = soloed.contains(&part.id());
                if part.solo() != wanted {
                    Arc::make_mut(part).set_solo(wanted);
                }
            }
        }
    }
    if tap != Tap::Master {
        bypass_master(project);
    }
    Ok(())
}

/// The paths of blocks through which `parts` sound: every one that plays
/// them in the song, or with `through` only the one of each part that
/// agrees most with it. A part that sounds inside another of `parts` needs
/// no path of its own there.
fn paths_of(project: &Project, parts: &[Id], opts: &RenderOpts) -> Vec<Vec<Id>> {
    let places = |id: Id| match opts.through.as_slice() {
        [] => Place::sounding(project, id),
        through => vec![Place::of(project, id, opts.start, through)],
    };
    let inside = |path: &[Id]| path.iter().any(|&block| project.find_clip(block).is_some_and(|(row, _)| parts.contains(&row)));
    parts.iter().flat_map(|&id| places(id)).map(|place| place.path).filter(|path| !path.is_empty() && !inside(path)).collect()
}

/// The check that a file of `format` holds the frames of a render: a WAV
/// file holds at most 4 GiB of samples.
fn check_file_size(channels: Channels, format: Format, bits: u16, sample_rate: u32, frames: usize) -> Result<()> {
    let bytes = frames as f64 * f64::from(channels.most()) * (bits / 8) as f64;
    if (format == Format::Wav || format.lossy().is_some()) && bytes >= u32::MAX as f64 - 64.0 {
        let seconds = frames as f64 / f64::from(sample_rate);
        bail!("{seconds:.0} s at {sample_rate} Hz and {bits} bits is more than a WAV file can hold");
    }
    Ok(())
}

/// The checks of the levels and of the folder of a render.
fn check_render_target(opts: &RenderOpts, path: &Path) -> Result<()> {
    if let Some(level) = opts.normalize
        && (!level.is_finite() || level > 0.0)
    {
        bail!("normalize to a level in dB at or below 0, such as -1");
    }
    if let Some(level) = opts.loudness
        && (!level.is_finite() || !(-70.0..=0.0).contains(&level))
    {
        bail!("loudness is a level in LUFS between -70 and 0, such as -14");
    }
    if let Some(gain) = opts.gain {
        if !gain.is_finite() {
            bail!("gain is a number of dB, such as -3.5");
        }
        if opts.normalize.is_some() || opts.loudness.is_some() {
            bail!("gain is a fixed level: it does not go with normalize or loudness");
        }
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty())
        && !dir.is_dir()
    {
        bail!(
            "cannot render {}: there is no directory {}",
            path.display(),
            dir.display()
        );
    }
    Ok(())
}

impl Session {
    /// Render the project to a file and wait for it. Returns what
    /// [`render_start`](Self::render_start) does when it is done.
    pub(crate) fn render(&mut self, path: &Path, opts: &RenderOpts) -> Result<Value> {
        self.render_start(path, opts)?;
        self.render_wait()
    }

    /// Wait for the running render to end, and give what it gives. Its
    /// preparation waits on the kernel thread. A device that a test holds
    /// as it loads stops the wait with an error.
    pub(super) fn render_wait(&mut self) -> Result<Value> {
        let mut job = self.render_job.take().context("the render did not start")?;
        self.prepare(job.waits_mut(), true);
        if job.waits_mut().preparation().is_some() {
            job.cancel();
            let failed = job.run_out();
            let settle = job.waits_mut().settle();
            let words = self.late_words(&failed, job.makes(), settle);
            self.doc.warnings.extend(words);
            drop(job.end());
            self.repeats.end(None, 0);
            self.doc.emit(E::RenderFree(Nothing {}));
            bail!("a device of the render is still loading");
        }
        let late = job.run_out();
        let settle = job.waits_mut().settle();
        job.left_out(self.late_words(&late, job.makes(), settle));
        let Ended { makes, result, unchanged: mut left_out, skipped, live, .. } = job.end();
        left_out.extend(self.render_left_out(live, makes));
        let unrepeated = self.repeat_ended(result.as_ref().ok(), &skipped);
        left_out.extend(self.unrepeated_words(&unrepeated));
        let changed: Vec<Id> = unrepeated.iter().map(|(id, _)| *id).collect();
        self.doc.emit(E::RenderFree(Nothing {}));
        result.map(|info| with_left_out(info, left_out, &skipped, &changed))
    }

    /// Serve the running render until it ends, and leave its end for
    /// [`render_poll`](Self::render_poll): for a wait on the kernel thread
    /// that needs the render to end. A render whose preparation a test
    /// holds is left as it is.
    pub(super) fn render_run_out(&mut self) {
        let Some(mut job) = self.render_job.take() else { return };
        self.prepare(job.waits_mut(), true);
        if job.waits_mut().preparation().is_none() {
            let late = job.run_out();
            let settle = job.waits_mut().settle();
            job.left_out(self.late_words(&late, job.makes(), settle));
        }
        self.render_job = Some(job);
    }

    /// Tell of each plugin that still worked when the measurement went on.
    pub(crate) fn warn_late(&mut self, late: &[Id]) {
        let words: Vec<String> = late.iter().map(|id| words::late_measured(&self.device_on_part(*id))).collect();
        self.doc.warnings.extend(words);
    }

    /// The words of each plugin of `late` that still worked when the render
    /// went on after `settle` seconds: the message at its end names it. The
    /// session keeps that a long wait did not help.
    fn late_words(&mut self, late: &[Id], makes: Makes, settle: Duration) -> Vec<String> {
        let waited: Vec<_> = late.iter().map(|id| (*id, self.repeats.waited(*id, settle.as_secs_f64()))).collect();
        waited.into_iter().map(|(id, in_vain)| words::late(&self.device_on_part(id), makes, in_vain)).collect()
    }

    /// The name of device `id` and of its part: `Surge XT on Synth Arp`.
    fn device_on_part(&self, id: Id) -> String {
        let project = &self.doc.project;
        let name = project.device(id).map_or_else(|| "a device".to_owned(), |device| self.device_shown_name(device).to_string());
        match project.find_device(id).and_then(|(part, _)| project.part(part)) {
            Some(part) => format!("{name} on {}", part.name),
            None => name,
        }
    }

    /// The parts of `changed` that a render names as not repeated, with
    /// the names of their devices to blame. The sound of a part differs
    /// from the render before of the same time with no edit between them:
    /// a plugin of it plays at random, or was not ready. A part that only
    /// hears a part that changed (the master, a bus) changes too, so a part
    /// with a plugin is named before a part with built-in devices only, and
    /// a part with no device is not named.
    fn unrepeated(&self, changed: &[Id]) -> Vec<(Id, Vec<String>)> {
        let project = &self.doc.project;
        let plugin = |kind: &str| self.host.registry.get(kind).is_none_or(|f| f.info().format != DeviceFormat::Builtin);
        let with_devices: Vec<(Id, Vec<&str>)> = changed
            .iter()
            .filter_map(|id| Some((*id, project.part(*id)?.devices().iter().map(|d| d.kind.as_str()).collect::<Vec<_>>())))
            .filter(|(_, kinds)| !kinds.is_empty())
            .collect();
        let with_plugins: Vec<(Id, Vec<&str>)> = with_devices
            .iter()
            .map(|(id, kinds)| (*id, kinds.iter().copied().filter(|kind| plugin(kind)).collect::<Vec<_>>()))
            .filter(|(_, kinds)| !kinds.is_empty())
            .collect();
        let named = if with_plugins.is_empty() { with_devices } else { with_plugins };
        named.into_iter().map(|(id, kinds)| (id, kinds.iter().map(|kind| self.device_name(kind)).collect())).collect()
    }

    /// The words of each part of [`unrepeated`](Self::unrepeated).
    fn unrepeated_words(&self, unrepeated: &[(Id, Vec<String>)]) -> Vec<String> {
        unrepeated
            .iter()
            .filter_map(|(id, names)| Some(words::unrepeated(&self.doc.project.part(*id)?.name, names)))
            .collect()
    }

    /// Move the preparations of the measurements on, and serve what their
    /// threads ask. Gives true when a preparation ended, or a thread asked
    /// or ended.
    pub(crate) fn spans_poll(&mut self) -> bool {
        let stepped = self.clock.jobs.mode() == Mode::Stepped;
        let mut prepared = false;
        for waits in self.spans.running() {
            prepared |= self.prepare(&mut waits.borrow_mut(), stepped);
        }
        let (news, late) = self.spans.poll(stepped);
        self.warn_late(&late);
        news || prepared
    }

    /// What the measurements leave for the loop.
    pub(crate) fn spans_agenda(&self) -> Agenda {
        self.spans.agenda(self.clock.jobs.mode() == Mode::Stepped)
    }

    /// Plugins of a render that stopped answering and were left out of the
    /// rest of it (see the sandbox), as messages; the render's devices are
    /// let go of here, once its engine is gone.
    fn render_left_out(&mut self, live: Option<LiveDevices>, makes: Makes) -> Vec<String> {
        let mut out = Vec::new();
        for (id, mut device) in live.into_iter().flatten() {
            if let Some(why) = device.controller.as_mut().and_then(|c| c.health()) {
                out.push(words::stopped(&self.device_on_part(id), &why, makes));
            }
        }
        out
    }

    /// Start rendering the project to a file, on a thread of its own, from a
    /// snapshot of the project as it is now. [`render_poll`](Self::render_poll)
    /// reports progress and the end as events.
    pub(crate) fn render_start(&mut self, path: &Path, opts: &RenderOpts) -> Result<()> {
        format_of(path, opts.ffmpeg.as_deref())?;
        self.capture_states();
        let project = self.doc.project.clone();
        // The file's tags are the project's, over which the render's own
        // go. A lossy file's title is the project's name unless one is
        // given; a WAV or FLAC is only tagged with what was asked for, so
        // that a plain render stays a plain file.
        let mut opts = opts.clone();
        opts.sample_rate.get_or_insert(self.engine.stream.info.sample_rate);
        opts.sleep.get_or_insert(self.sleep());
        let played = self.played_now();
        opts.tags = Tags::of_project(&project)?.over(&opts.tags);
        let format = format_of(path, opts.ffmpeg.as_deref())?;
        if format.lossy().is_some() && opts.tags.title.is_empty() {
            opts.tags.title.clone_from(&project.name);
        }
        let marks = opts.marks.unwrap_or(format != Format::Wav);
        self.render_snapshot(project, path, &opts, marks)?;
        self.repeats.start(played, SpanKey::from(&opts));
        Ok(())
    }

    /// What a render plays now, beside its options, after
    /// [`capture_states`](Self::capture_states).
    fn played(&self) -> Played {
        let state_of = |device: &DeviceInst| {
            let mut state = DefaultHasher::new();
            (&device.state, &device.files).hash(&mut state);
            state.finish()
        };
        let devices = self.host.live.keys().filter_map(|id| self.doc.project.device(*id));
        Played { changes: self.doc.changes(), states: devices.map(|device| (device.id, Some(state_of(device)))).collect() }
    }

    /// [`played`](Self::played), with the states read a second time when
    /// only they differ from the render before: a plugin with an open
    /// window can give another state at each read, with no edit.
    fn played_now(&mut self) -> Played {
        let mut played = self.played();
        if self.repeats.only_states_differ(&played) {
            self.capture_states();
            played.drop_restless(&self.played());
        }
        played
    }

    /// The parts whose sound differs from the render before of the same
    /// sound, once a render ended with `result`, with the names of their
    /// devices to blame. None when the render played without a need or the
    /// project changed since its start: its sound, or the names, are then
    /// not those of the render before.
    fn repeat_ended(&mut self, result: Option<&Value>, skipped: &[Failed]) -> Vec<(Id, Vec<String>)> {
        let changed = self.repeats.end(result.filter(|_| skipped.is_empty()), self.doc.changes());
        self.unrepeated(&changed)
    }

    /// Start rendering `project`, which need not be the session's: a glue
    /// renders a few clips of it. The render prepares its needs first (see
    /// `render/needs.rs`): its devices that start apart, the decodes of
    /// long files at the render's rate, then the versions of stretched
    /// clips, which are made from the decoded files. A clip whose length
    /// was told before its decode ended renders with the length that the
    /// decode found; the session's own clip is corrected at the end of the
    /// turn ([`correct_lengths`](Self::correct_lengths)), and the render
    /// makes no undo step. With `marks`, the file carries the marks of the
    /// song in its time (see `session/file_marks.rs`).
    pub(super) fn render_snapshot(
        &mut self,
        project: Project,
        path: &Path,
        opts: &RenderOpts,
        marks: bool,
    ) -> Result<()> {
        let (format, quality, bits) = self.check_render_opts(path, opts)?;
        let channels = opts.channels;
        let fits = Box::new(move |sample_rate, frames| check_file_size(channels, format, bits, sample_rate, frames));
        let (project, sample_rate, frames) = self.span_project(project, opts, Work::Render, fits.as_ref())?;
        let project = &project;
        check_render_target(opts, path)?;

        let marks = if marks {
            FileMarks::of(project, opts.start, frames as f64 / f64::from(sample_rate))
        } else {
            FileMarks::default()
        };
        let cover = opts
            .tags
            .load_cover(self.opened.path.as_deref().and_then(Path::parent))?;

        let SpanStart { engine, handle, span, waits, unchanged, .. } =
            self.start_span(project, opts, (sample_rate, frames), (Work::Render, Woken::RENDER), fits)?;
        let progress = span.progress.clone();
        let plan = Plan {
            span,
            own: self.files_watch.own().clone(),
            format,
            path: path.to_path_buf(),
            bits,
            dither: opts.dither && format.lossy().is_none(),
            peak: opts.normalize,
            loudness: opts.loudness,
            gain: opts.gain.map_or(1.0, paw_engine::db_to_gain),
            encode: format.lossy().map(|lossy| Encode {
                format: lossy,
                program: encode::program(opts.ffmpeg.as_deref()).to_owned(),
                quality,
                bitrate: opts.bitrate,
            }),
            tags: opts.tags.clone(),
            cover,
            marks,
        };
        // The handle stays with the engine: dropping it would leave the
        // engine's side of the channel without its other end.
        let work = self
            .jobs()
            .beside(Woken::RENDER, "render", move || {
                let (mut engine, mut handle, mut plan) = (engine, handle, plan);
                plan.span.start_playing(&mut engine, &mut handle)?;
                run(engine, plan)
            })
            .context("starting the render's thread")?;
        let file = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let claim = self.files_watch.own().begin(file.clone());
        self.render_takes(&file);
        self.render_job = Some(Job::start(JobStart {
            file: claim,
            progress,
            work,
            waits,
            now: self.clock.now,
            unchanged,
        }));
        Ok(())
    }

    /// The project as a span of `work` hears it, with its sample rate and
    /// its frames as they are now. `fits` checks the extent. The lengths
    /// that the decodes of its files find come with its preparation.
    pub(super) fn span_project(
        &mut self,
        mut project: Project,
        opts: &RenderOpts,
        work: Work,
        fits: &dyn Fn(u32, usize) -> Result<()>,
    ) -> Result<(Project, u32, usize)> {
        select_render_parts(&mut project, opts)?;
        let (sample_rate, frames) = self.span_extent(&project, opts, work)?;
        fits(sample_rate, frames)?;
        Ok((project, sample_rate, frames))
    }

    /// Build the private engine of a span of `project` with a stand-in for
    /// each device that starts apart, and make the two sides of the span
    /// and its preparation. The turns of the session move the preparation
    /// on ([`prepare`](Self::prepare)). The thread of the span rings `bell`
    /// when it asks for its plugins or ends. `fits` checks the extent of
    /// the span when the preparation ends.
    pub(super) fn start_span(
        &mut self,
        project: &Project,
        opts: &RenderOpts,
        (sample_rate, frames): (u32, usize),
        (work, bell): (Work, Woken),
        fits: Box<dyn Fn(u32, usize) -> Result<()>>,
    ) -> Result<SpanStart> {
        let built = self.build_render_engine(project, sample_rate, opts)?;
        let stops = start_stops(project, built.mirror.map(), opts, sample_rate);
        let mut devices: Vec<(Id, paw_engine::DeviceSlot)> = built.mirror.map().device_slots().iter().map(|(id, slot)| (*id, *slot)).collect();
        devices.sort_unstable_by_key(|(id, _)| *id);
        let BuiltEngine { engine, handle, live, mirror, target, deferred, mut unmade, unchanged, parts } = built;
        let scope = Scope::of(project, &parts, (opts.start, opts.end.unwrap_or_else(|| project.end())));
        let failed = scope.failed_devices(project, |device| self.device_failure(device));
        unmade.retain(|(id, _)| !failed.iter().any(|(other, _)| other == id));
        unmade.extend(failed);
        let mut preparation = Preparation::new(PreparationStart {
            project: project.clone(),
            mirror,
            opts: opts.clone(),
            work,
            sample_rate,
            target,
            bell,
            deferred,
            unmade,
            scope,
            fits,
        });
        self.name_needs(&mut preparation);
        let (span, mut waits) = span::sides(SpanParts {
            sample_rate,
            frames,
            channels: opts.channels,
            beats: (opts.start, opts.end.unwrap_or_else(|| project.end())),
            tempo: project.tempo_map().clone(),
            stops,
            devices,
            parts,
            soloed: soloed(project),
            live,
            settle: Duration::from_secs_f64(opts.settle.clamp(0.0, 600.0)),
            bell: self.clock.bell.bell(bell),
            preparation,
        });
        self.prepare(&mut waits, false);
        Ok(SpanStart { engine, handle, span, waits, unchanged })
    }

    /// The sounds on the disk that a span of `project` plays at `rate`: those
    /// of the clips that overlap the beats of the span, and of the frozen
    /// parts. The span gives back their pages, so a file that only plays
    /// live keeps its pages.
    pub(super) fn span_sounds(&self, project: &Project, opts: &RenderOpts, rate: u32) -> Vec<Arc<paw_engine::AudioData>> {
        let end = opts.end.unwrap_or(f64::INFINITY);
        let in_span = |clip: &crate::model::Clip| clip.start < end && clip.start + clip.length > opts.start;
        super::stretching::sound_files(project, in_span)
            .iter()
            .filter_map(|file| self.sounds.audio.playing(file, rate))
            .filter(|sound| sound.on_disk())
            .cloned()
            .collect()
    }

    /// The running render makes the file of a bake into `target`: the bake
    /// ends with it.
    pub(super) fn render_bake(&mut self, task: Task, target: Target) {
        match &mut self.render_job {
            Some(job) => job.set_owner(Owner::Bake(task, target)),
            None => task.end(Err(anyhow!("the render did not start"))),
        }
    }

    /// The running render makes the file of the glue of clip job `id`:
    /// the job ends with it.
    pub(super) fn render_for_clip_job(&mut self, id: u64) {
        if let Some(job) = &mut self.render_job {
            job.set_owner(Owner::ClipJob(id));
        }
    }

    /// Stop the render of clip job `id`, if it runs.
    pub(super) fn render_clip_job_cancel(&mut self, id: u64) {
        if let Some(job) = self.render_job.as_ref().filter(|job| job.is_clip_job(id)) {
            job.cancel();
        }
    }

    /// The format, quality and bit depth of a render, after the checks
    /// that need only its options and whether another render runs.
    fn check_render_opts(&mut self, path: &Path, opts: &RenderOpts) -> Result<(Format, Quality, u16)> {
        let format = format_of(path, opts.ffmpeg.as_deref())?;
        let quality = opts
            .quality
            .as_deref()
            .map_or(Ok(Quality::High), Quality::parse)?;
        if opts.bitrate.is_some_and(|k| !(8..=512).contains(&k)) {
            bail!("bitrate is in kbit/s, from 8 to 512");
        }
        // What is rendered: a lossy format is encoded from 32-bit float.
        let bits = if format.lossy().is_some() { 32 } else { opts.bits };
        // One that has finished but not been reported yet is reported now.
        self.render_poll();
        if let Some(job) = &self.render_job {
            bail!(
                "{} is being rendered: wait for it or cancel it first",
                job.path().display()
            );
        }
        if format.lossy().is_none() && !format.bits().contains(&opts.bits) {
            let bits: Vec<String> = format.bits().iter().map(u16::to_string).collect();
            bail!(
                "cannot render {} at {} bits: use {}",
                format.name(),
                opts.bits,
                bits.join(", ")
            );
        }
        Ok((format, quality, bits))
    }

    /// The sample rate and the number of frames of a span of `work`,
    /// after the checks of its range.
    pub(super) fn span_extent(&self, project: &Project, opts: &RenderOpts, work: Work) -> Result<(u32, usize)> {
        let sample_rate = opts.sample_rate.unwrap_or(self.engine.stream.info.sample_rate);
        check_sample_rate(sample_rate)?;
        let end = opts.end.unwrap_or_else(|| project.end());
        if !opts.start.is_finite() || !end.is_finite() || !opts.tail.is_finite() {
            bail!("a {} needs a finite start, end and tail", work.noun());
        }
        if opts.tail > MAX_TAIL {
            bail!("a {}'s tail is at most {MAX_TAIL} seconds, not {}", work.noun(), opts.tail);
        }
        if end <= opts.start {
            bail!("nothing to {} between beat {} and beat {end}", work.verb(), opts.start);
        }
        let seconds = project.tempo_map().seconds_between(opts.start, end) + opts.tail.max(0.0);
        Ok((sample_rate, (seconds * sample_rate as f64).ceil() as usize))
    }

    /// A private engine with its own instances of every device, and the
    /// project synced into it. A device that starts apart is a stand-in,
    /// which the preparation of the span makes.
    fn build_render_engine(
        &mut self,
        project: &Project,
        sample_rate: u32,
        opts: &RenderOpts,
    ) -> Result<BuiltEngine> {
        let (mut engine, mut handle) = Engine::new(f64::from(sample_rate))?;
        engine.set_pool(self.pool(opts.threads));
        engine.set_sleep(opts.sleep.unwrap_or(self.sleep()));
        engine.set_offline(true);
        let mut live = LiveDevices::new();
        let waker = handle.waker();
        // Nothing else is driving this engine, so make room by pumping it.
        let mut send = |msg| {
            let mut msg = msg;
            while let Err(back) = handle.try_send(msg) {
                msg = back;
                engine.pump();
            }
        };
        send(Msg::SetTempo(project.tempo));
        send(Msg::SetTimeSig {
            num: project.sig_num,
            den: project.sig_den,
        });
        let mut mirror = Mirror::rendering(&self.engine.mirror);
        mirror.set_defer(true);
        let target = SyncTarget { sample_rate: sample_rate as f32, offline: true, waker, bell: paw_engine::Bell::none() };
        let mut ctx = self.sync_ctx(Some(&mut live), target.clone());
        mirror.bring(project.clone(), &mut ctx, &mut send, &mut Vec::new());
        let mut frozen = mirror.frozen_notes(&mut ctx);
        let deferred = mirror.take_deferred();
        let unmade = mirror.take_failed();
        let mapper = mirror.map();
        let unchanged = self.unchanged(project, mapper);
        let mut parts: Vec<SpanPart> = mapper
            .part_slots()
            .iter()
            .map(|(id, slot)| SpanPart {
                id: *id,
                slot: *slot,
                heard: !mapper.silent(*id),
                muted: mapper.muted(*id),
                instrument: project.part(*id).and_then(|part| self.sounding_instrument(part, mapper)),
                frozen: frozen.remove(id).map(Arc::new),
            })
            .collect();
        parts.sort_unstable_by_key(|part| part.id);
        Ok(BuiltEngine { engine, handle, live, mirror, target, deferred, unmade, parts, unchanged })
    }

    /// Ask the running render to stop. It leaves no file behind. Returns
    /// whether there was one.
    /// Stop the render of a bake, if one runs: a render that the user
    /// asked for goes on.
    pub(super) fn render_bake_cancel(&mut self) {
        if let Some(job) = self.render_job.as_ref().filter(|job| job.is_bake()) {
            job.cancel();
        }
    }

    pub(crate) fn render_cancel(&mut self) -> bool {
        match &self.render_job {
            Some(job) => {
                job.cancel();
                true
            }
            None => false,
        }
    }

    /// The running render: `{ path, fraction, seconds }`, or null.
    pub(crate) fn render_status(&self) -> Value {
        match &self.render_job {
            Some(job) => job.status(),
            None => Value::Null,
        }
    }

    /// Whether the render of a bake runs, and only a test holds a device
    /// that it waits for.
    pub(super) fn render_bake_held(&self) -> bool {
        self.render_job.as_ref().is_some_and(|job| job.is_bake() && job.is_held())
    }

    /// Whether a render is running.
    pub(crate) fn rendering(&self) -> bool {
        self.render_job.is_some()
    }

    /// Report how the running render is getting on: `render.progress` now
    /// and then, and `render.done`, `render.failed` or `render.cancelled`
    /// when it ends. Called from [`idle`](Self::idle).
    /// Gives true when the render's thread asked for a stop's state or
    /// ended: the news that it rings for.
    pub(crate) fn render_poll(&mut self) -> bool {
        let stepped = self.clock.jobs.mode() == Mode::Stepped;
        let Some(mut job) = self.render_job.take() else {
            return false;
        };
        job.heed_cancel();
        let prepared = self.prepare(job.waits_mut(), stepped);
        let preparing = job.waits_mut().preparation().is_some();
        if preparing {
            self.render_job = Some(job);
            return prepared;
        }
        let Polled { asked, progress, ended, late } = job.poll(stepped, self.clock.now);
        let settle = job.waits_mut().settle();
        job.left_out(self.late_words(&late, job.makes(), settle));
        self.render_job = Some(job);
        if let Some(progress) = progress {
            self.doc.emit(E::RenderProgress(progress));
        }
        if !ended {
            return asked;
        }
        let job = self.render_job.take().expect("checked above");
        self.render_ended(job);
        if self.render_job.is_none() {
            self.doc.emit(E::RenderFree(Nothing {}));
        }
        true
    }

    /// Give the end of a render to its owner: a bake, a clip job, or the
    /// events of a render of a file.
    fn render_ended(&mut self, job: job::Job) {
        let Ended { makes, result, unchanged: mut left_out, skipped, refusal, live, owner, cancelled, file } = job.end();
        left_out.extend(self.render_left_out(live, makes));
        match owner {
            Some(Owner::Bake(task, target)) => {
                self.doc.warnings.extend(left_out);
                let made = result.and_then(|_| match target {
                    Target::Entry(writer) => Ok(Made::Entry(writer.commit()?)),
                    Target::File(path) => Ok(Made::File(path)),
                });
                task.end(made);
                return;
            }
            Some(Owner::ClipJob(id)) => {
                self.doc.warnings.extend(left_out);
                let result = if cancelled { Err(anyhow!("cancelled")) } else { result.map(drop) };
                self.clip_job_rendered(id, result);
                return;
            }
            None => {}
        }
        let path = file.path().to_path_buf();
        let unrepeated = self.repeat_ended(result.as_ref().ok(), &skipped);
        left_out.extend(self.unrepeated_words(&unrepeated));
        let changed: Vec<Id> = unrepeated.iter().map(|(id, _)| *id).collect();
        let event = match result {
            Ok(info) => E::RenderDone(with_left_out(info, left_out, &skipped, &changed)),
            Err(_) if cancelled => E::RenderCancelled(RenderEnd { path, error: None, needs: Vec::new() }),
            Err(err) => E::RenderFailed(RenderEnd {
                path,
                error: Some(format!("{err:#}")),
                needs: refusal.map(|refusal| refusal.failed.iter().map(Failed::to_event).collect()).unwrap_or_default(),
            }),
        };
        self.doc.emit(event);
    }

    /// What the running render has left for the loop: its thread in
    /// flight, its next report of progress, and a tick while a plugin gets
    /// ready for a stop's state.
    pub(crate) fn render_agenda(&self) -> Agenda {
        self.render_job.as_ref().map_or_else(Agenda::default, |job| job.agenda(self.clock.jobs.mode() == Mode::Stepped))
    }
}

/// The stops where a span of `project` waits for the states of its state
/// lanes, after the one in force at the start, which its preparation gives
/// (see `statelanes.rs`).
fn start_stops(project: &Project, map: &Mapper, opts: &RenderOpts, sample_rate: u32) -> Vec<Stop> {
    let tempo = project.tempo_map().clone();
    let t0 = tempo.seconds(opts.start);
    let rate = f64::from(sample_rate);
    statelanes::render_stops(project, map, opts.start, |beat| {
        let x = (tempo.seconds(beat) - t0) * rate;
        if (x - x.round()).abs() < 1e-6 { x.round() as u64 } else { x.ceil() as u64 }
    })
}

/// A render's answer with what it had to leave out, if anything: the
/// messages in `left_out`, each need that it played without in
/// `skipped`, with its address, and the parts that sounded different from
/// the render before of the same time in `unrepeated`.
fn with_left_out(mut info: Value, left_out: Vec<String>, skipped: &[Failed], unrepeated: &[Id]) -> Value {
    if let Value::Object(map) = &mut info {
        if !unrepeated.is_empty() {
            map.insert("unrepeated".into(), json!(unrepeated));
        }
        if !left_out.is_empty() {
            map.insert("left_out".into(), json!(left_out));
        }
        if !skipped.is_empty() {
            let skipped: Vec<crate::events::NeedFailed> = skipped.iter().map(Failed::to_event).collect();
            map.insert("skipped".into(), json!(skipped));
        }
    }
    info
}

/// The parts that are soloed in `project`, by id.
fn soloed(project: &Project) -> Vec<Id> {
    project.parts.iter().filter(|part| part.solo()).map(|part| part.id()).collect()
}

/// Take the master part's own processing out: its devices, fader, pan and
/// automation, so that what reaches it is what is written.
fn bypass_master(project: &mut Project) {
    let master = Arc::make_mut(&mut project.master);
    master.retain_devices(|_| false);
    master.clear_curve_lanes();
    master.set_volume(0.0);
    master.set_pan(0.0);
    master.set_mute(false);
}


#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::doorbell::Waiter;
    use crate::document::PartOpts;
    use crate::session::fake_plugin::{PHASES, Setup, setup, setup_with};

    /// Start a render of one beat of the fake plugin's project, and turn
    /// until the render's thread asks for its plugins to be ready.
    fn render_until_it_asks(s: &mut Setup, waiter: &Waiter, settle: f64) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let opts = RenderOpts { end: Some(1.0), tail: 0.0, settle, ..Default::default() };
        s.session.render_start(&dir.path().join("mix.wav"), &opts).unwrap();
        while !s.session.render_poll() {
            waiter.wait(None).unwrap();
            waiter.doorbell().take();
        }
        dir
    }

    #[test]
    fn a_render_starts_only_when_no_thread_of_a_plugin_works() {
        let mut s = setup();
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        s.values.busy.store(true, Ordering::Relaxed);
        let dir = render_until_it_asks(&mut s, &waiter, 600.0);
        assert!(!s.session.render_poll(), "a thread of the plugin works: the render waits");
        assert!(s.session.rendering());
        assert_eq!(s.session.render_agenda().tick, Some(crate::session::upkeep::FRAME), "it looks again on the frame tick");

        s.values.busy.store(false, Ordering::Relaxed);
        s.session.render_wait().unwrap();
        assert!(dir.path().join("mix.wav").exists());
        assert!(s.session.doc.warnings.is_empty(), "{:?}", s.session.doc.warnings);
    }

    #[test]
    fn a_plugin_that_still_works_after_the_settle_time_is_named_and_the_render_goes_on() {
        let mut s = setup();
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        s.values.busy.store(true, Ordering::Relaxed);
        let dir = render_until_it_asks(&mut s, &waiter, 0.0);
        let info = s.session.render_wait().unwrap();
        assert!(dir.path().join("mix.wav").exists());
        let part = s.session.doc.project.part(s.part).unwrap().name.clone();
        assert_eq!(
            info["left_out"],
            json!([format!("Late on {part} was still busy when the render went on without it, so the file may miss some of its sound: export again with settle=30 to wait longer for it")]),
            "the render names it in what it left out"
        );
        assert!(s.session.doc.warnings.is_empty(), "and not later, in a warning of no render: {:?}", s.session.doc.warnings);
    }

    #[test]
    fn a_longer_wait_is_not_advised_again_once_it_did_not_help() {
        let mut s = setup();
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        s.values.busy.store(true, Ordering::Relaxed);
        for (settle, advised) in [(5.0, true), (30.0, false), (5.0, false)] {
            let words = s.session.late_words(&[s.id], Makes::File, Duration::from_secs_f64(settle)).remove(0);
            assert_eq!(words.contains("settle=30"), advised, "after a wait of {settle} s: {words}");
            assert_eq!(words.contains("a wait of 30 s did not help"), !advised, "after a wait of {settle} s: {words}");
        }
        s.session.repeats.forget();
        let words = s.session.late_words(&[s.id], Makes::File, Duration::from_secs(5)).remove(0);
        assert!(words.contains("settle=30"), "the plugin changed since: {words}");
    }

    #[test]
    fn a_render_starts_when_each_plugin_rested_three_looks_in_a_row_though_one_works_at_each_look() {
        let mut s = setup_with("phased");
        for _ in 1..PHASES {
            let part = s.session.doc.part_add(PartOpts::default()).unwrap();
            s.session.device_add(part, "phased", Default::default()).unwrap();
        }
        s.session.flush();
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        let dir = render_until_it_asks(&mut s, &waiter, 600.0);
        let mut looks = 1;
        while s.session.render_agenda().tick.is_some() && looks < 2 * PHASES {
            s.session.render_poll();
            looks += 1;
        }
        assert!(s.session.render_agenda().tick.is_none(), "the render still waits after {looks} looks");
        assert_eq!(looks, 6, "the last plugin worked at the third look, and rested at the three looks after it");
        let info = s.session.render_wait().unwrap();
        assert!(dir.path().join("mix.wav").exists());
        assert!(info.get("left_out").is_none(), "no plugin was late: {info}");
    }

    #[test]
    fn a_second_render_of_the_same_time_that_sounds_different_names_the_part_and_its_plugin() {
        let mut s = setup_with("slow");
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        s.values.work.store(1000, Ordering::Relaxed);
        let _first = render_until_it_asks(&mut s, &waiter, 0.0);
        let first = s.session.render_wait().unwrap();
        s.values.work.store(0, Ordering::Relaxed);
        let _second = render_until_it_asks(&mut s, &waiter, 0.0);
        let second = s.session.render_wait().unwrap();
        let part = s.session.doc.project.part(s.part).unwrap().name.clone();
        assert_ne!(first["parts"][0]["sound"], second["parts"][0]["sound"], "the plugin was silent in the first render only");
        assert_eq!(
            second["left_out"],
            json!([format!("{part} sounds different from the render before of the same time with no edit between them: Slow plays at random, was not ready, or read a file that changed")]),
            "the second render names the part and its plugin"
        );
        assert_eq!(second["unrepeated"], json!([s.part]), "and gives its id");
    }

    #[test]
    fn a_render_that_sounds_different_after_a_change_outside_the_project_blames_no_plugin() {
        type Change = fn(&mut Setup);
        let rows: [(&str, Change); 6] = [
            ("a new sound in the window of the plugin, which marks nothing", |s| {
                let mut held = s.values.knobs.held();
                held.level = 200;
                held.open = true;
            }),
            ("the engine at another rate", |s| s.session.engine.stream.info.sample_rate = 44_100),
            ("new data for each device of the kind", |s| {
                assert_eq!(s.session.device_post("knobs", "file", Some(&[30])), []);
            }),
            ("a start again of the plugin, whose file is another one", |s| {
                s.values.knobs.held().file = 30;
                s.session.device_restart(s.id).unwrap();
            }),
            ("a file read again", |s| {
                s.values.knobs.held().file = 30;
                s.session.play_new_files(&[]);
            }),
            ("a device whose extension says that it plays something else", |s| {
                s.values.knobs.held().file = 30;
                s.session.device_sound_changed(s.id).unwrap();
            }),
        ];
        for (what, change) in rows {
            let mut s = setup_with("knobs");
            let waiter = Waiter::new().unwrap();
            s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
            {
                let mut held = s.values.knobs.held();
                held.level = 100;
                held.open = true;
            }
            let _first = render_until_it_asks(&mut s, &waiter, 0.0);
            let first = s.session.render_wait().unwrap();
            change(&mut s);
            let _second = render_until_it_asks(&mut s, &waiter, 0.0);
            let second = s.session.render_wait().unwrap();
            assert_ne!(first["parts"][0]["sound"], second["parts"][0]["sound"], "{what}: the sound differs");
            assert_eq!(second.get("left_out"), None, "{what}: no plugin is blamed");
        }
    }

    #[test]
    fn a_plugin_that_gives_another_state_at_each_read_is_still_named_as_one_that_sounds_different() {
        let mut s = setup_with("knobs");
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        let mut render = |file| {
            {
                let mut held = s.values.knobs.held();
                (held.level, held.open, held.noisy, held.file, held.saves) = (100, true, true, file, usize::from(file));
            }
            let _dir = render_until_it_asks(&mut s, &waiter, 0.0);
            s.session.render_wait().unwrap()
        };
        assert_eq!(render(0).get("unrepeated"), None, "the first render");
        let second = render(30);
        assert_eq!(second["unrepeated"], json!([s.part]), "{second}");
    }

    #[test]
    fn with_stepped_jobs_the_first_poll_serves_the_start_of_a_render_and_waits_for_its_end() {
        let mut s = setup();
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone(), Mode::Stepped);
        s.values.busy.store(true, Ordering::Relaxed);
        let dir = tempfile::tempdir().unwrap();
        let opts = RenderOpts { end: Some(1.0), tail: 0.0, settle: 0.0, ..Default::default() };
        s.session.render_start(&dir.path().join("mix.wav"), &opts).unwrap();
        s.session.doc.events.clear();
        s.session.render_poll();
        assert!(!s.session.rendering(), "the render ended in the poll");
        assert!(dir.path().join("mix.wav").exists());
        let done = s.session.doc.events.iter().find_map(|e| match &e.event {
            E::RenderDone(info) => Some(info.clone()),
            _ => None,
        });
        let said = done.expect("render.done")["left_out"][0].as_str().unwrap_or_default().to_owned();
        assert!(said.starts_with("Late on ") && said.contains("was still busy when the render went on"), "{said}");
    }
}
