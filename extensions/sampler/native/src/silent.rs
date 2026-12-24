//! Which notes the instrument does not sound, and why (the call
//! `silent-notes`).
//!
//! The answer is a dry run of the choice of regions that
//! [`Engine::note_on`](crate::engine::Engine::note_on) makes, from a fresh
//! start. The dry run knows only the notes. A region that waits for more (a
//! controller, a held key, a keyswitch that a note does not set) can sound,
//! so the answer tells nothing of its notes.

use crate::engine::Program;
use crate::m2;
use crate::model::{Region, SeqMode, Source, Trigger};
use serde_json::{Value, json};

/// The longest cycle of a round robin that the dry run follows, in notes.
const LONGEST_CYCLE: u32 = 256;

/// A note that the host asks about.
struct Asked {
    key: u8,
    /// From 1 to 127.
    velocity: u8,
    /// From 1.
    channel: u8,
    attribute: Option<(u8, u16)>,
}

impl Asked {
    fn read(value: &Value) -> Option<Self> {
        let number = |name: &str| value[name].as_u64().and_then(|n| u8::try_from(n).ok());
        let attribute = value["attribute"].as_array().and_then(|pair| {
            let [kind, data] = pair.as_slice() else { return None };
            Some((u8::try_from(kind.as_u64()?).ok()?, u16::try_from(data.as_u64()?).ok()?))
        });
        Some(Self {
            key: number("key").filter(|key| *key < 128)?,
            velocity: (value["velocity"].as_f64()? * 127.0).round().clamp(1.0, 127.0) as u8,
            channel: number("channel").unwrap_or(0).saturating_add(1),
            attribute,
        })
    }
}

/// The answer to `silent-notes` for the notes in `data`, or why the data is
/// not a list of notes. Without a program each note is silent, and the
/// instrument itself says why (`describe`): the answer is empty.
pub fn answer(program: Option<&Program>, data: &[u8]) -> Result<Value, String> {
    let list: Vec<Value> = serde_json::from_slice(data).map_err(|e| format!("silent-notes takes a list of notes: {e}"))?;
    let asked: Option<Vec<Asked>> = list.iter().map(Asked::read).collect();
    let asked = asked.ok_or("silent-notes takes notes with a key and a velocity")?;
    let Some(program) = program else { return Ok(json!([])) };
    let mut run = DryRun::new(program);
    let told = asked.iter().enumerate().filter_map(|(i, note)| {
        let (silent, why) = run.note(note)?;
        Some(json!({ "note": i, "silent": silent, "why": why }))
    });
    Ok(told.collect())
}

/// Whether a region plays a note, as far as the note tells.
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    No,
    Maybe,
    Yes,
}

/// Whether one turn of a note sounds.
#[derive(Clone, Copy, PartialEq)]
enum Turn {
    Sounds,
    /// A random draw decides.
    Chance,
    Silent,
}

/// The switch layers of a note: their values, and which of them are sure.
struct Layers {
    values: u128,
    known: u128,
}

impl Layers {
    fn fit(&self, r: &Region) -> Fit {
        let on = self.values & self.known;
        let any = if r.switch_any == 0 || on & r.switch_any != 0 {
            Fit::Yes
        } else if r.switch_any & !self.known == 0 {
            Fit::No
        } else {
            Fit::Maybe
        };
        let all = if r.switch_all & self.known & !self.values != 0 {
            Fit::No
        } else if r.switch_all & !self.known == 0 {
            Fit::Yes
        } else {
            Fit::Maybe
        };
        match (any, all) {
            (Fit::No, _) | (_, Fit::No) => Fit::No,
            (Fit::Yes, Fit::Yes) => Fit::Yes,
            _ => Fit::Maybe,
        }
    }
}

/// Why the notes of a key are silent.
#[derive(Clone, Copy)]
enum Lack {
    Region,
    File,
    Level,
}

impl Lack {
    fn words(self) -> &'static str {
        match self {
            Lack::Region => "has no region",
            Lack::File => "lacks its sample file",
            Lack::Level => "plays at amplitude 0",
        }
    }
}

struct DryRun<'a> {
    program: &'a Program,
    /// The place of each region in its round robin, or none once a note
    /// moved it perhaps.
    counters: Vec<Option<u32>>,
    /// The switch layers that a keyswitch can change.
    switched: u128,
}

impl<'a> DryRun<'a> {
    fn new(program: &'a Program) -> Self {
        let instrument = &program.instrument;
        Self {
            program,
            counters: vec![Some(0); instrument.regions.len()],
            switched: instrument.switches.iter().fold(0, |all, s| all | s.mask),
        }
    }

