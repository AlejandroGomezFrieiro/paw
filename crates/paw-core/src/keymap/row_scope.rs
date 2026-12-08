//! The scope of the keys of the row of the arrange view that the cursor is
//! on: the first scope of the key lookup there (ADR 0127, part 4, step 3).
//! `view:subscope()` of the arrange view and the lookup of the kernel read
//! this one rule, so a move that the kernel takes gives the next key the
//! scope of its new row with no call into Lua.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::Deserialize;

use super::actions::{on_row, part_of};
use crate::model::{Id, Project};
use crate::rows::{RowKind, RowMap};
use crate::view_state::{Cursor, WindowId};

/// The scope of the keys of an automation lane row.
const LANE: &str = "arrange.lane";
/// The scope of the keys of a take lane row.
const TAKE: &str = "arrange.take";

/// The scope of the keys of the head that draws the row of one part.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct HeadScope {
    pub part: Id,
    pub scope: String,
}

/// The scopes of the keys of the heads, by window and part. Lua tells the
/// scopes of a window when what decides the heads changes
/// (paw/heads.tl). A part with no entry has a head with no keys.
#[derive(Debug, Default)]
pub(crate) struct HeadScopes(HashMap<WindowId, HashMap<Id, String>>);

impl HeadScopes {
    /// Keep `scopes` as the scopes of the heads of the window `window`.
    pub(crate) fn tell(&mut self, window: WindowId, scopes: Vec<HeadScope>) {
        self.0.insert(window, scopes.into_iter().map(|head| (head.part, head.scope)).collect());
    }

    /// Forget the scopes of the window `window`, which closed.
    pub(crate) fn forget(&mut self, window: WindowId) {
        self.0.remove(&window);
    }

    fn of(&self, window: WindowId, part: Id) -> Option<&str> {
        self.0.get(&window)?.get(&part).map(String::as_str)
    }
}

/// The kind of the row that the cursor is on, as the key lookup reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowAt {
    /// An automation lane row.
    Lane,
    /// A take lane row.
    Take,
    /// The row of a part or of one of its clip lanes: the keys of the head
    /// of the part come first.
    Part(Option<Id>),
}

impl RowAt {
    /// The row of `map` that `cursor` is on. `part` is the part that the
    /// cursor shows: the head of its row gives the scope.
    pub(crate) fn of(cursor: Cursor, part: Option<Id>, map: &RowMap) -> Self {
        match map.rows.iter().find(|row| on_row(&cursor, row)).map(|row| row.kind) {
            Some(RowKind::Lane { .. }) => Self::Lane,
            Some(RowKind::Take { .. }) => Self::Take,
            Some(RowKind::Part | RowKind::Source { .. }) | None => Self::Part(part),
        }
    }

    /// The row of `map` that `cursor` is on, on the part that `cursor`
    /// shows in `project`.
    pub(crate) fn of_cursor(cursor: Cursor, map: &RowMap, project: &Project) -> Self {
        Self::of(cursor, part_of(cursor, project), map)
    }

    /// The scope of the keys of the row in the window `window`, or none
    /// when the row has no keys of its own.
    pub(crate) fn scope(self, heads: &HeadScopes, window: WindowId) -> Option<&str> {
        match self {
            Self::Lane => Some(LANE),
            Self::Take => Some(TAKE),
            Self::Part(part) => heads.of(window, part?),
        }
    }
}
