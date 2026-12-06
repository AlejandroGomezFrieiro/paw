//! The composition of a frame: the kernel puts the windows of the screen
//! together. Lua gives the windows in the order of the screen
//! ([`FrameWindow`]). The kernel draws the edge of each window (a rule or a
//! box) and its background. It asks a view to draw a window only when the
//! window changed: a window with a stamp that is the same as when the
//! kernel kept its cells gets its cells back, with its live parts, and its
//! view does not draw ([`KeptWindow`]).

use std::cell::RefCell;
use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::grid::{BOLD, DIM, Grid, Highlights, ITALIC, KeptCells, REVERSE, Rect, STRIKE, Style, UNDERLINE};
use paw_scene::layout::Edge;

/// A window of a frame, where its view draws, in the order of the screen.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrameWindow {
    /// The key that the kernel keeps the cells of the window under: one
    /// for each seat and window.
    pub key: String,
    /// The view of the window.
    pub view: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// What goes along the edge of the window, out of where its view
    /// draws: a rule in the column on its left, or a box around it.
    #[serde(default)]
    pub edge: Option<Edge>,
    /// The highlight group of the lines of a box.
    #[serde(default)]
    pub border: Option<String>,
    /// The highlight group that fills the window before its view draws.
    #[serde(default)]
    pub background: Option<String>,
    /// A text of all that the drawing of the window reads. A window
    /// without one is drawn in each frame.
    #[serde(default)]
    pub stamp: Option<String>,
    /// The window is too small for its view: this text shows in its place.
    #[serde(default)]
    pub small: Option<String>,
}

impl FrameWindow {
    fn area(&self) -> Rect {
        Rect { x: self.x, y: self.y, w: self.w, h: self.h }
    }
}

/// The characters of the edges of windows.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub(crate) struct FrameGlyphs {
    pub rule: String,
    pub tl: String,
    pub tr: String,
    pub bl: String,
    pub br: String,
    pub h: String,
    pub v: String,
}

/// What a composition did.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Composed {
    /// For each window, in order: true when the kernel put its kept cells
    /// back and its view did not draw.
    pub kept: Vec<bool>,
    /// When the windows are checked: each window that drew other cells
    /// with the same stamp, as a message.
    pub misses: Vec<String>,
}

/// The cells of a window as its view drew them, and its live parts. A
/// window that keeps an area for pixels is not kept: the pixels are drawn
/// after the cells, so its view draws it in each frame.
pub(crate) struct KeptWindow {
    stamp: String,
    cells: KeptCells,
    /// For each live part, in order: the cells under it before it was
    /// drawn, and the cells that it drew.
    parts: Vec<(KeptCells, KeptCells)>,
}

/// The kept windows, by the key of each ([`FrameWindow::key`]). A change of
/// a highlight forgets them, because their cells have its colours.
pub(crate) type KeptWindows = RefCell<HashMap<String, KeptWindow>>;

/// What a composition draws on and reads.
pub(crate) struct Frame<'s> {
    pub grid: &'s RefCell<Grid>,
    pub highlights: &'s RefCell<Highlights>,
    pub kept: &'s KeptWindows,
    pub glyphs: &'s FrameGlyphs,
    /// Draw each window with a stamp anyway, and tell each window that
    /// drew other cells with the same stamp (`paw.opt.check_stamps`).
    pub check: bool,
}

/// The attributes that a box takes off what is under it.
const NO_ATTRIBUTES: Style = Style { fg: None, bg: None, on: 0, off: BOLD | DIM | ITALIC | UNDERLINE | REVERSE | STRIKE };

