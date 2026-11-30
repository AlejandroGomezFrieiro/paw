//! The edits of the takes of a clip (`model/takes.rs`). Each is one edit.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::Document;
use crate::model::takes::{ClipTake, ClipTakes, Recipe};
use crate::model::{Clip, ClipContent, Id};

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<Recipe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<serde_json::Value>", extend("x-teal" = "TakeContent"))]
    pub content: Option<ClipContent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<usize>,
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
                Ok(TakeData { name: take.name.clone(), seed: take.seed, recipe: take.recipe.clone(), content, from: None })
            })
            .collect::<Result<_>>()?;
        Ok(Some(TakesData { active: takes.active + 1, list }))
    }

    /// The name, seed and recipe of take `index` (from 1) of clip `id`, and
    /// what the clip would hold if it played.
    pub(crate) fn clip_take(&self, id: Id, index: usize) -> Result<TakeData> {
        let clip = self.clip_ref(id)?;
        let takes = takes_of(clip)?;
        let at = index.checked_sub(1).filter(|&i| i < takes.list.len());
        let at = at.with_context(|| format!("the clip has {} takes", takes.list.len()))?;
        let take = &takes.list[at];
        Ok(TakeData {
            name: take.name.clone(),
            seed: take.seed,
            recipe: take.recipe.clone(),
            content: Some(clip.take_content(at)?),
            from: None,
        })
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

    /// Throw away take `index` (from 1) of clip `id`.
    pub(crate) fn clip_take_remove(&mut self, id: Id, index: usize) -> Result<()> {
        let at = index.checked_sub(1).context("takes count from 1")?;
        self.edit(|p| p.clip_in(id)?.remove_take(at))
    }

    /// Put `data` in place of the takes of clip `id`, or take them all away
    /// with `None` (the clip keeps what it plays).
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
            let playing = contents[active].clone();
            let list = data
                .list
                .into_iter()
                .zip(contents)
                .enumerate()
                .map(|(i, (take, content))| ClipTake {
                    name: take.name,
                    seed: take.seed,
                    recipe: take.recipe,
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
