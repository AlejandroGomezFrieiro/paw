//! `paw.api`: the surfaces of views (`crate::surfaces`), as `paw.surface`
//! gives them; the window of a frame that shows one; and the actions over
//! its boxes (`crate::keymap::BoxAction`).

use mlua::{Lua, LuaSerdeExt, Value as LuaValue};
use schemars::JsonSchema;
use serde::Serialize;
use paw_scene::surface::Surface;

use crate::grid::Rect;
use crate::keymap::{BoxAction, box_only};
use crate::events::{KernelEvent, SurfaceCursor};
use crate::messages::Level;
use crate::surfaces::{Acted, Shown, SurfaceKey, SurfaceMouse};
use crate::view_state::WindowId;

use super::typed::Raw;
use super::{Entry, Shared, call_kernel};

/// The highlight group of the note of an error over a surface.
const NOTE: &str = "SurfaceNote";

/// A surface that Lua gave, or the reason that it is not one.
fn surface_of(lua: &Lua, value: LuaValue) -> Result<Surface, String> {
    lua.from_value::<Surface>(value).map_err(|error| crate::kernel::told(&error))
}

/// What the maker of `view` gives the window `window` of `size` cells
/// (`paw._kernel.surface`).
fn make(lua: &Lua, sh: &Shared, view: &str, window: WindowId, size: (i32, i32)) -> Result<Surface, String> {
    let value: LuaValue = call_kernel(lua, sh, Entry::Surface, (view, window, size.0, size.1)).map_err(|error| crate::kernel::told(&error))?;
    match value {
        LuaValue::String(error) => Err(error.to_string_lossy()),
        value => surface_of(lua, value),
    }
}

/// The window `window` of the seat whose turn it is.
fn key_of(sh: &Shared, window: WindowId) -> SurfaceKey {
    SurfaceKey { seat: sh.view_state.borrow().seat(), window }
}

/// A window of a surface in a whole frame: the number of its window, its
/// view, where it is, its background and whether it has the keyboard.
pub(crate) struct Placed<'a> {
    pub window: WindowId,
    pub view: &'a str,
    pub area: Rect,
    pub background: Option<&'a str>,
    pub focused: bool,
}

/// Draw the window `placed` of a whole frame: the maker of its view runs
/// first when the window needs a new surface.
pub(crate) fn draw_whole(lua: &Lua, sh: &Shared, placed: &Placed<'_>) {
    let key = key_of(sh, placed.window);
    if let Err(why) = made_for(lua, sh, placed.window, placed.view, (placed.area.w, placed.area.h)) {
        sh.notify(why, Level::Warn);
    }
    draw(sh, key, placed, false);
}

/// Call the maker of `view` for the window `window` of `size` cells when
/// the window needs a new surface of that size.
///
/// A maker that asks for a make (`view:go`, `paw.surface.ready`) is an
/// error: the call gives the text of it to that maker.
fn made_for(lua: &Lua, sh: &Shared, window: WindowId, view: &str, size: (i32, i32)) -> Result<(), String> {
    let key = key_of(sh, window);
    if !sh.surfaces.borrow().needs_make(key, view, size) {
        return Ok(());
    }
    if !sh.surfaces.borrow_mut().begin_make() {
        return Err("make inside a make: a maker must not call view:go".to_owned());
    }
    sh.surfaces.borrow_mut().making(key, view);
    let made = make(lua, sh, view, window, size);
    let mut surfaces = sh.surfaces.borrow_mut();
    surfaces.end_make();
    surfaces.made(key, view, size, made);
    Ok(())
}

/// Write the `info` slot of a window of `area`. A window in `covers` is
/// drawn after the window: the slot keeps only the cells before the first
/// cover that crosses it, so no tail of the text shows beside the cover.
fn put_info(grid: &mut crate::grid::Grid, area: Rect, (rect, style, text): &(Rect, crate::grid::Style, String), covers: &[Rect]) {
    let slot = crate::surfaces::before_covers(rect.intersect(&area), covers);
    if slot.w > 0 && slot.h > 0 {
        grid.fill(slot, slot, Some(' '), *style);
        grid.text(slot, slot.x, slot.y, text, *style);
    }
}

