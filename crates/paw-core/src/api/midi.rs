//! `paw.api`: MIDI ports in and out.

#![expect(
    clippy::allow_attributes_without_reason,
    reason = "debt: pay down"
)]
#![expect(clippy::allow_attributes, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use std::borrow::Cow;

use mlua::{FromLua, Lua, Value as LuaValue};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use paw_types::{EventKind, ump};
use serde::Deserialize;
use serde::de::IntoDeserializer;

use crate::model::{Control, Id, NoteAttr};

use crate::session::MidiPortView;

use super::{LuaResult, from_lua};

/// The `type` of a MIDI event from Lua.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum MidiType {
    NoteOn,
    NoteOff,
    Cc,
    Bend,
    Pressure,
    Registered,
    Assignable,
    Program,
}

impl MidiType {
    /// The type that `word` names; an error that lists the types if none.
    fn of(word: &str) -> mlua::Result<Self> {
        Self::deserialize(word.into_deserializer()).map_err(|_: serde::de::value::Error| {
            mlua::Error::runtime(format!(
                "a MIDI event has no type `{word}`: use note_on, note_off, cc, bend, pressure, \
                 registered, assignable or program"
            ))
        })
    }
}

/// A note from Lua as if from a MIDI port: `{ type = "note_on", pitch = 60, velocity = 100 }`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MidiEventOpts {
    pitch: Option<u8>,
    velocity: Option<f64>,
    // Read from the table before the rest; named here so that they are allowed.
    #[allow(dead_code)]
    #[serde(rename = "type")]
    kind: MidiType,
    #[allow(dead_code)]
    channel: Option<u8>,
    /// A note-on's MIDI 2.0 attribute.
    #[serde(default, deserialize_with = "crate::model::de_attr")]
    attr: Option<NoteAttr>,
}

/// A MIDI message from Lua as the engine's event: a note, or a controller
/// move in the shape a clip keeps them in, with a `channel` from 1 to 16.
fn midi_kind(lua: &Lua, event: LuaValue) -> mlua::Result<EventKind> {
    let table = match &event {
        LuaValue::Table(table) => table.clone(),
        _ => {
            return Err(mlua::Error::runtime(
                "a MIDI event is a table with a `type`",
            ));
        }
    };
    let word: String = table.get("type")?;
    let kind = MidiType::of(&word)?;
    let channel: Option<u8> = table.get("channel")?;
    let ch = channel.unwrap_or(1).clamp(1, 16) - 1;
    let on = match kind {
        MidiType::NoteOn => true,
        MidiType::NoteOff => false,
        _ => {
            let control: Control = from_lua(lua, event)
                .map_err(|err| mlua::Error::runtime(format!("a MIDI event `{word}` is not valid: {err}")))?;
            if let Some(problem) = control.problem() {
                return Err(mlua::Error::runtime(format!(
                    "a MIDI event cannot be that: {problem}"
                )));
            }
            return Ok(control.event(ch));
        }
    };
    let event: MidiEventOpts = from_lua(lua, event)?;
    let pitch = || {
        event
            .pitch
            .filter(|p| *p < 128)
            .ok_or_else(|| mlua::Error::runtime("a note needs a `pitch` from 0 to 127"))
    };
    let vel = if on { live_velocity(event.velocity)? } else { 0.0 };
    // As on the wire in MIDI 1.0, a note-on with no velocity is a note-off.
    Ok(if vel > 0.0 {
        EventKind::NoteOn {
            key: pitch()?,
            vel,
            ch,
            attr: event.attr.map_or(paw_types::Attr::NONE, Into::into),
        }
    } else {
        EventKind::NoteOff { key: pitch()?, ch }
    })
}

/// A velocity from 0 to 127, or 100 when none is given, as the engine's 0 to 1.
pub(super) fn live_velocity(velocity: Option<f64>) -> mlua::Result<f32> {
    let velocity = velocity.unwrap_or(100.0);
    if !velocity.is_finite() {
        return Err(mlua::Error::runtime(format!(
            "a velocity is a number from 0 to 127, not {velocity}"
        )));
    }
    Ok((velocity / 127.0).clamp(0.0, 1.0) as f32)
}

