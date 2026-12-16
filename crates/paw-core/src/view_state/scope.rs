//! The scope of each window: the stack of levels that the window entered,
//! from the song inwards (`model/scope.rs` gives a level and the parts that
//! it shows). `paw.scope` reads and writes it, and keeps the rules that
//! need the groups and the regions of Lua.

use std::collections::HashMap;

use crate::events::ScopeChanged;
use crate::model::Id;
use crate::model::scope::{Levels, ScopeKind, ScopeLevel};

use super::{SeatId, WindowId};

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