    /// Plays `note`: how it is silent and why, or none when it sounds or
    /// can sound.
    fn note(&mut self, note: &Asked) -> Option<(&'static str, String)> {
        let program = self.program;
        let key = usize::from(note.key);
        let switch = program.switch_on_key[key].map(|s| &program.instrument.switches[usize::from(s)]);
        if switch.is_some_and(|s| s.swallow) {
            return Some(("switch", String::new()));
        }
        if note.attribute.is_some_and(|(kind, data)| m2::resets_round_robin(kind, data)) {
            self.counters.fill(Some(0));
        }
        let layers = self.layers(note);
        let playing: Vec<(usize, Fit)> = program.on_key[key]
            .iter()
            .map(|&i| (i as usize, fit(&program.instrument.regions[i as usize], note, &layers)))
            .filter(|(_, fit)| *fit != Fit::No)
            .collect();
        let turns = self.turns(&playing);
        self.advance(&playing);
        if !program.off_key[key].is_empty() {
            return None;
        }
        let turns = turns?;
        let silent = turns.iter().filter(|turn| **turn == Turn::Silent).count();
        if silent == turns.len() {
            return Some(match switch {
                Some(_) => ("switch", String::new()),
                None => ("always", self.why_never(note, &layers, !playing.is_empty())),
            });
        }
        if silent > 0 {
            let how = if turns[0] == Turn::Silent { "turn" } else { "sometimes" };
            let lack = self.lack(note, &layers, &playing).words();
            return Some((how, format!("{lack} in {silent} of the {} turns of its round robin", turns.len())));
        }
        turns.contains(&Turn::Chance).then(|| ("sometimes", "has no region for a part of its random choice".to_owned()))
    }

    fn layers(&self, note: &Asked) -> Layers {
        let instrument = &self.program.instrument;
        let layers = Layers { values: instrument.default_switch, known: !self.switched };
        match note.attribute.and_then(|(kind, data)| m2::resolve(&self.program.codes, kind, data)) {
            Some(chosen) => {
                let a = &instrument.articulations[chosen];
                Layers { values: (layers.values & !a.mask) | a.values, known: layers.known | a.mask }
            }
            None => layers,
        }
    }

    /// What this note and the same notes after it do in one cycle of the
    /// round robins of `playing`. None when a region can sound for a reason
    /// that the notes do not tell.
    fn turns(&self, playing: &[(usize, Fit)]) -> Option<Vec<Turn>> {
        let regions = &self.program.instrument.regions;
        let mut cycle = 1;
        for &(i, fit) in playing {
            let r = &regions[i];
            if fit == Fit::Maybe && !r.is_muted() {
                return None;
            }
            if in_turns(r) {
                self.counters[i]?;
                cycle = lcm(cycle, r.seq_length);
            }
            if cycle > LONGEST_CYCLE {
                return None;
            }
        }
        (0..cycle).map(|turn| self.turn(playing, turn)).collect()
    }

    fn turn(&self, playing: &[(usize, Fit)], turn: u32) -> Option<Turn> {
        let regions = &self.program.instrument.regions;
        let (mut draws, mut places) = (Vec::new(), Vec::new());
        for &(i, _) in playing {
            let r = &regions[i];
            let out_of_turn = in_turns(r) && (self.counters[i]? + turn) % r.seq_length + 1 != r.seq_position;
            if r.is_muted() || out_of_turn {
                continue;
            }
            let drawn = r.lorand > 0.0 || r.hirand < 1.0;
            let placed = r.seq_length > 1 && r.seq_mode == SeqMode::Random;
            match (drawn, placed) {
                (false, false) => return Some(Turn::Sounds),
                (true, false) => draws.push((r.lorand, r.hirand)),
                (false, true) => {
                    let length = r.seq_length as f32;
                    places.push((r.seq_position.saturating_sub(1) as f32 / length, r.seq_position as f32 / length));
                }
                (true, true) => return None,
            }
        }
        Some(if draws.is_empty() && places.is_empty() {
            Turn::Silent
        } else if fills(draws) || fills(places) {
            Turn::Sounds
        } else {
            Turn::Chance
        })
    }

    fn advance(&mut self, playing: &[(usize, Fit)]) {
        for &(i, fit) in playing {
            let r = &self.program.instrument.regions[i];
            if in_turns(r) {
                let sure = fit == Fit::Yes && r.lorand <= 0.0 && r.hirand >= 1.0;
                self.counters[i] = self.counters[i].filter(|_| sure).map(|n| (n + 1) % r.seq_length);
            }
        }
    }

