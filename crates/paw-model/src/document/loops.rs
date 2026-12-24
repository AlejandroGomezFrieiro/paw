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
    /// The result has the outputs that are moved now, or `None` when the edit
    /// can make no loop.
    ///
    /// # Errors
    ///
    /// The edit made a loop that no default output closes. A loop that was
    /// there before is no error.
    pub(super) fn open_loops(&mut self, before: &Project) -> Result<Option<Vec<MovedOutput>>> {
        if !self.project.can_loop_since(before) {
            return Ok(None);
        }
        for moved in &self.moved.outputs {
            if self.project.output_or_root(moved.part) == moved.to {
                self.project.set_output(moved.part, Some(self.project.default_output(moved.part)));
            }
        }
        let outputs = self.project.move_looped_defaults(before);
        if let Some(found) = self.project.new_loop(before) {
            bail!("{found}");
        }
        Ok(Some(outputs))
    }

    /// Note the outputs that an edit moved ([`Document::open_loops`]).
    pub(super) fn note_moved(&mut self, outputs: Vec<MovedOutput>) {
        self.moved.outputs = outputs;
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
#[cfg(any(test, feature = "test-support"))]
pub mod strategies;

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
        assert_eq!(doc.project.feeds().find_loop(), None);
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

    /// Strings is in Bass, which is in Band, and a device of Strings listens
    /// to Band: a loop from a paw that did not refuse it.
    fn with_old_loop() -> (Song, Id) {
        let mut song = song();
        let band = add(&mut song.doc, "Band", "bus");
        let device = song.doc.new_id();
        song.doc.part_set(song.bass, PartChange::Sends(Vec::new())).unwrap();
        let mut project = song.doc.project.clone();
        for (part, group) in [(song.strings, song.bass), (song.bass, band)] {
            project.part_mut(part).unwrap().parent = Some(group);
        }
        project.set_output(song.strings, Some(song.bass));
        let key = json!({ "id": device, "kind": "compressor", "name": "key", "params": {}, "bypass": false, "sidechain": band });
        project.part_mut(song.strings).unwrap().devices_mut().unwrap().push(serde_json::from_value(key).unwrap());
        song.doc.replace(project).unwrap();
        song.doc.checkpoint(ScheduleTime::ZERO, 0.0);
        (song, band)
    }

    #[test]
    fn a_whole_project_keeps_its_loop_and_a_warning_names_it() {
        let (Song { mut doc, strings, bass, .. }, band) = with_old_loop();
        assert_eq!(doc.project.feeds().loop_with(strings, bass), Some(vec![bass, band, strings]));
        let [said] = &doc.take_warnings()[..] else { panic!("one warning") };
        assert!(said.starts_with("the routes of the song make a loop: Bass, Band, Strings, Bass."), "{said}");
    }

    /// Each edit is one that the loop has nothing to do with, or one that
    /// leaves its parts on the loop that they were on.
    #[test]
    fn an_older_loop_stops_no_edit_and_moves_no_output() {
        type Edit = fn(&mut Document, &Song, Id) -> Result<()>;
        let edits: [(&str, Edit); 5] = [
            ("delete another part", |doc, song, _| doc.part_remove(song.hall)),
            ("a send to another part", |doc, song, _| {
                doc.part_set(song.strings, PartChange::Sends(vec![Send { target: song.hall, level: 0.0, pre: false }])).map(drop)
            }),
            ("another output of another part", |doc, song, band| doc.part_set(song.hall, PartChange::Output(Some(band))).map(drop)),
            ("a new part in the group", |doc, song, _| {
                let id = add(doc, "Viola", "strip");
                doc.part_set(id, PartChange::Parent(Some(song.bass))).map(drop)
            }),
            ("the group between goes", |doc, song, band| {
                doc.part_set(song.strings, PartChange::Parent(Some(band)))?;
                doc.part_remove(song.bass)
            }),
        ];
        for (what, edit) in edits {
            let (mut song, band) = with_old_loop();
            song.doc.take_warnings();
            let mut doc = std::mem::take(&mut song.doc);
            edit(&mut doc, &song, band).unwrap_or_else(|refused| panic!("{what}: {refused}"));
            let into = doc.project.output(song.strings);
            assert!(into == Some(song.bass) || into == Some(band), "{what}: {into:?}");
            assert_eq!(doc.take_warnings(), Vec::<String>::new(), "{what}");
        }
    }

    /// The level of a send that is on the older loop changes. A new route
    /// that makes another loop is refused.
    #[test]
    fn a_route_on_an_older_loop_changes_and_a_new_loop_is_refused() {
        let (Song { mut doc, strings, bass, hall }, band) = with_old_loop();
        let mut project = doc.project.clone();
        project.set_output(strings, Some(hall));
        project.set_sends(strings, &[Send { target: bass, level: -6.0, pre: false }]);
        doc.replace(project).unwrap();
        doc.part_set(strings, PartChange::Sends(vec![Send { target: bass, level: -9.0, pre: false }])).unwrap();
        assert_eq!(doc.project.sends(strings)[0].level, -9.0);
        let refused = doc.part_set(band, PartChange::Sends(vec![Send { target: strings, level: 0.0, pre: false }]));
        assert_eq!(refused.unwrap_err().to_string(), "a send from Band into Strings makes a loop: Strings, Bass, Band, Strings");
        let refused = doc.part_set(hall, PartChange::Output(Some(strings)));
        assert_eq!(refused.unwrap_err().to_string(), "Hall into Strings makes a loop: Strings, Hall, Strings");
    }

    /// The parts of a loop that come together, as an import brings them.
    #[test]
    fn new_parts_bring_the_loop_that_they_have() {
        let (Song { doc: song, .. }, _) = with_old_loop();
        let mut doc = Document::default();
        let parts = song.project.parts;
        doc.edit(|p| {
            p.parts = parts;
            Ok(())
        })
        .unwrap();
        assert_eq!(doc.project.feeds().loops().0.len(), 1);
        assert_eq!(doc.take_warnings(), Vec::<String>::new());
    }

    /// The move of Strings is taken back with the edit, so no message names
    /// it: Hall goes, and a gap of type stops the edit.
    #[test]
    fn a_refused_edit_names_no_moved_output() {
        let Song { mut doc, strings, hall, .. } = grouped();
        let refused = doc.edit(|p| {
            let head = p.part_in(strings)?;
            head.set_channels(crate::model::graph::Channels::new(6)?);
            p.parts.retain(|part| part.id() != hall);
            p.forget_wires_of(hall);
            Ok(())
        });
        assert_eq!(refused.unwrap_err().to_string(), "Strings needs audio with channels=6, and Bass gives channels=2, and paw has no converter");
        assert_eq!(doc.take_warnings(), Vec::<String>::new());
    }

    /// An older loop goes from Strings into Bass through an output pair, and
    /// back through a send. The default output of Strings would make a loop
    /// that the open takes a route from, so it goes past Bass.
    #[test]
    fn an_output_that_closes_a_loop_with_a_send_moves_in_an_older_loop_too() {
        let Song { mut doc, strings, bass, hall } = grouped();
        let mut project = doc.project.clone();
        let device = json!({ "id": 90, "kind": "synth", "name": "synth", "params": {}, "bypass": false, "outputs": { "2": bass } });
        project.part_mut(strings).unwrap().devices_mut().unwrap().push(serde_json::from_value(device).unwrap());
        doc.replace(project).unwrap();
        doc.take_warnings();
        doc.part_remove(hall).unwrap();
        assert_eq!(doc.take_warnings(), [SAID]);
        assert_eq!(doc.project.output(strings), None);
    }
}
