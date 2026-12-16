//! The marks of a layer: what one module marks on the rows of a view (a
//! sign on a clip, a stretch of time on the ruler). The module gives the
//! whole layer again when its data changes. The kernel keeps the last
//! value of each layer and draws the marks on each frame, with no call to
//! the module.

use serde::{Deserialize, Serialize};

use crate::description::ContractError;

/// The marks of one layer of a view.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MarkLayer {
    /// The order of the layers: a layer with a higher priority draws over
    /// a layer with a lower one.
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub marks: Vec<Mark>,
}

/// One mark: a text and a style on a part, a clip or a stretch of time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ViewMark", into = "ViewMark")]
pub struct Mark {
    pub target: Target,
    pub text: String,
    pub style: String,
    pub place: MarkPlace,
}

/// What a mark is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// The head of a part, by its id.
    Part(u64),
    /// A clip, by its id.
    Clip(u64),
    /// The time from one beat to another, down the timeline of the parts
    /// in the arrange view. A mark at one beat has `from` equal to `to`.
    Time { from: f64, to: f64 },
}

/// Where a mark sits in the cells of what it is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum MarkPlace {
    /// The text at the first cell.
    #[default]
    Start,
    /// The text at the last cell.
    End,
    /// The style on each cell, and the text at the first cell.
    Over,
}

/// A mark as Lua writes it: one of `part`, `clip` or `from`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ViewMark {
    /// The id of the part whose head the mark is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<u64>,
    /// The id of the clip that the mark is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<u64>,
    /// The beat where a mark on a stretch of time starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    /// The beat where a mark on a stretch of time ends: `from` if not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// The text of the mark: a sign or a word.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The highlight group of the mark.
    pub style: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<MarkPlace>,
}

crate::wire_schema!(Mark, ViewMark);

impl TryFrom<ViewMark> for Mark {
    type Error = ContractError;

    fn try_from(spec: ViewMark) -> Result<Self, ContractError> {
        let time = spec.from.map(|from| Target::Time { from, to: spec.to.unwrap_or(from) });
        let targets: Vec<Target> = [spec.part.map(Target::Part), spec.clip.map(Target::Clip), time].into_iter().flatten().collect();
        let [target] = targets[..] else {
            return Err(ContractError::MarkTargets { count: targets.len() });
        };
        match target {
            Target::Time { from, to } if !from.is_finite() || !to.is_finite() => {
                return Err(ContractError::NotFinite { beat: if from.is_finite() { to } else { from } });
            }
            Target::Time { from, to } if to < from => return Err(ContractError::EndBeforeStart { from, to }),
            Target::Part(_) | Target::Clip(_) if spec.to.is_some() => return Err(ContractError::ToWithoutFrom),
            _ => {}
        }
        Ok(Mark { target, text: spec.text, style: spec.style, place: spec.place.unwrap_or_default() })
    }
}

impl From<Mark> for ViewMark {
    fn from(mark: Mark) -> Self {
        let mut spec = ViewMark {
            text: mark.text,
            style: mark.style,
            place: (mark.place != MarkPlace::Start).then_some(mark.place),
            ..ViewMark::default()
        };
        match mark.target {
            Target::Part(part) => spec.part = Some(part),
            Target::Clip(clip) => spec.clip = Some(clip),
            Target::Time { from, to } => (spec.from, spec.to) = (Some(from), to.total_cmp(&from).is_ne().then_some(to)),
        }
        spec
    }
}
