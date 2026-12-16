//! The screen: a grid of styled character cells that Lua draws into and
//! frontends display. This is the whole contract between the UI code and
//! whatever is showing it.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

pub use paw_scene::cells::{BOLD, Cell, Color, DIM, ITALIC, REVERSE, Rect, STRIKE, Style, UNDERLINE, rgb, visible};
pub(crate) use paw_scene::cells::Run;
use paw_scene::color::Rgba;

use crate::colour_depth::{self, ColourDepth, Depth};

/// What a terminal can show besides cells, as its frontend found out when
/// it started (or a remote one said with `ui.attach`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// Images by the kitty graphics protocol.
    pub graphics: bool,
    /// The size of a cell in pixels; 0 when the terminal does not say.
    pub cell: (u16, u16),
    /// The pointer reported in pixels (mode 1016).
    pub pixel_mouse: bool,
    /// The terminal's own foreground and background colours, when it said.
    pub fg: Option<(u8, u8, u8)>,
    pub bg: Option<(u8, u8, u8)>,
    /// The 16 colours of the terminal, when it said all of them.
    pub palette: Option<[(u8, u8, u8); 16]>,
    /// Strips can be placed under the text (a negative z): in any terminal
    /// that shows images. Where a coloured background would hide them
    /// (Konsole), the terminal's frontend paints it into the picture.
    pub under: bool,
}

impl Caps {
    /// Whether a view can be shown in pixels on this terminal.
    pub fn pixels(&self) -> bool {
        self.graphics && self.cell.0 > 0 && self.cell.1 > 0
    }

    pub fn to_json(&self) -> serde_json::Value {
        let colour = |c: Option<(u8, u8, u8)>| c.map(|c| Rgba::from(c).to_string());
        serde_json::json!({
            "graphics": self.graphics, "cell": [self.cell.0, self.cell.1],
            "pixel_mouse": self.pixel_mouse, "fg": colour(self.fg), "bg": colour(self.bg),
            "palette": self.palette.map(|colours| colours.map(|c| Rgba::from(c).to_string())),
            "under": self.under,
        })
    }

    pub fn from_json(value: &serde_json::Value) -> Caps {
        let colour = |v: &serde_json::Value| match v.as_str().and_then(Color::parse) {
            Some(Color::Rgb(r, g, b)) => Some((r, g, b)),
            _ => None,
        };
        let size = |v: &serde_json::Value| v.as_u64().unwrap_or(0).min(1000) as u16;
        Caps {
            graphics: value["graphics"].as_bool().unwrap_or(false),
            cell: (size(&value["cell"][0]), size(&value["cell"][1])),
            pixel_mouse: value["pixel_mouse"].as_bool().unwrap_or(false),
            fg: colour(&value["fg"]),
            bg: colour(&value["bg"]),
            palette: value["palette"].as_array().and_then(|list| {
                let colours: Vec<(u8, u8, u8)> = list.iter().map_while(colour).collect();
                colours.try_into().ok()
            }),
            under: value["under"].as_bool().unwrap_or(false),
        }
    }
}

/// Cells a view shows pixels in (a strip, `buf:strip`, or `buf:surface`):
/// its drawing, the operations of `paw.canvas`, for the frontend to make
/// into pixels at `cell` pixels a cell, and which of its cells something
/// drawn after it covers (a menu, a floating view), where the pixels must
/// not show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    /// What the strip is: images and their placements are kept by it, so
    /// two strips of one view, or one view in two windows, are apart.
    pub key: String,
    pub rect: Rect,
    pub cell: (u16, u16),
    /// Placed under the text: its cells are drawn by the view as usual and
    /// show above the picture.
    pub under: bool,
    /// A flag for each cell, row by row.
    pub covered: Vec<bool>,
    pub ops: std::sync::Arc<Vec<paw_scene::paint::PaintOp>>,
    /// Still being drawn by its view ([`Grid::seal_strips`]): what is
    /// written in its cells now is the view's own, not something over it.
    pub open: bool,
    /// How many cells of the whole strip are left of and above what shows
    /// (`rect`), when part of it is off its window: a clip scrolled in.
    pub offset: (i32, i32),
    /// The whole strip's size in cells, when part of it is off its window;
    /// (0, 0) when all of it shows. Its drawing is of the whole, so that
    /// scrolling it moves pieces already made.
    pub whole: (i32, i32),
}

impl Strip {
    /// The whole strip's size in cells: what shows, and what is off its window.
    pub fn whole(&self) -> (i32, i32) {
        if self.whole == (0, 0) { (self.rect.w, self.rect.h) } else { self.whole }
    }

    pub fn is_covered(&self, col: u16, row: u16) -> bool {
        self.covered
            .get(row as usize * self.rect.w.max(0) as usize + col as usize)
            .copied()
            .unwrap_or(false)
    }

    /// Covered cells as runs along rows: `[col, row, cols]` each, from the
    /// strip's corner.
    pub fn covered_runs(&self) -> Vec<[u16; 3]> {
        let w = self.rect.w.max(0) as usize;
        let mut out = Vec::new();
        for (row, cells) in self.covered.chunks(w.max(1)).enumerate() {
            let mut col = 0;
            while col < cells.len() {
                if cells[col] {
                    let start = col;
                    while col < cells.len() && cells[col] {
                        col += 1;
                    }
                    out.push([start as u16, row as u16, (col - start) as u16]);
                } else {
                    col += 1;
                }
            }
        }
        out
    }
}

/// The cells of an area of a frame, kept to be put back on a later one when
/// what they were drawn from has not changed (`paw.api.grid_keep`).
pub struct KeptCells {
    rect: Rect,
    /// Row by row.
    cells: Vec<Cell>,
}

impl KeptCells {
    /// Where the cells were kept from.
    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// The first cell, row by row, where `self` and `other` differ, out of
    /// the rectangles `skip`: its column and row on the screen, and the
    /// cell of each. None when they are the same there, or when they are
    /// kept from two rectangles.
    pub fn first_difference(&self, other: &KeptCells, skip: &[Rect]) -> Option<((i32, i32), Cell, Cell)> {
        if self.rect != other.rect {
            return None;
        }
        let width = self.rect.w.max(1);
        self.cells.iter().zip(&other.cells).zip(0..).find_map(|((mine, theirs), i): ((&Cell, &Cell), i32)| {
            let (x, y) = (self.rect.x + i % width, self.rect.y + i / width);
            (mine != theirs && !skip.iter().any(|r| r.contains(x, y))).then_some(((x, y), *mine, *theirs))
        })
    }
}

/// A part of the screen that moves on its own while the song plays (the
/// playhead, a meter, the status line), drawn again by itself between whole
/// frames ([`Grid::live_restore`]). It keeps what its cells held before it
/// was drawn, what it drew, and what was drawn over it after, which stays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub rect: Rect,
    /// The cells before it was drawn, row by row.
    under: Vec<Cell>,
    /// The cells as it drew them.
    drawn: Vec<Cell>,
    /// The cells that something not live drew over it after (a menu, a
    /// float): their index in the grid and what they show.
    over: Vec<(usize, Cell)>,
    /// Kept as it was ([`Grid::live_keep`]): what is over it is known.
    kept: bool,
    /// The smallest rectangle that holds each cell that the part wrote,
    /// inside `rect`, or an empty one. Out of it, `drawn` is `under`.
    wrote: Rect,
    /// `under` and `drawn` came from the part at the same place in the frame
    /// before ([`Grid::live_begin`]): only the cells of its `wrote` and of
    /// this part's `wrote` can differ from what it drew.
    carried: bool,
    /// What the kernel draws in this part, or none for a part that Lua
    /// draws.
    pub(crate) kernel: Option<KernelPart>,
}

