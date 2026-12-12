//! The composition of a frame: the kernel puts the windows of the screen
//! together. Lua gives the windows in the order of the screen
//! ([`FrameWindow`], checked into a [`Window`]). The kernel draws the edge
//! of each window (a rule or a box) and its background. It asks a view to
//! draw a window only when the window changed: a window with a stamp that
//! is the same as when the kernel kept its cells gets its cells back, with
//! its live parts, and its view does not draw ([`KeptWindow`]).

use std::cell::RefCell;
use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bars::Bar;
use crate::view_state::WindowId;
use crate::grid::{BOLD, DIM, Grid, Highlights, ITALIC, KernelPart, KeptCells, REVERSE, Rect, STRIKE, Style, UNDERLINE};
use paw_scene::layout::Edge;

/// A window of a frame as Lua gives it ([`Window`] is the window that the
/// kernel composes).
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrameWindow {
    /// The key that the kernel keeps the cells of the window under: one
    /// for each seat and window.
    pub key: String,
    /// The view of the window.
    pub view: String,
    /// The number of the window of the layout that the window shows, if
    /// it shows one (not a bar, a float or an overlay).
    #[serde(default)]
    pub window: Option<WindowId>,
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
    /// The title on the top line of a box.
    #[serde(default)]
    pub title: Option<String>,
    /// The highlight group that fills the window before its view draws.
    #[serde(default)]
    pub background: Option<String>,
    /// A text of all that the drawing of the window reads. A window
    /// without one is drawn in each frame.
    #[serde(default)]
    pub stamp: Option<String>,
    /// The stamp of the window comes from Lua when the windows before it
    /// are composed (`stamp_of`): the window takes its time from one of
    /// them.
    #[serde(default)]
    pub late_stamp: bool,
    /// The window is too small for its view: this text shows in its place.
    #[serde(default)]
    pub small: Option<String>,
    /// The kernel draws the window: a row along the bottom
    /// (`crate::bars`).
    #[serde(default)]
    pub bar: Option<Bar>,
    /// The window shows the surface of its view (`paw.surface`): the
    /// number of the window, whose surface the kernel keeps and draws.
    #[serde(default)]
    pub surface: Option<WindowId>,
    /// The window has the keyboard: the kernel puts the cursor of the
    /// terminal on the box of the cursor of its surface.
    #[serde(default)]
    pub focused: bool,
    /// The window is a box over the windows of the screen (a float, a
    /// hover, the hints of the keys, a menu).
    #[serde(default)]
    pub overlay: bool,
    /// Who takes the mouse of a window that shows a surface: the kernel
    /// (the default), the kernel and `on_box` of the view, or the view.
    #[serde(default)]
    pub mouse: crate::surfaces::SurfaceMouse,
}

/// A window of a frame that is not possible.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum WindowError {
    #[error("the window {0} has a border or a title but no box")]
    EdgeWithoutBox(String),
    #[error("the window {0} is too small for its view and has a stamp")]
    SmallWithStamp(String),
    #[error("the window {0} has a stamp and a late stamp")]
    TwoStamps(String),
    #[error("the window {0} is a row that the kernel draws, and has a stamp or a text")]
    BarWithView(String),
    #[error("the window {0} shows a surface, and has a stamp, a text or a row")]
    SurfaceWithView(String),
}

/// What goes along the edge of a window, out of its area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WindowEdge {
    None,
    /// A rule in the column on the left of the window.
    Rule,
    /// A box around the window, with its lines in the highlight group
    /// `border`, and a title on its top line.
    Box { border: String, title: Option<String> },
}

/// When the kernel knows the stamp of a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stamp {
    /// The window has no stamp: its view draws it in each frame.
    None,
    /// The stamp is known before the frame.
    Known(String),
    /// The stamp is known only after the windows before it are composed
    /// ([`FrameViews::stamp`]).
    Late,
}

/// What shows in a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    /// The window is too small for its view: this text shows in its place.
    Small(String),
    /// The view draws the window, or the kernel puts its kept cells back.
    View(Stamp),
    /// The kernel draws the row in each frame, as a live part.
    Bar(Bar),
    /// The kernel draws the surface of the view in the window with the
    /// number `window` (`crate::surfaces`).
    Surface { window: WindowId, focused: bool },
}

/// A window of a frame, where its view draws, in the order of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Window {
    /// The key that the kernel keeps the cells of the window under.
    pub key: String,
    /// The view of the window.
    pub view: String,
    pub area: Rect,
    pub edge: WindowEdge,
    /// The highlight group that fills the window before it shows.
    pub background: Option<String>,
    pub content: Content,
}

