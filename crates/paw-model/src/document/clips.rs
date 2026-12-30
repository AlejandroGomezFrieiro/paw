//! Clips: their fields, kinds, notes and controls, as the model holds
//! them. What reads a file (a clip file, a sound file) is the session's,
//! in `session/clips.rs`.


use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::Document;
use super::values::{Change as _, check_controls, check_fade, check_fade_curve, finite, patch, sorted};
use crate::model::nest::{Pace, Place};
use crate::model::kinds::{ClipFamily, KindId, Version};
use crate::model::{
    Clip, ClipContent, Control, CustomContent, Id, KindData, LaneId, TakeId, MediaRef, NestPlay, Note, Notes,
    PITCH_RANGE, Project, RATIO_RANGE, Signal, Stack, Sound, StretchMode, Timebase, Timeline, WarpMarker,
    check_clip_beat, check_notes,
};

/// What a new clip holds: `midi`, `audio`, `nest` or the name of a kind
/// that an extension defines, in Lua. A word that is no name fails with the
/// text of [`FromStr`](std::str::FromStr); whether an extension defined it
/// is known where the clip is added (`KindBook::data_clip`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum ClipKind {
    Midi,
    Audio,
    /// A subproject placed here (`nest`, `play`, `offset` of [`ClipOpts`]).
    Nest,
    Custom(KindId<ClipFamily>),
}

impl ClipKind {
    /// The built-in kind that decides how the clip may play: its own, or
    /// that of the sound of a custom clip (MIDI when it has none).
    pub(crate) fn playing(&self, sound: Option<&Sound>) -> ClipKind {
        match (self, sound.map(Sound::content)) {
            (ClipKind::Custom(_), Some(ClipContent::Audio { .. })) => ClipKind::Audio,
            (ClipKind::Custom(_), _) => ClipKind::Midi,
            (built_in, _) => built_in.clone(),
        }
    }
}

impl std::str::FromStr for ClipKind {
    type Err = anyhow::Error;

    fn from_str(word: &str) -> Result<Self> {
        Ok(match word {
            "midi" => Self::Midi,
            "audio" => Self::Audio,
            "nest" => Self::Nest,
            other => Self::Custom(other.parse::<KindId<ClipFamily>>()?),
        })
    }
}

impl TryFrom<String> for ClipKind {
    type Error = anyhow::Error;

    fn try_from(word: String) -> Result<Self> {
        word.parse()
    }
}

/// What `paw.api.clip_add` takes: `kind` follows from `file` when left
/// out, and `cue` keeps the clip off the timeline. A subproject's clip
/// (`kind = "nest"`, or `nest` given) places the subproject `nest` and
/// plays its mix, or one part with `play = { part = id }`. `offset` is then
/// the beat of the subproject where it starts. `lane` puts the clip on the
/// playing take of that lane of the part, which must hold clips of its kind.
#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "ClipOptions")]
pub struct ClipOpts {
    /// Inferred from `file` when absent.
    #[schemars(with = "Option<String>", extend("x-teal" = "ClipKind"))]
    pub kind: Option<ClipKind>,
    pub name: Option<String>,
    pub start: f64,
    pub length: Option<f64>,
    pub notes: Vec<Note>,
    pub file: Option<PathBuf>,
    pub offset: f64,
    pub gain: f64,
    /// Beats an audio clip fades in and out over.
    pub fade_in: f64,
    pub fade_out: f64,
    /// The shape of each fade, from -1 to 1.
    pub fade_in_curve: f64,
    pub fade_out_curve: f64,
    /// Controller moves of a MIDI clip.
    pub controls: Vec<Control>,
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
    /// How it plays, as the clip's fields of these names have it: an
    /// audio clip's timebase, stretch and pitch, and looping.
    pub timebase: Option<Timebase>,
    pub stretch: Option<f64>,
    pub pitch: f64,
    pub stretch_mode: StretchMode,
    pub source_tempo: Option<f64>,
    #[schemars(with = "Vec<WarpView>")]
    pub warp: Vec<WarpMarker>,
    pub formants: bool,
    #[serde(rename = "loop")]
    pub looped: bool,
    pub loop_length: Option<f64>,
    pub loop_start: f64,
    /// The comp that a MIDI clip is a piece of (`Clip::comp`).
    pub comp: Option<Id>,
    /// A MIDI clip's modifiers (`model/modifiers.rs`), as `clip_get`
    /// gives them.
    pub modifiers: Stack,
    /// Keep it off the timeline, among the part's cues (`session/cues.rs`).
    pub cue: bool,
    /// The lane of the part that the clip goes on, on its playing take:
    /// a lane of the clip's kind. The first lane of its kind when absent.
    pub lane: Option<LaneId>,
    /// A clip of a kind that an extension defines: its content (`data` is
    /// required, `length` too; `offset` is in the kind's timeline).
    pub version: Option<u32>,
    pub timeline: Timeline,
    pub data: Option<KindData>,
    pub media: Vec<MediaRef>,
    pub sound: Option<Sound>,
    pub signals: Vec<Signal>,
    /// A nest clip: the subproject it places, and what it plays of it
    /// (its mix when absent). `offset` is then beats into the subproject.
    pub nest: Option<crate::model::NestId>,
    pub play: Option<crate::model::NestPlay>,
    /// The other takes of a clip that paw makes (a recording round a loop).
    #[serde(skip)]
    #[schemars(skip)]
    pub takes: Option<crate::model::takes::ClipTakes>,
    /// The sound that a recording lost, which paw marks (`Clip::lost`).
    #[serde(skip)]
    pub lost: Vec<crate::model::LostSound>,
}

