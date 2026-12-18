//! The surfaces that the kernel keeps (`paw.surface`): the last good
//! surface of each view that a push gave, and of each window of a seat
//! that the maker of its view gave, each with a revision. A value that
//! fails its check, or a maker that fails, keeps the last good surface
//! with the error as a note over it. A new Lua state starts with no
//! surface.
//!
//! Each window of a surface has view state: its cursor, its scroll, its
//! hover and its selection. The view state makes no undo step, and the
//! project does not save it.

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use paw_scene::cells::Cells;
use paw_scene::surface::{BoxIndex, Lowered, Motion, Only, Surface, reveal};

use crate::grid::{Highlights, Rect, Style};
use crate::closing::Closing;
use crate::view_state::{SeatId, WindowId};

/// A window of a seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct SurfaceKey {
    pub seat: SeatId,
    pub window: WindowId,
}

/// A surface that passed its check, with the index of its boxes.
#[derive(Clone, Debug)]
pub(crate) struct Good {
    pub surface: Rc<Surface>,
    pub index: Rc<BoxIndex>,
    /// A number that no other good surface had.
    pub revision: u64,
}

/// What a push or a maker gave last: the last good surface, and the error
/// of a value after it that the kernel did not keep.
#[derive(Clone, Debug, Default)]
pub(crate) struct Given {
    pub good: Option<Good>,
    pub note: Option<String>,
}

/// The cells of a surface at one size and one scroll.
#[derive(Debug)]
struct Lowering {
    revision: u64,
    size: (i32, i32),
    lowered: Lowered,
    /// The cells at the scroll `at` over the style `ground`.
    cells: Option<Drawing>,
}

/// The cells of a lowered surface, and what they were drawn at: a scroll,
/// the style of the blank cells under the surface, and the revision of the
/// highlight groups that its nodes name.
#[derive(Debug)]
struct Drawing {
    at: [f64; 2],
    ground: Style,
    styles: (u64, bool),
    cells: Cells,
}

/// The surface of one window of a seat, and its view state.
#[derive(Debug, Default)]
struct WindowSurface {
    /// The view that the window shows.
    view: String,
    /// What the maker of the view gave for the window.
    made: Given,
    /// The size in cells that the maker made the surface for, after its
    /// first call.
    made_for: Option<(i32, i32)>,
    /// The maker must run again: the view asked (`paw.surface.changed`).
    stale: bool,
    lowering: Option<Lowering>,
    /// The id of the stop of the cursor.
    cursor: Option<u64>,
    /// Where the box of the cursor was, in cell units of the surface: the
    /// cursor goes to the stop nearest it when its box goes.
    cursor_rect: Option<[f64; 4]>,
    /// The scroll in cells, x and y.
    scroll: [f64; 2],
    hover: Option<u64>,
    selected: Vec<u64>,
    /// The revision of the good surface that the view state follows.
    seen: u64,
}

/// A window that the last whole frame of a seat composed, in the order of
/// the screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    pub area: Rect,
    /// The area with the box around the window, if it has one: what the
    /// window covers.
    pub outer: Rect,
    /// The view of the window.
    pub view: String,
    /// The number of the window of the layout that the window shows.
    pub window: Option<WindowId>,
    /// The highlight group of the background of the window.
    pub background: Option<String>,
    /// The number of the window when it shows a surface.
    pub surface: Option<WindowId>,
    /// The window has the keyboard.
    pub focused: bool,
    /// The window is a box over the windows of the screen.
    pub overlay: bool,
    /// Who takes the mouse of the window when it shows a surface.
    pub mouse: SurfaceMouse,
}

/// What an action over the boxes did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Acted {
    /// The cursor, the scroll, the hover or the selection changed.
    Moved,
    /// Nothing to change: a motion with no stop to go to.
    Still,
    /// A text to show as a message.
    Says(String),
    /// The window shows no good surface.
    NoSurface,
}

