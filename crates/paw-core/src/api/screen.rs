//! `paw.api`: the screen: the grid, the frontends and drawing.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use mlua::{Lua, LuaSerdeExt, LuaString, Table, Value as LuaValue};
use paw_scene::color::Rgba;
use paw_scene::paint::PaintOp;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::colour_depth::Depth;

use crate::compose::KeptWindows;
use crate::painter::RowPainter;
use crate::grid::{self, Caps, Color, Grid, Highlight, Highlights, KeptCells, Rect, Style, StyleId};

use crate::session::search::NamePattern;
use super::{LuaText, Shared, cell, from_lua, to_lua};

/// A page of `canvas_export`: its drawing and its size in pixels.
#[derive(Deserialize)]
#[serde(default)]
struct CanvasPage {
    ops: Vec<PaintOp>,
    width: f32,
    height: f32,
}

/// A page with no size given is one pixel each way.
impl Default for CanvasPage {
    fn default() -> CanvasPage {
        CanvasPage { ops: Vec::new(), width: 1.0, height: 1.0 }
    }
}

/// The screen of the seat whose turn it is, and what each terminal that
/// shows it can do.
pub(crate) struct Screen {
    /// The screen of the seat whose turn it is (see runtime/lua/paw/seats.tl),
    /// as big as that seat's terminal: `sizes`, by connection, 0 for the
    /// program's own.
    pub grid: RefCell<Grid>,
    pub sizes: RefCell<HashMap<u64, (u16, u16)>>,
    /// What each terminal can show besides cells, by connection.
    pub caps: RefCell<HashMap<u64, Caps>>,
    /// The connection whose turn it is (whose seat), 0 for the program's own.
    pub seat: Cell<u64>,
    pub highlights: RefCell<Highlights>,
    /// The screen needs drawing again.
    pub dirty: Cell<bool>,
    /// Only the live parts of the screen need drawing again (the playhead,
    /// the meters, the status line): `paw.api.ui_redraw_live`.
    pub live_dirty: Cell<bool>,
    /// Frames drawn: whole, live parts only, live parts that changed
    /// nothing and were not sent, and moves of the cursor alone
    /// (`paw.api.ui_frames`).
    pub frames: Cell<[u64; 4]>,
    /// The seat whose cursor alone moved since the frame drawn last: its
    /// next frame draws the window with the keyboard again from what the
    /// kernel kept of it (`paw._kernel.moved`), not the whole screen.
    pub moved: Cell<Option<u64>>,
    /// The seat whose view alone scrolled or zoomed since the frame drawn
    /// last: its next frame draws the windows of the arrange view again
    /// from what the kernel kept of them (`super::scroll_frame`).
    pub scrolled: Cell<Option<u64>>,
    /// The frame `ui_frame_snapshot` drew last, for tests.
    pub snapshot: RefCell<Option<Grid>>,
    /// Areas of frames kept by name to be put back on later ones
    /// (`grid_keep`, `grid_put`). A change of a highlight forgets them.
    pub kept_cells: RefCell<HashMap<String, KeptCells>>,
    /// The windows of the screen that the kernel keeps
    /// (`crate::compose`). A change of a highlight forgets them.
    pub kept_windows: KeptWindows,
    /// The heads of the rows of the arrange view that the kernel drew
    /// (`crate::painter`). A change of a highlight forgets them.
    pub painter: RefCell<RowPainter>,
    /// The shades of the colors of the parts that the kernel made
    /// (`crate::painter::hue`).
    pub hues: RefCell<crate::painter::Hues>,
    /// The loudest peak of late of each meter, and the lights of full
    /// scale (`crate::painter::MeterHolds`).
    pub holds: RefCell<crate::painter::MeterHolds>,
    /// What goes last over each window of the arrange view that the
    /// painter drew in the frame that is drawn, until the view asks for it
    /// (`paw.api.arrange_over`).
    pub last_over: RefCell<HashMap<crate::view_state::WindowId, super::painter::LastOver>>,
    /// What the view gave the painter for each window of the arrange view
    /// that it drew with its live parts in the last whole frame: a move of
    /// the cursor draws the window again from it (`paw.api.arrange_moved`).
    pub kept_paint: RefCell<HashMap<crate::view_state::WindowId, super::painter::PaintWindow>>,
    /// The grids of the windows of the piano roll that the painter drew
    /// (`crate::painter::RollPainter`). A change of a highlight forgets
    /// them.
    pub roll: RefCell<crate::painter::RollPainter>,
    /// What the view gave the painter for each window of the piano roll
    /// that it drew in the last whole frame (`paw.api.roll_moved`).
    pub kept_roll: RefCell<HashMap<crate::view_state::WindowId, Rc<super::roll_paint::RollPaint>>>,
    /// The ruler that each window of each time view composed last
    /// (`paw.api.ruler_compose`).
    pub rulers: RefCell<super::ruler::Rulers>,
    /// How many times a redraw has been asked for: a window showing one
    /// view draws it again only when this has moved.
    pub redraws: Cell<u64>,
    /// How many of those were `ui_redraw_line`: only the line and the list.
    pub line_redraws: Cell<u64>,
    /// How many of those were moves of a cursor or scrolls alone
    /// ([`Redraw::Move`], [`Redraw::Scroll`]).
    pub move_redraws: Cell<u64>,
    /// A frontend is showing the grid.
    pub attached: Cell<bool>,
    pub cursor: Cell<Option<(u16, u16)>>,
    /// The rows that the kernel draws along the bottom, as Lua described
    /// them last for the seat that is drawn now.
    pub bars: crate::bars::Bars,
    /// The frames of what moves (`crate::ticker`).
    pub ticker: RefCell<crate::ticker::Ticker>,
    /// The kernel asks for a frame of the live parts: the ticker, or a
    /// message that went. Lua runs in it only for the live parts that Lua
    /// draws.
    pub kernel_live: Cell<bool>,
    /// The ticker runs as if a terminal showed the screen
    /// (`paw.api.ui_ticks`).
    pub driven: Cell<bool>,
    /// How many whole frames were drawn: the number of each
    /// ([`crate::grid::WholeFrame`]).
    pub whole_frames: Cell<u64>,
    /// The window of the mixer with the keys that the whole frame drawn
    /// last showed alone: a move of the cursor alone draws it again in the
    /// kernel, with no call into Lua (`super::mixer::move_frame`).
    pub mixer_move: RefCell<Option<super::mixer::MixerMove>>,
    /// When a line of progress was shown last (`paw.api.progress`), or
    /// none since the last frame of the loop: the first line of progress
    /// after a frame shows at once.
    pub progress_shown: Cell<Option<crate::clock::ScheduleTime>>,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            grid: RefCell::new(Grid::new(80, 24)),
            sizes: RefCell::default(),
            caps: RefCell::default(),
            seat: Cell::new(0),
            highlights: RefCell::default(),
            dirty: Cell::new(true),
            live_dirty: Cell::new(false),
            frames: Cell::new([0; 4]),
            moved: Cell::new(None),
            scrolled: Cell::new(None),
            snapshot: RefCell::new(None),
            kept_cells: RefCell::default(),
            kept_windows: RefCell::default(),
            painter: RefCell::default(),
            hues: RefCell::default(),
            holds: RefCell::default(),
            last_over: RefCell::default(),
            kept_paint: RefCell::default(),
            roll: RefCell::default(),
            kept_roll: RefCell::default(),
            rulers: RefCell::default(),
            redraws: Cell::new(0),
            line_redraws: Cell::new(0),
            move_redraws: Cell::new(0),
            attached: Cell::new(false),
            cursor: Cell::new(None),
            bars: crate::bars::Bars::default(),
            ticker: RefCell::default(),
            kernel_live: Cell::new(false),
            driven: Cell::new(false),
            whole_frames: Cell::new(0),
            mixer_move: RefCell::new(None),
            progress_shown: Cell::new(None),
        }
    }
}

