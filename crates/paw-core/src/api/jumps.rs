//! `paw.api`: the jump list of each view of a seat that the kernel keeps
//! (`crate::view_state`). `paw.keymap` reads and writes it, and the
//! `shada` module saves it. The built-in actions of the arrange view put
//! their jumps on it and walk it with no call into Lua.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::keymap::{Native, part_of, set_part, set_tick};
use crate::view_state::{Cursor, JumpPlace, beat_of, tick_of};

use super::Shared;
use super::typed::Data;

/// A place of a jump list that the `shada` file holds. A place that is
/// wrong is left out, and the others come back.
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(extend("x-teal" = "JumpPlace"))]
enum KeptPlace {
    Place(JumpPlace),
    Wrong(#[schemars(with = "serde_json::Value")] serde::de::IgnoredAny),
}

/// The places of `kept` that a view can go to, in order.
fn good_places(kept: Vec<KeptPlace>) -> Vec<JumpPlace> {
    kept.into_iter()
        .filter_map(|kept| match kept {
            KeptPlace::Place(place) => place.is_somewhere().then_some(place),
            KeptPlace::Wrong(_) => None,
        })
        .collect()
}

/// The place of `cursor` in the arrange view that `native` describes, as
/// its grid gives it: the part, the beat and the scope of the window.
fn arrange_place(sh: &Shared, native: &Native, cursor: Cursor) -> JumpPlace {
    let part = part_of(cursor, &sh.session.borrow().doc.project);
    let levels = sh.view_state.borrow().scope(native.window).to_vec();
    JumpPlace { cells: Vec::new(), part, beat: Some(beat_of(cursor.tick)), levels }
}

/// A built-in action of the arrange view that `native` describes jumps
/// from `from`: the place goes on the jump list of the view.
pub(crate) fn jumped(sh: &Shared, native: &Native, from: Cursor) {
    let place = arrange_place(sh, native, from);
    sh.view_state.borrow_mut().push_jump(&native.view, place);
}

/// The cursor at the arrange place `place`, from `cursor`. None when the
/// place is not one of the arrange view, or is in another scope than the
/// window `here` shows: `paw.keymap` then goes there.
fn cursor_at(sh: &Shared, place: &JumpPlace, here: &JumpPlace, cursor: Cursor) -> Option<Cursor> {
    let beat = place.beat.filter(|_| place.cells.is_empty() && place.levels == here.levels)?;
    let mut at = cursor;
    if let Some(part) = place.part.filter(|&part| sh.session.borrow().doc.project.part(part).is_some()) {
        set_part(&mut at, part);
    }
    set_tick(&mut at, tick_of(beat));
    Some(at)
}

/// `<C-o>` (`steps` back) or `<C-i>` (forward when negative) in the arrange
/// view that `native` describes. Gives false when the place that it goes
/// to needs Lua: the list does not change, and the key goes to Lua.
pub(crate) fn walk(sh: &Shared, native: &Native, steps: i64) -> bool {
    let cursor = sh.view_state.borrow().cursor();
    let here = arrange_place(sh, native, cursor);
    let planned = {
        let states = sh.view_state.borrow();
        let Some(list) = states.jumps(&native.view) else { return true };
        let Some(walk) = list.plan(steps, &here) else { return true };
        cursor_at(sh, list.target(walk, &here), &here, cursor).map(|to| (walk, to))
    };
    let Some((walk, to)) = planned else { return false };
    sh.view_state.borrow_mut().jumps_mut(&native.view).walk(walk, here);
    super::view_state::put_cursor(sh, to);
    true
}

functions! {
    /// Put `place` at the end of the jump list of the view `view` of the
    /// seat, unless it is the last place there. After `<C-o>`, the places
    /// after where it stands go first. The list keeps the newest 100.
    fn jump_push(_, sh, view: String, place: Data<JumpPlace>) -> () {
        sh.view_state.borrow_mut().push_jump(&view, place.0);
        Ok(())
    }
    /// Walk the jump list of the view `view` of the seat `steps` places
    /// back (forward when negative) from the cursor at `here`, and give the
    /// place to go to. The first step back puts `here` at the end of the
    /// list. Nil when the list is empty.
    fn jump_walk(_, sh, view: String, steps: i64, here: Data<JumpPlace>) -> Option<JumpPlace> {
        let mut states = sh.view_state.borrow_mut();
        let list = states.jumps_mut(&view);
        Ok(list.plan(steps, &here.0).map(|walk| list.walk(walk, here.0)))
    }
    /// `''`: give the last place of the jump list of the view `view` of the
    /// seat, and put the cursor at `here` in its place. Nil when the list
    /// is empty.
    fn jump_swap(_, sh, view: String, here: Data<JumpPlace>) -> Option<JumpPlace> {
        Ok(sh.view_state.borrow_mut().jumps_mut(&view).swap_last(here.0))
    }
    /// The places of the jump list of the view `view` of the seat, oldest
    /// first.
    fn jump_list(_, sh, view: String) -> Vec<JumpPlace> {
        Ok(sh.view_state.borrow().jumps(&view).map(|list| list.places().to_vec()).unwrap_or_default())
    }
    /// A number that goes up at each place that goes on a jump list of any
    /// seat: a view scrolls to the place of a jump.
    fn jump_serial(_, sh) -> u64 {
        Ok(sh.view_state.borrow().jump_serial())
    }
    /// The places of each jump list of the seat, by view, for the `shada`
    /// module.
    fn jumps_all(_, sh) -> HashMap<String, Vec<JumpPlace>> {
        Ok(sh.view_state.borrow().all_jumps())
    }
    /// Put `lists` (places by view, oldest first) in place of each jump list
    /// of the seat. A place that is wrong, or that has no beat and no cell,
    /// is left out. A table with no list part gives an empty list.
    fn jumps_replace(_, sh, lists: Data<HashMap<String, Vec<KeptPlace>>>) -> () {
        let lists = lists.0.into_iter().map(|(view, kept)| (view, good_places(kept))).collect();
        sh.view_state.borrow_mut().replace_jumps(lists);
        Ok(())
    }
}
