//! The heads that Lua draws for the painter (ADR 0158): a head of an
//! extension or of the user, or a head of the core with a piece that is
//! not of the core. On a whole frame Lua draws such a head once for each
//! state of its row, not selected and selected, at the place of the row,
//! and the painter keeps the cells. A move frame draws the head from the
//! kept cells of its state, with no call of Lua.

use std::collections::HashMap;
use std::rc::Rc;

use paw_scene::cells::{Cells, Rect};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Decline, HeadCells};
use crate::model::Id;
use crate::closing::Closing;
use crate::view_state::{SeatId, WindowId};

/// A row whose head Lua draws: its part, and the curve lane that it shows
/// (none for the row of the part or of the master).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, JsonSchema)]
pub(crate) struct LuaRow {
    pub part: Id,
    #[serde(default)]
    pub lane: Option<Id>,
}

/// A head that Lua draws in a window now: its row, its columns and lines,
/// the key of all that it reads (the same key gives the same cells), its
/// place on the screen, and the cells of it that the window shows, in the
/// cells of the head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LuaHeadAsk {
    pub row: LuaRow,
    pub key: String,
    pub width: u16,
    pub height: u16,
    pub at: Rect,
    pub shown: Rect,
}

/// What the painter keeps of a head that Lua draws: what it was drawn
/// from, and its cells in each state.
#[derive(Debug)]
struct LuaHead {
    key: String,
    width: u16,
    height: u16,
    /// The place of the head on the screen in the frame that asked it.
    at: Rect,
    /// The cells of the head that the window showed when Lua drew it. The
    /// other cells are not the head.
    shown: Rect,
    /// Whether the draw read the cursor or a level: the cells show them as
    /// of that draw, and a move of the cursor does not ask for the key.
    moving: bool,
    cells: Drawn,
}

/// The cells of a head that Lua draws, not selected and selected, or a
/// head that shows pixels, which the painter does not keep.
#[derive(Debug)]
enum Drawn {
    Cells([Option<Rc<HeadCells>>; 2]),
    Pictured,
}

impl LuaHead {
    /// Whether the kept cells are the cells of `ask`: the same key and
    /// size, and all of the cells that the window shows now were shown
    /// when Lua drew them.
    fn holds(&self, ask: &LuaHeadAsk) -> bool {
        self.key == ask.key && self.width == ask.width && self.height == ask.height && self.shown.intersect(&ask.shown) == ask.shown
    }

    fn is_whole(&self) -> bool {
        match &self.cells {
            Drawn::Cells(states) => states.iter().all(Option::is_some),
            Drawn::Pictured => true,
        }
    }
}

/// The heads that Lua draws, by window and row.
#[derive(Default)]
pub(crate) struct LuaHeads {
    windows: HashMap<WindowId, HashMap<LuaRow, LuaHead>>,
}

/// What Lua drew of a head in one state, besides its cells: the place of
/// its meter and of the level at its input (the overlays of the kernel
/// draw the levels there), the column of the marks on the part, and
/// whether it shows pixels, and whether it read the cursor or a level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LuaDrawn {
    pub meter: Option<Rect>,
    pub input: Option<Rect>,
    pub name_at: Option<i32>,
    pub pictured: bool,
    pub moving: bool,
}

impl Closing for LuaHeads {
    fn forget_window(&mut self, seat: SeatId, window: WindowId) {
        self.windows.forget_window(seat, window);
    }
}

impl LuaHeads {
    /// Take the heads that Lua draws in `window` now, in place of the
    /// heads that it drew before. Gives the index of each head of `asks`
    /// whose cells are not kept for each state: Lua draws those.
    pub(crate) fn tell(&mut self, window: WindowId, asks: Vec<LuaHeadAsk>) -> Vec<usize> {
        let mut before = self.windows.remove(&window).unwrap_or_default();
        let mut now = HashMap::with_capacity(asks.len());
        let mut missing = Vec::new();
        for (index, ask) in asks.into_iter().enumerate() {
            let head = match before.remove(&ask.row) {
                Some(head) if head.holds(&ask) => LuaHead { at: ask.at, ..head },
                _ => LuaHead { key: ask.key, width: ask.width, height: ask.height, at: ask.at, shown: ask.shown, moving: false, cells: Drawn::Cells([None, None]) },
            };
            if !head.is_whole() {
                missing.push(index);
            }
            now.insert(ask.row, head);
        }
        if !now.is_empty() {
            self.windows.insert(window, now);
        }
        missing
    }

    /// Keep `cells`, which Lua drew for the head of `row` in `window` in the
    /// state `selected`, with what `drawn` tells of them. False when Lua
    /// does not draw that head now (`tell`).
    pub(crate) fn keep(&mut self, window: WindowId, row: LuaRow, selected: bool, cells: Cells, drawn: LuaDrawn) -> bool {
        let Some(head) = self.windows.get_mut(&window).and_then(|rows| rows.get_mut(&row)) else {
            return false;
        };
        head.moving |= drawn.moving;
        if drawn.pictured {
            head.cells = Drawn::Pictured;
            return true;
        }
        if let Drawn::Cells(states) = &mut head.cells {
            let LuaDrawn { meter, input, name_at, .. } = drawn;
            states[usize::from(selected)] = Some(Rc::new(HeadCells { cells, hits: Vec::new(), meter, input, name_at }));
        }
        true
    }

    /// The kept cells of the head of `row` in `window`, `width` columns
    /// and `height` lines, in the state `selected`; none when Lua does not
    /// draw that head.
    ///
    /// # Errors
    ///
    /// The cells of that state or of that size are not kept, or the head
    /// shows pixels.
    pub(crate) fn cells(&self, window: WindowId, row: LuaRow, width: u16, height: u16, selected: bool) -> Option<Result<Rc<HeadCells>, Decline>> {
        let head = self.windows.get(&window)?.get(&row)?;
        Some(match &head.cells {
            Drawn::Pictured => Err(Decline::HeadPicture),
            Drawn::Cells(_) if head.width != width || head.height != height => Err(Decline::Head),
            Drawn::Cells(states) => states[usize::from(selected)].clone().ok_or(Decline::Head),
        })
    }

    /// The place on the screen of the head of `row` in `window`, which Lua
    /// draws: where its cells are to keep. None when Lua does not draw it.
    pub(crate) fn place(&self, window: WindowId, row: LuaRow) -> Option<Rect> {
        Some(self.windows.get(&window)?.get(&row)?.at)
    }

    /// Whether a head of `window` read the cursor or a level when Lua drew
    /// it. A move of the cursor alone does not draw that window again from
    /// the kept cells: the head shows the state as of its draw.
    pub(crate) fn reads_moving(&self, window: WindowId) -> bool {
        self.windows.get(&window).is_some_and(|rows| rows.values().any(|head| head.moving))
    }

    /// Forget the cells of each kept head: a highlight group changed. The
    /// rows stay the rows of the heads that Lua draws, so that the painter
    /// declines them until Lua draws them again.
    pub(crate) fn forget(&mut self) {
        for head in self.windows.values_mut().flat_map(HashMap::values_mut) {
            if let Drawn::Cells(states) = &mut head.cells {
                *states = [None, None];
                head.moving = false;
            }
        }
    }
}

#[cfg(test)]
mod tests;
