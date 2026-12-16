//! The reference of the Lua modules: the documented functions of the
//! modules in `runtime/lua/paw`, from the source that this program was
//! built from.

use include_dir::{Dir, include_dir};

static RUNTIME: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../runtime/lua");
/// The modules of the Lua runtime, by name, with the first words of what each is.
pub(crate) fn lua_modules() -> Vec<(String, String)> {
    let Some(dir) = RUNTIME.get_dir("paw") else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = dir
        .files()
        .filter_map(|f| {
            let name = f.path().file_stem()?.to_str()?.to_string();
            matches!(f.path().extension()?.to_str()?, "lua" | "tl").then(|| {
                let intro = f
                    .contents_utf8()
                    .and_then(|text| text.lines().next())
                    .and_then(|l| l.strip_prefix("--"))
                    .map(|l| l.trim().trim_start_matches('-').trim().to_string())
                    .unwrap_or_default();
                (name, intro)
            })
        })
        .collect();
    out.sort();
    out
}

/// The index of the Lua modules.
pub(crate) fn lua_index() -> String {
    let mut out = String::from(
        "# The Lua modules of paw\n\nEach is read as `paw://reference/lua/<module>`, and is `paw.<module>` in scripts. Made from the doc comments in `runtime/lua/paw`.\n\n",
    );
    for (name, intro) in lua_modules() {
        out.push_str(&format!("- `{name}`{}\n", if intro.is_empty() { String::new() } else { format!(": {intro}") }));
    }
    out
}

/// `key(beat: number): Key` as a script calls it, `key(beat)`: the name and
/// the parameters' names, without Teal's types, type parameters or a body
/// that follows on the same line.
fn untyped_call(rest: &str) -> String {
    let Some(open) = rest.find('(') else {
        return rest.trim_end_matches(" end").trim().to_string();
    };
    let name = rest[..open].split('<').next().unwrap_or("").trim();
    let mut depth = 0;
    let mut params: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in rest[open + 1..].chars() {
        match c {
            '(' | '{' | '<' | '[' => depth += 1,
            ')' if depth == 0 => break,
            ')' | '}' | '>' | ']' => depth -= 1,
            ',' if depth == 0 => {
                params.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    params.push(current);
    let names: Vec<&str> = params
        .iter()
        .map(|p| p.split(':').next().unwrap_or("").trim().trim_end_matches('?'))
        .filter(|p| !p.is_empty())
        .collect();
    format!("{name}({})", names.join(", "))
}

/// A module's documented functions, in the order of the file.
pub(crate) fn lua_module(module: &str) -> Option<String> {
    // A module is Lua, or Teal (Lua with types) once it is ported.
    let file = RUNTIME
        .get_file(format!("paw/{module}.lua"))
        .or_else(|| RUNTIME.get_file(format!("paw/{module}.tl")))?;
    let text = file.contents_utf8()?;
    let mut out = format!("# paw.{module}\n\n");
    // The comment at the top of the file says what the module is for.
    let intro: Vec<&str> = text
        .lines()
        .take_while(|l| l.starts_with("--") && !l.starts_with("---"))
        .map(|l| l.trim_start_matches('-').strip_prefix(' ').unwrap_or(""))
        .collect();
    if !intro.is_empty() {
        out.push_str(&intro.join("\n"));
        out.push_str("\n\n");
    }
    let mut doc: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(d) = line.strip_prefix("---") {
            doc.push(d.strip_prefix(' ').unwrap_or(d));
            continue;
        }
        let declared = line
            .strip_prefix("function M.")
            .or_else(|| line.strip_prefix("function M:"))
            .map(|rest| {
                let sep = if line.starts_with("function M:") { ":" } else { "." };
                (sep, rest.trim_end())
            });
        if let (Some((sep, rest)), false) = (declared, doc.is_empty()) {
            let call = untyped_call(rest);
            out.push_str(&format!("### `paw.{module}{sep}{call}`\n{}\n\n", doc.join("\n")));
        }
        doc.clear();
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lua_reference_has_the_documented_functions() {
        let names: Vec<String> = lua_modules().into_iter().map(|m| m.0).collect();
        assert!(names.iter().any(|n| n == "harmony"));
        let text = lua_module("harmony").unwrap();
        assert!(text.contains("### `paw.harmony.key(beat, latest)`"), "{text}");
        assert!(text.contains("The key at `beat`"));
        assert!(lua_module("no-such-module").is_none());
    }
}
