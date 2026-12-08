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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rows::Row;

    const WINDOW: WindowId = 1;

    fn map() -> RowMap {
        let rows = [
            Row { part: 10, kind: RowKind::Part },
            Row { part: 10, kind: RowKind::Source { lane: 5 } },
            Row { part: 10, kind: RowKind::Take { n: 2 } },
            Row { part: 10, kind: RowKind::Lane { lane: 7 } },
            Row { part: 11, kind: RowKind::Part },
        ];
        RowMap { rows: rows.to_vec(), parts: vec![10, 11], master: Some(99), ..RowMap::default() }
    }

    fn cursor(part: Option<Id>, lane: Option<Id>, take: Option<u32>, source: Option<Id>) -> Cursor {
        Cursor { part, lane, take, source, ..Cursor::default() }
    }

    #[test]
    fn the_row_under_the_cursor_gives_its_scope() {
        let mut heads = HeadScopes::default();
        heads.tell(WINDOW, vec![HeadScope { part: 10, scope: "arrange.head.a".into() }]);
        let rows = [
            ("a lane row", cursor(Some(10), Some(7), None, None), Some("arrange.lane")),
            ("a take row", cursor(Some(10), None, Some(2), None), Some("arrange.take")),
            ("a clip lane row is the head's", cursor(Some(10), None, None, Some(5)), Some("arrange.head.a")),
            ("a part row", cursor(Some(10), None, None, None), Some("arrange.head.a")),
            ("a part with no head keys", cursor(Some(11), None, None, None), None),
            ("the master is in no row", cursor(Some(99), None, None, None), None),
            ("a lane that the map hides", cursor(Some(10), Some(8), None, None), Some("arrange.head.a")),
            ("no part", cursor(None, None, None, None), None),
        ];
        for (what, at, want) in rows {
            let row = RowAt::of(at, at.part, &map());
            assert_eq!(row.scope(&heads, WINDOW), want, "{what}");
        }
    }

    #[test]
    fn a_window_tells_its_scopes_again_and_forgets_them() {
        let mut heads = HeadScopes::default();
        let scope = |part, name: &str| vec![HeadScope { part, scope: name.into() }];
        heads.tell(WINDOW, scope(10, "arrange.head.a"));
        heads.tell(2, scope(10, "arrange.head.b"));
        heads.tell(WINDOW, scope(11, "arrange.head.c"));
        assert_eq!(heads.of(WINDOW, 10), None, "a new list replaces the old one");
        assert_eq!(heads.of(WINDOW, 11), Some("arrange.head.c"));
        heads.forget(WINDOW);
        assert_eq!(heads.of(WINDOW, 11), None, "a closed window has none");
        assert_eq!(heads.of(2, 10), Some("arrange.head.b"), "another window keeps its own");
    }
}
