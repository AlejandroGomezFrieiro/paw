//! The folds of each window of a seat. `paw.folds` reads and writes
//! them, and keeps their rules.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::WindowId;
use super::scope::ScopeKind;
use crate::model::Id;

/// A fold of a window: a scope drawn in place, as one row (a group, some
/// parts) or one column (a region, a range of time). A range with parts
/// is a block: some parts for some bars, in one frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Fold {
    pub kind: ScopeKind,
    /// The group or the region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    /// The parts of a fold of parts or of a block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<Id>>,
    /// The beats of a range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whether it is folded now. None for a region: the fold level of the
    /// window decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
}

/// Whether the folds `folds` of a window fold the group `group` into its
/// row: the first fold of the group is closed, as `group_entry` of
/// `paw.folds` reads it.
pub(crate) fn group_folded(folds: &[Fold], group: Id) -> bool {
    folds.iter().find(|fold| fold.kind == ScopeKind::Group && fold.id == Some(group)).is_some_and(|fold| fold.closed == Some(true))
}

/// The folds of a window, in the order that they were made, and how many
/// levels of regions stay open (none: all of them).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct WindowFolds {
    #[serde(default)]
    pub folds: Vec<Fold>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
}

impl WindowFolds {
    fn is_empty(&self) -> bool {
        self.folds.is_empty() && self.level.is_none()
    }
}

/// The folds of the windows of one seat. A window with no entry has no
/// fold and all levels of regions open.
#[derive(Clone, Debug, Default)]
pub(super) struct Folds(HashMap<WindowId, WindowFolds>);

impl Folds {
    pub(super) fn get(&self, window: WindowId) -> Option<&WindowFolds> {
        self.0.get(&window)
    }

    /// Give `window` the folds `folds`. Folds with no fold and no level
    /// forget the window. Gives whether the folds changed.
    pub(super) fn set(&mut self, window: WindowId, folds: WindowFolds) -> bool {
        if folds.is_empty() {
            return self.0.remove(&window).is_some();
        }
        if self.0.get(&window) == Some(&folds) {
            return false;
        }
        self.0.insert(window, folds);
        true
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}