/// A live part that the kernel draws itself.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum KernelPart {
    /// A row along the bottom (`crate::bars`).
    Bar(crate::bars::Bar),
    /// What moves over a window that the painter drew
    /// (`crate::painter::overlay`).
    Overlay(std::sync::Arc<crate::painter::LiveOverlay>),
}

/// The rows of a grid that a frame wrote since a frontend took the frame
/// ([`Grid::clear_written`]). Two grids are equal whatever rows they mark:
/// the marks are not part of what a grid shows.
#[derive(Clone, Default)]
struct Rows(Vec<bool>);

impl PartialEq for Rows {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Rows {
    fn all(height: u16) -> Self {
        Self(vec![true; height as usize])
    }

    fn mark(&mut self, y: i32) {
        if let Some(row) = usize::try_from(y).ok().and_then(|y| self.0.get_mut(y)) {
            *row = true;
        }
    }

    /// Whether a row of `y..y + height` is marked.
    fn any(&self, y: i32, height: i32) -> bool {
        let start = usize::try_from(y.max(0)).unwrap_or_default().min(self.0.len());
        let end = usize::try_from(y.saturating_add(height).max(0)).unwrap_or_default().min(self.0.len());
        self.0[start..end].iter().any(|row| *row)
    }

    fn mark_span(&mut self, y: i32, height: i32) {
        let start = usize::try_from(y.max(0)).unwrap_or_default().min(self.0.len());
        let end = usize::try_from(y.saturating_add(height).max(0)).unwrap_or_default().min(self.0.len());
        if start < end {
            self.0[start..end].fill(true);
        }
    }
}

/// The color that the text of a cell takes where it has the color of its
/// background, by the index of that color: where colors are few, a group
/// that sets only its text color can land on the background of another
/// group ([`crate::colour_depth::ColourDepth::twin`]). A frontend gives
/// each cell this form as it shows it, so a frame does no pass over its
/// cells. Empty where each color shows. Two grids are equal whatever twins
/// they keep: the cells are the same.
#[derive(Clone, Debug, Default)]
pub struct Twins(Option<Arc<[Option<u8>; 256]>>);

impl PartialEq for Twins {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Twins {
    /// The twin of each index, none for an index that the depth does not
    /// show.
    pub fn new(table: [Option<u8>; 256]) -> Self {
        Self(Some(Arc::new(table)))
    }

