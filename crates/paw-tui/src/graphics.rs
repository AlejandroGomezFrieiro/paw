//! Pixels in the terminal: the strips views show drawings in (`buf:strip`,
//! `buf:surface`), made into pixels here, in the frontend, at this
//! terminal's cell size, and shown as kitty graphics placements. Each is
//! kept by its key, so two strips of a view, or a view in two windows,
//! are kept apart.
//!
//! A strip over the text (z 0) has blank cells under it. A strip under
//! the text (z -2, its overlay -1: below text but above the cells'
//! backgrounds, which the kitty protocol keeps for a z under
//! -1073741824) leaves the view's cells drawn over its pixels.
//!
//! A surface is cut into pieces (whole cells, at the barlines its drawing
//! marks), each a terminal image kept by the hash of its pixels, so that an
//! edit sends again only the pieces it touched and nothing else is sent at
//! all. A piece is painted again only when an operation reaching into it
//! changed. What covers part of a surface (a menu, a floating view) is
//! left out of the placements, never relied on to hide them.
//!
//! The drawing's overlay (cursor, selection, playhead, the note under the
//! pointer: its layers other than the page) is an image of its own above
//! the page where the terminal is known to layer images well (herdr,
//! kitty, Ghostty), so it moves without the page being sent again; in any
//! other terminal (WezTerm) it is baked into the pieces it crosses.

use std::collections::HashMap;
use std::sync::Arc;

use paw_core::grid::{self, Color, Grid, Strip};
use paw_raster::kitty::{Images, Place, Transfer};
use paw_raster::tiles::{self, Cells};
use paw_raster::{Drawing, Layers, PaintOp, Rgba, float_of, pixels_of, straight_rgba};

/// What is known of one surface's drawing.
struct Shown {
    ops: Arc<Vec<PaintOp>>,
    drawing: Drawing,
    /// A piece's key ([`Drawing::piece_key`]) and the hash of its pixels,
    /// or nothing for a piece with nothing in it.
    pieces: HashMap<u64, Option<u64>>,
}

pub(crate) struct Graphics {
    images: Images,
    /// The terminal puts images above text well: the overlay is an image
    /// of its own (a sprite) rather than baked into the page.
    pub layered: bool,
    /// By key.
    strips: HashMap<String, Shown>,
}

/// Where a strip's page and overlay are placed: above the text, or under it.
fn depth(under: bool) -> (i32, i32) {
    if under { (-2, -1) } else { (0, 1) }
}

impl Graphics {
    pub(crate) fn new(transfer: Transfer, layered: bool) -> Self {
        Self {
            images: Images::new(transfer),
            layered,
            strips: HashMap::new(),
        }
    }

    /// Delete every image: on a change of size and when leaving.
    pub(crate) fn clear(&mut self, out: &mut Vec<u8>) {
        self.images.clear(out);
        self.strips.clear();
    }

    /// Place the strips of a grid that has just been drawn, after its
    /// cells: `written(x, y)` says whether the cell at a screen position
    /// was written in this frame, which takes an image away from it in
    /// some terminals, so whatever is placed there is placed again.
    pub(crate) fn frame(&mut self, out: &mut Vec<u8>, grid: &Grid, written: impl Fn(i32, i32) -> bool) {
        self.images.begin();
        for strip in &grid.strips {
            self.strip(out, strip, &written);
        }
        self.strips.retain(|key, _| grid.strips.iter().any(|s| &s.key == key));
        self.images.end(out);
    }

