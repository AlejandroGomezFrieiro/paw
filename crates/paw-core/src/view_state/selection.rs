//! The selection of a seat: the open set in the place that holds it, and
//! the last set of each place, for `gv`. `paw.selection` reads and writes
//! the sets. It places the things of a set of objects and grows a range up
//! to the cursor itself, because the kinds of objects and the grids of the
//! views are Lua. A change of a set is no undo step, and the project does
//! not save a set.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::WindowId;
use crate::events::SelectionChanged;
use crate::model::Id;

/// The place that holds a set: a window, the clip of an editor while
/// `paw.opt.editor_follow` is on (each window of an editor of that clip
/// shows the set), or a view with no window (a float).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SelectionPlace {
    Window(WindowId),
    Clip(Id),
    View(String),
}

/// What a set holds: stretches of time and rows, or things of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SelectionFamily {
    Ranges,
    Objects,
}

impl SelectionFamily {
    fn name(self) -> &'static str {
        match self {
            Self::Ranges => "ranges",
            Self::Objects => "objects",
        }
    }
}

/// The shape of a range: `char` a stretch of time on rows, `line` whole
/// rows, `block` a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MemberShape {
    Char,
    Line,
    Block,
}

/// What made a region: visual mode, or a text object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RegionMade {
    Selection,
    Object,
}

/// An area of the grid of a view: rows `r0` to `r1`, columns `c0` to `c1`
/// (`c1` not included). A view that places a thing on rows only gives no
/// columns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct GridRegion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<MemberShape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r0: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c0: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<RegionMade>,
}

/// A thing that a set of objects holds: its kind, its id, and the id of
/// what owns it (the clip of a note).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct ObjectRef {
    pub kind: String,
    pub id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<i64>,
}

/// A member of a set: the region that it covers and, in a set of objects,
/// the thing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct SelectionMember {
    pub region: GridRegion,
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub thing: Option<ObjectRef>,
}

/// The shape of the range that grows: `v` a stretch of time, `V` whole
/// rows, `b` a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) enum GrowShape {
    #[serde(rename = "v")]
    Time,
    #[serde(rename = "V")]
    Rows,
    #[serde(rename = "b")]
    Rectangle,
}

/// The range that grows with the cursor: its shape and its fixed end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct SelectionGrow {
    pub shape: GrowShape,
    pub row: f64,
    pub col: f64,
}

/// The text object that made the range that grows: the mapping (`key`),
/// its count, where it was asked from (`row`, `col`), where it left the
/// cursor (`at_row`, `at_col`) and where the thing ends (`finish`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct SelectionMade {
    pub key: String,
    pub count: i64,
    pub row: f64,
    pub col: f64,
    pub at_row: f64,
    pub at_col: f64,
    pub finish: f64,
}

/// A set as a place keeps it: the members that stay, in the order of the
/// view, the primary one (a place in `members`, from 1; none when the
/// range that grows is the primary member), the range that grows, and the
/// text object that made it. `row` and `col` are the cursor of the view:
/// where it was when the set closed, and while a range grows, where the
/// keys left it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct SelectionSet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    pub family: SelectionFamily,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default)]
    pub members: Vec<SelectionMember>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grow: Option<SelectionGrow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<SelectionMade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col: Option<f64>,
}

/// All of a set but its members: what most keys of visual mode change.
/// The fields are those of [`SelectionSet`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct SelectionHead {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    pub family: SelectionFamily,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grow: Option<SelectionGrow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<SelectionMade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col: Option<f64>,
}

/// A change of the members of a set: from the member at `at` (from 1),
/// `remove` members go, and the members `insert` take their place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct MemberSplice {
    pub at: u32,
    #[serde(default)]
    pub remove: u32,
    #[serde(default)]
    pub insert: Vec<SelectionMember>,
}

/// Why a change of the open set did not apply.
#[derive(Debug, PartialEq, thiserror::Error)]
pub(crate) enum ChangeError {
    #[error("no set is open in this place")]
    NotOpen,
    #[error("the members {at} to {end} are not in a set of {len}")]
    OutOfSet { at: u32, end: u32, len: usize },
}

impl SelectionSet {
    /// Take the fields of `head`; the members stay.
    fn set_head(&mut self, head: SelectionHead) {
        let SelectionHead { view, family, kind, primary, grow, made, row, col } = head;
        (self.view, self.family, self.kind, self.primary) = (view, family, kind, primary);
        (self.grow, self.made, self.row, self.col) = (grow, made, row, col);
    }