/// Write the `info` slot of each window of a surface in the whole frame
/// that Lua drew, after the windows over it, so that each slot stops at
/// the window that covers it.
pub(crate) fn draw_infos(sh: &Shared) {
    let seat = sh.view_state.borrow().seat();
    let highlights = sh.screen.highlights.borrow();
    let infos = sh.surfaces.borrow().frame_infos(seat, &highlights);
    let mut grid = sh.screen.grid.borrow_mut();
    for (info, covers) in &infos {
        let area = info.0;
        put_info(&mut grid, area, info, covers);
    }
}

/// Draw the window `placed` of `key` from what the kernel keeps: the
/// cells of the last good surface, the overlays of the view state, the
/// `info` of the box of the cursor and the note of an error. The
/// terminal cursor goes to the top left cell of the box of the cursor
/// of a window with the keyboard.
fn draw(sh: &Shared, key: SurfaceKey, placed: &Placed<'_>, with_info: bool) {
    let area = placed.area;
    let highlights = sh.screen.highlights.borrow();
    let drawn = sh.surfaces.borrow_mut().draw(key, placed.view, area, highlights.get(placed.background.unwrap_or("Normal")), &highlights);
    let mut grid = sh.screen.grid.borrow_mut();
    if let Some(cells) = &drawn.cells {
        grid.put_cells(cells, area.x, area.y, area);
    }
    for (overlay, rect) in &drawn.overlays {
        grid.fill(area, *rect, None, highlights.get(overlay.group()));
    }
    if let Some(info) = drawn.info.as_ref().filter(|_| with_info) {
        put_info(&mut grid, area, info, &[]);
    }
    if let Some(note) = &drawn.note {
        grid.text(area, area.x, area.y, &format!("{}: {note}", placed.view), highlights.get(NOTE));
    }
    let cursor = drawn.overlays.iter().rev().find(|(overlay, _)| *overlay == crate::surfaces::Overlay::Cursor);
    if placed.focused
        && let Some((_, rect)) = cursor
        && let (Ok(x), Ok(y)) = (u16::try_from(rect.x), u16::try_from(rect.y))
    {
        sh.screen.cursor.set(Some((x, y)));
    }
}

/// What Lua tells of a window of a frame that the composed window does not
/// keep: the window is a box over the others (`overlay`), who takes its
/// mouse, and the number of the window of the layout that it shows.
pub(crate) struct Flags {
    pub overlay: bool,
    pub mouse: SurfaceMouse,
    pub number: Option<WindowId>,
}

/// Keep a window of the whole frame of the seat whose turn it is, in the
/// order of the screen: what a frame of a move, a frame of a scroll and
/// the pointer read.
pub(crate) fn composed(sh: &Shared, window: &crate::compose::Window, flags: Flags) {
    let Flags { overlay, mouse, number } = flags;
    let seat = sh.view_state.borrow().seat();
    let (surface, focused) = match window.content {
        crate::compose::Content::Surface { window, focused } => (Some(window), focused),
        _ => (None, false),
    };
    let outer = match window.edge {
        crate::compose::WindowEdge::Box { .. } => Rect { x: window.area.x - 1, y: window.area.y - 1, w: window.area.w + 2, h: window.area.h + 2 },
        _ => window.area,
    };
    let shown = Shown { area: window.area, outer, view: window.view.clone(), window: number, background: window.background.clone(), surface, focused, overlay, mouse };
    sh.surfaces.borrow_mut().composed(seat, shown);
}

/// Tell a listener of `surface.cursor` where the cursor of each window of
/// a surface went since the last end of a turn.
pub(crate) fn tell_cursors(sh: &Shared) {
    let moved = sh.surfaces.borrow_mut().take_cursors();
    if moved.is_empty() || !sh.view_state.borrow().listens(SurfaceCursor::NAME) {
        return;
    }
    for (key, id) in moved {
        sh.turn_end.tell(KernelEvent::SurfaceCursor(SurfaceCursor { seat: key.seat, window: key.window, id }));
    }
}