/// The cells of `slot` that stay before the first of `covers` that
/// crosses it, in the order of the cells of a row. A cover on the first
/// cell leaves none.
pub(crate) fn before_covers(mut slot: Rect, covers: &[Rect]) -> Rect {
    for cover in covers {
        let cut = cover.intersect(&slot);
        if cut.w > 0 && cut.h > 0 {
            slot.w = (cover.x - slot.x).clamp(0, slot.w);
        }
    }
    slot
}

/// The surfaces of the views and the windows.
#[derive(Debug, Default)]
pub(crate) struct Surfaces {
    pushed: HashMap<String, Given>,
    windows: HashMap<SurfaceKey, WindowSurface>,
    /// The windows of the last whole frame of each seat.
    shown: HashMap<SeatId, Vec<Shown>>,
    /// The windows whose view state changed since their last frame.
    moved: BTreeSet<SurfaceKey>,
    revision: u64,
    pointers: pointer::Pointers,
    animations: animate::Animations,
    /// The windows whose cursor went to another box since the last look.
    cursors: BTreeSet<SurfaceKey>,
    /// A maker runs now. A second make before it ends is refused.
    making_now: bool,
}

/// What a frame draws of the window of a surface.
pub(crate) struct Drawn {
    /// The cells of the window, with no good surface none.
    pub cells: Option<Cells>,
    /// The error of the last value that the kernel did not keep.
    pub note: Option<String>,
    /// The overlays, in cells of the window: the selection, the hover,
    /// then the cursor.
    pub overlays: Vec<(Overlay, Rect)>,
    /// The `info` slot and its text.
    pub info: Option<(Rect, Style, String)>,
}

/// What an overlay of a surface shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overlay {
    Selected,
    Hover,
    Cursor,
}

impl Overlay {
    /// The highlight group of the overlay.
    pub(crate) fn group(self) -> &'static str {
        match self {
            Self::Selected => "SurfaceSelected",
            Self::Hover => "SurfaceHover",
            Self::Cursor => "SurfaceCursor",
        }
    }
}

impl Surfaces {
    fn good(&mut self, surface: Surface) -> Result<Good, String> {
        surface.check().map_err(|error| error.to_string())?;
        self.revision += 1;
        let index = Rc::new(BoxIndex::new(&surface));
        Ok(Good { surface: Rc::new(surface), index, revision: self.revision })
    }

    /// True when the view `view` has a good surface that `paw.surface.set`
    /// gave. A wrong value with no good surface before it gives none.
    pub(crate) fn is_pushed(&self, view: &str) -> bool {
        self.pushed.contains_key(view)
    }

    /// Keep the surface that `paw.surface.set` gave the view `view`, or the
    /// error of the value that it gave.
    ///
    /// # Errors
    ///
    /// The error of a value that the kernel did not keep.
    pub(crate) fn push(&mut self, view: &str, given: Result<Surface, String>) -> Result<(), String> {
        match given.and_then(|surface| self.good(surface)) {
            Ok(good) => {
                self.pushed.insert(view.to_owned(), Given { good: Some(good), note: None });
                Ok(())
            }
            Err(error) => {
                if let Some(entry) = self.pushed.get_mut(view) {
                    entry.note = Some(error.clone());
                }
                Err(error)
            }
        }
    }

    /// The surfaces of the view `view` go: its push, and what its maker
    /// gave each window.
    pub(crate) fn forget(&mut self, view: &str) {
        self.pushed.remove(view);
        self.windows.retain(|_, window| window.view != view);
    }

    /// The maker of `view` runs again for each window of the view.
    pub(crate) fn changed(&mut self, view: &str) {
        for window in self.windows.values_mut().filter(|window| window.view == view) {
            window.stale = true;
        }
    }

    /// True when the view `view` in the window `key` of `size` cells must
    /// get its surface from its maker: the view has no pushed surface,
    /// and the maker did not run for the window, ran for another view or
    /// another size, or the view asked again.
    pub(crate) fn needs_make(&self, key: SurfaceKey, view: &str, size: (i32, i32)) -> bool {
        if self.pushed.contains_key(view) {
            return false;
        }
        self.windows.get(&key).is_none_or(|window| window.view != view || window.stale || window.made_for != Some(size))
    }

