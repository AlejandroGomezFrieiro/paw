//! The typed functions of `paw.api`: what `functions!` needs to turn a
//! typed Rust function into a Lua function, and to describe it.
//!
//! A function of `functions!` takes typed arguments and gives a typed
//! result. serde converts both, and schemars describes both, so the Teal
//! declarations that tools/apidoc.lua writes (`paw.api.api_functions`)
//! come from the same types that convert the values.

use std::borrow::Cow;

use mlua::{FromLua, IntoLuaMulti, Lua, LuaSerdeExt, MultiValue, Value as LuaValue};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::to_lua;

/// What a typed function gives to Lua: one value, or each value of a
/// [`Many`]. `Out` is what mlua pushes, with no list in between.
pub(crate) trait Returns {
    type Out: IntoLuaMulti;
    /// The values for Lua.
    fn into_lua_out(self, lua: &Lua) -> mlua::Result<Self::Out>;
    /// The schema of each value, in order.
    fn schemas(generator: &mut SchemaGenerator) -> Vec<Schema>;
}

impl<T: Serialize + JsonSchema> Returns for T {
    type Out = LuaValue;

    fn into_lua_out(self, lua: &Lua) -> mlua::Result<LuaValue> {
        to_lua(lua, &self)
    }

    fn schemas(generator: &mut SchemaGenerator) -> Vec<Schema> {
        vec![generator.subschema_for::<T>()]
    }
}

/// Two values for Lua, as `return a, b` gives them. A Rust tuple is one
/// value: a list.
pub(crate) struct Many<T>(pub T);

impl<A: Returns, B: Returns> Returns for Many<(A, B)> {
    type Out = MultiValue;

    fn into_lua_out(self, lua: &Lua) -> mlua::Result<MultiValue> {
        let (a, b) = self.0;
        let mut values = a.into_lua_out(lua)?.into_lua_multi(lua)?;
        values.extend(b.into_lua_out(lua)?.into_lua_multi(lua)?);
        Ok(values)
    }

    fn schemas(generator: &mut SchemaGenerator) -> Vec<Schema> {
        let mut schemas = A::schemas(generator);
        schemas.extend(B::schemas(generator));
        schemas
    }
}

/// The last value of a [`Many`] that Lua gets only when it is `Some`:
/// `return a` in place of `return a, nil`, so `select("#", ...)` counts
/// one value.
pub(crate) struct Last<T>(pub Option<T>);

impl<T: Serialize + JsonSchema> Returns for Last<T> {
    type Out = MultiValue;

    fn into_lua_out(self, lua: &Lua) -> mlua::Result<MultiValue> {
        self.0.map(|value| to_lua(lua, &value)).transpose()?.into_iter().collect::<MultiValue>().into_lua_multi(lua)
    }

    fn schemas(generator: &mut SchemaGenerator) -> Vec<Schema> {
        vec![generator.subschema_for::<Option<T>>()]
    }
}

/// The result of the body of a typed function, for Lua.
pub(crate) fn give<R: Returns>(lua: &Lua, result: mlua::Result<R>) -> mlua::Result<R::Out> {
    result?.into_lua_out(lua)
}

/// A table argument that serde reads into `T`. Its schema is the schema of
/// `T`, so its Teal type is the record of `T`.
pub(crate) struct Data<T>(pub T);

impl<T: DeserializeOwned> FromLua for Data<T> {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        lua.from_value(value).map(Self)
    }
}

impl<T: JsonSchema> JsonSchema for Data<T> {
    fn inline_schema() -> bool {
        T::inline_schema()
    }

    fn schema_name() -> Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        T::json_schema(generator)
    }
}

/// An argument of any Lua value, which the body reads itself. Its Teal
/// type is `any`, so a function that takes one gives its forms with
/// `/// @type function(...)` lines.
pub(crate) struct Raw(pub LuaValue);

impl FromLua for Raw {
    fn from_lua(value: LuaValue, _: &Lua) -> mlua::Result<Self> {
        Ok(Self(value))
    }
}

impl JsonSchema for Raw {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "LuaValue".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "x-teal": "any" })
    }
}

/// An argument of a typed function, as tools/apidoc.lua reads it.
#[derive(Serialize)]
pub(crate) struct Param {
    pub name: &'static str,
    /// The Rust type as the source spells it: tests/api_boundary.lua makes
    /// good and wrong values from it.
    pub rust: &'static str,
    pub schema: Schema,
}

/// A typed function of `paw.api`, as tools/apidoc.lua reads it: its doc
/// comment by lines, its arguments, and the schema of each value that it
/// gives.
#[derive(Serialize)]
pub(crate) struct Signature {
    pub name: &'static str,
    pub doc: Vec<&'static str>,
    pub params: Vec<Param>,
    pub returns: Vec<Schema>,
}

impl Signature {
    /// The lines of a doc comment, without the space after each `///`.
    pub(crate) fn doc(lines: &[&'static str]) -> Vec<&'static str> {
        lines.iter().map(|line| line.strip_prefix(' ').unwrap_or(line)).collect()
    }
}