    fn strip(&mut self, out: &mut Vec<u8>, surface: &Strip, written: &impl Fn(i32, i32) -> bool) {
        let (cw, ch) = surface.cell;
        let (cols, rows) = (cells_of(surface.rect.w), cells_of(surface.rect.h));
        if cw == 0 || ch == 0 || cols == 0 || rows == 0 {
            return;
        }
        // Pieces are cut from the whole strip, so that one scrolled keeps
        // its pieces: only the placements move.
        let (whole_w, whole_h) = surface.whole();
        let (whole_w, whole_h) = (cells_of(whole_w), cells_of(whole_h));
        let (ox, oy) = (cells_of(surface.offset.0), cells_of(surface.offset.1));
        let (page_z, overlay_z) = depth(surface.under);
        let shown = self.strips.entry(surface.key.clone()).or_insert_with(|| Shown {
            ops: Arc::default(),
            drawing: Drawing::default(),
            pieces: HashMap::new(),
        });
        if !Arc::ptr_eq(&shown.ops, &surface.ops) && *shown.ops != *surface.ops {
            shown.drawing = Drawing::new(&surface.ops);
        }
        shown.ops = surface.ops.clone();
        // Pieces cached for drawings long gone are forgotten now and then.
        if shown.pieces.len() > 4096 {
            shown.pieces.clear();
        }
        let covered = surface.covered.iter().any(|c| *c);
        // Over a menu a sprite would show through it: baked while covered.
        let sprite = self.layered && !covered;
        let layers = if sprite { Layers::Page } else { Layers::Both };
        for tile in tiles::tiles(whole_w, whole_h, (cw, ch), &shown.drawing.cuts) {
            // What of the piece shows, from the shown part's corner.
            let (c0, c1) = (tile.col.max(ox), (tile.col + tile.cols).min(ox + cols));
            let (r0, r1) = (tile.row.max(oy), (tile.row + tile.rows).min(oy + rows));
            if c1 <= c0 || r1 <= r0 {
                continue;
            }
            let shows = Cells { col: c0 - ox, row: r0 - oy, cols: c1 - c0, rows: r1 - r0 };
            let area = [
                float_of(span(tile.col, cw)),
                float_of(span(tile.row, ch)),
                float_of(span(tile.cols, cw)),
                float_of(span(tile.rows, ch)),
            ];
            let key = shown.drawing.piece_key(area, layers);
            let image = match shown.pieces.get(&key).copied().flatten().and_then(|h| self.images.known(h)) {
                Some(id) => Some(id),
                None if shown.pieces.get(&key) == Some(&None) => None,
                None => {
                    let pixmap = shown.drawing.paint_piece(area, layers);
                    let rgba = pixmap.as_ref().map(straight_rgba).unwrap_or_default();
                    // Nothing drawn in it: nothing to show.
                    if rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
                        shown.pieces.insert(key, None);
                        None
                    } else {
                        let (w, h) = (pixels_of(area[2]), pixels_of(area[3]));
                        shown.pieces.insert(key, Some(paw_raster::kitty::hash(&rgba, w, h)));
                        Some(self.images.image(out, &rgba, w, h))
                    }
                }
            };
            let Some(image) = image else { continue };
            for part in tiles::uncovered(shows, |c, r| surface.is_covered(c, r)) {
                let at = (surface.rect.x + i32::from(part.col), surface.rect.y + i32::from(part.row));
                let again = (0..i32::from(part.rows))
                    .any(|r| (0..i32::from(part.cols)).any(|c| written(at.0 + c, at.1 + r)));
                let place = Place {
                    image,
                    src: [
                        span(part.col + ox - tile.col, cw),
                        span(part.row + oy - tile.row, ch),
                        span(part.cols, cw),
                        span(part.rows, ch),
                    ],
                    at: (cells_of(at.0), cells_of(at.1)),
                    offset: (0, 0),
                    z: page_z,
                };
                self.images.place(out, &placement(&surface.key, part), place, again);
            }
        }
        if sprite && let Some(area) = shown.drawing.overlay_box() {
            // Inside what shows of the surface only.
            let (left, top) = (float_of(span(ox, cw)), float_of(span(oy, ch)));
            let x = area[0].max(left);
            let y = area[1].max(top);
            let right = (area[0] + area[2]).min(left + float_of(span(cols, cw)));
            let bottom = (area[1] + area[3]).min(top + float_of(span(rows, ch)));
            let area = [x, y, right - x, bottom - y];
            if area[2] >= 1.0 && area[3] >= 1.0 {
                let pixmap = shown.drawing.paint_piece(area, Layers::Overlay);
                let rgba = pixmap.as_ref().map(straight_rgba).unwrap_or_default();
                let (w, h) = (pixels_of(area[2]), pixels_of(area[3]));
                let image = self.images.image(out, &rgba, w, h);
                let (x, y) = (cell_pixels(area[0] - left), cell_pixels(area[1] - top));
                let place = Place {
                    image,
                    src: [0, 0, w, h],
                    at: (cells_of(surface.rect.x) + x / cw, cells_of(surface.rect.y) + y / ch),
                    offset: (x % cw, y % ch),
                    z: overlay_z,
                };
                self.images.place(out, &format!("{}/overlay", surface.key), place, false);
            }
        }
    }
}