    /// Why no turn of `note` sounds. `plays` tells that a region takes the
    /// note.
    fn why_never(&self, note: &Asked, layers: &Layers, plays: bool) -> String {
        let lack = self.lack(note, layers, &[]);
        if plays && matches!(lack, Lack::Region) {
            return Lack::Level.words().to_owned();
        }
        let regions = || self.program.on_key[usize::from(note.key)].iter().map(|&i| &self.program.instrument.regions[i as usize]);
        let words = lack.words();
        if matches!(lack, Lack::File) || regions().next().is_none() {
            words.to_owned()
        } else if !regions().any(|r| at_velocity(r, note)) {
            format!("{words} at velocity {}", note.velocity)
        } else if !regions().any(|r| at_velocity(r, note) && on_channel(r, note)) {
            format!("{words} on channel {}", note.channel)
        } else {
            format!("{words} in its articulation")
        }
    }

    /// What the silent turns of `note` lack: a file when a region that
    /// takes the note lost its sample, and the level when one of `playing`
    /// is muted.
    fn lack(&self, note: &Asked, layers: &Layers, playing: &[(usize, Fit)]) -> Lack {
        let takes = |r: &Region| (r.lokey..=r.hikey).contains(&note.key) && fit(r, note, layers) != Fit::No;
        if self.program.lost.iter().any(takes) {
            Lack::File
        } else if playing.iter().any(|&(i, _)| self.program.instrument.regions[i].is_muted()) {
            Lack::Level
        } else {
            Lack::Region
        }
    }
}

/// Whether the region plays in its turn of a round robin.
fn in_turns(r: &Region) -> bool {
    r.seq_length > 1 && r.seq_mode == SeqMode::RoundRobin
}

fn at_velocity(r: &Region, note: &Asked) -> bool {
    (r.lovel..=r.hivel).contains(&note.velocity)
}

fn on_channel(r: &Region, note: &Asked) -> bool {
    (r.lochan..=r.hichan).contains(&note.channel)
}

/// Whether region `r` of the note's key takes the note.
fn fit(r: &Region, note: &Asked, layers: &Layers) -> Fit {
    if !at_velocity(r, note) || !on_channel(r, note) {
        return Fit::No;
    }
    let waits = !r.cc_ranges.is_empty()
        || r.sw_down.is_some()
        || r.sw_up.is_some()
        || r.sw_previous.is_some()
        || r.source == Source::Silence
        || r.trigger != Trigger::Attack;
    match layers.fit(r) {
        Fit::Yes if waits => Fit::Maybe,
        fit => fit,
    }
}

/// Whether the ranges `parts` of a draw leave no part of 0 to 1 out.
fn fills(mut parts: Vec<(f32, f32)>) -> bool {
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let end = parts.iter().fold(0.0f32, |end, &(lo, hi)| if lo <= end + 1e-4 { end.max(hi) } else { end });
    end >= 1.0 - 1e-4
}

