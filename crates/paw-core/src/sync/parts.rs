//! Each part that changed, whole: its devices, its clips on and off the
//! timeline, its automation lanes, and the fader lanes that its VCAs give
//! it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use paw_engine::launch::Slots;
use paw_engine::{ClipSet, Msg, PartSlot};

use super::automation::{build_automation, release_targets, vca_volume_lane};
use super::clips::{build_clips, build_cues, cue_rows, edit_pieces, frozen_clips};
use super::devices::{add_device, update_device};
use super::domains::{Domain, Turn};
use crate::events::{Cue, Item, KernelEvent as E, PartChange, PartId};
use crate::model::freeze::Played;
use crate::model::{Id, Part};

/// The domain of the parts. The clips the engine has of each part are in
/// the [`Ledger`](super::mapper::Ledger), since a render and the cues read
/// them too.
#[derive(Default)]
pub(super) struct Parts {
    /// The fader lane each part has because of the VCAs it is in, as last
    /// sent: see [`vca_volume_lane`].
    vca_lanes: HashMap<Id, Vec<(f64, f64)>>,
}

/// How a part plays now and what it was before, worked out once for its
/// steps.
struct Look<'p> {
    /// The same part in the old snapshot, unless it only now got a slot.
    prev: Option<&'p Arc<Part>>,
    slot: PartSlot,
    plays: Played,
    /// It plays otherwise than the engine was last told (frozen, held, live).
    replayed: bool,
    /// Notes an attribute map moves by seconds land by the tempo map.
    retimed_notes: bool,
    /// A clip of the part has a new result of its stack.
    restacked: bool,
    /// A device of the part was made apart, and its lanes are built again.
    relane: bool,
}

impl Domain for Parts {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        // Frozen parts play a file, and what feeds them is held.
        let new = turn.new;
        let mut played = crate::model::freeze::played(new, &turn.asked.held_files);
        // A nest that only frozen blocks place rests, as what feeds a
        // frozen part does.
        for nest in turn.placed.resting() {
            for t in new.nest_parts(nest) {
                played.entry(t.id()).or_insert(Played::Held);
            }
        }
        let (shown, old_shown) = (turn.shown, turn.old_shown);
        let mut rerouted = new.rerouted_since(turn.old);
        for part in new.all_parts() {
            let plays = played.remove(&part.id());
            // A nest part plays a copy of its clips for each place of its
            // nest; a row also the clips of the parts in pass mode it holds.
            let now = shown.get(&part.id()).map(|e| &e.part);
            let was = old_shown.get(&part.id());
            let moved = match (now, was) {
                (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            };
            let Some(look) = look(turn, part, plays.clone().unwrap_or(Played::Live), moved, &mut rerouted) else {
                continue;
            };
            turn.told.looked.insert(part.id());
            let same_chain = devices(turn, part, &look);
            // A frozen or held part's devices are held in the engine only: the
            // model keeps its own bypass, which comes back when it thaws.
            let held = look.plays != Played::Live;
            if held || look.replayed {
                for device in part.devices() {
                    if let Some(&device_slot) = turn.map.devices.get(&device.id) {
                        (turn.send)(Msg::SetBypass { device: device_slot, bypass: device.bypass || held });
                    }
                }
            }
            // What the engine has: the part as it was played, when it was
            // expanded then or is now.
            let prev = match (now, was) {
                (None, None) => look.prev.map(|t| &**t),
                _ => look.prev.and(was).map(|t| &**t),
            };
            clips(turn, now.unwrap_or(part), prev, &look);
            cues(turn, part, &look, held);
            match plays {
                Some(plays) => turn.map.played.insert(part.id(), plays),
                None => turn.map.played.remove(&part.id()),
            };
            // A nest part's lanes play at the places of its nest, as its clips do.
            lanes(turn, now.map_or(part, |t| &**t), prev, &look, same_chain);
        }
        for (id, fields) in rerouted {
            turn.emit(E::PartChanged(PartChange { id, fields: fields.into_iter().collect(), nodes: Vec::new() }));
        }
        self.vca_lanes(turn);
        for part in turn.graph.removed().iter().copied().chain(turn.unslotted_parts().collect::<Vec<_>>()) {
            self.vca_lanes.remove(&part);
        }
    }
}

