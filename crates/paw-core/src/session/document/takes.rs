//! The edits of the takes of a clip (`model/takes.rs`). Each is one edit.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::Document;
use crate::model::provenance::{self, Freshness, Provenance};
use crate::model::takes::{ClipTake, ClipTakes};
use crate::model::{Clip, ClipContent, Control, Id, Note, Notes};

/// The takes of a clip as `paw.api.clip_takes_set` takes them and
/// `paw.api.clip_takes` gives them.
#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TakesData {
    /// The take that plays, from 1.
    pub active: usize,
    pub list: Vec<TakeData>,
}

/// One take as `paw.api.clip_takes_set` takes it. Its content is what the
/// clip would hold if the take played, with the offsets of now; or the
/// content of take `from` of the clip (from 1); or, for the take that
/// plays, nothing: the clip keeps what it plays.
#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TakeData {
    pub name: String,
    /// How a producer made the take: a derived take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
    /// The provenance of the derived take that a render made this source
    /// take from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rendered: Option<Provenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<TakeContent>")]
    pub content: Option<ClipContent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<usize>,
}

/// What a take of a clip holds, as the clip would hold it if the take
/// played: `notes` and `controls` for a MIDI clip; `file`, `offset` and
/// `gain` for an audio clip; for a block of a subproject or a clip of a
/// custom kind, the fields of that kind, which Lua passes on as they are.
/// It is the schema of `ClipContent` as Lua sees it, and only the schema
/// reads it.
#[derive(schemars::JsonSchema)]
#[expect(dead_code, reason = "a shape for the schema: the content itself is a ClipContent")]
struct TakeContent {
    kind: String,
    notes: Option<Vec<Note>>,
    controls: Option<Vec<Control>>,
    file: Option<String>,
    offset: Option<f64>,
    gain: Option<f64>,
}

/// The takes of `clip`, or the error that says it has none.
fn takes_of(clip: &Clip) -> Result<&ClipTakes> {
    clip.takes.as_deref().context("the clip has no other takes")
}

impl Document {
    fn clip_ref(&self, id: Id) -> Result<&Arc<Clip>> {
        self.project.clip(id).with_context(|| format!("no clip {id}"))
    }

    /// Clip `id`'s takes, each with what it holds (the one that plays holds
    /// nothing: the clip's own content is it), or with `piece` the takes of
    /// the piece between two beats of the clip (`ClipTakes::piece`, with
    /// the shift of a looped clip). `None` for a clip with one take.
    pub(crate) fn clip_takes(&self, id: Id, piece: Option<(f64, f64)>, shift: Option<f64>) -> Result<Option<TakesData>> {
        let mut clip = Clip::clone(self.clip_ref(id)?);
        if let (Some((start, end)), Some(takes)) = (piece, clip.takes.as_deref()) {
            clip.takes = Some(Arc::new(takes.piece(start, end, shift)));
        }
        let Some(takes) = clip.takes.as_deref() else { return Ok(None) };
        let list = takes
            .list
            .iter()
            .enumerate()
            .map(|(i, take)| {
                let content = (i != takes.active).then(|| clip.take_content(i)).transpose()?;
                Ok(TakeData { name: take.name.clone(), provenance: take.provenance.clone(), rendered: take.rendered.clone(), content, from: None })
            })
            .collect::<Result<_>>()?;
        Ok(Some(TakesData { active: takes.active + 1, list }))
    }

    /// The name and provenance of take `index` (from 1) of clip `id`, and
    /// what the clip would hold if it played.
    pub(crate) fn clip_take(&self, id: Id, index: usize) -> Result<TakeData> {
        let clip = self.clip_ref(id)?;
        let takes = takes_of(clip)?;
        let at = index.checked_sub(1).filter(|&i| i < takes.list.len());
        let at = at.with_context(|| format!("the clip has {} takes", takes.list.len()))?;
        let take = &takes.list[at];
        Ok(TakeData {
            name: take.name.clone(),
            provenance: take.provenance.clone(),
            rendered: take.rendered.clone(),
            content: Some(clip.take_content(at)?),
            from: None,
        })
    }

