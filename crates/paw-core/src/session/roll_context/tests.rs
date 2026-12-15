use std::sync::Arc;

use paw_engine::Registry;
use paw_engine::backend::BackendChoice;
use serde_json::{Value, json};

use super::*;
use crate::model::graph::Role;
use crate::session::ClipOpts;
use crate::session::document::PartOpts;

/// A song of five parts, and the active clip `keys`.
struct Song {
    session: Session,
    keys: Id,
    other_keys: Id,
    bass: Id,
    drums: Id,
    pad: Id,
}

fn part(session: &mut Session, name: &str) -> Id {
    let opts = PartOpts { name: Some(name.into()), ..PartOpts::default() };
    session.doc.part_add(opts).expect("a part")
}

fn clip(session: &mut Session, part: Id, start: f64, length: f64, notes: Value) -> Id {
    let opts: ClipOpts = serde_json::from_value(json!({ "start": start, "length": length, "notes": notes })).expect("clip options");
    session.doc.clip_add(part, opts, None, |_| Ok(0.0)).expect("a clip")
}

fn note(pitch: u8, start: f64) -> Value {
    json!({ "start": start, "length": 1.0, "pitch": pitch, "velocity": 100 })
}

/// Keys: `keys` (0+4, C4 at 0) and `other_keys` (2+4, D4 at 0). Bass: one
/// clip 0+8 (C2 at 1, E2 at 5). Drums: one clip 0+4 (C1 at 0). Pad: a
/// clip 2+2 (C5 at 0) and a clip 6+2 after the span. Empty: no clip. Low:
/// a bus with no clip that holds Keys and Bass. Pad is moved to the second
/// place, so the order of the parts is not the order of their ids.
fn song() -> Song {
    let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
    let keys_part = part(&mut session, "Keys");
    let keys = clip(&mut session, keys_part, 0.0, 4.0, json!([note(60, 0.0)]));
    let other_keys = clip(&mut session, keys_part, 2.0, 4.0, json!([note(62, 0.0)]));
    let bass = part(&mut session, "Bass");
    clip(&mut session, bass, 0.0, 8.0, json!([note(36, 1.0), note(40, 5.0)]));
    let drums = part(&mut session, "Drums");
    clip(&mut session, drums, 0.0, 4.0, json!([note(24, 0.0)]));
    let pad = part(&mut session, "Pad");
    clip(&mut session, pad, 2.0, 2.0, json!([note(72, 0.0)]));
    clip(&mut session, pad, 6.0, 2.0, json!([note(74, 0.0)]));
    part(&mut session, "Empty");
    let low = part(&mut session, "Low");
    session.doc.project.part_in(low).expect("the bus").set_role(Role::Bus).expect("a bus");
    for member in [keys_part, bass] {
        session.doc.project.part_in(member).expect("a member").parent = Some(low);
    }
    session.doc.part_move(pad, 1).expect("a move");
    session.flush();
    Song { session, keys, other_keys, bass, drums, pad }
}

fn ask(song: &Song) -> ContextAsk {
    ContextAsk {
        active: song.keys,
        edited: vec![song.keys],
        from: 0.0,
        to: 4.0,
        only: None,
        group: false,
        drums: false,
        toggles: Vec::new(),
        among: None,
        max: 100,
        theme: Theme::default(),
    }
}

/// The parts as "name+" (it shows) or "name-", and the notes as
/// "pitch@start".
fn shown(context: &RollContext) -> (String, String) {
    let parts: Vec<String> = context.parts.iter().map(|p| format!("{}{}", p.name, if p.on { "+" } else { "-" })).collect();
    let notes: Vec<String> = context.notes.iter().map(|n| format!("{}@{}", n.pitch, n.start)).collect();
    (parts.join(" "), notes.join(" "))
}

#[test]
fn the_context_of_a_window_follows_the_choice_the_toggles_the_scope_and_the_edited_clips() {
    let song = song();
    type Change = fn(&Song, &mut ContextAsk);
    let rows: [(&str, Change, &str, &str); 8] = [
        ("each part but drums", |_, _| {}, "Pad+ Bass+ Drums-", "62@2 72@2 36@1"),
        ("a clip edited is no context", |s, a| a.edited.push(s.other_keys), "Pad+ Bass+ Drums-", "72@2 36@1"),
        ("a list of parts", |s, a| a.only = Some(vec![s.pad]), "Pad+ Bass- Drums-", "62@2 72@2"),
        ("a list with drums", |s, a| (a.only, a.drums) = (Some(vec![s.drums]), true), "Pad- Bass- Drums+", "62@2 24@0"),
        ("the group of the active part", |_, a| a.group = true, "Pad- Bass+ Drums-", "62@2 36@1"),
        ("a toggle wins", |s, a| a.toggles = vec![Toggle { part: s.bass, on: false }], "Pad+ Bass- Drums-", "62@2 72@2"),
        ("the parts of the scope", |s, a| a.among = Some(vec![s.pad]), "Pad+", "62@2 72@2"),
        ("at most max notes, the own part first, then the parts in the order of the song", |_, a| a.max = 2, "Pad+ Bass+ Drums-", "62@2 72@2"),
    ];
    for (what, change, parts, notes) in rows {
        let mut asked = ask(&song);
        change(&song, &mut asked);
        let context = song.session.roll_context(&asked, None).expect("a context").expect("a new context");
        assert_eq!(shown(&context), (parts.to_owned(), notes.to_owned()), "{what}");
    }
}

