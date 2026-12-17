//! The view of a clip that `paw.api.clip_get`, `clip_list` and `cue_list`
//! give, and what the row of a part shows of a clip. Each field of the view
//! is filled here: from the clip, from the state of its bake and from the
//! sound that its recording lost.

use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::{Map, Value};

use super::Session;
use super::file_check::FileCheck;
use crate::bake::scheduler::Status;
use crate::document::WarpView;
use crate::model::{Clip, ClipContent, Id, NestPlay, StretchMode, Timebase};
use crate::stretched::Key;
use crate::warp;

/// What the row of a part shows of a clip besides the clip's own fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ClipShown {
    /// Its file is not there.
    pub offline: bool,
    /// Its sound is still made after a change of its stretch.
    pub stretching: bool,
    /// It is an instance of a link.
    pub linked: bool,
    /// The beat of the song of each warp marker.
    pub warps: Vec<f64>,
    /// Where it plays sound that its recording lost: beats of the song, a
    /// start and an end.
    pub lost: Vec<(f64, f64)>,
}

/// Sound that a recording lost, where an audio clip plays it: seconds of
/// its file, and the beats of the song where the clip plays them.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "LostSound")]
pub(crate) struct LostView {
    start: f64,
    #[serde(rename = "end")]
    stop: f64,
    beat: f64,
    beat_end: f64,
}

/// `paw.api.clip_get(id)` and each entry of `clip_list`, without the notes.
/// MIDI clips have `note_count`, `control_count` and the stamps, which
/// change when the notes or controls do; audio clips have `file` and how
/// they play it, and `edits`, the number of edits. What does not apply to
/// its kind is left out.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "Clip")]
pub(crate) struct ClipView<'a> {
    id: Id,
    name: &'a str,
    start: f64,
    length: f64,
    muted: bool,
    #[schemars(extend("x-teal" = "ClipKind"))]
    kind: &'a str,
    part: Id,
    /// The take of the part's lane that the clip is on. A cue keeps the
    /// take of the clip that it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    take: Option<crate::model::TakeId>,
    #[schemars(extend("x-teal" = "Meta"))]
    meta: &'a Map<String, Value>,
    #[serde(rename = "loop")]
    looped: bool,
    loop_start: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    loop_length: Option<f64>,
    /// The comp that a MIDI clip is a piece of.
    #[serde(skip_serializing_if = "Option::is_none")]
    comp: Option<Id>,
    /// The takes of a clip that has more than one: their names and which
    /// plays, without what they hold (`paw.api.clip_take`).
    #[serde(skip_serializing_if = "Option::is_none")]
    takes: Option<crate::model::takes::TakesView<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cue: Option<bool>,
    // A MIDI clip's.
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'a Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<&'a Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    control_count: Option<usize>,
    /// Changes whenever the notes do (`model::Notes::stamp`).
    #[serde(skip_serializing_if = "Option::is_none")]
    stamp: Option<u64>,
    /// The same for the controller moves.
    #[serde(skip_serializing_if = "Option::is_none")]
    control_stamp: Option<u64>,
    /// A linked clip's link, and how many clips it has (`link_count` only
    /// from `clip_get`).
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link_count: Option<usize>,
    /// A MIDI clip's modifiers, top to bottom (`model/modifiers.rs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    modifiers: Option<&'a [crate::model::Modifier]>,
    // An audio clip's.
    #[serde(skip_serializing_if = "Option::is_none")]
    edits: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gain: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fade_in: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fade_out: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fade_in_curve: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fade_out_curve: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timebase: Option<Timebase>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stretch: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pitch: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stretch_mode: Option<StretchMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_tempo: Option<f64>,
    // How its stretch stands (`Session::note_stretching`).
    #[serde(skip_serializing_if = "Option::is_none")]
    stretching: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    made: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stale: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bent: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    formants: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warp: Option<Vec<WarpView>>,
    /// The sound that a recording lost, in the part of the file that the
    /// clip plays: silence is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    lost: Option<Vec<LostView>>,
    // A nest clip's: the subproject it places and what it plays of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    nest: Option<crate::model::NestId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    play: Option<NestPlay>,
}

