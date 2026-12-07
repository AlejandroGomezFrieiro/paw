//! `paw.api`: the keymap of the kernel (`crate::keymap`). `paw.keymap`
//! writes each binding here and finds the binding of typed keys here. The
//! kernel takes a key with no call into Lua when Lua said that it can
//! (`keymap_native`), and runs the built-in actions (`action_run`).

use std::collections::HashMap;

use crate::keymap::{Action, Binding, BindingId, Mode, Native, Origin, Typing, part_of};
use crate::view_state::{Cursor, SeatId};

use super::Shared;
use super::typed::{Data, Many};

/// Where the built-in action `action`, run `count` times in the view that
/// `native` describes, puts the cursor of the seat whose turn it is: the
/// place before it, on the part that the cursor shows, and the place
/// after it. None when the cursor is on no row of the view.
fn plan(sh: &Shared, action: Action, count: Option<u32>, native: &Native) -> Option<(Cursor, Cursor)> {
    let before = sh.view_state.borrow().cursor();
    let session = sh.session.borrow();
    let project = &session.doc.project;
    let moved = action.run(count, before, native, project)?;
    Some((Cursor { part: part_of(before, project), ..before }, moved.cursor))
}

/// Put the cursor of `seat` where a planned action goes. With `jump`, the
/// place before it goes on the jump list.
fn apply(sh: &Shared, seat: SeatId, (from, to): (Cursor, Cursor), jump: bool) {
    if jump {
        sh.keymap.borrow_mut().seats.jumped(seat, from);
    }
    super::view_state::put_cursor(sh, to);
}

/// Run the built-in action `action` with the count that waits for the seat
/// whose turn it is, with the shape of the view that Lua gave for the seat
/// at the end of the last turn. With `jump`, the place before it goes on
/// the jump list. Gives false when the kernel cannot run it: Lua has no
/// shape for the seat, or the cursor is on no row of it.
pub(crate) fn run_action(sh: &Shared, action: Action, jump: bool) -> bool {
    let seat = sh.view_state.borrow().seat();
    let planned = {
        let keymap = sh.keymap.borrow();
        let count = keymap.seats.typing(seat).and_then(|typing| typing.count);
        keymap.seats.native(seat).and_then(|native| plan(sh, action, count, native))
    };
    let Some(planned) = planned else { return false };
    apply(sh, seat, planned, jump);
    true
}

functions! {
    /// Put the binding `binding` of `origin` in the mode `mode` and the
    /// scope `scope` (a view, a part of a view, or "global"), in place of
    /// the binding of that origin with the same keys.
    fn keymap_put(_, sh, mode: Data<Mode>, scope: String, origin: Data<Origin>, binding: Data<Binding>) -> () {
        sh.keymap.borrow_mut().bindings.put(mode.0, &scope, origin.0, binding.0);
        Ok(())
    }
    /// Remove the binding of `origin` with the keys `keys` (as written) in
    /// the mode `mode` and the scope `scope`, if there is one.
    fn keymap_remove(_, sh, mode: Data<Mode>, scope: String, origin: Data<Origin>, keys: Vec<String>) -> () {
        sh.keymap.borrow_mut().bindings.remove(mode.0, &scope, origin.0, &keys);
        Ok(())
    }
    /// The keys of `<leader>` and of `<localleader>`. A change moves each
    /// binding on them.
    fn keymap_leaders(_, sh, leader: Vec<String>, local: Vec<String>) -> () {
        sh.keymap.borrow_mut().bindings.set_leaders(leader, local);
        Ok(())
    }
    /// The binding of the typed keys `keys` (joined) in the mode `mode`, in
    /// the first of `scopes` that has one, and whether a longer binding in
    /// any of them starts with the keys.
    fn keymap_lookup(_, sh, mode: Data<Mode>, scopes: Vec<String>, keys: String) -> Many<(Option<BindingId>, bool)> {
        let keymap = sh.keymap.borrow();
        let found = keymap.bindings.lookup(mode.0, &scopes, &keys);
        Ok(Many((found.exact.map(|binding| binding.id), found.longer)))
    }
    /// The binding of the typed keys `keys` (joined) in one scope.
    fn keymap_get(_, sh, mode: Data<Mode>, scope: String, keys: String) -> Option<BindingId> {
        Ok(sh.keymap.borrow().bindings.get(mode.0, &scope, &keys).map(|binding| binding.id))
    }
    /// The bindings that win in their place, in the mode `mode` and the
    /// scope `scope` when they are given, in no order.
    fn keymap_ids(_, sh, mode: Option<Data<Mode>>, scope: Option<String>) -> Vec<BindingId> {
        let keymap = sh.keymap.borrow();
        Ok(keymap.bindings.winners(mode.map(|mode| mode.0), scope.as_deref()).iter().map(|binding| binding.id).collect())
    }
    /// Name the prefix `keys` (as written) in `scope`, or remove its name
    /// with nil.
    fn keymap_group(_, sh, scope: String, keys: Vec<String>, name: Option<String>) -> () {
        sh.keymap.borrow_mut().bindings.set_group(&scope, keys, name);
        Ok(())
    }
    /// The names of prefixes by scope, each by its keys as typed.
    fn keymap_groups(_, sh) -> HashMap<String, HashMap<String, String>> {
        let keymap = sh.keymap.borrow();
        Ok(keymap
            .bindings
            .groups()
            .into_iter()
            .map(|(scope, names)| (scope.to_owned(), names.into_iter().map(|(keys, name)| (keys, name.to_owned())).collect()))
            .collect())
    }
    /// Let the kernel take the keys of the seat whose turn it is in the
    /// view that `native` describes, until a key goes to Lua or Lua says
    /// else; nil gives each key to Lua. Lua says it at the end of each turn.
    fn keymap_native(_, sh, native: Option<Data<Native>>) -> () {
        let seat = sh.view_state.borrow().seat();
        sh.keymap.borrow_mut().seats.set_native(seat, native.map(|native| native.0));
        Ok(())
    }
    /// The keys that the seat whose turn it is typed and that wait in the
    /// kernel, or nil.
    fn keymap_typing(_, sh) -> Option<Typing> {
        let seat = sh.view_state.borrow().seat();
        Ok(sh.keymap.borrow().seats.typing(seat).cloned())
    }
    /// Take the keys that wait in the kernel for the seat whose turn it
    /// is: Lua goes on from them.
    fn keymap_typing_take(_, sh) -> Option<Typing> {
        let seat = sh.view_state.borrow().seat();
        Ok(sh.keymap.borrow_mut().seats.take_typing(seat))
    }
    /// Take the places that the built-in actions of the seat whose turn
    /// it is jumped from, oldest first.
    fn keymap_jumps_take(_, sh) -> Vec<Cursor> {
        let seat = sh.view_state.borrow().seat();
        Ok(sh.keymap.borrow_mut().seats.take_jumps(seat))
    }
    /// Run the built-in action of the command `name` `count` times in the
    /// view that `native` describes, now. Gives false when the kernel has
    /// no such action, `native` is nil, or the cursor is on no row of the
    /// view: then the command runs it. The kernel does not keep `native`.
    fn action_run(_, sh, name: String, count: Option<u32>, native: Option<Data<Native>>) -> bool {
        let planned = Action::named(&name).zip(native).and_then(|(action, native)| plan(&sh, action, count, &native.0));
        let ran = planned.is_some();
        if let Some(planned) = planned {
            let seat = sh.view_state.borrow().seat();
            apply(&sh, seat, planned, false);
        }
        Ok(ran)
    }
}
