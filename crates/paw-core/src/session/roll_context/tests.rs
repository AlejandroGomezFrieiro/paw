use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions};
use serde_json::{Value, json};

use super::*;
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
/// clip 2+2 (C5 at 0) and a clip 6+2 after the span. Empty: no clip.
fn song() -> Song {
    let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
    let mut session = Session::new(&backend, Registry::with_builtins()).expect("a session");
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
        drums: false,
        toggles: Vec::new(),
        among: None,
        max: 100,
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
    let rows: [(&str, Change, &str, &str); 7] = [
        ("each part but drums", |_, _| {}, "Bass+ Drums- Pad+", "62@2 36@1 72@2"),
        ("a clip edited is no context", |s, a| a.edited.push(s.other_keys), "Bass+ Drums- Pad+", "36@1 72@2"),
        ("a list of parts", |s, a| a.only = Some(vec![s.pad]), "Bass- Drums- Pad+", "62@2 72@2"),
        ("a list with drums", |s, a| (a.only, a.drums) = (Some(vec![s.drums]), true), "Bass- Drums+ Pad-", "62@2 24@0"),
        ("a toggle wins", |s, a| a.toggles = vec![Toggle { part: s.bass, on: false }], "Bass- Drums- Pad+", "62@2 72@2"),
        ("the parts of the scope", |s, a| a.among = Some(vec![s.pad]), "Pad+", "62@2 72@2"),
        ("at most max notes, the own part first", |_, a| a.max = 2, "Bass+ Drums- Pad+", "62@2 36@1"),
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
    assert_eq!(shown(&again).1, "62@2 36@1 38@2 72@2", "the new note of the bass shows");
}
