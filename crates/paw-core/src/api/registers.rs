//! `paw.api`: the registers, the macros and the change that `.` does again
//! of the seat whose turn it is (`crate::keymap::Registers`). The kernel
//! keeps them. `paw.keymap.setreg`, `getreg`, `record`, `play` and `.`
//! read and write them here.

use std::borrow::Cow;
use std::collections::HashMap;

use mlua::{FromLua, Lua, LuaSerdeExt, Table as LuaTable, Value as LuaValue};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serialize;
use serde_json::Value;

use crate::keymap::{Change, Registers};

use super::Shared;
use super::typed::{Data, Many};

/// What a register holds: a table with a `kind`, as plain data. A value
/// that JSON cannot keep (a function, a userdata, a table in itself, a
/// table with numbers as keys that is not a list, a text that is not
/// UTF-8) is an error, not a loss.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub(crate) struct RegisterValue(Value);

impl FromLua for RegisterValue {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        let refused = |why: String| {
            mlua::Error::runtime(format!(
                "a register holds only data that JSON can keep (tables, texts, numbers and booleans): {why}"
            ))
        };
        lists_only(&value, &mut Vec::new()).map_err(refused)?;
        lua.from_value(value).map(Self).map_err(|err| refused(err.to_string()))
    }
}

/// An error for each table in `value` that JSON would not keep as it is:
/// a table that holds itself, and a table with number keys that is not
/// a list (JSON would drop the keys after a gap). `inside` holds the
/// tables that hold `value`.
fn lists_only(value: &LuaValue, inside: &mut Vec<LuaTable>) -> Result<(), String> {
    let LuaValue::Table(table) = value else { return Ok(()) };
    if inside.contains(table) {
        return Err("a table holds itself".to_owned());
    }
    let (mut numbers, mut largest, mut others) = (0_i64, 0_i64, 0_usize);
    inside.push(table.clone());
    for pair in table.pairs::<LuaValue, LuaValue>() {
        let (key, item) = pair.map_err(|err| err.to_string())?;
        match whole(&key) {
            Some(index) => {
                numbers += 1;
                largest = largest.max(index?);
            }
            None => others += 1,
        }
        lists_only(&item, inside)?;
    }
    inside.pop();
    if numbers > 0 && (largest != numbers || others > 0) {
        return Err("a table has number keys and is not a list from 1 with no gap".to_owned());
    }
    Ok(())
}

/// The whole number that `key` is, if it is one.
fn whole(key: &LuaValue) -> Option<Result<i64, String>> {
    match *key {
        LuaValue::Integer(index) => Some(Ok(index)),
        LuaValue::Number(number) if number.fract() == 0.0 && number.abs() < 2_f64.powi(53) => Some(Ok(number as i64)),
        LuaValue::Number(_) => Some(Err("a table has a key that is not a whole number".to_owned())),
        _ => None,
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
    /// Make `change` the change that `.` does again, or nil for none. A
    /// command that a run of `.` of the kernel types does not change it.
    fn change_set(_, sh, change: Option<Data<Change>>) -> () {
        with_registers(&sh, |registers| match change {
            Some(change) => registers.set_change(change.0),
            None => registers.clear_change(),
        });
        Ok(())
    }
    /// A visual operator of Lua names `change` as the change that `.`
    /// does again, if the command that runs changes the project. The
    /// kernel holds it until `change_keep_offer` or the next offer.
    fn change_offer(_, sh, change: Data<Change>) -> () {
        with_registers(&sh, |registers| registers.offer_change(change.0));
        Ok(())
    }
    /// Make the change that `change_offer` named the change that `.` does
    /// again. A command that a run of `.` of the kernel types does not
    /// change it.
    fn change_keep_offer(_, sh) -> () {
        with_registers(&sh, Registers::keep_offered_change);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use mlua::{FromLua, Lua};

    use super::RegisterValue;

    fn from(lua: &Lua, code: &str) -> mlua::Result<RegisterValue> {
        RegisterValue::from_lua(lua.load(code).eval()?, lua)
    }

    #[test]
    fn a_value_that_json_cannot_keep_is_an_error_with_a_message() {
        let lua = Lua::new();
        let cases = [
            ("a function", "return { kind = 'parts', f = function() end }"),
            ("a table in itself", "local t = { kind = 'parts' } t.me = t return t"),
            ("numbers as keys that are not a list", "return { kind = 'parts', rows = { [1] = 1, [5] = 5 } }"),
            ("a text that is not UTF-8", "return { kind = 'keys', keys = '\\255' }"),
        ];
        for (name, code) in cases {
            let err = from(&lua, code).expect_err(name).to_string();
            assert!(err.contains("a register holds only data that JSON can keep"), "{name}: {err}");
        }
        assert!(from(&lua, "return { kind = 'parts', parts = { { name = 'A' } } }").is_ok(), "plain data");
    }
}
