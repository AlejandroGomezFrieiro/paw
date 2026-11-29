//! The moves of a clip in a range: read and replaced without the rest.
//!
//! A clip of a long song has many moves. A view of one note (its own pitch
//! bend in a lane of the piano roll) reads and writes only the moves of
//! that note, so a key does not send each move of the clip to Lua and back.

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::Document;
use super::values::check_controls;
use crate::model::{ClipContent, Control, ControlKind, Id, Project};

/// Which moves of a clip: from `from` up to `to` (beats of the clip, `to`
/// not included), on the key `key`, of the type `kind` and the controller
/// `number`. A field that is not given matches each move.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ControlRange {
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub key: Option<u8>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub number: Option<u8>,
}

/// The name of a type of move, as Lua gives it.
fn kind_name(kind: &ControlKind) -> &'static str {
    match kind {
        ControlKind::Cc { .. } => "cc",
        ControlKind::Bend => "bend",
        ControlKind::Pressure => "pressure",
        ControlKind::Registered { .. } => "registered",
        ControlKind::Assignable { .. } => "assignable",
        ControlKind::Program { .. } => "program",
    }
}

impl ControlRange {
    fn matches(&self, c: &Control) -> bool {
        self.to.is_none_or(|to| c.start < to)
            && self.key.is_none_or(|key| c.key == Some(key))
            && self.kind.as_deref().is_none_or(|kind| kind_name(&c.what) == kind)
            && self.number.is_none_or(|number| matches!(c.what, ControlKind::Cc { number: n } if n == number))
    }

    /// The place of the first move at or after `from`: the moves are in
    /// the order of their start.
    fn first(&self, controls: &[Control]) -> usize {
        self.from.map_or(0, |from| controls.partition_point(|c| c.start < from))
    }

    /// The moves of `controls` in the range.
    fn of<'a>(&self, controls: &'a [Control]) -> Vec<&'a Control> {
        let to = self.to.unwrap_or(f64::INFINITY);
        controls[self.first(controls)..].iter().take_while(|c| c.start < to).filter(|c| self.matches(c)).collect()
    }
}

/// Put `new` in place of the moves of `controls` in `range`.
fn replace(controls: &mut Vec<Control>, range: &ControlRange, new: Vec<Control>) {
    let first = range.first(controls);
    let to = range.to.unwrap_or(f64::INFINITY);
    let end = first + controls[first..].partition_point(|c| c.start < to);
    let mut middle: Vec<Control> = controls.drain(first..end).filter(|c| !range.matches(c)).collect();
    middle.extend(new);
    middle.sort_by(|a, b| a.start.total_cmp(&b.start));
    controls.splice(first..first, middle);
    if !controls.is_sorted_by(|a, b| a.start <= b.start) {
        controls.sort_by(|a, b| a.start.total_cmp(&b.start));
    }
}

fn controls_mut(project: &mut Project, id: Id) -> Result<&mut Vec<Control>> {
    match &mut project.clip_mut(id).with_context(|| format!("no clip {id}"))?.content {
        ClipContent::Midi { controls, .. } => Ok(controls),
        ClipContent::Audio { .. } => bail!("clip {id} is an audio clip"),
        other => bail!("clip {id} is a clip of the kind `{}`", other.kind()),
    }
}

impl Document {
    /// The moves of a MIDI clip in `range`, in the order of their start.
    pub(crate) fn clip_controls_in(&self, id: Id, range: &ControlRange) -> Result<Vec<&Control>> {
        Ok(range.of(self.clip_controls(id)?))
    }

    /// Put `new` in place of the moves of a MIDI clip in `range`, as one edit.
    pub(crate) fn clip_replace_controls(&mut self, id: Id, range: &ControlRange, new: Vec<Control>) -> Result<()> {
        let new = check_controls(new)?;
        self.edit(|p| {
            replace(controls_mut(p, id)?, range, new);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn control(value: serde_json::Value) -> Control { serde_json::from_value(value).unwrap() }

    fn range(value: serde_json::Value) -> ControlRange { serde_json::from_value(value).unwrap() }

    /// A modulation at 0, 1 and 2, and the bend of the note on key 60 at 1
    /// and 1.5.
    fn moves() -> Vec<Control> {
        vec![
            control(json!({ "start": 0.0, "type": "cc", "number": 1, "value": 0.1 })),
            control(json!({ "start": 1.0, "type": "cc", "number": 1, "value": 0.2 })),
            control(json!({ "start": 1.0, "type": "bend", "key": 60, "value": 0.0 })),
            control(json!({ "start": 1.5, "type": "bend", "key": 60, "value": 0.25 })),
            control(json!({ "start": 2.0, "type": "cc", "number": 1, "value": 0.3 })),
        ]
    }

    #[test]
    fn a_range_finds_the_moves_of_one_note() {
        let all = moves();
        let note = range(json!({ "from": 1.0, "to": 2.0, "key": 60, "type": "bend" }));
        let found: Vec<f64> = note.of(&all).iter().map(|c| c.value).collect();
        assert_eq!(found, [0.0, 0.25], "the bend of the note, not the modulation at 1 nor the move at 2");
        let modulation = range(json!({ "type": "cc", "number": 1 }));
        assert_eq!(modulation.of(&all).len(), 3, "with no times, every move of CC 1");
    }

    #[test]
    fn a_replace_keeps_the_moves_outside_the_range() {
        let mut all = moves();
        let note = range(json!({ "from": 1.0, "to": 2.0, "key": 60, "type": "bend" }));
        replace(&mut all, &note, vec![control(json!({ "start": 1.25, "type": "bend", "key": 60, "value": 0.5 }))]);
        let after: Vec<(f64, f64)> = all.iter().map(|c| (c.start, c.value)).collect();
        assert_eq!(after, [(0.0, 0.1), (1.0, 0.2), (1.25, 0.5), (2.0, 0.3)], "the new bend in place of the old two");
    }
}
