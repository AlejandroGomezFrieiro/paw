//! A surface: what a view draws itself when a description cannot give it
//! (the staff of a score, the pitch curves of a singer, the cards of a
//! graph). It is a fragment of a scene, with a box for each object that a
//! cursor or a pointer can reach. The kernel keeps the surface, and
//! scrolls it, cuts it to the window and draws the cursor and the
//! selection over it. The code of the view makes a surface again only when
//! its data changes.
//!
//! The functions here have no state, so that the kernel, the window and a
//! WebAssembly extension use the same ones: [`Surface::check`], the index
//! of the boxes ([`BoxIndex`]) with its motions and its hit test, and the
//! change of a surface into cells ([`Lowered`]).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::cells::{Cells, Rect, Style};
use crate::{Kind, Map, Node, Plane, Scene, Units};

/// The most boxes that a surface can have.
pub const MAX_BOXES: usize = 65_536;

/// The most nodes that a surface can have.
pub const MAX_NODES: usize = 262_144;

/// The most links that a surface can have.
pub const MAX_LINKS: usize = 262_144;

/// The drawing of a surface and its boxes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Surface {
    /// The size in cell units.
    pub size: [f32; 2],
    /// The axes of the view when the surface uses its plane: then the
    /// rectangles of the nodes and the boxes are in the domain of the
    /// plane (beats along x, and pitch or rows along y).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane: Option<Plane>,
    /// The keys of the nodes at the top that scroll, in the order of
    /// drawing.
    #[serde(default)]
    pub root: Vec<String>,
    /// The keys of the nodes at the top that do not scroll (a title bar),
    /// drawn after `root`, in cells of the window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned: Vec<String>,
    /// The nodes of the drawing, each with the keys of its kids.
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// The rectangle of the window where the part that scrolls shows, in
    /// cells of the window. The whole window when it is not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<Units>,
    /// Where the kernel writes the `info` of the box of the cursor, in
    /// cells of the window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<InfoSlot>,
    /// The boxes in the order of the page: the only order of the motions.
    #[serde(default)]
    pub boxes: Vec<SurfaceBox>,
    /// The links between boxes (the wires of a graph).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<SurfaceLink>,
    /// The id of the stop where the cursor of a window goes when the
    /// window has no cursor yet, or when the box of its cursor is gone. A
    /// cursor that has its box stays where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<u64>,
}

/// An object of a surface that a cursor or a pointer can reach: a note
/// head, a measure, a handle of a curve, a card. The first box of an id in
/// the order of the page is the stop of the id. A later box of the same id
/// is an echo: the cursor shows on it, but a motion does not stop on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SurfaceBox {
    /// The id of the object, which the view knows it by.
    pub id: u64,
    /// The kind of the object: the motions over boxes go to the next box
    /// of a kind (`note`, `rest`, `measure`).
    pub kind: String,
    /// Where the box is, in the space of the surface.
    pub rect: Units,
    /// The beat of the object, for the motions to a beat and the playhead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<f64>,
    /// The row of the object (a line of a staff, a pitch), for the motions
    /// up and down. A larger row is higher on the page, as a pitch is: a
    /// motion down goes to a smaller row. Two boxes with a row are on one
    /// row when their rows are equal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<f64>,
    /// More rectangles of the same box, in the space of the surface (a
    /// wire over many cells).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<Units>,
    /// A short text that shows in the `info` slot while the cursor is on
    /// the box, and that `K` shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<String>,
}

/// A link from one box to another, by their ids.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SurfaceLink {
    pub from: u64,
    pub to: u64,
    /// What the link is (`audio`, `master`): the motions along links can
    /// take only one kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// The place in the window where the `info` of the box of the cursor
/// shows, and its style.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct InfoSlot {
    pub rect: Units,
    /// The name of a highlight group: the slot takes the style of the
    /// group, and `style` goes over it, as for a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hl: Option<String>,
    #[serde(default, skip_serializing_if = "Style::is_plain")]
    pub style: Style,
}

