//! The values of `paw.api` as Lua gives and takes them: errors, plain
//! data, texts, integers, patches, cells and times.

use std::time::Duration;

use mlua::serde::SerializeOptions;
use mlua::{Lua, LuaSerdeExt, Value as LuaValue};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::model::NoteAttr;

pub(crate) trait LuaResult<T> {
    /// Turn an error into a Lua error with the full chain of causes.
    fn lua(self) -> mlua::Result<T>;
}

impl<T> LuaResult<T> for anyhow::Result<T> {
    fn lua(self) -> mlua::Result<T> {
        self.map_err(|err| mlua::Error::runtime(format!("{err:#}")))
    }
}

pub(crate) fn to_lua<T: serde::Serialize>(lua: &Lua, value: &T) -> mlua::Result<LuaValue> {
    lua.to_value_with(value, lua_options())
}

/// How a value goes to Lua: JSON null becomes nil, so that `if part.output
/// then` reads naturally.
fn lua_options() -> SerializeOptions {
    SerializeOptions::new()
        .serialize_none_to_null(false)
        .serialize_unit_to_null(false)
}

/// One field of a view, by its key, as [`to_lua`] gives it: `write` is the
/// view's `field` method.
pub(super) fn field_to_lua<'lua>(
    lua: &'lua Lua,
    write: impl FnOnce(mlua::serde::Serializer<'lua>) -> mlua::Result<LuaValue>,
) -> mlua::Result<LuaValue> {
    write(mlua::serde::Serializer::new_with_options(lua, lua_options()))
}

/// A text argument copied from the Lua stack into a buffer on the Rust
/// stack. `LuaString::to_str` and `as_bytes` allocate a shared counter for
/// each call: the screen API takes its text this way instead, with no
/// allocation for a text of up to `INLINE` bytes.
pub(crate) struct LuaText(smallvec::SmallVec<[u8; LuaText::INLINE]>);

impl LuaText {
    const INLINE: usize = 256;

    /// The text, an error when it is not UTF-8.
    pub(crate) fn to_str(&self) -> mlua::Result<&str> {
        std::str::from_utf8(&self.0).map_err(|e| mlua::Error::FromLuaConversionError {
            from: "string",
            to: "string".into(),
            message: Some(e.to_string()),
        })
    }
}

impl mlua::FromLua for LuaText {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        // A number is text too, as for `LuaString`.
        let text = mlua::LuaString::from_lua(value, lua)?;
        Ok(Self(smallvec::SmallVec::from_slice(&text.as_bytes())))
    }

    unsafe fn from_stack(idx: std::ffi::c_int, lua: &mlua::state::RawLua) -> mlua::Result<Self> {
        use mlua::ffi;
        let state = lua.state();
        // SAFETY: `idx` is a valid index of the stack of `state`, which mlua
        // gives. `lua_tolstring` turns a number there into its text, as Lua
        // does for a string argument. The bytes of a Lua string stay valid
        // while it is on the stack, and they are copied before this returns.
        unsafe {
            let kind = ffi::lua_type(state, idx);
            if kind != ffi::LUA_TSTRING && kind != ffi::LUA_TNUMBER {
                return Err(mlua::Error::FromLuaConversionError {
                    from: if kind == ffi::LUA_TNIL { "nil" } else { "a value that is not text" },
                    to: "string".into(),
                    message: None,
                });
            }
            let mut size = 0;
            let data = ffi::lua_tolstring(state, idx, &mut size);
            let bytes = std::slice::from_raw_parts(data.cast::<u8>(), size);
            Ok(Self(smallvec::SmallVec::from_slice(bytes)))
        }
    }
}

/// An integer as a Lua value: a Lua integer where it fits, else a number.
/// LuaJIT's integers have 64 bits; the PUC Lua of a BrowserPod pod has
/// 32 (`ptrdiff_t` in WebAssembly).
pub(crate) fn lua_integer(n: i64) -> LuaValue {
    mlua::Integer::try_from(n).map_or(LuaValue::Number(n as f64), LuaValue::Integer)
}

