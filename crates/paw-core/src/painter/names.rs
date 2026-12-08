//! The names that the heads of some rows show in place of the name of
//! their part, as `name_text` of `runtime/lua/paw/heads/pieces.tl` gives
//! them while the part column shows the folds: the row that stands for a
//! closed fold of parts, a folded group and a group whose faders move
//! together.

use std::collections::HashMap;

use crate::model::{Id, Project};
use crate::rows::RowMap;
use crate::view_state::{Fold, ScopeKind, WindowFolds};

/// Whether the folds of a window fold the group `group` into its row.
pub(crate) fn group_folded(folds: &[Fold], group: Id) -> bool {
    folds.iter().find(|fold| fold.kind == ScopeKind::Group && fold.id == Some(group)).is_some_and(|fold| fold.closed == Some(true))
}

/// The name that the head of each row of `map` shows, for each row whose
/// name is not the name of its part: `Verse +3` for the row of a closed
/// fold of parts, with the parts of the fold that are still there;
/// `Drums +4` for a folded group, with its members; ` ≡` (the glyph
/// `link`) after the name of a group whose faders move together.
pub(crate) fn shown_names(map: &RowMap, folds: Option<&WindowFolds>, project: &Project, link: &str) -> HashMap<Id, String> {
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
        if !super::is_group(part) {
            continue;
        }
        let folded = !names.contains_key(&id) && group_folded(list, id);
        let linked = part.meta.get("group_link").and_then(serde_json::Value::as_bool) == Some(true);
        if !folded && !linked {
            continue;
        }
        let name = names.entry(id).or_insert_with(|| part.name.clone());
        if folded {
            let members = project.parts.iter().filter(|p| p.parent == Some(id)).count();
            name.push_str(&format!(" +{members}"));
        }
        if linked {
            name.push(' ');
            name.push_str(link);
        }
    }
    names
}