/// A surface that the kernel cannot keep.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SurfaceError {
    #[error("{0} is not a finite number")]
    NotFinite(String),
    #[error("{0} has a negative size")]
    NegativeSize(String),
    #[error("a link goes from box {from} to box {to}, and no box has the id {missing}")]
    LinkWithoutBox { from: u64, to: u64, missing: u64 },
    #[error("the surface has {0} boxes, more than {MAX_BOXES}")]
    TooManyBoxes(usize),
    #[error("the surface has {0} nodes, more than {MAX_NODES}")]
    TooManyNodes(usize),
    #[error("the surface has {0} links, more than {MAX_LINKS}")]
    TooManyLinks(usize),
    #[error("two nodes have the key {0}")]
    SameKey(String),
    #[error("the root names {0}, and no node has that key")]
    RootWithoutNode(String),
    #[error("the node {node} has the kid {kid}, and no node has that key")]
    KidWithoutNode { node: String, kid: String },
    #[error("the node {0} is in two places of the drawing")]
    SharedNode(String),
}

fn rect_ok(rect: &Units, what: &dyn Fn() -> String) -> Result<(), SurfaceError> {
    if !rect.iter().all(|v| v.is_finite()) {
        return Err(SurfaceError::NotFinite(what()));
    }
    if rect[2] < 0.0 || rect[3] < 0.0 {
        return Err(SurfaceError::NegativeSize(what()));
    }
    Ok(())
}

impl Surface {
    /// The surface is one that the kernel can keep: each number is
    /// finite, no rectangle has a negative size, each link names ids with
    /// a box, and the counts are in the caps.
    ///
    /// # Errors
    ///
    /// The first fault, with the box or the node that has it.
    pub fn check(&self) -> Result<(), SurfaceError> {
        if self.boxes.len() > MAX_BOXES {
            return Err(SurfaceError::TooManyBoxes(self.boxes.len()));
        }
        if self.nodes.len() > MAX_NODES {
            return Err(SurfaceError::TooManyNodes(self.nodes.len()));
        }
        if self.links.len() > MAX_LINKS {
            return Err(SurfaceError::TooManyLinks(self.links.len()));
        }
        rect_ok(&[0.0, 0.0, self.size[0], self.size[1]], &|| "the size".into())?;
        if let Some(plane) = &self.plane {
            let axes = [plane.x.from, plane.x.per, plane.y.from, plane.y.per];
            if !axes.iter().all(|v| v.is_finite()) {
                return Err(SurfaceError::NotFinite("an axis of the plane".into()));
            }
        }
        if let Some(viewport) = &self.viewport {
            rect_ok(viewport, &|| "the viewport".into())?;
        }
        if let Some(info) = &self.info {
            rect_ok(&info.rect, &|| "the info slot".into())?;
        }
        for node in &self.nodes {
            rect_ok(&node.rect, &|| format!("the node {}", node.key))?;
            if let Some(clip) = &node.clip {
                rect_ok(clip, &|| format!("the clip of the node {}", node.key))?;
            }
        }
        for b in &self.boxes {
            let what = || format!("the box {}", b.id);
            for rect in std::iter::once(&b.rect).chain(&b.more) {
                rect_ok(rect, &what)?;
            }
            if [b.beat, b.row].into_iter().flatten().any(|v| !v.is_finite()) {
                return Err(SurfaceError::NotFinite(what()));
            }
        }
        self.check_tree()?;
        let ids: HashSet<u64> = self.boxes.iter().map(|b| b.id).collect();
        for link in &self.links {
            if let Some(&missing) = [link.from, link.to].iter().find(|id| !ids.contains(id)) {
                return Err(SurfaceError::LinkWithoutBox { from: link.from, to: link.to, missing });
            }
        }
        Ok(())
    }

    /// Each node has its own key, each kid is a node, and each node is in
    /// one place of the drawing at most: so a drawing costs one visit of
    /// each node.
    fn check_tree(&self) -> Result<(), SurfaceError> {
        let mut keys = HashSet::with_capacity(self.nodes.len());
        for node in &self.nodes {
            if !keys.insert(node.key.as_str()) {
                return Err(SurfaceError::SameKey(node.key.clone()));
            }
        }
        let mut placed = HashSet::with_capacity(self.nodes.len());
        let kids = self.nodes.iter().flat_map(|node| node.kids.iter().map(move |kid| (Some(node), kid)));
        let roots = self.root.iter().chain(&self.pinned).map(|key| (None, key));
        for (parent, key) in roots.chain(kids) {
            if !keys.contains(key.as_str()) {
                return Err(match parent {
                    Some(node) => SurfaceError::KidWithoutNode { node: node.key.clone(), kid: key.clone() },
                    None => SurfaceError::RootWithoutNode(key.clone()),
                });
            }
            if !placed.insert(key.as_str()) {
                return Err(SurfaceError::SharedNode(key.clone()));
            }
        }
        Ok(())
    }