/// A Lua integer with 64 bits, on every Lua (see [`lua_integer`]).
#[allow(clippy::useless_conversion, reason = "mlua::Integer is i64 with LuaJIT, i32 in a pod")]
pub(crate) fn wide_integer(n: mlua::Integer) -> i64 {
    i64::from(n)
}

pub(crate) fn from_lua<T: DeserializeOwned>(lua: &Lua, value: LuaValue) -> mlua::Result<T> {
    lua.from_value(value)
}

/// The attribute of a live note from Lua: a table of `type` and `data`;
/// nil, false or type 0 for none.
pub(crate) struct LiveAttr(pub Option<NoteAttr>);

impl LiveAttr {
    /// The attribute for the engine: `Attr::NONE` for none.
    pub(crate) fn engine(self) -> paw_types::Attr {
        self.0.map_or(paw_types::Attr::NONE, Into::into)
    }
}

impl mlua::FromLua for LiveAttr {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        #[derive(Deserialize)]
        struct Given(#[serde(deserialize_with = "crate::model::de_attr")] Option<NoteAttr>);
        if value.is_nil() {
            return Ok(Self(None));
        }
        Ok(Self(from_lua::<Given>(lua, value)?.0))
    }
}

impl schemars::JsonSchema for LiveAttr {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "LiveAttr".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        generator.subschema_for::<Option<NoteAttr>>()
    }

    fn inline_schema() -> bool {
        true
    }
}

/// What a setter (`part_set`, `clip_set` ...) is given: one `key` and its
/// `value`, or a table of changes by key (a patch), in the order of their
/// names. A patch cannot clear a field: a table has no entry for nil.
pub(super) fn changes(lua: &Lua, key: LuaValue, value: LuaValue) -> mlua::Result<Vec<(String, LuaValue)>> {
    match key {
        LuaValue::Table(patch) => {
            let mut out = patch.pairs::<String, LuaValue>().collect::<mlua::Result<Vec<_>>>()?;
            out.sort_by(|a, b| a.0.cmp(&b.0));
            Ok(out)
        }
        key => Ok(vec![(from_lua::<String>(lua, key)?, value)]),
    }
}

/// What a typed setter (`clip_set`, `part_set` ...) is given, as its patch
/// `T`: a table of the changes by key, or one `key` and its `value`. Only
/// the key form can give nil, which a field of `T` reads as `null`
/// (`Patch::Clear`). An unknown key gives `T::NO_FIELD` with the key and
/// the keys that `T` has. A value of the wrong type gives an error that
/// names its key.
pub(super) fn patch<T: crate::session::Settable>(lua: &Lua, key: LuaValue, value: LuaValue) -> mlua::Result<T> {
    let table = match key {
        LuaValue::Table(table) => table,
        key => {
            let table = lua.create_table_with_capacity(0, 1)?;
            let value = if value.is_nil() { lua.null() } else { value };
            table.raw_set(key, value)?;
            table
        }
    };
    from_lua(lua, LuaValue::Table(table.clone())).map_err(|error| {
        // serde names an unknown key but not the key of a bad value: find
        // the key whose value alone fails.
        let bad = table.pairs::<LuaValue, LuaValue>().flatten().find_map(|(key, value)| {
            let one = lua.create_table_from([(key.clone(), value)]).ok()?;
            from_lua::<T>(lua, LuaValue::Table(one)).err().map(|error| (key, error))
        });
        let message = match bad {
            Some((LuaValue::String(key), error)) => {
                let error = cause(&error);
                // serde's "unknown field `x`, expected one of ..." names
                // the key and the keys of the patch, when `x` is the key
                // itself. An unknown field of a table in the value is a
                // bad value of the key.
                let key = key.display().to_string();
                match error.strip_prefix("unknown field ") {
                    Some(known) if known.starts_with(&format!("`{key}`")) => format!("{} {known}", T::NO_FIELD),
                    _ => format!("bad value for `{key}`: {error}"),
                }
            }
            _ => cause(&error),
        };
        mlua::Error::runtime(message)
    })
}