impl Frame<'_> {
    /// Put `windows` together on the grid. `draw(i)` has the view of the
    /// window number `i` draw it. The grid is not borrowed while it runs.
    pub(crate) fn compose<E>(&self, windows: &[FrameWindow], mut draw: impl FnMut(usize) -> Result<(), E>) -> Result<Composed, E> {
        let mut composed = Composed::default();
        for (index, window) in windows.iter().enumerate() {
            self.edge(window);
            if let Some(text) = &window.small {
                self.background(window);
                let style = self.style("TooSmall");
                self.grid.borrow_mut().text(window.area(), window.x, window.y, text, style);
                composed.kept.push(false);
                continue;
            }
            let area = window.area().intersect(&self.grid.borrow().rect());
            let same = window.stamp.as_ref().is_some_and(|stamp| {
                self.kept.borrow().get(&window.key).is_some_and(|kept| kept.stamp == *stamp && kept.cells.rect() == area)
            });
            if same && !self.check {
                self.put_back(&window.key);
                composed.kept.push(true);
                continue;
            }
            self.background(window);
            let (surfaces, live) = {
                let grid = self.grid.borrow();
                (grid.surfaces.len(), grid.live.len())
            };
            draw(index)?;
            let grid = self.grid.borrow();
            let mut kept = self.kept.borrow_mut();
            match &window.stamp {
                Some(stamp) if grid.surfaces.len() == surfaces => {
                    let Some(cells) = grid.keep(area) else {
                        kept.remove(&window.key);
                        composed.kept.push(false);
                        continue;
                    };
                    let parts: Vec<_> = (live..grid.live.len()).filter_map(|i| grid.live_part(i)).collect();
                    let now = KeptWindow { stamp: stamp.clone(), cells, parts };
                    if same && let Some(before) = kept.get(&window.key) {
                        composed.misses.extend(miss(&window.view, before, &now));
                    }
                    kept.insert(window.key.clone(), now);
                }
                _ => {
                    kept.remove(&window.key);
                }
            }
            composed.kept.push(false);
        }
        Ok(composed)
    }

    fn style(&self, group: &str) -> Style {
        self.highlights.borrow().get(group)
    }

    fn background(&self, window: &FrameWindow) {
        if let Some(group) = &window.background {
            let style = self.style(group);
            let area = window.area();
            self.grid.borrow_mut().fill(area, area, Some(' '), style);
        }
    }

    fn edge(&self, window: &FrameWindow) {
        let glyphs = self.glyphs;
        match window.edge {
            None => {}
            Some(Edge::Rule) => {
                let style = self.style("Rule");
                let column = Rect { x: window.x - 1, y: window.y, w: 1, h: window.h };
                self.grid.borrow_mut().fill(column, column, glyphs.rule.chars().next(), style);
            }
            Some(Edge::Box) => {
                let (normal, line) = (self.style("Normal"), self.style(window.border.as_deref().unwrap_or("Border")));
                let outer = Rect { x: window.x - 1, y: window.y - 1, w: window.w + 2, h: window.h + 2 };
                let mut grid = self.grid.borrow_mut();
                grid.fill(outer, outer, Some(' '), normal);
                grid.fill(outer, outer, None, NO_ATTRIBUTES);
                let across = glyphs.h.repeat(usize::try_from(window.w).unwrap_or(0));
                grid.text(outer, outer.x, outer.y, &format!("{}{across}{}", glyphs.tl, glyphs.tr), line);
                for row in window.y..window.y + window.h {
                    grid.text(outer, outer.x, row, &glyphs.v, line);
                    grid.text(outer, window.x + window.w, row, &glyphs.v, line);
                }
                grid.text(outer, outer.x, window.y + window.h, &format!("{}{across}{}", glyphs.bl, glyphs.br), line);
            }
        }
    }

    /// Put the kept window `key` back: its live parts, each over what was
    /// under it and as it drew them, then what the window drew over them.
    fn put_back(&self, key: &str) {
        let kept = self.kept.borrow();
        let Some(window) = kept.get(key) else { return };
        let mut grid = self.grid.borrow_mut();
        for (under, drawn) in &window.parts {
            grid.put_kept(under.rect(), under);
            if let Some(index) = grid.live_begin(under.rect()) {
                grid.put_kept(drawn.rect(), drawn);
                grid.live_end(index);
            }
        }
        grid.put_kept(window.cells.rect(), &window.cells);
    }
}

