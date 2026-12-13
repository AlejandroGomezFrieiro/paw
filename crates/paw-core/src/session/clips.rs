//! Clips: their fields, notes, controls and audio.

#![expect(clippy::unwrap_used, reason = "debt: pay down")]

use super::*;
use document::ClipChange;

/// A MIDI clip with the notes of it that a query found, and the place of
/// each note in the clip, from 1 (`paw.api.note_find`).
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct FoundNotes<'a> {
    pub clip: ClipView<'a>,
    pub notes: Vec<&'a Note>,
    pub places: Vec<usize>,
}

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

impl Session {
    pub(crate) fn clip_view(&self, id: Id) -> Result<ClipView<'_>> {
        if let Some((part, index)) = self.doc.project.find_cue_clip(id) {
            let cue = &self.doc.project.part(part).unwrap().cues[index];
            let mut view = clip_json(cue, part, self.files_there.after(self.doc.changes(), self.clock.now));
            view.cue = Some(true);
            view.link = self.doc.project.link_name(cue);
            return Ok(view);
        }
        let (part, _) = self
            .doc.project
            .find_clip(id)
            .with_context(|| format!("no clip {id}"))?;
        let clip = self.doc.project.clip(id).unwrap();
        let mut view = clip_json(clip, part, self.files_there.after(self.doc.changes(), self.clock.now));
        self.note_stretching(clip, &mut view);
        self.note_lost(clip, &mut view);
        view.link = self.doc.project.link_name(clip);
        view.link_count = clip.link.as_ref().map(|link| self.doc.project.link_count(link.of));
        Ok(view)
    }

    /// The clips on a part that overlap `span` (`from`, `to` in beats; all
    /// of them with `None`), in timeline order, without their notes.
    pub(crate) fn clip_list_in(&self, part: Id, span: Option<(f64, f64)>) -> Result<Vec<ClipView<'_>>> {
        self.clips_where(part, |c| span.is_none_or(|(from, to)| c.start < to && c.start + c.length > from))
    }

    /// The clips on a part that pass each test, in timeline order
    /// (`paw.query`).
    pub(crate) fn clip_find(&self, part: Id, tests: &[search::FieldTest]) -> Result<Vec<ClipView<'_>>> {
        search::check_clip_tests(tests)?;
        self.clips_where(part, |c| search::clip_passes(c, tests))
    }

    /// The MIDI clips of a part with notes that pass each test, in
    /// timeline order, and those notes (`paw.query`).
    pub(crate) fn note_find(&self, part: Id, only: Option<&[Id]>, tests: &[search::FieldTest]) -> Result<Vec<FoundNotes<'_>>> {
        Ok(self
            .doc
            .note_find(part, only, tests)?
            .into_iter()
            .map(|found| FoundNotes { clip: self.listed_view(found.clip, part), notes: found.notes, places: found.places })
            .collect())
    }

    fn clips_where(&self, part: Id, keep: impl Fn(&Clip) -> bool) -> Result<Vec<ClipView<'_>>> {
        Ok(self
            .doc
            .clips_in_order(part)?
            .into_iter()
            .filter(|c| keep(c))
            .map(|c| self.listed_view(c, part))
            .collect())
    }

    /// The clips of `part` that overlap `span` (all of them with `None`),
    /// in timeline order, as the project holds them.
    pub(crate) fn clips_in(part: &Part, span: Option<(f64, f64)>) -> Vec<&Arc<Clip>> {
        let mut clips: Vec<&Arc<Clip>> = part
            .clips
            .iter()
            .filter(|c| span.is_none_or(|(from, to)| c.start < to && c.start + c.length > from))
            .collect();
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        clips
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
        let mut view = clip_json(c, part, self.files_there.after(self.doc.changes(), self.clock.now));
        view.link = self.doc.project.link_name(c);
        self.note_stretching(c, &mut view);
        self.note_lost(c, &mut view);
        view
    }

    /// Add a clip to `part` ([`Document::clip_add`]). A `.midi2` clip
    /// file in `opts`, and the sound file of an audio clip, are read here.
    pub(crate) fn clip_add(&mut self, part: Id, mut opts: ClipOpts) -> Result<Id> {
        // The master refuses a clip before its file is read.
        document::check_clip_part(&self.doc.project, part)?;
        let source = Self::read_midi_source(&mut opts)?;
        // The clip keeps its sound file by the whole path.
        opts.file = opts.file.map(|file| std::path::absolute(&file).unwrap_or(file));
        let audio = &mut self.sounds.audio;
        self.doc.clip_add(part, opts, source, |file| audio.length(file))
    }

    /// A MIDI clip file: a MIDI clip that refers to it, as long as it is
    /// not edited (`Clip::source`). Fills `opts` from the file.
    fn read_midi_source(opts: &mut ClipOpts) -> Result<Option<std::path::PathBuf>> {
        let Some(file) = opts
            .file
            .take_if(|f| f.extension().is_some_and(|e| e == "midi2"))
        else {
            return Ok(None);
        };
        let file = std::path::absolute(&file).unwrap_or(file);
        let bytes = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
        let read = crate::clipfile::decode(&bytes)
            .with_context(|| format!("reading {}", file.display()))?;
        opts.kind = Some(ClipKind::Midi);
        opts.notes = read.notes;
        opts.controls = read.controls;
        if opts.length.is_none() && read.length > 0.0 {
            opts.length = Some(read.length);
        }
        if opts.name.is_none() {
            opts.name = file.file_stem().map(|s| s.to_string_lossy().into_owned());
        }
        Ok(Some(file))
    }

    /// The waveform of the part of its file an audio clip plays, as `n`
    /// (min, max, rms) triples scaled by the clip's gain, each for an equal
    /// stretch of beats from beat `from` to beat `to` of the clip (all of
    /// it when not given). Kept, so a view can ask for it every time it
    /// draws.
    pub(crate) fn clip_peaks(
        &mut self,
        id: Id,
        n: usize,
        from: Option<f64>,
        to: Option<f64>,
    ) -> Result<Vec<[f32; 3]>> {
        if n > MAX_PEAKS {
            bail!("a waveform has at most {MAX_PEAKS} points, not {n}");
        }
        let from = from.map(|b| finite("from", b)).transpose()?;
        let to = to.map(|b| finite("to", b)).transpose()?;
        let clip = self
            .doc.project
            .clip(id)
            .with_context(|| format!("no clip {id}"))?
            .clone();
        let ClipContent::Audio { gain, .. } = &clip.content else {
            bail!(
                "clip {id} is a {} clip; only audio clips have a waveform",
                clip.content.kind()
            );
        };
        let gain = paw_engine::db_to_gain(*gain);
        let beats = (from.unwrap_or(0.0), to.unwrap_or(clip.length));
        let peaks = self.playing_peaks(&clip, n, beats)?;
        Ok(peaks
            .iter()
            .map(|[lo, hi, rms]| [lo * gain, hi * gain, rms * gain])
            .collect())
    }

    /// The waveform of any stretch of a sound file, as [`clip_peaks`](Self::clip_peaks)
    /// gives a clip's: `seconds` of it from `offset`, as `n` (min, max, rms)
    /// triples. For what a clip does not play now, such as its other takes.
    pub(crate) fn media_peaks(
        &mut self,
        file: &Path,
        offset: f64,
        seconds: f64,
        n: usize,
    ) -> Result<Vec<[f32; 3]>> {
        if n > MAX_PEAKS {
            bail!("a waveform has at most {MAX_PEAKS} points, not {n}");
        }
        let (offset, seconds) = (finite("offset", offset)?, finite("seconds", seconds)?);
        let ask = self.decode_ask();
        super::take_peaks::file_peaks(&mut self.sounds, file, (offset, seconds, n), ask)
    }

    /// How many beats of sound an audio clip's file holds from where the
    /// clip starts playing it: as long as the clip can be made.
    pub(crate) fn clip_source_length(&mut self, id: Id) -> Result<f64> {
        let map = self.doc.project.tempo_map().clone();
        let clip = self
            .doc.project
            .clip(id)
            .with_context(|| format!("no clip {id}"))?;
        let ClipContent::Audio { file, .. } = &clip.content else {
            bail!("clip {id} is not an audio clip");
        };
        let length = self.sounds.audio.length(file)?;
        Ok(beats_to_end(clip, &map, length).unwrap_or(0.0))
    }

    /// How many beats after its start the notes of clip `id` play: to the
    /// end of its run of joined pieces of a comp, else its length
    /// ([`crate::model::comps::notes_reach`]). A clip off the timeline
    /// plays them to its end.
    pub(crate) fn clip_notes_reach(&self, id: Id) -> Result<f64> {
        let project = &self.doc.project;
        let clip = project.clip(id).with_context(|| format!("no clip {id}"))?;
        let part = project.find_clip(id).and_then(|(part, _)| project.part(part));
        Ok(part.map_or(clip.length, |part| crate::model::comps::notes_reach(&part.clips, clip)))
    }

    /// Change clip `id` by a patch, one field after the other in the order
    /// of their keys ([`ClipPatch::changes`]).
    pub(crate) fn clip_patch(&mut self, id: Id, patch: ClipPatch) -> Result<()> {
        for change in patch.changes()? {
            self.clip_set(id, change)?;
        }
        Ok(())
    }

    /// Make one change of clip `id` ([`Document::clip_set`]). A value the
    /// clip already holds is no change; a new sound file is read first;
    /// the fields of how a clip plays are `set_playing`'s.
    fn clip_set(&mut self, id: Id, change: ClipChange) -> Result<()> {
        let project = &self.doc.project;
        let held = project.clip(id).is_some_and(|clip| {
            let part = project.find_clip(id).or_else(|| project.find_cue_clip(id)).map(|(part, _)| part);
            change.holds(clip, part)
        });
        if held {
            return Ok(());
        }
        match change {
            // Another file for an audio clip (another take) has to be one
            // that can be read, before the clip is changed.
            ClipChange::File(path) => {
                let path = std::path::absolute(&path).unwrap_or(path);
                self.sounds.audio.length(&path)?;
                self.doc.clip_set(id, ClipChange::File(path))
            }
            change if change.is_playing() => self.set_playing(id, change),
            change => self.doc.clip_set(id, change),
        }
    }
}

/// How many beats an audio clip plays from where it starts in its file to
/// the end of a file of `seconds`, through its warp and the tempo map:
/// `None` for a clip that is not audio.
pub(super) fn beats_to_end(clip: &Clip, map: &paw_types::TempoMap, seconds: f64) -> Option<f64> {
    let ClipContent::Audio { offset, .. } = &clip.content else { return None };
    let warp = crate::warp::of(clip, map).unwrap_or_else(|| crate::warp::Warp::even(1.0));
    let played = (warp.forward(seconds) - warp.forward(*offset)).max(0.0);
    Some(map.beat(map.seconds(clip.start) + played) - clip.start)
}
