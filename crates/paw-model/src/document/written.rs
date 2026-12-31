//! The written time of a note, beside the time that it plays at
//! (`paw.written`).
//!
//! An extension that writes notes on a page keeps both in one key of
//! `note.meta`, and declares the names of the fields (`written` of the
//! `meta` key). A command says what it did with a note, and this module
//! keeps the fields. It knows no name of an extension.
//!
//! The written place of a note is its start less how late it plays:
//! `start - (from - at - by)`. A cut, a join or a move of the clip moves all
//! the starts and needs no change of a field. So a start that is not `from`
//! has two causes: the clip was cut, or something moved the note and said
//! nothing. By whole quarter beats, both put the note at the same place. By
//! any other amount the place is not known here ([`KindBook::unsettled`]),
//! and the owner of the key settles it before a command counts from it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::kinds::KindBook;
use crate::model::Note;

/// Two times nearer than this are one: a saved clip keeps whole ticks.
const SAME: f64 = 1e-4;

/// Two sums of beats nearer than this are one.
const EPS: f64 = 1e-9;

/// A note goes to a new place without a word by whole parts of a beat of
/// this count, and stays settled.
const MOVED: f64 = 4.0;

/// A note stays at its place up to this many beats away, or half of its
/// written length.
const FAR: f64 = 1.0;

/// How far from its written time a note may play and still stand there for
/// the commands of the roll, in beats. An end may be a quarter of the written
/// length away too: a player lets a long note go early.
pub const NEAR: f64 = 1.0 / 8.0;

/// How far from a simple line a paste is still written on it, in beats.
const CLOSE: f64 = 1.0 / 16.0;

/// The names of the fields of one key of `note.meta` that hold the written
/// time of the note, each in beats.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WrittenFields {
    /// Where the note was written, in beats of the clip of that time.
    at: String,
    /// How far it was moved on the page since then.
    by: String,
    /// The start that it had when a command or its owner saw it last. Not
    /// there when it is `at`.
    from: String,
    /// How long the note is written.
    length: String,
    /// How long the extension made it (a staccato), when not as written.
    sounding: String,
    /// How long the note played when it was seen last, when not as written
    /// or as the extension made it.
    held: String,
    /// The velocity that the extension gave the note last. A command that
    /// varies the loudness, as a player does, moves it too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    velocity: Option<String>,
}

/// The written time of a note: its place and its length in beats of its
/// clip, and how long the extension made it when not as written.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct WrittenTime {
    pub place: f64,
    pub length: Option<f64>,
    pub sounding: Option<f64>,
}

/// What a command did with a note: it plays at `start` for `length` beats
/// from now on. With `by`, it moved so far on the page. With `longer`, it is
/// written so much longer. With neither, only its playing changed. `louder`
/// is how much its velocity changed as it is played.
#[derive(Clone, Copy, Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WrittenChange {
    pub start: f64,
    pub length: f64,
    #[serde(default)]
    pub by: Option<f64>,
    #[serde(default)]
    pub longer: Option<f64>,
    #[serde(default)]
    pub louder: Option<i64>,
}

impl WrittenChange {
    /// Only the playing of a note changed.
    pub fn plays(start: f64, length: f64) -> Self {
        Self { start, length, by: None, longer: None, louder: None }
    }

    /// Whether it changes the time of a note at `start` for `length` beats.
    fn moves(&self, start: f64, length: f64) -> bool {
        (self.start - start).abs() > EPS || (self.length - length).abs() > EPS || self.by.is_some() || self.longer.is_some()
    }
}

/// The values of the fields of one key.
#[derive(Clone, Copy)]
struct Times {
    at: f64,
    by: f64,
    from: f64,
    length: Option<f64>,
    sounding: Option<f64>,
    held: Option<f64>,
}

/// How far `x` is from the grid of `1 / parts` of a beat.
fn off_grid(x: f64, parts: f64) -> f64 {
    x - (x * parts).round() / parts
}

/// The time of notation at `beats`, or nothing when it is on no line: 128ths,
/// and 64ths of a triplet or of another tuplet up to 13. A start is on whole
/// ticks, so a sum of them is a little off its line.
fn on_a_line(beats: f64) -> Option<f64> {
    const PARTS: [f64; 7] = [32.0, 48.0, 80.0, 112.0, 144.0, 176.0, 208.0];
    PARTS.iter().map(|parts| off_grid(beats, *parts)).find(|off| off.abs() < 4e-5).map(|off| beats - off)
}