    /// Change the members by `splice`.
    fn splice(&mut self, splice: MemberSplice) -> Result<(), ChangeError> {
        let MemberSplice { at, remove, insert } = splice;
        let start = usize::try_from(at).unwrap_or(usize::MAX).wrapping_sub(1);
        let end = start.checked_add(usize::try_from(remove).unwrap_or(usize::MAX));
        match end {
            Some(end) if start <= self.members.len() && end <= self.members.len() => {
                self.members.splice(start..end, insert);
                Ok(())
            }
            _ => Err(ChangeError::OutOfSet { at, end: at.saturating_add(remove).saturating_sub(1), len: self.members.len() }),
        }
    }

    /// The number of members, the range that grows with them.
    fn count(&self) -> u32 {
        let members = u32::try_from(self.members.len()).unwrap_or(u32::MAX);
        members.saturating_add(u32::from(self.grow.is_some()))
    }
}

/// The cursor of the view with the keys: its name, and the row and the
/// column of the cursor in its grid.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewCursor<'a> {
    pub view: &'a str,
    pub row: f64,
    pub col: f64,
}

/// What closing the open set did: the column of the fixed end of the
/// range that grew, and whether the set became the last set of its place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Closed {
    pub fixed: Option<f64>,
    pub kept: bool,
}

/// A set and the place that holds it.
type Placed = (SelectionPlace, SelectionSet);

/// The sets of one seat.
#[derive(Debug, Default)]
pub(crate) struct Selections {
    open: Option<Placed>,
    last: HashMap<SelectionPlace, SelectionSet>,
    /// A number that goes up at each change of the open set.
    version: u64,
    /// The `version` that Lua was last told of, and what it was told: the
    /// place, the view and the family of the open set.
    told: (u64, Option<Told>),
}

/// What `selection.changed` told of an open set.
#[derive(Debug, Clone)]
struct Told {
    place: SelectionPlace,
    view: Option<String>,
    family: SelectionFamily,
}

impl Selections {
    /// The open set, in any place.
    pub(crate) fn open_set(&self) -> Option<&SelectionSet> {
        self.open.as_ref().map(|(_, set)| set)
    }

    /// The open set, when `place` holds it.
    pub(crate) fn open_at(&self, place: &SelectionPlace) -> Option<&SelectionSet> {
        self.open.as_ref().filter(|(at, _)| at == place).map(|(_, set)| set)
    }

    /// Make `set` the open set, in `place`. A set open in another place
    /// closes and is not kept.
    pub(crate) fn open(&mut self, place: SelectionPlace, set: SelectionSet) {
        self.open = Some((place, set));
        self.version += 1;
    }

    /// Change the open set of `place`: its members by `splice`, then all
    /// but its members to `head`.
    pub(crate) fn change(&mut self, place: &SelectionPlace, head: SelectionHead, splice: Option<MemberSplice>) -> Result<(), ChangeError> {
        let Some((_, set)) = self.open.as_mut().filter(|(at, _)| at == place) else {
            return Err(ChangeError::NotOpen);
        };
        if let Some(splice) = splice {
            set.splice(splice)?;
        }
        set.set_head(head);
        self.version += 1;
        Ok(())
    }

    /// Keep the open set of `place` as its last set too, for `gv` after a
    /// key that puts another set in its place. Gives whether `place` has an
    /// open set.
    pub(crate) fn keep(&mut self, place: &SelectionPlace) -> bool {
        let Some(set) = self.open_at(place).cloned() else {
            return false;
        };
        self.last.insert(place.clone(), set);
        true
    }

    /// Close the open set without keeping it, when `place` holds it. Gives
    /// whether a set closed.
    pub(crate) fn clear(&mut self, place: &SelectionPlace) -> bool {
        let held = self.open_at(place).is_some();
        if held {
            self.open = None;
            self.version += 1;
        }
        held
    }

    /// Close the open set. With the cursor of its view (`cursor`, the
    /// cursor of the view with the keys), the set becomes the last set of
    /// its place, with the cursor in it. Without it, the set stays only when
    /// no range grows.
    pub(crate) fn close(&mut self, cursor: Option<ViewCursor<'_>>) -> Closed {
        let Some((place, mut set)) = self.open.take() else {
            return Closed::default();
        };
        self.version += 1;
        let closed = match cursor.filter(|cursor| set.view.as_deref() == Some(cursor.view)) {
            Some(ViewCursor { row, col, .. }) => {
                set.row = Some(row);
                set.col = Some(col);
                Closed { fixed: set.grow.map(|grow| grow.col), kept: true }
            }
            None => Closed { fixed: None, kept: set.grow.is_none() },
        };
        if closed.kept {
            self.last.insert(place, set);
        }
        closed
    }

