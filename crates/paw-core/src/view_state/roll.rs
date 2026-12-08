//! The view state of each window of the piano roll: the clips that it
//! edits, its cursor, its scroll, the folds of its rows of pitch and how it
//! shows the modifier stack. `paw.views.pianoroll` reads and writes it
//! through `paw.view_state`, and the keys of the kernel move its cursor.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::Id;

use super::WindowId;

/// How the folds of the rows of pitch were made: `fit` (`zx` and the fit
/// when a clip opens), `zM` (every empty row hidden, with no gap row) or
/// `zK` (the rows of the scale of the key).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PitchFoldMode")]
pub(crate) enum FoldMode {
    #[serde(rename = "fit")]
    Fit,
    #[serde(rename = "zM")]
    Bare,
    #[serde(rename = "zK")]
    Scale,
}

/// The folds of the rows of pitch of a window: the pitches that they hide.
/// A pitch with a note always shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RollFolds")]
pub(crate) struct PitchFolds {
    pub mode: FoldMode,
    /// The hidden pitches, from the highest down.
    pub hidden: Vec<u8>,
}

/// What a window of the roll shows of the modifier stack of its clips
/// (`\m`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) enum Look {
    /// The notes alone.
    #[serde(rename = "notes")]
    Notes,
    /// The notes, and what plays behind them as ghosts.
    #[serde(rename = "notes+played")]
    NotesPlayed,
    /// Only what plays, which the roll does not edit.
    #[serde(rename = "played")]
    Played,
}

/// The view state of one window of the piano roll. It is no undo step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct RollWindow {
    /// The active clip: new notes go into it, and the beats of the roll
    /// count from its start. None before a clip opens.
    #[serde(default)]
    pub clip: Option<Id>,
    /// The clips edited with the active clip, in the order they were added.
    #[serde(default)]
    pub edited: Vec<Id>,
    /// The pitch of the row of the cursor.
    pub pitch: i64,
    /// The tick of the song of the cursor.
    pub tick: i64,
    /// The tick that the last move of time asked for.
    pub want: i64,
    /// The beat at the left edge, from the start of the active clip.
    pub scroll: f64,
    /// The pitch of the top row, or none until the next draw places it.
    #[serde(default)]
    pub top: Option<i64>,
    /// The folds of the rows of pitch, or none with each row open.
    #[serde(default)]
    pub folds: Option<PitchFolds>,
    /// What the window shows of the stack, or none for what the active
    /// clip asks for.
    #[serde(default)]
    pub look: Option<Look>,
}

/// The cursor of a window of the roll: the fields of [`RollWindow`] that a
/// motion moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RollCursor {
    pub pitch: i64,
    pub tick: i64,
    pub want: i64,
}

/// A window before its first clip: the cursor on C4, with the row of C5 at
/// the top.
pub(crate) static START: RollWindow =
    RollWindow { clip: None, edited: Vec::new(), pitch: 60, tick: 0, want: 0, scroll: 0.0, top: Some(72), folds: None, look: None };

impl RollWindow {
    pub(crate) const fn cursor(&self) -> RollCursor {
        RollCursor { pitch: self.pitch, tick: self.tick, want: self.want }
    }
}

impl Default for RollWindow {
    fn default() -> Self {
        START.clone()
    }
}

/// The view state of the windows of the roll of one seat. A window with no
/// entry is at [`START`].
#[derive(Clone, Debug, Default)]
pub(super) struct RollWindows(HashMap<WindowId, RollWindow>);

impl RollWindows {
    pub(super) fn get(&self, window: WindowId) -> &RollWindow {
        self.0.get(&window).unwrap_or(&START)
    }

    /// Give `window` the state `roll`. Gives whether it changed.
    pub(super) fn set(&mut self, window: WindowId, roll: RollWindow) -> bool {
        if *self.get(window) == roll {
            return false;
        }
        self.0.insert(window, roll);
        true
    }

    /// Put the cursor of `window` at `cursor`. Gives whether it moved.
    pub(super) fn set_cursor(&mut self, window: WindowId, cursor: RollCursor) -> bool {
        if self.get(window).cursor() == cursor {
            return false;
        }
        let roll = self.0.entry(window).or_insert_with(|| START.clone());
        roll.pitch = cursor.pitch;
        roll.tick = cursor.tick;
        roll.want = cursor.want;
        true
    }

    /// Give the window `to` the state of the window `from`, but its own
    /// folds: they are the window's, whatever view it shows.
    pub(super) fn copy(&mut self, from: WindowId, to: WindowId) -> bool {
        let folds = self.get(to).folds.clone();
        let roll = RollWindow { folds, ..self.get(from).clone() };
        self.set(to, roll)
    }

    pub(super) fn forget(&mut self, window: WindowId) -> bool {
        self.0.remove(&window).is_some()
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}