    /// The notes of take `index` (from 1) of the MIDI clip `id`, as the
    /// clip would hold them if the take played.
    ///
    /// # Errors
    ///
    /// No clip `id`, no such take, or a take that holds no notes.
    pub(crate) fn clip_take_notes(&self, id: Id, index: usize) -> Result<&Notes> {
        let clip = self.clip_ref(id)?;
        let takes = takes_of(clip)?;
        let at = index.checked_sub(1).filter(|&i| i < takes.list.len());
        let at = at.with_context(|| format!("the clip has {} takes", takes.list.len()))?;
        let content = if at == takes.active { Some(&clip.content) } else { takes.list[at].content.as_ref() };
        match content {
            Some(ClipContent::Midi { notes, .. }) => Ok(notes),
            _ => bail!("take {index} of clip {id} holds no notes"),
        }
    }

    /// Play take `index` (from 1) of clip `id`.
    pub(crate) fn clip_take_select(&mut self, id: Id, index: usize) -> Result<()> {
        let at = index.checked_sub(1).context("takes count from 1")?;
        self.edit(|p| p.clip_in(id)?.select_take(at))
    }

    /// Keep what clip `id` plays as a take (named `first` when the clip has
    /// no takes yet), and go on in a copy named `name`, which plays. Gives
    /// its number, from 1.
    pub(crate) fn clip_take_new(&mut self, id: Id, first: &str, name: &str) -> Result<usize> {
        self.edit(|p| Ok(p.clip_in(id)?.new_take(first, name) + 1))
    }

    /// Make a source take of the derived take that clip `id` plays: a copy
    /// named `name`, which plays and can be edited, and which keeps the
    /// provenance of the derived take as `rendered`. The derived take
    /// stays. Gives the number of the new take, from 1.
    ///
    /// # Errors
    ///
    /// No clip `id`, or a clip that plays a source take.
    pub(crate) fn clip_take_render(&mut self, id: Id, name: &str) -> Result<usize> {
        let clip = self.clip_ref(id)?;
        let Some((_, made)) = provenance::playing(clip) else {
            bail!("the clip plays a source take: only a derived take is rendered");
        };
        let made = made.clone();
        self.edit(|p| {
            let clip = p.clip_in(id)?;
            let at = clip.new_take("1", name);
            let takes = clip.takes.as_mut().context("the clip has no takes")?;
            Arc::make_mut(takes).list[at].rendered = Some(made);
            Ok(at + 1)
        })
    }

    /// Cut the provenance of take `index` (from 1) of clip `id`: a derived
    /// take becomes a source take, and a rendered take forgets what it was
    /// rendered from. Gives the name of the producer that made it.
    ///
    /// # Errors
    ///
    /// No clip `id` or no such take, or a take with no provenance.
    pub(crate) fn clip_take_detach(&mut self, id: Id, index: usize) -> Result<String> {
        let takes = takes_of(self.clip_ref(id)?)?;
        let at = index.checked_sub(1).filter(|&i| i < takes.list.len());
        let at = at.with_context(|| format!("the clip has {} takes", takes.list.len()))?;
        let take = &takes.list[at];
        let Some(made) = take.provenance.as_ref().or(take.rendered.as_ref()) else {
            bail!("take {} has no provenance: no producer made it, and no render", take.name);
        };
        let producer = made.producer.to_string();
        self.edit(|p| {
            let clip = p.clip_in(id)?;
            let takes = Arc::make_mut(clip.takes.as_mut().context("the clip has no takes")?);
            let take = &mut takes.list[at];
            take.provenance = None;
            take.rendered = None;
            if takes.list.len() < 2 && !takes.keeps_provenance() {
                clip.takes = None;
            }
            Ok(producer)
        })
    }

    /// Throw away take `index` (from 1) of clip `id`.
    pub(crate) fn clip_take_remove(&mut self, id: Id, index: usize) -> Result<()> {
        let at = index.checked_sub(1).context("takes count from 1")?;
        self.edit(|p| p.clip_in(id)?.remove_take(at))
    }

