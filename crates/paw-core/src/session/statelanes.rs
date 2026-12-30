//! State lanes on the main thread.
//!
//! The engine gives a device the parts of a state it can take on its audio
//! thread (parameters, a program change, a request its controller prepared
//! as a message) on the frame of the point. What only the main thread can
//! do is done here: a plugin's whole saved state (`setState` in CLAP and
//! VST3), and a request the device could not prepare.
//!
//! - While the song plays, the session gives it when the playhead has
//!   passed the point: within a turn of the main loop, and the plugin may
//!   then take a while more to load what the state names.
//! - A render stops on the point's frame, gives it, and waits until the
//!   plugin is ready (see [`Settle`]) before it renders on. So a render
//!   has the new state from the point's frame on, the same every time.
//!
//! The explanation of state lanes in the documentation says more.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use crate::session::deadline::Deadline;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use paw_engine::Msg;

use super::Session;
use super::readback::works;
use crate::model::{AutoMode, Id, Lane, LaneState, Project, Target};
use crate::sync::{LiveDevice, LiveDevices, Mapper, is_active};

/// What each state lane last gave its device from the main thread, by the
/// lane's id: the lane as it was (its address), the device's preset count
/// ([`DeviceInst::loaded`]), and the state's index.
///
/// [`DeviceInst::loaded`]: crate::model::DeviceInst::loaded
pub(crate) type Given = HashMap<Id, (usize, u32, usize)>;

/// A state lane that has states for the main thread, with its device.
struct MainLane<'a> {
    /// The lane as the project has it: its address tells an edit of it.
    lane: &'a Arc<Lane>,
    /// The lane as the engine plays it, in beats of the song.
    played: &'a Arc<Lane>,
    device: Id,
    /// Which of its states need the main thread.
    main: &'a [bool],
}

fn main_lanes<'a>(project: &'a Project, map: &'a Mapper) -> Vec<MainLane<'a>> {
    let mut out = Vec::new();
    for part in project.all_parts() {
        if part.automation() == AutoMode::Off {
            continue;
        }
        for (lane, target) in part.targeted_lanes() {
            let (Target::State { device }, Some(main)) = (target, map.state_main().get(&lane.id)) else {
                continue;
            };
            if is_active(lane) {
                out.push(MainLane { lane, played: map.played_lane(part.id(), lane), device, main });
            }
        }
    }
    out
}

/// The index of the state a lane gives at `beat`.
fn index_at(lane: &Lane, beat: f64) -> Option<usize> {
    paw_types::automation::value_at(&lane.played(), beat).map(|v| v.round().max(0.0) as usize)
}

/// The devices that an active state lane drives: the project does not
/// take their state back from them, as it does not take an automated
/// parameter's value.
pub(crate) fn driven(project: &Project) -> Vec<Id> {
    project
        .all_parts()
        .filter(|t| t.automation() != AutoMode::Off)
        .flat_map(|t| t.targeted_lanes())
        .filter(|(l, _)| is_active(l))
        .filter_map(|(_, target)| match target {
            Target::State { device } => Some(device),
            _ => None,
        })
        .collect()
}

/// The state each active state lane of a project gives at the song's beat
/// `beat`, with its device. `map` tells how the engine plays the project.
pub(crate) fn states_at(project: &Project, map: &Mapper, beat: f64) -> Vec<(Id, Arc<LaneState>)> {
    let mut out = Vec::new();
    for part in project.all_parts() {
        if part.automation() == AutoMode::Off {
            continue;
        }
        for (lane, target) in part.targeted_lanes().filter(|(l, _)| is_active(l)) {
            if let Target::State { device } = target
                && let Some(state) = index_at(map.played_lane(part.id(), lane), beat).and_then(|i| lane.states.get(i))
            {
                out.push((device, state.clone()));
            }
        }
    }
    out
}

/// Give a device the whole of a state from the main thread, before a
/// render starts: its saved state, its request, and the parameters to set
/// (returned, to send to the render's engine).
pub(crate) fn give_all(live: &mut LiveDevice, state: &LaneState) -> Result<Vec<(u32, f32)>> {
    if let Some(controller) = live.controller.as_mut() {
        if let Some(text) = &state.state {
            let bytes = BASE64.decode(text).context("a lane's state is base64")?;
            controller.load_state(&bytes)?;
        }
        if let Some(call) = &state.call {
            controller.call(&call.method, call.data.as_bytes())?;
        }
    }
    let mut params = Vec::new();
    for (key, value) in &state.params {
        if let Some(index) = live.params.iter().position(|p| &p.key == key) {
            params.push((index as u32, *value as f32));
            if let Some(controller) = live.controller.as_mut() {
                controller.set_value(index, *value);
            }
        }
    }
    Ok(params)
}

