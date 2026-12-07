//! The automatic marks of a seat (`[`, `]`, `<`, `>`, `^`, `"`): a place
//! for each timeline, the song or one subproject. `m[` and visual mode set
//! them, and `'[` goes to one. The project does not keep them: the `shada`
//! module saves them beside it.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::Id;

/// The name of an automatic mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
pub(crate) enum AutoName {
    /// The start of the last change.
    #[serde(rename = "[")]
    ChangeStart,
    /// The end of the last change.
    #[serde(rename = "]")]
    ChangeEnd,
    /// The start of the last selection.
    #[serde(rename = "<")]
    SelectionStart,
    /// The end of the last selection.
    #[serde(rename = ">")]
    SelectionEnd,
    /// Where insert mode ended last.
    #[serde(rename = "^")]
    Insert,
    /// Where the cursor was when the project closed.
    #[serde(rename = "\"")]
    Closed,
}

/// Where an automatic mark is: a beat, and the part of the cursor when it
/// was set.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct AutoPlace {
    pub beat: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
}

/// An automatic mark of a timeline: the subproject (none for the song),
/// the name and the place.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct AutoMark {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nest: Option<Id>,
    pub name: AutoName,
    pub beat: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
}

/// The automatic marks of one seat, by timeline and name.
#[derive(Debug, Default)]
pub(crate) struct AutoMarks(BTreeMap<(Option<Id>, AutoName), AutoPlace>);

impl AutoMarks {
    /// Put the mark `name` of the timeline `nest` at `place`.
    pub(crate) fn set(&mut self, nest: Option<Id>, name: AutoName, place: AutoPlace) {
        self.0.insert((nest, name), place);
    }

    /// The place of the mark `name` of the timeline `nest`.
    pub(crate) fn get(&self, nest: Option<Id>, name: AutoName) -> Option<AutoPlace> {
        self.0.get(&(nest, name)).copied()
    }

    /// Each mark, in the order of the timelines and the names.
    pub(crate) fn all(&self) -> Vec<AutoMark> {
        self.0.iter().map(|(&(nest, name), place)| AutoMark { nest, name, beat: place.beat, part: place.part }).collect()
    }

    /// Put `marks` in place of every mark.
    pub(crate) fn replace(&mut self, marks: &[AutoMark]) {
        self.0 = marks.iter().map(|mark| ((mark.nest, mark.name), AutoPlace { beat: mark.beat, part: mark.part })).collect();
    }
}