/// A MIDI event from Lua (`types.MidiEvent`). Teal has one record for a
/// note and a controller move, as a script writes either in one table. A
/// key that an event does not have, such as `port`, is refused.
struct MidiMessage(EventKind);

impl FromLua for MidiMessage {
    fn from_lua(event: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        midi_kind(lua, event).map(Self)
    }
}

/// A MIDI event for `midi_inject`: the event, and the port that it comes
/// from, which is not a key of the event.
struct PortedMessage {
    kind: EventKind,
    port: Option<String>,
}

impl FromLua for PortedMessage {
    fn from_lua(event: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        let (port, event): (Option<String>, LuaValue) = match &event {
            LuaValue::Table(table) => {
                let copy = lua.create_table()?;
                for pair in table.pairs::<LuaValue, LuaValue>() {
                    let (key, value) = pair?;
                    copy.set(key, value)?;
                }
                copy.set("port", LuaValue::Nil)?;
                (table.get("port")?, LuaValue::Table(copy))
            }
            _ => (None, event),
        };
        Ok(Self { kind: midi_kind(lua, event)?, port })
    }
}

/// The schema of both kinds of message: the hand record `MidiEvent`, whose
/// fields depend on the kind of event.
macro_rules! midi_event_schema {
    ($type:ty) => {
        impl JsonSchema for $type {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> Cow<'static, str> {
                "MidiEvent".into()
            }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                schemars::json_schema!({ "x-teal": "MidiEvent" })
            }
        }
    };
}

midi_event_schema!(MidiMessage);
midi_event_schema!(PortedMessage);

functions! {
    /// The MIDI input ports.
    fn midi_inputs(_, sh) -> Vec<MidiPortView> { Ok(sh.session.borrow().midi_inputs()) }
    /// A port of paw that other programs can send MIDI to. `midi_close_port`
    /// returns true if there was such a port to remove.
    fn midi_open_port(_, sh, name: String) -> () { sh.session.borrow_mut().midi_open_port(&name).lua() }
    /// Remove a port that `midi_open_port` made. True if there was one.
    fn midi_close_port(_, sh, name: String) -> bool { Ok(sh.session.borrow_mut().midi_close_port(&name)) }
    /// The MIDI output ports.
    fn midi_outputs(_, sh) -> Vec<MidiPortView> { Ok(sh.session.borrow().midi_outputs()) }
    /// A port of paw that other programs can read MIDI from. `midi_close_output`
    /// returns true if there was such a port to remove.
    fn midi_open_output(_, sh, name: String) -> () { sh.session.borrow_mut().midi_open_output(&name).lua() }
    /// Remove a port that `midi_open_output` made. True if there was one.
    fn midi_close_output(_, sh, name: String) -> bool { Ok(sh.session.borrow_mut().midi_close_output(&name)) }
    /// Open only the ports that match these ids or names, or all of them with nil.
    fn midi_select(_, sh, which: Option<Vec<String>>) -> () {
        sh.session.borrow_mut().midi_select(which);
        Ok(())
    }
    /// Play a MIDI event as if it came from a port: with `port`, as if
    /// from the port of that name.
    fn midi_inject(_, sh, event: PortedMessage) -> () {
        sh.session.borrow_mut().midi_inject(event.kind, event.port.as_deref());
        Ok(())
    }
    /// A Universal MIDI Packet (one or two 32-bit words), as if from a MIDI
    /// 2.0 port. Returns true if the engine plays that message.
    fn midi_inject_ump(_, sh, words: Vec<u32>) -> bool {
        match ump::decode(&words) {
            Some((_, kind)) => {
                sh.session.borrow_mut().midi_inject(kind, None);
                Ok(true)
            }
            None => Ok(false),
        }
    }
    /// What an event is as a MIDI 2.0 packet: two 32-bit words.
    fn midi_ump(_, _, event: MidiMessage) -> Option<Vec<u32>> { Ok(ump::encode(0, event.0).map(|words| words.to_vec())) }
    /// Send a MIDI message to one part's devices right now, outside the timeline.
    fn midi_send(_, sh, part: Id, event: MidiMessage) -> () { sh.session.borrow_mut().live(part, event.0).lua() }
}