/// How a terminal that lets a cell's coloured background hide an image
/// placed under the text (Konsole) is shown the strips under the text: the
/// backgrounds of a strip's cells are painted into its picture, under its
/// drawing, and the cells written on the terminal's own background. A
/// background that is one run of cells along one row (a cursor block, the
/// note under the cursor) is left out: those cells show as they are, the
/// picture not placed there, and the picture has there what those cells
/// had before (else what is to their left), so that a cursor moving on or
/// off something sends no pixels. A selection, which spans rows, is
/// painted, with the drawing over it.
#[derive(Default)]
pub(crate) struct Backing {
    /// By strip, the colour each cell of the whole strip last had in its
    /// picture.
    seen: HashMap<String, HashMap<(i32, i32), Color>>,
}

impl Backing {
    /// The grid as such a terminal is shown it; nothing when it has no
    /// strip under the text.
    pub(crate) fn backed(&mut self, grid: &Grid) -> Option<Grid> {
        if !grid.strips.iter().any(|s| s.under) {
            self.seen.clear();
            return None;
        }
        self.seen.retain(|key, _| grid.strips.iter().any(|s| s.under && &s.key == key));
        let mut out = grid.clone();
        let width = grid.width as usize;
        for surface in out.strips.iter_mut().filter(|s| s.under) {
            let r = surface.rect;
            let (cw, ch) = (i32::from(surface.cell.0), i32::from(surface.cell.1));
            let (ox, oy) = surface.offset;
            let at = |col: i32, row: i32| index(r.y + row) * width + index(r.x + col);
            // Where each background is: its rows, and its first and last column.
            let mut spans: Vec<(Color, i32, i32, i32, i32, usize)> = Vec::new();
            for row in 0..r.h {
                for col in 0..r.w {
                    let cell = &grid.cells[at(col, row)];
                    if surface.is_covered(cells_of(col), cells_of(row)) || cell.bg == Color::Default {
                        continue;
                    }
                    match spans.iter_mut().find(|s| s.0 == cell.bg) {
                        Some(s) => {
                            s.2 = s.2.max(row);
                            s.3 = s.3.min(col);
                            s.4 = s.4.max(col);
                            s.5 += 1;
                        }
                        None => spans.push((cell.bg, row, row, col, col, 1)),
                    }
                }
            }
            let moving = |c: Color| {
                spans.iter().any(|&(k, r0, r1, c0, c1, n)| k == c && r0 == r1 && index(c1 - c0 + 1) == n && r.h > 1)
            };
            let seen = self.seen.entry(surface.key.clone()).or_default();
            if seen.len() > 1 << 16 {
                seen.clear();
            }
            let mut backs = Vec::new();
            for row in 0..r.h {
                // Each cell's colour in the picture: none for the terminal's
                // own; a hole (`None`) keeps what it had, else takes the
                // colour to its left, else to its right.
                let mut colours: Vec<Option<Option<Color>>> = Vec::with_capacity(index(r.w));
                for col in 0..r.w {
                    let cell = &mut out.cells[at(col, row)];
                    let hole = surface.is_covered(cells_of(col), cells_of(row))
                        || cell.attrs & grid::REVERSE != 0
                        || (cell.bg != Color::Default && moving(cell.bg));
                    if hole {
                        surface.covered[index(row * r.w + col)] = true;
                        colours.push(None);
                    } else {
                        let bg = std::mem::replace(&mut cell.bg, Color::Default);
                        let bg = (bg != Color::Default).then_some(bg);
                        match bg {
                            Some(c) => seen.insert((ox + col, oy + row), c),
                            None => seen.remove(&(ox + col, oy + row)),
                        };
                        colours.push(Some(bg));
                    }
                }
                let mut filled: Vec<Option<Color>> = Vec::with_capacity(colours.len());
                for (i, c) in colours.iter().enumerate() {
                    let colour = match c {
                        Some(c) => *c,
                        None => match seen.get(&(ox + i32::try_from(i).unwrap_or(i32::MAX), oy + row)) {
                            Some(c) => Some(*c),
                            None if i > 0 => filled[i - 1],
                            None => colours.iter().find_map(|c| *c).flatten(),
                        },
                    };
                    filled.push(colour);
                }
                // Runs of one colour along the row, a rectangle each, where
                // the cells are in the whole strip.
                let mut run: Option<(i32, Color)> = None;
                for (col, colour) in (0..).zip(filled.iter().copied().chain(std::iter::once(None))) {
                    if run.is_some_and(|(_, c)| Some(c) == colour) {
                        continue;
                    }
                    if let Some((from, c)) = run.take() {
                        let (red, green, blue) = grid::rgb(c, (0, 0, 0));
                        backs.push(PaintOp::Rect {
                            x: pixel((ox + from) * cw),
                            y: pixel((oy + row) * ch),
                            w: pixel((col - from) * cw),
                            h: pixel(ch),
                            fill: Some(Rgba::rgb(red, green, blue)),
                            stroke: None,
                            width: 1.0,
                            radius: 0.0,
                        });
                    }
                    run = colour.map(|c| (col, c));
                }
            }
            if !backs.is_empty() {
                backs.extend(surface.ops.iter().cloned());
                surface.ops = Arc::new(backs);
            }
        }
        Some(out)
    }
}

