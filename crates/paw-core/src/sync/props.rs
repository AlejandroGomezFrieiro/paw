//! Property tests of the sync: the pieces that an edit sends leave the
//! engine with the events that a sync of the whole project gives it.

use std::collections::{BTreeMap, HashMap};

use paw_engine::{ClipSet, Msg, PartSlot};
use proptest::collection::vec;
use proptest::prelude::*;

use super::Mapper;
use super::testing::Syncs;
use crate::model::props::{apply, edit, project};
use crate::model::{Id, Project};

/// The clips that the engine holds for each part slot, as the messages of
/// the syncs build them: what `paw_engine`'s `apply` does with them.
#[derive(Default)]
struct Held(HashMap<PartSlot, ClipSet>);

impl Held {
    fn take(&mut self, msg: Msg) {
        match msg {
            Msg::InsertPart { slot, .. } => {
                self.0.insert(slot, ClipSet::default());
            }
            Msg::RemovePart { slot } => {
                self.0.remove(&slot);
            }
            Msg::SetClips { part, clips } => {
                self.0.insert(part, *clips);
            }
            Msg::EditClips { part, mut edit } => {
                let set = self.0.entry(part).or_default();
                assert!(set.edit(&mut edit), "the sync keeps room for each edit it sends");
            }
            _ => {}
        }
    }

    /// The events that each part of `project` plays, in the order it plays
    /// them, by the id of the part.
    fn events(&mut self, map: &Mapper, project: &Project) -> BTreeMap<Id, Vec<String>> {
        let (from, to) = (-1e9, 1e9);
        let mut out = BTreeMap::new();
        for part in &project.parts {
            let Some(set) = map.part_slot(part.id()).and_then(|slot| self.0.get_mut(&slot)) else { continue };
            set.find_sounding(from, to);
            let mut events = Vec::new();
            set.events(from, to, |e| events.push(format!("{:?} {:?}", e.beat, e.kind)));
            out.insert(part.id(), events);
        }
        out
    }
}

/// The events of `states`' last project after a sync of each in turn.
fn played(states: &[&Project]) -> BTreeMap<Id, Vec<String>> {
    let mut held = Held::default();
    let map = Syncs::default().through(states, |_, sent| sent.into_iter().for_each(|msg| held.take(msg)));
    held.events(&map, states[states.len() - 1])
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// Steps of edits of notes, clips, parts and the tempo, each synced as
    /// the session syncs it, leave each part with the events that the
    /// project of the last step plays when it is sent whole.
    #[test]
    fn edits_synced_one_by_one_give_the_events_of_the_project_sent_whole(
        project in project(),
        steps in vec(vec(edit(), 1..4), 1..6),
    ) {
        let mut states = vec![project];
        for step in &steps {
            let mut next = states[states.len() - 1].clone();
            for edit in step {
                apply(&mut next, edit);
            }
            states.push(next);
        }
        let all: Vec<&Project> = states.iter().collect();
        let last = all[all.len() - 1];
        prop_assert_eq!(played(&all), played(&[last]));
    }
}