    /// `cell` as a terminal shows it: text on its own color takes the
    /// twin of that color.
    pub fn shown(&self, cell: Cell) -> Cell {
        let Some(table) = &self.0 else { return cell };
        match (cell.fg, cell.bg) {
            (Color::Indexed(fg), Color::Indexed(bg)) if fg == bg && !matches!(cell.ch, ' ' | '\0') => {
                table[usize::from(fg)].map_or(cell, |other| Cell { fg: Color::Indexed(other), ..cell })
            }
            _ => cell,
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Grid {
    pub width: u16,
    pub height: u16,
    /// The cells, row by row. A write to this field marks no row in
    /// [`Grid::written_rows`]. A frontend then misses it, unless no
    /// [`Grid::clear_written`] was called since the grid was made.
    pub cells: Vec<Cell>,
    /// The terminal keeps the pointer for its own selection instead of
    /// reporting it (`paw.opt.mouse` off); set by the runtime as it draws.
    pub mouse_off: bool,
    pub strips: Vec<Strip>,
    /// The rows that were written since the last [`Grid::clear_written`].
    written: Rows,
    /// The area of the live part that is drawn now. Its rows are marked
    /// when it ends, and only when its cells changed.
    drawing: Option<Rect>,
    /// The live parts of the frame, in the order they were drawn.
    pub live: Vec<Live>,
    /// While the live parts are drawn again: the ones of the frame before,
    /// whose cells drawn over them go back over the new ones.
    live_before: Vec<Live>,
    /// A live part drawn again drew other cells than before.
    live_changed: bool,
    /// The buffers of live parts done with, to fill again.
    spare: Spare,
    /// The rows that something not live wrote since [`Grid::live_restore`]:
    /// a live part over them keeps their cells afresh.
    touched: Rows,
    /// What the live parts did with their cells since [`Grid::live_restore`].
    live_work: LiveWork,
    /// The number of the whole frame drawn in the grid last.
    pub whole: WholeFrame,
    /// The form that a terminal gives text on its own color.
    pub twins: Twins,
}

/// The number of a whole frame (`Screen::whole_frames`), which tells what
/// the cells of a grid were drawn from: a frame that keeps cells of the
/// frame before checks that they are of the frame it kept facts of. Two
/// grids are equal whatever number they keep.
#[derive(Clone, Copy, Debug, Default)]
pub struct WholeFrame(pub u64);

impl PartialEq for WholeFrame {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The cells that the live parts of a frame copied and compared: the cost
/// of a frame that draws only its live parts. Two grids are equal whatever
/// they count.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LiveWork {
    pub copied: usize,
    pub compared: usize,
}

impl PartialEq for LiveWork {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// How many cells `rect` holds.
fn cell_count(rect: Rect) -> usize {
    (rect.w.max(0) * rect.h.max(0)) as usize
}

/// The smallest rectangle that holds `a` and `b`. An empty rectangle holds
/// nothing.
fn span(a: Rect, b: Rect) -> Rect {
    let empty = |r: Rect| r.w <= 0 || r.h <= 0;
    match (empty(a), empty(b)) {
        (true, _) => b,
        (_, true) => a,
        _ => {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            let (right, bottom) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
            Rect { x, y, w: right - x, h: bottom - y }
        }
    }
}

/// Buffers of live parts done with, to use again: a frame that draws only
/// its live parts allocates none. They are not part of what a grid shows:
/// two grids are equal whatever they keep here, and a copy keeps none.
#[derive(Default)]
struct Spare {
    cells: Vec<Vec<Cell>>,
    over: Vec<Vec<(usize, Cell)>>,
}

impl Spare {
    fn take_cells(&mut self) -> Vec<Cell> {
        self.cells.pop().unwrap_or_default()
    }

    /// Keep the buffers of `parts` that hold memory. A part kept by
    /// [`Grid::live_keep`] leaves empty buffers behind. Those must not go on
    /// the stack: a frame takes as many buffers as it draws parts, so empty
    /// ones on top would bury the full ones below them, for good.
    fn give(&mut self, parts: &mut Vec<Live>) {
        for part in parts.drain(..) {
            self.cells.extend([part.under, part.drawn].into_iter().filter(|cells| cells.capacity() > 0));
            if part.over.capacity() > 0 {
                self.over.push(part.over);
            }
        }
    }

    /// Free what the next frame of `parts` live parts cannot take: two
    /// buffers of cells and one of cells drawn over for each part.
    fn trim(&mut self, parts: usize) {
        self.cells.truncate(2 * parts);
        self.over.truncate(parts);
    }
}

impl Clone for Spare {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Spare {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Grid {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::default(); width as usize * height as usize],
            mouse_off: false,
            strips: Vec::new(),
            written: Rows::all(height),
            drawing: None,
            live: Vec::new(),
            live_before: Vec::new(),
            live_changed: false,
            spare: Spare::default(),
            touched: Rows::all(height),
            live_work: LiveWork::default(),
            whole: WholeFrame::default(),
            twins: Twins::default(),
        }
    }

    /// The rows that a frame wrote since the last [`Grid::clear_written`],
    /// one flag for each row. A new grid marks each row. Only a grid made
    /// with `Grid::default` has no flags: a reader takes all its rows as
    /// written then. A cell outside these rows is as it was when the
    /// frontend took the frame.
    pub fn written_rows(&self) -> &[bool] {
        &self.written.0
    }

    /// A frontend took the frame: no row is written since.
    pub fn clear_written(&mut self) {
        self.written.0.fill(false);
    }

    /// Copy the cells of the rows that `rows` marks into `into`, which has
    /// the size of this grid.
    fn copy_rows(&self, rows: &[bool], into: &mut Grid) {
        debug_assert_eq!(self.cells.len(), into.cells.len());
        let width = (self.width as usize).max(1);
        let pairs = self.cells.chunks(width).zip(into.cells.chunks_mut(width));
        for ((from, to), _) in pairs.zip(rows).filter(|(_, written)| **written) {
            to.copy_from_slice(from);
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        *self = Self::new(width, height);
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::default());
        self.written = Rows::all(self.height);
        self.drawing = None;
        self.strips.clear();
        self.live.clear();
        self.live_before.clear();
    }

    /// Keep what the screen shows in `into` (what a frontend was shown
    /// last): the cells, the strips and the pointer, not the live parts,
    /// and in the memory it has when it is as big.
    pub fn copy_shown(&self, into: &mut Option<Grid>) {
        match into {
            Some(shown) if shown.cells.len() == self.cells.len() => {
                shown.width = self.width;
                shown.height = self.height;
                shown.cells.copy_from_slice(&self.cells);
                shown.mouse_off = self.mouse_off;
                shown.strips.clone_from(&self.strips);
                shown.twins.clone_from(&self.twins);
            }
            _ => {
                *into = Some(Grid {
                    width: self.width,
                    height: self.height,
                    cells: self.cells.clone(),
                    mouse_off: self.mouse_off,
                    strips: self.strips.clone(),
                    twins: self.twins.clone(),
                    ..Grid::default()
                });
            }
        }
    }

    /// [`Grid::copy_shown`], but only the rows that `rows` marks when `into`
    /// has the size of this grid and `rows` has a flag for each row, else
    /// the whole grid. Returns whether only those rows were copied.
    pub fn copy_shown_rows(&self, rows: &[bool], into: &mut Option<Grid>) -> bool {
        match into {
            Some(shown) if (shown.width, shown.height) == (self.width, self.height) && rows.len() == self.height as usize => {
                self.copy_rows(rows, shown);
                shown.mouse_off = self.mouse_off;
                shown.strips.clone_from(&self.strips);
                shown.twins.clone_from(&self.twins);
                true
            }
            _ => {
                self.copy_shown(into);
                false
            }
        }
    }

    /// The cells of `rect`, which is inside the grid, row by row.
    fn cells_of(&self, rect: Rect) -> Vec<Cell> {
        let mut out = Vec::new();
        self.cells_into(rect, &mut out);
        out
    }

    /// [`Grid::cells_of`] into `out`, in the memory it has.
    fn cells_into(&self, rect: Rect, out: &mut Vec<Cell>) {
        out.clear();
        out.reserve((rect.w * rect.h).max(0) as usize);
        let width = self.width as usize;
        for y in rect.y..rect.y + rect.h {
            let at = y as usize * width + rect.x as usize;
            out.extend_from_slice(&self.cells[at..at + rect.w as usize]);
        }
    }

    /// The cells of `area` as they are now, to put back on a later frame
    /// ([`Grid::put_kept`]): nothing when it is off the screen.
    pub fn keep(&self, area: Rect) -> Option<KeptCells> {
        let rect = area.intersect(&self.rect());
        (rect.w > 0 && rect.h > 0).then(|| KeptCells { rect, cells: self.cells_of(rect) })
    }

    /// Put kept cells back where they were kept, if `area` is where they
    /// were kept from: true when it is.
    pub fn put_kept(&mut self, area: Rect, kept: &KeptCells) -> bool {
        let rect = area.intersect(&self.rect());
        if rect != kept.rect {
            return false;
        }
        let (width, w) = (self.width as usize, rect.w as usize);
        for (row, cells) in kept.cells.chunks(w).enumerate() {
            let at = (rect.y as usize + row) * width + rect.x as usize;
            self.cells[at..at + w].copy_from_slice(cells);
        }
        self.note_write(rect);
        true
    }

    /// The cells of `w` columns and `h` lines from `(x, y)` as they are
    /// now, blank off the grid.
    pub(crate) fn cells_at(&self, x: i32, y: i32, w: u16, h: u16) -> paw_scene::cells::Cells {
        let mut out = paw_scene::cells::Cells::new(w, h);
        let area = Rect { x, y, w: i32::from(w), h: i32::from(h) }.intersect(&self.rect());
        for row in area.y..area.y + area.h {
            for col in area.x..area.x + area.w {
                out.cells[((row - y) * i32::from(w) + col - x) as usize] = self.cells[(row * i32::from(self.width) + col) as usize];
            }
        }
        out
    }

    /// Put `cells` with their first cell at `(x, y)`, only inside `clip`.
    pub(crate) fn put_cells(&mut self, cells: &paw_scene::cells::Cells, x: i32, y: i32, clip: Rect) {
        let placed = Rect { x, y, ..cells.rect() };
        let area = placed.intersect(&clip).intersect(&self.rect());
        for row in area.y..area.y + area.h {
            let (Ok(at), Ok(source), Ok(w)) = (
                usize::try_from(row * i32::from(self.width) + area.x),
                usize::try_from((row - y) * i32::from(cells.width) + area.x - x),
                usize::try_from(area.w),
            ) else {
                continue;
            };
            self.cells[at..at + w].copy_from_slice(&cells.cells[source..source + w]);
        }
        self.note_write(area);
    }

    /// The live part `index` of this frame as two kept areas: the cells
    /// under it before it was drawn, and the cells that it drew. A window
    /// that the kernel keeps puts its live parts back from them
    /// (`crate::compose`).
    pub(crate) fn live_part(&self, index: usize) -> Option<(KeptCells, KeptCells, Option<KernelPart>)> {
        let part = self.live.get(index)?;
        let kept = |cells: &[Cell]| KeptCells { rect: part.rect, cells: cells.to_vec() };
        Some((kept(&part.under), kept(&part.drawn), part.kernel.clone()))
    }

    /// A live part is about to be drawn over `area`: keep what is under it.
    /// Returns its number for [`Grid::live_end`], or nothing when it is off
    /// the screen.
    pub fn live_begin(&mut self, area: Rect) -> Option<usize> {
        let rect = area.intersect(&self.rect());
        if rect.w <= 0 || rect.h <= 0 {
            return None;
        }
        let index = self.live.len();
        let over = self.spare.over.pop().unwrap_or_default();
        let part = match self.carry(index, rect) {
            Some((under, drawn)) => Live { rect, under, drawn, over, kept: false, wrote: Rect::default(), carried: true, kernel: None },
            None => {
                let mut under = self.spare.take_cells();
                self.cells_into(rect, &mut under);
                self.live_work.copied += under.len();
                Live { rect, under, drawn: self.spare.take_cells(), over, kept: false, wrote: Rect::default(), carried: false, kernel: None }
            }
        };
        self.live.push(part);
        self.drawing = Some(rect);
        Some(index)
    }

    /// The cells under the part `index` of the frame before and the cells
    /// that it drew, taken from it for the part `index` of this frame over
    /// `rect`: nothing is copied. None when the cells under `rect` can
    /// differ from what that part kept: it had another rectangle, something
    /// not live wrote its rows since [`Grid::live_restore`], or a part
    /// before it, in this frame or in the frame before, overlaps it.
    fn carry(&mut self, index: usize, rect: Rect) -> Option<(Vec<Cell>, Vec<Cell>)> {
        let before = self.live_before.get(index)?;
        let size = cell_count(rect);
        let overlaps = |other: &Live| {
            let overlap = other.rect.intersect(&rect);
            overlap.w > 0 && overlap.h > 0
        };
        let unchanged = before.rect == rect && before.under.len() == size && before.drawn.len() == size;
        if !unchanged || self.touched.any(rect.y, rect.h) || self.under_may_have_changed(rect) || self.live_before[..index].iter().any(overlaps) {
            return None;
        }
        let before = &mut self.live_before[index];
        Some((std::mem::take(&mut before.under), std::mem::take(&mut before.drawn)))
    }

    /// [`Grid::live_begin`] for a part that the kernel draws itself.
    pub(crate) fn live_begin_kernel(&mut self, area: Rect, part: KernelPart) -> Option<usize> {
        let index = self.live_begin(area)?;
        self.live[index].kernel = Some(part);
        Some(index)
    }

    /// Whether the kernel draws each live part of the frame itself: a live
    /// frame then calls no Lua.
    pub(crate) fn live_all_kernel(&self) -> bool {
        self.live.iter().all(|part| part.kernel.is_some())
    }

    /// What the kernel draws in the live parts of the frame drawn last.
    pub(crate) fn live_kernel_parts(&self) -> impl Iterator<Item = &KernelPart> {
        self.live.iter().filter_map(|part| part.kernel.as_ref())
    }

    /// What the kernel draws in the live part `index` of the frame before,
    /// and its area, while the live parts are drawn again.
    pub(crate) fn live_kernel_before(&self, index: usize) -> Option<(KernelPart, Rect)> {
        let part = self.live_before.get(index)?;
        Some((part.kernel.clone()?, part.rect))
    }

    /// What the kernel draws in each live part of the frame before, and
    /// their areas, while the live parts are drawn again: all of them, when
    /// the kernel draws each.
    pub(crate) fn live_kernel_parts_before(&self) -> Option<Vec<(KernelPart, Rect)>> {
        self.live_before.iter().map(|part| Some((part.kernel.clone()?, part.rect))).collect()
    }

    /// The live part `index` is drawn. When it is drawn again by itself, what
    /// the frame before drew over it goes back on top.
    pub fn live_end(&mut self, index: usize) {
        let Some(part) = self.live.get_mut(index) else { return };
        let (rect, wrote, carried) = (part.rect, part.wrote, part.carried);
        let mut drawn = std::mem::take(&mut part.drawn);
        self.drawing = None;
        if carried {
            let wrote_before = self.live_before[index].wrote;
            self.refresh_drawn(rect, wrote_before, &mut drawn);
            self.refresh_drawn(rect, wrote, &mut drawn);
        } else {
            self.cells_into(rect, &mut drawn);
            self.live_work.copied += drawn.len();
            self.compare_drawn(index, rect, &drawn);
        }
        if let Some(before) = self.live_before.get(index).filter(|before| before.rect == rect) {
            for &(at, cell) in &before.over {
                self.cells[at] = cell;
            }
        }
        self.live[index].drawn = drawn;
    }

    /// Copy the cells of `area`, inside the live part over `rect`, into
    /// `drawn`, and mark each row where they differ from what `drawn` held.
    fn refresh_drawn(&mut self, rect: Rect, area: Rect, drawn: &mut [Cell]) {
        let (width, w) = (self.width as usize, area.w.max(0) as usize);
        for y in area.y..area.y + area.h {
            let at = y as usize * width + area.x as usize;
            let from = ((y - rect.y) * rect.w + area.x - rect.x) as usize;
            let (now, was) = (&self.cells[at..at + w], &mut drawn[from..from + w]);
            self.live_work.compared += w;
            if now != was {
                was.copy_from_slice(now);
                self.live_changed = true;
                self.written.mark(y);
            }
        }
    }

    /// Mark each row where `drawn`, the cells that the live part `index`
    /// drew over `rect`, differ from what the part at its place in the frame
    /// before drew, or each row of `rect` when that part had another
    /// rectangle.
    fn compare_drawn(&mut self, index: usize, rect: Rect, drawn: &[Cell]) {
        let Some(before) = self.live_before.get(index).filter(|before| before.rect == rect) else {
            self.live_changed = true;
            self.written.mark_span(rect.y, rect.h);
            return;
        };
        let width = rect.w as usize;
        self.live_work.compared += drawn.len();
        for (row, (now, was)) in drawn.chunks(width).zip(before.drawn.chunks(width)).enumerate() {
            if now != was {
                self.live_changed = true;
                self.written.mark(rect.y + row as i32);
            }
        }
    }

    /// The live part `index` of the frame drawn last did not change: put
    /// its cells back as it drew them, with what was drawn over it, and do
    /// not draw it again. It takes the place of a [`Grid::live_begin`] and
    /// [`Grid::live_end`] pair. Returns its number, or nothing when the
    /// part must be drawn: there is no such part, or a part before it
    /// changed what is under it.
    pub fn live_keep(&mut self, index: usize) -> Option<usize> {
        let before = self.live_before.get(index)?;
        let rect = before.rect;
        if rect != rect.intersect(&self.rect()) || before.drawn.is_empty() {
            return None;
        }
        if self.under_may_have_changed(rect) && !self.cells_are(rect, &before.under) {
            return None;
        }
        let before = &mut self.live_before[index];
        // Only live parts are drawn between whole frames, so what is not
        // live over this part is what was over it before.
        let part = Live {
            rect,
            under: std::mem::take(&mut before.under),
            drawn: std::mem::take(&mut before.drawn),
            over: std::mem::take(&mut before.over),
            kept: true,
            wrote: before.wrote,
            carried: false,
            kernel: std::mem::take(&mut before.kernel),
        };
        self.live_work.copied += part.drawn.len();
        let (width, w) = (self.width as usize, rect.w as usize);
        for (row, cells) in part.drawn.chunks(w).enumerate() {
            let at = (rect.y as usize + row) * width + rect.x as usize;
            self.cells[at..at + w].copy_from_slice(cells);
        }
        for &(at, cell) in &part.over {
            self.cells[at] = cell;
        }
        self.live.push(part);
        Some(self.live.len() - 1)
    }

    /// Whether a part drawn before in this frame can have changed the cells
    /// of `rect`. [`Grid::live_restore`] put back what was under each part,
    /// and only live parts draw until the frame is sealed, so cells that no
    /// earlier part overlaps are still what was under the part.
    fn under_may_have_changed(&self, rect: Rect) -> bool {
        self.live.iter().any(|earlier| {
            let overlap = earlier.rect.intersect(&rect);
            overlap.w > 0 && overlap.h > 0
        })
    }

    /// Whether the cells of `rect`, which is inside the grid, are `cells`.
    fn cells_are(&self, rect: Rect, cells: &[Cell]) -> bool {
        let (width, w) = (self.width as usize, rect.w as usize);
        cells.len() == w * rect.h.max(0) as usize
            && cells.chunks(w.max(1)).enumerate().all(|(row, want)| {
                let at = (rect.y as usize + row) * width + rect.x as usize;
                self.cells[at..at + w] == *want
            })
    }

    /// Whether the live parts of this frame are the same rectangles, in the
    /// same order, as in the frame before. Only live parts draw between whole
    /// frames, and [`Grid::live_end`] puts back what was over each part, so
    /// then the same cells are over each part as before.
    fn live_layout_kept(&self) -> bool {
        self.live.len() == self.live_before.len()
            && self.live.iter().zip(&self.live_before).all(|(now, before)| now.rect == before.rect)
    }

    /// The frame is done: find, for each live part, the cells that
    /// something not live drew over it after it. A cell of a later live
    /// part is that part's own.
    pub fn live_seal(&mut self) {
        let width = self.width as usize;
        let same_layout = self.live_layout_kept();
        for index in 0..self.live.len() {
            if std::mem::take(&mut self.live[index].kept) {
                continue;
            }
            if same_layout {
                std::mem::swap(&mut self.live[index].over, &mut self.live_before[index].over);
                continue;
            }
            let rect = self.live[index].rect;
            let mut over = std::mem::take(&mut self.live[index].over);
            over.clear();
            for (i, drawn) in self.live[index].drawn.iter().enumerate() {
                let (x, y) = (rect.x + (i as i32 % rect.w), rect.y + (i as i32 / rect.w));
                let at = y as usize * width + x as usize;
                if self.cells[at] != *drawn && !self.live[index + 1..].iter().any(|l| l.rect.contains(x, y)) {
                    over.push((at, self.cells[at]));
                }
            }
            self.live[index].over = over;
        }
        if self.live.len() != self.live_before.len() {
            self.live_changed = true;
        }
        self.spare.give(&mut self.live_before);
        self.spare.trim(self.live.len());
    }

    /// Take the live parts off the frame, the last drawn first, to draw
    /// them again ([`Grid::live_begin`] in the same order). Returns how
    /// many there were. Each part puts back only the cells that it wrote
    /// and the cells drawn over it: its other cells are what was under it.
    pub fn live_restore(&mut self) -> usize {
        // The parts of the frame before become the ones before; the list
        // they leave, emptied, takes the new ones.
        self.spare.give(&mut self.live_before);
        std::mem::swap(&mut self.live, &mut self.live_before);
        self.live_work = LiveWork::default();
        let width = self.width as usize;
        for part in self.live_before.iter().rev() {
            let (r, wrote) = (part.rect, part.wrote);
            let w = wrote.w.max(0) as usize;
            for y in wrote.y..wrote.y + wrote.h {
                let at = y as usize * width + wrote.x as usize;
                let from = ((y - r.y) * r.w + wrote.x - r.x) as usize;
                self.cells[at..at + w].copy_from_slice(&part.under[from..from + w]);
                self.live_work.copied += w;
            }
            for &(at, _) in &part.over {
                let (x, y) = ((at % width) as i32, (at / width) as i32);
                self.cells[at] = part.under[((y - r.y) * r.w + x - r.x) as usize];
            }
        }
        self.touched.0.fill(false);
        let count = self.live_before.len();
        self.live_changed = false;
        count
    }

    /// The cells that the live parts copied and compared since
    /// [`Grid::live_restore`].
    #[cfg(test)]
    pub(crate) fn live_work(&self) -> LiveWork {
        self.live_work
    }

    /// Whether the live parts drawn again since [`Grid::live_restore`]
    /// changed a cell. The cells of the frame are all as before when not.
    pub fn live_changed(&self) -> bool {
        self.live_changed
    }

    /// No live part changed since the frame drawn last: the frame stays as
    /// it is, with its live parts, and there is nothing to send.
    pub fn live_still(&mut self) {
        self.live_changed = false;
    }

    /// Keep a rectangle of cells for pixels, under the name `key`. Over
    /// the text (`under` false) its cells are made blank, in the terminal's
    /// own colours, so that nothing in them breaks the image; under the
    /// text they are left to the view, which goes on drawing them until it
    /// is done ([`Grid::seal_strips`]). Returns the index of the strip, or
    /// nothing when the rectangle is off the screen.
    pub fn strip(&mut self, key: &str, area: Rect, cell: (u16, u16), under: bool) -> Option<usize> {
        let area = area.intersect(&self.rect());
        if area.w <= 0 || area.h <= 0 {
            return None;
        }
        if !under {
            // Covered by one shown later, a strip already there shows less.
            self.fill(area, area, Some(' '), Style { fg: Some(Color::Default), bg: Some(Color::Default), on: 0, off: 0xff });
        }
        self.strips.push(Strip {
            key: key.to_string(),
            rect: area,
            cell,
            under,
            covered: vec![false; (area.w * area.h) as usize],
            ops: Default::default(),
            open: under,
            offset: (0, 0),
            whole: (0, 0),
        });
        Some(self.strips.len() - 1)
    }

    /// [`Grid::strip`] for the part of `whole` inside `clip` that is on
    /// the screen, keeping where that part is in the whole.
    pub fn strip_part(&mut self, key: &str, whole: Rect, clip: Rect, cell: (u16, u16), under: bool) -> Option<usize> {
        let index = self.strip(key, whole.intersect(&clip), cell, under)?;
        let s = &mut self.strips[index];
        s.offset = (s.rect.x - whole.x, s.rect.y - whole.y);
        if (s.rect.w, s.rect.h) != (whole.w, whole.h) {
            s.whole = (whole.w, whole.h);
        }
        Some(index)
    }

    /// The view that kept the open strips is done: what is written over
    /// them from now on (a menu, a floating view) covers them.
    pub fn seal_strips(&mut self) {
        for strip in &mut self.strips {
            strip.open = false;
        }
    }

    pub fn rect(&self) -> Rect {
        Rect {
            x: 0,
            y: 0,
            w: self.width as i32,
            h: self.height as i32,
        }
    }

    /// Note a write of the cells of `area`. The live part that is drawn now
    /// adds the cells of `area` inside its rectangle to the cells that it
    /// wrote. Mark the rows of `area` as written and as touched, except when
    /// they are inside the rows of that part: [`Grid::live_end`] marks its
    /// rows that changed. A live part draws through a buffer that clips to
    /// its rectangle, so a write outside the rows of the part is one that
    /// the part does not own, and it is marked.
    fn note_write(&mut self, area: Rect) {
        if let Some(rect) = self.drawing
            && let Some(part) = self.live.last_mut()
        {
            part.wrote = span(part.wrote, area.intersect(&rect));
            if area.y >= rect.y && area.y + area.h <= rect.y + rect.h {
                return;
            }
        }
        self.written.mark_span(area.y, area.h);
        self.touched.mark_span(area.y, area.h);
    }

    /// Draw text starting at `(x, y)`, keeping inside `clip`. Returns how many
    /// columns the text takes, whether or not all of it was visible.
    pub fn text(&mut self, clip: Rect, x: i32, y: i32, text: &str, style: Style) -> i32 {
        let strips = &mut self.strips;
        let columns = paw_scene::cells::write_text(&mut self.cells, self.width, clip, x, y, text, style, |x, y| cover(strips, x, y));
        self.note_write(Rect { x, y, w: columns, h: 1 }.intersect(&clip));
        columns
    }

    /// Restyle an area and, when `ch` is given, overwrite its characters.
    pub fn fill(&mut self, clip: Rect, area: Rect, ch: Option<char>, style: Style) {
        self.note_write(area.intersect(&clip));
        let strips = &mut self.strips;
        paw_scene::cells::write_fill(&mut self.cells, self.width, clip, area, ch, style, |x, y| cover(strips, x, y))
    }

    /// The grid as rows of runs of one style each, with the terminal's own
    /// colours given as `fg` and `bg`.
    pub fn runs(&self, fg: (u8, u8, u8), bg: (u8, u8, u8)) -> Vec<Vec<Run>> {
        paw_scene::cells::runs(&self.cells, self.width, fg, bg)
    }
}

/// Mark the cell at `(x, y)` covered in any strip it is in.
fn cover(strips: &mut [Strip], x: i32, y: i32) {
    for strip in strips {
        let r = strip.rect;
        if !strip.open && r.contains(x, y) {
            strip.covered[((y - r.y) * r.w + (x - r.x)) as usize] = true;
        }
    }
}

/// Named styles, so that views say what something is and themes say how it looks.
#[derive(Default)]
pub(crate) struct Highlights {
    groups: HashMap<String, Highlight>,
    /// Groups as they were defined in 24-bit colour, where the terminal is
    /// shown a nearer form of them: what a window draws.
    full: HashMap<String, Highlight>,
    /// Read the 24-bit forms while set: while a view is drawn for a window.
    pub full_colour: bool,
    /// The form of each group where colors are few (`paw.ui.hl` `cue`).
    cues: HashMap<String, Style>,
    /// How many colors the terminal shows: the terminal's form of a group
    /// has the colors of this depth.
    depth: ColourDepth,
    /// The number of each group that a view drew with (`id`), so that a
    /// frame passes numbers and not names.
    ids: HashMap<String, StyleId>,
    /// The style of each number, links followed: for the terminal, then in
    /// 24-bit colour. Made again when a group changes.
    resolved: [Vec<Style>; 2],
    /// The name of each number, to make `resolved` again.
    names: Vec<String>,
    /// A number that each change of a group makes larger: a cache of
    /// cells drawn from the groups keeps it, and draws again when it
    /// changed.
    revision: u64,
    /// The style of each group that [`Highlights::get`] made since the
    /// groups last changed: for the terminal, then in 24-bit colour. A
    /// frame reads the same groups again and again, and the terminal's
    /// form of a color costs a search.
    made: [RefCell<HashMap<String, Style>>; 2],
    /// How many styles [`Highlights::get`] made from the groups, and did
    /// not find in `made`.
    made_count: std::cell::Cell<u64>,
}

/// The number of a highlight group (`Highlights::id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StyleId(pub u32);

pub(crate) enum Highlight {
    Style(Style),
    /// Use whatever another group is set to.
    Link(String),
}

impl Highlights {
    pub(crate) fn set(&mut self, name: &str, highlight: Highlight) {
        self.set_with_cue(name, highlight, None);
    }

    /// Set a group and its form where colors are few (`cue`).
    pub(crate) fn set_with_cue(&mut self, name: &str, highlight: Highlight, cue: Option<Style>) {
        self.groups.insert(name.to_string(), highlight);
        self.full.remove(name);
        match cue {
            Some(cue) => self.cues.insert(name.to_string(), cue),
            None => self.cues.remove(name),
        };
        self.changed();
    }

    /// Show the terminal the groups with the colors of `depth`, on a
    /// terminal whose 16 colors are `sixteen` when it said them, and that
    /// shows a bright background when `bright_backgrounds`.
    pub(crate) fn set_depth(&mut self, depth: Depth, sixteen: Option<[colour_depth::Rgb; 16]>, bright_backgrounds: bool) {
        self.depth.set(depth, sixteen);
        self.depth.set_bright_backgrounds(bright_backgrounds);
        self.changed();
    }

    /// The depth that the terminal's forms of the groups have.
    pub(crate) fn depth(&self) -> &ColourDepth {
        &self.depth
    }

    /// Give each member of each of `sets` a color of the 256 that no other
    /// member of its set has (`ColourDepth::keep_apart`).
    pub(crate) fn keep_apart(&mut self, sets: &[Vec<colour_depth::Rgb>]) {
        self.depth.keep_apart(sets);
        self.changed();
    }

    /// Set a group's 24-bit form beside the one the terminal is shown.
    pub(crate) fn set_full(&mut self, name: &str, highlight: Highlight) {
        self.full.insert(name.to_string(), highlight);
        self.changed();
    }

    /// The number of the group `name`, the same for as long as paw runs. A
    /// group not set yet has one too: it takes the style the group gets.
    pub(crate) fn id(&mut self, name: &str) -> StyleId {
        if let Some(&id) = self.ids.get(name) {
            return id;
        }
        let id = StyleId(self.names.len() as u32);
        self.ids.insert(name.to_string(), id);
        self.names.push(name.to_string());
        let term = self.shown(false, name);
        let full = self.shown(true, name);
        let [terms, fulls] = &mut self.resolved;
        terms.push(term);
        fulls.push(full);
        id
    }

    /// The style of the group numbered `id`, as [`Highlights::get`] gives
    /// it; none for a number that `id` did not give.
    #[inline]
    pub(crate) fn style(&self, id: StyleId) -> Option<Style> {
        self.resolved[usize::from(self.full_colour)].get(id.0 as usize).copied()
    }

    /// A group, the depth or the colors that stay apart changed: make the
    /// style of each number again, and forget each style made by name.
    fn changed(&mut self) {
        self.resolve();
        self.revision += 1;
        for made in &mut self.made {
            made.get_mut().clear();
        }
    }

    /// Make the style of each number again, after a change of a group.
    fn resolve(&mut self) {
        for full in [false, true] {
            let styles: Vec<Style> = self.names.iter().map(|name| self.shown(full, name)).collect();
            self.resolved[usize::from(full)] = styles;
        }
    }

    /// What the styles of the groups depend on: the revision of the table,
    /// and whether it reads the 24-bit forms. Two equal values give the
    /// same style for each group.
    pub(crate) fn revision(&self) -> (u64, bool) {
        (self.revision, self.full_colour)
    }

    /// Whether the group `name` is set, in either form.
    pub(crate) fn is_set(&self, name: &str) -> bool {
        self.groups.contains_key(name) || self.full.contains_key(name)
    }

    /// The style of a group, following links. Unknown groups have no effect.
    pub(crate) fn get(&self, name: &str) -> Style {
        let made = &self.made[usize::from(self.full_colour)];
        if let Some(style) = made.borrow().get(name) {
            return *style;
        }
        let style = self.shown(self.full_colour, name);
        made.borrow_mut().insert(name.to_string(), style);
        self.made_count.set(self.made_count.get() + 1);
        style
    }

    /// How many styles [`Highlights::get`] made from the groups since paw
    /// started: a read of a group that did not change since its last read
    /// makes none.
    pub(crate) fn made_count(&self) -> u64 {
        self.made_count.get()
    }

    /// The style of a group for a window (`full`) or for the terminal,
    /// links followed: the terminal's has the colors of its depth.
    fn shown(&self, full: bool, name: &str) -> Style {
        let (style, found) = self.lookup(full, name);
        if full {
            return style;
        }
        self.depth.style(style, found.and_then(|name| self.cues.get(name)).copied())
    }

    /// The style of a group, links followed, and the name of the group
    /// that gave it. Unknown groups have no effect.
    fn lookup<'a>(&'a self, full_colour: bool, name: &'a str) -> (Style, Option<&'a str>) {
        let mut name = name;
        for _ in 0..8 {
            let full = full_colour.then(|| self.full.get(name)).flatten();
            match full.or_else(|| self.groups.get(name)) {
                Some(Highlight::Style(style)) => return (*style, Some(name)),
                Some(Highlight::Link(target)) => name = target,
                None => break,
            }
        }
        (Style::default(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_become_runs_of_one_style_with_colours_resolved() {
        let mut grid = Grid::new(8, 2);
        let clip = grid.rect();
        let red = Style {
            fg: Some(Color::Rgb(255, 0, 0)),
            ..Style::default()
        };
        grid.text(clip, 0, 0, "ab", red);
        grid.text(clip, 2, 0, "界c", Style { on: REVERSE, ..red });
        let bold_dim = Style {
            fg: Some(Color::Indexed(196)),
            on: BOLD | DIM,
            ..Style::default()
        };
        grid.text(clip, 0, 1, "x", bold_dim);
        let runs = grid.runs((200, 200, 200), (0, 0, 0));
        assert_eq!(runs[0].len(), 3);
        assert_eq!((runs[0][0].text.as_str(), runs[0][0].fg.as_str(), runs[0][0].w), ("ab", "#ff0000", 2));
        // Reversed: the terminal's background in front and red behind; the
        // wide character takes two columns.
        let run = &runs[0][1];
        assert_eq!((run.text.as_str(), run.fg.as_str(), run.bg.as_str()), ("界c", "#000000", "#ff0000"));
        assert_eq!((run.x, run.w), (2, 3));
        assert_eq!((runs[0][2].x, runs[0][2].w, runs[0][2].fg.as_str()), (5, 3, "#c8c8c8"));
        // Indexed 196 is xterm's red, dimmed halfway to the background.
        assert_eq!((runs[1][0].fg.as_str(), runs[1][0].attrs), ("#7f0000", BOLD));
    }

    fn changed_rows(before: &Grid, after: &Grid) -> Vec<bool> {
        let width = before.width as usize;
        before.cells.chunks(width).zip(after.cells.chunks(width)).map(|(a, b)| a != b).collect()
    }

    #[test]
    fn a_live_pass_marks_the_rows_that_it_changed_and_no_other() {
        let mut grid = Grid::new(10, 4);
        let clip = grid.rect();
        let plain = Style::default();
        let area = Rect { x: 0, y: 1, w: 10, h: 2 };
        let draw = |grid: &mut Grid, row: i32| {
            let part = grid.live_begin(area).unwrap();
            grid.text(clip, 3, 1, "=", plain);
            grid.text(clip, 3, row, "|", plain);
            grid.live_end(part);
            grid.live_seal();
        };
        grid.text(clip, 0, 0, "title", plain);
        draw(&mut grid, 1);
        assert!(grid.written_rows().iter().all(|row| *row), "a new grid has each row written");
        grid.clear_written();

        for row in [1, 2, 2, 1] {
            let before = grid.clone();
            grid.live_restore();
            draw(&mut grid, row);
            let changed = changed_rows(&before, &grid);
            assert_eq!(grid.written_rows(), changed, "the live part drawn at row {row}");
            grid.clear_written();
        }
        let before = grid.clone();
        grid.live_restore();
        draw(&mut grid, 1);
        assert_eq!(grid.written_rows(), [false; 4], "no row for a part drawn as before");
        assert_eq!(changed_rows(&before, &grid), [false; 4]);
    }

    #[test]
    fn a_write_outside_the_rows_of_the_live_part_that_is_drawn_marks_its_row() {
        let mut grid = Grid::new(10, 5);
        let clip = grid.rect();
        let plain = Style::default();
        grid.clear_written();
        let part = grid.live_begin(Rect { x: 0, y: 1, w: 10, h: 2 }).unwrap();
        grid.text(clip, 0, 2, "in", plain);
        grid.fill(clip, Rect { x: 0, y: 1, w: 3, h: 1 }, Some('.'), plain);
        assert_eq!(grid.written_rows(), [false; 5], "inside the part: its end decides");
        grid.text(clip, 0, 4, "out", plain);
        grid.fill(clip, Rect { x: 0, y: 0, w: 3, h: 2 }, Some('.'), plain);
        assert_eq!(grid.written_rows(), [true, true, false, false, true], "outside it, or a fill that is not all inside");
        grid.live_end(part);
    }

    #[test]
    fn text_and_fill_mark_the_rows_that_they_write() {
        let mut grid = Grid::new(10, 5);
        let clip = grid.rect();
        grid.clear_written();
        grid.text(clip, 0, 3, "x", Style::default());
        assert_eq!(grid.written_rows(), [false, false, false, true, false]);
        grid.fill(clip, Rect { x: 0, y: 0, w: 3, h: 2 }, Some('.'), Style::default());
        assert_eq!(grid.written_rows(), [true, true, false, true, false]);
        grid.clear_written();
        grid.clear();
        assert_eq!(grid.written_rows(), [true; 5], "a clear writes each row");
    }

    #[test]
    fn a_live_part_drawn_again_moves_over_what_was_under_it_and_under_what_was_over_it() {
        let mut grid = Grid::new(10, 3);
        let clip = grid.rect();
        let plain = Style::default();
        grid.text(clip, 0, 1, "abcdefghij", plain);
        // A playhead over the row, at column 2, and a float over columns 6
        // to 7 drawn after it.
        let line = Rect { x: 0, y: 1, w: 10, h: 1 };
        let part = grid.live_begin(line).unwrap();
        grid.text(clip, 2, 1, "|", plain);
        grid.live_end(part);
        grid.text(clip, 6, 1, "##", plain);
        grid.live_seal();
        let row = |g: &Grid| g.cells[10..20].iter().map(|c| c.ch).collect::<String>();
        assert_eq!(row(&grid), "ab|def##ij");
        // Drawn again at column 6, under the float, then at column 8.
        for (at, want) in [(6, "abcdef##ij"), (8, "abcdef##|j")] {
            assert_eq!(grid.live_restore(), 1);
            let part = grid.live_begin(line).unwrap();
            grid.text(clip, at, 1, "|", plain);
            grid.live_end(part);
            grid.live_seal();
            assert_eq!(row(&grid), want, "the playhead at {at}");
            assert!(grid.live_changed());
        }
        // The same again: no cell changed.
        grid.live_restore();
        let part = grid.live_begin(line).unwrap();
        grid.text(clip, 8, 1, "|", plain);
        grid.live_end(part);
        grid.live_seal();
        assert!(!grid.live_changed(), "nothing to send");
        // A whole frame starts afresh.
        grid.clear();
        assert!(grid.live.is_empty());
    }

    #[test]
    fn a_live_part_kept_shows_what_it_drew_under_what_was_over_it_until_a_part_before_changes() {
        let mut grid = Grid::new(10, 3);
        let clip = grid.rect();
        let plain = Style::default();
        grid.text(clip, 0, 1, "abcdefghij", plain);
        let line = Rect { x: 0, y: 1, w: 10, h: 1 };
        let meter = Rect { x: 0, y: 1, w: 3, h: 1 };
        let row = |g: &Grid| g.cells[10..20].iter().map(|c| c.ch).collect::<String>();
        // A meter, then a playhead over the same row, then a float.
        let draw = |grid: &mut Grid, level: &str, keep_playhead: bool| -> bool {
            let part = grid.live_begin(meter).unwrap();
            grid.text(clip, 0, 1, level, plain);
            grid.live_end(part);
            let kept = keep_playhead && grid.live_keep(1).is_some();
            if !kept {
                let part = grid.live_begin(line).unwrap();
                grid.text(clip, 5, 1, "|", plain);
                grid.live_end(part);
            }
            kept
        };
        draw(&mut grid, "==", false);
        grid.text(clip, 7, 1, "#", plain);
        grid.live_seal();
        assert_eq!(row(&grid), "==cde|g#ij");
        // The meter as it was: the playhead is kept, the float stays over it.
        grid.live_restore();
        assert!(draw(&mut grid, "==", true), "kept");
        grid.live_seal();
        assert_eq!(row(&grid), "==cde|g#ij");
        assert!(!grid.live_changed(), "nothing to send");
        // The meter falls: the playhead over it must be drawn again.
        grid.live_restore();
        assert!(!draw(&mut grid, "=", true), "drawn again");
        grid.live_seal();
        assert_eq!(row(&grid), "=bcde|g#ij");
        assert!(grid.live_changed());
    }

    #[test]
    fn a_live_part_that_changes_its_rectangle_finds_again_what_is_drawn_over_it() {
        let mut grid = Grid::new(10, 3);
        let clip = grid.rect();
        let plain = Style::default();
        grid.text(clip, 0, 1, "abcdefghij", plain);
        let row = |g: &Grid| g.cells[10..20].iter().map(|c| c.ch).collect::<String>();
        let draw = |grid: &mut Grid, area: Rect, at: i32| {
            let part = grid.live_begin(area).unwrap();
            grid.text(clip, at, 1, "|", plain);
            grid.live_end(part);
        };
        draw(&mut grid, Rect { x: 0, y: 1, w: 10, h: 1 }, 2);
        grid.text(clip, 6, 1, "##", plain);
        grid.live_seal();
        grid.live_restore();
        draw(&mut grid, Rect { x: 0, y: 1, w: 5, h: 1 }, 3);
        grid.live_seal();
        grid.live_restore();
        draw(&mut grid, Rect { x: 0, y: 1, w: 10, h: 1 }, 4);
        grid.text(clip, 8, 1, "##", plain);
        grid.live_seal();
        grid.live_restore();
        draw(&mut grid, Rect { x: 0, y: 1, w: 10, h: 1 }, 5);
        grid.live_seal();
        assert_eq!(row(&grid), "abcde|gh##", "the float stays over the part drawn again");
    }

    #[test]
    fn a_live_part_is_kept_when_a_part_before_it_that_does_not_overlap_it_is_drawn_again() {
        let mut grid = Grid::new(10, 3);
        let clip = grid.rect();
        let plain = Style::default();
        grid.text(clip, 0, 0, "abcdefghij", plain);
        grid.text(clip, 0, 2, "klmnopqrst", plain);
        let top = Rect { x: 0, y: 0, w: 10, h: 1 };
        let bottom = Rect { x: 0, y: 2, w: 10, h: 1 };
        let draw = |grid: &mut Grid, at: i32| -> bool {
            let part = grid.live_begin(top).unwrap();
            grid.text(clip, at, 0, "|", plain);
            grid.live_end(part);
            let kept = grid.live_keep(1).is_some();
            if !kept {
                let part = grid.live_begin(bottom).unwrap();
                grid.text(clip, 5, 2, "=", plain);
                grid.live_end(part);
            }
            kept
        };
        assert!(!draw(&mut grid, 1));
        grid.live_seal();
        grid.live_restore();
        assert!(draw(&mut grid, 4), "the part below is kept");
        grid.live_seal();
        let rows = |g: &Grid| g.cells.chunks(10).map(|r| r.iter().map(|c| c.ch).collect::<String>()).collect::<Vec<_>>();
        assert_eq!(rows(&grid), ["abcd|fghij", "          ", "klmno=qrst"]);
    }

    /// The bytes that the live parts of `grid` hold, in use and spare.
    fn live_bytes(grid: &Grid) -> usize {
        let part_cells = |part: &Live| part.under.capacity() + part.drawn.capacity();
        let cells = grid.spare.cells.iter().map(Vec::capacity).sum::<usize>()
            + grid.live.iter().chain(&grid.live_before).map(part_cells).sum::<usize>();
        let over = grid.spare.over.iter().map(Vec::capacity).sum::<usize>()
            + grid.live.iter().chain(&grid.live_before).map(|part| part.over.capacity()).sum::<usize>();
        cells * size_of::<Cell>()
            + over * size_of::<(usize, Cell)>()
            + grid.spare.cells.capacity() * size_of::<Vec<Cell>>()
            + grid.spare.over.capacity() * size_of::<Vec<(usize, Cell)>>()
    }

    #[test]
    fn live_frames_that_draw_one_part_and_keep_the_next_hold_the_same_memory() {
        let mut grid = Grid::new(187, 56);
        let clip = grid.rect();
        let plain = Style::default();
        let view = Rect { x: 0, y: 1, w: 187, h: 54 };
        let status = Rect { x: 0, y: 55, w: 187, h: 1 };
        let draw = |grid: &mut Grid, at: i32| {
            let part = grid.live_begin(view).unwrap();
            grid.text(clip, at, 1, "|", plain);
            grid.live_end(part);
            if grid.live_keep(1).is_none() {
                let part = grid.live_begin(status).unwrap();
                grid.text(clip, 0, 55, "playing", plain);
                grid.live_end(part);
            }
        };
        draw(&mut grid, 0);
        grid.live_seal();
        let mut held = Vec::new();
        for frame in 1..=400 {
            grid.live_restore();
            draw(&mut grid, frame % 187);
            grid.live_seal();
            held.push(live_bytes(&grid));
        }
        assert_eq!(held[399], held[9], "the bytes held after 10 frames and after 400");
    }

    #[test]
    fn a_strip_under_the_text_keeps_the_views_cells_and_is_covered_only_after() {
        let mut grid = Grid::new(10, 4);
        let clip = grid.rect();
        let lane = Style { bg: Some(Color::Rgb(1, 2, 3)), ..Style::default() };
        grid.fill(clip, clip, Some(' '), lane);
        let area = Rect { x: 1, y: 1, w: 6, h: 2 };
        grid.strip("curve:1", area, (10, 20), false).unwrap();
        // Over the text: blank, in the terminal's colours.
        assert_eq!(grid.cells[11], Cell::default());
        grid.strips.clear();
        grid.fill(clip, clip, Some(' '), lane);
        grid.strip("curve:1", area, (10, 20), true).unwrap();
        assert_eq!(grid.cells[11].bg, Color::Rgb(1, 2, 3), "under the text the cells stay");
        // The view's own cursor and points: drawn, and not covers.
        grid.text(clip, 2, 1, "+", Style::default());
        assert_eq!(grid.cells[12].ch, '+');
        assert!(grid.strips[0].covered.iter().all(|c| !c));
        // Once the view is done, a menu over it covers it.
        grid.seal_strips();
        grid.text(clip, 3, 2, "ok", Style::default());
        assert_eq!(grid.strips[0].covered_runs(), vec![[2, 1, 2]]);
    }

    #[test]
    fn two_strips_side_by_side_are_each_covered_by_what_falls_in_them() {
        let mut grid = Grid::new(10, 4);
        let clip = grid.rect();
        grid.strip("a", Rect { x: 0, y: 0, w: 4, h: 2 }, (10, 20), false).unwrap();
        grid.strip("b", Rect { x: 4, y: 0, w: 4, h: 2 }, (10, 20), false).unwrap();
        grid.text(clip, 3, 1, "xy", Style::default());
        assert_eq!(grid.strips[0].covered_runs(), vec![[3, 1, 1]]);
        assert_eq!(grid.strips[1].covered_runs(), vec![[0, 1, 1]]);
    }

    #[test]
    fn the_colours_of_a_terminal_go_over_the_socket_and_come_back() {
        let mut palette = [(0, 0, 0); 16];
        palette[1] = (0xf3, 0x8b, 0xa8);
        let caps = Caps { fg: Some((0xcd, 0xd6, 0xf4)), bg: Some((0x1e, 0x1e, 0x2e)), palette: Some(palette), ..Caps::default() };
        assert_eq!(Caps::from_json(&caps.to_json()), caps);
        let mut short = caps.to_json();
        short["palette"].as_array_mut().expect("a list").pop();
        assert_eq!(Caps::from_json(&short).palette, None, "15 colours are not the 16");
    }

    #[test]
    fn full_colour_groups_are_read_only_when_asked_for() {
        let mut groups = Highlights::default();
        let style = |fg| Highlight::Style(Style { fg: Some(fg), ..Style::default() });
        groups.set("Normal", style(Color::Indexed(1)));
        groups.set_full("Normal", style(Color::Rgb(1, 2, 3)));
        groups.set("Text", Highlight::Link("Normal".into()));
        assert_eq!(groups.get("Text").fg, Some(Color::Indexed(1)));
        groups.full_colour = true;
        assert_eq!(groups.get("Text").fg, Some(Color::Rgb(1, 2, 3)));
    }
}
