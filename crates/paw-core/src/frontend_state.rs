//! The state of the frontend that each connection that watches it
//! (`frontend.watch`) was sent, and the state after a move of the cursor
//! that the kernel makes from it with no Lua (ADR 0127, section 4).
//!
//! Lua builds the state (`paw.frontend.state`) and gives it here
//! (`paw.api.frontend_push`). This module keeps what each connection has,
//! sends only the sections that changed, and numbers each state that it
//! sends. With the state, Lua tells whether the kernel can make the state
//! of a move from it: the view that has the keys is the arrange view, and
//! nothing that only Lua knows reads the cursor. Lua also gives the
//! devices and the routing of each part (`paw.api.frontend_parts`). A turn
//! whose only redraws are moves of the cursor then sends the state from
//! here: the kernel puts the part, the beat and the clip of the cursor in
//! the kept state, and calls no Lua.
//!
//! The kernel takes a move only while each kept state has the guard of
//! now: the same scope of the keys of the cursor's row (the line of keys
//! that the state shows reads it), the same message on the command row,
//! and the transport stopped (the levels and the clock in the state do not
//! move then).

use std::collections::{BTreeMap, HashMap};

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::api::Shared;
use crate::model::Id;
use crate::view_state::{SeatId, beat_of};

/// A value of the state that Lua builds, which the kernel keeps and sends
/// as it is (`types.FrontendPayload`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub(crate) struct Payload(pub Value);

impl JsonSchema for Payload {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "FrontendPayload".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "x-teal": "FrontendPayload" })
    }
}

/// The sections of the state of a part when it is the part of the cursor:
/// its devices and where its sound goes, as `paw.frontend.state` gives
/// them.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub(crate) struct FrontendPart {
    /// The part.
    pub id: Id,
    /// The `devices` section.
    pub devices: Payload,
    /// The `routing` section.
    pub routing: Payload,
}

/// What a state of the kernel's move must find as it was when Lua built
/// the kept state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    /// The scope of the keys of the cursor's row.
    pub scope: Option<String>,
    /// The serial of the message on the command row.
    pub message: Option<u64>,
}

/// The cursor of a seat, as the state shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cursor {
    /// The part of the cursor (`selected`).
    pub part: Id,
    /// The beat of the cursor (`cursor`).
    pub beat: f64,
    /// The clip that the window shows under the cursor (`modal.clip`).
    pub clip: Option<Id>,
}

/// The seat whose turn it is, as a state of a move reads it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spot {
    pub seat: SeatId,
    pub guard: Guard,
    /// None when the cursor is on no part that exists.
    pub cursor: Option<Cursor>,
}

/// The fields of the state that go into the sections.
const SECTION_FIELDS: [&str; 8] = ["project", "parts", "clips", "devices", "routing", "kinds", "selected", "cursor"];

/// The state that Lua built last for a connection, in the seat of the
/// connection, with no section, and its guard when the kernel can make the
/// state of a move from it.
#[derive(Debug)]
struct Base {
    seat: SeatId,
    fields: Map<String, Value>,
    guard: Option<Guard>,
    /// The serial of the message on the command row when Lua built it.
    message: Option<u64>,
    /// The `bumps` of the state when Lua built it.
    bumps: u64,
}

/// What a connection that watches the state has.
#[derive(Debug)]
struct Watcher {
    /// The revision of the state that it has (`known` of
    /// `paw.frontend.state`), -1 before the first.
    revision: i64,
    /// The JSON of each section that it was sent.
    sent: BTreeMap<&'static str, String>,
    /// The JSON of the fields that it was sent last, with no section.
    tick: Option<String>,
    base: Option<Base>,
}

impl Default for Watcher {
    fn default() -> Self {
        Self { revision: -1, sent: BTreeMap::new(), tick: None, base: None }
    }
}

/// The devices and the routing of each part, for the revision of the
/// project that Lua gave them at.
#[derive(Debug, Default)]
struct PartsAt {
    bumps: Option<u64>,
    by_part: HashMap<Id, FrontendPart>,
}

/// The state of the frontend of each connection that watches it.
#[derive(Debug, Default)]
pub(crate) struct FrontendState {
    /// Goes up at each change of the state that no change of a cursor
    /// tells (`paw.frontend.bump`).
    bumps: u64,
    watchers: BTreeMap<u64, Watcher>,
    /// The number of the last state sent to each connection. It goes on
    /// after `frontend.unwatch`, and goes when the connection closes.
    sequence: HashMap<u64, u64>,
    parts: PartsAt,
}

/// A number as Lua gives it to the kernel: a whole number as an integer.
#[expect(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "the cast back checks that it is exact")]
fn lua_number(n: f64) -> Value {
    let whole = n as i64;
    if (whole as f64).to_bits() == n.to_bits() { Value::from(whole) } else { Value::from(n) }
}