/// A whole frame of the seat whose turn it is starts.
pub(crate) fn frame_start(sh: &Shared) {
    let seat = sh.view_state.borrow().seat();
    sh.surfaces.borrow_mut().frame_start(seat);
}

/// Draw again the windows of surfaces of the seat whose turn it is whose
/// view state changed, over the frame drawn last, with no call into Lua.
/// Then the kernel draws its own live parts again: the rows along the
/// bottom show the keys that wait no more. False when the frame must be
/// whole: no window of a surface moved, a window that moved is covered,
/// gone from the frame, or under a live part, Lua draws a live part, or
/// the frame has a box over the windows.
pub(crate) fn move_frame(sh: &Shared) -> bool {
    let seat = sh.view_state.borrow().seat();
    let moved = sh.surfaces.borrow_mut().take_moved(seat);
    if moved.is_empty() {
        return false;
    }
    let shown: Option<Vec<(SurfaceKey, Shown)>> = moved.iter().map(|&key| Some((key, sh.surfaces.borrow().uncovered(seat, key.window)?.clone()))).collect();
    let Some(shown) = shown else { return false };
    if sh.surfaces.borrow().overlaid(seat) {
        return false;
    }
    {
        let grid = sh.screen.grid.borrow();
        let under_live = |area: Rect| grid.live.iter().any(|live| live.rect.intersect(&area).w > 0 && live.rect.intersect(&area).h > 0);
        if !grid.strips.is_empty() || sh.screen.bars.live_lua.get() || !grid.live_all_kernel() || shown.iter().any(|(_, at)| under_live(at.area)) {
            return false;
        }
    }
    for (key, at) in &shown {
        let placed = Placed { window: key.window, view: &at.view, area: at.area, background: at.background.as_deref(), focused: at.focused };
        draw(sh, *key, &placed, true);
    }
    super::bars_frame(sh);
    true
}

/// Run the action `action` of the command line `line` `count` times in the
/// window `window` of the seat whose turn it is.
pub(crate) fn act(sh: &Shared, window: WindowId, action: BoxAction, line: &str, count: Option<u32>) -> Acted {
    let key = key_of(sh, window);
    let mut surfaces = sh.surfaces.borrow_mut();
    match action {
        BoxAction::Motion(motion) => surfaces.run_motion(key, motion, count, box_only(line)),
        BoxAction::Scroll { rows, columns, pages } => {
            let times = f64::from(count.unwrap_or(1));
            let page = surfaces.page(key);
            surfaces.scroll_by(key, [columns * times, (rows + pages * page) * times])
        }
        BoxAction::Info => surfaces.info(key),
        BoxAction::Clear => surfaces.clear(key),
    }
}

/// Run the action `action` of the binding `line` in the window of a
/// surface that has the keys of the seat whose turn it is, and ask the
/// frame of a move: it shows what the action did, and takes the keys
/// that waited off the bottom rows. False when the kernel cannot: the
/// window shows no good surface.
pub(crate) fn run_keyed(sh: &Shared, window: WindowId, action: BoxAction, line: &str, count: Option<u32>) -> bool {
    match act(sh, window, action, line, count) {
        Acted::NoSurface => false,
        Acted::Still => {
            sh.surfaces.borrow_mut().touch(key_of(sh, window));
            super::ask_move(sh);
            true
        }
        Acted::Moved => {
            super::ask_move(sh);
            true
        }
        Acted::Says(text) => {
            sh.messages.borrow_mut().push(text, Level::Info, sh.clock.now());
            super::ask_redraw_line(sh);
            true
        }
    }
}

/// What an action over the boxes did (`paw.api.surface_act`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct BoxActed {
    /// The kernel ran it: the window shows a surface.
    pub ran: bool,
    /// The text that `box.info` shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
}

