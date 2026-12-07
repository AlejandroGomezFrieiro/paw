//! The jump list of each view of a seat: the places that the cursor
//! jumped from (`G`, `gg`, a search, a mark), oldest first, and where
//! `<C-o>` and `<C-i>` stand while they walk the list. `paw.keymap` reads
//! and writes it, and the `shada` module saves it beside the project.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::Id;

use super::Levels;

/// A list keeps the newest places only.
const KEPT: usize = 100;

/// One part of a place that only its view reads: a row, a column, the
/// name of a buffer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(extend("x-teal" = "number | string"))]
pub(crate) enum PlaceCell {
    Number(f64),
    Text(String),
}

/// A place on a jump list, as its view gives it (`grid.mark`), with the
/// scope of the window. Two places are the same when each field is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct JumpPlace {
    /// The parts of the place that only its view reads, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<PlaceCell>,
    /// The part, for a view whose rows are parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
    /// The beat, for a view whose columns are beats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<f64>,
    /// The scope of the window at the place, outermost first. Empty: the
    /// song.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Levels,
}

impl JumpPlace {
    /// True when a view can go to the place: it has a beat or a cell.
    pub(crate) fn is_somewhere(&self) -> bool {
        self.beat.is_some() || !self.cells.is_empty()
    }
}

/// A step of `<C-o>` or `<C-i>` before it is done: the place that it goes
/// to, and whether the place of the cursor goes on the list first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Walk {
    to: usize,
    adds_here: bool,
}

/// The places of one view, oldest first.
#[derive(Clone, Debug, Default)]
pub(crate) struct JumpList {
    places: Vec<JumpPlace>,
    /// Where `<C-o>` or `<C-i>` stands while it walks the list. None at
    /// the end.
    at: Option<usize>,
}

impl JumpList {
    pub(crate) fn places(&self) -> &[JumpPlace] {
        &self.places
    }

    /// Add `place` at the end, unless it is the last place. A walk that
    /// stands in the list loses the places after it.
    pub(crate) fn push(&mut self, place: JumpPlace) {
        if let Some(at) = self.at.take() {
            self.places.truncate(at + 1);
        }
        if self.places.last() == Some(&place) {
            return;
        }
        self.places.push(place);
        if self.places.len() > KEPT {
            self.places.remove(0);
        }
    }

    /// Where a walk of `steps` places back (forward when negative) from
    /// the cursor at `here` goes. None on an empty list.
    pub(crate) fn plan(&self, steps: i64, here: &JumpPlace) -> Option<Walk> {
        let last = self.places.last()?;
        let adds_here = self.at.is_none() && last != here;
        let end = self.places.len() - usize::from(!adds_here);
        let from = self.at.unwrap_or(end);
        let to = i64::try_from(from).ok()?.saturating_sub(steps).clamp(0, i64::try_from(end).ok()?);
        Some(Walk { to: usize::try_from(to).ok()?, adds_here })
    }

    /// The place that `walk` goes to: `here` when it is the place that the
    /// walk adds.
    pub(crate) fn target<'a>(&'a self, walk: Walk, here: &'a JumpPlace) -> &'a JumpPlace {
        self.places.get(walk.to).unwrap_or(here)
    }

    /// Do `walk`, which [`JumpList::plan`] gave with `here`.
    pub(crate) fn walk(&mut self, walk: Walk, here: JumpPlace) -> JumpPlace {
        if walk.adds_here {
            self.places.push(here);
        }
        self.at = Some(walk.to);
        self.places[walk.to].clone()
    }

    /// `''`: go to the last place, which the place of the cursor at `here`
    /// takes. The walk ends.
    pub(crate) fn swap_last(&mut self, here: JumpPlace) -> Option<JumpPlace> {
        let last = self.places.last_mut()?;
        self.at = None;
        Some(std::mem::replace(last, here))
    }
}

/// The jump lists of the views of one seat, by the name of the view.
#[derive(Debug, Default)]
pub(super) struct Jumps(HashMap<String, JumpList>);

impl Jumps {
    pub(super) fn get(&self, view: &str) -> Option<&JumpList> {
        self.0.get(view)
    }

    pub(super) fn get_mut(&mut self, view: &str) -> &mut JumpList {
        self.0.entry(view.to_owned()).or_default()
    }

    /// The places of each view, oldest first.
    pub(super) fn all(&self) -> HashMap<String, Vec<JumpPlace>> {
        self.0.iter().map(|(view, list)| (view.clone(), list.places.clone())).collect()
    }

    /// Put `lists` in place of every list. No walk stands in them.
    pub(super) fn replace(&mut self, lists: HashMap<String, Vec<JumpPlace>>) {
        self.0 = lists.into_iter().map(|(view, places)| (view, JumpList { places, at: None })).collect();
    }
}

#[cfg(test)]
mod tests;