/// What [`Document::clip_set_custom`] gives a custom clip: what its kind
/// compiled, replacing data, media, sound and signals together, so that it
/// is one edit. `version`, `timeline` and `offset` stay as they are when
/// absent.
/// What `paw.api.clip_set_custom` takes.
#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CustomSet {
    pub data: Option<KindData>,
    pub version: Option<u32>,
    pub timeline: Option<Timeline>,
    pub offset: Option<f64>,
    pub media: Vec<MediaRef>,
    pub sound: Option<Sound>,
    pub signals: Vec<Signal>,
}


impl Document {
    /// Add a clip to `part` and give its id. `source` is the clip file
    /// that a MIDI clip refers to, already read into `opts`. The sound file
    /// of an audio clip (`opts.file`) is kept as given: the session makes
    /// its path whole. `sound_seconds` reads how long that file is.
    pub fn clip_add(
        &mut self,
        part: Id,
        mut opts: ClipOpts,
        source: Option<PathBuf>,
        sound_seconds: impl FnOnce(&Path) -> Result<f64>,
    ) -> Result<Id> {
        check_clip_part(&self.project, part)?;
        let kind = opts.kind.take().unwrap_or(if opts.nest.is_some() {
            ClipKind::Nest
        } else if opts.file.is_some() {
            ClipKind::Audio
        } else {
            ClipKind::Midi
        });
        if kind != ClipKind::Nest && (opts.nest.is_some() || opts.play.is_some()) {
            bail!("only a subproject's clip has `nest` and `play`");
        }
        // What a custom clip may do besides (fade, stretch) its sound decides.
        let playing = kind.playing(opts.sound.as_ref());
        let (content, natural, default_name) = self.clip_content(part, &kind, &mut opts, sound_seconds)?;
        let length = opts.length.unwrap_or(natural);
        check_clip_opts(playing.clone(), &opts, length)?;
        opts.modifiers = self.check_stack(std::mem::take(&mut opts.modifiers))?;
        let id = self.new_id();
        let cue = opts.cue;
        let lane = opts.lane;
        if cue && lane.is_some() {
            bail!("a cue is kept off the timeline, on no lane");
        }
        self.edit(|p| {
            let t = p
                .part_mut(part)
                .with_context(|| format!("no part {part}"))?;
            let take = lane.map(|lane| take_on_lane(t, lane, content.kind())).transpose()?;
            let clip = Arc::new(Clip {
                take,
                ..build_clip(id, playing, opts, content, default_name, length, source)
            });
            if cue {
                t.cues.push(clip);
            } else {
                t.clips.push(clip);
                let at = t.clips.len() - 1;
                p.found_clip(id, part, at);
            }
            Ok(id)
        })
    }