    /// Put `data` in place of the takes of clip `id`, or take them all away
    /// with `None` (the clip keeps what it plays). A derived take of the
    /// clip that `data` keeps by its provenance keeps its content: other
    /// content is refused ([`provenance::refuse_new_contents`]).
    pub(crate) fn clip_takes_set(&mut self, id: Id, data: Option<TakesData>) -> Result<()> {
        self.edit(|p| {
            let clip = p.clip_in(id)?;
            let Some(data) = data else {
                clip.takes = None;
                return Ok(());
            };
            let active = data.active.checked_sub(1).filter(|&a| a < data.list.len());
            let active = active.with_context(|| format!("the takes have no take {}", data.active))?;
            let mut contents = Vec::with_capacity(data.list.len());
            for (i, take) in data.list.iter().enumerate() {
                let content = match (&take.content, take.from) {
                    (Some(content), _) => content.clone(),
                    (None, Some(1)) if clip.takes.is_none() => clip.content.clone(),
                    (None, Some(from)) => clip.take_content(from.checked_sub(1).context("takes count from 1")?)?,
                    (None, None) if i == active => clip.content.clone(),
                    (None, None) => bail!("take {} holds nothing", i + 1),
                };
                contents.push(content);
            }
            let kind = clip.content.kind().to_owned();
            if let Some(other) = contents.iter().find(|c| c.kind() != kind) {
                bail!("a {kind} clip cannot have a take of the kind {}", other.kind());
            }
            provenance::refuse_new_contents(clip, data.list.iter().map(|t| t.provenance.as_ref()).zip(&contents))?;
            let playing = contents[active].clone();
            let list = data
                .list
                .into_iter()
                .zip(contents)
                .enumerate()
                .map(|(i, (take, content))| ClipTake {
                    name: take.name,
                    provenance: take.provenance,
                    rendered: take.rendered,
                    content: (i != active).then_some(content),
                })
                .collect();
            let takes = ClipTakes { active, origin: crate::model::takes::offset_of(&playing), list };
            takes.check(&kind)?;
            clip.content = playing;
            clip.takes = Some(Arc::new(takes));
            Ok(())
        })
    }

    /// Give clip `into` the takes of the piece of clip `from` between beats
    /// `start` and `end` of `from` (`ClipTakes::piece`): what a cut gives
    /// each piece. `shift` is for a looped clip.
    pub(crate) fn clip_takes_piece(&mut self, into: Id, from: Id, (start, end): (f64, f64), shift: Option<f64>) -> Result<()> {
        let source = self.clip_ref(from)?;
        let (kind, piece) = (source.content.kind().to_owned(), takes_of(source)?.piece(start, end, shift));
        let target = self.clip_ref(into)?.content.kind().to_owned();
        if target != kind {
            bail!("the takes of a {kind} clip do not go on a {target} clip");
        }
        self.edit(|p| {
            p.clip_in(into)?.takes = Some(Arc::new(piece));
            Ok(())
        })
    }

    /// Move the notes of the other takes of clip `id` by `by` beats.
    pub(crate) fn clip_takes_shift(&mut self, id: Id, by: f64) -> Result<()> {
        if self.clip_ref(id)?.takes.is_none() {
            return Ok(());
        }
        self.edit(|p| {
            if let Some(takes) = p.clip_in(id)?.takes.as_mut() {
                Arc::make_mut(takes).shift(by);
            }
            Ok(())
        })
    }

    /// Add the takes of clip `next` to those of clip `id`, whose length is
    /// where `next` starts: the takes of a join of two pieces.
    pub(crate) fn clip_takes_join(&mut self, id: Id, next: Id) -> Result<()> {
        let theirs = takes_of(self.clip_ref(next)?)?.clone();
        self.edit(|p| {
            let clip = p.clip_in(id)?;
            let length = clip.length;
            let Some(takes) = clip.takes.as_mut() else { bail!("the clip has no other takes") };
            Arc::make_mut(takes).join(&theirs, length)
        })
    }

    /// Whether take `index` (from 1) of clip `id` is what its producer makes
    /// now. `None` for a take that no producer made.
    pub(crate) fn clip_take_freshness(&self, id: Id, index: usize) -> Result<Option<Freshness>> {
        let takes = takes_of(self.clip_ref(id)?)?;
        let take = index.checked_sub(1).and_then(|i| takes.list.get(i));
        let take = take.with_context(|| format!("the clip has {} takes", takes.list.len()))?;
        Ok(take.provenance.as_ref().map(|made| made.freshness(&self.project, self.kinds.has_producer(&made.producer))))
    }

    /// The hash of the content of the clips `inputs` now, as a derived take
    /// keeps it in its provenance.
    pub(crate) fn clips_hash(&self, inputs: &[Id]) -> Result<crate::media::SourceHash> {
        if let Some(missing) = inputs.iter().find(|id| self.project.clip(**id).is_none()) {
            bail!("no clip {missing}");
        }
        provenance::inputs_hash(&self.project, inputs).context("a clip is not there")
    }

