//! `paw.api`: the ruler of the time views (`crate::painter::Composition`).
//! A view composes its ruler with the marks of Lua, the kernel paints it,
//! and `K` and the pointer read where the compositor placed each mark. The
//! kernel keeps the ask of each window, and composes it again for a scroll
//! or a zoom inside the time of its marks (ADR 0161).

use std::collections::HashMap;

use paw_scene::cells::{Rect, Style};
use schemars::JsonSchema;
use serde::Serialize;

use crate::painter::{Clock, Composition, Placed, RulerAsk, RulerMark, RulerOp, TimeAxis};
use crate::rows::WindowTime;
use crate::closing::Closing;
use crate::view_state::{SeatId, WindowId};

use super::Shared;
use super::painter::PaintRect;
use super::typed::Data;

/// A mark as the compositor placed it, as Lua reads it: the mark of Lua
/// (its index in the list that the view gave, from 1) or the mark that the
/// kernel made, and where it went. A mark of Lua that stays in sight at
/// the left edge has the beat of the edge (`stays_at`) and the sign that
/// it shows there (`stays_sign`).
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
    #[serde(skip_serializing_if = "Option::is_none")]
    stays_at: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stays_sign: Option<String>,
}

impl PlacedOut {
    fn of(placed: &Placed, composition: &Composition) -> Self {
        let from_lua = placed.mark < composition.from_lua;
        let stayed = composition.stayed.contains(&placed.mark).then(|| composition.marks.get(placed.mark)).flatten();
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
            stays_at: stayed.map(|mark| mark.beat),
            stays_sign: stayed.and_then(|mark| mark.sign.clone()),
        }
    }
}

/// The style of the highlight group `name`, the plain style for none.
fn style_of(sh: &Shared, name: Option<&str>) -> Style {
    name.map_or_else(Style::default, |name| sh.screen.highlights.borrow().get(name))
}

/// The ruler that a window of a time view composed last: the ask of the
/// view, the time of the window, the composition, and its serial number,
/// which changes with each composition.
struct KeptRuler {
    ask: RulerAsk,
    time: WindowTime,
    composition: Composition,
    serial: u64,
}

/// The rulers that each window of each time view composed last, by the
/// name of the view and the window (`paw.api.ruler_compose`), for its
/// paint, `K` and the pointer. A frame drawn with no window (a snapshot, a
/// scene) has the window 0. The view keeps one ruler for its pointer and
/// `K` (its `geometry.ruler`), and composes and reads it in one frame, so
/// the last frame of the view with no window owns the key of window 0.
#[derive(Default)]
pub(crate) struct Rulers {
    kept: HashMap<(String, WindowId), KeptRuler>,
    serials: u64,
}

impl Rulers {
    fn get(&self, view: &str, window: WindowId) -> Option<&KeptRuler> {
        self.kept.get(&(view.to_owned(), window))
    }

    fn keep(&mut self, view: String, window: WindowId, ask: RulerAsk, time: WindowTime, composition: Composition) {
        self.serials += 1;
        self.kept.insert((view, window), KeptRuler { ask, time, composition, serial: self.serials });
    }
}

impl Closing for Rulers {
    fn forget_window(&mut self, _: SeatId, window: WindowId) {
        self.kept.retain(|&(_, shown), _| shown != window);
    }
}

/// Compose `ask` on `axis` in the time `time` of the window.
fn compose(sh: &Shared, ask: &RulerAsk, time: WindowTime, axis: &TimeAxis<'_>) -> Composition {
    let session = sh.session.borrow();
    let project = &session.doc.project;
    let window = time.clock(project);
    let clock = Clock { bars: window.bars(project.tempo_map()), timing: window.timing(), song: project.tempo_map() };
    Composition::compose(ask, axis, &clock)
}

/// Where the steps of a ruler go: the grid alone, or the grid and the
/// scene that is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Onto {
    Grid,
    GridAndScene,
}

/// Draw the steps of a ruler in the cells `area` of the screen, cut to
/// `clip`.
fn draw(sh: &Shared, ops: &[RulerOp], area: Rect, clip: Rect, onto: Onto) {
    let mut grid = sh.screen.grid.borrow_mut();
    let mut scenes = (onto == Onto::GridAndScene).then(|| sh.scenes.borrow_mut());
    for op in ops {
        match op {
            RulerOp::Fill { x, y, w, style } => {
                let style = style_of(sh, style.as_deref());
                let cells = Rect { x: area.x + x, y: area.y + y, w: *w, h: 1 };
                if let Some(scenes) = scenes.as_mut() {
                    scenes.fill(clip, cells, None, style);
                }
                grid.fill(clip, cells, None, style);
            }
            RulerOp::Text { x, y, text, style } => {
                let style = style_of(sh, style.as_deref());
                if let Some(scenes) = scenes.as_mut() {
                    scenes.text(clip, area.x + x, area.y + y, text, style);
                }
                grid.text(clip, area.x + x, area.y + y, text, style);
            }
        }
    }
}

