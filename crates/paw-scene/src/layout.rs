//! The layout of the windows of a tab. Lua gives the tree of windows as
//! data ([`LayoutNode`], [`ScreenLayout`]), and [`arrange`] gives the place
//! of each window, each node and each border on the screen. The terminal
//! and a graphical frontend lay out with the same code: the units are the
//! cells of the screen, or the pixels of a window ([`place`]).
//!
//! A split stacks its children in rows (`v`) or in columns (`h`). A child
//! with a `size` gets that many units. The other children share what is
//! left by `weight` (1 when not given), and each gets its `min` while the
//! room permits. A view can ask for a part of the room (`share`), for the
//! rows that it needs at a width (`fits`, which [`arrange`] asks of a
//! callback), and to give its rows away on a short screen (`hide_below`).
//! A window with `float_below` goes over the others, along the right edge,
//! on a screen that is narrower than that.

use serde::{Deserialize, Serialize};

/// Which way a split stacks its children: `v` in rows, `h` in columns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema), schemars(rename = "LayoutDir"))]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    #[default]
    V,
    H,
}

/// The part of the room of a split that the view of a window asks for.
/// For a split, the largest `column` and `least` of its shown windows and
/// the smallest `most`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema), schemars(rename = "LayoutShare"))]
#[serde(deny_unknown_fields)]
pub struct Share {
    /// The part of the height of a column that the window keeps. It takes
    /// the rows first from the windows that share by weight, then from the
    /// windows with a size, down to their `min`.
    #[serde(default)]
    pub column: Option<f64>,
    /// The part of the room that the window keeps where three or more
    /// windows share it.
    #[serde(default)]
    pub least: Option<f64>,
    /// The part of the room that the window takes at most where three or
    /// more windows share it.
    #[serde(default)]
    pub most: Option<f64>,
}

/// A node of the tree of windows: a window (with `view`) or a split (with
/// `children`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LayoutNode {
    /// The view of a window. A split has none.
    #[serde(default)]
    pub view: Option<String>,
    /// The id of a window.
    #[serde(default)]
    pub win: Option<i64>,
    /// How a split stacks its children.
    #[serde(default)]
    pub dir: Dir,
    /// The units that the node takes along its split.
    #[serde(default)]
    pub size: Option<i32>,
    /// The share of the units that are left, against the other children.
    #[serde(default)]
    pub weight: Option<f64>,
    /// The units that the node gets at least, while the room permits.
    #[serde(default)]
    pub min: Option<i32>,
    /// On a screen narrower than this, the node goes over the others along
    /// the right edge.
    #[serde(default)]
    pub float_below: Option<i32>,
    /// The node takes no room.
    #[serde(default)]
    pub hidden: bool,
    /// The part of the room that the view of a window asks for.
    #[serde(default)]
    pub share: Share,
    /// On a screen with fewer rows than this, the window gives its rows to
    /// the other windows of its column.
    #[serde(default)]
    pub hide_below: Option<i32>,
    /// The view of the window tells the rows that it needs at a width.
    #[serde(default)]
    pub fits: bool,
    /// The children of a split, in order.
    #[serde(default)]
    pub children: Vec<LayoutNode>,
}

/// A row along the bottom of each tab: the status line or the command line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LayoutBar {
    /// The view of the row.
    pub view: String,
    /// Its height.
    pub size: i32,
    /// The row takes no room.
    #[serde(default)]
    pub hidden: bool,
}

/// What a screen shows: the tree of windows of the current tab, the rows
/// along the bottom, and the tab line along the top.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScreenLayout {
    pub root: LayoutNode,
    #[serde(default)]
    pub bars: Vec<LayoutBar>,
    /// The screen has a tab line along the top.
    #[serde(default)]
    pub tabline: bool,
}

/// What a window has along its edge: a rule along its left edge, or a box
/// around it (a window that floats over the others).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema), schemars(rename = "WindowEdge"))]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Rule,
    Box,
}

