//! MCP resources: the manual's pages (`paw://help/<page>`, read from the
//! kernel, which knows where its docs are), the API reference
//! (`paw://reference/api`, asked of the kernel) and the reference of the
//! Lua modules (`paw://reference/lua/...`, made from the source), so that
//! an agent reads the docs itself, and the files of the skills
//! (`skill://...`, see [`crate::skills`]).

use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::answer::{HelpPage, HelpPages, HelpText, SkillFolder, SkillFolders};
use crate::lua_reference;
use crate::skills::{Catalog, Folder};
use crate::tools::{ToolError, Tools};

const HELP: &str = "paw://help/";
const LUA: &str = "paw://reference/lua/";

/// A function of `paw.api`, as `paw.api.api_reference` gives it.
#[derive(Deserialize)]
struct ApiFunction {
    /// The area of the API: the file of the kernel's source that holds it.
    area: String,
    /// How a script calls it: `clip_notes(id: Id, range: Option<Data<NoteRange>>)`.
    call: String,
    /// The lines of its comment.
    doc: Vec<String>,
}

/// The reference of `paw.api`, from the functions in the kernel's order.
fn api_reference(functions: &[ApiFunction]) -> String {
    let mut out = String::from(
        "# paw.api reference\n\nThe kernel's flat functions, called from Lua as `paw.api.name(...)`, over the control socket (`paw ctl name args...`) as a method of the same name, and from the typed Lua objects (`paw.parts()`, `part:add_clip(...)`). Indices count from 1 where they count; positions and lengths are in beats; volumes in dB. Asked of the kernel that this server drives.\n",
    );
    let mut area = "";
    for function in functions {
        if function.area != area {
            area = &function.area;
            out.push_str(&format!("\n## {area}\n"));
        }
        out.push_str(&format!("\n### `{}`\n", function.call));
        let doc: Vec<&str> = function.doc.iter().map(String::as_str).filter(|line| !line.starts_with("@type")).collect();
        if !doc.is_empty() {
            out.push_str(&format!("{}\n", doc.join("\n")));
        }
    }
    out
}

/// A resource of the list. `name` identifies it to a program, and a client
/// shows `title` to the user.
fn entry(uri: &str, name: &str, title: &str, description: &str) -> Value {
    json!({
        "uri": uri,
        "name": name,
        "title": title,
        "description": description,
        "mimeType": "text/markdown",
    })
}

impl Tools {
    /// Every resource there is. The manual's pages are asked of the kernel;
    /// without one the references are still listed.
    pub(crate) fn resources_list(&mut self) -> Vec<Value> {
        let mut out = vec![
            entry(
                "paw://reference/api",
                "paw.api",
                "paw.api reference",
                "Every kernel function (paw.api.*, and `paw ctl <name>`), with its arguments and what it does",
            ),
            entry(
                "paw://reference/lua",
                "lua",
                "Lua modules index",
                "The modules of paw's Lua runtime; read one as paw://reference/lua/<module>",
            ),
        ];
        match self.lua("help_pages", json!({})).and_then(|r| r.read::<HelpPages>()) {
            Ok(help) => {
                for HelpPage { name, group } in help.pages.iter() {
                    out.push(entry(
                        &format!("{HELP}{name}"),
                        name,
                        &format!("paw help: {name}"),
                        &format!("paw's help ({group}): the page `{name}`"),
                    ));
                }
            }
            Err(err) => tracing::debug!("the pages of the manual are not listed: {}", err.0),
        }
        out
    }

    /// The skills that the server serves now: the core's, and those of the
    /// extensions that the kernel loaded. Without a kernel, the core's only.
    pub(crate) fn skills(&mut self) -> Catalog {
        let folders = match self.lua("skill_folders", json!({})).and_then(|r| r.read::<SkillFolders>()) {
            Ok(found) => found
                .folders
                .iter()
                .map(|SkillFolder { owner, dir }| Folder { owner: owner.clone(), dir: PathBuf::from(dir) })
                .collect(),
            Err(err) => {
                tracing::debug!("the skills of the extensions are not served: {}", err.0);
                Vec::new()
            }
        };
        Catalog::build(&folders)
    }

    pub(crate) fn resource_templates(&self) -> Vec<Value> {
        vec![
            json!({
                "uriTemplate": "paw://help/{page}",
                "name": "help",
                "title": "A page of paw's manual",
                "description": "A page of paw's manual, by the name that :help knows it by; resources/list gives each page",
                "mimeType": "text/markdown",
            }),
            json!({
                "uriTemplate": "paw://reference/lua/{module}",
                "name": "lua-module",
                "title": "A Lua module's documented functions",
                "description": "The documented functions of one module of paw's Lua runtime; paw://reference/lua lists the modules",
                "mimeType": "text/markdown",
            }),
        ]
    }

    pub(crate) fn resource_read(&mut self, uri: &str) -> Result<Value, ToolError> {
        let text = if uri == "paw://reference/api" {
            let given = self.kernel.call("api_reference", json!([]))?;
            let functions: Vec<ApiFunction> = serde_json::from_str(given.as_str().unwrap_or_default())
                .map_err(|err| ToolError(format!("the kernel's API reference is not what this server reads: {err}")))?;
            api_reference(&functions)
        } else if uri == "paw://reference/lua" {
            lua_reference::lua_index()
        } else if let Some(module) = uri.strip_prefix(LUA) {
            lua_reference::lua_module(module)
                .ok_or_else(|| ToolError(format!("no Lua module `{module}`; paw://reference/lua lists them")))?
        } else if let Some(page) = uri.strip_prefix(HELP) {
            self.lua("help_page", json!({ "name": page }))?.read::<HelpText>()?.text
        } else {
            return Err(ToolError(format!("no resource `{uri}`")));
        };
        Ok(json!({ "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": text }] }))
    }
}