/// The message of a conversion error, without mlua's prefix.
fn cause(error: &mlua::Error) -> String {
    match error {
        mlua::Error::DeserializeError(message) => message.clone(),
        other => other.to_string(),
    }
}

/// Read an options table, where leaving the table out means all defaults.
pub(super) fn options<T: DeserializeOwned + Default>(lua: &Lua, value: LuaValue) -> mlua::Result<T> {
    if value.is_nil() {
        Ok(T::default())
    } else {
        from_lua(lua, value)
    }
}

/// A cell coordinate or size from Lua. NaN is 0, and the value is at most a
/// quarter of `i32::MAX` either way, so that a sum of two never overflows.
/// A cell that far away is off every screen anyway.
pub(super) fn cell(v: f64) -> i32 {
    const FAR: f64 = (i32::MAX / 4) as f64;
    v.floor().clamp(-FAR, FAR) as i32
}

/// A time in milliseconds from Lua as a `Duration`. A negative time or NaN
/// is none, and a time is at most a century, so that `Instant::now()` plus
/// it does not overflow.
///
/// It counts in whole nanoseconds, rounded: a whole number of milliseconds
/// gives exactly that many, so a wait of 300 ms on the manual clock lands on
/// a whole millisecond, and `as_ms` gives 300 back.
pub(crate) fn millis(ms: f64) -> Duration {
    const CENTURY_MS: f64 = 100.0 * 365.25 * 24.0 * 3600.0 * 1000.0;
    if ms.is_nan() || ms <= 0.0 {
        return Duration::ZERO;
    }
    // At most a century of nanoseconds is far below u64::MAX.
    Duration::from_nanos((ms.min(CENTURY_MS) * 1e6).round() as u64)
}

/// A `Duration` in milliseconds for Lua. The nanoseconds are divided once,
/// so a whole number of milliseconds is exact: a check such as
/// `now - last >= 50` holds at 50 ms, whatever the time since the start.
/// (`as_secs_f64() * 1000.0` rounds twice and gives 32500.999999999996 for
/// 32501 ms.)
pub(crate) fn as_ms(d: Duration) -> f64 {
    d.as_nanos() as f64 / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_huge_time_or_cell_is_kept_in_range() {
        assert_eq!(millis(1e300), Duration::from_secs(3_155_760_000), "a century");
        assert_eq!(millis(f64::NAN), Duration::ZERO);
        assert_eq!(millis(-5.0), Duration::ZERO);
        assert_eq!(millis(1500.0), Duration::from_millis(1500));
        assert_eq!(cell(1e300), i32::MAX / 4);
        assert_eq!(cell(-1e300), -(i32::MAX / 4));
        assert_eq!(cell(f64::NAN), 0);
        assert_eq!(cell(2.7), 2);
    }

    #[test]
    #[expect(clippy::float_cmp, reason = "a whole number of milliseconds is exact in a float")]
    fn whole_milliseconds_stay_whole_both_ways() {
        // A throttle of 50 ms checks `now - last < 50` at 32451 and 32501 ms:
        // both must be exact, or the second note is not heard.
        for ms in [300u64, 1001, 32_451, 32_501] {
            assert_eq!(millis(ms as f64), Duration::from_millis(ms), "{ms} ms to a duration");
            assert_eq!(as_ms(Duration::from_millis(ms)), ms as f64, "{ms} ms from a duration");
        }
        assert_eq!(as_ms(Duration::from_millis(32_501)) - as_ms(Duration::from_millis(32_451)), 50.0);
    }
}
