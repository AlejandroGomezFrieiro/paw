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
use serde::{Deserialize, Serialize};

use super::{Action, Binding};
use crate::model::Id;
use crate::view_state::{GridRegion, GrowShape, MemberShape, RegionMade, SelectionFamily, SelectionMember, SelectionSet, beat_of, tick_of};

/// A built-in operator, by the name of its action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operator {
    /// `operator.delete` (`d`): take the region out, into a register.
    Delete,
    /// `operator.yank` (`y`): copy the region into a register.
    Yank,
    /// `operator.change` (`c`): take the stretch of time out, into a
    /// register, and put a new clip there to fill in insert mode.
    Change,
}

impl Operator {
    /// The operator of the action `name`, if the kernel has it.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "operator.delete" => Self::Delete,
            "operator.yank" => Self::Yank,
            "operator.change" => Self::Change,
            _ => return None,
        })
    }

    /// The verb of the message of the operator.
    pub(crate) const fn verb(self) -> &'static str {
        match self {
            Self::Delete | Self::Change => "deleted",
            Self::Yank => "yanked",
        }
    }

    /// True when the operator takes the region out of the project.
    pub(crate) const fn removes(self) -> bool {
        matches!(self, Self::Delete | Self::Change)
    }

    /// True when the kernel runs the operator on the notes of the piano
    /// roll: `c` there opens insert mode in Lua.
    pub(crate) const fn edits_notes(self) -> bool {
        matches!(self, Self::Delete | Self::Yank)
    }

    /// True when the kernel runs the operator on the range of visual mode
    /// of the arrange view: `c` there opens insert mode in Lua.
    pub(crate) const fn takes_visual_range(self) -> bool {
        matches!(self, Self::Delete | Self::Yank)
    }
}

/// A built-in text object, by the name of its action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Object {
    /// `object.clip` (`ic`): the clip under the cursor.
    Clip,
    /// `object.note` (`in`) and `object.note_around` (`an`) of the piano
    /// roll: the note under the cursor and the next notes of its voice,
    /// with `around` up to where the next note of the voice starts.
    Note { around: bool },
}

impl Object {
    /// The text object of the action `name`, if the kernel has it.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "object.clip" => Self::Clip,
            "object.note" => Self::Note { around: false },
            "object.note_around" => Self::Note { around: true },
            _ => return None,
        })
    }
}

/// A built-in edit of the arrange view or the piano roll that a key
/// runs, by the name of its action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edit {
    /// `edit.delete_clip` (`x`): the operator `d` on the clip under the
    /// cursor.
    DeleteClip,
    /// `edit.paste` (`p`): put the register after the clip under the
    /// cursor, or its parts below the part of the cursor.
    Paste,
    /// `edit.paste_before` (`P`): put the register at the cursor, or its
    /// parts above the part of the cursor.
    PasteBefore,
    /// `edit.delete_note` (`x` of the piano roll): the operator `d` on the
    /// note under the cursor.
    DeleteNote,
    /// `note.pitch by=N` (`+`, `-`, `Ctrl-a`, `Ctrl-x` of the piano roll):
    /// the note under the cursor `N` semitones higher for each of the
    /// count, and the cursor with it.
    NotePitch { by: i32 },
    /// `note.velocity by=N` (`]`, `[` of the piano roll): the note under
    /// the cursor `N` steps of velocity louder for each of the count.
    NoteVelocity { by: i32 },
    /// `undo` (`u`) and `redo` (`Ctrl-r`): move in the undo tree, once for
    /// each of the count, and say what moved.
    History { redo: bool },
    /// An edit of normal mode in a text buffer (`text.join`).
    Text(crate::textbuf::edit::TextKey),
}

