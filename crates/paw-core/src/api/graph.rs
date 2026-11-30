//! `paw.api`: the nodes and wires of the part graph (ADR 0055).

use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue};

use crate::model::Id;
use crate::session::{NodePatch, WireEnd};

use super::{LuaResult, Shared, options, to_lua};

pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- the part graph ---

        // A node of the mix: the head of a part, with its `role` (`strip`,
        // `bus`, `vca` or `master`), `mute`, `gain` in dB, `pan` and `solo`.
        // `part_get(id).graph` gives the nodes and wires of a part.
        // @return types.GraphNode
        fn node_get(lua, sh, id => Id) {
            let view = sh.session.borrow().doc.node_view(id).lua()?;
            to_lua(lua, &view)
        }
        // Change a node, as one undo step: a table of `role`, `mute`,
        // `solo`, `gain` and `pan`. `{ role = "bus" }` makes the head of a
        // part a bus, and `{ role = "vca" }` a VCA. A part with devices does
        // not become a VCA.
        // @param patch types.NodeChanges
        // @return nil
        fn node_set(lua, sh, (id, patch) => (Id, LuaValue)) {
            let patch: NodePatch = options(lua, patch)?;
            sh.session.borrow_mut().doc.node_set(id, patch).lua()
        }
        // Add a wire, as one undo step: the control wire from a VCA to the
        // gain of a head, `wire_add({ node = vca }, { node = head, param =
        // "gain" })`. The part of the head keeps it. Returns whether the
        // wire is new. A VCA under a VCA is refused.
        // @param from types.WireEnd
        // @param to types.WireEnd
        // @return boolean
        fn wire_add(lua, sh, (from, to) => (LuaValue, LuaValue)) {
            let (from, to): (WireEnd, WireEnd) = (options(lua, from)?, options(lua, to)?);
            sh.session.borrow_mut().doc.wire_add(&from, &to).lua()
        }
        // Remove a wire that `wire_add` gives, as one undo step. Returns
        // whether there was such a wire.
        // @param from types.WireEnd
        // @param to types.WireEnd
        // @return boolean
        fn wire_remove(lua, sh, (from, to) => (LuaValue, LuaValue)) {
            let (from, to): (WireEnd, WireEnd) = (options(lua, from)?, options(lua, to)?);
            sh.session.borrow_mut().doc.wire_remove(&from, &to).lua()
        }
    }
    Ok(())
}