    /// The content of a new clip, its natural length in beats and its
    /// default name. Takes the notes, controls and file out of `opts`.
    /// `sound_seconds` reads how long the sound file of an audio clip is.
    fn clip_content(
        &self,
        part: Id,
        kind: &ClipKind,
        opts: &mut ClipOpts,
        sound_seconds: impl FnOnce(&Path) -> Result<f64>,
    ) -> Result<(ClipContent, f64, String)> {
        let tempo = self.project.clip_map(self.project.part(part).and_then(|t| t.nest));
        match kind {
            ClipKind::Midi => {
                check_notes(&opts.notes)?;
                let end = opts
                    .notes
                    .iter()
                    .map(|n| n.start + n.length)
                    .fold(0.0, f64::max);
                let bar = tempo.bar_length(opts.start);
                // Default to whole bars, long enough for the notes given.
                let natural = (end / bar).ceil().max(1.0) * bar;
                Ok((
                    ClipContent::Midi {
                        notes: sorted(std::mem::take(&mut opts.notes)).into(),
                        controls: check_controls(std::mem::take(&mut opts.controls))?,
                    },
                    natural,
                    "midi".to_string(),
                ))
            }
            ClipKind::Audio => {
                let file = opts.file.take().context("audio clips need a `file`")?;
                if !opts.offset.is_finite() || opts.offset < 0.0 {
                    bail!("an audio clip's offset is a number of seconds from 0 up");
                }
                let gain = finite("clip gain", opts.gain)?.clamp(-120.0, 24.0);
                // Its whole file from where it starts, in time.
                let seconds = (sound_seconds(&file)? - opts.offset).max(0.0) * opts.stretch.unwrap_or(1.0);
                let natural = Place::all(&self.project, part)
                    .iter()
                    .map(|place| place.beat_after(opts.start, seconds) - opts.start)
                    .reduce(f64::max)
                    .unwrap_or_else(|| tempo.beat(tempo.seconds(opts.start) + seconds) - opts.start);
                let name = file.file_stem().map(|s| s.to_string_lossy().into_owned());
                let content = ClipContent::Audio {
                    file,
                    offset: opts.offset,
                    gain,
                    edits: Vec::new(),
                };
                Ok((content, natural, name.unwrap_or_else(|| "audio".into())))
            }
            ClipKind::Nest => self.nest_clip_content(part, opts),
            ClipKind::Custom(id) => {
                self.kinds.data_clip(id)?;
                if !opts.notes.is_empty() || !opts.controls.is_empty() {
                    bail!("a clip of the kind `{id}` has `data`, `sound` and `signals`, not notes");
                }
                if opts.file.is_some() {
                    bail!("a clip of the kind `{id}` lists its files as `media`, not `file`");
                }
                let data = opts
                    .data
                    .take()
                    .with_context(|| format!("a clip of the kind `{id}` needs `data`"))?;
                data.check_size()?;
                let length = opts
                    .length
                    .with_context(|| format!("a clip of the kind `{id}` needs a `length`"))?;
                if !opts.offset.is_finite() {
                    bail!("a clip's offset is a number");
                }
                let version = custom_version(opts.version)?;
                let signals = check_signals(std::mem::take(&mut opts.signals))?;
                let content = CustomContent {
                    kind: id.clone(),
                    version,
                    timeline: opts.timeline,
                    offset: opts.offset,
                    data,
                    media: std::mem::take(&mut opts.media),
                    sound: opts.sound.take(),
                    signals,
                };
                Ok((ClipContent::Custom(Box::new(content)), length, id.to_string()))
            }
        }
    }
    /// The content of a new nest clip, its natural length (the rest of its
    /// subproject from `offset`) and its name (the subproject's). A clip
    /// that would put a subproject inside itself is refused with the path.
    fn nest_clip_content(&self, part: Id, opts: &mut ClipOpts) -> Result<(ClipContent, f64, String)> {
        let nest = opts.nest.take().context("a subproject's clip needs `nest`, the subproject's id")?;
        let held = self
            .project
            .nest(nest)
            .with_context(|| format!("no subproject {nest}"))?;
        if !opts.offset.is_finite() || opts.offset < 0.0 {
            bail!("a subproject's clip starts at a beat of the subproject from 0 on");
        }
        if !opts.notes.is_empty() || !opts.controls.is_empty() || opts.file.is_some() {
            bail!("a subproject's clip plays the subproject: it has no notes or file of its own");
        }
        let content = ClipContent::Nest {
            nest,
            offset: opts.offset,
            play: opts.play.take().unwrap_or(NestPlay::Master),
        };
        let host = self
            .project
            .part(part)
            .with_context(|| format!("no part {part}"))?
            .nest;
        self.project.check_place(nest, host)?;
        // The block lasts the seconds of its subproject in each of its places.
        let (name, end) = (held.name.clone(), held.length);
        let block = Clip { start: opts.start, ..Clip::new(0, content.clone()) };
        let length = Pace::all(&self.project, part, &block)
            .iter()
            .map(|pace| pace.after_start(end))
            .reduce(f64::max)
            .unwrap_or(end - opts.offset);
        Ok((content, length.max(1e-3), name))
    }
    pub fn clip_remove(&mut self, id: Id) -> Result<()> {
        self.edit(|p| {
            if let Some((part, index)) = p.find_cue_clip(id) {
                p.part_in(part)?.cues.remove(index);
                return Ok(());
            }
            let (part, index) = p.find_clip(id).with_context(|| format!("no clip {id}"))?;
            p.part_in(part)?.clips.remove(index);
            Ok(())
        })
    }
    /// The content of a custom clip, as it is saved.
    pub fn clip_custom(&self, id: Id) -> Result<&CustomContent> {
        let clip = self.project.need_clip(id)?;
        match &clip.content {
            ClipContent::Custom(custom) => Ok(custom),
            other => bail!("clip {id} is a {} clip, not a custom one", other.kind()),
        }
    }
    /// Replace what a custom clip's kind compiled: data, media, sound and
    /// signals together, as one edit.
    pub fn clip_set_custom(&mut self, id: Id, set: CustomSet) -> Result<()> {
        let data = set.data.context("a custom clip is set with its `data`")?;
        data.check_size()?;
        let version = set.version.map(|v| custom_version(Some(v))).transpose()?;
        if set.offset.is_some_and(|o| !o.is_finite()) {
            bail!("a clip's offset is a number");
        }
        let signals = check_signals(set.signals)?;
        self.edit(|p| {
            let clip = p.clip_in(id)?;
            let ClipContent::Custom(custom) = &mut clip.content else {
                bail!("clip {id} is a {} clip, not a custom one", clip.content.kind());
            };
            custom.data = data;
            custom.media = set.media;
            custom.sound = set.sound;
            custom.signals = signals;
            custom.version = version.unwrap_or(custom.version);
            custom.timeline = set.timeline.unwrap_or(custom.timeline);
            custom.offset = set.offset.unwrap_or(custom.offset);
            Ok(())
        })
    }
    pub fn clip_notes(&self, id: Id) -> Result<&Notes> {
        Ok(self.project.midi(id)?.0)
    }
    /// The controller, pitch wheel and pressure moves of a MIDI clip.
    pub fn clip_controls(&self, id: Id) -> Result<&[Control]> {
        Ok(self.project.midi(id)?.1)
    }
    pub fn clip_set_controls(&mut self, id: Id, new: Vec<Control>) -> Result<()> {
        let new = check_controls(new)?;
        self.edit(|p| {
            match &mut p
                .clip_mut(id)
                .with_context(|| format!("no clip {id}"))?
                .content
            {
                ClipContent::Midi { controls, .. } => {
                    *controls = new;
                    Ok(())
                }
                ClipContent::Audio { .. } => bail!("clip {id} is an audio clip"),
                other => bail!("clip {id} is a clip of the kind `{}`", other.kind()),
            }
        })
    }
    /// Replace a MIDI clip's notes, or add to them when `append` is set.
    pub fn clip_set_notes(&mut self, id: Id, new: Vec<Note>, append: bool) -> Result<()> {
        check_notes(&new)?;
        self.edit(|p| {
            super::notes::edit_notes(p, id, |notes| {
                let mut all = if append { notes.to_vec() } else { Vec::new() };
                all.extend(new);
                // A list sent back whole with a few notes changed shares
                // the rest with the clip before it, and with the undo
                // history.
                notes.assign(sorted(all));
                Ok(())
            })
        })
    }

