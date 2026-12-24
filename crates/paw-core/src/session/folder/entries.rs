//! The entries of the list `parts` of `project.toml` and of a `nest.toml`.

use super::*;
use super::chain_file::{OutsideLinks, OutsideSend, SendWord};
use super::left_out::Since;

/// An entry of a list of parts in `project.toml` or a `nest.toml`: the
/// name of a folder in `parts/`, or a part folder outside the project with
/// the id that the project gives its part and the links of the part that no
/// other file of the project holds. The id stays the same at each
/// open, so that the sends, outputs, groups and VCAs of other parts that
/// name the part stay true. A path with no id (written by hand) takes the
/// part's id in its folder, or a new one when the project has that id. A
/// part that was left out of a save has what changed since its file, and a
/// part from outside only whether there are new routes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged, try_from = "Value")]
pub(crate) enum PartListEntry {
    Name(String),
    Outside {
        folder: String,
        id: u64,
        #[serde(flatten)]
        links: OutsideLinks,
        #[serde(skip_serializing_if = "Option::is_none")]
        since: Option<Since>,
    },
    Since { folder: String, since: Since },
}

impl TryFrom<Value> for PartListEntry {
    type Error = String;

    fn try_from(entry: Value) -> Result<Self, String> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Table {
            folder: String,
            id: Option<u64>,
            since: Option<Since>,
            name: Option<String>,
            parent: Option<u64>,
            output: Option<u64>,
            #[serde(default)]
            sends: BTreeMap<SendWord, OutsideSend>,
        }
        if let Value::String(name) = entry {
            return Ok(Self::Name(name));
        }
        if !entry.is_object() {
            return Err("it is not a text or a table".into());
        }
        let table: Table = serde_json::from_value(entry).map_err(|e| e.to_string())?;
        let links = OutsideLinks { name: table.name, parent: table.parent, output: table.output, sends: table.sends };
        match (table.id, table.since) {
            (Some(id), since) => Ok(Self::Outside { folder: table.folder, id, links, since }),
            (None, Some(_)) if links != OutsideLinks::default() => Err("a table with a `since` and no `id` has only a `folder`".into()),
            (None, Some(since)) => Ok(Self::Since { folder: table.folder, since }),
            (None, None) => Err("a table has an `id` or a `since`".into()),
        }
    }
}

impl PartListEntry {
    /// The entries of the list `parts` of the file `file`.
    ///
    /// # Errors
    ///
    /// The first entry with a wrong form, by its place and its text, with
    /// the forms that are right.
    pub(super) fn list(parts: Value, file: &Path) -> Result<Vec<Self>> {
        let Value::Array(entries) = parts else {
            bail!("{}: `parts` is not a list. Write it as parts = [\"Bass\", \"Drums\"]", file.display());
        };
        let read = |(at, entry): (usize, Value)| {
            let text = to_toml(&entry).map(|value| value.to_string()).unwrap_or_default();
            Self::try_from(entry).map_err(|why| {
                anyhow::anyhow!(
                    "{}: entry {} of `parts` is wrong ({why}): {text}. Write the name of a folder in parts/, as \"Bass\". Write a part folder outside the project as {{ folder = \"~/library/Bass\", id = 12 }}. For a part that was left out of a save, paw writes {{ folder = \"Bass\", since = {{ names = {{ 12 = \"Drums\" }} }} }}, and the name alone is right too",
                    file.display(),
                    at + 1
                )
            })
        };
        entries.into_iter().enumerate().map(read).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_entry_is_named_by_its_place_with_the_reason_and_the_right_forms() {
        for (entry, why) in [
            (json!(12), "it is not a text or a table): 12"),
            (json!({ "folder": "Bass" }), "a table has an `id` or a `since`): { folder = \"Bass\" }"),
            (json!({ "folder": "Bass", "since": {}, "parent": 5 }), "a table with a `since` and no `id` has only a `folder`)"),
            (json!({ "folder": "Bass", "id": 1, "sends": { "2": {} } }), "a send is s1, s2 and so on, not \"2\""),
            (json!({ "folder": "Bass", "since": { "names": ["Bass"] } }), "expected a map"),
            (json!({ "folder": "Bass", "since": { "name": {} } }), "unknown field `name`"),
        ] {
            let list = json!(["Drums", entry]);
            let said = PartListEntry::list(list, Path::new("project.toml")).expect_err("a wrong entry").to_string();
            assert!(said.starts_with("project.toml: entry 2 of `parts` is wrong ("), "{said}");
            assert!(said.contains(why) && said.contains("{ folder = \"~/library/Bass\", id = 12 }"), "{said}");
        }
    }
}