impl Times {
    fn read(fields: &WrittenFields, meta: &Map<String, Value>, key: &str) -> Option<Self> {
        let value = meta.get(key)?;
        let beats = |field: &String| value.get(field).and_then(Value::as_f64);
        let at = beats(&fields.at)?;
        Some(Self {
            at,
            by: beats(&fields.by).unwrap_or(0.0),
            from: beats(&fields.from).unwrap_or(at),
            length: beats(&fields.length),
            sounding: beats(&fields.sounding),
            held: beats(&fields.held),
        })
    }

    fn store(self, fields: &WrittenFields, meta: &mut Map<String, Value>, key: &str) {
        let Some(value) = meta.get_mut(key).and_then(Value::as_object_mut) else { return };
        let mut put = |field: &String, beats: Option<f64>| match beats {
            Some(beats) => {
                value.insert(field.clone(), beats.into());
            }
            None => {
                value.remove(field);
            }
        };
        put(&fields.at, Some(self.at));
        put(&fields.by, Some(self.by).filter(|by| by.abs() > EPS));
        put(&fields.from, Some(self.from).filter(|from| (from - self.at).abs() > EPS));
        put(&fields.length, self.length);
        put(&fields.sounding, self.sounding);
        put(&fields.held, self.held.filter(|held| self.asked().is_some_and(|asked| (held - asked).abs() > EPS)));
    }

    /// How late the note plays.
    fn late(self) -> f64 {
        self.from - self.at - self.by
    }

    /// How long the note plays when nothing changed its playing.
    fn asked(self) -> Option<f64> {
        self.sounding.or(self.length)
    }

    fn settled(self, start: f64, length: f64) -> bool {
        off_grid(start - self.from, MOVED).abs() < SAME
            && self.held.or(self.asked()).is_none_or(|seen| (seen - length).abs() < SAME)
    }

    /// These values after `change` of a note that was at `start`.
    fn after(mut self, start: f64, change: &WrittenChange) -> Self {
        let place = start - self.late();
        self.from += change.start - start;
        if change.by.is_none() && change.longer.is_none() {
            let late = change.start - place;
            if late.abs() >= FAR.max(self.length.unwrap_or(0.0) / 2.0) {
                self.by += (late * 2.0).round() / 2.0;
            }
        }
        self.by += change.by.unwrap_or(0.0);
        self.by = on_a_line(self.at + self.by).map_or(self.by, |place| place - self.at);
        let longer = change.longer.unwrap_or(0.0);
        if let Some(length) = self.length.filter(|_| longer.abs() > EPS) {
            let new = length + longer;
            self.sounding = self.sounding.map(|sounding| sounding * new / length);
            let place = self.at + self.by;
            let ends = || on_a_line(place + new).map(|end| end - place);
            self.length = on_a_line(new).or_else(ends).filter(|new| *new > 0.0);
            if self.length.is_none() {
                self.sounding = None;
            }
        }
        self.held = self.length.map(|_| change.length);
        self
    }
}

impl KindBook {
    /// The written time that `meta` keeps of a note that starts at `start`,
    /// when a key says where its fields are.
    pub fn written_time(&self, meta: &Map<String, Value>, start: f64) -> Option<WrittenTime> {
        self.written_keys().find_map(|(key, fields)| {
            let times = Times::read(fields, meta, key)?;
            Some(WrittenTime { place: start - times.late(), length: times.length, sounding: times.sounding })
        })
    }

