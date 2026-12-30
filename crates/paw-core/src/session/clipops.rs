//! Operations on audio clips: reverse, a gain on a part and pencil fixes,
//! which go in the clip's edit list (`edits.rs`); glue, which makes a new
//! file; and normalize, which only sets the clip's gain. None touches the
//! file a clip played before, and each is one undo step. Glue and normalize
//! need the whole sound: they run as jobs (`clip_jobs.rs`), and land here.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Map, Value};

use super::files_watch::OwnFile;
use super::Session;
use crate::document::ClipChange;
use crate::model::{AudioEdit, Clip, ClipContent, Id};

/// What `paw.api.clip_reverse` gives: how many edits the clip has.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct ClipEdits {
    pub edits: usize,
}

/// The refusal of a work on audio clips for clip `id`, which plays no audio
/// of its own to change.
fn not_audio(clip: &Clip, id: Id) -> anyhow::Error {
    match &clip.content {
        ClipContent::Custom(custom) if clip.playable().is_some() => anyhow::anyhow!(
            "clip {id} is a clip of the kind `{}`: its audio sound cannot be changed here",
            custom.kind
        ),
        ClipContent::Custom(custom) => anyhow::anyhow!(
            "clip {id} is a clip of the kind `{}` with no audio sound: this works on audio clips",
            custom.kind
        ),
        _ => anyhow::anyhow!("clip {id} is a MIDI clip: this works on audio clips"),
    }
}

/// How many seconds of its sound an audio clip of `project` plays, from
/// `offset`.
pub(super) fn played_seconds(project: &crate::model::Project, clip: &Clip, offset: f64) -> f64 {
    // Its real extent in time, by the tempo map, in seconds of the file.
    let map = project.tempo_map();
    let warp = crate::warp::of(clip, map).unwrap_or_else(|| crate::warp::Warp::even(1.0));
    let played = map.seconds_between(clip.start, clip.start + clip.length);
    warp.inverse(warp.forward(offset) + played) - offset
}

impl Session {
    /// The file, offset and gain of an audio clip.
    pub(super) fn audio_clip(&self, id: Id) -> Result<(Arc<Clip>, PathBuf, f64, f64)> {
        let clip = self.doc.project.need_clip(id)?
            .clone();
        let Some(ClipContent::Audio { file, offset, gain, .. }) = clip.playable() else {
            return Err(not_audio(&clip, id));
        };
        let (file, offset, gain) = (file.clone(), *offset, *gain);
        Ok((clip, file, offset, gain))
    }

    /// How many seconds of its sound an audio clip plays, from `offset`.
    pub(super) fn played_seconds(&self, clip: &Clip, offset: f64) -> f64 {
        played_seconds(&self.doc.project, clip, offset)
    }

    /// A new file in the project's media directory, named after a clip.
    pub(super) fn new_media_file(&self, clip: &Clip, what: &str) -> Result<OwnFile> {
        let dir = self.media_dir();
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        Ok(self.files_watch.own().new_wav(&dir, &format!("{}-{what}", super::folder::file_name(&clip.name))))
    }

    /// Play an audio clip backwards: a `reverse` in its edit list (or one
    /// taken away, when it was the last edit), and its offset where the same
    /// samples of the sound is. Its fades change ends too. Gives how many
    /// edits the clip has.
    pub(crate) fn clip_reverse(&mut self, id: Id) -> Result<ClipEdits> {
        let (clip, file, offset, _) = self.audio_clip(id)?;
        let length = self.sounds.audio.length(&file)?;
        let played = self.played_seconds(&clip, offset);
        let back = (length - offset - played).max(0.0);
        let times = self.doc.meta_times();
        let edits = self.doc.edit(|p| {
            let c = p.clip_mut(id).context("the clip went away")?;
            times.reverse(&mut c.meta, c.length);
            let ClipContent::Audio { offset, edits, .. } = &mut c.content else {
                return Err(not_audio(c, id));
            };
            if edits.last() == Some(&AudioEdit::Reverse) {
                edits.pop();
            } else {
                edits.push(AudioEdit::Reverse);
            }
            *offset = back;
            let n = edits.len();
            std::mem::swap(&mut c.fade_in, &mut c.fade_out);
            std::mem::swap(&mut c.fade_in_curve, &mut c.fade_out_curve);
            Ok(n)
        })?;
        Ok(ClipEdits { edits })
    }

    /// What clip `id` keeps in `meta` at a time, for the piece of it
    /// between two of its beats.
    pub(crate) fn clip_meta_piece(&self, id: Id, span: (f64, f64)) -> Result<Map<String, Value>> {
        let clip = self.doc.project.need_clip(id)?;
        let times = self.doc.meta_times();
        let mut meta = times.declared(&clip.meta);
        times.cut(&mut meta, span, clip.length);
        Ok(meta)
    }