/// Take the sections out of the fields of a state that has the project, as
/// `(name, value)` with the value that a missing section has. The kinds of
/// device come only in a whole state: with none, the connection keeps
/// the kinds it has.
fn take_sections(fields: &mut Map<String, Value>) -> Vec<(&'static str, Value)> {
    let mut taken: HashMap<&str, Value> = SECTION_FIELDS.iter().filter_map(|&key| fields.remove(key).map(|v| (key, v))).collect();
    let mut project = taken.remove("project").unwrap_or_default();
    let lines = project.as_object_mut().and_then(|p| p.remove("lines"));
    let mut view = Map::new();
    for key in ["selected", "cursor"] {
        if let Some(value) = taken.remove(key) {
            view.insert(key.to_owned(), value);
        }
    }
    let empty = || Value::Object(Map::new());
    let mut section = |name: &str| taken.remove(name).unwrap_or_else(empty);
    let mut sections = vec![
        ("project", project),
        ("lines", lines.unwrap_or_else(empty)),
        ("parts", section("parts")),
        ("clips", section("clips")),
        ("devices", section("devices")),
        ("routing", taken.remove("routing").unwrap_or(Value::Bool(false))),
        ("view", Value::Object(view)),
    ];
    if let Some(kinds) = taken.remove("kinds") {
        sections.push(("kinds", kinds));
    }
    sections
}

impl Watcher {
    /// The message that brings the connection from what it has to the
    /// state of `fields` and `sections`, with the next number of
    /// `sequence`; None when nothing changed.
    fn message(&mut self, fields: &Map<String, Value>, sections: Vec<(&'static str, Value)>, sequence: &mut u64) -> Option<Value> {
        let mut changed: Option<Map<String, Value>> = None;
        for (name, value) in sections {
            let text = value.to_string();
            if self.sent.get(name) == Some(&text) {
                continue;
            }
            self.sent.insert(name, text);
            changed.get_or_insert_default().insert(name.to_owned(), value);
        }
        let tick = Value::Object(fields.clone()).to_string();
        if changed.is_none() && self.tick.as_ref() == Some(&tick) {
            return None;
        }
        self.tick = Some(tick);
        let mut message = fields.clone();
        if let Some(changed) = changed {
            message.insert("sections".to_owned(), Value::Object(changed));
        }
        *sequence += 1;
        message.insert("seq".to_owned(), Value::from(*sequence));
        Some(Value::Object(message))
    }
}

impl FrontendState {
    /// The state changed in a way that no change of a cursor tells.
    pub(crate) fn bump(&mut self) {
        self.bumps += 1;
    }

    /// The revision of the state: it goes up at each bump and at each
    /// change of a cursor (`cursors`, `ViewStates::revision`).
    pub(crate) fn revision(&self, cursors: u64) -> u64 {
        self.bumps + cursors
    }

    /// The revision of the state that `client` has, -1 for none.
    pub(crate) fn known(&self, client: u64) -> i64 {
        self.watchers.get(&client).map_or(-1, |w| w.revision)
    }

    /// The number of the last state sent to `client`, 0 for none.
    pub(crate) fn sequence(&self, client: u64) -> u64 {
        self.sequence.get(&client).copied().unwrap_or(0)
    }

    /// True while a connection watches the state.
    pub(crate) fn watched(&self) -> bool {
        !self.watchers.is_empty()
    }

    /// `client` stopped to watch the state, or closed (`closed`): its next
    /// watch starts from nothing.
    pub(crate) fn forget(&mut self, client: u64, closed: bool) {
        self.watchers.remove(&client);
        if closed {
            self.sequence.remove(&client);
        }
        if self.watchers.is_empty() {
            self.parts = PartsAt::default();
        }
    }

    /// True when the devices and the routing of the parts are older than
    /// the state.
    pub(crate) fn parts_stale(&self) -> bool {
        self.parts.bumps != Some(self.bumps)
    }

    /// The devices and the routing of each part now.
    pub(crate) fn set_parts(&mut self, views: Vec<FrontendPart>) {
        self.parts = PartsAt { bumps: Some(self.bumps), by_part: views.into_iter().map(|view| (view.id, view)).collect() };
    }

    /// The message that brings `client` to the state `state` that Lua
    /// built in the seat `seat`, None when nothing changed. With `guard`,
    /// the kernel can make the state of a move from it.
    pub(crate) fn push(&mut self, client: u64, state: Map<String, Value>, seat: SeatId, guard: Option<Guard>, shown: Option<u64>) -> Option<Value> {
        let mut fields = state;
        let watcher = self.watchers.entry(client).or_default();
        let sections = if fields.contains_key("project") {
            watcher.revision = fields.get("revision").and_then(Value::as_i64).unwrap_or(-1);
            take_sections(&mut fields)
        } else {
            Vec::new()
        };
        let message = watcher.message(&fields, sections, self.sequence.entry(client).or_default());
        watcher.base = Some(Base { seat, fields, guard, message: shown, bumps: self.bumps });
        message
    }

