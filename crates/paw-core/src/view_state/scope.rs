//! The scope of each window: the stack of levels that the window entered,
//! from the song inwards. Each level is a group, a part, a list of parts,
//! a region, a range of time or a subproject. `paw.scope` reads and writes
//! it, and keeps the rules that need the groups and the regions of Lua.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::events::ScopeChanged;
use crate::model::graph::Role;
use crate::model::nest::NestId;
use crate::model::{Id, Project};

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

/// The levels a group-in-group walk gives up after: a loop of parents
/// ends there.
pub(crate) const GROUP_DEPTH: usize = 32;

/// The parts that the scope `levels` (outermost first) shows, in the order
/// of the part list. The innermost subproject of the scope gives the place:
/// its parts, else the parts of the song. A level inside that place keeps
/// the parts that it holds: a group its members at each depth, a part
/// itself, a list or a range with parts the parts of the list. A region,
/// a range with no parts, and a level whose group, part or subproject is
/// gone keep every part.
pub(crate) fn parts_of(levels: &[ScopeLevel], project: &Project) -> Vec<Id> {
    let nest = levels.iter().rposition(|level| level.kind == ScopeKind::Nest && level.valid(project));
    let place = nest.and_then(|at| levels[at].id).map(NestId);
    let inside = &levels[nest.map_or(0, |at| at + 1)..];
    let parts = project.place_parts(place).map(|part| part.id());
    if !inside.iter().any(ScopeLevel::limits) {
        return parts.collect();
    }
    parts.filter(|&id| inside.iter().all(|level| !level.valid(project) || level.holds(id, project))).collect()
}

impl ScopeLevel {
    /// Whether the level limits the parts: a region and a range with no
    /// parts keep each part.
    pub(crate) fn limits(&self) -> bool {
        match self.kind {
            ScopeKind::Region => false,
            ScopeKind::Range => self.parts.is_some(),
            _ => true,
        }
    }

    /// Whether the group, part or subproject of the level is still there.
    pub(crate) fn valid(&self, project: &Project) -> bool {
        match (self.kind, self.id) {
            (ScopeKind::Group, Some(id)) => is_group(project, id),
            (ScopeKind::Part, Some(id)) => project.part(id).is_some(),
            (ScopeKind::Nest, Some(id)) => project.nest(NestId(id)).is_some(),
            (ScopeKind::Group | ScopeKind::Part | ScopeKind::Nest, None) => false,
            _ => true,
        }
    }

    /// Whether the level alone shows the part `id`.
    fn holds(&self, id: Id, project: &Project) -> bool {
        match self.kind {
            ScopeKind::Group => {
                std::iter::successors(Some(id), |&at| group_of(project, at)).take(GROUP_DEPTH).any(|at| Some(at) == self.id)
            }
            ScopeKind::Part => Some(id) == self.id,
            ScopeKind::Nest => project.part(id).and_then(|part| part.nest) == self.id.map(NestId),
            ScopeKind::Parts | ScopeKind::Range | ScopeKind::Region => {
                self.parts.as_ref().is_none_or(|parts| parts.contains(&id))
            }
        }
    }
}

/// Whether the part `id` is a group: a bus or a folder.
pub(crate) fn is_group(project: &Project, id: Id) -> bool {
    project.part(id).is_some_and(|part| part.is_folder() || part.role() == Some(Role::Bus))
}

/// The group that the part `id` is a member of: its parent, while the
/// parent is a group.
pub(crate) fn group_of(project: &Project, id: Id) -> Option<Id> {
    project.part(id)?.parent.filter(|&parent| is_group(project, parent))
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