impl Parts {
    /// A part whose VCAs changed the fader lane it has from them is told
    /// so, and takes its own fader value back when it no longer has one.
    /// The parts looked at are those that changed, and the members of the
    /// VCAs that changed.
    fn vca_lanes(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let graph = turn.graph;
        let mut due: BTreeSet<Id> = graph.changed().iter().copied().collect();
        for id in graph.changed() {
            let members = graph.head_of(*id).map_or(&[][..], |vca| graph.members_of(vca));
            due.extend(members.iter().filter_map(|member| graph.part_of(*member)));
        }
        for id in due {
            let (Some(&slot), Some(part)) = (turn.map.parts.get(&id), graph.part(id)) else {
                continue;
            };
            let lane = vca_volume_lane(part, graph);
            if lane.as_ref() == self.vca_lanes.get(&id) {
                continue;
            }
            match lane {
                Some(points) => self.vca_lanes.insert(id, points),
                None => self.vca_lanes.remove(&id),
            };
            turn.map.remix.push(id);
            let automation = build_automation(part, graph, turn.map, turn.ctx);
            (turn.send)(Msg::SetAutomation { part: slot, automation: Box::new(automation) });
        }
    }
}

/// Whether a part needs looking at, its slot and its events. `None` for a
/// part that did not change, or that has no slot.
fn look<'p>(
    turn: &mut Turn<'p, '_, '_>,
    part: &'p Arc<Part>,
    plays: Played,
    moved: bool,
    rerouted: &mut BTreeMap<Id, BTreeSet<&'static str>>,
) -> Option<Look<'p>> {
    let prev = turn.old_parts.get(&part.id()).copied();
    let fresh = turn.told.fresh.contains(&part.id());
    let retimed_notes = turn.told.retimed && part.attr_map().is_some_and(|m| m.has_delay());
    let replayed = turn.map.played.get(&part.id()).unwrap_or(&Played::Live) != &plays;
    let restacked = turn.map.compiled.stacks.restacks(part);
    let relane = turn.map.relane.remove(&part.id());
    if !fresh && !replayed && !retimed_notes && !moved && !restacked && !relane && prev.is_some_and(|p| Arc::ptr_eq(p, part)) {
        return None;
    }
    match prev {
        None => {
            rerouted.remove(&part.id());
            turn.emit(E::PartAdded(PartId { id: part.id() }));
        }
        Some(p) if !Arc::ptr_eq(p, part) => {
            let mut fields = part.changed_fields(p);
            for field in rerouted.remove(&part.id()).unwrap_or_default() {
                if !fields.contains(&field) {
                    fields.push(field);
                }
            }
            turn.emit(E::PartChanged(PartChange { id: part.id(), fields, nodes: part.changed_nodes(p) }));
        }
        Some(_) => {}
    }
    Some(Look {
        // From here on, a part that has only now got a slot counts as new.
        prev: prev.filter(|_| !fresh),
        slot: *turn.map.parts.get(&part.id())?,
        plays,
        replayed,
        retimed_notes,
        restacked,
        relane,
    })
}

/// A part's devices added, set offline or back, or changed, and its plan
/// asked for. Whether the devices are the same, in the same order.
fn devices(turn: &mut Turn<'_, '_, '_>, part: &Part, look: &Look) -> bool {
    // Devices set offline or back online since: gone from the engine,
    // or made, and the chain sent again.
    let mut toggled = false;
    for device in part.devices() {
        let item = Item::on(device.id, Some(part.id()));
        match turn.old_devices.get(&device.id).map(|&(_, d)| d).filter(|_| look.prev.is_some()) {
            Some(before) if before.offline != device.offline => {
                toggled = true;
                turn.told.device_slots = true;
                if device.offline {
                    turn.ctx.live.remove(&device.id);
                    turn.map.free_device(device.id, &mut turn.removals);
                } else {
                    add_device(device, turn.map, turn.ctx, turn.send);
                }
                turn.emit(E::DeviceChanged(item));
            }
            None => {
                add_device(device, turn.map, turn.ctx, turn.send);
                turn.told.device_slots = true;
                if !turn.old_devices.contains_key(&device.id) {
                    turn.emit(E::DeviceAdded(item));
                }
            }
            Some(before) if !Arc::ptr_eq(before, device) => {
                update_device(before, device, turn.map, turn.ctx, turn.send);
                turn.emit(E::DeviceChanged(item));
            }
            Some(_) => {}
        }
    }
    let same_chain = !toggled
        && look.prev.is_some_and(|p| p.devices().iter().map(|d| d.id).eq(part.devices().iter().map(|d| d.id)));
    turn.told.plans.push((part.id(), look.prev.is_none()));
    same_chain
}