functions! {
    /// Keep `surface` as the surface of each window of the view `view`,
    /// and draw the screen again. A value that paw cannot keep is an
    /// error: the last good surface stays, with the error over it.
    /// @type function(view: string, surface: types.Surface)
    fn surface_set(lua, sh, view: String, surface: Raw) -> () {
        let pushed = sh.surfaces.borrow_mut().push(&view, surface_of(lua, surface.0));
        super::ask_redraw(&sh);
        pushed.map_err(|error| mlua::Error::runtime(format!("the surface of {view}: {error}")))
    }
    /// The window `window` of the seat whose turn it is closed: its
    /// surface and its view state go.
    fn surface_window_closed(_, sh, window: WindowId) -> () {
        let seat = sh.view_state.borrow().seat();
        sh.surfaces.borrow_mut().close_window(seat, window);
        Ok(())
    }
    /// The maker of the view `view` makes the surface of each of its
    /// windows again at the next frame.
    fn surface_changed(_, sh, view: String) -> () {
        sh.surfaces.borrow_mut().changed(&view);
        super::ask_redraw(&sh);
        Ok(())
    }
    /// True when `paw.surface.set` gave the view `view` a surface.
    fn surface_pushed(_, sh, view: String) -> bool {
        Ok(sh.surfaces.borrow().is_pushed(&view))
    }
    /// Take the surfaces of the view `view` away: what a push gave, and
    /// what its maker gave each window.
    fn surface_forget(_, sh, view: String) -> () {
        sh.surfaces.borrow_mut().forget(&view);
        super::ask_redraw(&sh);
        Ok(())
    }
    /// Run the command line `line` of an action over the boxes (`box.down
    /// kind=note`, `surface.scroll by=1`) `count` times in the window
    /// `window`. `ran` is false when it is no such action or the window
    /// shows no surface, and `says` is the text of `box.info`.
    fn surface_act(_, sh, window: WindowId, line: String, count: Option<u32>) -> BoxActed {
        let acted = BoxAction::named(&line).map_or(Acted::NoSurface, |action| act(&sh, window, action, &line, count));
        if acted == Acted::Moved {
            super::ask_move(&sh);
        }
        Ok(match acted {
            Acted::NoSurface => BoxActed::default(),
            Acted::Still | Acted::Moved => BoxActed { ran: true, says: None },
            Acted::Says(text) => BoxActed { ran: true, says: Some(text) },
        })
    }
    /// Make the surface of the window `window` of the view `view` at
    /// `width` by `height` cells now, when the window has none of that
    /// size. A key that Lua runs before the first frame of the window then
    /// finds its boxes, and the frame of that size does not make it again.
    fn surface_make(lua, sh, window: WindowId, view: String, width: i32, height: i32) -> () {
        made_for(lua, &sh, window, &view, (width, height)).map_err(mlua::Error::runtime)
    }
    /// The id of the box of the cursor of the window `window`, or nil.
    fn surface_cursor(_, sh, window: WindowId) -> Option<u64> {
        Ok(sh.surfaces.borrow_mut().cursor(key_of(&sh, window)))
    }
    /// Put the cursor of the window `window` on the box `id`. Gives false
    /// when no box of the surface has that id.
    fn surface_cursor_set(_, sh, window: WindowId, id: u64) -> bool {
        let set = sh.surfaces.borrow_mut().set_cursor(key_of(&sh, window), id);
        if set {
            super::ask_move(&sh);
        }
        Ok(set)
    }
    /// Call `animate` of the view `view` at most `fps` times a second for
    /// each window of it on the screen (`paw._kernel.animate`), or stop
    /// with 0. paw calls it only for a window with a cell on the screen.
    fn surface_animate(_, sh, view: String, fps: f64) -> () {
        sh.surfaces.borrow_mut().animate(&view, fps);
        sh.screen.ticker.borrow_mut().wake(sh.moves(), sh.clock.now());
        Ok(())
    }
    /// Show the boxes `ids` of the window `window` as selected.
    fn surface_select(_, sh, window: WindowId, ids: Vec<u64>) -> () {
        if sh.surfaces.borrow_mut().select(key_of(&sh, window), &ids) == Acted::Moved {
            super::ask_move(&sh);
        }
        Ok(())
    }
}
