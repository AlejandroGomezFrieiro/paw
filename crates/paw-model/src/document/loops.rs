//! The default outputs that paw moves because they make a loop. A part with
//! no output of its own plays into its group. When an edit gives it that
//! output and the group feeds the part, the part plays past the group
//! ([`Project::move_looped_defaults`]). So an edit such as a delete always
//! works, and it leaves no loop. An edit that itself asks for a route that
//! makes a loop is refused.

use std::collections::HashMap;

use anyhow::{Result, bail};

use super::Document;
use crate::model::graph::MovedOutput;
use crate::model::{Id, Project};

/// The outputs that paw moved in the open step.
#[derive(Clone, Debug, Default)]
pub(super) struct Moved {
    outputs: Vec<MovedOutput>,
    /// Where each part plays that a message named.
    said: HashMap<Id, Id>,
}

impl Document {
    /// Open each loop that the edit from `before` made. The outputs that
    /// paw moved earlier in the step are tried in their groups again first:
    /// a delete of many parts can also delete the reason of a move.
    pub(super) fn open_loops(&mut self, before: &Project) -> Result<()> {
        if !self.project.can_loop_since(before) {
            return Ok(());
        }
        for moved in &self.moved.outputs {
            if self.project.output_or_root(moved.part) == moved.to {
                self.project.set_output(moved.part, Some(self.project.default_output(moved.part)));
            }
        }
        let outputs = self.project.move_looped_defaults(before);
        if let Some(found) = self.project.found_loop()
            && before.found_loop().is_none()
        {
            bail!("{found}");
        }
        self.moved.outputs = outputs;
        Ok(())
    }

    /// The texts for the user since the last call: the warnings, and a line
    /// for each output that paw moved.
    pub fn take_warnings(&mut self) -> Vec<String> {
        self.say_moved();
        std::mem::take(&mut self.warnings)
    }

    /// Close the list of the moved outputs with the step.
    pub(super) fn close_moved(&mut self) {
        self.say_moved();
        self.moved = Moved::default();
    }

    fn say_moved(&mut self) {
        for moved in &self.moved.outputs {
            if self.moved.said.insert(moved.part, moved.to) != Some(moved.to) {
                self.warnings.push(moved.said(&self.project));
            }
        }
    }
}

#[cfg(test)]
mod props;

#[cfg(test)]
mod tests {
    use paw_types::schedule::ScheduleTime;
    use serde_json::json;

    use super::*;
    use crate::document::{PartChange, PartOpts};
    use crate::model::Send;

    struct Song {
        doc: Document,
        strings: Id,
        bass: Id,
        hall: Id,
    }

    fn add(doc: &mut Document, name: &str, role: &str) -> Id {
        let id = doc.part_add(PartOpts { name: Some(name.into()), ..PartOpts::default() }).unwrap();
        doc.node_set(id, serde_json::from_value(json!({ "role": role })).unwrap()).unwrap();
        id
    }

    /// Strings plays into Hall, and the bus Bass has a send to Strings.
    fn song() -> Song {
        let mut doc = Document::default();
        let bass = add(&mut doc, "Bass", "bus");
        let [strings, hall] = ["Strings", "Hall"].map(|name| add(&mut doc, name, "strip"));
        doc.part_set(strings, PartChange::Output(Some(hall))).unwrap();
        doc.part_set(bass, PartChange::Sends(vec![Send { target: strings, level: -6.0, pre: false }])).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        doc.take_warnings();
        Song { doc, strings, bass, hall }
    }

    /// Strings is in Bass, and plays into Hall.
    fn grouped() -> Song {
        let mut song = song();
        song.doc.part_set(song.strings, PartChange::Parent(Some(song.bass))).unwrap();
        song.doc.checkpoint(ScheduleTime::ZERO, 0.0);
        song
    }

    const SAID: &str = "Strings plays into Master now: into its group Bass it makes a loop: Bass, Strings, Bass";

    #[test]
    fn a_delete_of_the_output_of_a_part_that_its_group_feeds_leaves_no_loop_and_is_one_undo_step() {
        let Song { mut doc, strings, bass, hall } = grouped();
        let before = serde_json::to_value(&doc.project).unwrap();
        doc.part_remove(hall).unwrap();
        assert_eq!(doc.project.found_loop(), None);
        assert_eq!(doc.project.output(strings), None, "Bass plays into the master, so Strings does");
        assert_eq!(doc.project.sends(bass).len(), 1, "the send of the user stays");
        assert_eq!(doc.take_warnings(), [SAID]);
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        assert_eq!(doc.take_warnings(), Vec::<String>::new(), "it is said once");
        assert!(doc.undo());
        assert_eq!(serde_json::to_value(&doc.project).unwrap(), before);
    }

    #[test]
    fn a_part_that_goes_into_a_group_that_feeds_it_plays_past_the_group() {
        let Song { mut doc, strings, bass, .. } = song();
        doc.part_set(strings, PartChange::Output(None)).unwrap();
        doc.part_set(strings, PartChange::Parent(Some(bass))).unwrap();
        assert_eq!(doc.project.output(strings), None);
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        assert_eq!(doc.take_warnings(), [SAID], "the end of the step says it");
    }

    #[test]
    fn the_output_goes_to_the_next_group_that_makes_no_loop() {
        let Song { mut doc, strings, bass, hall } = grouped();
        let band = add(&mut doc, "Band", "bus");
        doc.part_set(bass, PartChange::Parent(Some(band))).unwrap();
        doc.part_remove(hall).unwrap();
        assert_eq!(doc.project.output(strings), Some(band));
    }

    /// The parts that the user selected go one after the other in one step.
    #[test]
    fn a_step_that_deletes_the_reason_too_moves_no_output() {
        let Song { mut doc, strings, bass, hall } = grouped();
        doc.part_remove(hall).unwrap();
        doc.part_set(bass, PartChange::Sends(Vec::new())).unwrap();
        assert_eq!(doc.project.output(strings), Some(bass));
        assert_eq!(doc.take_warnings(), Vec::<String>::new());
    }

    #[test]
    fn an_edit_that_asks_for_a_route_that_makes_a_loop_is_refused() {
        let Song { mut doc, strings, bass, .. } = song();
        let before = serde_json::to_value(&doc.project).unwrap();
        let refused = doc.edit(|p| {
            p.set_output(strings, Some(bass));
            Ok(())
        });
        assert_eq!(refused.unwrap_err().to_string(), "Strings into Bass makes a loop: Bass, Strings, Bass");
        assert_eq!(serde_json::to_value(&doc.project).unwrap(), before);
    }
}