/// The message for a window of `view` that drew other cells with the same
/// stamp. The cells of the live parts move on their own and are not
/// compared.
fn miss(view: &str, before: &KeptWindow, now: &KeptWindow) -> Option<String> {
    let live: Vec<Rect> = before.parts.iter().chain(&now.parts).map(|(under, _)| under.rect()).collect();
    let ((x, y), was, is) = before.cells.first_difference(&now.cells, &live)?;
    Some(format!(
        "paw.opt.check_stamps: the view {view} drew other cells with the same stamp: at column {x}, row {y}, `{}` and before `{}`",
        is.ch, was.ch
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Screen {
        grid: RefCell<Grid>,
        highlights: RefCell<Highlights>,
        kept: KeptWindows,
        glyphs: FrameGlyphs,
    }

    impl Screen {
        fn new() -> Self {
            let glyph = |text: &str| text.to_string();
            Self {
                grid: RefCell::new(Grid::new(8, 2)),
                highlights: RefCell::default(),
                kept: KeptWindows::default(),
                glyphs: FrameGlyphs { rule: glyph("|"), tl: glyph("+"), tr: glyph("+"), bl: glyph("+"), br: glyph("+"), h: glyph("-"), v: glyph("|") },
            }
        }

        /// Clear the grid, compose one window with `stamp` whose view
        /// writes `text`, and give the windows that drew and the first row.
        fn frame(&self, stamp: Option<&str>, check: bool, text: &str) -> (Vec<usize>, Composed, String) {
            self.grid.borrow_mut().clear();
            let window = FrameWindow {
                key: "w".into(),
                view: "v".into(),
                x: 0,
                y: 0,
                w: 8,
                h: 2,
                edge: None,
                border: None,
                background: None,
                stamp: stamp.map(str::to_string),
                small: None,
            };
            let frame = Frame { grid: &self.grid, highlights: &self.highlights, kept: &self.kept, glyphs: &self.glyphs, check };
            let mut drew = Vec::new();
            let composed = frame
                .compose(std::slice::from_ref(&window), |index| {
                    drew.push(index);
                    self.grid.borrow_mut().text(window.area(), 0, 0, text, Style::default());
                    Ok::<(), ()>(())
                })
                .expect("the draw does not fail");
            let row = self.grid.borrow().cells[..8].iter().map(|cell| cell.ch).collect::<String>();
            (drew, composed, row)
        }
    }

    #[test]
    fn a_window_with_the_same_stamp_gets_its_cells_back_and_its_view_does_not_draw() {
        let screen = Screen::new();
        assert_eq!(screen.frame(Some("a"), false, "one").0, [0], "the first frame draws the window");
        let (drew, composed, row) = screen.frame(Some("a"), false, "two");
        assert_eq!((drew.len(), composed.kept, row.trim_end()), (0, vec![true], "one"), "the same stamp");
        let (drew, _, row) = screen.frame(Some("b"), false, "two");
        assert_eq!((drew, row.trim_end()), (vec![0], "two"), "another stamp draws again");
        assert_eq!(screen.frame(None, false, "two").0, [0], "a window without a stamp draws in each frame");
    }

    #[test]
    fn the_check_tells_a_window_that_drew_other_cells_with_the_same_stamp() {
        let screen = Screen::new();
        screen.frame(Some("a"), true, "one");
        assert_eq!(screen.frame(Some("a"), true, "one").1.misses, Vec::<String>::new(), "the same cells");
        let misses = screen.frame(Some("a"), true, "two").1.misses;
        assert_eq!(misses.len(), 1, "other cells: {misses:?}");
        assert!(misses[0].contains("at column 0, row 0"), "the first cell that differs: {}", misses[0]);
    }
}
