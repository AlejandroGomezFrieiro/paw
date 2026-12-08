//! The names that the heads of some rows show in place of the name of
//! their part, as `name_text` of `runtime/lua/paw/heads/pieces.tl` gives
//! them while the part column shows the folds: the row that stands for a
//! closed fold of parts, a folded group, the return row of a subproject
//! and a group whose faders move together.

use std::collections::HashMap;

use super::nest::{self, Places};
use super::Look;
use crate::model::{Id, Project};
use crate::rows::{RowMap, shows_place};
use crate::view_state::{WindowFolds, group_folded};

/// The name that the head of each row of `map` shows, for each row whose
/// name is not the name of its part: `Verse +3` for the row of a closed
/// fold of parts, with the parts of the fold that are still there;
/// `Drums +4` for a folded group, with its members; `⧉ Bridge ×2` (the
/// glyphs `nest` and `places`) for the return row of a subproject that the
/// window shows the place of; ` ≡` (the glyph `link`) after the name of a
/// group whose faders move together.
pub(crate) fn shown_names(map: &RowMap, folds: Option<&WindowFolds>, project: &Project, look: &Look, places: &Places) -> HashMap<Id, String> {
    let list = folds.map_or(&[][..], |folds| &folds.folds[..]);
    let mut names: HashMap<Id, String> = map
        .fold_rows
        .iter()
        .filter_map(|row| {
            let fold = list.get(usize::try_from(row.fold).ok()?.checked_sub(1)?)?;
            let count = fold.parts.iter().flatten().filter(|&&part| project.part(part).is_some()).count();
            Some((row.part, format!("{} +{count}", fold.name.as_deref().unwrap_or("Fold"))))
        })
        .collect();
    for &id in &map.parts {
        let Some(part) = project.part(id) else { continue };
        let grouped = super::is_group(part);
        let linked = grouped && part.meta.get("group_link").and_then(serde_json::Value::as_bool) == Some(true);
        let mut name = names.remove(&id).or_else(|| {
            if grouped && group_folded(list, id) {
                let members = project.parts.iter().filter(|p| p.parent == Some(id)).count();
                return Some(format!("{} +{members}", part.name));
            }
            let returned = part.returned_nest().filter(|_| shows_place(map.nest, part));
            returned.map(|nest| nest::return_name(project, part, nest, places, look))
        });
        if linked {
            let name = name.get_or_insert_with(|| part.name.clone());
            name.push(' ');
            name.push_str(&look.link);
        }
        if let Some(name) = name {
            names.insert(id, name);
        }
    }
    names
}