    /// Take the right to run a maker. False when a maker runs already:
    /// a maker that makes a surface would call itself until the stack of
    /// Lua ends.
    pub(crate) fn begin_make(&mut self) -> bool {
        !std::mem::replace(&mut self.making_now, true)
    }

    /// The maker that `begin_make` allowed has ended.
    pub(crate) fn end_make(&mut self) {
        self.making_now = false;
    }

    /// The maker of `view` starts for the window `key`: a
    /// `paw.surface.changed` from now on asks for one more call.
    pub(crate) fn making(&mut self, key: SurfaceKey, view: &str) {
        self.window_mut(key, view).stale = false;
    }

    /// Keep what the maker of `view` gave the window `key` at `size`.
    pub(crate) fn made(&mut self, key: SurfaceKey, view: &str, size: (i32, i32), given: Result<Surface, String>) {
        let good = given.and_then(|surface| self.good(surface));
        let window = self.window_mut(key, view);
        window.made_for = Some(size);
        match good {
            Ok(good) => window.made = Given { good: Some(good), note: None },
            Err(error) => window.made.note = Some(error),
        }
    }

    /// The window `key`, made new for `view` when it showed another view.
    fn window_mut(&mut self, key: SurfaceKey, view: &str) -> &mut WindowSurface {
        let window = self.windows.entry(key).or_default();
        if window.view != view {
            *window = WindowSurface { view: view.to_owned(), ..WindowSurface::default() };
        }
        window
    }

    /// What the window `key` of `view` shows: the good surface, if any,
    /// and the note of an error.
    fn given(&self, key: SurfaceKey, view: &str) -> Given {
        let made = || self.windows.get(&key).filter(|window| window.view == view).map(|window| &window.made);
        self.pushed.get(view).or_else(made).cloned().unwrap_or_default()
    }

    /// The good surface that the window `key` shows, with its view state
    /// in line with it.
    fn ready(&mut self, key: SurfaceKey) -> Option<(Good, &mut WindowSurface)> {
        let view = self.windows.get(&key)?.view.clone();
        let good = self.given(key, &view).good?;
        let window = self.windows.get_mut(&key)?;
        window.follow(&good);
        Some((good, window))
    }

    /// The `info` slot and its text for the box of `cursor`, in cells of
    /// the screen, with the style of its highlight group.
    fn info_slot(good: &Good, cursor: Option<u64>, area: Rect, highlights: &Highlights) -> Option<(Rect, Style, String)> {
        let (slot, text) = good.surface.info.as_ref().zip(cursor.and_then(|id| good.surface.stop(id)?.info.clone()))?;
        let r = slot.rect.map(f64::from);
        let style = slot.style.over(slot.hl.as_deref().map_or_else(Style::default, |group| highlights.get(group)));
        let rect = paw_scene::whole([r[0], r[1], r[0] + r[2], r[1] + r[3]]);
        Some((Rect { x: rect.x + area.x, y: rect.y + area.y, ..rect }, style, text))
    }

    /// The `info` slot of each window of a surface in the last whole frame
    /// of `seat`, in the order of the screen, with the areas of the windows
    /// after it, which cover it.
    pub(crate) fn frame_infos(&self, seat: SeatId, highlights: &Highlights) -> Vec<((Rect, Style, String), Vec<Rect>)> {
        let Some(list) = self.shown.get(&seat) else { return Vec::new() };
        list.iter()
            .enumerate()
            .filter_map(|(at, shown)| {
                let key = SurfaceKey { seat, window: shown.surface? };
                let good = self.given(key, &shown.view).good?;
                let cursor = self.windows.get(&key)?.cursor;
                let (rect, style, text) = Self::info_slot(&good, cursor, shown.area, highlights)?;
                Some(((rect.intersect(&shown.area), style, text), list[at + 1..].iter().map(|later| later.outer).collect()))
            })
            .collect()
    }