impl Edit {
    /// The edit of the action line `line`, if the kernel has it.
    pub(crate) fn named(line: &str) -> Option<Self> {
        let by = |arg: &str| arg.strip_prefix("by=")?.parse::<i32>().ok();
        Some(match line.split_once(' ') {
            Some(("note.pitch", arg)) => Self::NotePitch { by: by(arg)? },
            Some(("note.velocity", arg)) => Self::NoteVelocity { by: by(arg)? },
            Some(_) => return None,
            None => match line {
                "edit.delete_clip" => Self::DeleteClip,
                "edit.paste" => Self::Paste,
                "edit.paste_before" => Self::PasteBefore,
                "edit.delete_note" => Self::DeleteNote,
                "undo" => Self::History { redo: false },
                "redo" => Self::History { redo: true },
                _ => return crate::textbuf::edit::TextKey::named(line).map(Self::Text),
            },
        })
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
    /// A built-in text object: what it names at the cursor.
    Object(Object, Rc<Binding>),
    /// A motion or a text object in Lua.
    Lua(Rc<Binding>),
    /// The range of visual mode: from where it started to the cursor.
    Visual,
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
#[schemars(rename = "OperatorRegion")]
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

/// The grid cell that holds the cursor, as Lua read it at the end of its
/// last turn: the tick of the cursor, and the tick of the next line of the
/// grid after it. A range of time in visual mode ends at the end of the
/// cell of its later end, and only Lua knows the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TimeCell {
    pub at: i64,
    pub to: i64,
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

    /// The region that the range of visual mode `set` covers with the
    /// cursor at `at` (`tick` is the tick of its beat), as `paw.selection`
    /// gives it to an operator: the rows and the beats between the two ends,
    /// and for a stretch of time up to the end of the grid cell of its later
    /// end, as Lua read it in `cell`. None when the range is not one
    /// that the kernel can read as Lua does: a set with other members, one
    /// that a text object made, a rectangle, a stretch of time whose later
    /// end is not where `cell` is, or a set that is not a range.
    pub(crate) fn of_visual(set: &SelectionSet, at: CursorPlace, tick: i64, cell: Option<TimeCell>) -> Option<Self> {
        let grow = set.grow.filter(|_| set.family == SelectionFamily::Ranges && set.members.is_empty() && set.made.is_none())?;
        let fixed = CursorPlace { row: row_number(grow.row), beat: grow.col };
        let (r0, r1) = (fixed.row.min(at.row), fixed.row.max(at.row));
        let (c0, c1) = (fixed.beat.min(at.beat), fixed.beat.max(at.beat));
        match grow.shape {
            GrowShape::Rows => Some(Self { kind: RegionKind::Line, r0, r1, c0, c1 }),
            GrowShape::Time => {
                let later = tick.max(tick_of(grow.col));
                let cell = cell.filter(|cell| cell.at == later && cell.to > later)?;
                Some(Self { kind: RegionKind::Char, r0, r1, c0, c1: beat_of(cell.to) })
            }
            GrowShape::Rectangle => None,
        }
    }

    /// The set of one range in `view` that this region is, as
    /// `paw.selection` gives it: the change that `.` does again.
    pub(crate) fn as_set(&self, view: &str) -> serde_json::Value {
        let kind = match self.kind {
            RegionKind::Char => MemberShape::Char,
            RegionKind::Line => MemberShape::Line,
        };
        let region = GridRegion {
            view: Some(view.to_owned()),
            kind: Some(kind),
            r0: Some(f64::from(self.r0)),
            r1: Some(f64::from(self.r1)),
            c0: Some(self.c0),
            c1: Some(self.c1),
            made: Some(RegionMade::Selection),
        };
        let set = SelectionSet {
            view: Some(view.to_owned()),
            family: SelectionFamily::Ranges,
            kind: None,
            members: vec![SelectionMember { region, thing: None }],
            primary: Some(1),
            grow: None,
            made: None,
            row: None,
            col: None,
        };
        serde_json::to_value(set).unwrap_or_default()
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

/// The number of a row that a set keeps as a float.
fn row_number(row: f64) -> u32 {
    row.round().max(1.0).to_string().parse().unwrap_or(u32::MAX)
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


/// The level of a message, as `paw.notify` takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "NotifyLevel")]
pub(crate) enum Level {
    Info,
    Warn,
    Error,
}

/// A message of a built-in command, with its level.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct Said {
    pub text: String,
    pub level: Level,
}

/// What a command that the kernel ran leaves to Lua at the end of the
/// turn, or before the next key that Lua takes: the place of the change
/// list, its message, and a move of the cursor of an editor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Done {
    /// Where the command changed the project: the part and the beat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edited: Option<crate::view_state::AutoPlace>,
    /// Where the command changed the notes of a piano roll: the pitch and
    /// the beat from the start of its active clip, as its grid gives a
    /// place (`{ row, col }`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edited_cell: Option<(f64, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Said>,
    /// A new MIDI clip that the operator `c` made: Lua opens it in the
    /// editor of its kind (`paw.editor.open`) in insert mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insert: Option<Id>,
    /// A motion moved the cursor of an editor of notes: Lua moves the
    /// cursor of each other window on its clip (`paw.editor.follow`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub moved: bool,
}
