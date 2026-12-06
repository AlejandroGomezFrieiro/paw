//! The scope of each window: the stack of levels that the window entered,
//! from the song inwards. Each level is a group, a part, a list of parts,
//! a region, a range of time or a subproject. `paw.scope` reads and writes
//! it, and keeps the rules that need the groups and the regions of Lua.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::events::ScopeChanged;
use crate::model::Id;

use super::{SeatId, WindowId};

/// What a level of a scope is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ScopeKind {
    /// A group and every part in it.
    Group,
    /// One part.
    Part,
    /// A fixed list of parts.
    Parts,
    /// A region: every part, in the time of the region.
    Region,
    /// A fixed list of parts, or every part, in a stretch of time.
    Range,
    /// A subproject: its own parts and timeline.
    Nest,
}

/// A level of the scope stack of a window, as `paw.scope` and the
/// project's screen keep it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct ScopeLevel {
    pub kind: ScopeKind,
    /// The group, part, region or subproject that the level is made of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    /// The fixed list of parts ("parts", "range"). None: every part of the
    /// level above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<Id>>,
    /// The start of the time of a range, in beats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    /// The end of the time of a range, in beats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// The name that the window bar and the picker show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The clip of a subproject that the window entered through: it puts
    /// the beats of the subproject in the song.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<Id>,
}

/// The levels of a scope, outermost first. Empty: the whole song.
pub(crate) type Levels = Vec<ScopeLevel>;

/// The scope of one window, and the scope that Lua was last told of.
#[derive(Debug, Default)]
struct Shown {
    now: Levels,
    told: Levels,
}

/// The scopes of the windows of one seat. A window with no entry shows
/// the song.
#[derive(Debug, Default)]
pub(super) struct Scopes(HashMap<WindowId, Shown>);

impl Scopes {
    pub(super) fn get(&self, window: WindowId) -> &[ScopeLevel] {
        self.0.get(&window).map_or(&[], |shown| &shown.now)
    }

    /// Show `levels` in `window`. Gives whether the scope changed.
    pub(super) fn set(&mut self, window: WindowId, levels: Levels) -> bool {
        let shown = self.0.entry(window).or_default();
        if shown.now == levels {
            return false;
        }
        shown.now = levels;
        true
    }

    /// Show `levels` in a window that starts now: Lua knows of them, so
    /// they are no change. Empty levels forget the window.
    pub(super) fn start(&mut self, window: WindowId, levels: Levels) {
        if levels.is_empty() {
            self.0.remove(&window);
        } else {
            self.0.insert(window, Shown { now: levels.clone(), told: levels });
        }
    }

    /// The scopes of a seat whose windows are copies of the windows of
    /// `instance`: the same levels, and no change to tell.
    pub(super) fn started_from(instance: &Scopes) -> Scopes {
        Scopes(instance.0.iter().map(|(&window, shown)| (window, Shown { now: shown.now.clone(), told: shown.now.clone() })).collect())
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// The windows whose scope changed since Lua was last told, in the
    /// order of their ids. Lua is told now.
    pub(super) fn tell(&mut self, seat: SeatId) -> Vec<ScopeChanged> {
        let mut changed: Vec<ScopeChanged> = self
            .0
            .iter_mut()
            .filter(|(_, shown)| shown.now != shown.told)
            .map(|(&window, shown)| {
                shown.told.clone_from(&shown.now);
                ScopeChanged::of(seat, window, shown.now.clone())
            })
            .collect();
        changed.sort_by_key(|event| event.window);
        changed
    }
}

impl ScopeChanged {
    fn of(seat: SeatId, window: WindowId, levels: Levels) -> Self {
        Self { seat, window, group: None, levels }
    }

    /// Name in `group` the innermost level of kind group whose part
    /// `exists`: a group that is gone is left out, as `paw.scope` does.
    pub(crate) fn find_group(&mut self, exists: impl Fn(Id) -> bool) {
        self.group = self
            .levels
            .iter()
            .rev()
            .filter(|level| level.kind == ScopeKind::Group)
            .filter_map(|level| level.id)
            .find(|&id| exists(id));
    }
}

#[cfg(test)]
mod tests;