    /// What a frame draws of the window `key` of `view` in `area`, with
    /// the style `ground` under the surface and the groups of
    /// `highlights` for the nodes that name one.
    pub(crate) fn draw(&mut self, key: SurfaceKey, view: &str, area: Rect, ground: Style, highlights: &Highlights) -> Drawn {
        let given = self.given(key, view);
        self.moved.remove(&key);
        let window = self.window_mut(key, view);
        let Some(good) = given.good else { return Drawn { cells: None, note: given.note, overlays: Vec::new(), info: None } };
        window.follow(&good);
        let size = (area.w, area.h);
        if !window.lowering.as_ref().is_some_and(|lowering| lowering.revision == good.revision && lowering.size == size) {
            let lowered = Lowered::new(&good.surface, [cells_f32(area.w), cells_f32(area.h)]);
            window.lowering = Some(Lowering { revision: good.revision, size, lowered, cells: None });
            window.clamp_scroll(&good.surface);
        }
        let scroll = window.scroll;
        let Some(lowering) = window.lowering.as_mut() else { return Drawn { cells: None, note: given.note, overlays: Vec::new(), info: None } };
        let styles = highlights.revision();
        if !lowering.cells.as_ref().is_some_and(|drawing| same_scroll(drawing.at, scroll) && drawing.ground == ground && drawing.styles == styles) {
            let cells = lowering.lowered.cells(scroll, ground, &|group| highlights.get(group));
            lowering.cells = Some(Drawing { at: scroll, ground, styles, cells });
        }
        let cells = lowering.cells.as_ref().map(|drawing| drawing.cells.clone());
        let lowered = &lowering.lowered;
        let at = |rect: Rect| Rect { x: rect.x + area.x, y: rect.y + area.y, ..rect };
        let mut overlays = Vec::new();
        let marked = window.selected.iter().map(|&id| (Overlay::Selected, id)).chain(window.hover.map(|id| (Overlay::Hover, id))).chain(window.cursor.map(|id| (Overlay::Cursor, id)));
        for (overlay, id) in marked {
            for rect in good.index.rects_of(&good.surface, id) {
                let cells_of = lowered.cells_of(rect, scroll);
                if cells_of.w > 0 && cells_of.h > 0 {
                    overlays.push((overlay, at(cells_of)));
                }
            }
        }
        let info = Self::info_slot(&good, window.cursor, area, highlights);
        let mut drawn = Drawn { cells, note: given.note, overlays, info };
        if let (Some(cells), Some(layer)) = (drawn.cells.as_mut(), self.animations.layers.get(&key)) {
            draw_layer(cells, layer);
        }
        drawn
    }

    /// Run the motion `motion` from the cursor of the window `key`,
    /// `count` times, over what `only` takes. Then scroll the least that
    /// shows the box.
    pub(crate) fn run_motion(&mut self, key: SurfaceKey, motion: Motion, count: Option<u32>, only: Only<'_>) -> Acted {
        let Some((good, window)) = self.ready(key) else { return Acted::NoSurface };
        let Some(to) = good.index.motion(&good.surface, window.cursor, motion, count, only) else { return Acted::Still };
        window.put_cursor(&good, to);
        self.moved.insert(key);
        self.cursors.insert(key);
        Acted::Moved
    }

    /// Put the cursor of the window `key` on the stop `id`. False when the
    /// window has no stop of that id.
    pub(crate) fn set_cursor(&mut self, key: SurfaceKey, id: u64) -> bool {
        let Some((good, window)) = self.ready(key) else { return false };
        if !good.index.has(id) {
            return false;
        }
        window.put_cursor(&good, id);
        self.moved.insert(key);
        self.cursors.insert(key);
        true
    }

    /// Draw the window `key` again in the next frame of a move, with no
    /// change of its view state.
    pub(crate) fn touch(&mut self, key: SurfaceKey) {
        self.moved.insert(key);
    }