    /// Whether every note of clip `id`, and of each of its takes, lies
    /// within the clip.
    pub(crate) fn clip_takes_within(&self, id: Id) -> Result<bool> {
        let clip = self.clip_ref(id)?;
        let own = match &clip.content {
            ClipContent::Midi { notes, .. } => crate::model::takes::notes_within(notes, clip.length),
            _ => true,
        };
        Ok(own && clip.takes.as_deref().is_none_or(|t| t.within(clip.length)))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::provenance::inputs_hash;
    use crate::session::document::ClipChange;
    use crate::model::{Control, ControlKind, Note, Part, Project};

    const WORDS: Id = 3;
    const MELODY: Id = 5;

    fn clip(id: Id, pitches: &[u8]) -> Clip {
        let notes: Vec<_> = pitches
            .iter()
            .enumerate()
            .map(|(i, p)| json!({ "start": i as f64, "length": 1.0, "pitch": p, "velocity": 100 }))
            .collect();
        serde_json::from_value(json!({
            "id": id, "name": format!("clip {id}"), "start": 0.0, "length": 8.0, "muted": false,
            "content": { "kind": "midi", "notes": notes },
        }))
        .unwrap()
    }

    /// Clip 3 (the words, C D E) on part 1, and clip 5 (G) on part 2. The
    /// producer `sing` is defined.
    fn words_and_melody() -> Document {
        let mut project = Project::default();
        for (part, c) in [(1, clip(WORDS, &[60, 62, 64])), (2, clip(MELODY, &[67]))] {
            let mut p = Part::new(part);
            p.clips.push(Arc::new(c));
            project.parts.push(Arc::new(p));
        }
        let mut doc = Document { project, ..Document::default() };
        doc.kinds.put("producer", "sing", Some(json!({ "tier": "kernel" })), None).unwrap();
        doc
    }

    /// Give clip 5 its take "sung" (G) and its take "s1" (A B), which the
    /// producer `sing` made from clip 3 and which plays.
    fn derive(doc: &mut Document) {
        let made = Provenance {
            producer: "sing".parse().unwrap(),
            version: Default::default(),
            params: serde_json::Map::new(),
            inputs: vec![WORDS],
            source: inputs_hash(&doc.project, &[WORDS]).unwrap(),
            seed: Some(7),
        };
        let content = clip(0, &[69, 71]).content;
        doc.clip_takes_set(
            MELODY,
            Some(TakesData {
                active: 2,
                list: vec![
                    TakeData { name: "sung".into(), provenance: None, rendered: None, content: None, from: Some(1) },
                    TakeData { name: "s1".into(), provenance: Some(made), rendered: None, content: Some(content), from: None },
                ],
            }),
        )
        .unwrap();
    }

    fn derived() -> Document {
        let mut doc = words_and_melody();
        derive(&mut doc);
        doc
    }

    fn pitches(doc: &Document, id: Id) -> Vec<u8> {
        match &doc.project.clip(id).unwrap().content {
            ClipContent::Midi { notes, .. } => notes.iter().map(|n| n.pitch).collect(),
            _ => unreachable!(),
        }
    }

    fn note(pitch: u8) -> Note {
        serde_json::from_value(json!({ "start": 0.0, "length": 1.0, "pitch": pitch, "velocity": 90 })).unwrap()
    }

    type Edit = fn(&mut Document) -> Result<()>;

    #[test]
    fn each_edit_of_the_content_of_a_derived_take_that_plays_is_refused_and_changes_nothing() {
        let edits: [(&str, Edit); 9] = [
            ("clip_set_notes", |d| d.clip_set_notes(MELODY, vec![note(40)], false)),
            ("clip_set_notes, appended", |d| d.clip_set_notes(MELODY, vec![note(40)], true)),
            ("clip_note_add", |d| d.clip_note_add(MELODY, note(40)).map(drop)),
            ("clip_note_set", |d| {
                let change = serde_json::from_value(json!({ "pitch": 40 })).unwrap();
                d.clip_note_set(MELODY, 0, &change).map(drop)
            }),
            ("clip_note_remove", |d| d.clip_note_remove(MELODY, 0)),
            ("clip_set_controls", |d| {
                d.clip_set_controls(MELODY, vec![Control { start: 0.0, what: ControlKind::Pressure, value: 0.5, key: None }])
            }),
            ("clip_notes_edit, a trim of the take content", |d| {
                let edit = serde_json::from_value(json!({ "set": [{ "index": 1, "start": 0.5 }] })).unwrap();
                d.clip_notes_edit(MELODY, edit)
            }),
            ("clip_takes_set, other content for the derived take", |d| {
                let mut data = d.clip_takes(MELODY, None, None)?.unwrap();
                data.list[1].content = Some(clip(0, &[40]).content);
                data.list[1].from = None;
                d.clip_takes_set(MELODY, Some(data))
            }),
            ("clip_takes_set, the content of the source take for it", |d| {
                let mut data = d.clip_takes(MELODY, None, None)?.unwrap();
                data.list[1].from = Some(1);
                d.clip_takes_set(MELODY, Some(data))
            }),
        ];
        let refused = |what: &str, doc: &mut Document, edit: &dyn Fn(&mut Document) -> Result<()>| {
            let changes = doc.changes();
            let Err(error) = edit(doc) else { panic!("{what}: the edit was not refused") };
            assert_eq!(
                error.to_string(),
                "clip clip 5 plays the derived take s1, which the producer sing made: a derived take is kept, not edited. \
                 Edit the clips that the producer read and derive it again, :lane.render makes a source take of it, \
                 or :lane.detach cuts its provenance",
                "{what}"
            );
            assert_eq!(pitches(doc, MELODY), [69, 71], "{what}: the notes stay");
            assert_eq!(doc.changes(), changes, "{what}: no edit is counted");
        };
        for (what, edit) in edits {
            refused(what, &mut derived(), &edit);
        }

        let mut doc = words_and_melody();
        let sibling = doc.clip_link(MELODY).unwrap();
        derive(&mut doc);
        assert_eq!(pitches(&doc, sibling), [69, 71], "the link gives the derived notes to the linked clip");
        refused("clip_set_notes of a linked clip", &mut doc, &|d| d.clip_set_notes(sibling, vec![note(40)], false));
        assert_eq!(pitches(&doc, sibling), [69, 71], "the linked clip keeps its notes");
    }

    #[test]
    fn a_move_a_new_take_and_a_choice_of_take_are_not_edits_of_the_derived_content() {
        let mut doc = derived();
        doc.clip_set(MELODY, ClipChange::Start(4.0)).unwrap();
        doc.clip_set(MELODY, ClipChange::Length(6.0)).unwrap();
        assert_eq!(doc.clip_take_new(MELODY, "sung", "s1 render").unwrap(), 3, "a source take of it");
        doc.clip_set_notes(MELODY, vec![note(40)], false).unwrap();
        doc.clip_take_select(MELODY, 2).unwrap();
        assert_eq!(pitches(&doc, MELODY), [69, 71], "the derived take plays what it kept");
        doc.clip_take_select(MELODY, 1).unwrap();
        doc.clip_set_notes(MELODY, vec![note(41)], false).unwrap();
        assert_eq!(pitches(&doc, MELODY), [41], "the source take is edited");
    }

    #[test]
    fn a_derived_take_is_fresh_then_stale_after_an_edit_of_its_source_and_absent_with_no_producer() {
        let mut doc = derived();
        let state = |doc: &Document| doc.clip_take_freshness(MELODY, 2).unwrap();
        assert_eq!(state(&doc), Some(Freshness::Fresh), "as made");
        assert_eq!(doc.clip_take_freshness(MELODY, 1).unwrap(), None, "a source take has none");
        doc.clip_set_notes(WORDS, vec![note(48)], true).unwrap();
        assert_eq!(state(&doc), Some(Freshness::Stale), "the words changed");
        doc.kinds.put("producer", "sing", None, None).unwrap();
        assert_eq!(state(&doc), Some(Freshness::Absent), "no producer sing");
        assert_eq!(pitches(&doc, MELODY), [69, 71], "the take keeps what it holds");
        doc.kinds.put("producer", "sing", Some(json!({ "tier": "kernel" })), None).unwrap();
        doc.clip_remove(WORDS).unwrap();
        assert_eq!(state(&doc), Some(Freshness::Stale), "the words are gone");
    }

    #[test]
    fn a_producer_kind_with_no_tier_or_an_unknown_tier_is_refused_and_the_listing_gives_its_tier() {
        let mut doc = Document::default();
        for (spec, why) in [(json!({}), "missing field `tier`"), (json!({ "tier": "soon" }), "unknown variant `soon`")] {
            let error = doc.kinds.put("producer", "sing", Some(spec), None).unwrap_err();
            assert!(format!("{error:#}").contains(why), "{error:#}");
        }
        doc.kinds.put("producer", "sing", Some(json!({ "tier": "bake" })), None).unwrap();
        let listed = serde_json::to_value(doc.kinds.list(Some("producer")).unwrap()).unwrap();
        assert_eq!(listed[0]["tier"], "bake", "the listing gives the tier");
    }
}