#[test]
fn a_context_with_its_known_key_is_not_given_again_until_a_context_clip_changes() {
    let mut song = song();
    let asked = ask(&song);
    let first = song.session.roll_context(&asked, None).expect("a context").expect("a new context");
    assert_eq!(song.session.roll_context(&asked, Some(first.key)).expect("a context"), None, "the same key");
    let keys_part = song.session.doc.project.find_clip(song.keys).expect("the clip").0;
    let edited = song.session.doc.project.part(keys_part).expect("the part").clips[0].id;
    song.session.doc.clip_note_add(edited, serde_json::from_value(note(65, 1.0)).expect("a note")).expect("an edit");
    assert_eq!(song.session.roll_context(&asked, Some(first.key)).expect("a context"), None, "an edit of a clip edited keeps the key");
    let bass_clip = song.session.doc.project.part(song.bass).expect("the bass").clips[0].id;
    song.session.doc.clip_note_add(bass_clip, serde_json::from_value(note(38, 2.0)).expect("a note")).expect("an edit");
    let again = song.session.roll_context(&asked, Some(first.key)).expect("a context").expect("a new key");
    assert_eq!(shown(&again).1, "62@2 72@2 36@1 38@2", "the new note of the bass shows");
}

#[test]
fn a_context_clip_shows_what_its_stack_plays() {
    let mut song = song();
    let asked = ask(&song);
    let first = song.session.roll_context(&asked, None).expect("a context").expect("a new context");
    let bass_clip = song.session.doc.project.part(song.bass).expect("the bass").clips[0].id;
    let patch: crate::session::ClipPatch =
        serde_json::from_value(json!({ "modifiers": [{ "kind": "transpose", "params": { "semitones": 2 } }] })).expect("a patch");
    song.session.clip_patch(bass_clip, patch).expect("an edit");
    song.session.flush();
    let played = song.session.roll_context(&asked, Some(first.key)).expect("a context").expect("a new key");
    assert_eq!(shown(&played).1, "62@2 72@2 38@1", "the bass plays C2 two semitones up");
}

#[test]
fn a_part_takes_its_own_colour_else_the_colour_of_its_group_else_the_hue_of_its_place() {
    /// A part: its id, its group, its own colour and its role.
    type Made = (Id, Option<Id>, Option<&'static str>, Option<Role>);
    let mut project = Project::default();
    let parts: [Made; 6] = [
        (1, None, Some("#123456"), Some(Role::Bus)),
        (2, Some(1), None, None),
        (3, Some(1), Some("#abcdef"), None),
        (4, None, None, Some(Role::Bus)),
        (5, Some(4), None, None),
        (6, None, Some("teal"), None),
    ];
    for (id, parent, color, role) in parts {
        let mut part = Part::new(id);
        (part.parent, part.color) = (parent, color.map(str::to_owned));
        if let Some(role) = role {
            part.set_role(role).expect("a role");
        }
        project.parts.push(Arc::new(part));
    }
    let hues: Vec<String> = (1..=4).map(|n| format!("#00000{n}")).collect();
    let theme = Theme { hues, master: "#999999".into() };
    let colour = |id: Id| theme.colour_of(&project, project.part(id).expect("a part")).map(str::to_owned);
    let rows: [(&str, Id, &str); 6] = [
        ("its own colour", 1, "#123456"),
        ("a member takes the colour of its group", 2, "#123456"),
        ("its own colour wins over its group's", 3, "#abcdef"),
        ("a member of a group with no colour takes the hue of the group's place", 5, "#000004"),
        ("a colour that is not #rrggbb is no colour: the hue of its place, again from the first", 6, "#000002"),
        ("the master", project.master.id(), "#999999"),
    ];
    for (what, id, want) in rows {
        assert_eq!(colour(id).as_deref(), Some(want), "{what}");
    }
}