    /// Make one change of clip `id`: the model's part of the session's
    /// `clip_set`. The session reads the sound file of a `File` change
    /// first, and sets the fields of how a clip plays itself.
    pub fn clip_set(&mut self, id: Id, change: ClipChange) -> Result<()> {
        // A stack is checked before the edit: its kinds are the document's.
        let change = match change {
            ClipChange::Modifiers(stack) => ClipChange::Modifiers(self.check_stack(stack)?),
            change => change,
        };
        self.edit(|p| {
            // A clip off the timeline has no `start` there.
            let cue = p.find_cue_clip(id).is_some();
            match change {
                ClipChange::Start(_) if cue => bail!("a clip off the timeline starts at 0"),
                ClipChange::Part(to) if cue => {
                    move_cue(p, id, to)?;
                    return Ok(());
                }
                ClipChange::Part(to) => return move_clip(p, id, to),
                _ => {}
            }
            let key = change.key();
            let c = p.clip_in(id)?;
            match (change, &mut c.content) {
                (ClipChange::Name(name), _) => c.name = name,
                (ClipChange::Start(start), _) => c.start = finite("clip start", start)?.max(0.0),
                (ClipChange::Length(length), _) => {
                    if !length.is_finite() || length <= 0.0 {
                        bail!("clip length must be above 0");
                    }
                    check_clip_beat("the end of the clip", length)?;
                    c.length = length;
                }
                (ClipChange::Muted(muted), _) => c.muted = muted,
                (ClipChange::Meta(meta), _) => c.meta = meta,
                (ClipChange::File(path), ClipContent::Audio { file, .. }) => *file = path,
                (ClipChange::Offset(new), ClipContent::Audio { offset, .. }) => *offset = new.max(0.0),
                // Slipping a custom clip: where it starts in its data.
                (ClipChange::Offset(new), ClipContent::Custom(custom)) => custom.offset = finite("offset", new)?,
                (ClipChange::Gain(new), ClipContent::Audio { gain, .. }) => *gain = new.clamp(-120.0, 24.0),
                (ClipChange::FadeIn(beats), ClipContent::Audio { .. }) => c.fade_in = check_fade(beats)?,
                (ClipChange::FadeOut(beats), ClipContent::Audio { .. }) => c.fade_out = check_fade(beats)?,
                (ClipChange::FadeInCurve(curve), ClipContent::Audio { .. }) => c.fade_in_curve = check_fade_curve(curve)?,
                (ClipChange::FadeOutCurve(curve), ClipContent::Audio { .. }) => c.fade_out_curve = check_fade_curve(curve)?,
                (ClipChange::Modifiers(stack), ClipContent::Midi { .. }) => c.stack = stack,
                (ClipChange::Comp(comp), ClipContent::Midi { .. }) => c.comp = comp,
                _ => bail!("{} clips have no settable field `{key}`", c.content.kind()),
            }
            Ok(())
        })
    }