/// A window, or a row along the bottom, where it is on the screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct PlacedWindow {
    /// The number of its node in a walk of the tree from the root (the root
    /// is 0, then each child before the next sibling). None for a row
    /// along the bottom.
    pub node: Option<usize>,
    /// The view of the window.
    pub view: String,
    /// The id of the window. None for a row along the bottom.
    pub win: Option<i64>,
    /// The column of its left edge.
    pub x: i32,
    /// The row of its top edge.
    pub y: i32,
    /// Its width.
    pub w: i32,
    /// Its height.
    pub h: i32,
    /// What it has along its edge, in its own area: a rule in its left
    /// column, or a box around it.
    pub edge: Option<Edge>,
}

/// Where a node of the tree is, by its number (see [`PlacedWindow::node`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct PlacedNode {
    pub node: usize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A border between two children `a` and `b` of the split `node`: `h` a
/// rule between windows side by side, which goes down from `(x, y)`, or `v`
/// the top row of a window under another, which goes right from `(x, y)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct PlacedBorder {
    pub node: usize,
    pub a: usize,
    pub b: usize,
    pub dir: Dir,
    pub x: i32,
    pub y: i32,
    pub length: i32,
}

/// Where each window, node and border is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct Placement {
    /// The windows in the order of the screen: the tree, then the rows
    /// along the bottom, then the windows that float.
    pub windows: Vec<PlacedWindow>,
    pub nodes: Vec<PlacedNode>,
    pub borders: Vec<PlacedBorder>,
    /// The screen has a tab line in its top row.
    pub tabline: bool,
}

/// The rectangle that a node gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// A node of the tree with its number, what it holds, and what is known of
/// it before the layout: whether it shows and the share of its windows.
struct Flat<'a> {
    node: &'a LayoutNode,
    children: Vec<usize>,
    shown: bool,
    share: Share,
}

/// One layout: the nodes in the order of their numbers, and the result.
/// `fit` gives the rows that the view of the window number `node` needs at
/// a width, for a window with `fits` (none: no need).
struct Layout<'a, F> {
    nodes: Vec<Flat<'a>>,
    fit: F,
    out: Placement,
    floating: Vec<usize>,
}

/// The size of a screen that has no limit: nothing floats and nothing hides.
const NO_LIMIT: f64 = f64::INFINITY;

impl<'a, F: FnMut(usize, i32) -> Option<i32>> Layout<'a, F> {
    fn new(root: &'a LayoutNode, fit: F) -> Self {
        let mut layout = Layout { nodes: Vec::new(), fit, out: Placement::default(), floating: Vec::new() };
        layout.flatten(root);
        layout
    }

    /// Add `node` and the nodes under it, and give its number.
    fn flatten(&mut self, node: &'a LayoutNode) -> usize {
        let index = self.nodes.len();
        self.nodes.push(Flat { node, children: Vec::new(), shown: false, share: node.share });
        let children: Vec<usize> = node.children.iter().map(|child| self.flatten(child)).collect();
        let shown = !node.hidden && (node.view.is_some() || children.iter().any(|&c| self.nodes[c].shown));
        let share = if node.view.is_some() { node.share } else { self.windows_share(&children) };
        let flat = &mut self.nodes[index];
        flat.children = children;
        flat.shown = shown;
        flat.share = share;
        index
    }