    /// How the space of the boxes maps to the cell units of the surface.
    fn space(&self) -> Map {
        match &self.plane {
            Some(plane) => Map::UNITS.inside(&Node::new("", Kind::Plane(plane.clone()), [0.0, 0.0, self.size[0], self.size[1]])),
            None => Map::UNITS,
        }
    }

    /// The rectangle of the viewport in a window of `window` cells.
    pub fn viewport_in(&self, window: [f32; 2]) -> Units {
        self.viewport.unwrap_or([0.0, 0.0, window[0], window[1]])
    }

    /// The box of the stop `id`.
    pub fn stop(&self, id: u64) -> Option<&SurfaceBox> {
        self.boxes.iter().find(|b| b.id == id)
    }
}

/// A motion over the stops of a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// The next stop in the order of the page.
    Next,
    /// The stop before in the order of the page.
    Prev,
    /// The nearest stop below.
    Down,
    /// The nearest stop above.
    Up,
    /// The nearest stop on the right.
    Right,
    /// The nearest stop on the left.
    Left,
    /// The first stop, or the stop N.
    First,
    /// The last stop, or the stop N.
    Last,
    /// The first stop on the row of the cursor.
    LineStart,
    /// The last stop on the row of the cursor.
    LineEnd,
    /// Along a link from the cursor.
    Follow,
    /// Back along a link to the cursor.
    Back,
    /// Back along the links until no link goes on.
    PathStart,
    /// Along the links until no link goes on.
    PathEnd,
    /// The stop at a beat on the row of the cursor.
    At(f64),
}

/// What a motion takes: the boxes of some kinds, the links of one kind.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Only<'a> {
    /// One kind, or kinds joined by `|` (`card|send`).
    pub kind: Option<&'a str>,
    pub link: Option<&'a str>,
    /// A kind, or kinds joined by `|`, that a walk along the links does
    /// not go onto: when the link that it chooses leads to a box of one of
    /// them, the walk ends before it.
    pub before: Option<&'a str>,
}

impl Only<'_> {
    /// True when a box of the kind `kind` is a stop of the motion.
    fn takes(&self, kind: &str) -> bool {
        self.kind.is_none_or(|kinds| kinds.split('|').any(|one| one == kind))
    }

    /// True when a walk along the links ends before a box of the kind `kind`.
    fn ends_before(&self, kind: &str) -> bool {
        self.before.is_some_and(|kinds| kinds.split('|').any(|one| one == kind))
    }
}

/// The boxes of a surface ready for motions and hits: the stops in the
/// order of the page, and where each box is in cell units (left, top,
/// right, bottom).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxIndex {
    /// The index in `boxes` of each stop, in the order of the page.
    stops: Vec<usize>,
    /// The place in `stops` of the stop of each id.
    stop_of: HashMap<u64, usize>,
    /// Each box, by its index in `boxes`, as rectangles in cell units.
    rects: Vec<Vec<[f64; 4]>>,
    /// The links from each id, by their index in `links`, in order.
    links_from: HashMap<u64, Vec<usize>>,
    /// The links to each id, by their index in `links`, in order.
    links_to: HashMap<u64, Vec<usize>>,
}

/// A distance smaller than a thousandth of a cell is no distance.
const EPSILON: f64 = 1e-3;

impl BoxIndex {
    /// The index of the boxes of `surface`.
    pub fn new(surface: &Surface) -> Self {
        let space = surface.space();
        let mut index = Self::default();
        for (i, b) in surface.boxes.iter().enumerate() {
            index.rects.push(std::iter::once(&b.rect).chain(&b.more).map(|r| space.rect(r)).collect());
            if !index.stop_of.contains_key(&b.id) {
                index.stop_of.insert(b.id, index.stops.len());
                index.stops.push(i);
            }
        }
        for (i, link) in surface.links.iter().enumerate() {
            index.links_from.entry(link.from).or_default().push(i);
            index.links_to.entry(link.to).or_default().push(i);
        }
        index
    }

    /// The first stop of the page, if any.
    pub fn first(&self, surface: &Surface) -> Option<u64> {
        self.stops.first().map(|&i| surface.boxes[i].id)
    }

