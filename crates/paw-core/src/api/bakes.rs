//! `paw.api`: the queue of bakes, as `paw.bakes` shows it.

use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue};

use super::{LuaResult, Shared, from_lua, to_lua};
use crate::bake::BakeJob;
use crate::model::Id;
use crate::session::RenderAsk;

pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- bakes ---
        // Each bake that paw makes or keeps: what it makes, its state
        // (`running`, `waiting`, `held`, `failed`, `ready`), why it is wanted
        // (`playing`, `visible`, `export`, `background`), how far it is, why
        // it failed, and the key of its job. The ones at work come first.
        // @return {types.Bake}
        fn bakes_list(lua, sh, () => ()) { to_lua(lua, &sh.session.borrow().bakes_list()) }
        // Let the bakes that wait for the first edit start now. Returns how
        // many waited.
        // @return integer
        fn bakes_run(_, sh, () => ()) { Ok(sh.session.borrow_mut().bakes_run()) }
        // Forget the bakes that failed, so that paw makes them again.
        // Returns how many failed.
        // @return integer
        fn bakes_retry(_, sh, () => ()) { Ok(sh.session.borrow_mut().bakes_retry()) }
        // The key of a bake's job, `{ op, version, params, inputs, output }`,
        // as 64 hexadecimal digits: the same job always has the same key.
        // @param job types.BakeJob
        // @return string
        fn bake_key(lua, _sh, job => LuaValue) {
            let job: BakeJob = from_lua(lua, job)?;
            Ok(job.input_key().to_string())
        }
        // Render a part, or a block of a subproject, as a freeze plays it,
        // in the background as a bake. The part or block plays live
        // meanwhile. The event `bake.rendered` comes when the file is in
        // the media folder, with the key that this returns. The same
        // render asked again is the same bake, and a render kept in the
        // bake cache ends at once. `kept` says so.
        // @param ask types.RenderBake
        // @return types.RenderBaked
        fn bake_render(lua, sh, ask => LuaValue) {
            let ask: RenderAsk = from_lua(lua, ask)?;
            to_lua(lua, &sh.session.borrow_mut().bake_render(&ask).lua()?)
        }
        // Stop the render of the bake with key `key`: its file is not put in
        // place. Returns false when no such render waits.
        // @return boolean
        fn bake_render_cancel(_, sh, key => String) { sh.session.borrow_mut().bake_render_cancel(&key).lua() }
        // Wait for the render of the bake with key `key` and return its file,
        // for a script. A key never waits on it.
        // @return string
        fn bake_render_wait(_, sh, key => String) {
            let file = sh.session.borrow_mut().bake_render_wait(&key).lua()?;
            Ok(file.display().to_string())
        }
        // Play the file of the bake with key `key` in place of what it
        // rendered: a clip on the lane `Freeze` of the part, as one edit.
        // Returns "frozen"; "changed" when what it renders changed while it
        // baked, and nothing is swapped; "gone" when the part or block is
        // gone.
        // @return string
        fn freeze_apply(_, sh, key => String) {
            Ok(sh.session.borrow_mut().freeze_apply(&key).lua()?.word())
        }
        // Take away the freeze of part `part`, or of block `block`: it plays
        // live again, as one edit. Returns the name of what was frozen.
        // @return string
        fn freeze_remove(_, sh, (part, block) => (Option<Id>, Option<Id>)) {
            sh.session.borrow_mut().freeze_remove(part, block).lua()
        }
        // How part or block `id` plays when it is not live: "frozen", or
        // "held" for a part whose sound is in a frozen part that it feeds.
        // Nil when it plays live.
        // @return string
        fn freeze_played(_, sh, id => Id) { Ok(sh.session.borrow().freeze_played(id)) }
        // What the freeze of part `part`, or of block `block`, was made
        // from (`key`), what it would be made from now (`now`), and the
        // groups that differ (`changed`). Nil when it is not frozen.
        // @return types.FreezeState
        fn freeze_state(lua, sh, (part, block) => (Option<Id>, Option<Id>)) {
            to_lua(lua, &sh.session.borrow().freeze_state(part, block).lua()?)
        }
        // The names of the subprojects that have a frozen block that is
        // stale: what it plays changed since it was frozen.
        // @return {string}
        fn freeze_stale(lua, sh, () => ()) { to_lua(lua, &*sh.session.borrow().freeze_stale()) }
    }
    Ok(())
}
