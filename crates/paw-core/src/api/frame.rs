//! `paw.api`: the frame. The kernel lays the windows of the screen out
//! (`paw_scene::layout`) and puts them together (`crate::compose`).

use std::borrow::Cow;

use mlua::{FromLua, Function, Lua, Value as LuaValue};
use paw_scene::layout::{self, LayoutNode, Placement, ScreenLayout};
use schemars::{JsonSchema, Schema, SchemaGenerator};

use crate::compose::{Composed, Frame, FrameGlyphs, FrameWindow};

use super::typed::Data;
use super::{Entry, call_kernel};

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
    /// keeps its cells when it has a stamp. With `check`, each window is
    /// drawn, and `misses` tells each one that drew other cells with the
    /// same stamp.
    fn ui_compose(lua, sh, windows: Data<Vec<FrameWindow>>, glyphs: Data<FrameGlyphs>, check: bool) -> Composed {
        let frame = Frame {
            grid: &sh.screen.grid,
            highlights: &sh.screen.highlights,
            kept: &sh.screen.kept_windows,
            glyphs: &glyphs.0,
            check,
        };
        frame.compose(&windows.0, |index| {
            let window = &windows.0[index];
            call_kernel::<()>(lua, &sh, Entry::RenderView, (window.view.as_str(), window.w, window.h, index + 1))
        })
    }
}