    /// Make every clip that refers to a file outside the project the
    /// project's own (`:collect`): the next save writes their files into
    /// its folder. Returns how many. `is_file` says whether a clip's file
    /// is there: a clip whose file is not is left as it is.
    pub fn clip_collect(&mut self, is_file: impl Fn(&Path) -> bool) -> usize {
        let count = self.project.collect_clips(is_file);
        if count > 0 {
            self.undo.touched = true;
            self.dirty = true;
        }
        count
    }

    /// Copy a clip, from the timeline or from the cues, into a part's cues,
    /// with its `meta`. Returns the copy's id.
    pub fn clip_to_cues(&mut self, id: Id, part: Id) -> Result<Id> {
        let clip = self
            .project
            .clip(id)
            .with_context(|| format!("no clip {id}"))?;
        let mut copy = (**clip).clone();
        copy.start = 0.0;
        copy.id = self.new_id();
        let copy_id = copy.id;
        self.edit(|p| {
            check_clip_part(p, part)?;
            let t = p
                .part_mut(part)
                .with_context(|| format!("no part {part}"))?;
            t.cues.push(Arc::new(copy));
            Ok(copy_id)
        })
    }
}

/// The master part of `p` and a folder have no clips.
pub fn check_clip_part(p: &Project, part: Id) -> Result<()> {
    if part == p.master.id() {
        bail!("the master part has no clips: put them on a part");
    }
    if let Some(folder) = p.part(part).filter(|t| t.is_folder()) {
        bail!("{} is a folder, which holds parts and no clips: put the clip on a part in it", folder.name);
    }
    Ok(())
}

/// The checks of a new clip's timing, fades, stretch and loop.
fn check_clip_opts(kind: ClipKind, opts: &ClipOpts, length: f64) -> Result<()> {
    if !length.is_finite() || length <= 0.0 || !opts.start.is_finite() || opts.start < 0.0 {
        bail!("clips need a start of at least 0 and a length above 0");
    }
    check_clip_beat("the end of the clip", length)?;
    check_fade(opts.fade_in)?;
    check_fade(opts.fade_out)?;
    check_fade_curve(opts.fade_in_curve)?;
    check_fade_curve(opts.fade_out_curve)?;
    if kind == ClipKind::Midi && (opts.fade_in > 0.0 || opts.fade_out > 0.0) {
        bail!("only audio clips fade");
    }
    if kind != ClipKind::Midi && !opts.modifiers.is_empty() {
        bail!("only MIDI clips have modifiers");
    }
    let stretch = opts.stretch.unwrap_or(1.0);
    check_playing(kind.clone(), stretch, opts.pitch, opts.source_tempo)?;
    check_warp(kind, &opts.warp)?;
    if let Some(length) = opts.loop_length {
        crate::model::check_loop_length(length)?;
    }
    if !opts.loop_start.is_finite() {
        bail!("loop_start is {}, not a number", opts.loop_start);
    }
    Ok(())
}

/// The playing take of lane `lane` of part `t`, for a new clip of `kind`.
fn take_on_lane(t: &crate::model::Part, lane: LaneId, kind: &str) -> Result<TakeId> {
    let lane = t.clip_lane(lane).with_context(|| format!("no lane {lane} on {}", t.name))?;
    if lane.kind.as_str() != kind {
        bail!("lane {} holds {} clips, not {kind} clips", lane.name, lane.kind.as_str());
    }
    Ok(lane.active)
}

/// A new clip, from its options and its content.
fn build_clip(
    id: Id,
    kind: ClipKind,
    opts: ClipOpts,
    content: ClipContent,
    default_name: String,
    length: f64,
    source: Option<std::path::PathBuf>,
) -> Clip {
    Clip {
        timebase: opts.timebase.filter(|_| kind == ClipKind::Audio),
        stretch: opts.stretch.map_or_else(crate::model::Factor::default, crate::model::Factor),
        pitch: opts.pitch,
        stretch_mode: opts.stretch_mode,
        source_tempo: opts.source_tempo.filter(|_| kind == ClipKind::Audio),
        warp: opts.warp,
        lost: opts.lost,
        formants: opts.formants,
        looped: opts.looped && opts.loop_length.is_some(),
        loop_length: opts.loop_length,
        loop_start: opts.loop_start,
        comp: opts.comp.filter(|_| kind == ClipKind::Midi),
        name: opts.name.unwrap_or(default_name),
        // A clip off the timeline starts at 0 whatever `start` says.
        start: if opts.cue { 0.0 } else { opts.start },
        length,
        fade_in: opts.fade_in,
        fade_out: opts.fade_out,
        fade_in_curve: opts.fade_in_curve,
        fade_out_curve: opts.fade_out_curve,
        meta: opts.meta,
        source,
        stack: opts.modifiers,
        takes: opts.takes.map(Arc::new),
        ..Clip::new(id, content)
    }
}

/// The version of a custom clip's data: 1 when not said.
fn custom_version(version: Option<u32>) -> Result<Version> {
    match version {
        None => Ok(Version::ONE),
        Some(n) => Version::try_from(i64::from(n)).map_err(|_| anyhow::anyhow!("the version of a kind's data counts from 1")),
    }
}