    /// True when a stop has the id `id`.
    pub fn has(&self, id: u64) -> bool {
        self.stop_of.contains_key(&id)
    }

    /// The rectangle of the stop of `id` in cell units (left, top, right,
    /// bottom).
    pub fn rect_of(&self, id: u64) -> Option<[f64; 4]> {
        let &stop = self.stop_of.get(&id)?;
        self.rects[self.stops[stop]].first().copied()
    }

    /// Each rectangle of each box of `id`, its stop and its echoes, in
    /// cell units (left, top, right, bottom).
    pub fn rects_of<'a>(&'a self, surface: &'a Surface, id: u64) -> impl Iterator<Item = [f64; 4]> + 'a {
        surface.boxes.iter().zip(&self.rects).filter(move |(b, _)| b.id == id).flat_map(|(_, rects)| rects.iter().copied())
    }

    /// The stop nearest the center of `rect` (in cell units: left, top,
    /// right, bottom): where a cursor goes when its box is gone.
    pub fn nearest_to(&self, surface: &Surface, rect: [f64; 4]) -> Option<u64> {
        let center = |r: &[f64; 4]| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
        let [x, y] = center(&rect);
        let distance = |i: usize| {
            let [cx, cy] = center(&self.rects[i][0]);
            (cx - x).powi(2) + (cy - y).powi(2)
        };
        self.stops.iter().copied().min_by(|&a, &b| distance(a).total_cmp(&distance(b))).map(|i| surface.boxes[i].id)
    }

    /// The id of the box under the point `at` in cell units of the surface:
    /// the last box of the page there, a stop or an echo.
    pub fn hit(&self, surface: &Surface, at: [f64; 2]) -> Option<u64> {
        let inside = |r: &[f64; 4]| at[0] >= r[0] && at[0] < r[2] && at[1] >= r[1] && at[1] < r[3];
        surface.boxes.iter().zip(&self.rects).rev().find(|(_, rects)| rects.iter().any(inside)).map(|(b, _)| b.id)
    }

    /// Where the motion `motion` goes `count` times (once with none) from
    /// the stop `from`, over the stops that `only` takes. With no cursor,
    /// a motion goes to the first stop (the last for [`Motion::Last`]).
    /// None when it has no stop to go to: the cursor stays.
    pub fn motion(&self, surface: &Surface, from: Option<u64>, motion: Motion, count: Option<u32>, only: Only<'_>) -> Option<u64> {
        let stops: Cow<'_, [usize]> = match only.kind {
            None => Cow::Borrowed(&self.stops),
            Some(_) => Cow::Owned(self.stops.iter().copied().filter(|&i| only.takes(&surface.boxes[i].kind)).collect()),
        };
        let walk = Walk { surface, index: self, stops: &stops, only };
        let to = match from.and_then(|id| self.stop_of.get(&id)).map(|&stop| self.stops[stop]) {
            None if motion == Motion::Last => stops.last().copied(),
            None => stops.first().copied(),
            Some(at) => walk.go(at, motion, count),
        }?;
        let id = surface.boxes[to].id;
        (Some(id) != from).then_some(id)
    }
}

/// One motion over the stops that a filter took.
struct Walk<'a> {
    surface: &'a Surface,
    index: &'a BoxIndex,
    /// The stops that the motion can go to, by their index in `boxes`, in
    /// the order of the page.
    stops: &'a [usize],
    only: Only<'a>,
}

/// The four directions of the geometric motions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Down,
    Up,
    Right,
    Left,
}

