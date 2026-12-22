//! `paw.api`: helper processes, sockets and the control socket's clients.

use std::rc::Rc;

use mlua::{Function, Lua, LuaString, Table, Value as LuaValue};
use serde_json::Value;

use crate::events::{KernelEvent, ModelEvent, NO_ITEM};
use crate::session::{Delivery, UserInput};

use super::{Cause, LuaResult, Shared, from_lua, options, to_lua};

/// The records that the doc lines of this area name (`types.ProcStatus`).
pub(super) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<crate::io::SpawnOpts>();
    generator.subschema_for::<crate::io::ProcStatus>();
}

pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- helper processes and sockets ---
        /// @param opts? types.SpawnOptions
        /// @return integer
        fn proc_spawn(lua, sh, (argv, opts) => (Vec<String>, LuaValue)) {
            sh.io.borrow_mut().spawn(&argv, options(lua, opts)?).lua()
        }
        /// @return types.ProcStatus
        fn proc_status(lua, sh, id => u64) { to_lua(lua, &sh.io.borrow_mut().status(id).lua()?) }
        /// Ask it to finish and let it: `proc_status` says when it has.
        /// @return nil
        fn proc_stop(_, sh, id => u64) { sh.io.borrow_mut().stop(id).lua() }
        /// @return nil
        fn proc_kill(_, sh, id => u64) {
            sh.io.borrow_mut().kill(id);
            Ok(())
        }
        /// A process started with `pipe = true`: what it wrote ("" when
        /// nothing, nil once it closed its output). `proc_write` writes to it.
        /// A `proc.output` event says when there is something to read.
        /// @return string
        fn proc_read(lua, sh, (id, max) => (u64, Option<usize>)) {
            match sh.io.borrow_mut().read_output(id, max.unwrap_or(1 << 20)).lua()? {
                Some(bytes) => Ok(LuaValue::String(lua.create_string(bytes)?)),
                None => Ok(LuaValue::Nil),
            }
        }
        /// @return nil
        fn proc_write(_, sh, (id, data) => (u64, LuaString)) { sh.io.borrow_mut().write_input(id, &data.as_bytes()).lua() }
        /// @return nil
        fn proc_close_input(_, sh, id => u64) { sh.io.borrow_mut().close_input(id).lua() }
        /// @return integer
        fn sock_listen(_, sh, path => String) { sh.io.borrow_mut().listen(path.into()).lua() }
        /// @return integer
        fn sock_connect(_, sh, path => String) { sh.io.borrow_mut().connect(path.into()).lua() }
        /// @return integer
        fn sock_accept(_, sh, id => u64) { sh.io.borrow_mut().accept(id).lua() }
        /// The bytes that came, "" when none came, nil after the peer closed.
        /// @return string
        fn sock_read(lua, sh, (id, max) => (u64, Option<usize>)) {
            match sh.io.borrow_mut().read(id, max.unwrap_or(1 << 20)).lua()? {
                Some(bytes) => Ok(LuaValue::String(lua.create_string(bytes)?)),
                None => Ok(LuaValue::Nil),
            }
        }
        /// @return nil
        fn sock_write(_, sh, (id, data) => (u64, LuaString)) { sh.io.borrow_mut().write(id, &data.as_bytes()).lua() }
        /// @return nil
        fn sock_close(_, sh, id => u64) {
            sh.io.borrow_mut().close(id);
            Ok(())
        }

        /// Connections on the control socket (crates/paw-core/src/rpc/). Push an
        /// event to one (false when it closed), list them, and tell the terminal
        /// of the input that paw handles now (0 for the terminal of paw). Also
        /// release the terminal of a connection.
        /// @return boolean
        fn rpc_push(lua, sh, (client, event, payload) => (u64, String, LuaValue)) {
            let payload: Value = from_lua(lua, payload)?;
            Ok(sh.seats.clients.push(client, &event, &payload))
        }
        /// @return {integer}
        fn rpc_clients(_, sh, () => ()) { Ok(sh.seats.clients.ids()) }
        /// @return integer
        fn rpc_version(_, _sh, () => ()) { Ok(crate::rpc::VERSION) }
        /// @return integer
        fn ui_client(_, sh, () => ()) { Ok(sh.seats.input_from.get()) }
        /// Make `seat` the seat of the turn: the screen takes the size of its
        /// terminal, and the cursor and the scroll of `paw.api` are its own.
        /// `paw.seats` calls it.
        /// @return nil
        fn ui_seat(_, sh, seat => u64) {
            sh.seats.entered.set(None);
            sh.view_state.borrow_mut().enter(seat);
            // The screen is the size of the terminal of the seat entered;
            // a seat without one (a window's) has the size there was at first.
            let (width, height) = sh.screen.sizes.borrow().get(&seat).copied().unwrap_or((80, 24));
            let mut grid = sh.screen.grid.borrow_mut();
            if (grid.width, grid.height) != (width, height) {
                grid.resize(width, height);
            }
            Ok(())
        }
        /// @return nil
        fn ui_detach(_, sh, client => u64) {
            sh.seats.detach.borrow_mut().push(client);
            Ok(())
        }

        /// @return {string}
        fn log_get(_, sh, () => ()) { Ok(sh.log.borrow().iter().cloned().collect::<Vec<_>>()) }
        /// Push the edits made until now to the engine: automation that is
        /// held is written, and files are read ahead of the playhead. The kernel
        /// does this at the end of each turn; `paw.flush` does it at once.
        /// @return nil
        fn flush(_, sh, () => ()) {
            sh.session.borrow_mut().push_edits();
            Ok(())
        }
        /// Call `func`, which delivers events to their handlers (`events_take`
        /// until none is left), and mark its start and its end: what the
        /// handlers change as a project opens is part of the opening, and
        /// starts no bake. A bug in `func` is not one of this function: it goes
        /// on as it would without it. Only the runtime calls it; an extension
        /// calls `paw.flush`.
        /// @param func function()
        /// @return nil
        fn events_deliver(_, sh, func => Function) {
            let _delivery = Delivery::begin(&sh.session);
            sh.inbox.runs_for(Cause::Kernel, || super::lua_code(|| func.call::<()>(())))
        }
        /// Call `func`, which runs the handlers of an event that Lua sends
        /// (`paw.emit`): no key asks what a handler asks, also when a key
        /// sends the event. Only the runtime calls it.
        /// @param func function()
        /// @return nil
        fn events_handle(_, sh, func => Function) {
            sh.inbox.runs_for(Cause::Kernel, || super::lua_code(|| func.call::<()>(())))
        }
        /// Call `func`, which types keys that a mapping, a macro or a script
        /// holds (`paw.keymap.feed`): no user typed them before they saw a
        /// window (`typed_unseen`). Only the runtime calls it.
        /// @param func function()
        /// @return nil
        fn keys_written(_, sh, func => Function) {
            sh.inbox.runs_for(Cause::Written, || super::lua_code(|| func.call::<()>(())))
        }
        /// Call `func`, a handler of an input that the user played, such as a
        /// key of a MIDI controller (`midi.in`): what it changes is the
        /// user's, as an edit of a key of the computer is. Only the runtime
        /// calls it, as it delivers the event.
        /// @param func function()
        /// @return nil
        fn events_as_user(_, sh, func => Function) {
            let _input = UserInput::begin(&sh.session);
            super::lua_code(|| func.call::<()>(()))
        }
        /// The change events of the edits pushed until now (`flush`), taken
        /// out of the queue, as a change list. Only the runtime calls it,
        /// inside `events_deliver`; an extension calls `paw.flush`.
        /// @return kernel_events.Changes
        fn events_take(lua, sh, () => ()) {
            let mut events = sh.session.borrow_mut().take_events();
            {
                let mut views = sh.view_state.borrow_mut();
                if events.iter().any(|ModelEvent { event, .. }| matches!(event, KernelEvent::ProjectLoaded(_))) {
                    views.project_loaded();
                }
                let session = sh.session.borrow();
                let project = &session.doc.project;
                let mut told = sh.turn_end.take_told();
                told.extend(views.take_events());
                events.extend(told.into_iter().map(|mut event| {
                    if let KernelEvent::ScopeChanged(changed) = &mut event {
                        changed.find_group(|id| project.part(id).is_some());
                    }
                    ModelEvent::from(event)
                }));
            }
            sh.calls.events(events.len());
            change_list(lua, events)
        }
    }
    Ok(())
}

