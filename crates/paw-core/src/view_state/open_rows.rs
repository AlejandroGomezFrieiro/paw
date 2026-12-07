//! The rows of the arrange view that the instance opens, the same for
//! each seat and window: the lanes and the take lanes of a part, and the return rows
//! that show their subprojects in place. `paw.lanes`, `paw.takes` and
//! `paw.nest` read and write them, and keep their rules.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::Id;

/// A return row of the arrange view that shows its subproject in place
/// (`za`), and the subproject.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct InPlaceRow {
    pub row: Id,
    pub nest: Id,
}

/// The rows of the arrange view that the instance opens, the same for
/// each seat and window: the parts with their lanes open, the parts with their take
/// lanes open, and the return rows open in place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct OpenRows {
    pub lanes: BTreeSet<Id>,
    pub takes: BTreeSet<Id>,
    #[serde(serialize_with = "in_place_rows")]
    #[schemars(with = "Vec<InPlaceRow>")]
    pub in_place: BTreeMap<Id, Id>,
}

fn in_place_rows<S: serde::Serializer>(rows: &BTreeMap<Id, Id>, out: S) -> Result<S::Ok, S::Error> {
    out.collect_seq(rows.iter().map(|(&row, &nest)| InPlaceRow { row, nest }))
}

/// A kind of row that a part opens under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OpenKind {
    /// Its automation lanes, and its clip lanes when it has two or more.
    Lanes,
    /// The lanes of the takes of its clips.
    Takes,
}

impl OpenRows {
    /// Open the rows of `kind` under `part`, or close them. Gives whether
    /// they changed.
    pub(super) fn set(&mut self, kind: OpenKind, part: Id, on: bool) -> bool {
        let set = match kind {
            OpenKind::Lanes => &mut self.lanes,
            OpenKind::Takes => &mut self.takes,
        };
        if on { set.insert(part) } else { set.remove(&part) }
    }

    /// Show the subproject `nest` in place under the return row `row`, or
    /// close the row (none). Gives whether it changed.
    pub(super) fn set_in_place(&mut self, row: Id, nest: Option<Id>) -> bool {
        match nest {
            Some(nest) => self.in_place.insert(row, nest) != Some(nest),
            None => self.in_place.remove(&row).is_some(),
        }
    }
}