    /// The windows whose cursor went to another box since the last call,
    /// each with the box of its cursor now.
    pub(crate) fn take_cursors(&mut self) -> Vec<(SurfaceKey, u64)> {
        let keys: Vec<SurfaceKey> = std::mem::take(&mut self.cursors).into_iter().collect();
        keys.into_iter().filter_map(|key| Some((key, self.windows.get(&key)?.cursor?))).collect()
    }

    /// The id of the stop of the cursor of the window `key`.
    pub(crate) fn cursor(&mut self, key: SurfaceKey) -> Option<u64> {
        self.ready(key).and_then(|(_, window)| window.cursor)
    }

    /// Scroll the window `key` by `by` cells (x and y), in the bounds of
    /// its surface. The cursor stays on its box.
    pub(crate) fn scroll_by(&mut self, key: SurfaceKey, by: [f64; 2]) -> Acted {
        let Some((good, window)) = self.ready(key) else { return Acted::NoSurface };
        let before = window.scroll;
        window.scroll = [before[0] + by[0], before[1] + by[1]];
        window.clamp_scroll(&good.surface);
        if same_scroll(window.scroll, before) {
            return Acted::Still;
        }
        self.moved.insert(key);
        Acted::Moved
    }

    /// The height of the viewport of the window `key` in cells, at its
    /// last frame.
    pub(crate) fn page(&self, key: SurfaceKey) -> f64 {
        self.windows.get(&key).and_then(|window| window.lowering.as_ref()).map_or(0.0, |lowering| lowering.lowered.view_size()[1])
    }

    /// The `info` of the box of the cursor of the window `key`.
    pub(crate) fn info(&mut self, key: SurfaceKey) -> Acted {
        let Some((good, window)) = self.ready(key) else { return Acted::NoSurface };
        match window.cursor.and_then(|id| good.surface.stop(id)?.info.clone()) {
            Some(text) => Acted::Says(text),
            None => Acted::Still,
        }
    }

    /// Set the selection of the window `key` to the stops of `ids`.
    pub(crate) fn select(&mut self, key: SurfaceKey, ids: &[u64]) -> Acted {
        let Some((good, window)) = self.ready(key) else { return Acted::NoSurface };
        window.selected = ids.iter().copied().filter(|&id| good.index.has(id)).collect();
        self.moved.insert(key);
        Acted::Moved
    }

    /// Clear the selection and the hover of the window `key`.
    pub(crate) fn clear(&mut self, key: SurfaceKey) -> Acted {
        let Some((_, window)) = self.ready(key) else { return Acted::NoSurface };
        if window.hover.is_none() && window.selected.is_empty() {
            return Acted::Still;
        }
        window.hover = None;
        window.selected.clear();
        self.moved.insert(key);
        Acted::Moved
    }

    /// The windows of `seat` whose view state changed since their last
    /// frame, taken.
    pub(crate) fn take_moved(&mut self, seat: SeatId) -> Vec<SurfaceKey> {
        let mine: Vec<SurfaceKey> = self.moved.iter().copied().filter(|key| key.seat == seat).collect();
        for key in &mine {
            self.moved.remove(key);
        }
        mine
    }

    /// The windows that the whole frame of `seat` composes start again.
    pub(crate) fn frame_start(&mut self, seat: SeatId) {
        self.shown.entry(seat).or_default().clear();
    }

    /// A window of the whole frame of `seat`, in the order of the screen.
    pub(crate) fn composed(&mut self, seat: SeatId, shown: Shown) {
        self.shown.entry(seat).or_default().push(shown);
    }

    /// The windows of the last whole frame of `seat`, in the order of the
    /// screen.
    pub(crate) fn shown(&self, seat: SeatId) -> &[Shown] {
        self.shown.get(&seat).map_or(&[], Vec::as_slice)
    }

    /// The window of the surface `window` in the last whole frame of
    /// `seat`, when no window after it covers a cell of it.
    pub(crate) fn uncovered(&self, seat: SeatId, window: WindowId) -> Option<&Shown> {
        let list = self.shown.get(&seat)?;
        let at = list.iter().rposition(|shown| shown.surface == Some(window))?;
        let area = list[at].area;
        let covered = list[at + 1..].iter().any(|later| {
            let cut = later.outer.intersect(&area);
            cut.w > 0 && cut.h > 0
        });
        (!covered).then_some(&list[at])
    }