impl Walk<'_> {
    fn go(&self, at: usize, motion: Motion, count: Option<u32>) -> Option<usize> {
        let n = count.unwrap_or(1).max(1) as usize;
        let last = self.stops.len().checked_sub(1)?;
        let nth = |c: u32| (c.max(1) as usize - 1).min(last);
        match motion {
            Motion::Next => {
                let to = match self.stops.binary_search(&at) {
                    Ok(p) => p.saturating_add(n),
                    Err(p) if p > last => return None,
                    Err(p) => p.saturating_add(n - 1),
                };
                Some(self.stops[to.min(last)])
            }
            Motion::Prev => {
                let (Ok(p) | Err(p)) = self.stops.binary_search(&at);
                (p > 0).then(|| self.stops[p.saturating_sub(n)])
            }
            Motion::First => Some(self.stops[count.map_or(0, nth)]),
            Motion::Last => Some(self.stops[count.map_or(last, nth)]),
            Motion::Down => self.repeat(at, n, |from| self.nearest(from, Way::Down)),
            Motion::Up => self.repeat(at, n, |from| self.nearest(from, Way::Up)),
            Motion::Right => self.repeat(at, n, |from| self.nearest(from, Way::Right)),
            Motion::Left => self.repeat(at, n, |from| self.nearest(from, Way::Left)),
            Motion::LineStart => self.on_row(at).min_by(|&a, &b| self.left(a).total_cmp(&self.left(b))),
            Motion::LineEnd => self.on_row(at).max_by(|&a, &b| self.left(a).total_cmp(&self.left(b)).then(b.cmp(&a))),
            Motion::Follow => self.repeat(at, n, |from| self.along(from, true)),
            Motion::Back => self.repeat(at, n, |from| self.along(from, false)),
            Motion::PathEnd => self.path(at, true),
            Motion::PathStart => self.path(at, false),
            Motion::At(beat) => {
                let beat_of = |i: usize| self.surface.boxes[i].beat.unwrap_or(f64::NEG_INFINITY);
                let row: Vec<usize> = self.on_row(at).filter(|&i| self.surface.boxes[i].beat.is_some()).collect();
                let before = row.iter().copied().filter(|&i| beat_of(i) <= beat + EPSILON);
                before.max_by(|&a, &b| beat_of(a).total_cmp(&beat_of(b)).then(b.cmp(&a))).or_else(|| row.first().copied())
            }
        }
    }

    fn rect(&self, i: usize) -> [f64; 4] {
        self.index.rects[i][0]
    }

    fn left(&self, i: usize) -> f64 {
        self.rect(i)[0]
    }

    /// A motion `n` times: each from where the one before went, up to
    /// the last that found a stop. A walk that comes back to a stop goes
    /// round its cycle by arithmetic, so a large count costs no more steps
    /// than there are stops.
    fn repeat(&self, at: usize, n: usize, step: impl Fn(usize) -> Option<usize>) -> Option<usize> {
        let mut seen: HashMap<usize, usize> = HashMap::from([(at, 0)]);
        let mut path = vec![at];
        while path.len() <= n {
            let here = path[path.len() - 1];
            let Some(to) = step(here).filter(|&to| to != here) else { break };
            if let Some(&start) = seen.get(&to) {
                let end = path[start + (n - start) % (path.len() - start)];
                return (end != at).then_some(end);
            }
            seen.insert(to, path.len());
            path.push(to);
        }
        let here = path[path.len() - 1];
        (here != at).then_some(here)
    }

    /// True when the boxes `a` and `b` are on one row: the same `row`
    /// when both have one, else their rectangles cross along y.
    fn same_row(&self, a: usize, b: usize) -> bool {
        match (self.surface.boxes[a].row, self.surface.boxes[b].row) {
            (Some(ra), Some(rb)) => (ra - rb).abs() < EPSILON,
            _ => {
                let (ra, rb) = (self.rect(a), self.rect(b));
                ra[1] < rb[3] - EPSILON && rb[1] < ra[3] - EPSILON
            }
        }
    }

    /// The stops on the row of `at`, with `at` when it is a stop.
    fn on_row(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        self.stops.iter().copied().filter(move |&i| i == at || self.same_row(at, i))
    }

    /// The nearest stop from `at` in the way `way`. The stops in the beam
    /// come first: those whose extent across the way overlaps the extent
    /// across of `at`. Among them, the least distance in that way wins,
    /// then the first in the order of the page. With no stop in the beam:
    /// the least distance in that way, then the most overlap across it,
    /// then the least distance across it, then the first in the order of
    /// the page. From a box with a row, up and down go only to boxes with
    /// a row, and a stop on the same row is not up or down of it. From a
    /// box with no row, up and down read the rectangles.
    fn nearest(&self, at: usize, way: Way) -> Option<usize> {
        let from = self.rect(at);
        let row = self.surface.boxes[at].row;
        let score = |i: usize| -> Option<[f64; 3]> {
            let to = self.rect(i);
            let vertical = matches!(way, Way::Down | Way::Up);
            let along = match (way, row, self.surface.boxes[i].row) {
                (Way::Down, Some(a), Some(b)) => a - b,
                (Way::Up, Some(a), Some(b)) => b - a,
                (Way::Down | Way::Up, Some(_), None) => return None,
                (Way::Down, None, _) => to[1] - from[3],
                (Way::Up, None, _) => from[1] - to[3],
                (Way::Right, ..) => to[0] - from[2],
                (Way::Left, ..) => from[0] - to[2],
            };
            let least = if vertical && row.is_some() { EPSILON } else { -EPSILON };
            if along < least {
                return None;
            }
            let (a0, a1, b0, b1) = match way {
                Way::Down | Way::Up => (from[0], from[2], to[0], to[2]),
                Way::Right | Way::Left => (from[1], from[3], to[1], to[3]),
            };
            let overlap = (a1.min(b1) - a0.max(b0)).max(0.0);
            let across = ((a0 + a1) - (b0 + b1)).abs() / 2.0;
            Some([along.max(0.0), -overlap, across])
        };
        let order = |(a, i): &([f64; 3], usize), (b, j): &([f64; 3], usize)| {
            a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])).then(a[2].total_cmp(&b[2])).then(i.cmp(j))
        };
        let along = |(a, i): &([f64; 3], usize), (b, j): &([f64; 3], usize)| a[0].total_cmp(&b[0]).then(i.cmp(j));
        let scored: Vec<([f64; 3], usize)> = self.stops.iter().copied().filter(|&i| i != at).filter_map(|i| score(i).map(|s| (s, i))).collect();
        let in_beam = |(s, _): &&([f64; 3], usize)| -s[1] > EPSILON;
        scored.iter().filter(in_beam).min_by(|a, b| along(a, b)).or_else(|| scored.iter().min_by(|a, b| order(a, b))).map(|&(_, i)| i)
    }

    /// The stop at the other end of a link from `at` (to `at` when not
    /// `forward`): the nearest row first, then the order of the links. A
    /// box with no row of its own, as the label of a send, has the row of
    /// the box that it leads to (or comes from, when not `forward`). None
    /// when the nearest end is a box that the walk ends before.
    fn along(&self, at: usize, forward: bool) -> Option<usize> {
        let by_end = if forward { &self.index.links_from } else { &self.index.links_to };
        let ends_of = |from: usize| {
            let id = self.surface.boxes[from].id;
            by_end.get(&id).into_iter().flatten().filter_map(move |&order| {
                let link = &self.surface.links[order];
                if self.only.link.is_some_and(|kind| link.kind.as_deref() != Some(kind)) {
                    return None;
                }
                let other = if forward { link.to } else { link.from };
                Some((order, self.index.stops[*self.index.stop_of.get(&other)?]))
            })
        };
        let y = |i: usize| {
            let beyond = || ends_of(i).find_map(|(_, far)| self.surface.boxes[far].row);
            self.surface.boxes[i].row.or_else(beyond).unwrap_or_else(|| (self.rect(i)[1] + self.rect(i)[3]) / 2.0)
        };
        let here = y(at);
        let (_, to) = ends_of(at)
            .filter(|(_, i)| self.stops.binary_search(i).is_ok())
            .min_by(|(oa, a), (ob, b)| (y(*a) - here).abs().total_cmp(&(y(*b) - here).abs()).then(oa.cmp(ob)))?;
        (!self.only.ends_before(&self.surface.boxes[to].kind)).then_some(to)
    }

    /// Along the links (back along them when not `forward`) until no link
    /// goes on, or to a stop seen before. With no link from `at`: the
    /// start or the end of its row, unless the motion names a kind of link.
    fn path(&self, at: usize, forward: bool) -> Option<usize> {
        let mut seen = HashSet::from([at]);
        let mut here = at;
        while let Some(next) = self.along(here, forward) {
            if !seen.insert(next) {
                break;
            }
            here = next;
        }
        if here != at {
            return Some(here);
        }
        if self.only.link.is_some() {
            return None;
        }
        self.go(at, if forward { Motion::LineEnd } else { Motion::LineStart }, None)
    }
}

