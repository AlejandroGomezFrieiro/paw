//! Visual mode of a seat, as the kernel runs it for the keys that it takes
//! (`v`, `V`, `<C-v>`, a motion, `Esc`): the mode of the seat and the open
//! set of its selection change together. It does what `visual_start`,
//! `change_mode` and `paw.selection.follow` do in runtime/lua/paw/keymap.tl
//! and runtime/lua/paw/selection.tl for the keys that Lua takes.

use super::{AutoName, AutoPlace, GrowShape, SelectionFamily, SelectionGrow, SelectionPlace, SelectionSet, ViewCursor, ViewStates};
use crate::keymap::Mode;
use crate::model::Id;

/// The view with the keys, as visual mode needs it: the place that holds
/// its set, the cursor in its grid, and the timeline and the part of the
/// automatic marks `<` and `>`.
#[derive(Clone, Debug)]
pub(crate) struct VisualAt<'a> {
    pub place: SelectionPlace,
    pub cursor: ViewCursor<'a>,
    pub nest: Option<Id>,
    pub part: Option<Id>,
}

impl ViewStates {
    /// The key of visual mode in the shape `shape`. In visual mode, the
    /// same shape again, or any shape over a set of objects with no range
    /// that grows, stops visual mode. Else the open set of ranges of the
    /// place grows in `shape`, or a new set starts at the cursor, and the
    /// seat is in visual mode.
    pub(crate) fn visual_start(&mut self, shape: GrowShape, at: &VisualAt<'_>) {
        let open = self.selections().and_then(|sets| sets.open_at(&at.place));
        let ends = open.is_some_and(|set| match set.grow {
            Some(grow) => grow.shape == shape,
            None => set.family == SelectionFamily::Objects,
        });
        if self.mode() == Mode::Visual && ends {
            self.visual_stop(at);
            return;
        }
        let ViewCursor { view, row, col } = at.cursor;
        let (grew, _) = self.change_selections(|sets| sets.grow(&at.place, shape, row, col));
        if !grew {
            let set = SelectionSet {
                view: Some(view.to_owned()),
                family: SelectionFamily::Ranges,
                kind: None,
                members: Vec::new(),
                primary: None,
                grow: Some(SelectionGrow { shape, row, col }),
                made: None,
                row: None,
                col: None,
            };
            self.change_selections(|sets| sets.open(at.place.clone(), set));
        }
        self.set_mode(Mode::Visual);
    }

    /// Stop visual mode: the open set becomes the last set of its place,
    /// with the cursor in it, and the marks `<` and `>` go to the two ends
    /// of the range that grew.
    pub(crate) fn visual_stop(&mut self, at: &VisualAt<'_>) {
        let (closed, _) = self.change_selections(|sets| sets.close(Some(at.cursor)));
        if let Some(fixed) = closed.fixed {
            let col = at.cursor.col;
            let marks = self.marks_mut();
            marks.set(at.nest, AutoName::SelectionStart, AutoPlace { beat: fixed.min(col), part: at.part });
            marks.set(at.nest, AutoName::SelectionEnd, AutoPlace { beat: fixed.max(col), part: at.part });
        }
        self.set_mode(Mode::Normal);
    }

    /// After a motion of the kernel in visual mode: the range that grows
    /// in the view `cursor.view` ends at the cursor now.
    pub(crate) fn visual_follow(&mut self, cursor: ViewCursor<'_>) {
        let shown = |set: &SelectionSet| set.grow.is_some() && set.view.as_deref() == Some(cursor.view);
        if self.mode() != Mode::Visual || !self.selections().and_then(|sets| sets.open_set()).is_some_and(shown) {
            return;
        }
        self.change_selections(|sets| sets.follow(cursor.row, cursor.col));
    }
}