    /// Open the last set of `place` again, with all but its members from
    /// `head`. With `swap`, the open set of `place` becomes its last set,
    /// as `gv` in visual mode does. Gives whether `place` has a last set.
    pub(crate) fn restore(&mut self, place: &SelectionPlace, head: SelectionHead, swap: bool) -> bool {
        let Some(mut set) = (if swap { self.last.remove(place) } else { self.last.get(place).cloned() }) else {
            return false;
        };
        set.set_head(head);
        let was = self.open.replace((place.clone(), set));
        if let Some((at, open)) = was.filter(|(at, _)| swap && at == place) {
            self.last.insert(at, open);
        }
        self.version += 1;
        true
    }

    /// The last set of `place`, for `gv`.
    pub(crate) fn last(&self, place: &SelectionPlace) -> Option<&SelectionSet> {
        self.last.get(place)
    }

    /// Make `set` the last set of `place`, or forget it.
    pub(crate) fn set_last(&mut self, place: SelectionPlace, set: Option<SelectionSet>) {
        match set {
            Some(set) => {
                self.last.insert(place, set);
            }
            None => {
                self.last.remove(&place);
            }
        }
    }

    /// Give the open set of ranges of `place` a range that grows in the
    /// shape `shape`: the range that grows takes the shape and forgets the
    /// text object that made it, or a new range starts at the cursor
    /// (`row`, `col`) when none grows. Gives false when `place` holds no
    /// open set of ranges (`paw.selection.start`).
    pub(crate) fn grow(&mut self, place: &SelectionPlace, shape: GrowShape, row: f64, col: f64) -> bool {
        let Some((_, set)) = self.open.as_mut().filter(|(at, set)| at == place && set.family == SelectionFamily::Ranges) else {
            return false;
        };
        match &mut set.grow {
            Some(grow) => {
                grow.shape = shape;
                set.made = None;
            }
            None => set.grow = Some(SelectionGrow { shape, row, col }),
        }
        self.version += 1;
        true
    }

    /// Keep where the keys left the cursor in the open set, while a range
    /// of it grows. Gives whether the set changed.
    pub(crate) fn follow(&mut self, row: f64, col: f64) -> bool {
        let Some((_, set)) = self.open.as_mut().filter(|(_, set)| set.grow.is_some()) else {
            return false;
        };
        let changed = set.row != Some(row) || set.col != Some(col);
        set.row = Some(row);
        set.col = Some(col);
        self.version += u64::from(changed);
        changed
    }

    /// Forget the sets of the windows: a new Lua state numbers its windows
    /// again. The sets of the clips and of the views stay.
    pub(crate) fn forget_windows(&mut self) {
        let window = |place: &SelectionPlace| matches!(place, SelectionPlace::Window(_));
        if self.open.as_ref().is_some_and(|(place, _)| window(place)) {
            self.open = None;
            self.version += 1;
        }
        self.last.retain(|place, _| !window(place));
    }

    /// Forget every set: another project opened, and the things are gone.
    pub(crate) fn forget(&mut self) {
        if self.open.take().is_some() {
            self.version += 1;
        }
        self.last.clear();
    }

    /// The change of the open set since Lua was last told, and Lua is told
    /// now: the open set, or the set that closed with a count of 0.
    pub(crate) fn tell(&mut self, seat: u64) -> Option<SelectionChanged> {
        if self.told.0 == self.version {
            return None;
        }
        let now = self.open.as_ref().map(|(place, set)| Told { place: place.clone(), view: set.view.clone(), family: set.family });
        let count = self.open.as_ref().map_or(0, |(_, set)| set.count());
        let (_, was) = std::mem::replace(&mut self.told, (self.version, now.clone()));
        let Told { place, view, family } = now.or(was)?;
        let (window, clip) = match place {
            SelectionPlace::Window(window) => (Some(window), None),
            SelectionPlace::Clip(clip) => (None, Some(clip)),
            SelectionPlace::View(_) => (None, None),
        };
        Some(SelectionChanged {
            seat,
            window,
            clip,
            view,
            family: (count > 0).then(|| family.name().to_owned()),
            count,
        })
    }
}