/// Give a device the main-thread part of a state: its saved state, and a
/// request that could not be prepared for the audio thread. Returns the
/// parameters to set again after a saved state, which sets them all.
pub(crate) fn give(live: &mut LiveDevice, state: &LaneState) -> Result<Vec<(u32, f32)>> {
    if let Some(text) = &state.state {
        let bytes = BASE64.decode(text).context("a lane's state is base64")?;
        live.load_state(&bytes)?;
    }
    let controller = live
        .controller
        .as_mut()
        .context("the device takes no saved state")?;
    if let Some(call) = &state.call
        && controller
            .prepare(&call.method, call.data.as_bytes())
            .ok()
            .flatten()
            .is_none()
    {
        controller.call(&call.method, call.data.as_bytes())?;
    }
    let mut params = Vec::new();
    if state.state.is_some() {
        for (key, value) in &state.params {
            if let Some(index) = live.params.iter().position(|p| &p.key == key) {
                params.push((index as u32, *value as f32));
                if let Some(controller) = live.controller.as_mut() {
                    controller.set_value(index, *value);
                }
            }
        }
    }
    Ok(params)
}

impl Session {
    /// While the song plays, give each device the main-thread part of the
    /// state its lane is at, when that changes. Called from `idle`.
    pub(super) fn play_states(&mut self) {
        if self.engine.mirror.map().state_main().is_empty() || !self.play.playing {
            return;
        }
        let beat = self.position();
        let mut todo = Vec::new();
        for lane in main_lanes(&self.doc.project, self.engine.mirror.map()) {
            let Some(index) = index_at(lane.played, beat) else {
                continue;
            };
            let loaded = self.doc.project.device(lane.device).map_or(0, |d| d.loaded);
            let key = (Arc::as_ptr(lane.lane) as usize, loaded, index);
            if self.host.state_given.get(&lane.lane.id) == Some(&key) {
                continue;
            }
            self.host.state_given.insert(lane.lane.id, key);
            if lane.main.get(index) == Some(&true)
                && let Some(state) = lane.lane.states.get(index)
            {
                todo.push((lane.device, state.clone()));
            }
        }
        for (device, state) in todo {
            let Some(live) = self.host.live.get_mut(&device) else {
                continue;
            };
            match give(live, &state) {
                Ok(params) => {
                    if let Some(&slot) = self.engine.mirror.map().device_slots().get(&device) {
                        for (param, value) in params {
                            self.engine.handle.send(Msg::SetParam {
                                device: slot,
                                param,
                                value,
                            });
                        }
                    }
                }
                Err(err) => self
                    .doc.warnings
                    .push(format!("state `{}` of a lane: {err:#}", state.name)),
            }
        }
    }
}

/// A point of a state lane where a render stops to give a device a state
/// on the main thread.
pub(crate) struct Stop {
    /// Frames of the engine from the start of the render.
    pub frame: u64,
    pub device: Id,
    pub state: Arc<LaneState>,
}

/// The stops of a render from `start` that wait for a main-thread state,
/// in order, after the states in force at its start ([`states_at`]).
/// `frames(beat)` is the engine's frame of a beat, from the start.
pub(crate) fn render_stops(
    project: &Project,
    map: &Mapper,
    start: f64,
    frames: impl Fn(f64) -> u64,
) -> Vec<Stop> {
    let mut stops = Vec::new();
    for lane in main_lanes(project, map) {
        let mut at = index_at(lane.played, start);
        for &(beat, value) in &lane.played.points {
            let index = value.round().max(0.0) as usize;
            if beat <= start || at == Some(index) {
                continue;
            }
            at = Some(index);
            if lane.main.get(index) == Some(&true) {
                stops.push(Stop {
                    frame: frames(beat),
                    device: lane.device,
                    state: lane.lane.states[index].clone(),
                });
            }
        }
    }
    stops.sort_by_key(|s| s.frame);
    stops
}

/// The looks in a row at which a plugin must not work to be ready: a
/// thread of a plugin that runs for a moment at one look (a timer, a
/// message of the host) does not hold the render, and a plugin that
/// prepares its sound works at most looks.
const IDLE_LOOKS: u32 = 3;

