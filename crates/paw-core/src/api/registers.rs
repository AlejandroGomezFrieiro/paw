//! `paw.api`: the registers, the macros and the change that `.` does again
//! of the seat whose turn it is (`crate::keymap::Registers`). The kernel
//! keeps them. `paw.keymap.setreg`, `getreg`, `record`, `play` and `.`
//! read and write them here.

use std::borrow::Cow;
use std::collections::HashMap;

use mlua::serde::DeserializeOptions;
use mlua::{FromLua, Lua, LuaSerdeExt, Value as LuaValue};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serialize;
use serde_json::Value;

use crate::keymap::{Change, Registers};

use super::Shared;
use super::typed::{Data, Many};

/// What a register holds: a table with a `kind`, as plain data. A function
/// or a userdata in it from Lua is left out.
#[derive(Serialize)]
#[serde(transparent)]
pub(crate) struct RegisterValue(Value);

impl FromLua for RegisterValue {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        lua.from_value_with(value, DeserializeOptions::new().deny_unsupported_types(false)).map(Self)
    }
}

impl JsonSchema for RegisterValue {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "RegisterValue".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "x-teal": "Meta" })
    }
}

/// Run `f` on the registers of the seat whose turn it is.
fn with_registers<T>(sh: &Shared, f: impl FnOnce(&mut Registers) -> T) -> T {
    let seat = sh.view_state.borrow().seat();
    f(sh.keymap.borrow_mut().seats.registers(seat))
}

functions! {
    /// What the register `name` holds (the unnamed register for nil), a
    /// new table at each call. A letter in upper case names the register
    /// of the letter in lower case.
    fn register_get(_, sh, name: Option<String>) -> Option<RegisterValue> {
        Ok(with_registers(&sh, |registers| registers.get(name.as_deref()).cloned().map(RegisterValue)))
    }
    /// Put `value` in the unnamed register, and in the register `name`
    /// when it is given. With `yank` and no name, `value` also goes in
    /// `0`, which a delete never changes. The register `_` discards it.
    fn register_set(_, sh, value: RegisterValue, name: Option<String>, yank: Option<bool>) -> () {
        with_registers(&sh, |registers| registers.set(value.0, name.as_deref(), yank.unwrap_or(false)));
        Ok(())
    }
    /// Put `value` in the register named exactly `name`, or empty the
    /// register with nil.
    fn register_put(_, sh, name: String, value: Option<RegisterValue>) -> () {
        with_registers(&sh, |registers| registers.put(name, value.map(|value| value.0)));
        Ok(())
    }
    /// Each register that holds a value, by name: new tables.
    fn register_all(_, sh) -> HashMap<String, RegisterValue> {
        Ok(with_registers(&sh, |registers| {
            registers.all().iter().map(|(name, value)| (name.clone(), RegisterValue(value.clone()))).collect()
        }))
    }
    /// Start to record the keys that the seat types into the register
    /// `name`. False when `name` is not one letter.
    fn macro_record(_, sh, name: String) -> bool {
        Ok(with_registers(&sh, |registers| registers.record(&name)))
    }
    /// The register that a macro records into, or nil.
    fn macro_recording(_, sh) -> Option<String> {
        Ok(with_registers(&sh, |registers| registers.recording().map(str::to_owned)))
    }
    /// Add the key `key` that the seat typed to the macro that records, if
    /// one records.
    fn macro_typed(_, sh, key: String) -> () {
        with_registers(&sh, |registers| registers.typed(&key));
        Ok(())
    }
    /// End the macro that records: its register holds the keys typed since
    /// it started. Gives the name of the register, or nil when no macro
    /// records.
    fn macro_stop(_, sh) -> Option<String> {
        Ok(with_registers(&sh, Registers::stop))
    }
    /// The keys of the macro in the register `name` (`@` for the last one
    /// that played) and the name of its register, which `@@` then plays.
    /// Nil when the register holds no macro.
    fn macro_keys(_, sh, name: String) -> Many<(Option<String>, Option<String>)> {
        let found = with_registers(&sh, |registers| registers.macro_keys(&name));
        Ok(Many(found.map_or((None, None), |(keys, name)| (Some(keys), Some(name)))))
    }
    /// The change that `.` does again, or nil.
    fn change_get(_, sh) -> Option<Change> {
        Ok(with_registers(&sh, |registers| registers.change().cloned()))
    }
    /// Make `change` the change that `.` does again. A command that a run
    /// of `.` of the kernel types does not change it.
    fn change_set(_, sh, change: Data<Change>) -> () {
        with_registers(&sh, |registers| registers.set_change(change.0));
        Ok(())
    }
}