/// A pixel of a strip as a position of its drawing.
#[expect(clippy::cast_precision_loss, reason = "a strip is far under 2^24 pixels, where f32 holds each whole number")]
fn pixel(at: i32) -> f32 {
    at as f32
}

/// A count of cells or the place of a cell: 0 under 0, and `u16::MAX`
/// past it.
fn cells_of(v: i32) -> u16 {
    u16::try_from(v.max(0)).unwrap_or(u16::MAX)
}

/// The pixels of `cells` cells, each `size` pixels.
fn span(cells: u16, size: u16) -> u32 {
    u32::from(cells) * u32::from(size)
}

/// The whole pixels of `v` in a strip, as `cells_of` holds a cell.
fn cell_pixels(v: f32) -> u16 {
    u16::try_from(pixels_of(v)).unwrap_or(u16::MAX)
}

/// A place in a list of cells, row by row. A negative place is past the
/// end of every list.
fn index(v: i32) -> usize {
    usize::try_from(v).unwrap_or(usize::MAX)
}

/// The name a part of a surface is placed under.
fn placement(key: &str, part: Cells) -> String {
    format!("{key}/{},{},{},{}", part.col, part.row, part.cols, part.rows)
}

/// Whether the cell at a screen position shows a surface's pixels over
/// its text: the terminal's cursor is not shown there.
pub(crate) fn under_pixels(grid: &Grid, x: u16, y: u16) -> bool {
    grid.strips.iter().filter(|s| !s.under).any(|s| {
        let (col, row) = (i32::from(x) - s.rect.x, i32::from(y) - s.rect.y);
        col >= 0 && row >= 0 && col < s.rect.w && row < s.rect.h && !s.is_covered(cells_of(col), cells_of(row))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use paw_core::grid::{Rect, Style};
    use paw_test_support::kitty::Kitty;
    use proptest::prelude::*;
    use serde_json::json;

    const CELL: (u16, u16) = (10, 20);

    /// A page of two pieces (a barline at 40 px) and a cursor 2 px wide at `cursor`.
    fn ops(list: serde_json::Value) -> Vec<PaintOp> {
        serde_json::from_value(list).expect("the operations of the test")
    }

    fn page(cursor: i64) -> Vec<PaintOp> {
        ops(json!([
            ["r", 0, 0, 80, 1, "#ffffff", "", 1, 0],
            ["r", 0, 60, 50, 1, "#ffffff", "", 1, 0],
            ["cut", 40, 0, 80],
            ["layer", "cursor"],
            ["r", cursor, 0, 2, 80, "#ff0000", "", 1, 0],
        ]))
    }

    fn with_strips(width: u16, strips: &[(&str, Rect, &[PaintOp], bool)]) -> Grid {
        let mut grid = Grid::new(width, 6);
        for (key, rect, ops, under) in strips {
            let index = grid.strip(key, *rect, CELL, *under).unwrap();
            grid.strips[index].ops = Arc::new(ops.to_vec());
        }
        grid
    }

    fn notation(ops: &[PaintOp]) -> Grid {
        with_strips(20, &[("notation#1", Rect { x: 2, y: 1, w: 8, h: 4 }, ops, false)])
    }

    /// Where a placement is, how far into its cell, what part of its image, and how deep.
    type Placed = ((u16, u16), (u16, u16), [u32; 4], i32);

    /// The graphics of a frontend and the terminal they write to.
    struct Frontend {
        graphics: Graphics,
        terminal: Kitty,
        out: Vec<u8>,
    }

    impl Frontend {
        fn new(layered: bool) -> Self {
            Self { graphics: Graphics::new(Transfer::Zlib, layered), terminal: Kitty::new(CELL), out: Vec::new() }
        }

        /// Show `grid` after the cells that `written` names were written;
        /// gives how many images were sent.
        fn frame(&mut self, grid: &Grid, written: impl Fn(i32, i32) -> bool) -> usize {
            self.terminal.write_cells(|x, y| written(x.into(), y.into()));
            let before = self.terminal.transmitted;
            self.out.clear();
            self.graphics.frame(&mut self.out, grid, written);
            self.terminal.read(&self.out);
            self.terminal.transmitted - before
        }

        fn places(&self) -> Vec<Placed> {
            self.terminal.shown().into_iter().map(|s| (s.at, s.offset, s.src, s.z)).collect()
        }
    }

    #[test]
    fn a_frame_places_the_pieces_of_each_strip_where_and_as_deep_as_it_is() {
        let other = ops(json!([["r", 0, 0, 30, 30, "#00ff00", "", 1, 0]]));
        let (left, right) = (Rect { x: 0, y: 1, w: 8, h: 4 }, Rect { x: 10, y: 1, w: 8, h: 4 });
        let piece = |at: (u16, u16), z| (at, (0, 0), [0, 0, 40, 80], z);
        let rows = [
            ("a strip above the text", notation(&page(12)), false, vec![piece((2, 1), 0), piece((6, 1), 0)]),
            (
                "a cursor as a sprite where images layer well",
                notation(&page(12)),
                true,
                vec![piece((2, 1), 0), ((3, 1), (2, 0), [0, 0, 2, 80], 1), piece((6, 1), 0)],
            ),
            (
                "a strip under the text",
                with_strips(20, &[("curve:3", Rect { x: 2, y: 1, w: 8, h: 4 }, &page(12), true)]),
                true,
                vec![piece((2, 1), -2), ((3, 1), (2, 0), [0, 0, 2, 80], -1), piece((6, 1), -2)],
            ),
            (
                "one view in two windows",
                with_strips(20, &[("notation#1", left, &page(12), false), ("notation#2", right, &page(12), false)]),
                false,
                vec![piece((0, 1), 0), piece((4, 1), 0), piece((10, 1), 0), piece((14, 1), 0)],
            ),
            (
                "two strips of one view",
                with_strips(20, &[("lanes:1/a", left, &page(12), false), ("lanes:1/b", right, &other, false)]),
                false,
                vec![piece((0, 1), 0), piece((4, 1), 0), ((10, 1), (0, 0), [0, 0, 80, 80], 0)],
            ),
        ];
        for (what, grid, layered, want) in rows {
            let mut frontend = Frontend::new(layered);
            frontend.frame(&grid, |_, _| false);
            assert_eq!(frontend.places(), want, "{what}");
        }
    }

    #[test]
    fn a_frame_sends_only_the_pieces_that_changed() {
        let scrolled = |left: i32| {
            let drawing = ops(json!([["r", 0, 0, 2000, 80, "#ffffff", "", 1, 0], ["p", "M 0 0 L 2000 80", "#ff0000", 2, ""]]));
            let mut grid = Grid::new(30, 6);
            let clip = Rect { x: 0, y: 0, w: 30, h: 6 };
            let index = grid.strip_part("wave:7", Rect { x: -left, y: 1, w: 200, h: 4 }, clip, CELL, true).unwrap();
            grid.strips[index].ops = Arc::new(drawing);
            grid
        };
        let two = |b: &[PaintOp]| {
            let page = ops(json!([["r", 0, 0, 30, 30, "#ffffff", "", 1, 0]]));
            let (left, right) = (Rect { x: 0, y: 0, w: 4, h: 2 }, Rect { x: 10, y: 0, w: 4, h: 2 });
            with_strips(20, &[("lanes:1/a", left, &page, false), ("lanes:1/b", right, b, false)])
        };
        let (drawn, one, other) = (page(12), Rect { x: 0, y: 1, w: 8, h: 4 }, Rect { x: 10, y: 1, w: 8, h: 4 });
        let windows = with_strips(20, &[("notation#1", one, &drawn, false), ("notation#2", other, &drawn, false)]);
        let rows = [
            ("the same drawing", notation(&drawn), notation(&drawn), false, 0),
            ("a baked cursor moved: the piece it is in", notation(&drawn), notation(&page(20)), false, 1),
            ("a sprite moved", notation(&drawn), notation(&page(25)), true, 0),
            ("a second window of the view", with_strips(20, &[("notation#1", one, &drawn, false)]), windows, false, 0),
            ("one of two strips changed", two(&ops(json!([["r", 0, 0, 30, 30, "#00ff00", "", 1, 0]]))), two(&ops(json!([["r", 0, 0, 30, 30, "#0000ff", "", 1, 0]]))), false, 1),
            ("a strip scrolled by a piece: the piece that comes in", scrolled(0), scrolled(30), false, 1),
        ];
        for (what, first, then, layered, want) in rows {
            let mut frontend = Frontend::new(layered);
            frontend.frame(&first, |_, _| false);
            assert_eq!(frontend.frame(&then, |_, _| false), want, "{what}");
        }
    }

    #[test]
    fn a_menu_over_a_strip_leaves_a_hole_in_its_placements() {
        let mut grid = notation(&page(12));
        let clip = grid.rect();
        grid.text(clip, 3, 2, "ab", Style::default());
        grid.text(clip, 3, 3, "cd", Style::default());
        let mut frontend = Frontend::new(true);
        frontend.frame(&grid, |_, _| false);
        let menu = |x: u16, y: u16| (3..5).contains(&x) && (2..4).contains(&y);
        for (at, offset, src, z) in frontend.places() {
            let (cols, rows) = ((u32::from(offset.0) + src[2]).div_ceil(10), (u32::from(offset.1) + src[3]).div_ceil(20));
            let covers = (0..rows).any(|r| (0..cols).any(|c| menu(at.0 + u16::try_from(c).expect("a few cells"), at.1 + u16::try_from(r).expect("a few cells"))));
            assert!(!covers && z == 0, "a placement at {at:?} of {src:?} at z {z} over the menu");
        }
        assert!(under_pixels(&grid, 2, 1) && !under_pixels(&grid, 3, 2), "the terminal's cursor shows on the menu");
    }

    #[test]
    fn a_cell_written_under_a_placement_has_it_placed_anew() {
        let mut graphics = Graphics::new(Transfer::Zlib, false);
        let mut out = Vec::new();
        graphics.frame(&mut out, &notation(&page(12)), |_, _| false);
        out.clear();
        graphics.frame(&mut out, &notation(&page(12)), |x, y| (x, y) == (8, 2));
        assert_eq!(
            String::from_utf8_lossy(&out),
            "\x1b_Ga=d,d=i,i=2,p=2,q=2\x1b\\\x1b[2;7H\x1b_Ga=p,i=2,p=2,x=0,y=0,w=40,h=80,z=0,C=1,q=2\x1b\\"
        );
    }

    /// One frame of the property: a strip of the page in one or two
    /// windows, maybe under the text, maybe gone, maybe with a menu over it,
    /// and the cells written in it.
    #[derive(Clone, Debug)]
    struct Frame {
        x: i32,
        cursor: i64,
        windows: usize,
        under: bool,
        menu: Option<(i32, i32)>,
        written: Vec<(i32, i32)>,
    }

    impl Frame {
        fn grid(&self) -> Grid {
            let page = page(self.cursor);
            let mut grid = Grid::new(30, 6);
            for window in 0..self.windows {
                let key = format!("notation#{window}");
                let rect = Rect { x: self.x + 12 * i32::try_from(window).expect("a few windows"), y: 1, w: 8, h: 4 };
                let index = grid.strip(&key, rect, CELL, self.under).unwrap();
                grid.strips[index].ops = Arc::new(page.clone());
            }
            grid.seal_strips();
            if let Some((x, y)) = self.menu {
                grid.text(grid.rect(), x, y, "ab", Style::default());
            }
            grid
        }
    }

    fn frame() -> impl Strategy<Value = Frame> {
        let menu = proptest::option::of((0..30, 0..6));
        let written = proptest::collection::vec((0..30, 0..6), 0..3);
        (0..4, 0..78i64, 0..3usize, any::<bool>(), menu, written)
            .prop_map(|(x, cursor, windows, under, menu, written)| Frame { x, cursor, windows, under, menu, written })
    }

    proptest! {
        #![proptest_config(paw_test_support::proptest_config())]

        /// After each frame the terminal shows what a new frontend shows of
        /// that frame alone, and nothing after a clear.
        #[test]
        fn the_terminal_shows_each_frame_as_if_it_were_the_first(layered in any::<bool>(), frames in proptest::collection::vec(frame(), 1..6)) {
            let mut frontend = Frontend::new(layered);
            for frame in &frames {
                let grid = frame.grid();
                frontend.frame(&grid, |x, y| frame.written.contains(&(x, y)));
                let mut first = Frontend::new(layered);
                first.frame(&grid, |_, _| false);
                prop_assert_eq!(frontend.terminal.shown(), first.terminal.shown(), "{:?}", frame);
            }
            frontend.out.clear();
            frontend.graphics.clear(&mut frontend.out);
            frontend.terminal.read(&frontend.out);
            prop_assert!(frontend.terminal.shown().is_empty(), "a clear leaves images");
        }
    }
    #[test]
    fn where_backgrounds_hide_pictures_a_strip_paints_them_and_leaves_a_cursor_out() {
        let lane = Style { bg: Some(Color::Rgb(16, 32, 48)), ..Style::default() };
        let note = Style { bg: Some(Color::Rgb(0, 200, 0)), ..Style::default() };
        let lit = Style { bg: Some(Color::Rgb(250, 250, 250)), ..Style::default() };
        let select = Style { bg: Some(Color::Rgb(60, 50, 80)), ..Style::default() };
        // `cursor` the cursor block's column, `on_note` whether the first
        // note is lit as the note under the cursor.
        let screen = |cursor: i32, on_note: bool| {
            let mut grid = Grid::new(20, 6);
            let clip = grid.rect();
            grid.fill(clip, clip, Some(' '), lane);
            let index = grid.strip("curve:3", Rect { x: 2, y: 1, w: 16, h: 4 }, (10, 20), true).unwrap();
            grid.strips[index].ops = Arc::new(page(12));
            // Two notes on two rows, a small selection over two rows, the
            // cursor block and a point.
            grid.fill(clip, Rect { x: 4, y: 3, w: 4, h: 1 }, None, if on_note { lit } else { note });
            grid.fill(clip, Rect { x: 10, y: 4, w: 4, h: 1 }, None, note);
            grid.fill(clip, Rect { x: 15, y: 1, w: 2, h: 2 }, None, select);
            grid.text(clip, cursor, 2, " ", Style { bg: Some(Color::Rgb(200, 0, 0)), ..Style::default() });
            grid.text(clip, 6, 4, "o", Style::default());
            grid.seal_strips();
            grid
        };
        let mut backing = Backing::default();
        let grid = screen(4, false);
        let shown = backing.backed(&grid).unwrap();
        assert_eq!(shown.cells[4 * 20 + 6].bg, Color::Default, "the lane is in the picture");
        assert_eq!(shown.cells[4 * 20 + 6].ch, 'o');
        assert_eq!(shown.cells[3 * 20 + 5].bg, Color::Default, "and so is a note");
        assert_eq!(shown.cells[20 + 15].bg, Color::Default, "and a small selection, the line over it");
        assert_eq!(shown.cells[20 + 1].bg, Color::Rgb(16, 32, 48), "outside the strip as it was");
        assert_eq!(shown.cells[2 * 20 + 4].bg, Color::Rgb(200, 0, 0));
        assert_eq!(shown.strips[0].covered_runs(), vec![[2, 1, 1]], "the cursor shows as a cell");
        let ops = &shown.strips[0].ops;
        assert_eq!(ops[0].to_list(), json!(["r", 0, 0, 130, 20, "#102030", "", 1, 0]));
        assert_eq!(ops[1].to_list(), json!(["r", 130, 0, 20, 20, "#3c3250", "", 1, 0]));
        assert_eq!(ops[ops.len() - page(12).len()], page(12)[0], "the drawing over them");
        let mut graphics = Graphics::new(Transfer::Zlib, false);
        let mut out = Vec::new();
        graphics.frame(&mut out, &shown, |_, _| false);
        // The cursor moves, and onto the note it lights: the same pictures.
        for (cursor, on_note) in [(9, false), (5, true), (9, false)] {
            out.clear();
            let moved = backing.backed(&screen(cursor, on_note)).unwrap();
            assert_eq!(moved.strips[0].ops, shown.strips[0].ops, "cursor at {cursor}");
            graphics.frame(&mut out, &moved, |_, _| false);
            assert!(!String::from_utf8_lossy(&out).contains("a=t"), "cursor at {cursor}");
        }
        assert!(backing.backed(&Grid::new(4, 4)).is_none());
    }

}
