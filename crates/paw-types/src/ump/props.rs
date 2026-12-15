//! Property tests of the MIDI 2.0 messages: an event encoded and decoded
//! again is the same event.

use proptest::prelude::*;

use super::{decode, encode};
use crate::event::{Attr, Ctl, EventKind, NoteCtl};

/// Each channel voice event, with values in their ranges.
fn events() -> impl Strategy<Value = EventKind> {
    let unit = 0.0..=1.0f64;
    let ctl = prop_oneof![
        (0..128u8).prop_map(Ctl::Cc),
        Just(Ctl::Pressure),
        (0..128u8, 0..128u8).prop_map(|(bank, index)| Ctl::Registered(bank, index)),
        (0..128u8, 0..128u8).prop_map(|(bank, index)| Ctl::Assignable(bank, index)),
    ];
    let note_ctl = prop_oneof![Just(NoteCtl::Pressure), any::<u8>().prop_map(NoteCtl::Registered), any::<u8>().prop_map(NoteCtl::Assignable)];
    let attr = (any::<u8>(), any::<u16>()).prop_map(|(kind, data)| if kind == 0 { Attr::NONE } else { Attr { kind, data } });
    prop_oneof![
        (0..128u8, 0.0..=1.0f32, 0..16u8, attr).prop_map(|(key, vel, ch, attr)| EventKind::NoteOn { key, vel, ch, attr }),
        (0..128u8, 0..16u8).prop_map(|(key, ch)| EventKind::NoteOff { key, ch }),
        (ctl, unit.clone(), 0..16u8).prop_map(|(ctl, value, ch)| EventKind::Control { ctl, value, ch }),
        (-1.0..=1.0f64, 0..16u8).prop_map(|(value, ch)| EventKind::Control { ctl: Ctl::Bend, value, ch }),
        (0..128u8, note_ctl, unit, 0..16u8).prop_map(|(key, ctl, value, ch)| EventKind::NoteControl { key, ctl, value, ch }),
        (0..128u8, -1.0..=1.0f64, 0..16u8).prop_map(|(key, value, ch)| EventKind::NoteControl { key, ctl: NoteCtl::Bend, value, ch }),
        (0..128u8, proptest::option::of(0..0x4000u16), 0..16u8).prop_map(|(program, bank, ch)| EventKind::Program { program, bank, ch }),
    ]
}

/// The event with its value taken out, the value, and how far a value
/// may come back from where it was: a step of the sixteen bits of a
/// velocity, else of the 32 bits of a controller.
fn without_value(kind: EventKind) -> (EventKind, f64, f64) {
    match kind {
        EventKind::NoteOn { key, vel, ch, attr } => (EventKind::NoteOn { key, vel: 0.0, ch, attr }, f64::from(vel), 1.0 / 65535.0),
        EventKind::Control { ctl, value, ch } => (EventKind::Control { ctl, value: 0.0, ch }, value, 1e-9),
        EventKind::NoteControl { key, ctl, value, ch } => (EventKind::NoteControl { key, ctl, value: 0.0, ch }, value, 1e-9),
        other => (other, 0.0, 0.0),
    }
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// An event as a MIDI 2.0 channel voice message of a group, decoded,
    /// is the same event of the same group, at full resolution.
    #[test]
    fn a_midi_2_message_comes_back_as_its_event(group in 0..16u8, event in events()) {
        let words = encode(group, event).expect("a channel voice event has a message");
        prop_assert_eq!(words[0] >> 28, 4, "a MIDI 2.0 channel voice message");

        let (back_group, back) = decode(&words).expect("the message decodes");

        let ((sent, value, limit), (got, back_value, _)) = (without_value(event), without_value(back));
        prop_assert_eq!((back_group, got), (group, sent));
        prop_assert!((value - back_value).abs() <= limit, "{} came back as {}", value, back_value);
    }
}
