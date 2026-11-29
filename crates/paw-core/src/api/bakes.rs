//! `paw.api`: the queue of bakes, as `paw.bakes` shows it.

use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue};

use super::{Shared, from_lua, to_lua};
use crate::bake::BakeJob;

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
    }
    Ok(())
}