    /// True when the last whole frame of `seat` has a box over its
    /// windows: a frame of a move cannot take it away.
    pub(crate) fn overlaid(&self, seat: SeatId) -> bool {
        self.shown.get(&seat).is_some_and(|list| list.iter().any(|shown| shown.overlay))
    }

}

impl Closing for Surfaces {
    /// The surface of the window and its view state go.
    fn forget_window(&mut self, seat: SeatId, window: WindowId) {
        let key = SurfaceKey { seat, window };
        self.windows.remove(&key);
        self.moved.remove(&key);
        self.cursors.remove(&key);
        self.animations.forget_window(seat, window);
    }

    fn close_seat(&mut self, seat: SeatId) {
        self.windows.retain(|key, _| key.seat != seat);
        self.shown.remove(&seat);
        self.moved.retain(|key| key.seat != seat);
        self.cursors.retain(|key| key.seat != seat);
        self.pointers.close_seat(seat);
        self.animations.close_seat(seat);
    }
}

/// True when two scrolls show the same cells: they differ by far less
/// than a cell.
fn same_scroll(a: [f64; 2], b: [f64; 2]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
}

/// Draw the cells of the layer `layer` of an animation that it drew
/// over the cells `cells` of a window of the same size.
fn draw_layer(cells: &mut Cells, layer: &Cells) {
    for (cell, over) in cells.cells.iter_mut().zip(&layer.cells) {
        if *over != paw_scene::cells::Cell::default() {
            *cell = *over;
        }
    }
}

/// A count of cells as the unit of a surface.
fn cells_f32(count: i32) -> f32 {
    f32::from(i16::try_from(count.max(0)).unwrap_or(i16::MAX))
}

impl WindowSurface {
    /// The view state follows the good surface `good`: on a new revision,
    /// a cursor that has its box stays. No cursor, or a cursor whose box is
    /// gone, goes to the `focus` of the surface when it is a stop, else to
    /// the stop nearest where its box was, else to the first stop. The
    /// hover and the selection keep only stops.
    fn follow(&mut self, good: &Good) {
        if self.seen == good.revision {
            return;
        }
        self.seen = good.revision;
        let index = &good.index;
        let focus = good.surface.focus.filter(|&id| index.has(id));
        self.cursor = match self.cursor {
            Some(id) if index.has(id) => Some(id),
            _ => focus.or_else(|| self.cursor_rect.and_then(|rect| index.nearest_to(&good.surface, rect))).or_else(|| index.first(&good.surface)),
        };
        self.cursor_rect = self.cursor.and_then(|id| index.rect_of(id));
        self.hover = self.hover.filter(|&id| index.has(id));
        self.selected.retain(|&id| index.has(id));
    }

    /// Put the cursor on the stop `id`, and scroll the least that shows
    /// its box.
    fn put_cursor(&mut self, good: &Good, id: u64) {
        self.cursor = Some(id);
        self.cursor_rect = good.index.rect_of(id);
        if let (Some(rect), Some(lowering)) = (self.cursor_rect, &self.lowering) {
            self.scroll = reveal(rect, lowering.lowered.view_size(), self.scroll);
        }
    }

    /// Keep the scroll in the bounds of `surface`: no further than its
    /// size less the viewport.
    fn clamp_scroll(&mut self, surface: &Surface) {
        let Some(lowering) = &self.lowering else { return };
        let view = lowering.lowered.view_size();
        for (axis, scroll) in self.scroll.iter_mut().enumerate() {
            let most = (f64::from(surface.size[axis]) - view[axis]).max(0.0);
            *scroll = scroll.clamp(0.0, most);
        }
    }
}

mod animate;
mod pointer;

pub(crate) use animate::{Outcome, Stop, Verdict};
pub(crate) use pointer::{Held, SurfaceMouse};

#[cfg(test)]
mod tests;