/// A hash of a clip's controller moves, as a number Lua holds exactly.
fn control_stamp(controls: &[crate::model::Control]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for control in controls {
        control.start.to_bits().hash(&mut hash);
        control.value.to_bits().hash(&mut hash);
        control.key.hash(&mut hash);
        control.what.hash(&mut hash);
    }
    hash.finish() >> 11
}

impl<'a> ClipView<'a> {
    pub(crate) fn is_muted(&self) -> bool {
        self.muted
    }

    /// The clip has more than one take.
    pub(crate) fn has_takes(&self) -> bool {
        self.takes.is_some()
    }

    /// The clip is a MIDI clip with moves of controllers.
    pub(crate) fn has_controls(&self) -> bool {
        self.control_count.is_some_and(|count| count > 0)
    }

    /// The view of `c` on `part` from its own fields alone.
    fn of(c: &'a Clip, part: Id, files: &FileCheck) -> Self {
        let mut v = ClipView {
            id: c.id,
            name: &c.name,
            start: c.start,
            length: c.length,
            muted: c.muted,
            kind: c.content.kind(),
            part,
            take: c.take,
            meta: &c.meta,
            looped: c.looped,
            loop_start: c.loop_start,
            loop_length: c.loop_length,
            comp: c.comp,
            takes: c.takes.as_deref().map(crate::model::takes::ClipTakes::view),
            cue: None,
            source: None,
            offline: None,
            origin: None,
            note_count: None,
            control_count: None,
            stamp: None,
            control_stamp: None,
            link: None,
            link_count: None,
            modifiers: None,
            edits: None,
            file: None,
            offset: None,
            gain: None,
            fade_in: None,
            fade_out: None,
            fade_in_curve: None,
            fade_out_curve: None,
            timebase: None,
            stretch: None,
            pitch: None,
            stretch_mode: None,
            source_tempo: None,
            stretching: None,
            made: None,
            preview: None,
            stale: None,
            bent: None,
            formants: None,
            warp: None,
            lost: None,
            nest: None,
            play: None,
        };
        match &c.content {
            ClipContent::Midi { notes, controls } => {
                if let Some(source) = &c.source {
                    v.source = Some(source);
                    if !files.is_file(source) {
                        v.offline = Some(true);
                    }
                }
                v.origin = c.origin.as_deref();
                v.note_count = Some(notes.len());
                v.control_count = Some(controls.len());
                v.stamp = Some(notes.stamp());
                v.control_stamp = Some(control_stamp(controls));
                v.modifiers = Some(&c.stack.0);
            }
            ClipContent::Audio { file, offset, gain, edits } => {
                if !edits.is_empty() {
                    v.edits = Some(edits.len());
                }
                // Its file is not there: the clip is silent until it is relinked.
                if !files.is_file(file) {
                    v.offline = Some(true);
                }
                v.file = Some(file);
                v.offset = Some(*offset);
                v.gain = Some(*gain);
                v.fade_in = Some(c.fade_in);
                v.fade_out = Some(c.fade_out);
                v.fade_in_curve = Some(c.fade_in_curve);
                v.fade_out_curve = Some(c.fade_out_curve);
                v.timebase = Some(c.timebase.unwrap_or_default());
                v.stretch = Some(c.stretch.0);
                v.pitch = Some(c.pitch);
                v.stretch_mode = Some(c.stretch_mode);
                v.source_tempo = c.source_tempo;
            }
            ClipContent::Nest { nest, offset, play } => {
                v.nest = Some(*nest);
                v.offset = Some(*offset);
                v.play = Some(*play);
            }
            ClipContent::Custom(_) => {}
        }
        v
    }
}

