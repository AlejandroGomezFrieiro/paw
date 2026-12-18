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

/// `Returns` for `Many` of a tuple of each size that a function gives.
macro_rules! many {
    ($first:ident $(, $rest:ident)+) => {
        impl<$first: Returns $(, $rest: Returns)+> Returns for Many<($first, $($rest),+)> {
            type Out = MultiValue;

            #[expect(non_snake_case, reason = "each value has the name of its type")]
            fn into_lua_out(self, lua: &Lua) -> mlua::Result<MultiValue> {
                let ($first, $($rest),+) = self.0;
                let mut values = $first.into_lua_out(lua)?.into_lua_multi(lua)?;
                $(values.extend($rest.into_lua_out(lua)?.into_lua_multi(lua)?);)+
                Ok(values)
            }

            fn schemas(generator: &mut SchemaGenerator) -> Vec<Schema> {
                let mut schemas = $first::schemas(generator);
                $(schemas.extend($rest::schemas(generator));)+
                schemas
            }
        }
    };
}

many!(A, B);
many!(A, B, C);
many!(A, B, C, D);
many!(A, B, C, D, E, F);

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
    /// The module of the area (`paw_core::api::clips`), for the reference.
    #[serde(skip)]
    pub area: &'static str,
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

impl Returns for Raw {
    type Out = LuaValue;

    fn into_lua_out(self, _: &Lua) -> mlua::Result<LuaValue> {
        Ok(self.0)
    }

    fn schemas(generator: &mut SchemaGenerator) -> Vec<Schema> {
        vec![generator.subschema_for::<Self>()]
    }
}

/// Bytes to or from Lua: a Lua string that need not be UTF-8. Its Teal
/// type is `string`.
pub(crate) struct Bytes(pub Vec<u8>);

impl Serialize for Bytes {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(&self.0)
    }
}

impl FromLua for Bytes {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        Ok(Self(mlua::LuaString::from_lua(value, lua)?.as_bytes().to_vec()))
    }
}

impl JsonSchema for Bytes {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        String::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        String::json_schema(generator)
    }
}

/// `hand_record!(/// why, Project, "ProjectData")`: the schema of a Rust
/// type whose Teal record runtime/lua/paw/types.tl writes by hand
/// (`types.ProjectData`). The macro takes a doc comment, which gives the
/// reason why the type has no schema of its own.
macro_rules! hand_record {
    ($(#[doc = $doc:literal])+ $type:ty, $teal:literal) => {
        $(#[doc = $doc])+
        impl schemars::JsonSchema for $type {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> std::borrow::Cow<'static, str> {
                $teal.into()
            }

            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({ "x-teal": $teal })
            }
        }
    };
}
pub(crate) use hand_record;

/// `lua_function!(/// what it does, FitRows)`: a function of Lua that a
/// function of `paw.api` takes, with the Teal function type of the same
/// name (`types.FitRows`).
macro_rules! lua_function {
    ($(#[doc = $doc:literal])+ $name:ident) => {
        $(#[doc = $doc])+
        pub(crate) struct $name(mlua::Function);

        impl mlua::FromLua for $name {
            fn from_lua(value: mlua::Value, lua: &mlua::Lua) -> mlua::Result<Self> {
                <mlua::Function as mlua::FromLua>::from_lua(value, lua).map(Self)
            }
        }

        impl schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }

            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({ "x-teal": stringify!($name) })
            }
        }
    };
}
pub(crate) use lua_function;

/// `hand_value!(Screen, "ProjectScreen")`: a JSON value that paw keeps for
/// Lua and does not read, with the Teal record that runtime/lua/paw/types.tl
/// writes by hand (`types.ProjectScreen`).
macro_rules! hand_value {
    ($(#[doc = $doc:literal])* $name:ident, $teal:literal) => {
        $(#[doc = $doc])*
        #[derive(serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub(crate) struct $name(pub serde_json::Value);

        $crate::api::typed::hand_record!(
            /// A value that paw keeps for Lua and does not read.
            $name,
            $teal
        );
    };
}
pub(crate) use hand_value;