/// A part's clips on the timeline: the parts an edit changed, or all of
/// them. `prev` is what the engine has of them (for a nest part, its clips
/// as they were placed).
fn clips(turn: &mut Turn<'_, '_, '_>, part: &Part, prev: Option<&Part>, look: &Look) {
    let same_takes = prev.is_some_and(|p| p.playing_takes().eq(part.playing_takes()) && p.same_lane_stacks(part));
    let same_clips =
        !look.retimed_notes
            && same_takes
            && prev.is_some_and(|p| p.attr_map() == part.attr_map() && p.clips.same(&part.clips) && p.graph.lane_feeds == part.graph.lane_feeds);
    if !same_clips {
        turn.told.items.clips = true;
    }
    if same_clips && !look.replayed && !look.restacked {
        return;
    }
    let tempo = turn.new.tempo_map();
    // A few clips changed: the engine is sent only theirs.
    let edit = match (&look.plays, prev) {
        (Played::Live, Some(p))
            if same_takes
                && !look.replayed
                && !look.retimed_notes
                && !look.restacked
                && p.attr_map() == part.attr_map()
                && p.graph.lane_feeds == part.graph.lane_feeds =>
        {
            edit_pieces(p, part, tempo, turn.map, turn.ctx)
        }
        _ => None,
    };
    let msg = match edit {
        Some(edit) => Msg::EditClips { part: look.slot, edit: Box::new(edit) },
        None => {
            let clips = match &look.plays {
                Played::Live => build_clips(part, None, tempo, turn.map, turn.ctx),
                Played::Frozen(file) => {
                    turn.map.pieces.remove(&part.id());
                    frozen_clips(file, tempo, turn.ctx)
                }
                Played::Held => {
                    turn.map.pieces.remove(&part.id());
                    ClipSet::default()
                }
            };
            Msg::SetClips { part: look.slot, clips: Box::new(clips) }
        }
    };
    (turn.send)(msg);
}

/// A part's clips off the timeline, each in its row.
fn cues(turn: &mut Turn<'_, '_, '_>, part: &Part, look: &Look, held: bool) {
    let same_cues = (!look.retimed_notes || part.cues.is_empty())
        && look.prev.map_or(part.cues.is_empty(), |p| {
            p.attr_map() == part.attr_map() && p.cues.same(&part.cues) && p.same_lane_stacks(part)
        });
    if same_cues && (!(look.replayed || look.restacked) || part.cues.is_empty()) {
        return;
    }
    let rows = cue_rows(turn.map.cue_rows.remove(&part.id()).unwrap_or_default(), part);
    let slots = if held { Slots::default() } else { build_cues(part, &rows, turn.new.tempo_map(), turn.map, turn.ctx) };
    if !rows.is_empty() {
        turn.map.cue_rows.insert(part.id(), rows);
    }
    (turn.send)(Msg::SetSlots { part: look.slot, slots: Box::new(slots) });
    if !same_cues {
        turn.emit(E::CueChanged(Cue { part: part.id() }));
    }
}

/// A part's automation lanes, and what the lanes it lost give back.
/// `prev` is the part as the engine last had it.
fn lanes(turn: &mut Turn<'_, '_, '_>, part: &Part, prev: Option<&Part>, look: &Look, same_chain: bool) {
    let has_lanes = part.curve_lanes().next().is_some();
    let same_lanes = prev.map_or(!has_lanes, |p| part.same_curve_lanes(p));
    // A lane's compiled form names device slots, so a new chain needs it rebuilt.
    if !same_lanes || (!same_chain && has_lanes) || (look.relane && has_lanes) {
        turn.told.items.lanes |= !same_lanes;
        let automation = build_automation(part, turn.graph, turn.map, turn.ctx);
        (turn.send)(Msg::SetAutomation { part: look.slot, automation: Box::new(automation) });
    }
    if let Some(prev) = prev.filter(|_| !same_lanes) {
        release_targets(prev, part, turn.map, turn.ctx, turn.send);
    }
}
