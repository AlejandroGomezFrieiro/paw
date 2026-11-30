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
        // `bus`, `vca` or `master`), `mute`, `gain` in dB, `pan` and `solo`,
        // or a send node of a part, with its `level` in dB and `pre`.
        // `part_get(id).graph` gives the nodes and wires of a part.
        // @return types.GraphNode
        fn node_get(lua, sh, id => Id) {
            let view = sh.session.borrow().doc.node_view(id).lua()?;
            to_lua(lua, &view)
        }
        // Change a node, as one undo step: a table of `role`, `mute`,
        // `solo`, `gain` and `pan` for a head, or of `level` and `pre` for a
        // send node. `{ role = "bus" }` makes the head of a part a bus, and
        // `{ role = "vca" }` a VCA. A part with devices does not become a
        // VCA.
        // @param patch types.NodeChanges
        // @return nil
        fn node_set(lua, sh, (id, patch) => (Id, LuaValue)) {
            let patch: NodePatch = options(lua, patch)?;
            sh.session.borrow_mut().doc.node_set(id, patch).lua()
        }
        // Add a wire, as one undo step. Returns whether the wire is new.
        // `wire_add({ node = a }, { node = b })` sends the head `a` to the
        // head `b` in place of its output. `wire_add({ node = send }, { node
        // = b })` makes the send node `send` feed `b`. `wire_add({ node =
        // vca }, { node = head, param = "gain" })` puts a head under a VCA. A
        // wire into a VCA, a loop, and a VCA under a VCA are refused. The
        // part of the `to` end keeps the wire.
        // @param from types.WireEnd
        // @param to types.WireEnd
        // @return boolean
        fn wire_add(lua, sh, (from, to) => (LuaValue, LuaValue)) {
            let (from, to): (WireEnd, WireEnd) = (options(lua, from)?, options(lua, to)?);
            let mut session = sh.session.borrow_mut();
            if let Some((device, pair)) = from.pair() {
                session.check_pairs(device, [pair]).lua()?;
            }
            session.doc.wire_add(&from, &to).lua()
        }
        // The project graph: `parts` in the order of the screen, each node
        // of each part, each wire with its `kind` (`audio`, `notes`,
        // `control` or `key`), the default outputs with `default = true`,
        // the part that keeps each wire (`kept_in`), the order of the
        // slots, and a `revision` that changes only when a node or a wire
        // comes or goes.
        // @return types.ProjectGraph
        fn graph_project(lua, sh, () => ()) {
            let view = sh.session.borrow_mut().doc.graph_project();
            to_lua(lua, &view)
        }
        // Remove a wire that `wire_add` gives, as one undo step. Returns
        // whether there was such a wire. A head plays into its group again,
        // or else the master, and a send goes with its send node.
        // @param from types.WireEnd
        // @param to types.WireEnd
        // @return boolean
        fn wire_remove(lua, sh, (from, to) => (LuaValue, LuaValue)) {
            let (from, to): (WireEnd, WireEnd) = (options(lua, from)?, options(lua, to)?);
            sh.session.borrow_mut().doc.wire_remove(&from, &to).lua()
        }
        // Cut the provenance of a clip lane, as one undo step: the store
        // wire that feeds it goes, so no producer makes its takes again,
        // and each take of its clips that a producer or a render made
        // becomes a source take. A lane with no provenance is refused.
        // @return types.LaneDetached
        fn lane_detach(lua, sh, lane => Id) {
            to_lua(lua, &sh.session.borrow_mut().doc.lane_detach(lane).lua()?)
        }
    }
    Ok(())
}
