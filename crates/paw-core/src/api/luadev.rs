//! `paw.api.lua_devices*`: where devices written in Lua are found, and
//! looking at their files again (see the `paw-luadev` crate).

use std::path::Path;
use std::rc::Rc;

use paw_luadev::Scanned;
use mlua::{Lua, Table, Value as LuaValue};
use schemars::JsonSchema;
use serde::Serialize;

use super::{Shared, to_lua};

/// What `lua_devices_add` and `lua_devices_rescan` found: the kinds added
/// and changed, and the scripts that did not load.
#[derive(Serialize, JsonSchema)]
struct LuaDeviceScan {
    added: Vec<String>,
    changed: Vec<String>,
    errors: Vec<LuaDeviceError>,
}

/// A device script that did not load.
#[derive(Serialize, JsonSchema)]
struct LuaDeviceError {
    kind: String,
    path: String,
    error: String,
}

/// A device script found. `active` is false for a script that a script of
/// the same name in a directory of a higher rank hides.
#[derive(Serialize, JsonSchema)]
struct LuaDeviceScript {
    kind: String,
    path: String,
    name: String,
    category: String,
    error: Option<String>,
    active: bool,
}

/// The records that the doc lines of this area name (`types.LuaDeviceScan`).
pub(super) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<LuaDeviceScan>();
    generator.subschema_for::<LuaDeviceScript>();
}

fn scanned(lua: &Lua, scanned: Scanned) -> mlua::Result<LuaValue> {
    let errors = scanned
        .errors
        .into_iter()
        .map(|(kind, path, error)| LuaDeviceError { kind, path: path.to_string_lossy().into_owned(), error })
        .collect();
    to_lua(lua, &LuaDeviceScan { added: scanned.added, changed: scanned.changed, errors })
}

pub(crate) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    // Look for devices in `dir` from now on; a script there wins over one
    // of the same name in a directory of a lower `rank` (0 by default).
    // Returns `{ added, changed, errors }`: kinds, kinds, and
    // `{ kind, path, error }` for scripts that did not load.
    // @return types.LuaDeviceScan
    let sh = shared.clone();
    api.set(
        "lua_devices_add",
        lua.create_function(guarded!("lua_devices_add", move |lua, (dir, rank): (String, Option<u8>)| {
            let mut session = sh.session.borrow_mut();
            let found = paw_luadev::add_dir(&mut session.host.registry, Path::new(&dir), rank.unwrap_or(0));
            scanned(lua, found)
        }))?,
    )?;
    // Look in `dir` no more: a script of the same name elsewhere makes its
    // scripts' kinds from now on, or nothing does. Returns the kinds of
    // the scripts that were there.
    // @return {string}
    let sh = shared.clone();
    api.set(
        "lua_devices_remove",
        lua.create_function(guarded!("lua_devices_remove", move |_, dir: String| {
            let mut session = sh.session.borrow_mut();
            Ok(paw_luadev::remove_dir(&mut session.host.registry, Path::new(&dir)))
        }))?,
    )?;
    // Look at every script again, loading those that changed. Same answer
    // as `lua_devices_add`; `changed` are the kinds whose devices are now
    // behind their file.
    // @return types.LuaDeviceScan
    let sh = shared.clone();
    api.set(
        "lua_devices_rescan",
        lua.create_function(guarded!("lua_devices_rescan", move |lua, ()| {
            let mut session = sh.session.borrow_mut();
            scanned(lua, paw_luadev::rescan(&mut session.host.registry))
        }))?,
    )?;
    // Every script found: `{ kind, path, name, category, error, active }`,
    // `active` false for one hidden by a script of the same name in a
    // directory of a higher rank.
    // @return {types.LuaDeviceScript}
    api.set(
        "lua_devices",
        lua.create_function(guarded!("lua_devices", |lua, ()| {
            let scripts: Vec<LuaDeviceScript> = paw_luadev::scripts()
                .into_iter()
                .map(|s| LuaDeviceScript {
                    kind: s.kind,
                    path: s.path.to_string_lossy().into_owned(),
                    name: s.name,
                    category: s.category,
                    error: s.error,
                    active: s.active,
                })
                .collect();
            to_lua(lua, &scripts)
        }))?,
    )?;
    Ok(())
}