impl TryFrom<FrameWindow> for Window {
    type Error = WindowError;

    fn try_from(window: FrameWindow) -> Result<Self, WindowError> {
        let FrameWindow { key, view, x, y, w, h, edge, border, title, background, stamp, late_stamp, small, bar, surface, focused, overlay: _, mouse: _, window: _ } = window;
        let edge = match (edge, border, title) {
            (None, None, None) => WindowEdge::None,
            (Some(Edge::Rule), None, None) => WindowEdge::Rule,
            (Some(Edge::Box), border, title) => WindowEdge::Box { border: border.unwrap_or_else(|| "Border".into()), title },
            _ => return Err(WindowError::EdgeWithoutBox(view)),
        };
        if let Some(number) = surface {
            if bar.is_some() || small.is_some() || stamp.is_some() || late_stamp {
                return Err(WindowError::SurfaceWithView(view));
            }
            return Ok(Self { key, view, area: Rect { x, y, w, h }, edge, background, content: Content::Surface { window: number, focused } });
        }
        let content = match (bar, small, stamp, late_stamp) {
            (Some(bar), None, None, false) => Content::Bar(bar),
            (Some(_), ..) => return Err(WindowError::BarWithView(view)),
            (None, small, stamp, late_stamp) => match (small, stamp, late_stamp) {
            (Some(text), None, false) => Content::Small(text),
            (Some(_), _, _) => return Err(WindowError::SmallWithStamp(view)),
            (None, Some(_), true) => return Err(WindowError::TwoStamps(view)),
            (None, Some(stamp), false) => Content::View(Stamp::Known(stamp)),
            (None, None, true) => Content::View(Stamp::Late),
            (None, None, false) => Content::View(Stamp::None),
            },
        };
        Ok(Self { key, view, area: Rect { x, y, w, h }, edge, background, content })
    }
}

/// The views of the windows of a frame, as the composition asks them.
pub(crate) trait FrameViews {
    type Error;

    /// Draw the window number `index`. The grid is not borrowed while it
    /// runs.
    fn draw(&mut self, index: usize) -> Result<(), Self::Error>;

    /// The stamp of the window number `index` with a [`Stamp::Late`],
    /// after the windows before it are composed.
    fn stamp(&mut self, index: usize) -> Result<Option<String>, Self::Error>;

    /// Draw the row `bar` in the window number `index`, as a live part.
    fn bar(&mut self, index: usize, bar: Bar);

    /// Draw the surface of the window number `index`.
    fn surface(&mut self, index: usize) -> Result<(), Self::Error>;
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

/// What the composition does with the kept cells of a window whose stamp
/// is the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeptUse {
    /// Put them back, and the view does not draw.
    PutBack,
    /// The view draws anyway, and the composition tells each window that
    /// drew other cells (`paw.opt.check_stamps`).
    Check,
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
    /// drawn, the cells that it drew, and what the kernel draws in it.
    parts: Vec<(KeptCells, KeptCells, Option<KernelPart>)>,
}

/// The kept windows, by the key of each ([`Window::key`]). A change of
/// a highlight forgets them, because their cells have its colours.
pub(crate) type KeptWindows = RefCell<HashMap<String, KeptWindow>>;

/// What a composition draws on and reads.
pub(crate) struct Frame<'s> {
    pub grid: &'s RefCell<Grid>,
    pub highlights: &'s RefCell<Highlights>,
    pub kept: &'s KeptWindows,
    pub glyphs: &'s FrameGlyphs,
    pub kept_use: KeptUse,
}

/// The attributes that a box takes off what is under it.
const NO_ATTRIBUTES: Style = Style { fg: None, bg: None, on: 0, off: BOLD | DIM | ITALIC | UNDERLINE | REVERSE | STRIKE };

