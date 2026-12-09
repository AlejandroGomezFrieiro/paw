//! `paw.api`: the state of the frontend that each connection that watches
//! it has (`crate::frontend_state`). runtime/lua/paw/remote.tl builds the
//! state and gives it here; the kernel sends what changed, and sends the
//! state after a move of the cursor with no Lua.

use crate::frontend_state::{FrontendPart, Payload, spot};

use super::typed::Data;

functions! {
    /// The state of the frontend changed in a way that no change of a
    /// cursor tells: its revision goes up.
    fn frontend_bump(_, sh) -> () {
        sh.frontend.borrow_mut().bump();
        Ok(())
    }
    /// The revision of the state of the frontend: it goes up at each
    /// `frontend_bump` and at each change of a cursor of any seat.
    fn frontend_revision(_, sh) -> u64 { Ok(sh.frontend.borrow().revision(sh.view_state.borrow().revision())) }
    /// The revision of the state that the connection `client` has, -1 for
    /// none.
    fn frontend_known(_, sh, client: u64) -> i64 { Ok(sh.frontend.borrow().known(client)) }
    /// The number of the last state sent to the connection `client`, 0 for
    /// none.
    fn frontend_sequence(_, sh, client: u64) -> u64 { Ok(sh.frontend.borrow().sequence(client)) }
    /// The connection `client` stopped to watch the state, or it closed
    /// (`closed`): the kernel forgets what it has, and with `closed` the
    /// number of its last state too.
    fn frontend_forget(_, sh, client: u64, closed: bool) -> () {
        sh.frontend.borrow_mut().forget(client, closed);
        Ok(())
    }
    /// True when the devices and the routing of the parts that the kernel
    /// keeps are older than the state (`frontend_parts`).
    fn frontend_parts_stale(_, sh) -> bool { Ok(sh.frontend.borrow().parts_stale()) }
    /// The devices and the routing of each part, as the state gives them
    /// for the part of the cursor: the kernel takes them for the state of
    /// a move.
    fn frontend_parts(_, sh, views: Data<Vec<FrontendPart>>) -> () {
        sh.frontend.borrow_mut().set_parts(views.0);
        Ok(())
    }
    /// The message that brings the connection `client` to the state
    /// `state`, built in the seat whose turn it is: only the sections that
    /// changed, and the number of the state. Nil when nothing changed.
    /// With `moves`, the kernel makes the state after a move of the cursor
    /// from this one, with no Lua.
    fn frontend_push(_, sh, client: u64, state: Data<Payload>, moves: bool) -> Option<Payload> {
        let serde_json::Value::Object(fields) = state.0.0 else {
            return Err(mlua::Error::runtime("frontend_push: the state is not a table"));
        };
        let seat = sh.view_state.borrow().seat();
        let guard = if moves { spot(&sh).map(|spot| spot.guard) } else { None };
        let message = sh.messages.borrow().shown().map(|m| m.serial);
        Ok(sh.frontend.borrow_mut().push(client, fields, seat, guard, message).map(Payload))
    }
}