fn check_signals(signals: Vec<Signal>) -> Result<Arc<[Signal]>> {
    if signals.iter().any(|s| !s.at.is_finite()) {
        bail!("a signal happens at a number of beats or seconds");
    }
    Ok(signals.into())
}

patch! {
    /// What `paw.api.clip_set` changes in a clip: each field as `clip_get`
    /// gives it, and what is left out stays. Nil clears a field that has a
    /// default (`clip_set(id, "loop_length", nil)`), and is refused for the
    /// others.
    #[schemars(rename = "ClipChanges")]
    pub struct ClipPatch => ClipChange, "clips have no settable field" {
        /// Beats an audio clip fades in over.
        "fade_in" fade_in: f64 => FadeIn value,
        /// Beats an audio clip fades out over.
        "fade_out" fade_out: f64 => FadeOut value,
        /// The shape of the fade in of an audio clip, from -1 (fast at the
        /// start) to 1 (slow at the start); 0 is a straight line.
        "fade_in_curve" fade_in_curve: f64 => FadeInCurve value,
        /// The shape of the fade out of an audio clip, from -1 (fast at the
        /// end) to 1 (slow at the end); 0 is a straight line.
        "fade_out_curve" fade_out_curve: f64 => FadeOutCurve value,
        /// The sound file of an audio clip: another take of it.
        #[schemars(with = "Option<String>")]
        "file" file: PathBuf => File value,
        /// An audio clip keeps the formants of the voice when it is shifted.
        "formants" formants: bool => Formants value,
        /// The gain of an audio clip in dB, from -120 to 24.
        "gain" gain: f64 => Gain value,
        /// The length of the clip in beats.
        "length" length: f64 => Length value,
        /// The clip repeats over its length.
        "loop" looped: bool => Loop value,
        /// Beats of one repeat; nil for the clip's content.
        "loop_length" loop_length: f64 => LoopLength clear,
        /// Where a repeat starts in the clip's content, in beats.
        "loop_start" loop_start: f64 => LoopStart clear,
        #[schemars(extend("x-teal" = "Meta"))]
        "meta" meta: Map<String, Value> => Meta default,
        /// The modifiers of a MIDI clip, top to bottom. Nil or an empty list
        /// takes all of them away.
        "modifiers" modifiers: Stack => Modifiers default,
        /// The clip is silent.
        "muted" muted: bool => Muted value,
        /// The name of the clip.
        "name" name: String => Name value,
        /// Where an audio clip starts in its file, in seconds, or where a
        /// clip of another kind starts in its content.
        "offset" offset: f64 => Offset value,
        /// Move the clip to the end of this part.
        "part" part: Id => Part value,
        /// Semitones an audio clip is shifted by.
        "pitch" pitch: f64 => Pitch clear,
        /// The tempo that an audio clip was recorded at.
        "source_tempo" source_tempo: f64 => SourceTempo clear,
        /// Where the clip starts on the timeline, in beats.
        "start" start: f64 => Start value,
        /// How many times its length an audio clip is stretched to.
        "stretch" stretch: f64 => Stretch clear,
        "stretch_mode" stretch_mode: StretchMode => StretchMode value,
        "timebase" timebase: Timebase => Timebase value,
        /// The markers of an audio clip; the `beat` of each is not read.
        #[schemars(with = "Option<Vec<WarpView>>")]
        "warp" warp: Vec<WarpMarker> => Warp default,
        /// The comp that a MIDI clip is a piece of: the id of the clip that
        /// the comp cut. Nil for a clip of no comp.
        "comp" comp: Id => Comp clear,
    }
}

/// A warp marker of an audio clip: moments of its file in seconds; in a
/// clip's view, with the `beat` it plays on.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "WarpMarker")]
pub struct WarpView {
    pub source: f64,
    pub target: f64,
    pub beat: f64,
}

impl ClipChange {
    /// A change of how a clip plays: the session sets it
    /// (`Session::set_playing`), as it needs the sound file and the tempo.
    pub fn is_playing(&self) -> bool {
        matches!(
            self,
            Self::Formants(_)
                | Self::Loop(_)
                | Self::LoopLength(_)
                | Self::LoopStart(_)
                | Self::Pitch(_)
                | Self::SourceTempo(_)
                | Self::Stretch(_)
                | Self::StretchMode(_)
                | Self::Timebase(_)
                | Self::Warp(_)
        )
    }