/// Compose the ruler kept for the window `window` of the arrange view
/// again on `axis`, keep it, and paint it on the grid in the cells `area`,
/// cut to `clip`: the frame of a scroll or a zoom in the kernel. Gives the
/// cells of the labels of its first line, for the cap of the playhead.
/// None when it cannot: no ruler is kept for the window, its width is not
/// the width of `area`, or the marks of Lua are not all there for the new
/// sight.
pub(crate) fn scrolled(sh: &Shared, window: WindowId, axis: &TimeAxis<'_>, area: Rect, clip: Rect) -> Option<Vec<[i32; 2]>> {
    let key = ("arrange".to_owned(), window);
    let kept = sh.screen.rulers.borrow_mut().kept.remove(&key)?;
    if kept.ask.width != area.w || !kept.ask.covers(axis) {
        sh.screen.rulers.borrow_mut().kept.insert(key, kept);
        return None;
    }
    let composition = compose(sh, &kept.ask, kept.time, axis);
    draw(sh, &composition.paint(), area, clip, Onto::Grid);
    let labels = composition.label_spans(0);
    sh.screen.rulers.borrow_mut().keep(key.0, window, kept.ask, kept.time, composition);
    Some(labels)
}

/// Whether the ruler kept for the window `window` of the arrange view can
/// be composed again on `axis`, `width` columns wide.
pub(crate) fn can_scroll(sh: &Shared, window: WindowId, axis: &TimeAxis<'_>, width: i32) -> bool {
    sh.screen.rulers.borrow().get("arrange", window).is_some_and(|kept| kept.ask.width == width && kept.ask.covers(axis))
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
        let folds = ask.folds_at(ask.zoom);
        let axis = TimeAxis::new(ask.left, ask.zoom, &folds);
        let composition = compose(&sh, &ask, time.0, &axis);
        sh.screen.rulers.borrow_mut().keep(view, window, ask, time.0, composition);
        Ok(())
    }
    /// Paint the ruler kept for the window `window` of the view `view` in
    /// the cells `area` of the screen, cut to `clip`. Nothing when none is
    /// kept.
    fn ruler_paint(_, sh, view: String, window: WindowId, area: Data<PaintRect>, clip: Data<PaintRect>) -> () {
        let ops = sh.screen.rulers.borrow().get(&view, window).map(|kept| kept.composition.paint());
        if let Some(ops) = &ops {
            draw(&sh, ops, Rect::from(area.0), Rect::from(clip.0), Onto::GridAndScene);
        }
        Ok(())
    }
    /// Where the compositor placed each mark in sight of the ruler kept
    /// for the window `window` of the view `view`: empty when none is kept.
    fn ruler_placed(_, sh, view: String, window: WindowId) -> Vec<PlacedOut> {
        let rulers = sh.screen.rulers.borrow();
        Ok(rulers.get(&view, window).map(|kept| kept.composition.placed.iter().map(|placed| PlacedOut::of(placed, &kept.composition)).collect()).unwrap_or_default())
    }
    /// The serial number of the composition of the ruler kept for the
    /// window `window` of the view `view`, which changes when the kernel
    /// composes it again (a scroll or a zoom in the kernel): what
    /// `ruler_placed` gives changes with it. 0 when none is kept.
    fn ruler_serial(_, sh, view: String, window: WindowId) -> u64 {
        Ok(sh.screen.rulers.borrow().get(&view, window).map_or(0, |kept| kept.serial))
    }
    /// The columns of line `y` of the ruler kept for the window `window`
    /// of the view `view` that a label takes, as runs `{from, to}` with
    /// `to` past the run: the cap of the playhead keeps off them. Empty
    /// when none is kept.
    fn ruler_label_spans(_, sh, view: String, window: WindowId, y: i32) -> Vec<[i32; 2]> {
        Ok(sh.screen.rulers.borrow().get(&view, window).map(|kept| kept.composition.label_spans(y)).unwrap_or_default())
    }
}