    /// Whether something changed the time of a note of `notes` that keeps a
    /// written time, and said nothing, so that its place is not known.
    pub fn unsettled<'n>(&self, notes: impl IntoIterator<Item = &'n Note>) -> bool {
        notes.into_iter().filter(|note| !note.meta.is_empty()).any(|note| {
            self.written_keys()
                .filter_map(|(key, fields)| Times::read(fields, &note.meta, key))
                .any(|times| !times.settled(note.start, note.length))
        })
    }

    /// Keep in `meta` what `change` did with a note that was at `start` for
    /// `length` beats. False when that changes nothing that `meta` keeps: a
    /// written time that is not settled stays as it is.
    pub fn retime(&self, meta: &mut Map<String, Value>, (start, length): (f64, f64), change: &WrittenChange) -> bool {
        let mut any = false;
        for (key, fields) in self.written_keys() {
            if let Some(louder) = change.louder
                && let Some(seen) = fields.velocity.as_ref().and_then(|field| meta.get_mut(key)?.get_mut(field))
                && let Some(velocity) = seen.as_i64()
            {
                *seen = (velocity + louder).into();
                any = true;
            }
            if change.moves(start, length)
                && let Some(times) = Times::read(fields, meta, key).filter(|times| times.settled(start, length))
            {
                times.after(start, change).store(fields, meta, key);
                any = true;
            }
        }
        any
    }

    /// Write a note of a register at `place` of a clip, where it plays at
    /// `start`: what is between them is how late it plays there.
    pub fn put_down(&self, meta: &mut Map<String, Value>, start: f64, place: f64) {
        for (key, fields) in self.written_keys() {
            let Some(mut times) = Times::read(fields, meta, key) else { continue };
            times.by = on_a_line(place).unwrap_or(place) - times.at;
            times.from = start;
            times.store(fields, meta, key);
        }
    }

    /// Where a note at `start` for `length` beats starts and ends for a
    /// command that takes notes by the time (a bar, a selection) or counts
    /// the lines of a grid from them: at its written time, when it plays near
    /// it ([`NEAR`]), else where it plays. So a phrase that a player made
    /// alive edits as the phrase on the page.
    pub fn stands(&self, meta: &Map<String, Value>, start: f64, length: f64) -> (f64, f64) {
        self.stands_on(meta, (start, length), |beat| beat)
    }

    /// As [`KindBook::stands`], when the grid of the command swings: `line`
    /// gives where a beat of the page is in that grid. A note that is written
    /// on a line of the page stands on that line of the grid, played on
    /// either of them.
    pub fn stands_on(&self, meta: &Map<String, Value>, (start, length): (f64, f64), line: impl Fn(f64) -> f64) -> (f64, f64) {
        let finish = start + length;
        let Some(time) = self.written_time(meta, start) else { return (start, finish) };
        let near = |written: f64, plays: f64, by: f64| {
            let on = line(written);
            if plays > written.min(on) - by && plays < written.max(on) + by { on } else { plays }
        };
        let end = time.sounding.or(time.length).map_or(finish, |length| near(time.place + length, finish, NEAR.max(length / 4.0)));
        (near(time.place, start, NEAR), end)
    }
}

/// The beat of a page for the beat `beat`: `beat` itself when it is a line
/// that a page can have with no tuplet written there (a 128th, or a 64th of a
/// triplet), else the nearest 16th or eighth of a triplet when that is less
/// than a 64th away. None when it is far from each of them: a guess would look
/// like a place that somebody wrote.
pub fn plain_line(beat: f64) -> Option<f64> {
    if [32.0, 24.0].iter().any(|parts| off_grid(beat, *parts).abs() < SAME) {
        return Some(beat);
    }
    let lines = [4.0, 3.0].map(|parts| off_grid(beat, parts));
    let off = if lines[0].abs() <= lines[1].abs() { lines[0] } else { lines[1] };
    (off.abs() < CLOSE).then_some(beat - off)
}