/// A terminal's capabilities as Lua reads them (`paw.api.ui_caps`).
fn caps_lua(caps: &Caps) -> Value {
    let mut value = caps.to_json();
    value["cell"] = json!({ "w": caps.cell.0, "h": caps.cell.1 });
    value["pixels"] = json!(caps.pixels());
    value
}

fn parse_style(table: &Table) -> mlua::Result<Style> {
    let color = |key: &str| -> mlua::Result<Option<Color>> {
        Ok(match table.get::<LuaValue>(key)? {
            LuaValue::Nil => None,
            LuaValue::String(s) => {
                let text = s.to_str()?;
                Some(
                    Color::parse(&text)
                        .ok_or_else(|| mlua::Error::runtime(format!("bad colour `{}`", &*text)))?,
                )
            }
            LuaValue::Integer(i) => Some(Color::Indexed(i as u8)),
            LuaValue::Number(n) => Some(Color::Indexed(n as u8)),
            _ => {
                return Err(mlua::Error::runtime(format!(
                    "`{key}` must be a colour name, `#rrggbb` or 0-255"
                )));
            }
        })
    };
    let mut style = Style {
        fg: color("fg")?,
        bg: color("bg")?,
        on: 0,
        off: 0,
    };
    let attrs = [
        ("bold", grid::BOLD),
        ("dim", grid::DIM),
        ("italic", grid::ITALIC),
        ("underline", grid::UNDERLINE),
        ("reverse", grid::REVERSE),
        ("strike", grid::STRIKE),
    ];
    for (key, bit) in attrs {
        match table.get::<Option<bool>>(key)? {
            Some(true) => style.on |= bit,
            Some(false) => style.off |= bit,
            None => {}
        }
    }
    Ok(style)
}

/// A style given as the number of a highlight group (`hl_id`), its name, a
/// table of attributes, or nil. The number is what a frame passes: it costs
/// no look-up of a name.
fn style_of(shared: &Shared, value: &LuaValue) -> mlua::Result<Style> {
    let by_id = |id: f64| {
        let known = id >= 0.0 && id <= f64::from(u32::MAX);
        known
            .then(|| shared.screen.highlights.borrow().style(StyleId(id as u32)))
            .flatten()
            .ok_or_else(|| mlua::Error::runtime(format!("no highlight group numbered {id}: see `hl_id`")))
    };
    match value {
        LuaValue::Nil => Ok(Style::default()),
        LuaValue::Integer(id) => by_id(*id as f64),
        LuaValue::Number(id) => by_id(*id),
        LuaValue::String(name) => Ok(shared.screen.highlights.borrow().get(&name.to_str()?)),
        LuaValue::Table(table) => {
            let style = parse_style(table)?;
            let highlights = shared.screen.highlights.borrow();
            Ok(if highlights.full_colour { style } else { highlights.depth().style(style, None) })
        }
        _ => Err(mlua::Error::runtime(
            "a style must be a highlight group's number or name, or a table",
        )),
    }
}

/// The font of a drawing's text, from the name of its face (sans without).
fn font_of(face: Option<&LuaText>, bold: Option<bool>, italic: Option<bool>) -> mlua::Result<paw_raster::Font> {
    let name = face.map(LuaText::to_str).transpose()?.unwrap_or_default();
    let face = paw_raster::TextFace::find(name)
        .ok_or_else(|| mlua::Error::runtime(format!("no face `{name}`: sans, serif or mono")))?;
    Ok(paw_raster::Font::text(face, bold.unwrap_or(false), italic.unwrap_or(false)))
}

/// The text of a row of cells: the grapheme of each cell.
fn row_text(row: &[grid::Cell]) -> String {
    let mut text = String::with_capacity(row.len());
    for cell in row {
        cell.push_text(&mut text);
    }
    text
}

/// The rows of `grid` for a test: each as its text, and as its cells with
/// their styles as a terminal shows them ([`grid::Twins`]).
pub(super) fn snapshot_rows(grid: &Grid) -> (Vec<String>, Vec<String>) {
    let rows = grid.cells.chunks(usize::from(grid.width).max(1));
    let text = rows.clone().map(row_text).collect();
    let cells = rows.map(|row| row.iter().map(|c| format!("{:?}", grid.twins.shown(*c))).collect()).collect();
    (text, cells)
}

