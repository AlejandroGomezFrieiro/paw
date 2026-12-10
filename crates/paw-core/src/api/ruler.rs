//! `paw.api`: the ruler of the time views (`crate::painter::Composition`).
//! A view composes its ruler with the marks of Lua, the kernel paints it,
//! and `K` and the pointer read where the compositor placed each mark.

use paw_scene::cells::{Rect, Style};
use paw_scene::props::Jump;
use schemars::JsonSchema;
use serde::Serialize;

use crate::painter::{Clock, Composition, Placed, RulerAsk, RulerMark, RulerOp, TimeAxis};
use crate::rows::WindowTime;
use crate::view_state::WindowId;

use super::Shared;
use super::painter::PaintRect;
use super::typed::Data;

/// A mark as the compositor placed it, as Lua reads it: the mark of Lua
/// (its index in the list that the view gave, from 1) or the mark that the
/// kernel made, and where it went.
#[derive(Serialize, JsonSchema)]
pub(crate) struct PlacedOut {
    #[serde(skip_serializing_if = "Option::is_none")]
    mark: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    made: Option<RulerMark>,
    y: i32,
    x: i32,
    x0: i32,
    x1: i32,
    top: bool,
    sign: bool,
    inline: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

impl PlacedOut {
    fn of(placed: &Placed, composition: &Composition) -> Self {
        let from_lua = placed.mark < composition.from_lua;
        PlacedOut {
            mark: from_lua.then_some(placed.mark + 1),
            made: (!from_lua).then(|| composition.marks[placed.mark].clone()),
            y: placed.y,
            x: placed.x,
            x0: placed.x0,
            x1: placed.x1,
            top: placed.top,
            sign: placed.sign,
            inline: placed.inline,
            label: placed.label.clone(),
        }
    }
}

/// The style of the highlight group `name`, the plain style for none.
fn style_of(sh: &Shared, name: Option<&str>) -> Style {
    name.map_or_else(Style::default, |name| sh.screen.highlights.borrow().get(name))
}

/// Draw the steps of a ruler on the grid and on the scene that is drawn,
/// in the cells `area` of the screen, cut to `clip`.
fn draw(sh: &Shared, ops: &[RulerOp], area: Rect, clip: Rect) {
    let (mut grid, mut scenes) = (sh.screen.grid.borrow_mut(), sh.scenes.borrow_mut());
    for op in ops {
        match op {
            RulerOp::Fill { x, y, w, style } => {
                let style = style_of(sh, style.as_deref());
                let cells = Rect { x: area.x + x, y: area.y + y, w: *w, h: 1 };
                scenes.fill(clip, cells, None, style);
                grid.fill(clip, cells, None, style);
            }
            RulerOp::Text { x, y, text, style } => {
                let style = style_of(sh, style.as_deref());
                scenes.text(clip, area.x + x, area.y + y, text, style);
                grid.text(clip, area.x + x, area.y + y, text, style);
            }
        }
    }
}

functions! {
    /// Compose the ruler of the window `window` of the view `view`, and
    /// keep it: the marks
    /// of Lua (`ask.marks`, each on its line `ask.lines`), the rows that
    /// the kernel makes (`ask.bars`, `ask.beats`) in the time of the
    /// window `time` (as `paw.time.window` gives it), on the axis of
    /// `ask.left`, `ask.zoom` and `ask.folds`, `ask.width` columns wide.
    fn ruler_compose(_, sh, view: String, window: WindowId, ask: Data<RulerAsk>, time: Data<WindowTime>) -> () {
        let ask = ask.0;
        let folds: Vec<Jump> = ask.folds.iter().map(|&[from, to, width]| Jump(from, to, width)).collect();
        let axis = TimeAxis::new(ask.left, ask.zoom, &folds);
        let composition = {
            let session = sh.session.borrow();
            let project = &session.doc.project;
            let window = time.0.clock(project);
            let clock = Clock { bars: window.bars(project.tempo_map()), timing: window.timing(), song: project.tempo_map() };
            Composition::compose(ask, &axis, &clock)
        };
        sh.screen.rulers.borrow_mut().insert((view, window), composition);
        Ok(())
    }
    /// Paint the ruler kept for the window `window` of the view `view` in
    /// the cells `area` of the screen, cut to `clip`. False when none is
    /// kept.
    fn ruler_paint(_, sh, view: String, window: WindowId, area: Data<PaintRect>, clip: Data<PaintRect>) -> bool {
        let ops = sh.screen.rulers.borrow().get(&(view, window)).map(Composition::paint);
        if let Some(ops) = &ops {
            draw(&sh, ops, Rect::from(area.0), Rect::from(clip.0));
        }
        Ok(ops.is_some())
    }
    /// Where the compositor placed each mark in sight of the ruler kept
    /// for the window `window` of the view `view`: empty when none is kept.
    fn ruler_placed(_, sh, view: String, window: WindowId) -> Vec<PlacedOut> {
        let rulers = sh.screen.rulers.borrow();
        Ok(rulers.get(&(view, window)).map(|composition| composition.placed.iter().map(|placed| PlacedOut::of(placed, composition)).collect()).unwrap_or_default())
    }
    /// The columns of line `y` of the ruler kept for the window `window`
    /// of the view `view` that a label takes, as runs `{from, to}` with
    /// `to` past the run: the cap of the playhead keeps off them. Empty
    /// when none is kept.
    fn ruler_label_spans(_, sh, view: String, window: WindowId, y: i32) -> Vec<[i32; 2]> {
        Ok(sh.screen.rulers.borrow().get(&(view, window)).map(|composition| composition.label_spans(y)).unwrap_or_default())
    }
}
