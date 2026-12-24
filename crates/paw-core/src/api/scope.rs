//! `paw.api`: the scope of each window that the kernel keeps
//! (`crate::view_state`). `paw.scope` reads and writes it.

use crate::model::Id;
use crate::view_state::{ScopeLevel, WindowId, parts_of, path_of};

use super::typed::Data;

functions! {
    /// The scope stack of the window `window` in the seat, outermost
    /// first: each level with its `kind`, and its `id`, `parts`, `from`,
    /// `to`, `name` and `clip` when it has them. Empty for the whole song.
    fn scope_get(_, sh, window: WindowId) -> Vec<ScopeLevel> {
        Ok(sh.view_state.borrow().scope(window).to_vec())
    }
    /// Show the scope `levels` (outermost first, empty for the song) in the
    /// window `window` of the seat. It is no undo step. The event
    /// `scope.changed` tells a listener at the end of the turn. Gives the
    /// new `scope_revision`.
    fn scope_set(_, sh, window: WindowId, levels: Data<Vec<ScopeLevel>>) -> u64 {
        let mut states = sh.view_state.borrow_mut();
        states.set_scope(window, levels.0);
        Ok(states.scope_revision())
    }
    /// Give a window that starts now (a split, or a window of a saved
    /// screen) the scope `levels`, with no event. Empty levels forget the
    /// window. Gives the new `scope_revision`.
    fn scope_start(_, sh, window: WindowId, levels: Data<Vec<ScopeLevel>>) -> u64 {
        let mut states = sh.view_state.borrow_mut();
        states.start_scope(window, levels.0);
        Ok(states.scope_revision())
    }
    /// The parts that the scope `levels` (outermost first, empty for the
    /// song) shows, in the order of the part list: the parts of its
    /// innermost subproject, else of the song, that each level inside it
    /// holds.
    fn scope_parts(_, sh, levels: Data<Vec<ScopeLevel>>) -> Vec<Id> {
        Ok(parts_of(&levels.0, &sh.session.borrow().doc.project))
    }
    /// The blocks that the subprojects of the scope `levels` were entered
    /// through, from the song inwards: the `path` of `nest_song_beat`,
    /// `nest_beat` and `nest_tempo_*`. Empty in the song. A subproject
    /// whose block is gone counts as the song.
    fn scope_path(_, sh, levels: Data<Vec<ScopeLevel>>) -> Vec<Id> {
        Ok(path_of(&levels.0, &sh.session.borrow().doc.project))
    }
    /// A number that goes up at each change of the scope of a window of any
    /// seat, and when another project opens.
    fn scope_revision(_, sh) -> u64 {
        Ok(sh.view_state.borrow().scope_revision())
    }
}