/// Draw the UI by calling the Lua runtime's `render(width, height)`. The
/// held peaks of the meters of parts that are gone are dropped first.
///
/// Lua draws through `api.grid_text` and `api.grid_fill`. There is deliberately
/// no drawing-buffer object: `paw.api` only ever passes plain data, so nothing
/// Lua holds can keep kernel state alive or outlive a reload.
///
/// Do not hand Lua a Rust type through `mlua::UserData` without checking this
/// first: with mlua 0.12.2 and LuaJIT on x86-64, collecting such an object
/// crashes. The finalizer mlua installs for those types returns its `int` with
/// the upper half of the register undefined, and LuaJIT's interpreter reads
/// all 64 bits. `tests/suite.lua` forces a collection after drawing to catch
/// a regression.
pub(crate) fn render(lua: &Lua, shared: &Shared) -> mlua::Result<()> {
    let (width, height) = {
        let grid = shared.screen.grid.borrow();
        (grid.width, grid.height)
    };
    {
        let session = shared.session.borrow();
        shared.screen.holds.borrow_mut().forget_gone(|part| session.doc.project.part(part).is_some());
    }
    let number = shared.screen.whole_frames.get() + 1;
    shared.screen.whole_frames.set(number);
    shared.screen.grid.borrow_mut().whole = crate::grid::WholeFrame(number);
    shared.screen.mixer_move.replace(None);
    super::surface::frame_start(shared);
    let rendered = super::call_kernel(lua, shared, super::Entry::Render, (width, height));
    super::surface::draw_infos(shared);
    rendered
}

/// Draw only the live parts of the frame drawn last again (see
/// [`crate::grid::Live`]). False when the runtime finds that the frame needs
/// drawing whole: something not live moves.
pub(crate) fn render_live(lua: &Lua, shared: &Shared) -> mlua::Result<bool> {
    let (width, height) = {
        let grid = shared.screen.grid.borrow();
        (grid.width, grid.height)
    };
    super::call_kernel(lua, shared, super::Entry::RenderLive, (width, height))
}

/// One view drawn by itself, as a window shows it: its grid, where it put
/// the cursor, and the theme's text and background colours.
pub(crate) type Drawn = (Grid, Option<(u16, u16)>, (u8, u8, u8), (u8, u8, u8));

/// Draw one view by itself on a grid of its own, as a window shows it, with
/// the colours of the theme in 24 bits, whatever the terminal shows. The
/// screen, its cursor and whether it needs drawing are left as they were.
pub(crate) fn draw_view(lua: &Lua, sh: &Shared, name: &str, width: u16, height: u16) -> mlua::Result<Drawn> {
    let screen = sh.screen.grid.replace(Grid::new(width, height));
    let (cursor, dirty, redraws) = (sh.screen.cursor.replace(None), sh.screen.dirty.get(), sh.screen.redraws.get());
    sh.screen.highlights.borrow_mut().full_colour = true;
    let drawn = super::call_kernel::<()>(lua, sh, super::Entry::RenderView, (name, width, height));
    let normal = sh.screen.highlights.borrow().get("Normal");
    sh.screen.highlights.borrow_mut().full_colour = false;
    let grid = sh.screen.grid.replace(screen);
    let at = sh.screen.cursor.replace(cursor);
    sh.screen.dirty.set(dirty);
    sh.screen.redraws.set(redraws);
    drawn?;
    let fg = grid::rgb(normal.fg.unwrap_or(Color::Default), (0xd8, 0xd9, 0xdc));
    let bg = grid::rgb(normal.bg.unwrap_or(Color::Default), (0x18, 0x19, 0x1c));
    Ok((grid, at, fg, bg))
}

/// Give the screen the form that the terminal gives text on its own
/// color at the depth of now ([`grid::Twins`]), before a frontend shows it.
pub(crate) fn give_twins(sh: &Shared) {
    let highlights = sh.screen.highlights.borrow();
    sh.screen.grid.borrow_mut().twins.clone_from(highlights.depth().twins());
}

/// [`draw_view`] as rows of runs of one style (see [`Grid::runs`]).
fn view_snapshot(lua: &Lua, sh: &Shared, name: &str, width: u16, height: u16) -> mlua::Result<Value> {
    let (grid, at, fg, bg) = draw_view(lua, sh, name, width, height)?;
    Ok(serde_json::json!({
        "width": width,
        "height": height,
        "fg": Rgba::from(fg).to_string(),
        "bg": Rgba::from(bg).to_string(),
        "rows": grid.runs(fg, bg),
        "cursor": at.map(|(x, y)| serde_json::json!({ "x": x, "y": y })),
    }))
}

/// What a change asks the next frame to draw again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Redraw {
    /// The whole screen (`paw.api.ui_redraw`).
    Whole,
    /// The live parts and the lines only (`paw.api.ui_redraw_line`).
    Line,
    /// The window with the keyboard of the seat whose turn it is, for a
    /// move of its cursor alone: a whole frame when anything else asks
    /// for one.
    Move,
    /// The windows of the arrange view of the seat whose turn it is, for a
    /// scroll or a zoom alone (`super::scroll_frame`): a whole frame when
    /// anything else asks for one.
    Scroll,
}

/// Ask the next frame to draw `redraw` again. Each ask counts in
/// `redraws`, and a move or a scroll counts in `move_redraws` too.
pub(crate) fn ask_redraw(sh: &Shared, redraw: Redraw) {
    let screen = &sh.screen;
    screen.redraws.set(screen.redraws.get() + 1);
    match redraw {
        Redraw::Whole => screen.dirty.set(true),
        Redraw::Line => {
            screen.live_dirty.set(true);
            screen.line_redraws.set(screen.line_redraws.get() + 1);
        }
        Redraw::Move | Redraw::Scroll => {
            let of = if redraw == Redraw::Move { &screen.moved } else { &screen.scrolled };
            of.set(Some(sh.view_state.borrow().seat()));
            screen.move_redraws.set(screen.move_redraws.get() + 1);
        }
    }
}

