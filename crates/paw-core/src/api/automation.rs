//! `paw.api`: automation lanes.

use std::sync::Arc;

use crate::model::{Id, LaneState, Segment};
use crate::session::{ClipLanePatch, LaneOpts, LanePatch, LaneView};

use super::typed::{Data, Raw};
use super::{LuaResult, patch};

functions! {
    /// The automation lanes of a part.
    fn lane_list(_, sh, part: Id) -> Vec<LaneView<'_>> = sh.session.borrow().lane_list(part).lua();
    /// An automation lane.
    fn lane_get(_, sh, id: Id) -> LaneView<'_> = sh.session.borrow().lane_view(id).lua();
    /// Add an automation lane to a part, and give its id.
    fn lane_add(_, sh, part: Id, opts: Data<LaneOpts>) -> Id { sh.session.borrow_mut().lane_add(part, opts.0).lua() }
    /// Take a lane away.
    fn lane_remove(_, sh, id: Id) -> () { sh.session.borrow_mut().doc.lane_remove(id).lua() }
    /// Change a lane: a table of the entries to change, as `lane_get`
    /// gives them, or one `key` and its value. Only the key form clears
    /// an entry (`nil`). A clip lane (one of `lanes` of `part_get` with `takes`)
    /// takes `mute` and `arm`, a table of `armed`, `monitor` and `input`:
    /// channels such as "1/2" for an audio lane, a port for a MIDI lane.
    /// @type function(id: integer, patch: types.LaneChanges)
    /// @type function(id: integer, patch: types.ClipLaneChanges)
    /// @type function(id: integer, key: string, value: nil)
    fn lane_set(lua, sh, id: Id, key: Raw, value: Raw) -> () {
        let mut session = sh.session.borrow_mut();
        if session.doc.is_clip_lane(id) {
            let changes: ClipLanePatch = patch(lua, key.0, value.0)?;
            session.doc.clip_lane_set(id, changes).lua()
        } else {
            let changes: LanePatch = patch(lua, key.0, value.0)?;
            session.lane_patch(id, changes).lua()
        }
    }
    /// The points of a lane, `{ beat, value }` each, in order.
    fn lane_points(_, sh, id: Id) -> &[(f64, f64)] = sh.session.borrow().doc.lane_points(id).lua();
    /// Put a list of points, `{ beat, value }` each, in place of the
    /// points of a lane.
    fn lane_set_points(_, sh, id: Id, points: Data<Vec<(f64, f64)>>) -> () {
        sh.session.borrow_mut().lane_set_points(id, points.0, false).lua()
    }
    /// Add a point to a lane, or move the point at that beat.
    fn lane_add_point(_, sh, id: Id, beat: f64, value: f64) -> () {
        sh.session.borrow_mut().lane_set_points(id, vec![(beat, value)], true).lua()
    }
    /// The value of a lane at a beat, nil for a lane with no points.
    fn lane_value_at(_, sh, id: Id, beat: f64) -> Option<f64> { sh.session.borrow().doc.lane_value_at(id, beat).lua() }
    /// The value that a lane gives where the song is now, nil for a lane
    /// with no points. A lane of a subproject gives the one of the block
    /// that plays there (`part_path`).
    fn lane_value_now(_, sh, id: Id) -> Option<f64> { sh.session.borrow().lane_value_now(id).lua() }
    /// The shapes of the stretches that are not straight, `{ beat, shape, tension }`
    /// each by the beat of the point they leave: "hold" or "smooth".
    fn lane_shapes(_, sh, id: Id) -> &[Segment] = sh.session.borrow().doc.lane_shapes(id).lua();
    /// Put a list of shapes, as `lane_shapes` gives them, in place of the
    /// shapes of a lane.
    fn lane_set_shapes(_, sh, id: Id, shapes: Data<Vec<Segment>>) -> () {
        sh.session.borrow_mut().doc.lane_set_shapes(id, shapes.0).lua()
    }
    /// The states of a state lane, whole: `{ name, state, params, call =
    /// { method, data }, program, bank }` each. A point's value is the
    /// index of one, from 0.
    fn lane_states(_, sh, id: Id) -> Vec<Arc<LaneState>> { sh.session.borrow().doc.lane_states(id).lua() }
    /// Replace the states of a state lane, as one undo step. A point
    /// that names a state no longer there names the last.
    fn lane_set_states(_, sh, id: Id, states: Data<Vec<LaneState>>) -> () {
        sh.session.borrow_mut().doc.lane_set_states(id, states.0).lua()
    }
    /// Add a state to a state lane, or replace the one of its name, as
    /// one undo step. Returns its index, from 0.
    fn lane_add_state(_, sh, id: Id, state: Data<LaneState>) -> usize {
        sh.session.borrow_mut().doc.lane_add_state(id, state.0).lua()
    }
    /// A control is held (a fader under the pointer) or let go: in touch
    /// mode it writes automation for as long as it is held. The control
    /// is named as a lane's target is.
    fn automation_hold(_, sh, part: Id, target: String, device: Option<Id>, param: Option<String>, on: bool) -> () {
        sh.session.borrow_mut().automation_hold_named(part, &target, device, param, on).lua()
    }
}
