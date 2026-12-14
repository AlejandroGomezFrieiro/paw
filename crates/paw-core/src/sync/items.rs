//! The events that say which clips and lanes an edit added, changed or
//! removed.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::domains::{Domain, Turn};
use crate::events::{Item, KernelEvent as E};
use crate::model::{Clip, Id, Part};

/// The domain of the events of clips and lanes. It keeps no record: the
/// old snapshot is what the listeners know.
#[derive(Default)]
pub(super) struct Items;

impl Domain for Items {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let (clips, lanes) = (turn.told.items.clips, turn.told.items.lanes);
        if !clips && !lanes {
            return;
        }
        let new_parts: PartIndex = turn.new.all_parts().map(|t| (t.id(), t)).collect();
        let old_parts = &turn.old_parts;
        let touched = |id: Id| match (old_parts.get(&id), new_parts.get(&id)) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            _ => true,
        };
        let events = &mut *turn.events;
        let mut emit = |event: E| events.push(event.into());
        if clips {
            item_events(
                [E::ClipAdded, E::ClipChanged, E::ClipRemoved],
                (old_parts, &new_parts),
                &touched,
                clip_span,
                |c| (c.id, c.stamp()),
                &mut emit,
            );
        }
        if lanes {
            item_events(
                [E::LaneAdded, E::LaneChanged, E::LaneRemoved],
                (old_parts, &new_parts),
                &touched,
                |was, t| (was.map_or(Vec::new(), |w| w.curve_lanes().collect()), t.curve_lanes().collect()),
                |l| (l.id, None),
                &mut emit,
            );
        }
    }
}

pub(super) type PartIndex<'a> = BTreeMap<Id, &'a Arc<Part>>;

/// The clips of `t` that differ from those of `was`, and the same stretch
/// of `was`.
fn clip_span<'a>(was: Option<&'a Part>, t: &'a Part) -> Span<'a, Clip> {
    match was {
        Some(w) => {
            let (old, new) = t.clips.changed(&w.clips);
            (w.clips.range(old).collect(), t.clips.range(new).collect())
        }
        None => (Vec::new(), t.clips.iter().collect()),
    }
}

/// Where two states of a part's list of clips or lanes may differ: the
/// items of the state before and of the state after in that stretch.
pub(super) type Span<'a, T> = (Vec<&'a Arc<T>>, Vec<&'a Arc<T>>);

/// Report the clips or lanes that the touched parts gained, lost or
/// changed, with the events `[added, changed, removed]` of their kind.
/// `id_of` gives an item's id and its stamp (a MIDI clip's notes).
fn item_events<T>(
    [added_event, changed_event, removed_event]: [fn(Item) -> E; 3],
    (old, new): (&PartIndex, &PartIndex),
    touched: &dyn Fn(Id) -> bool,
    span: for<'a> fn(Option<&'a Part>, &'a Part) -> Span<'a, T>,
    id_of: fn(&T) -> (Id, Option<u64>),
    emit: &mut dyn FnMut(E),
) {
    let changed: Vec<(&Arc<Part>, Option<&&Arc<Part>>)> = new
        .values()
        .filter(|t| touched(t.id()))
        .map(|t| (*t, old.get(&t.id())))
        .collect();
    // Each changed part against itself as it was: items in the same place
    // are found at once, and only what is left over (added, removed, or
    // moved from one part to another) is looked up by id.
    let mut added: Vec<(Id, Id, Option<u64>)> = Vec::new();
    let mut removed: Vec<(Id, (Id, Option<u64>))> = Vec::new();
    for (t, was) in &changed {
        let (before, after) = span(was.map(|w| &***w), t);
        let mut by_id = crate::model::ByKey::new(&before[..], |x: &&Arc<T>| id_of(x).0);
        let mut matched = vec![false; before.len()];
        for item in after {
            let (id, stamp) = id_of(item);
            match by_id.position(id) {
                Some(k) => {
                    matched[k] = true;
                    if !Arc::ptr_eq(before[k], item) {
                        emit(changed_event(Item { id, part: Some(t.id()), stamp }));
                    }
                }
                None => added.push((id, t.id(), stamp)),
            }
        }
        for (k, _) in matched.iter().enumerate().filter(|(_, m)| !**m) {
            let (id, stamp) = id_of(before[k]);
            removed.push((id, (t.id(), stamp)));
        }
    }
    // Parts that are gone take their items with them.
    for (id, t) in old.iter().filter(|(id, _)| !new.contains_key(id)) {
        removed.extend(span(None, t).1.into_iter().map(|item| {
            let (item, stamp) = id_of(item);
            (item, (*id, stamp))
        }));
    }
    let mut removed: BTreeMap<Id, (Id, Option<u64>)> = removed.into_iter().collect();
    for (id, part, stamp) in added {
        let event = if removed.remove(&id).is_some() { changed_event } else { added_event };
        emit(event(Item { id, part: Some(part), stamp }));
    }
    for (id, (part, stamp)) in removed {
        emit(removed_event(Item { id, part: Some(part), stamp }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn part_with_clip(id: u64) -> Arc<Part> {
        let clip = json!({ "id": 1000 + id, "name": "", "start": 0.0, "length": 1.0, "muted": false,
            "content": { "kind": "midi", "notes": [] } });
        let mut part = Part::new(id);
        part.clips.push(Arc::new(serde_json::from_value(clip).unwrap()));
        Arc::new(part)
    }

    fn told_ids(old: &PartIndex, new: &PartIndex) -> Vec<(&'static str, u64)> {
        let mut told = Vec::new();
        item_events(
            [E::ClipAdded, E::ClipChanged, E::ClipRemoved],
            (old, new),
            &|_| true,
            clip_span,
            |clip| (clip.id, clip.stamp()),
            &mut |event| match event {
                E::ClipAdded(item) => told.push(("added", item.id)),
                E::ClipRemoved(item) => told.push(("removed", item.id)),
                other => panic!("not an addition or a removal: {other:?}"),
            },
        );
        told
    }

    #[test]
    fn the_clips_of_parts_that_come_and_go_are_told_in_the_order_of_their_part_ids() {
        let parts: Vec<Arc<Part>> = (1..=12).rev().map(part_with_clip).collect();
        let index: PartIndex = parts.iter().map(|part| (part.id(), part)).collect();
        for (what, told) in [("added", told_ids(&PartIndex::new(), &index)), ("removed", told_ids(&index, &PartIndex::new()))] {
            let want: Vec<(&str, u64)> = (1..=12).map(|id| (what, 1000 + id)).collect();
            assert_eq!(told, want, "{what}");
        }
    }
}