impl Screen {
    /// Forget the cells that the kernel keeps with their colors, so that
    /// the next frame draws them with the groups of now.
    pub(crate) fn forget_drawn(&self) {
        self.kept_cells.borrow_mut().clear();
        self.painter.borrow_mut().forget();
        self.roll.borrow_mut().forget();
        self.kept_windows.borrow_mut().clear();
    }
}

/// How a snapshot of a frame draws on the frame drawn last.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Again {
    /// The frame whole.
    Whole,
    /// Its live parts only.
    Live,
    /// A move of the cursor alone.
    Moved,
}

/// A frame drawn off screen as a terminal is drawn, for tests
/// (`paw.api.ui_frame_snapshot`, `paw.api.ui_move_snapshot`).
fn snapshot(lua: &Lua, sh: &Shared, width: u16, height: u16, again: Again) -> mlua::Result<LuaValue> {
    let mut frame = sh.screen.snapshot.take().filter(|g| (g.width, g.height) == (width, height));
    if again != Again::Whole && frame.is_none() {
        return Ok(LuaValue::Nil);
    }
    let screen = sh.screen.grid.replace(frame.take().unwrap_or_else(|| Grid::new(width, height)));
    let (cursor, dirty) = (sh.screen.cursor.get(), sh.screen.dirty.get());
    let drawn = match again {
        Again::Live => render_live(lua, sh),
        Again::Moved => super::move_frame(lua, sh),
        Again::Whole => {
            sh.screen.grid.borrow_mut().clear();
            render(lua, sh).map(|()| true)
        }
    };
    let grid = sh.screen.grid.replace(screen);
    sh.screen.cursor.set(cursor);
    // The runtime's list of live parts is of this drawing now: the
    // screen is drawn whole next.
    sh.screen.dirty.set(dirty || again == Again::Whole);
    let drawn = drawn?;
    if !drawn {
        return Ok(LuaValue::Nil);
    }
    let mut grid = grid;
    grid.twins.clone_from(sh.screen.highlights.borrow().depth().twins());
    let out = snapshot_table(lua, &grid)?;
    sh.screen.snapshot.replace(Some(grid));
    Ok(LuaValue::Table(out))
}

/// The rows of `grid` as a `types.FrameSnapshot`.
fn snapshot_table(lua: &Lua, grid: &Grid) -> mlua::Result<Table> {
    let (text, cells) = snapshot_rows(grid);
    let out = lua.create_table()?;
    out.set("text", text)?;
    out.set("cells", cells)?;
    out.set("live", grid.live.len())?;
    Ok(out)
}

/// The records that the doc lines of this area name (`types.ViewRange`).
pub(super) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<crate::stretched::ViewRange>();
}

