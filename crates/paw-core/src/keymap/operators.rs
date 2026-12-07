//! The operators of the kernel (ADR 0139): the region that the keys after
//! an operator give, and the built-in operators that act on a region with
//! no call into Lua.
//!
//! An operator waits for its region in the kernel ([`super::Waiting`]).
//! The operator's own key again gives whole rows, and a built-in motion
//! gives the region from the cursor to where it moves. A built-in operator
//! acts on the region when the kernel has all that it needs. Else the
//! operator runs one time in Lua with the region, or with the motion or
//! text object of Lua that gives it (`paw.keymap.operate`).

use std::rc::Rc;

use schemars::JsonSchema;
use serde::Serialize;

use super::{Action, Binding};
use crate::model::Id;

/// A built-in operator, by the name of its action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operator {
    /// `operator.delete` (`d`): take the region out, into a register.
    Delete,
    /// `operator.yank` (`y`): copy the region into a register.
    Yank,
}

impl Operator {
    /// The operator of the action `name`, if the kernel has it.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "operator.delete" => Self::Delete,
            "operator.yank" => Self::Yank,
            _ => return None,
        })
    }

    /// The verb of the message of the operator.
    pub(crate) const fn verb(self) -> &'static str {
        match self {
            Self::Delete => "deleted",
            Self::Yank => "yanked",
        }
    }
}

/// What gives the region of an operator.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    /// The operator's own key again: whole rows from the cursor, as many
    /// as the count.
    Rows,
    /// A built-in motion: from the cursor to where it moves.
    Motion(Action, Rc<Binding>),
    /// A motion or a text object in Lua.
    Lua(Rc<Binding>),
}

/// The shape of a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RegionKind {
    /// A stretch of time on the rows.
    Char,
    /// Whole rows.
    Line,
}

/// A region of the arrange view, as `paw.keymap` gives it to an operator:
/// rows `r0` to `r1` (from 1), beats `c0` up to `c1`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Region {
    pub kind: RegionKind,
    pub r0: u32,
    pub r1: u32,
    pub c0: f64,
    pub c1: f64,
}

/// A place of the cursor: a row of the view (from 1) and a beat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CursorPlace {
    pub row: u32,
    pub beat: f64,
}

impl Region {
    /// `count` whole rows from the row of `at`.
    pub(crate) fn rows(at: CursorPlace, count: u32) -> Self {
        let r1 = at.row.saturating_add(count.max(1) - 1);
        Self { kind: RegionKind::Line, r0: at.row, r1, c0: at.beat, c1: at.beat }
    }

    /// The region from `from` to `to`: whole rows for a motion over rows,
    /// else the time between the two places. None when a motion that is
    /// not over rows did not move.
    pub(crate) fn between(from: CursorPlace, to: CursorPlace, linewise: bool) -> Option<Self> {
        if !linewise && from == to {
            return None;
        }
        let kind = if linewise { RegionKind::Line } else { RegionKind::Char };
        Some(Self {
            kind,
            r0: from.row.min(to.row),
            r1: from.row.max(to.row),
            c0: from.beat.min(to.beat),
            c1: from.beat.max(to.beat),
        })
    }

    /// The parts of `rows` (the parts on the rows of the view, from the
    /// top) that the region covers.
    pub(crate) fn parts<'a>(&self, rows: &'a [Id]) -> &'a [Id] {
        let len = u32::try_from(rows.len()).unwrap_or(u32::MAX);
        let first = self.r0.max(1);
        if first > len {
            return &[];
        }
        let to = self.r1.min(len);
        rows.get(usize::try_from(first - 1).unwrap_or(0)..usize::try_from(to).unwrap_or(0)).unwrap_or(&[])
    }
}

/// The part that the cursor goes to after whole rows from `r0` went: the
/// part at that row among `parts`, the parts of the scope that stay, or
/// the last of them (`settle` of the default keys).
pub(crate) fn settle(r0: u32, parts: &[Id]) -> Option<Id> {
    let len = parts.len();
    if len == 0 {
        return None;
    }
    let index = usize::try_from(r0).unwrap_or(usize::MAX).clamp(1, len) - 1;
    parts.get(index).copied()
}

/// The words of a count of parts: `part Bass` for one, `3 parts` for more.
pub(crate) fn parts_words(names: &[String]) -> String {
    match names {
        [one] => format!("part {one}"),
        many => format!("{} parts", many.len()),
    }
}

/// A value that a built-in operator put in a register.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Filled {
    /// What the register holds, as `paw.keymap.getreg` gives it.
    #[schemars(extend("x-teal" = "Meta"))]
    pub value: serde_json::Value,
    /// A yank: the value also goes to the register `0`.
    pub yank: bool,
}

/// The level of a message, as `paw.notify` takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Level {
    Info,
    Warn,
}

/// A message of a built-in command, with its level.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct Said {
    pub text: String,
    pub level: Level,
}

/// What a command that the kernel ran leaves to Lua at the end of the
/// turn, or before the next key that Lua takes: the register that it
/// filled, the keys that `.` types again, the place of the change list
/// and its message.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Done {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub register: Option<Filled>,
    /// The keys of the command, when it changed the project and its
    /// binding is a [`super::Repeat::Atom`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Vec<String>>,
    /// Where the command changed the project: the part and the beat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edited: Option<crate::view_state::AutoPlace>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Said>,
}