/// The events of a delivery as the columns of `kernel.Changes`. An event
/// of a clip, a lane or a device puts its `id`, `part` and `stamp`
/// (`NO_ITEM` for none) in the columns and has no payload. Each other event
/// has its payload in `payload[i]`, and `NO_ITEM` in the columns. `user[i]`
/// is true for a change that the action of an input of the user made.
fn change_list(lua: &Lua, events: Vec<ModelEvent>) -> mlua::Result<Table> {
    let n = events.len();
    let column = || lua.create_table_with_capacity(n, 0);
    let (names, ids, parts, stamps) = (column()?, column()?, column()?, column()?);
    let (restored, users) = (column()?, column()?);
    let payloads = lua.create_table()?;
    for (index, ModelEvent { event, restored: back, user }) in events.into_iter().enumerate() {
        let i = index + 1;
        restored.raw_set(i, back)?;
        users.raw_set(i, user)?;
        if let Some((name, item)) = event.item() {
            let column = |value: Option<u64>| value.map_or(Ok(LuaValue::Integer(NO_ITEM)), |v| to_lua(lua, &v));
            names.raw_set(i, name)?;
            ids.raw_set(i, column(Some(item.id))?)?;
            parts.raw_set(i, column(item.part)?)?;
            stamps.raw_set(i, column(item.stamp)?)?;
            continue;
        }
        let LuaValue::Table(tagged) = to_lua(lua, &event)? else {
            return Err(mlua::Error::runtime("an event is not a table"));
        };
        names.raw_set(i, tagged.get::<LuaValue>("name")?)?;
        let payload: LuaValue = tagged.get("payload")?;
        if back && let LuaValue::Table(payload) = &payload {
            payload.set("restored", true)?;
        }
        payloads.raw_set(i, payload)?;
        for none in [&ids, &parts, &stamps] {
            none.raw_set(i, NO_ITEM)?;
        }
    }
    let list = lua.create_table_with_capacity(0, 7)?;
    list.set("name", names)?;
    list.set("id", ids)?;
    list.set("part", parts)?;
    list.set("stamp", stamps)?;
    list.set("restored", restored)?;
    list.set("user", users)?;
    list.set("payload", payloads)?;
    Ok(list)
}