    /// Clip `clip`, on part `part`, already holds what the change gives:
    /// setting it would change nothing, and makes no undo step.
    #[expect(clippy::float_cmp, reason = "an edit that gives the value that a clip has makes no change")]
    pub fn holds(&self, clip: &Clip, part: Option<Id>) -> bool {
        // A field that does not apply to the kind of the clip is never
        // held: setting it gives the error of its kind.
        let audio = match &clip.content {
            ClipContent::Audio { file, offset, gain, .. } => Some((file, *offset, *gain)),
            _ => None,
        };
        let midi = matches!(clip.content, ClipContent::Midi { .. });
        match self {
            Self::Name(name) => clip.name == *name,
            Self::Start(start) => clip.start == *start,
            Self::Length(length) => clip.length == *length,
            Self::Muted(muted) => clip.muted == *muted,
            Self::Meta(meta) => clip.meta == *meta,
            Self::Part(to) => part == Some(*to),
            Self::File(path) => audio.is_some_and(|(file, ..)| file == path),
            // A nest clip reads its offset and keeps it: the same value is
            // no change, and another one gives the error of its kind.
            Self::Offset(offset) => match &clip.content {
                ClipContent::Audio { offset: held, .. } | ClipContent::Nest { offset: held, .. } => held == offset,
                ClipContent::Custom(custom) => custom.offset == *offset,
                ClipContent::Midi { .. } => false,
            },
            Self::Gain(gain) => audio.is_some_and(|(.., held)| held == *gain),
            Self::FadeIn(beats) => audio.is_some() && clip.fade_in == *beats,
            Self::FadeOut(beats) => audio.is_some() && clip.fade_out == *beats,
            Self::FadeInCurve(curve) => audio.is_some() && clip.fade_in_curve == *curve,
            Self::FadeOutCurve(curve) => audio.is_some() && clip.fade_out_curve == *curve,
            Self::Loop(on) => clip.looped == *on,
            Self::LoopLength(beats) => clip.loop_length == *beats,
            Self::LoopStart(beats) => clip.loop_start == beats.unwrap_or(0.0),
            Self::Formants(on) => audio.is_some() && clip.formants == *on,
            Self::Pitch(semitones) => audio.is_some() && clip.pitch == semitones.unwrap_or(0.0),
            Self::Stretch(ratio) => audio.is_some() && clip.stretch.0 == ratio.unwrap_or(1.0),
            Self::StretchMode(mode) => audio.is_some() && clip.stretch_mode == *mode,
            Self::SourceTempo(bpm) => audio.is_some() && clip.source_tempo == *bpm,
            Self::Timebase(timebase) => audio.is_some() && clip.timebase.unwrap_or_default() == *timebase,
            Self::Modifiers(stack) => midi && clip.stack == *stack,
            Self::Comp(comp) => midi && clip.comp == *comp,
            // A change keeps no beat of a marker, so it cannot compare a
            // list with the view: a list of markers is always set.
            Self::Warp(_) => false,
        }
    }
}

/// Move clip `id`, on the timeline, to the end of part `to`.
fn move_clip(p: &mut Project, id: Id, to: Id) -> Result<()> {
    let (from, index) = p.find_clip(id).with_context(|| format!("no clip {id}"))?;
    check_clip_part(p, to)?;
    if p.part(to).is_none() {
        bail!("no part {to}");
    }
    let clip = p
        .part_mut(from)
        .context("the clip's part was found")?
        .clips
        .remove(index);
    let clips = &mut p.part_mut(to).context("the part was found")?.clips;
    clips.push(clip);
    let at = clips.len() - 1;
    p.found_clip(id, to, at);
    Ok(())
}

/// Move a cue clip to another part's cues: false when `id` is not one.
fn move_cue(p: &mut Project, id: Id, to: Id) -> Result<bool> {
    let Some((from, index)) = p.find_cue_clip(id) else {
        return Ok(false);
    };
    check_clip_part(p, to)?;
    if p.part(to).is_none() {
        bail!("no part {to}");
    }
    let clip = p.part_in(from)?.cues.remove(index);
    p.part_in(to)?.cues.push(clip);
    Ok(true)
}

/// Check how a new clip of `kind` is to play.
#[expect(clippy::float_cmp, reason = "a stretch of one and a pitch of zero are the values of a clip that is not changed")]
pub(crate) fn check_playing(
    kind: ClipKind,
    stretch: f64,
    pitch: f64,
    source_tempo: Option<f64>,
) -> Result<()> {
    if kind != ClipKind::Audio && (stretch != 1.0 || pitch != 0.0) {
        bail!("only audio clips are stretched or shifted");
    }
    check_ratio(stretch)?;
    check_pitch(pitch)?;
    if let Some(bpm) = source_tempo {
        check_tempo(bpm)?;
    }
    Ok(())
}

pub fn check_ratio(ratio: f64) -> Result<f64> {
    let (lo, hi) = RATIO_RANGE;
    if !(lo..=hi).contains(&ratio) {
        bail!("a clip is stretched to between {lo} and {hi} times its length, not {ratio}");
    }
    Ok(ratio)
}

pub fn check_pitch(semitones: f64) -> Result<f64> {
    if !semitones.is_finite() || semitones.abs() > PITCH_RANGE {
        bail!("a clip is shifted by at most {PITCH_RANGE} semitones either way, not {semitones}");
    }
    Ok(semitones)
}

