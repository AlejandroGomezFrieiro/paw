//! The reference of `paw.api`: each function with its call and its `///`
//! comment, as `paw.api.api_reference` gives it to a client such as
//! paw-mcp. The typed functions describe themselves (`functions!`). A
//! function of `define!` notes itself in the Lua state when it is defined.

use mlua::Lua;
use serde::Serialize;

use super::typed::Signature;

/// A function of `define!`, as the macro sees its source.
pub(crate) struct Untyped {
    /// `module_path!()` of the area.
    pub area: &'static str,
    pub name: &'static str,
    /// The lines of its `///` comment, each with its first space.
    pub doc: &'static [&'static str],
    /// Its argument pattern: `(id, range)`, `id` or `()`.
    pub args: &'static str,
    /// The types of the pattern: `(Id, LuaValue)`, `Id` or `()`.
    pub types: &'static str,
}

/// The functions of `define!` in one Lua state, in the order of their
/// definition.
#[derive(Default)]
struct Noted(Vec<Untyped>);

/// Keep `function` for the reference of the Lua state `lua`.
pub(crate) fn note(lua: &Lua, function: Untyped) {
    if let Some(mut noted) = lua.app_data_mut::<Noted>() {
        noted.0.push(function);
        return;
    }
    lua.set_app_data(Noted(vec![function]));
}

/// One function of the reference.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The file of its area, without `.rs`: `clips`.
    pub area: &'static str,
    pub name: &'static str,
    /// How a script calls it, with the Rust type of each argument where
    /// the source gives it: `clip_notes(id: Id, range: Option<Data<NoteRange>>)`.
    pub call: String,
    /// The lines of its comment.
    pub doc: Vec<&'static str>,
}

/// Every function of `paw.api` that `functions!` or `define!` makes, by
/// area, each area in the order of its source.
pub(crate) fn entries(lua: &Lua, typed: &[Signature]) -> Vec<Entry> {
    let mut out: Vec<Entry> = typed
        .iter()
        .map(|s| {
            let params: Vec<String> = s.params.iter().map(|p| format!("{}: {}", p.name, p.rust)).collect();
            Entry {
                area: area_of(s.area),
                name: s.name,
                call: format!("{}({})", s.name, params.join(", ")),
                doc: s.doc.clone(),
            }
        })
        .collect();
    if let Some(noted) = lua.app_data_ref::<Noted>() {
        out.extend(noted.0.iter().map(|f| Entry {
            area: area_of(f.area),
            name: f.name,
            call: untyped_call(f),
            doc: Signature::doc(f.doc),
        }));
    }
    out.sort_by_key(|entry| entry.area);
    out
}

/// `clips` of `paw_core::api::clips`.
fn area_of(module: &'static str) -> &'static str {
    module.rsplit("::").next().unwrap_or(module)
}

/// `name(id: Id, range: LuaValue)` from the pattern `(id, range)` and its
/// types `(Id, LuaValue)`. A pattern with more names than types, such as
/// `(_, x)` for `LuaMultiValue`, gives the names only.
fn untyped_call(f: &Untyped) -> String {
    let names = items(f.args);
    let types = items(f.types);
    let list: Vec<String> = if names.len() == types.len() {
        names.iter().zip(&types).map(|(n, t)| format!("{n}: {t}")).collect()
    } else {
        names.iter().map(|n| (*n).to_string()).collect()
    };
    format!("{}({})", f.name, list.join(", "))
}

/// The items of `(a, b<c, d>)` at its top level, or of a single `a`.
fn items(text: &str) -> Vec<&str> {
    let text = text.trim();
    let inner = match text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        Some(inner) => inner,
        None => text,
    };
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c) in inner.char_indices() {
        match c {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(inner[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(inner[start..].trim());
    out.retain(|item| !item.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untyped_call_names_each_argument_with_its_type() {
        let cases = [
            ("(id, range)", "(Id, LuaValue)", "f(id: Id, range: LuaValue)"),
            ("t", "Option<Table>", "f(t: Option<Table>)"),
            ("()", "()", "f()"),
            ("(map, n)", "(HashMap<String, f64>, u32)", "f(map: HashMap<String, f64>, n: u32)"),
            ("(a, b, c)", "LuaMultiValue", "f(a, b, c)"),
        ];
        for (args, types, call) in cases {
            let f = Untyped { area: "paw_core::api::x", name: "f", doc: &[], args, types };
            assert_eq!(untyped_call(&f), call, "{args} => {types}");
        }
    }
}