fn lcm(a: u32, b: u32) -> u32 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    (a / x).saturating_mul(b)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    use super::*;
    use crate::audio::{Store, write_wav};
    use crate::formats;

    /// What the instrument of the text `sfz` tells of the notes `asked`.
    fn told(sfz: &str, asked: Value) -> Vec<(u64, String, String)> {
        static FOLDERS: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("paw-sampler-silent-{}-{}", std::process::id(), FOLDERS.fetch_add(1, Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        write_wav(&dir.join("a.wav"), 48000, 1, &[0.5; 64], None, None).unwrap();
        std::fs::write(dir.join("i.sfz"), sfz).unwrap();
        let program = Program::new(formats::read(&dir.join("i.sfz")).unwrap(), &mut Store::default());
        let answer = answer(Some(&program), asked.to_string().as_bytes()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let word = |v: &Value| v.as_str().unwrap().to_owned();
        answer.as_array().unwrap().iter().map(|v| (v["note"].as_u64().unwrap(), word(&v["silent"]), word(&v["why"]))).collect()
    }

    /// Notes of these keys at velocity 100.
    fn keys(keys: &[u8]) -> Value {
        keys.iter().map(|key| json!({ "key": key, "velocity": 100.0 / 127.0, "channel": 0 })).collect()
    }

    #[test]
    fn a_note_with_no_sound_is_told_with_its_reason() {
        let pair = "<group> seq_length=2 seq_position=1 <region> sample=a.wav lokey=30 hikey=40\n\
                    <group> seq_length=2 seq_position=2 <region> sample=a.wav lokey=36 hikey=40\n";
        let soft = json!([{ "key": 60, "velocity": 0.1, "channel": 0 }]);
        type Row<'a> = (&'a str, &'a str, Value, &'a [(u64, &'a str, &'a str)]);
        let rows: [Row; 16] = [
            ("a key in a hole", "<region> sample=a.wav key=60\n<region> sample=a.wav key=62", keys(&[60, 61, 62]), &[(1, "always", "has no region")]),
            ("a velocity", "<region> sample=a.wav lovel=64", soft, &[(0, "always", "has no region at velocity 13")]),
            ("a channel", "<region> sample=a.wav lochan=2", keys(&[60]), &[(0, "always", "has no region on channel 1")]),
            ("a file that is gone", "<region> sample=gone.wav key=60\n<region> sample=a.wav key=62", keys(&[60]), &[(0, "always", "lacks its sample file")]),
            ("a muted region", "<region> sample=a.wav amplitude=0", keys(&[60]), &[(0, "always", "plays at amplitude 0")]),
            (
                "a round robin with a hole",
                pair,
                keys(&[35, 35, 36, 36]),
                &[(0, "sometimes", "has no region in 1 of the 2 turns of its round robin"), (1, "turn", "has no region in 1 of the 2 turns of its round robin")],
            ),
            (
                "the notes of other keys move the round robin",
                pair,
                keys(&[36, 35]),
                &[(1, "turn", "has no region in 1 of the 2 turns of its round robin")],
            ),
            (
                "a round robin with a file that is gone",
                "<global> key=60 seq_length=2\n<region> sample=a.wav seq_position=1\n<region> sample=gone.wav seq_position=2",
                keys(&[60]),
                &[(0, "sometimes", "lacks its sample file in 1 of the 2 turns of its round robin")],
            ),
            ("a random choice with a hole", "<region> sample=a.wav lorand=0 hirand=0.4", keys(&[60]), &[(0, "sometimes", "has no region for a part of its random choice")]),
            ("a whole random choice", "<region> sample=a.wav hirand=0.4\n<region> sample=a.wav lorand=0.4", keys(&[60]), &[]),
            ("a keyswitch", "<global> sw_lokey=24 sw_hikey=25 sw_default=24 lokey=48\n<region> sample=a.wav sw_last=24", keys(&[24, 60]), &[(0, "switch", "")]),
            ("a region for another keyswitch", "<global> sw_lokey=24 sw_hikey=25 sw_default=24 lokey=48\n<region> sample=a.wav sw_last=25", keys(&[60]), &[]),
            ("a region that waits for a controller", "<region> sample=a.wav locc64=64", keys(&[60]), &[]),
            ("a region of the first note", "<region> sample=a.wav trigger=first", keys(&[60]), &[]),
            ("a region of the end of the note", "<region> sample=a.wav trigger=release", keys(&[60]), &[]),
            ("a region of silence", "<region> sample=*silence", keys(&[60]), &[]),
        ];
        for (what, sfz, asked, want) in rows {
            let want: Vec<_> = want.iter().map(|&(note, silent, why)| (note, silent.to_owned(), why.to_owned())).collect();
            assert_eq!(told(sfz, asked), want, "{what}");
        }
    }

    #[test]
    fn the_attribute_of_a_note_decides_which_articulation_lacks_a_region() {
        let sfz = "<global> sw_lokey=24 sw_hikey=25 sw_default=24\n\
                   <group> sw_last=24 sw_label=Sustain <region> sample=a.wav lokey=48 hikey=72\n\
                   <group> sw_last=25 sw_label=Staccato <region> sample=a.wav lokey=48 hikey=60\n";
        let note = |kind: u8| json!({ "key": 65, "velocity": 0.8, "channel": 0, "attribute": [kind, 0] });
        assert_eq!(told(sfz, json!([note(0x10), note(0x11)])), [(1, "always".to_owned(), "has no region in its articulation".to_owned())]);
    }

    #[test]
    fn data_that_is_no_list_of_notes_is_refused() {
        for data in [&b""[..], b"{}", b"[1]", br#"[{ "key": 200, "velocity": 1 }]"#] {
            assert!(answer(None, data).unwrap_err().starts_with("silent-notes takes"));
        }
        assert_eq!(answer(None, br#"[{ "key": 60, "velocity": 1 }]"#), Ok(json!([])), "an instrument that did not load");
    }
}