    /// Move what clip `id` keeps in `meta` at a time, as its notes moved:
    /// `scale` times as far from its start, then `by` beats later. The clips
    /// of its link have the same notes, so theirs move too. No edit when
    /// nothing moves.
    pub(crate) fn clip_move_times(&mut self, id: Id, by: f64, scale: Option<f64>) -> Result<()> {
        let times = self.doc.meta_times();
        for id in self.doc.project.clips_with_the_notes_of(id) {
            let mut meta = self.doc.project.need_clip(id)?.meta.clone();
            if let Some(k) = scale {
                times.scale(&mut meta, k);
            }
            times.shift(&mut meta, by);
            self.set_moved_meta(id, meta)?;
        }
        Ok(())
    }

    /// Add what clip `next`, which starts after clip `id`, keeps in `meta`
    /// at a time to clip `id`.
    pub(crate) fn clip_join_times(&mut self, id: Id, next: Id) -> Result<()> {
        let (first, next) = (self.doc.project.need_clip(id)?.clone(), self.doc.project.need_clip(next)?.clone());
        let meta = self.joined_meta(&[first, next]);
        self.set_moved_meta(id, meta)
    }

    fn set_moved_meta(&mut self, id: Id, meta: Map<String, Value>) -> Result<()> {
        if self.doc.project.need_clip(id)?.meta == meta {
            return Ok(());
        }
        self.doc.clip_set(id, ClipChange::Meta(meta))
    }

    /// Add an edit to an audio clip's edit list, with its times counted from
    /// where the clip starts in its sound: a gain on a samples, or samples drawn
    /// over its own (a pencil fix). Returns how many edits it has.
    pub(crate) fn clip_edit_add(&mut self, id: Id, mut edit: AudioEdit) -> Result<usize> {
        let (_, _, offset, _) = self.audio_clip(id)?;
        match &mut edit {
            AudioEdit::Reverse => {}
            AudioEdit::Gain { from, to, .. } => {
                *from += offset;
                *to += offset;
            }
            AudioEdit::Pencil { at, .. } => *at += offset,
        }
        crate::model::check_audio_edits(std::slice::from_ref(&edit))?;
        self.doc.edit(|p| {
            let c = p.clip_mut(id).context("the clip went away")?;
            let ClipContent::Audio { edits, .. } = &mut c.content else {
                return Err(not_audio(c, id));
            };
            edits.push(edit);
            Ok(edits.len())
        })
    }

    /// Take away an audio clip's whole edit list: it plays its file again.
    /// Returns how many edits it had.
    pub(crate) fn clip_edits_clear(&mut self, id: Id) -> Result<usize> {
        let (clip, file, offset, _) = self.audio_clip(id)?;
        let Some(ClipContent::Audio { edits, .. }) = clip.playable() else {
            return Ok(0);
        };
        if edits.is_empty() {
            return Ok(0);
        }
        // Where the samples it plays is in the file, with the reverses undone.
        let reversed = edits.iter().filter(|e| **e == AudioEdit::Reverse).count() % 2 == 1;
        let back = if reversed {
            let length = self.sounds.audio.length(&file)?;
            (length - offset - self.played_seconds(&clip, offset)).max(0.0)
        } else {
            offset
        };
        let times = self.doc.meta_times();
        self.doc.edit(|p| {
            let c = p.clip_mut(id).context("the clip went away")?;
            if reversed {
                times.reverse(&mut c.meta, c.length);
            }
            let ClipContent::Audio { offset, edits, .. } = &mut c.content else {
                return Err(not_audio(c, id));
            };
            let n = edits.len();
            edits.clear();
            *offset = back;
            if reversed {
                std::mem::swap(&mut c.fade_in, &mut c.fade_out);
                std::mem::swap(&mut c.fade_in_curve, &mut c.fade_out_curve);
            }
            Ok(n)
        })
    }

    /// Set the gain of clip `id` so that its loudest sample, `peak`, is at
    /// `level` dB, as one edit. Gives the new gain.
    pub(super) fn normalize_land(&mut self, id: Id, level: f64, peak: f32) -> Result<f64> {
        if peak <= 0.0 {
            bail!("clip {id} is silent: there is nothing to bring to a level");
        }
        let gain = (level - paw_engine::gain_to_db(peak)).clamp(-120.0, 24.0);
        self.doc.edit(|p| {
            let c = p.clip_mut(id).context("the clip went away")?;
            let ClipContent::Audio { gain: g, .. } = &mut c.content else {
                return Err(not_audio(c, id));
            };
            *g = gain;
            Ok(())
        })?;
        Ok(gain)
    }