#[expect(clippy::too_many_lines, reason = "one registration for each Lua function of the table, in a list")]
pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- screen ---
        /// @return nil
        fn ui_redraw(_, sh, () => ()) {
            ask_redraw(&sh, Redraw::Whole);
            Ok(())
        }
        /// Ask for the frame of a move of the cursor alone: a command that
        /// only moved the cursor, in place of `ui_redraw`.
        /// @return nil
        fn ui_moved(_, sh, () => ()) {
            ask_redraw(&sh, Redraw::Move);
            Ok(())
        }
        /// Whether a whole frame is asked for since the frame drawn last.
        /// @return boolean
        fn ui_whole_asked(_, sh, () => ()) { Ok(sh.screen.dirty.get()) }
        /// @return integer
        fn ui_redraws(_, sh, () => ()) { Ok(sh.screen.redraws.get()) }
        /// Draw the whole screen of the seat whose turn it is again, every
        /// cell, also those that did not change: text that another program
        /// wrote on the terminal goes away (`<C-l>`).
        /// @return nil
        fn ui_repaint(_, sh, () => ()) {
            sh.desk.borrow_mut().repaint(sh.screen.seat.get());
            ask_redraw(&sh, Redraw::Whole);
            Ok(())
        }
        /// Tell paw which part of the song each window shows: a list of ranges of
        /// beats, each with the parts shown (all parts when `parts` is nil). The
        /// stretched clips there bake before the others. The runtime sends this
        /// after each frame.
        /// @param ranges {types.ViewRange}
        /// @return nil
        fn view_ranges_set(lua, sh, ranges => LuaValue) {
            sh.session.borrow_mut().view_ranges_set(from_lua(lua, ranges)?);
            Ok(())
        }
        /// The ranges that `view_ranges_set` gave last.
        /// @return {types.ViewRange}
        fn view_ranges(lua, sh, () => ()) { to_lua(lua, &sh.session.borrow().view_ranges()) }
        /// The prompt on the command line changed, or a key only waits for the
        /// next one: draw the live parts again (the status line, the command
        /// line and its list), on the frame drawn last, and tell the windows
        /// that show state that something moved. Cheaper than `ui_redraw`:
        /// the views under it are not drawn again.
        /// @return nil
        fn ui_redraw_line(_, sh, () => ()) {
            ask_redraw(&sh, Redraw::Line);
            Ok(())
        }
        /// How many of the redraws (`ui_redraws`) were `ui_redraw_line`.
        /// @return integer
        fn ui_line_redraws(_, sh, () => ()) { Ok(sh.screen.line_redraws.get()) }
        /// Draw only the live parts of the screen again (the playhead, the
        /// meters, the status line), on the frame drawn last; a whole frame
        /// when one is asked for too, or the runtime says it is needed.
        /// @return nil
        fn ui_redraw_live(_, sh, () => ()) {
            sh.screen.live_dirty.set(true);
            Ok(())
        }
        /// The frames drawn so far: `{ full, live, unchanged, moved, painted }`:
        /// whole frames, frames of the live parts only, and of those the ones
        /// that changed no cell, which were not sent, frames of a move of the
        /// cursor alone, and the rows of windows of the arrange view that the
        /// painter of the kernel gave, in all.
        /// @return types.FrameCounts
        fn ui_frames(lua, sh, () => ()) {
            let [full, live, unchanged, moved] = sh.screen.frames.get();
            let t = lua.create_table()?;
            t.set("full", full)?;
            t.set("live", live)?;
            t.set("unchanged", unchanged)?;
            t.set("moved", moved)?;
            t.set("painted", sh.screen.painter.borrow().rows_given)?;
            Ok(t)
        }
        /// @return integer, integer
        fn ui_size(_, sh, () => ()) {
            let grid = sh.screen.grid.borrow();
            Ok((grid.width, grid.height))
        }
        /// @return boolean
        fn ui_attached(_, sh, () => ()) { Ok(sh.screen.attached.get()) }
        /// @return nil
        fn ui_cursor(_, sh, (x, y) => (Option<f64>, Option<f64>)) {
            sh.screen.cursor.set(x.zip(y).map(|(x, y)| (x.max(0.0) as u16, y.max(0.0) as u16)));
            Ok(())
        }
        /// True if the terminal reports the pointer (`paw.opt.mouse`), for the
        /// screen that paw draws now.
        /// @return nil
        fn ui_mouse(_, sh, on => bool) {
            sh.screen.grid.borrow_mut().mouse_off = !on;
            Ok(())
        }
        /// What the terminal of the seat whose turn it is can show besides
        /// cells: `{ graphics, pixels, cell = { w, h }, pixel_mouse, fg, bg,
        /// palette }` (`palette` the 16 colors when the terminal gave them),
        /// `pixels` when a view can be shown in pixels there.
        /// @return types.Caps
        fn ui_caps(lua, sh, () => ()) {
            let caps = sh.screen.caps.borrow().get(&sh.screen.seat.get()).copied().unwrap_or_default();
            to_lua(lua, &caps_lua(&caps))
        }
        /// Say what that terminal can show, in the same form: its frontend
        /// does when it starts, and tests do.
        /// @param caps types.Caps
        /// @return nil
        fn ui_caps_set(lua, sh, caps => LuaValue) {
            let mut value: Value = lua.from_value(caps)?;
            // An empty table comes as an empty list.
            if value.as_array().is_some_and(Vec::is_empty) {
                value = json!({});
            }
            let Some(fields) = value.as_object_mut() else {
                return Err(mlua::Error::runtime("ui_caps_set takes a table: { graphics, pixels, cell = { w, h }, … }"));
            };
            let cell = fields.get("cell").map_or((Value::Null, Value::Null), |c| (c["w"].clone(), c["h"].clone()));
            fields.insert("cell".into(), json!([cell.0, cell.1]));
            sh.screen.caps.borrow_mut().insert(sh.screen.seat.get(), Caps::from_json(&value));
            sh.screen.dirty.set(true);
            Ok(())
        }
        /// Keep the cells `(x, y, w, h)`, clipped to `(cx, cy, cw, ch)`, for pixels
        /// under the name `key` (`buf:strip`), over the text or `under` it.
        /// Returns the number of the surface for `grid_surface_ops`, or nil when
        /// no part of it is on the screen.
        /// @return integer
        fn grid_surface(_, sh, (key, x, y, w, h, cx, cy, cw, ch, under) => (String, f64, f64, f64, f64, f64, f64, f64, f64, Option<bool>)) {
            let cell_px = sh.screen.caps.borrow().get(&sh.screen.seat.get()).map_or((0, 0), |c| c.cell);
            let clip = Rect { x: cell(cx), y: cell(cy), w: cell(cw), h: cell(ch) };
            let whole = Rect { x: cell(x), y: cell(y), w: cell(w), h: cell(h) };
            Ok(sh.screen.grid.borrow_mut().strip_part(&key, whole, clip, cell_px, under.unwrap_or(false)).map(|i| i + 1))
        }
        /// The view being drawn is done with the strips it kept: what is
        /// drawn over them from now on covers them.
        /// @return nil
        fn grid_surfaces_seal(_, sh, () => ()) {
            sh.screen.grid.borrow_mut().seal_strips();
            Ok(())
        }
        /// The drawing a surface shows: the operations of `paw.canvas.paint`.
        /// @return nil
        /// @param ops {types.CanvasOp}
        fn grid_surface_ops(lua, sh, (index, ops) => (usize, LuaValue)) {
            let ops: Vec<PaintOp> = lua.from_value(ops)?;
            if let Some(surface) = sh.screen.grid.borrow_mut().strips.get_mut(index.wrapping_sub(1)) {
                surface.ops = Arc::new(ops);
            }
            Ok(())
        }
        /// A live part of the screen is drawn over the cells `(x, y, w, h)`,
        /// clipped to `(cx, cy, cw, ch)`: what is under them is kept, to draw
        /// it again by itself (`paw.ui.render_live`). Returns its number for
        /// `grid_live_end`, or nil when no part of it is on the screen.
        /// @return integer
        fn grid_live_begin(_, sh, (x, y, w, h, cx, cy, cw, ch) => (f64, f64, f64, f64, f64, f64, f64, f64)) {
            let clip = Rect { x: cell(cx), y: cell(cy), w: cell(cw), h: cell(ch) };
            let area = Rect { x: cell(x), y: cell(y), w: cell(w), h: cell(h) };
            Ok(sh.screen.grid.borrow_mut().live_begin(area.intersect(&clip)).map(|i| i + 1))
        }
        /// @return nil
        fn grid_live_end(_, sh, index => usize) {
            sh.screen.grid.borrow_mut().live_end(index.wrapping_sub(1));
            Ok(())
        }
        /// While the live parts are drawn again: the part `index` of the frame
        /// drawn last did not change, so its cells come back as they were, in
        /// place of a `grid_live_begin` and `grid_live_end`. Returns its number,
        /// or nil when it must be drawn (a part before it changed what is
        /// under it).
        /// @return integer
        fn grid_live_keep(_, sh, index => usize) {
            Ok(sh.screen.grid.borrow_mut().live_keep(index.wrapping_sub(1)).map(|i| i + 1))
        }
        /// In place of drawing the live parts again: none of them changed, so
        /// the frame drawn last stays as it is, and nothing is sent.
        /// @return nil
        fn grid_live_still(_, sh, () => ()) {
            sh.screen.grid.borrow_mut().live_still();
            Ok(())
        }
        /// The frame is drawn: what is over the live parts now stays over them.
        /// @return nil
        fn grid_live_seal(_, sh, () => ()) {
            sh.screen.grid.borrow_mut().live_seal();
            Ok(())
        }
        /// Take the live parts off the frame drawn last, to draw them again.
        /// Returns how many there were.
        /// @return integer
        fn grid_live_restore(_, sh, () => ()) {
            Ok(sh.screen.grid.borrow_mut().live_restore())
        }
        /// A music font's SMuFL metadata (`Leland`, the default, `Bravura` or
        /// `Petaluma`): `engravingDefaults`, `glyphBBoxes`, `glyphsWithAnchors`
        /// and `glyphs` (every glyph name with its code point). Nil for a
        /// font there is none of.
        /// @return types.Smufl
        fn smufl(lua, _sh, font => Option<String>) {
            match paw_raster::smufl(font.as_deref()) {
                Some(meta) => to_lua(lua, &meta),
                None => Ok(LuaValue::Nil),
            }
        }
        /// A music font's glyph as path commands in staff spaces from its
        /// origin, y down (`{ "M", x, y, "C", ... }`), for a frontend that
        /// cannot draw the font. Nil for a glyph or font there is none of.
        /// @return {string | number}
        fn smufl_outline(lua, _sh, (font, codepoint) => (Option<String>, u32)) {
            match paw_raster::glyph_outline(font.as_deref(), codepoint) {
                Some(path) => to_lua(lua, &serde_json::Value::from(path)),
                None => Ok(LuaValue::Nil),
            }
        }
        /// Keep a picture of pixels for drawings to name (`paw.canvas.image`):
        /// `bytes` a PNG file, or straight RGBA `w` by `h` pixels row by row;
        /// `format` `"png"` or `"rgba"` (a PNG file is known without it). Returns
        /// its content key, its width and its height.
        /// @return string, integer, integer
        fn canvas_image(_, _sh, (bytes, w, h, format) => (LuaString, Option<u32>, Option<u32>, Option<String>)) {
            let pixmap = paw_raster::pixels::decode(&bytes.as_bytes(), format.as_deref(), w.zip(h))
                .map_err(|e| mlua::Error::runtime(e.to_string()))?;
            let (w, h) = (pixmap.width(), pixmap.height());
            Ok((paw_raster::pixels::keep(pixmap), w, h))
        }
        /// A picture of pixels kept under `key`, as a window is sent it: its
        /// size and its pixels as straight RGBA in base64. Nil for a key not
        /// kept (any more).
        /// @return types.PictureBlob
        fn canvas_pixels(lua, _sh, key => String) {
            match paw_raster::pixels::get(&key) {
                Some(pixmap) => to_lua(lua, &paw_raster::pixels::to_blob(&pixmap)),
                None => Ok(LuaValue::Nil),
            }
        }
        /// How wide a line of text is in a drawing, and how far its baseline
        /// is below its top, for each pixel of its size. `face` is `"sans"`
        /// (the default), `"serif"` or `"mono"`.
        /// @return number, number
        fn canvas_text_width(_, _sh, (text, face, bold, italic) => (LuaText, Option<LuaText>, Option<bool>, Option<bool>)) {
            let font = font_of(face.as_ref(), bold, italic)?;
            Ok((paw_raster::measure(font, text.to_str()?, 1.0), font.ascent()))
        }
        /// The characters of a text that a drawing cannot show, each one
        /// once: no font of paw has them, so they are drawn as empty boxes.
        /// `face` is as for `canvas_text_width`.
        /// @return string
        fn canvas_text_missing(_, _sh, (text, face) => (LuaText, Option<LuaText>)) {
            Ok(font_of(face.as_ref(), None, None)?.missing(text.to_str()?))
        }
        /// Write drawings (the operations of `paw.canvas.paint`) to a file:
        /// `format` "pdf" (one page for each drawing), "svg" or "png" (the first).
        /// Each page is `{ ops, width, height }` in pixels. `scale` is the points
        /// for one pixel in a PDF (0.75: 96 pixels to the inch).
        /// @param pages {types.CanvasPage}
        /// @return nil
        fn canvas_export(lua, _sh, (path, format, pages, scale) => (String, String, LuaValue, Option<f32>)) {
            let pages: Vec<CanvasPage> = lua.from_value(pages)?;
            let drawn: Vec<(paw_raster::Drawing, f32, f32)> = pages
                .iter()
                .map(|p| (paw_raster::Drawing::new(&p.ops), p.width.max(1.0), p.height.max(1.0)))
                .collect();
            let Some((first, width, height)) = drawn.first() else {
                return Err(mlua::Error::runtime("nothing to write"));
            };
            let bytes = match format.as_str() {
                "pdf" => paw_raster::vector::pdf(&drawn, scale.unwrap_or(0.75)),
                "svg" => paw_raster::vector::svg(first, *width, *height).into_bytes(),
                "png" => first
                    .paint_all(*width as u32, *height as u32)
                    .and_then(|p| p.encode_png().ok())
                    .ok_or_else(|| mlua::Error::runtime("could not paint the drawing"))?,
                other => return Err(mlua::Error::runtime(format!("no format `{other}`: pdf, svg or png"))),
            };
            std::fs::write(&path, bytes).map_err(|e| mlua::Error::runtime(format!("{path}: {e}")))
        }
        /// @param def string | types.CellStyle
        /// @param full? string | types.CellStyle
        /// @return nil
        fn hl_set(_, sh, (name, def, full) => (String, LuaValue, LuaValue)) {
            // `full` is the group in 24-bit colour, given when `def` is a
            // nearer form of it for a terminal that shows fewer colours.
            let parse = |def: &LuaValue| Ok(match def {
                LuaValue::String(link) => Highlight::Link(link.to_str()?.to_string()),
                LuaValue::Table(table) => Highlight::Style(parse_style(table)?),
                _ => return Err(mlua::Error::runtime("a highlight is a table of attributes or the name of another group")),
            });
            let highlight = parse(&def)?;
            let cue = match &def {
                LuaValue::Table(table) => table.get::<Option<Table>>("cue")?.map(|cue| parse_style(&cue)).transpose()?,
                _ => None,
            };
            sh.screen.forget_drawn();
            let mut highlights = sh.screen.highlights.borrow_mut();
            highlights.set_with_cue(&name, highlight, cue);
            if !full.is_nil() {
                highlights.set_full(&name, parse(&full)?);
            }
            ask_redraw(&sh, Redraw::Whole);
            Ok(())
        }
        /// Draw plain ASCII cells only (`paw.opt.ascii`): each cell of a frame
        /// holds a character at most `~`, and a character with no ASCII form
        /// gives its nearest stand-in, or `?`. The screen is drawn again.
        /// @param on boolean
        /// @return nil
        fn ui_ascii(_, sh, on => bool) {
            paw_scene::plain::set_ascii(on);
            sh.screen.forget_drawn();
            ask_redraw(&sh, Redraw::Whole);
            Ok(())
        }
        /// Show the terminal the colors of `depth`: "24bit", "256", "16" or
        /// "none", as `paw.draw.depth` gives it. "24bit" is the depth that
        /// `paw.opt.termcolors` calls "true". At 16 colors the 16 are those
        /// that the terminal of the current seat said when this is called,
        /// else those of xterm. A terminal that attaches later does not
        /// change them until the next call. With `bright_backgrounds`
        /// false, a background at 16 colors takes only one of the first 8,
        /// for a terminal that cannot show the bright ones as a background,
        /// as the console of Linux.
        /// @param depth string
        /// @param bright_backgrounds? boolean
        /// @return nil
        fn hl_depth(_, sh, (depth, bright_backgrounds) => (String, Option<bool>)) {
            let depth: Depth = depth.parse().map_err(mlua::Error::runtime)?;
            let sixteen = sh.screen.caps.borrow().get(&sh.screen.seat.get()).and_then(|caps| caps.palette);
            sh.screen.highlights.borrow_mut().set_depth(depth, sixteen, bright_backgrounds.unwrap_or(true));
            sh.screen.forget_drawn();
            ask_redraw(&sh, Redraw::Whole);
            Ok(())
        }
        /// The number of the highlight group `name`, for the style of
        /// `grid_text` and `grid_fill`: a frame passes numbers, not names.
        /// The number stays the same for as long as paw runs, and follows
        /// the group when it changes. A group not defined yet has one too.
        /// @return integer
        fn hl_id(_, sh, name => LuaString) {
            Ok(sh.screen.highlights.borrow_mut().id(&name.to_str()?).0)
        }
        /// @return integer
        fn str_width(_, _sh, text => LuaText) { Ok(paw_scene::cells::text_width(text.to_str()?)) }
        /// Where `pattern` is found in `name`: the first and the last byte,
        /// counted from 1, or nil. The text is found anywhere in the name,
        /// without regard to case. As in Vim, `^` at the start holds it to the
        /// start of the name and `$` at the end holds it to the end, and `\^`,
        /// `\$` and `\\` are those characters. It reads bytes, so a line that
        /// is not UTF-8 is read too.
        ///
        /// @return integer, integer
        fn name_match(_, _sh, (pattern, name) => (LuaText, LuaText)) {
            let found = NamePattern::new(pattern.bytes()).find(name.bytes());
            Ok((found.as_ref().map(|at| at.start + 1), found.map(|at| at.end)))
        }
        /// @return {string}
        fn ui_snapshot(lua, sh, (width, height) => (u16, u16)) {
            // Draw the UI off screen at the given size and return it as lines
            // of text, for tests and for looking at the UI over the socket.
            let screen = sh.screen.grid.replace(Grid::new(width, height));
            let cursor = sh.screen.cursor.get();
            let drawn = render(lua, &sh);
            let grid = sh.screen.grid.replace(screen);
            sh.screen.cursor.set(cursor);
            // The runtime's list of live parts is of this drawing now: the
            // screen is drawn whole next.
            sh.screen.dirty.set(true);
            drawn?;
            let lines: Vec<String> = grid
                .cells
                .chunks(width.max(1) as usize)
                .map(|row| row_text(row).trim_end().to_string())
                .collect();
            Ok(lines)
        }
        /// A frame drawn off screen as a terminal is drawn, for tests: whole,
        /// or with `live` only its live parts again on the frame this drew
        /// last (nil when the runtime says it must be drawn whole). Each
        /// row as its text and as its cells with their styles.
        /// @return types.FrameSnapshot
        fn ui_frame_snapshot(lua, sh, (width, height, live) => (u16, u16, Option<bool>)) {
            snapshot(lua, &sh, width, height, if live.unwrap_or(false) { Again::Live } else { Again::Whole })
        }
        /// The frame that the terminal of the seat with the keys was shown
        /// last, as the loop drew it, for tests: as `ui_frame_snapshot`
        /// gives a frame drawn off screen. Nil before the first frame.
        /// @return types.FrameSnapshot
        fn ui_screen_snapshot(lua, sh, () => ()) {
            let desk = sh.desk.borrow();
            desk.shown(sh.screen.seat.get()).map(|grid| snapshot_table(lua, grid)).transpose()
        }
        /// The frame of a move of the cursor alone, drawn off screen on the
        /// frame that `ui_frame_snapshot` drew last, for tests: as
        /// `ui_frame_snapshot` with `live`, nil when the move must be drawn
        /// whole.
        /// @return types.FrameSnapshot
        fn ui_move_snapshot(lua, sh, (width, height) => (u16, u16)) {
            snapshot(lua, &sh, width, height, Again::Moved)
        }
        /// @return types.ViewSnapshot
        fn ui_view_snapshot(lua, sh, (name, width, height) => (String, u16, u16)) {
            // One view drawn by itself at the given size, as rows of runs of
            // one style: what a window shows of a view that draws cells.
            let snapshot = view_snapshot(lua, &sh, &name, width.max(1), height.max(1))?;
            to_lua(lua, &snapshot)
        }
        /// Draw text at `(x, y)`, clipped to the rectangle `(cx, cy, cw, ch)`,
        /// in `style`: the number of a highlight group (`hl_id`), its name,
        /// a table of attributes, or nil. Returns the number of columns the
        /// text takes.
        /// @param style integer | string | types.CellStyle
        /// @return integer
        fn grid_text(_, sh, (x, y, text, style, cx, cy, cw, ch) => (f64, f64, LuaText, LuaValue, f64, f64, f64, f64)) {
            let style = style_of(&sh, &style)?;
            let clip = Rect { x: cell(cx), y: cell(cy), w: cell(cw), h: cell(ch) };
            let text = text.to_str()?;
            // Kept as a node too while a view is drawn for a scene.
            sh.scenes.borrow_mut().text(clip, cell(x), cell(y), text, style);
            Ok(sh.screen.grid.borrow_mut().text(clip, cell(x), cell(y), text, style))
        }
        /// Draw the picture of pixels kept under `key` over the cells `(x, y,
        /// w, h)`, clipped to `(cx, cy, cw, ch)`, two pixels a cell in half
        /// blocks (`▀`): what a terminal that shows no images shows of it.
        /// False for a key not kept (any more).
        /// @return boolean
        fn grid_image(_, sh, (key, x, y, w, h, cx, cy, cw, ch) => (String, f64, f64, f64, f64, f64, f64, f64, f64)) {
            let Some(pixmap) = paw_raster::pixels::get(&key) else { return Ok(false) };
            let clip = Rect { x: cell(cx), y: cell(cy), w: cell(cw), h: cell(ch) };
            let area = Rect { x: cell(x), y: cell(y), w: cell(w), h: cell(h) };
            if area.w <= 0 || area.h <= 0 {
                return Ok(true);
            }
            let colour = |c: Option<paw_raster::Rgba>| c.map_or(Color::Default, |c| Color::Rgb(c.r, c.g, c.b));
            let highlights = sh.screen.highlights.borrow();
            let shown = |c: Color| if highlights.full_colour { c } else { highlights.depth().colour(c) };
            let halves = paw_raster::pixels::half_blocks(&pixmap, area.w as u32, area.h as u32);
            let (mut grid, mut scenes) = (sh.screen.grid.borrow_mut(), sh.scenes.borrow_mut());
            for (i, [top, bottom]) in halves.into_iter().enumerate() {
                let (col, row) = (area.x + i as i32 % area.w, area.y + i as i32 / area.w);
                // The half that has a colour is the character's.
                let (ch, fg, bg) = match (top, bottom) {
                    (Some(_), _) => ("▀", top, bottom),
                    (None, Some(_)) => ("▄", bottom, None),
                    (None, None) => (" ", None, None),
                };
                let style = Style { fg: Some(colour(fg)), bg: Some(colour(bg)), ..Style::default() };
                scenes.text(clip, col, row, ch, style);
                let style = Style { fg: style.fg.map(shown), bg: style.bg.map(shown), ..style };
                grid.text(clip, col, row, ch, style);
            }
            Ok(true)
        }
        /// Keep the cells of the area `(x, y, w, h)`, clipped to `(cx, cy,
        /// cw, ch)`, under `key`, to put back on a later frame with
        /// `grid_put` when what they were drawn from has not changed.
        /// @return nil
        fn grid_keep(_, sh, (key, x, y, w, h, cx, cy, cw, ch) => (String, f64, f64, f64, f64, f64, f64, f64, f64)) {
            let area = Rect { x: cell(x), y: cell(y), w: cell(w), h: cell(h) }
                .intersect(&Rect { x: cell(cx), y: cell(cy), w: cell(cw), h: cell(ch) });
            let kept = sh.screen.grid.borrow().keep(area);
            let mut all = sh.screen.kept_cells.borrow_mut();
            match kept {
                Some(kept) => all.insert(key, kept),
                None => all.remove(&key),
            };
            Ok(())
        }
        /// Put the cells kept under `key` back, if they were kept from the
        /// same area: true when they were. Nothing is drawn else.
        /// @return boolean
        fn grid_put(_, sh, (key, x, y, w, h, cx, cy, cw, ch) => (String, f64, f64, f64, f64, f64, f64, f64, f64)) {
            let area = Rect { x: cell(x), y: cell(y), w: cell(w), h: cell(h) }
                .intersect(&Rect { x: cell(cx), y: cell(cy), w: cell(cw), h: cell(ch) });
            let all = sh.screen.kept_cells.borrow();
            Ok(all.get(&key).is_some_and(|kept| sh.screen.grid.borrow_mut().put_kept(area, kept)))
        }
        /// Restyle the area `(x, y, w, h)`, clipped to `(cx, cy, cw, ch)`, in
        /// `style` as `grid_text` takes it, and overwrite its characters when
        /// `fill` is given.
        /// @param style integer | string | types.CellStyle
        /// @return nil
        fn grid_fill(_, sh, (x, y, w, h, fill, style, cx, cy, cw, ch) => (f64, f64, f64, f64, Option<LuaText>, LuaValue, f64, f64, f64, f64)) {
            let style = style_of(&sh, &style)?;
            let fill = match fill {
                Some(s) => s.to_str()?.chars().next(),
                None => None,
            };
            let clip = Rect { x: cell(cx), y: cell(cy), w: cell(cw), h: cell(ch) };
            let area = Rect { x: cell(x), y: cell(y), w: cell(w), h: cell(h) };
            sh.scenes.borrow_mut().fill(clip, area, fill, style);
            sh.screen.grid.borrow_mut().fill(clip, area, fill, style);
            Ok(())
        }

    }
    Ok(())
}