pub fn check_tempo(bpm: f64) -> Result<f64> {
    if !(1.0..=999.0).contains(&bpm) {
        bail!("a tempo is between 1 and 999, not {bpm}");
    }
    Ok(bpm)
}

/// Check an audio clip's warp markers: in order of their moments of the
/// file, and of where they play them.
pub fn check_warp(kind: ClipKind, warp: &[WarpMarker]) -> Result<()> {
    if kind != ClipKind::Audio && !warp.is_empty() {
        bail!("only audio clips have warp markers");
    }
    for m in warp {
        if !m.source.is_finite() || !m.target.is_finite() || m.source < 0.0 {
            bail!("a warp marker is a moment of the file from 0 on, and where it plays");
        }
    }
    if warp
        .windows(2)
        .any(|w| w[1].source <= w[0].source || w[1].target <= w[0].target)
    {
        bail!("warp markers follow each other in the file and where they play it");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::PartOpts;

    /// A document with one part, and the part's id.
    fn one_part() -> (Document, Id) {
        let mut doc = Document::default();
        let part = doc.part_add(PartOpts::default()).unwrap();
        (doc, part)
    }

    #[test]
    fn a_new_clip_goes_on_the_lane_of_its_kind_and_a_lane_of_another_kind_is_refused() {
        let (mut doc, part) = one_part();
        let notes = doc.clip_add(part, ClipOpts::default(), None, |_| unreachable!()).unwrap();
        let audio = ClipOpts { file: Some("/sounds/take.wav".into()), ..ClipOpts::default() };
        let sound = doc.clip_add(part, audio, None, |_| Ok(4.0)).unwrap();
        let lanes: Vec<_> = doc.project.part(part).unwrap().clip_lanes().cloned().collect();
        let kinds: Vec<&str> = lanes.iter().map(|l| l.kind.as_str()).collect();
        assert_eq!(kinds, ["midi", "audio"]);
        assert_eq!(doc.project.clip(notes).unwrap().take, Some(lanes[0].active));
        assert_eq!(doc.project.clip(sound).unwrap().take, Some(lanes[1].active));
        let on_notes = ClipOpts { lane: Some(lanes[0].id), ..ClipOpts::default() };
        let again = doc.clip_add(part, on_notes, None, |_| unreachable!()).unwrap();
        assert_eq!(doc.project.clip(again).unwrap().take, Some(lanes[0].active));
        let wrong = ClipOpts { file: Some("/sounds/b.wav".into()), lane: Some(lanes[0].id), ..ClipOpts::default() };
        let err = doc.clip_add(part, wrong, None, |_| Ok(4.0)).unwrap_err().to_string();
        assert_eq!(err, "lane Notes holds midi clips, not audio clips");
        let err = doc.clip_add(part, ClipOpts { lane: Some(LaneId::new(999)), ..ClipOpts::default() }, None, |_| unreachable!());
        assert_eq!(err.unwrap_err().to_string(), "no lane 999 on Part 1");
    }

    #[test]
    fn an_audio_clip_is_as_long_as_its_sound_file_says() {
        let (mut doc, part) = one_part();
        let opts = ClipOpts { file: Some("/sounds/take.wav".into()), ..ClipOpts::default() };
        let id = doc.clip_add(part, opts, None, |_| Ok(4.0)).unwrap();
        // Four seconds at the default 120 BPM.
        assert_eq!(doc.project.clip(id).unwrap().length, 8.0);
    }

    #[test]
    fn collect_leaves_a_clip_whose_file_is_not_there() {
        let (mut doc, part) = one_part();
        let mut add = |name: &str| {
            let id = doc.clip_add(part, ClipOpts::default(), None, |_| unreachable!()).unwrap();
            let clip = doc.project.clip_mut(id).unwrap();
            clip.source = Some(format!("/clips/{name}.midi2").into());
            id
        };
        let (there, gone) = (add("there"), add("gone"));
        let taken = doc.clip_collect(|file| file.ends_with("there.midi2"));
        assert_eq!(taken, 1);
        assert_eq!(doc.project.clip(there).unwrap().source, None, "the clip whose file is there is the project's own");
        assert!(doc.project.clip(gone).unwrap().source.is_some(), "the clip whose file is gone still refers to it");
    }

    #[test]
    fn a_clip_is_refused_a_length_past_a_million_beats_and_a_start_that_is_not_a_number() {
        let (mut doc, part) = one_part();
        let id = doc.clip_add(part, ClipOpts::default(), None, |_| unreachable!()).unwrap();
        let error = doc.clip_set(id, ClipChange::Length(1e12)).unwrap_err();
        assert!(error.to_string().contains("a million beats"), "{error}");
        for start in [f64::INFINITY, f64::NAN] {
            let error = doc.clip_set(id, ClipChange::Start(start)).unwrap_err();
            assert!(error.to_string().contains("finite"), "{error}");
        }
        assert_eq!(doc.project.clip(id).unwrap().start, 0.0);
    }
}