/// The scroll, in cells, that shows `rect` (left, top, right, bottom in
/// cell units of the surface) in a viewport `view` cells wide and high,
/// with the least change from `scroll`. A box larger than the viewport
/// shows its top left.
pub fn reveal(rect: [f64; 4], view: [f64; 2], scroll: [f64; 2]) -> [f64; 2] {
    let along = |lo: f64, hi: f64, size: f64, at: f64| {
        if lo < at || hi - lo > size {
            lo
        } else if hi > at + size {
            hi - size
        } else {
            at
        }
    };
    [along(rect[0], rect[2], view[0], scroll[0]).max(0.0), along(rect[1], rect[3], view[1], scroll[1]).max(0.0)]
}

/// The key of the group that scrolls, which no node of a view has.
const SCROLLED: &str = "\u{0}scrolled";

/// A surface ready to be drawn in a window of one size: its scene, with
/// the part that scrolls in one group that a scroll moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lowered {
    scene: Scene,
    viewport: Units,
    /// The nodes that name a highlight group: the key, the group and the
    /// style of the node itself, which goes over the style of the group.
    named: Vec<(String, String, Style)>,
}

impl Lowered {
    /// `surface` in a window `window` cells wide and high.
    pub fn new(surface: &Surface, window: [f32; 2]) -> Self {
        let viewport = surface.viewport_in(window);
        let mut scene = Scene::new(window);
        scene.nodes = surface.nodes.iter().map(|node| (node.key.clone(), node.clone())).collect();
        let kind = surface.plane.clone().map_or(Kind::Group, Kind::Plane);
        let mut scrolled = Node::new(SCROLLED, kind, [viewport[0], viewport[1], surface.size[0], surface.size[1]]);
        scrolled.clip = Some(viewport);
        scrolled.kids.clone_from(&surface.root);
        scene.nodes.insert(SCROLLED.into(), scrolled);
        scene.root = std::iter::once(SCROLLED.to_owned()).chain(surface.pinned.iter().cloned()).collect();
        let named = surface.nodes.iter().filter_map(|node| Some((node.key.clone(), node.hl.clone()?, node.style))).collect();
        Self { scene, viewport, named }
    }