/// Waiting for plugins to be ready after a new state, and before the
/// first frame of a render: until each plugin did not work (a thread of
/// its own that runs, or `paw.busy`, see [`works`]) at [`IDLE_LOOKS`]
/// looks in a row, at most `limit` of wall time. Each plugin is ready on
/// its own: the plugins need not rest at the same look. The work is in
/// other processes, which tell no event when it ends: the session looks
/// again on the frame tick of the loop.
pub(crate) struct Settle {
    deadline: Deadline,
    /// The devices that do not know the call `paw.busy`.
    no_busy: HashSet<Id>,
    /// The looks in a row at which each device did not work. A device
    /// with [`IDLE_LOOKS`] is ready, and is not looked at again.
    idle: HashMap<Id, u32>,
}

/// What one look at the plugins of a render found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Settling {
    /// A plugin is not ready yet, and the time is not over.
    Working,
    Ready,
    /// The time is over, and these devices worked at the last look: the
    /// render goes on without them ready, and says so.
    Late(Vec<Id>),
}

impl Settle {
    pub(super) fn new(limit: Duration) -> Self {
        Self { deadline: Deadline::after(limit), no_busy: HashSet::new(), idle: HashMap::new() }
    }

    /// Look at the devices `ids` (all of `live` when None) once.
    pub(super) fn look(&mut self, live: &mut LiveDevices, ids: Option<&[Id]>) -> Settling {
        let mut working = Vec::new();
        let mut resting = false;
        for (id, device) in live.iter_mut().filter(|(id, _)| ids.is_none_or(|ids| ids.contains(id))) {
            let idle = self.idle.entry(*id).or_default();
            if *idle >= IDLE_LOOKS {
                continue;
            }
            if works(*id, device, &mut self.no_busy) {
                *idle = 0;
                working.push(*id);
            } else {
                *idle += 1;
                resting |= *idle < IDLE_LOOKS;
            }
        }
        if working.is_empty() && !resting {
            Settling::Ready
        } else if self.deadline.left().is_none() {
            Settling::Late(working)
        } else {
            Settling::Working
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use base64::Engine as _;
    use serde_json::json;

    use super::{BASE64, render_stops, states_at};
    use crate::document::{ClipOpts, NestOpts, PartOpts};
    use crate::session::fake_plugin::setup;

    /// A state lane in a subproject at 60 bpm, whose block starts at beat
    /// 16 of a song at 120: its beat 4 plays at beat 24 of the song. A
    /// render and the transport give the plugin its states there.
    #[test]
    fn a_state_lane_in_a_subproject_gives_each_saved_state_where_the_song_plays_its_point() {
        let mut s = setup();
        let tempo = json!({ "mode": "own", "points": [{ "beat": 0.0, "bpm": 60.0, "ramp": false }] });
        let nest = s
            .session
            .doc
            .nest_add(NestOpts { tempo: Some(serde_json::from_value(tempo).unwrap()), ..NestOpts::default() })
            .unwrap();
        s.session.clip_add(s.part, ClipOpts { nest: Some(nest), start: 16.0, ..ClipOpts::default() }).unwrap();
        let inner = s.session.doc.part_add(PartOpts { nest: Some(nest), ..PartOpts::default() }).unwrap();
        let plugin = s.session.device_add(inner, "late", Default::default()).unwrap();
        let lane = serde_json::from_value(json!({ "target": "state", "device": plugin })).unwrap();
        let lane = s.session.lane_add(inner, lane).unwrap();
        for (name, state) in [("low", 1), ("high", 2)] {
            let state = json!({ "name": name, "state": BASE64.encode([state]) });
            s.session.doc.lane_add_state(lane, serde_json::from_value(state).unwrap()).unwrap();
        }
        s.session.lane_set_points(lane, vec![(0.0, 0.0), (4.0, 1.0)], false).unwrap();
        s.session.flush();

        let (project, map) = (&s.session.doc.project, s.session.engine.mirror.map());
        for (beat, want) in [(17.0, "low"), (23.0, "low"), (24.5, "high")] {
            let names: Vec<_> = states_at(project, map, beat).iter().map(|(_, state)| state.name.clone()).collect();
            assert_eq!(names, [want], "at beat {beat} of the song");
        }
        let stops: Vec<_> = render_stops(project, map, 16.0, |beat| beat as u64).iter().map(|stop| stop.frame).collect();
        assert_eq!(stops, [24], "a render from the start of the block waits at beat 24");

        for (beat, want) in [(17.0, 1), (24.5, 2)] {
            s.session.seek(beat);
            s.session.play();
            s.play(1);
            assert_eq!(s.values.held.load(Ordering::Relaxed), want, "the song plays from beat {beat}");
            s.session.stop();
        }
    }
}