    /// Put one clip that plays `file` in place of `clips` on `part`, as one
    /// edit: what they play together, from the start of the first to the
    /// end of the last, with the name of the first. Gives its id.
    pub(super) fn glue_land(&mut self, part: Id, clips: &[Arc<Clip>], file: &std::path::Path) -> Result<Id> {
        let first = clips.first().context("no clips to glue")?;
        let (start, end) = glue_span(clips);
        let chosen: Vec<Id> = clips.iter().map(|c| c.id).collect();
        let audio = ClipContent::Audio { file: file.to_path_buf(), offset: 0.0, gain: 0.0, edits: Vec::new() };
        let meta = self.joined_meta(clips);
        let glued = Arc::new(Clip {
            name: first.name.clone(),
            start,
            length: end - start,
            meta,
            ..Clip::new(self.doc.new_id(), audio)
        });
        let id = glued.id;
        self.doc.edit(|p| {
            let t = p.part_mut(part).context("the part went away")?;
            let at = t
                .clips
                .iter()
                .position(|c| chosen.contains(&c.id))
                .unwrap_or(t.clips.len());
            t.clips.retain(|c| !chosen.contains(&c.id));
            t.clips.insert(at.min(t.clips.len()), glued);
            Ok(())
        })?;
        Ok(id)
    }
}

impl Session {
    /// The `meta` of the first of `clips` with what the others keep at
    /// their times.
    fn joined_meta(&self, clips: &[Arc<Clip>]) -> Map<String, Value> {
        let mut clips: Vec<&Arc<Clip>> = clips.iter().collect();
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        let Some((first, rest)) = clips.split_first() else { return Map::new() };
        let times = self.doc.meta_times();
        let (mut meta, mut length) = (first.meta.clone(), first.length);
        for next in rest {
            let by = next.start - first.start;
            times.join(&mut meta, length, &next.meta, by);
            length = length.max(by + next.length);
        }
        meta
    }

    /// A project of the chosen clips alone on a bare part, straight to a
    /// bare master.
    pub(super) fn glue_project(&mut self, part: Id, chosen: &[Id]) -> Result<crate::model::Project> {
        self.capture_states();
        let mut project = self.doc.project.clone();
        project.parts.retain(|t| t.id() == part);
        if part == project.master.id() {
            bail!("clips on the master part cannot be glued");
        }
        Arc::make_mut(&mut project.master).clear_routes();
        let t = Arc::make_mut(&mut project.parts[0]);
        t.clips.retain(|c| chosen.contains(&c.id));
        t.retain_devices(|_| false);
        t.clear_curve_lanes();
        t.clear_routes();
        t.parent = None;
        t.set_volume(0.0);
        t.set_pan(0.0);
        t.set_mute(false);
        t.set_solo(false);
        t.rest_arms(true);
        Ok(project)
    }
}

/// Where a glue of `clips` starts and ends, in beats: from the start of the
/// first to the end of the last.
pub(super) fn glue_span(clips: &[Arc<Clip>]) -> (f64, f64) {
    let start = clips.iter().map(|c| c.start).fold(f64::INFINITY, f64::min);
    let end = clips.iter().map(|c| c.start + c.length).fold(f64::NEG_INFINITY, f64::max);
    (start, end)
}

/// The clips to glue: the ones given, or with one clip, the run of audio
/// clips that touch or overlap it. Each must be an audio clip of its part.
pub(super) fn glue_choice(clips: &[Arc<Clip>], ids: &[Id], first: Id) -> Result<Vec<Id>> {
    let audio = |c: &Clip| matches!(c.content, ClipContent::Audio { .. });
    let mut chosen: Vec<Id> = ids.to_vec();
    if ids.len() == 1 {
        // Grow the run both ways while a clip touches or overlaps it.
        let (mut lo, mut hi) = {
            let c = clips.iter().find(|c| c.id == first).context("no clip")?;
            (c.start, c.start + c.length)
        };
        loop {
            let before = chosen.len();
            for c in clips {
                if audio(c)
                    && !chosen.contains(&c.id)
                    && c.start <= hi + 1e-9
                    && c.start + c.length >= lo - 1e-9
                {
                    chosen.push(c.id);
                    lo = lo.min(c.start);
                    hi = hi.max(c.start + c.length);
                }
            }
            if chosen.len() == before {
                break;
            }
        }
    }
    for id in &chosen {
        let c = clips
            .iter()
            .find(|c| c.id == *id)
            .with_context(|| format!("clip {id} is not on the same part as clip {first}"))?;
        if !audio(c) {
            bail!("clip {id} is a MIDI clip: only audio clips are glued");
        }
    }
    if chosen.len() < 2 {
        bail!("nothing to glue: no other audio clip touches clip {first}");
    }
    Ok(chosen)
}