    /// The share of the windows under a split that are not hidden: the
    /// largest `column` and `least`, the smallest `most`.
    fn windows_share(&self, children: &[usize]) -> Share {
        let mut out = Share::default();
        let mut stack: Vec<usize> = children.to_vec();
        while let Some(index) = stack.pop() {
            let flat = &self.nodes[index];
            if flat.node.view.is_none() {
                stack.extend(&flat.children);
                continue;
            }
            if flat.node.hidden {
                continue;
            }
            let own = flat.node.share;
            out.column = larger(out.column, own.column);
            out.least = larger(out.least, own.least);
            out.most = match (out.most, own.most) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        out
    }

    fn place(&mut self, index: usize, area: Area, edge: Option<Edge>, screen: (f64, f64)) {
        let Area { x, y, w, h } = area;
        self.out.nodes.push(PlacedNode { node: index, x, y, w, h });
        let node = self.nodes[index].node;
        if let Some(view) = &node.view {
            self.out.windows.push(PlacedWindow { node: Some(index), view: view.clone(), win: node.win, x, y, w, h, edge });
            return;
        }
        let vertical = node.dir == Dir::V;
        let total = if vertical { h } else { w };
        let mut children = Vec::new();
        for &child in &self.nodes[index].children {
            if !self.nodes[child].shown || (vertical && self.too_short(child, screen.1, index)) {
                continue;
            }
            match self.nodes[child].node.float_below {
                Some(below) if screen.0 < f64::from(below) => self.floating.push(child),
                _ => children.push(child),
            }
        }
        let mut sizes = self.shares(&children, total);
        self.limit_shares(&children, &mut sizes, total, vertical, w);
        let mut pos = 0;
        for (i, &child) in children.iter().enumerate() {
            let size = sizes[i].min(total - pos).max(0);
            if vertical {
                if i > 0 {
                    self.border(index, children[i - 1], child, Dir::V, (x, y + pos), w);
                }
                self.place(child, Area { x, y: y + pos, w, h: size }, edge, screen);
            } else {
                if i > 0 {
                    self.border(index, children[i - 1], child, Dir::H, (x + pos, y), h);
                }
                let rule = (i > 0 || edge.is_some()).then_some(Edge::Rule);
                self.place(child, Area { x: x + pos, y, w: size, h }, rule, screen);
            }
            pos += size;
        }
    }

    fn border(&mut self, node: usize, a: usize, b: usize, dir: Dir, (x, y): (i32, i32), length: i32) {
        self.out.borders.push(PlacedBorder { node, a, b, dir, x, y, length });
    }

    /// Whether the window `child` of the column `stack` gives its rows to
    /// the other windows: its view has a `hide_below` over the `rows` of
    /// the screen, and another window of the column shows.
    fn too_short(&self, child: usize, rows: f64, stack: usize) -> bool {
        let node = self.nodes[child].node;
        let short = node.view.is_some() && node.hide_below.is_some_and(|below| rows < f64::from(below));
        short && self.nodes[stack].children.iter().any(|&other| other != child && self.nodes[other].shown)
    }

    /// The sizes of `children` along a split of `total` units: a child with
    /// a size gets it, the rest share what is left by weight. A child under
    /// its `min` gets that much, and the others share again. When no child
    /// shares, the last one takes what is left.
    fn shares(&self, children: &[usize], total: i32) -> Vec<i32> {
        let node = |i: usize| self.nodes[children[i]].node;
        let flexible = children.iter().any(|&c| self.nodes[c].node.size.is_none());
        let grow = (!flexible).then(|| children.len().wrapping_sub(1));
        let size_of = |i: usize| if Some(i) == grow { None } else { node(i).size };
        let fixed: i32 = (0..children.len()).filter_map(size_of).sum();
        let spare = (total - fixed).max(0);
        let mut sizes: Vec<Option<i32>> = vec![None; children.len()];
        for _ in 0..children.len() {
            let mut weights = 0.0;
            let mut left = spare;
            for (i, slot) in sizes.iter_mut().enumerate() {
                if let Some(size) = size_of(i) {
                    *slot = Some(size);
                } else if let Some(size) = *slot {
                    left -= size;
                } else {
                    weights += weight(node(i));
                }
            }
            let open: Vec<usize> = (0..children.len()).filter(|&i| size_of(i).is_none() && sizes[i].is_none()).collect();
            let cut = |seen: f64| floor_units(f64::from(left) * seen / weights);
            let mut seen = 0.0;
            let mut grew = false;
            for &i in &open {
                let before = cut(seen);
                seen += weight(node(i));
                let size = cut(seen) - before;
                if let Some(min) = node(i).min
                    && size < min
                {
                    sizes[i] = Some(min.min(spare));
                    grew = true;
                    break;
                }
            }
            if !grew {
                seen = 0.0;
                for &i in &open {
                    let before = cut(seen);
                    seen += weight(node(i));
                    sizes[i] = Some(cut(seen) - before);
                }
                break;
            }
        }
        sizes.into_iter().map(|size| size.unwrap_or(0)).collect()
    }

    /// Where views share a split, the weights and the sizes of the windows
    /// beside a view can leave it too little room. The `share` of each
    /// child, and the rows that a window with `fits` needs, move units
    /// between the children.
    fn limit_shares(&mut self, children: &[usize], sizes: &mut [i32], total: i32, vertical: bool, width: i32) {
        let flexible: Vec<usize> = (0..children.len()).filter(|&i| self.nodes[children[i]].node.size.is_none()).collect();
        let part = |of: f64| floor_units(f64::from(total) * of + 1e-9);
        if flexible.len() >= 3 {
            for &i in &flexible {
                if let Some(most) = self.nodes[children[i]].share.most {
                    let cap = part(most);
                    if sizes[i] > cap {
                        sizes[i] -= self.spread(children, sizes, &others(i, &flexible), sizes[i] - cap);
                    }
                }
            }
            for &i in &flexible {
                if let Some(least) = self.nodes[children[i]].share.least {
                    let want = part(least);
                    if sizes[i] < want {
                        sizes[i] += self.spread(children, sizes, &others(i, &flexible), sizes[i] - want);
                    }
                }
            }
        }
        if !vertical || children.len() < 2 {
            return;
        }
        for i in 0..children.len() {
            let node = self.nodes[children[i]].node;
            if !(node.fits && node.view.is_some()) {
                continue;
            }
            let Some(want) = (self.fit)(children[i], width) else { continue };
            if want < sizes[i] {
                sizes[i] -= self.spread(children, sizes, &others(i, &flexible), sizes[i] - want);
            } else if want > sizes[i] {
                let every: Vec<usize> = (0..children.len()).filter(|&j| j != i).collect();
                sizes[i] += self.spread(children, sizes, &every, sizes[i] - want);
            }
        }
        for i in 0..children.len() {
            let Some(column) = self.nodes[children[i]].share.column else { continue };
            let want = part(column);
            if sizes[i] >= want {
                continue;
            }
            let fixed: Vec<usize> = (0..children.len()).filter(|&j| j != i && self.nodes[children[j]].node.size.is_some()).collect();
            let mut need = want - sizes[i];
            need -= self.spread(children, sizes, &others(i, &flexible), -need);
            if need > 0 {
                need -= self.spread(children, sizes, &fixed, -need);
            }
            sizes[i] = want - need;
        }
    }

    /// Move `amount` units between the children at `at`: a positive amount
    /// goes to them in proportion to their sizes, a negative one comes from
    /// them in proportion to what each can give (down to its `min`, else
    /// one). Gives how many units moved.
    fn spread(&self, children: &[usize], sizes: &mut [i32], at: &[usize], amount: i32) -> i32 {
        let room: Vec<i64> = at
            .iter()
            .map(|&j| {
                let min = self.nodes[children[j]].node.min.unwrap_or(1);
                i64::from(if amount > 0 { sizes[j] } else { (sizes[j] - min).max(0) })
            })
            .collect();
        let sum: i64 = room.iter().sum();
        let moved = if amount > 0 { i64::from(amount) } else { i64::from(-amount).min(sum) };
        if sum == 0 || moved == 0 {
            return 0;
        }
        let sign = if amount > 0 { 1 } else { -1 };
        let (mut seen, mut given) = (0, 0);
        for (&j, room) in at.iter().zip(room) {
            seen += room;
            let upto = moved * seen / sum;
            sizes[j] += sign * units(upto - given);
            given = upto;
        }
        units(moved)
    }
}

/// The whole units under `value`, held in the range of `i32`. A value that
/// is not a number gives 0.
#[expect(clippy::cast_possible_truncation, reason = "the value is floored and clamped to the range of i32 first")]
pub(crate) fn floor_units(value: f64) -> i32 {
    if value.is_nan() {
        return 0;
    }
    value.floor().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// A count of units in `i64`, held in the range of `i32`. A share of an
/// `i32` amount always fits.
fn units(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

fn weight(node: &LayoutNode) -> f64 {
    node.weight.unwrap_or(1.0)
}

fn larger(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// The indexes of `list` other than `i`.
fn others(i: usize, list: &[usize]) -> Vec<usize> {
    list.iter().copied().filter(|&j| j != i).collect()
}

/// Lay the tree `root` out over a rectangle, in any unit (a graphical
/// frontend's pixels): no window floats and none gives its rows away.
pub fn place(root: &LayoutNode, x: i32, y: i32, w: i32, h: i32, fit: impl FnMut(usize, i32) -> Option<i32>) -> Placement {
    let mut layout = Layout::new(root, fit);
    layout.place(0, Area { x, y, w, h }, None, (NO_LIMIT, NO_LIMIT));
    layout.out
}

/// Lay a screen of `width` by `height` cells out: the tab line along the
/// top, the rows along the bottom, the tree in the room between them, and
/// the windows that float along the right edge, each in a box.
pub fn arrange(screen: &ScreenLayout, width: i32, height: i32, fit: impl FnMut(usize, i32) -> Option<i32>) -> Placement {
    let top = i32::from(screen.tabline);
    let below: i32 = screen.bars.iter().filter(|bar| !bar.hidden).map(|bar| bar.size).sum();
    let room = (height - top - below).max(0);
    let mut layout = Layout::new(&screen.root, fit);
    layout.place(0, Area { x: 0, y: top, w: width, h: room }, None, (f64::from(width), f64::from(height)));
    let mut y = top + room;
    for bar in screen.bars.iter().filter(|bar| !bar.hidden) {
        let h = bar.size.min(height - y).max(0);
        layout.out.windows.push(PlacedWindow { node: None, view: bar.view.clone(), win: None, x: 0, y, w: width, h, edge: None });
        y += h;
    }
    for index in std::mem::take(&mut layout.floating) {
        let node = layout.nodes[index].node;
        let w = node.size.unwrap_or(40).min(width - 4);
        let h = (height - top - 2).max(1);
        let first = layout.out.windows.len();
        layout.place(index, Area { x: width - w, y: top, w, h }, None, (NO_LIMIT, NO_LIMIT));
        for window in &mut layout.out.windows[first..] {
            window.edge = Some(Edge::Box);
        }
    }
    layout.out.tabline = screen.tabline;
    layout.out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(view: &str) -> LayoutNode {
        LayoutNode { view: Some(view.into()), ..LayoutNode::default() }
    }

    fn split(dir: Dir, children: Vec<LayoutNode>) -> LayoutNode {
        LayoutNode { dir, children, ..LayoutNode::default() }
    }

    /// Each window as `view x y w h`, with ` rule` or ` box` for its edge.
    fn windows(placement: &Placement) -> Vec<String> {
        placement
            .windows
            .iter()
            .map(|w| {
                let edge = match w.edge {
                    Some(Edge::Rule) => " rule",
                    Some(Edge::Box) => " box",
                    None => "",
                };
                format!("{} {} {} {} {}{edge}", w.view, w.x, w.y, w.w, w.h)
            })
            .collect()
    }

    fn no_fit(_: usize, _: i32) -> Option<i32> {
        None
    }

    #[test]
    fn windows_side_by_side_share_the_columns_and_the_second_has_a_rule() {
        let root = split(Dir::H, vec![leaf("a"), leaf("b")]);
        let placed = place(&root, 0, 0, 81, 20, no_fit);
        assert_eq!(windows(&placed), ["a 0 0 40 20", "b 40 0 41 20 rule"]);
        assert_eq!(placed.borders, [PlacedBorder { node: 0, a: 1, b: 2, dir: Dir::H, x: 40, y: 0, length: 20 }]);
        assert_eq!(placed.nodes[0], PlacedNode { node: 0, x: 0, y: 0, w: 81, h: 20 });
    }

    #[test]
    fn of_three_windows_one_takes_at_most_its_most_and_one_at_least_its_least() {
        let a = LayoutNode { share: Share { most: Some(0.2), ..Share::default() }, ..leaf("a") };
        let c = LayoutNode { share: Share { least: Some(0.5), ..Share::default() }, ..leaf("c") };
        let placed = place(&split(Dir::H, vec![a, leaf("b"), c]), 0, 0, 90, 10, no_fit);
        assert_eq!(windows(&placed), ["a 0 0 16 10", "b 16 0 29 10 rule", "c 45 0 45 10 rule"]);
        let two = place(&split(Dir::H, vec![LayoutNode { share: Share { most: Some(0.2), ..Share::default() }, ..leaf("a") }, leaf("b")]), 0, 0, 90, 10, no_fit);
        assert_eq!(windows(&two), ["a 0 0 45 10", "b 45 0 45 10 rule"], "two windows do not limit their shares");
    }

    #[test]
    fn a_window_under_its_min_gets_the_min_and_the_others_share_again() {
        let a = LayoutNode { size: Some(10), ..leaf("a") };
        let c = LayoutNode { min: Some(15), ..leaf("c") };
        let root = split(Dir::V, vec![a, leaf("b"), c]);
        let placed = place(&root, 0, 0, 50, 30, no_fit);
        assert_eq!(windows(&placed), ["a 0 0 50 10", "b 0 10 50 5", "c 0 15 50 15"]);
    }

    #[test]
    fn when_each_window_has_a_size_the_last_takes_what_is_left() {
        let a = LayoutNode { size: Some(5), ..leaf("a") };
        let b = LayoutNode { size: Some(5), ..leaf("b") };
        let placed = place(&split(Dir::V, vec![a, b]), 0, 0, 10, 20, no_fit);
        assert_eq!(windows(&placed), ["a 0 0 10 5", "b 0 5 10 15"]);
    }

    #[test]
    fn a_hidden_window_takes_no_room() {
        let b = LayoutNode { hidden: true, ..leaf("b") };
        let placed = place(&split(Dir::H, vec![leaf("a"), b]), 0, 0, 30, 10, no_fit);
        assert_eq!(windows(&placed), ["a 0 0 30 10"]);
    }

    #[test]
    fn on_a_narrow_screen_a_panel_floats_in_a_box_along_the_right_edge() {
        let devices = LayoutNode { size: Some(40), float_below: Some(80), ..leaf("devices") };
        let screen = ScreenLayout {
            root: split(Dir::H, vec![leaf("arrange"), devices]),
            bars: vec![LayoutBar { view: "status".into(), size: 1, hidden: false }],
            tabline: true,
        };
        let narrow = arrange(&screen, 70, 24, no_fit);
        assert_eq!(windows(&narrow), ["arrange 0 1 70 22", "status 0 23 70 1", "devices 30 1 40 21 box"]);
        assert!(narrow.tabline);
        let wide = arrange(&screen, 100, 24, no_fit);
        assert_eq!(windows(&wide), ["arrange 0 1 60 22", "devices 60 1 40 22 rule", "status 0 23 100 1"]);
    }

    #[test]
    fn on_a_short_screen_a_window_with_hide_below_gives_its_rows_away() {
        let inspector = LayoutNode { hide_below: Some(30), ..leaf("inspector") };
        let screen = ScreenLayout { root: split(Dir::V, vec![leaf("devices"), inspector]), bars: vec![], tabline: false };
        assert_eq!(windows(&arrange(&screen, 40, 24, no_fit)), ["devices 0 0 40 24"]);
        assert_eq!(windows(&arrange(&screen, 40, 30, no_fit)), ["devices 0 0 40 15", "inspector 0 15 40 15"]);
    }

    #[test]
    fn a_window_that_fits_its_rows_gets_them_at_the_width_of_its_column() {
        let devices = LayoutNode { fits: true, ..leaf("devices") };
        let root = split(Dir::V, vec![leaf("arrange"), devices]);
        let mut asked = Vec::new();
        let placed = place(&root, 0, 0, 44, 30, |node, width| {
            asked.push((node, width));
            Some(6)
        });
        assert_eq!(windows(&placed), ["arrange 0 0 44 24", "devices 0 24 44 6"]);
        assert_eq!(asked, [(2, 44)]);
    }

    #[test]
    fn a_column_share_takes_rows_from_a_window_with_a_size_down_to_its_min() {
        let a = LayoutNode { size: Some(20), min: Some(3), ..leaf("a") };
        let b = LayoutNode { share: Share { column: Some(0.5), ..Share::default() }, ..leaf("b") };
        let placed = place(&split(Dir::V, vec![a, b]), 0, 0, 10, 30, no_fit);
        assert_eq!(windows(&placed), ["a 0 0 10 15", "b 0 15 10 15"]);
    }
}