    /// True when the kernel can make the state of each connection after a
    /// move of the cursor of the seat of `spot`. Each kept state must be
    /// of the bumps of now, and show the message of now (the message is
    /// one for all seats). A connection of another seat needs no more: its
    /// cursor did not move. A connection of the seat of `spot` also needs
    /// the guard of now and the devices of the part.
    pub(crate) fn composable(&self, spot: &Spot) -> bool {
        let mut here = false;
        for watcher in self.watchers.values() {
            let Some(base) = &watcher.base else { return false };
            if base.bumps != self.bumps || base.message != spot.guard.message {
                return false;
            }
            if base.seat == spot.seat {
                here = true;
                if base.guard.as_ref() != Some(&spot.guard) {
                    return false;
                }
            }
        }
        let fresh = || !self.parts_stale() && spot.cursor.is_some_and(|c| self.parts.by_part.contains_key(&c.part));
        self.watched() && (!here || fresh())
    }

    /// The message of each connection whose state a move of the cursor of
    /// the seat of `spot` changed, at the revision `revision`. Call it only
    /// when [`Self::composable`] is true.
    pub(crate) fn compose(&mut self, spot: &Spot, revision: u64) -> Vec<(u64, Value)> {
        let mut out = Vec::new();
        for (&client, watcher) in &mut self.watchers {
            let Some(base) = &mut watcher.base else { continue };
            base.fields.insert("revision".to_owned(), Value::from(revision));
            let mut sections = Vec::new();
            if let (true, Some(cursor)) = (base.seat == spot.seat, spot.cursor) {
                if let Some(modal) = base.fields.get_mut("modal").and_then(Value::as_object_mut) {
                    match cursor.clip {
                        Some(clip) => modal.insert("clip".to_owned(), Value::from(clip)),
                        None => modal.remove("clip"),
                    };
                }
                if let Some(view) = self.parts.by_part.get(&cursor.part) {
                    sections.push(("devices", view.devices.0.clone()));
                    sections.push(("routing", view.routing.0.clone()));
                }
                let mut place = Map::new();
                place.insert("cursor".to_owned(), lua_number(cursor.beat));
                place.insert("selected".to_owned(), Value::from(cursor.part));
                sections.push(("view", Value::Object(place)));
            }
            watcher.revision = i64::try_from(revision).unwrap_or(i64::MAX);
            let fields = base.fields.clone();
            if let Some(message) = watcher.message(&fields, sections, self.sequence.entry(client).or_default()) {
                out.push((client, message));
            }
        }
        out
    }
}

/// The seat whose turn it is, as a state of a move reads it. None while
/// the transport plays, or when the keys of the seat are not in a window
/// of the arrange view.
pub(crate) fn spot(sh: &Shared) -> Option<Spot> {
    let (playing, ..) = sh.session.borrow().playhead();
    if playing {
        return None;
    }
    let seat = sh.view_state.borrow().seat();
    let window = sh.keymap.borrow().seats.native(seat).filter(|native| native.roll.is_none() && native.mixer.is_none())?.window;
    let map = crate::api::row_map_of(sh, window);
    let cursor = sh.view_state.borrow().cursor();
    let session = sh.session.borrow();
    let project = &session.doc.project;
    let row = crate::keymap::RowAt::of_cursor(cursor, &map, project);
    let scope = row.scope(&sh.keymap.borrow().heads, window).map(str::to_owned);
    let message = sh.messages.borrow().shown().map(|m| m.serial);
    let place = cursor.part.filter(|&part| project.part(part).is_some()).map(|part| {
        let beat = beat_of(cursor.tick);
        let clip = crate::session::clip_shown(project, &map, part, beat).map(|(clip, _)| clip.id);
        Cursor { part, beat, clip }
    });
    Some(Spot { seat, guard: Guard { scope, message }, cursor: place })
}

/// Send each connection that watches the state the state after the move
/// of the cursor of the seat whose turn it is. False when the kernel
/// cannot make it: then Lua builds it.
pub(crate) fn send_move(sh: &Shared) -> bool {
    let Some(spot) = spot(sh) else { return false };
    if !sh.frontend.borrow().composable(&spot) {
        return false;
    }
    let revision = sh.frontend.borrow().revision(sh.view_state.borrow().revision());
    let messages = sh.frontend.borrow_mut().compose(&spot, revision);
    for (client, message) in messages {
        sh.seats.clients.push(client, "frontend.state", &message);
    }
    true
}

#[cfg(test)]
#[path = "frontend_state_tests.rs"]
mod tests;