    /// The viewport in cells of the window.
    pub fn viewport(&self) -> Units {
        self.viewport
    }

    /// The width and the height of the viewport in cells.
    pub fn view_size(&self) -> [f64; 2] {
        [f64::from(self.viewport[2]), f64::from(self.viewport[3])]
    }

    /// The cells of the window at the scroll `scroll` (in cells, x and y),
    /// over blank cells in the style `ground`. `styles` gives the style of
    /// each highlight group that a node names.
    pub fn cells(&mut self, scroll: [f64; 2], ground: Style, styles: &dyn Fn(&str) -> Style) -> Cells {
        for (key, group, own) in &self.named {
            if let Some(node) = self.scene.nodes.get_mut(key) {
                node.style = own.over(styles(group));
            }
        }
        if let Some(group) = self.scene.nodes.get_mut(SCROLLED) {
            group.rect[0] = self.viewport[0] - crate::units_of(scroll[0]);
            group.rect[1] = self.viewport[1] - crate::units_of(scroll[1]);
        }
        let (w, h) = (crate::cell_count(self.scene.size[0]), crate::cell_count(self.scene.size[1]));
        let mut cells = Cells::new(w, h);
        let all = cells.rect();
        cells.fill(all, all, Some(' '), ground);
        self.scene.draw_on(&mut cells);
        cells
    }

    /// The point `at` in cells of the window, in cell units of the
    /// surface at the scroll `scroll`. None out of the viewport.
    pub fn to_surface(&self, at: [f64; 2], scroll: [f64; 2]) -> Option<[f64; 2]> {
        let v = self.viewport.map(f64::from);
        let inside = at[0] >= v[0] && at[0] < v[0] + v[2] && at[1] >= v[1] && at[1] < v[1] + v[3];
        inside.then(|| [at[0] - v[0] + scroll[0], at[1] - v[1] + scroll[1]])
    }

    /// The cells of the window that a rectangle in cell units of the
    /// surface (left, top, right, bottom) covers at the scroll `scroll`,
    /// cut to the viewport.
    pub fn cells_of(&self, rect: [f64; 4], scroll: [f64; 2]) -> Rect {
        let v = self.viewport.map(f64::from);
        let (dx, dy) = (v[0] - scroll[0], v[1] - scroll[1]);
        let placed = crate::whole([rect[0] + dx, rect[1] + dy, rect[2] + dx, rect[3] + dy]);
        placed.intersect(&crate::whole([v[0], v[1], v[0] + v[2], v[1] + v[3]]))
    }
}