impl Session {
    pub(crate) fn clip_view(&self, id: Id) -> Result<ClipView<'_>> {
        if let Some((part, index)) = self.doc.project.find_cue_clip(id)
            && let Some(cue) = self.doc.project.part(part).and_then(|p| p.cues.get(index))
        {
            let mut view = ClipView::of(cue, part, self.files_there.after(self.doc.changes(), self.clock.now));
            view.cue = Some(true);
            view.link = self.doc.project.link_name(cue);
            return Ok(view);
        }
        let (part, clip) = self.doc.project.need_clip_on_lane(id)?;
        let mut view = ClipView::of(clip, part, self.files_there.after(self.doc.changes(), self.clock.now));
        self.note_stretching(clip, &mut view);
        self.note_lost(clip, &mut view);
        view.link = self.doc.project.link_name(clip);
        view.link_count = clip.link.as_ref().map(|link| self.doc.project.link_count(link.of));
        Ok(view)
    }

    /// A part's clips off the timeline, without their notes.
    pub(crate) fn cue_list(&self, part: Id) -> Result<Vec<ClipView<'_>>> {
        let t = self
            .doc.project
            .part(part)
            .with_context(|| format!("no part {part}"))?;
        Ok(t.cues
            .iter()
            .map(|c| {
                let mut view = ClipView::of(c, part, self.files_there.after(self.doc.changes(), self.clock.now));
                view.cue = Some(true);
                view.link = self.doc.project.link_name(c);
                view
            })
            .collect())
    }

    /// What the row of `part` shows of the clip `c` besides its own
    /// fields, read as `clip_list` reads it.
    pub(crate) fn clip_shown(&self, c: &Clip, part: Id) -> ClipShown {
        let view = self.listed_view(c, part);
        ClipShown {
            offline: view.offline == Some(true),
            stretching: view.stretching == Some(true),
            linked: view.link.is_some(),
            warps: view.warp.iter().flatten().map(|warp| warp.beat).collect(),
            lost: view.lost.iter().flatten().map(|lost| (lost.beat, lost.beat_end)).collect(),
        }
    }

    /// A clip of the part `part` as `clip_list` gives it.
    pub(super) fn listed_view<'a>(&'a self, c: &'a Clip, part: Id) -> ClipView<'a> {
        let mut view = ClipView::of(c, part, self.files_there.after(self.doc.changes(), self.clock.now));
        view.link = self.doc.project.link_name(c);
        self.note_stretching(c, &mut view);
        self.note_lost(c, &mut view);
        view
    }

    /// Note on a clip's description that its version is still being made
    /// (and plays a rough `preview` until its bake starts), and where its
    /// warp markers are, as beats of the song.
    fn note_stretching(&self, clip: &Clip, view: &mut ClipView<'_>) {
        let map = self.doc.project.tempo_map();
        let key = Key::of(clip, self.engine.stream.info.sample_rate, map, &self.sounds.sources);
        if let Some(key) = key.as_ref() {
            // A file with no hash in the bakes yet waits for it, as a bake
            // waits to start: also when the hash came this turn, and the
            // next poll of the bakes asks for the bake.
            let status = match self.sounds.audio.renders.status(key) {
                Status::Unknown if self.sounds.audio.upkeep.unhashed.contains(&key.file) => Status::Waiting,
                status => status,
            };
            if matches!(status, Status::Waiting | Status::Held | Status::Running) {
                // Played as far as it is made: how far that is.
                view.stretching = Some(true);
                view.made = Some(self.sounds.audio.renders.progress(key));
            }
            if matches!(status, Status::Waiting | Status::Held) {
                view.preview = Some(true);
            }
            if status != Status::Ready && self.sounds.audio.upkeep.stale.contains(key) {
                view.stale = Some(true);
            }
        }
        if warp::is_bent(clip, map) {
            view.bent = Some(true);
        }
        if clip.formants {
            view.formants = Some(true);
        }
        if !clip.warp.is_empty() {
            view.warp = Some(
                clip.warp
                    .iter()
                    .map(|m| WarpView {
                        source: m.source,
                        target: m.target,
                        beat: warp::beat_of(clip, map, m.source),
                    })
                    .collect(),
            );
        }
    }

    /// Put in `view` the sound that `clip` lost while it recorded, where
    /// the clip plays it: each stretch that the clip plays a part of, cut
    /// to what it plays.
    fn note_lost(&self, clip: &Clip, view: &mut ClipView<'_>) {
        let map = self.doc.project.tempo_map();
        let (from, to) = (clip.start, clip.start + clip.length);
        let lost: Vec<LostView> = clip
            .lost
            .iter()
            .filter_map(|gap| {
                let (beat, beat_end) = (crate::warp::beat_of(clip, map, gap.start), crate::warp::beat_of(clip, map, gap.end));
                (beat < to && beat_end > from).then(|| LostView {
                    start: gap.start,
                    stop: gap.end,
                    beat: beat.max(from),
                    beat_end: beat_end.min(to),
                })
            })
            .collect();
        if !lost.is_empty() {
            view.lost = Some(lost);
        }
    }
}