impl Frame<'_> {
    /// Put `windows` together on the grid. `views` draws the windows that
    /// changed.
    pub(crate) fn compose<V: FrameViews>(&self, windows: &[Window], views: &mut V) -> Result<Composed, V::Error> {
        let mut composed = Composed::default();
        for (index, window) in windows.iter().enumerate() {
            self.edge(window);
            let kept = match &window.content {
                Content::Small(text) => {
                    self.background(window);
                    let style = self.style("TooSmall");
                    self.grid.borrow_mut().text(window.area, window.area.x, window.area.y, text, style);
                    false
                }
                Content::Bar(bar) => {
                    self.background(window);
                    views.bar(index, *bar);
                    false
                }
                Content::Surface { .. } => {
                    self.background(window);
                    views.surface(index)?;
                    false
                }
                Content::View(stamp) => {
                    let stamp = match stamp {
                        Stamp::None => None,
                        Stamp::Known(text) => Some(text.clone()),
                        Stamp::Late => views.stamp(index)?,
                    };
                    self.view(window, stamp, index, views, &mut composed.misses)?
                }
            };
            composed.kept.push(kept);
        }
        Ok(composed)
    }

    /// Show the window number `index` of a view: its kept cells when its
    /// `stamp` is the same, else what its view draws. True when the kept
    /// cells went back.
    fn view<V: FrameViews>(&self, window: &Window, stamp: Option<String>, index: usize, views: &mut V, misses: &mut Vec<String>) -> Result<bool, V::Error> {
        let area = window.area.intersect(&self.grid.borrow().rect());
        let same = stamp.as_ref().is_some_and(|stamp| {
            self.kept.borrow().get(&window.key).is_some_and(|kept| kept.stamp == *stamp && kept.cells.rect() == area)
        });
        if same && self.kept_use == KeptUse::PutBack {
            self.put_back(&window.key);
            return Ok(true);
        }
        self.background(window);
        let (strips, live) = {
            let grid = self.grid.borrow();
            (grid.strips.len(), grid.live.len())
        };
        views.draw(index)?;
        let grid = self.grid.borrow();
        let mut kept = self.kept.borrow_mut();
        let cells = stamp.filter(|_| grid.strips.len() == strips).and_then(|stamp| Some((stamp, grid.keep(area)?)));
        match cells {
            Some((stamp, cells)) => {
                let parts: Vec<_> = (live..grid.live.len()).filter_map(|i| grid.live_part(i)).collect();
                let now = KeptWindow { stamp, cells, parts };
                if same && let Some(before) = kept.get(&window.key) {
                    misses.extend(miss(&window.view, before, &now));
                }
                kept.insert(window.key.clone(), now);
            }
            None => {
                kept.remove(&window.key);
            }
        }
        Ok(false)
    }

    fn style(&self, group: &str) -> Style {
        self.highlights.borrow().get(group)
    }

    fn background(&self, window: &Window) {
        if let Some(group) = &window.background {
            let style = self.style(group);
            self.grid.borrow_mut().fill(window.area, window.area, Some(' '), style);
        }
    }

    fn edge(&self, window: &Window) {
        let glyphs = self.glyphs;
        let Rect { x, y, w, h } = window.area;
        match &window.edge {
            WindowEdge::None => {}
            WindowEdge::Rule => {
                let style = self.style("Rule");
                let column = Rect { x: x - 1, y, w: 1, h };
                self.grid.borrow_mut().fill(column, column, glyphs.rule.chars().next(), style);
            }
            WindowEdge::Box { border, title } => {
                let (normal, line) = (self.style("Normal"), self.style(border));
                let outer = Rect { x: x - 1, y: y - 1, w: w + 2, h: h + 2 };
                let mut grid = self.grid.borrow_mut();
                grid.fill(outer, outer, Some(' '), normal);
                grid.fill(outer, outer, None, NO_ATTRIBUTES);
                let across = glyphs.h.repeat(usize::try_from(w).unwrap_or(0));
                grid.text(outer, outer.x, outer.y, &format!("{}{across}{}", glyphs.tl, glyphs.tr), line);
                for row in y..y + h {
                    grid.text(outer, outer.x, row, &glyphs.v, line);
                    grid.text(outer, x + w, row, &glyphs.v, line);
                }
                grid.text(outer, outer.x, y + h, &format!("{}{across}{}", glyphs.bl, glyphs.br), line);
                if let Some(title) = title {
                    grid.text(outer, outer.x + 2, outer.y, &format!(" {title} "), self.style("Title"));
                }
            }
        }
    }

    /// Put the kept window `key` back: its live parts, each over what was
    /// under it and as it drew them, then what the window drew over them.
    fn put_back(&self, key: &str) {
        let kept = self.kept.borrow();
        let Some(window) = kept.get(key) else { return };
        let mut grid = self.grid.borrow_mut();
        for (under, drawn, kernel) in &window.parts {
            grid.put_kept(under.rect(), under);
            let begun = match kernel {
                Some(part) => grid.live_begin_kernel(under.rect(), part.clone()),
                None => grid.live_begin(under.rect()),
            };
            if let Some(index) = begun {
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
    let live: Vec<Rect> = before.parts.iter().chain(&now.parts).map(|(under, ..)| under.rect()).collect();
    let ((x, y), was, is) = before.cells.first_difference(&now.cells, &live)?;
    Some(format!(
        "paw.opt.check_stamps: the view {view} drew other cells with the same stamp: at column {x}, row {y}, `{}` and before `{}`",
        is.ch, was.ch
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: u16 = 10;

    /// Views that draw a text in the top row of their window, and can
    /// keep a surface for pixels there.
    struct Views<'g> {
        grid: &'g RefCell<Grid>,
        windows: Vec<Window>,
        text: &'static str,
        pixels: bool,
        late: Option<&'static str>,
        drew: Vec<usize>,
    }

    impl FrameViews for Views<'_> {
        type Error = ();

        fn draw(&mut self, index: usize) -> Result<(), ()> {
            self.drew.push(index);
            let area = self.windows[index].area;
            let mut grid = self.grid.borrow_mut();
            grid.text(area, area.x, area.y, self.text, Style::default());
            if self.pixels {
                grid.strip("pixels", area, (1, 1), true);
            }
            Ok(())
        }

        fn stamp(&mut self, _: usize) -> Result<Option<String>, ()> {
            Ok(self.late.map(str::to_string))
        }

        fn bar(&mut self, index: usize, _: Bar) {
            self.drew.push(index);
        }

        fn surface(&mut self, index: usize) -> Result<(), ()> {
            self.drew.push(index);
            Ok(())
        }
    }

    struct Screen {
        grid: RefCell<Grid>,
        highlights: RefCell<Highlights>,
        kept: KeptWindows,
        glyphs: FrameGlyphs,
    }

    fn window(edge: WindowEdge, content: Content) -> Window {
        Window { key: "w".into(), view: "v".into(), area: Rect { x: 1, y: 1, w: 6, h: 2 }, edge, background: None, content }
    }

    fn view(stamp: Option<&str>) -> Window {
        window(WindowEdge::None, Content::View(stamp.map_or(Stamp::None, |text| Stamp::Known(text.into()))))
    }

    impl Screen {
        fn new() -> Self {
            let glyph = |text: &str| text.to_string();
            Self {
                grid: RefCell::new(Grid::new(WIDTH, 4)),
                highlights: RefCell::default(),
                kept: KeptWindows::default(),
                glyphs: FrameGlyphs { rule: glyph("|"), tl: glyph("+"), tr: glyph("+"), bl: glyph("+"), br: glyph("+"), h: glyph("-"), v: glyph("|") },
            }
        }

        /// Clear the grid and compose `window`, whose view writes `text`.
        /// Gives the windows that drew and what the composition did.
        fn frame(&self, window: Window, kept_use: KeptUse, text: &'static str) -> (Vec<usize>, Composed) {
            self.frame_with(window, kept_use, text, false, None)
        }

        fn frame_with(&self, window: Window, kept_use: KeptUse, text: &'static str, pixels: bool, late: Option<&'static str>) -> (Vec<usize>, Composed) {
            self.grid.borrow_mut().clear();
            let frame = Frame { grid: &self.grid, highlights: &self.highlights, kept: &self.kept, glyphs: &self.glyphs, kept_use };
            let mut views = Views { grid: &self.grid, windows: vec![window], text, pixels, late, drew: Vec::new() };
            let windows = views.windows.clone();
            let composed = frame.compose(&windows, &mut views).expect("the views do not fail");
            (views.drew, composed)
        }

        /// The text of each row of the grid.
        fn rows(&self) -> Vec<String> {
            let grid = self.grid.borrow();
            grid.cells.chunks(usize::from(WIDTH)).map(|row| row.iter().map(|cell| cell.ch).collect::<String>().trim_end().to_string()).collect()
        }
    }

    #[test]
    fn a_window_with_the_same_stamp_gets_its_cells_back_and_its_view_does_not_draw() {
        let screen = Screen::new();
        assert_eq!(screen.frame(view(Some("a")), KeptUse::PutBack, "one").0, [0], "the first frame draws the window");
        let (drew, composed) = screen.frame(view(Some("a")), KeptUse::PutBack, "two");
        assert_eq!((drew.len(), composed.kept, screen.rows()[1].as_str()), (0, vec![true], " one"), "the same stamp");
        assert_eq!(screen.frame(view(Some("b")), KeptUse::PutBack, "two").0, [0], "another stamp draws again");
        assert_eq!(screen.rows()[1], " two", "the cells of the new stamp");
        assert_eq!(screen.frame(view(None), KeptUse::PutBack, "two").0, [0], "a window without a stamp draws in each frame");
    }

    #[test]
    fn a_window_that_drew_pixels_is_drawn_again_in_the_next_frame() {
        let screen = Screen::new();
        screen.frame_with(view(Some("a")), KeptUse::PutBack, "one", true, None);
        assert_eq!(screen.frame_with(view(Some("a")), KeptUse::PutBack, "one", true, None).0, [0], "the same stamp");
    }

    #[test]
    fn a_late_stamp_comes_from_the_views_and_keeps_the_window() {
        let screen = Screen::new();
        let late = || window(WindowEdge::None, Content::View(Stamp::Late));
        screen.frame_with(late(), KeptUse::PutBack, "one", false, Some("a"));
        assert_eq!(screen.frame_with(late(), KeptUse::PutBack, "two", false, Some("a")).0, Vec::<usize>::new(), "the same late stamp");
        assert_eq!(screen.frame_with(late(), KeptUse::PutBack, "two", false, Some("b")).0, [0], "another late stamp");
    }

    #[test]
    fn the_check_tells_a_window_that_drew_other_cells_with_the_same_stamp() {
        let screen = Screen::new();
        screen.frame(view(Some("a")), KeptUse::Check, "one");
        assert_eq!(screen.frame(view(Some("a")), KeptUse::Check, "one").1.misses, Vec::<String>::new(), "the same cells");
        let misses = screen.frame(view(Some("a")), KeptUse::Check, "two").1.misses;
        assert_eq!(misses.len(), 1, "other cells: {misses:?}");
        assert!(misses[0].contains("at column 1, row 1"), "the first cell that differs: {}", misses[0]);
    }

    #[test]
    fn the_kernel_draws_the_edge_of_a_window_and_the_text_of_a_small_one() {
        let cases = [
            (window(WindowEdge::Rule, Content::View(Stamp::None)), ["", "|one", "|", ""], vec![0]),
            (window(WindowEdge::Box { border: "Border".into(), title: None }, Content::View(Stamp::None)), ["+------+", "|one   |", "|      |", "+------+"], vec![0]),
            (window(WindowEdge::Box { border: "Border".into(), title: Some("K".into()) }, Content::View(Stamp::None)), ["+- K --+", "|one   |", "|      |", "+------+"], vec![0]),
            (window(WindowEdge::None, Content::Small("small".into())), ["", " small", "", ""], vec![]),
        ];
        for (window, rows, drew) in cases {
            let what = format!("{:?} {:?}", window.edge, window.content);
            let screen = Screen::new();
            assert_eq!(screen.frame(window, KeptUse::PutBack, "one").0, drew, "the views that drew: {what}");
            assert_eq!(screen.rows(), rows, "{what}");
        }
    }

    #[test]
    fn a_window_that_lua_gives_in_a_state_that_is_not_possible_is_refused() {
        let lua = |edge, border: Option<&str>, stamp: Option<&str>, late_stamp, small: Option<&str>| FrameWindow {
            title: None,
            key: "w".into(),
            view: "v".into(),
            window: None,
            x: 0,
            y: 0,
            w: 4,
            h: 2,
            edge,
            border: border.map(str::to_string),
            background: None,
            stamp: stamp.map(str::to_string),
            late_stamp,
            small: small.map(str::to_string),
            bar: None,
            surface: None,
            focused: false,
            overlay: false,
            mouse: Default::default(),
        };
        let cases = [
            (lua(Some(Edge::Rule), Some("Border"), None, false, None), WindowError::EdgeWithoutBox("v".into())),
            (FrameWindow { title: Some("K".into()), ..lua(None, None, None, false, None) }, WindowError::EdgeWithoutBox("v".into())),
            (lua(None, None, Some("a"), false, Some("small")), WindowError::SmallWithStamp("v".into())),
            (lua(None, None, None, true, Some("small")), WindowError::SmallWithStamp("v".into())),
            (lua(None, None, Some("a"), true, None), WindowError::TwoStamps("v".into())),
            (FrameWindow { bar: Some(Bar::Status), ..lua(None, None, Some("a"), false, None) }, WindowError::BarWithView("v".into())),
            (FrameWindow { surface: Some(1), ..lua(None, None, Some("a"), false, None) }, WindowError::SurfaceWithView("v".into())),
        ];
        for (window, error) in cases {
            assert_eq!(Window::try_from(window), Err(error.clone()), "{error}");
        }
    }
}
