//! `paw.api`: the frame. The kernel lays the windows of the screen out
//! (`paw_scene::layout`) and puts them together (`crate::compose`).

use std::borrow::Cow;

use mlua::{FromLua, Function, Lua, Value as LuaValue};
use paw_scene::layout::{self, LayoutNode, Placement, ScreenLayout};
use schemars::{JsonSchema, Schema, SchemaGenerator};

use crate::compose::{Composed, Frame, FrameGlyphs, FrameViews, FrameWindow, KeptUse, Window};

use super::typed::Data;
use super::{Entry, Shared, call_kernel};

/// The function that gives the rows that the view of a window needs at a
/// width: it takes the number of the window's node and the width
/// (`types.FitRows`).
pub(crate) struct FitRows(Function);

impl FromLua for FitRows {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        Function::from_lua(value, lua).map(Self)
    }
}

impl JsonSchema for FitRows {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "FitRows".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "x-teal": "FitRows" })
    }
}

/// The function that gives the stamp of a window with a late stamp, after
/// the windows before it are composed: it takes the number of the window
/// in the frame, from 1 (`types.StampOf`).
pub(crate) struct StampOf(Function);

impl FromLua for StampOf {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        Function::from_lua(value, lua).map(Self)
    }
}

impl JsonSchema for StampOf {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "StampOf".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "x-teal": "StampOf" })
    }
}

/// The views of the screen, as the composition asks them: through
/// `paw._kernel.render_view` and `stamp_of`.
struct ScreenViews<'a> {
    lua: &'a Lua,
    shared: &'a Shared,
    windows: &'a [Window],
    stamp_of: &'a StampOf,
}

impl FrameViews for ScreenViews<'_> {
    type Error = mlua::Error;

    fn draw(&mut self, index: usize) -> mlua::Result<()> {
        let window = &self.windows[index];
        call_kernel::<()>(self.lua, self.shared, Entry::RenderView, (window.view.as_str(), window.area.w, window.area.h, index + 1))
    }

    fn stamp(&mut self, index: usize) -> mlua::Result<Option<String>> {
        self.stamp_of.0.call(index + 1)
    }

    fn bar(&mut self, index: usize, bar: crate::bars::Bar) {
        self.shared.draw_bar(bar, self.windows[index].area);
    }

    fn surface(&mut self, index: usize) -> mlua::Result<()> {
        let shown = &self.windows[index];
        if let crate::compose::Content::Surface { window, focused } = shown.content {
            let placed = super::surface::Placed { window, view: &shown.view, area: shown.area, background: shown.background.as_deref(), focused };
            super::surface::draw_whole(self.lua, self.shared, &placed);
        }
        Ok(())
    }
}

/// A layout that asks `fit` for the rows of each window that fits its
/// rows. The first error of `fit` is the result.
fn laid_out(fit: &FitRows, lay: impl FnOnce(&mut dyn FnMut(usize, i32) -> Option<i32>) -> Placement) -> mlua::Result<Placement> {
    let mut failed = None;
    let placement = lay(&mut |node, width| {
        fit.0.call::<Option<i32>>((node, width)).unwrap_or_else(|error| {
            failed.get_or_insert(error);
            None
        })
    });
    failed.map_or(Ok(placement), Err)
}

functions! {
    /// Lay a screen of `width` by `height` cells out: the tab line along
    /// the top, the rows along the bottom, the tree of windows between
    /// them, and the windows that float along the right edge. `fit` gives
    /// the rows that a window with `fits` needs at a width (nil: no need).
    /// Nodes are numbered from 0, the root first, in the order of a walk
    /// of the tree.
    fn ui_arrange(_, _sh, screen: Data<ScreenLayout>, width: i32, height: i32, fit: FitRows) -> Placement {
        laid_out(&fit, |fit| layout::arrange(&screen.0, width, height, fit))
    }
    /// Lay the tree `root` out over a rectangle, in any unit (the pixels
    /// of a graphical frontend). No window floats, and none gives its rows
    /// away.
    fn ui_place(_, _sh, root: Data<LayoutNode>, x: i32, y: i32, w: i32, h: i32, fit: FitRows) -> Placement {
        laid_out(&fit, |fit| layout::place(&root.0, x, y, w, h, fit))
    }
    /// Put the windows of the screen together, in order. paw draws the
    /// edge and the background of each window. It puts the cells of a
    /// window back when its stamp is the same as when paw kept them.
    /// Else the view draws the window (`paw._kernel.render_view`), and paw
    /// keeps its cells when it has a stamp. `stamp_of` gives the stamp of
    /// a window with `late_stamp`, after the windows before it. With
    /// `check`, each window is drawn, and `misses` tells each one that
    /// drew other cells with the same stamp.
    fn ui_compose(lua, sh, windows: Data<Vec<FrameWindow>>, glyphs: Data<FrameGlyphs>, check: bool, stamp_of: StampOf) -> Composed {
        let flags: Vec<_> = windows.0.iter().map(|window| super::surface::Flags { overlay: window.overlay, mouse: window.mouse, number: window.window }).collect();
        let windows = windows.0.into_iter().map(Window::try_from).collect::<Result<Vec<_>, _>>().map_err(mlua::Error::external)?;
        for (window, flags) in windows.iter().zip(flags) {
            super::surface::composed(&sh, window, flags);
        }
        let frame = Frame {
            grid: &sh.screen.grid,
            highlights: &sh.screen.highlights,
            kept: &sh.screen.kept_windows,
            glyphs: &glyphs.0,
            kept_use: if check { KeptUse::Check } else { KeptUse::PutBack },
        };
        frame.compose(&windows, &mut ScreenViews { lua, shared: &sh, windows: &windows, stamp_of: &stamp_of })
    }
}