#[cfg(test)]
mod props;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A book where the key `page` holds the written time.
    pub(super) fn book() -> KindBook {
        let mut book = KindBook::default();
        let written = json!({ "at": "at", "by": "by", "from": "from", "length": "len", "sounding": "sounding",
            "held": "held", "velocity": "loud" });
        book.put("meta", "page", Some(json!({ "title": "Page", "written": written })), Some("page".into())).expect("a meta key");
        book
    }

    fn meta(own: &Value) -> Map<String, Value> {
        json!({ "page": own, "other": { "at": 7 } }).as_object().expect("a table").clone()
    }

    fn change(value: &Value) -> WrittenChange {
        serde_json::from_value(value.clone()).expect("a change")
    }

    /// Each row: what the note keeps, its start and length, the change, and
    /// what it keeps after it.
    #[test]
    fn a_change_keeps_the_written_time_that_it_did_not_change() {
        let quarter = json!({ "at": 1.0, "len": 1.0 });
        let rows = [
            ("a nudge", &quarter, (1.0, 1.0), json!({ "start": 1.1, "length": 0.9 }), json!({ "at": 1.0, "from": 1.1, "len": 1.0, "held": 0.9 })),
            ("a move of a late note", &json!({ "at": 1.0, "from": 1.1, "len": 1.0 }), (1.1, 1.0), json!({ "start": 1.6, "length": 1.0, "by": 0.5 }), json!({ "at": 1.0, "by": 0.5, "from": 1.6, "len": 1.0 })),
            ("a longer note", &quarter, (1.0, 1.0), json!({ "start": 1.0, "length": 1.5, "longer": 0.5 }), json!({ "at": 1.0, "len": 1.5 })),
            ("a longer note that plays short", &json!({ "at": 1.0, "len": 1.0, "held": 0.93 }), (1.0, 0.93), json!({ "start": 1.0, "length": 1.43, "longer": 0.5 }), json!({ "at": 1.0, "len": 1.5, "held": 1.43 })),
            ("a length that no value has", &quarter, (1.0, 1.0), json!({ "start": 1.0, "length": 1.017, "longer": 0.017 }), json!({ "at": 1.0 })),
            ("played a beat late", &quarter, (1.0, 1.0), json!({ "start": 2.0, "length": 1.0 }), json!({ "at": 1.0, "by": 1.0, "from": 2.0, "len": 1.0 })),
            ("a half note played a beat late", &json!({ "at": 0.0, "len": 4.0 }), (0.0, 4.0), json!({ "start": 1.0, "length": 4.0 }), json!({ "at": 0.0, "from": 1.0, "len": 4.0 })),
            ("a cut clip", &quarter, (0.0, 1.0), json!({ "start": 0.1, "length": 1.0 }), json!({ "at": 1.0, "from": 1.1, "len": 1.0 })),
            ("something moved it", &quarter, (1.06, 1.0), json!({ "start": 1.56, "length": 1.0, "by": 0.5 }), quarter.clone()),
            ("something made it shorter", &quarter, (1.0, 0.4), json!({ "start": 1.0, "length": 0.9, "longer": 0.5 }), quarter.clone()),
            ("louder", &json!({ "loud": 52, "push": -48 }), (1.0, 1.0), json!({ "start": 1.0, "length": 1.0, "louder": 5 }), json!({ "loud": 57, "push": -48 })),
        ];
        for (what, own, was, given, want) in rows {
            let mut meta = meta(own);
            let told = book().retime(&mut meta, was, &change(&given));
            for (field, value) in want.as_object().expect("a table") {
                let got = meta["page"][field].as_f64().unwrap_or(f64::NAN);
                assert!((got - value.as_f64().expect("beats")).abs() < 1e-9, "{what}: {field} is {got}, not {value}");
            }
            assert_eq!(meta["page"].as_object().map(Map::len), want.as_object().map(Map::len), "{what}: {}", meta["page"]);
            assert_eq!(told, &want != own, "{what}: whether it changed something");
            assert_eq!(meta["other"], json!({ "at": 7 }), "{what}: the data of another key");
        }
    }

    #[test]
    fn a_beat_has_a_place_on_the_page_on_a_line_or_close_to_a_simple_one() {
        let rows = [(4.0, Some(4.0)), (4.03125, Some(4.03125)), (4.05, Some(4.0)), (3.95, Some(4.0)), (4.28, Some(4.25)), (4.35, Some(4.0 + 1.0 / 3.0)), (4.17, None), (4.57, None)];
        for (beat, want) in rows {
            let got = plain_line(beat);
            assert!(got.map_or(want.is_none(), |got| want.is_some_and(|want| (got - want).abs() < 1e-9)), "{beat}: {got:?}");
        }
    }

    #[test]
    fn a_note_stands_on_the_swung_line_of_its_written_line() {
        let swung = |beat: f64| if (beat.rem_euclid(1.0) - 0.5).abs() < 1e-9 { beat + 0.17 } else { beat };
        let own = json!({ "at": 0.5, "from": 0.67, "len": 0.5 });
        let rows = [("on the swung line", 0.67, 0.67), ("early", 0.6, 0.67), ("on the page", 0.5, 0.67), ("far", 0.8, 0.8)];
        for (what, start, want) in rows {
            let mut own = own.clone();
            own["from"] = json!(start);
            let got = book().stands_on(&meta(&own), (start, 0.33), swung).0;
            assert!((got - want).abs() < 1e-9, "{what}: {got}");
        }
    }

    #[test]
    fn a_note_stands_at_its_written_time_when_it_plays_near_it() {
        let quarter = json!({ "at": 1.0, "from": 1.1, "len": 1.0, "held": 0.8 });
        let rows = [
            ("a little late and short", quarter.clone(), (1.1, 0.8), (1.0, 2.0)),
            ("the clip was cut", quarter, (0.1, 0.8), (0.0, 1.0)),
            ("far", json!({ "at": 1.0, "from": 1.2, "len": 1.0, "held": 0.4 }), (1.2, 0.4), (1.2, 1.6)),
            ("a staccato", json!({ "at": 1.0, "len": 1.0, "sounding": 0.5 }), (1.0, 0.5), (1.0, 1.5)),
            ("no written time", json!({}), (1.1, 0.8), (1.1, 1.9)),
        ];
        for (what, own, (start, length), want) in rows {
            let got = book().stands(&meta(&own), start, length);
            assert!((got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9, "{what}: {got:?}");
        }
    }
}
