//! Find clips and notes by their fields, and the words that a search reads.
//!
//! `paw.query` reads a query in Teal. It gives Rust each test of a note or
//! a clip that a field of the model answers ([`FieldTest`]). Rust runs these
//! tests here, so Lua makes a table only for what they find. A field that an
//! extension adds stays a Lua function, and Lua runs it on what Rust found.
//! Lua keeps no copy of the notes from one search to the next.

use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::Document;
use crate::model::{Clip, ClipContent, Id, Note};

/// A field of a note or a clip that Rust reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TestField {
    /// A note's MIDI number.
    Pitch,
    /// A note's velocity (also `velocity`).
    Vel,
    Velocity,
    /// A note's length in beats (also `length`), or a clip's.
    Len,
    Length,
    /// Beats from the start of the clip to a note, or from the start of the
    /// song to a clip.
    Start,
    /// Where a note or a clip ends, in the same beats as its start.
    End,
    /// The beat of the song where a note starts.
    At,
    /// A note's lyric.
    Lyric,
    /// A clip's name.
    Name,
    /// A clip's kind: `midi`, `audio`, and others.
    Kind,
    /// The count of notes of a MIDI clip.
    Notes,
    /// Whether a clip is muted.
    Muted,
}

/// How a test compares a field with its values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TestOp {
    /// The field is set: not nil, false, 0 or empty text.
    Set,
    /// The field is not set.
    Unset,
    Eq,
    /// Each value differs.
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    /// The text starts with the value.
    Prefix,
    /// The text ends with the value.
    Suffix,
    /// The text holds the value.
    Contains,
}

/// One value of a test, as the query reads it.
#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct TestValue {
    /// The value as text, in lower case.
    pub text: String,
    /// The value as a number, when it is one: `60`, `0.5`, `1/8`.
    pub number: Option<f64>,
    /// The value as true or false, when it is one: `yes`, `false`.
    pub truth: Option<bool>,
    /// A pitch for the field `pitch`: `c4`.
    pub pitch: Option<f64>,
    /// A pitch in any octave for the field `pitch`, 0 to 11: `c`.
    pub class: Option<u8>,
}

/// A test of one field: `pitch>=c5`, `name*=pizz`, `muted`. The query
/// gives a test of text (`^=`, `$=`, `*=`) only on a field of text or of
/// true and false, and a test of a number field only with values that are
/// numbers, pitches or true and false. Other tests stay in Lua.
#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldTest {
    pub field: TestField,
    pub op: TestOp,
    /// Any one of them can match, and with `ne` each must.
    #[serde(default)]
    pub values: Vec<TestValue>,
}

/// What a field holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Got<'a> {
    Nil,
    Number(f64),
    Text(&'a str),
    Truth(bool),
}

/// Two numbers closer than this are equal, as `paw.query` compares them.
const CLOSE: f64 = 1e-6;

fn compare(op: TestOp, got: f64, want: f64) -> bool {
    match op {
        TestOp::Eq => (got - want).abs() < CLOSE,
        TestOp::Ne => (got - want).abs() >= CLOSE,
        TestOp::Lt => got < want - CLOSE,
        TestOp::Le => got <= want + CLOSE,
        TestOp::Gt => got > want + CLOSE,
        TestOp::Ge => got >= want - CLOSE,
        _ => false,
    }
}

impl Got<'_> {
    /// Set as a bare test reads it: not nil, false, 0 or empty text.
    fn is_set(self) -> bool {
        match self {
            Got::Nil => false,
            Got::Number(n) => n != 0.0,
            Got::Text(text) => !text.is_empty(),
            Got::Truth(truth) => truth,
        }
    }

    /// True as a test with the value `true` reads it: text is true.
    fn is_true(self) -> bool {
        match self {
            Got::Nil => false,
            Got::Number(n) => n != 0.0,
            Got::Text(_) => true,
            Got::Truth(truth) => truth,
        }
    }

    /// The value as lower-case text. A number has none: the query does not
    /// give Rust a test that reads a number as text.
    fn words(self) -> Option<Cow<'static, str>> {
        match self {
            Got::Text(text) => Some(Cow::Owned(text.to_ascii_lowercase())),
            Got::Truth(truth) => Some(Cow::Borrowed(if truth { "true" } else { "false" })),
            Got::Nil | Got::Number(_) => None,
        }
    }
}

impl TestValue {
    /// Whether the field holds this value by `op`.
    fn holds(&self, field: TestField, op: TestOp, got: Got<'_>) -> bool {
        if matches!(op, TestOp::Prefix | TestOp::Suffix | TestOp::Contains) {
            return got.words().is_some_and(|words| match op {
                TestOp::Prefix => words.starts_with(&self.text),
                TestOp::Suffix if self.text.is_empty() => words.is_empty(),
                TestOp::Suffix => words.ends_with(&self.text),
                _ => words.contains(&self.text),
            });
        }
        if field == TestField::Pitch {
            let Got::Number(pitch) = got else { return false };
            if let Some(class) = self.class {
                return ((pitch.rem_euclid(12.0) - f64::from(class)).abs() < CLOSE) == (op == TestOp::Eq);
            }
            return self.pitch.is_some_and(|want| compare(op, pitch, want));
        }
        if let Some(truth) = self.truth {
            return (got.is_true() == truth) == (op == TestOp::Eq);
        }
        if let (Got::Number(number), Some(want)) = (got, self.number) {
            return compare(op, number, want);
        }
        if matches!(op, TestOp::Eq | TestOp::Ne) {
            return got.words().is_some_and(|words| words == self.text) == (op == TestOp::Eq);
        }
        if self.number.is_some() {
            return false;
        }
        got.words().is_some_and(|words| match op {
            TestOp::Lt => *words < *self.text,
            TestOp::Le => *words <= *self.text,
            TestOp::Gt => *words > *self.text,
            _ => *words >= *self.text,
        })
    }
}

impl FieldTest {
    fn passes(&self, got: Got<'_>) -> bool {
        let holds = |value: &TestValue| value.holds(self.field, self.op, got);
        match self.op {
            TestOp::Set => got.is_set(),
            TestOp::Unset => !got.is_set(),
            TestOp::Ne => self.values.iter().all(holds),
            _ => self.values.iter().any(holds),
        }
    }
}

impl TestField {
    fn is_of_note(self) -> bool {
        !matches!(self, Self::Name | Self::Kind | Self::Notes | Self::Muted)
    }

    fn is_of_clip(self) -> bool {
        !matches!(self, Self::Pitch | Self::Vel | Self::Velocity | Self::At | Self::Lyric)
    }
}

/// A field of a note in a clip that starts at `clip_start`. A field that a
/// note does not have is nil.
fn note_field(field: TestField, clip_start: f64, note: &Note) -> Got<'_> {
    match field {
        TestField::Pitch => Got::Number(f64::from(note.pitch)),
        TestField::Vel | TestField::Velocity => Got::Number(f64::from(note.velocity.0)),
        TestField::Len | TestField::Length => Got::Number(note.length),
        TestField::Start => Got::Number(note.start),
        TestField::End => Got::Number(note.start + note.length),
        TestField::At => Got::Number(clip_start + note.start),
        TestField::Lyric => note.lyric.as_deref().map_or(Got::Nil, Got::Text),
        TestField::Name | TestField::Kind | TestField::Notes | TestField::Muted => Got::Nil,
    }
}

/// A field of a clip. A field that a clip does not have is nil.
fn clip_field(field: TestField, clip: &Clip) -> Got<'_> {
    match field {
        TestField::Name => Got::Text(&clip.name),
        TestField::Start => Got::Number(clip.start),
        TestField::Len | TestField::Length => Got::Number(clip.length),
        TestField::End => Got::Number(clip.start + clip.length),
        TestField::Kind => Got::Text(clip.content.kind()),
        TestField::Notes => match &clip.content {
            ClipContent::Midi { notes, .. } => Got::Number(f64::from(u32::try_from(notes.len()).unwrap_or(u32::MAX))),
            _ => Got::Nil,
        },
        TestField::Muted => Got::Truth(clip.muted),
        TestField::Pitch | TestField::Vel | TestField::Velocity | TestField::At | TestField::Lyric => Got::Nil,
    }
}

/// Refuse a test of a field that `what` does not have.
fn check_fields(tests: &[FieldTest], what: &str, has: fn(TestField) -> bool) -> Result<()> {
    if let Some(test) = tests.iter().find(|test| !has(test.field)) {
        bail!("a {what} has no field `{:?}` to test", test.field);
    }
    Ok(())
}

/// Refuse a test of a field that a clip does not have.
pub fn check_clip_tests(tests: &[FieldTest]) -> Result<()> {
    check_fields(tests, "clip", TestField::is_of_clip)
}

/// Whether a clip passes each test.
pub fn clip_passes(clip: &Clip, tests: &[FieldTest]) -> bool {
    tests.iter().all(|test| test.passes(clip_field(test.field, clip)))
}

/// The notes of one clip that pass the tests, with the place of each in the
/// clip, from 1.
pub struct NotesOfClip<'a> {
    pub clip: &'a Clip,
    pub notes: Vec<&'a Note>,
    pub places: Vec<usize>,
}

/// The words of a clip that a search reads: its name and comment, and each
/// note with a lyric or `meta`, in the order of the notes.
#[derive(Serialize, schemars::JsonSchema)]
pub struct ClipWords<'a> {
    pub id: Id,
    pub name: &'a str,
    /// Beats from the start of the song.
    pub start: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<&'a str>,
    pub notes: Vec<&'a Note>,
}

/// A row of a view that a name matches: a part's name (no `start`), or the
/// name of a clip on it that starts at `start`.
#[derive(Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct NameHit {
    /// The place of the part in the list that was given, from 1.
    pub row: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
}

/// The bytes of a name that a pattern finds, the first and the last,
/// counted from 1.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct NameSpan {
    pub from: usize,
    pub to: usize,
}

/// A pattern of a name, as `/`, `:t/.../` and a `name:` term read it. The
/// text is found anywhere in the name, without regard to ASCII case. As in
/// Vim, `^` at the start holds it to the start of the name and `$` at the
/// end holds it to the end, and `\^`, `\$` and `\\` are those characters.
pub struct NamePattern {
    text: Vec<u8>,
    head: bool,
    tail: bool,
}

impl NamePattern {
    pub fn new(pattern: &[u8]) -> Self {
        let (head, body) = match pattern.strip_prefix(b"^") {
            Some(body) => (true, body),
            None => (false, pattern),
        };
        let (tail, body) = match body.strip_suffix(b"$") {
            Some(rest) if rest.iter().rev().take_while(|&&b| b == b'\\').count() % 2 == 0 => (true, rest),
            _ => (false, body),
        };
        let mut text = Vec::with_capacity(body.len());
        let mut bytes = body.iter().copied().peekable();
        while let Some(byte) = bytes.next() {
            let escaped = (byte == b'\\').then(|| bytes.next_if(|next| matches!(next, b'\\' | b'^' | b'$'))).flatten();
            text.push(escaped.unwrap_or(byte).to_ascii_lowercase());
        }
        Self { text, head, tail }
    }

    /// The bytes of `name` that the pattern finds, the first time.
    pub fn find(&self, name: &[u8]) -> Option<Range<usize>> {
        let (long, short) = (name.len(), self.text.len());
        let at = |from: usize| name[from..from + short].eq_ignore_ascii_case(&self.text);
        let from = match (long.checked_sub(short)?, self.head, self.tail) {
            (last, true, true) => (last == 0 && at(0)).then_some(0),
            (_, true, false) => at(0).then_some(0),
            (last, false, true) => at(last).then_some(last),
            (last, false, false) => (0..=last).find(|&from| at(from)),
        }?;
        Some(from..from + short)
    }
}

impl Document {
    /// The clips of a part in the order of their starts.
    pub fn clips_in_order(&self, part: Id) -> Result<Vec<&Clip>> {
        let part = self.project.part(part).with_context(|| format!("no part {part}"))?;
        let mut clips: Vec<&Clip> = part.clips.iter().map(AsRef::as_ref).collect();
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        Ok(clips)
    }

    /// The MIDI clips of a part with notes that pass every test, in the
    /// order of their starts, and those notes. With `only`, the clips of
    /// the part that are in it.
    pub fn note_find(&self, part: Id, only: Option<&[Id]>, tests: &[FieldTest]) -> Result<Vec<NotesOfClip<'_>>> {
        check_fields(tests, "note", TestField::is_of_note)?;
        let only: Option<HashSet<Id>> = only.map(|ids| ids.iter().copied().collect());
        Ok(self
            .clips_in_order(part)?
            .into_iter()
            .filter(|clip| only.as_ref().is_none_or(|ids| ids.contains(&clip.id)))
            .filter_map(|clip| {
                let ClipContent::Midi { notes, .. } = &clip.content else { return None };
                let (places, notes): (Vec<usize>, Vec<&Note>) = notes
                    .iter()
                    .enumerate()
                    .filter(|(_, note)| tests.iter().all(|test| test.passes(note_field(test.field, clip.start, note))))
                    .map(|(index, note)| (index + 1, note))
                    .unzip();
                (!notes.is_empty()).then_some(NotesOfClip { clip, notes, places })
            })
            .collect())
    }

    /// The words of each clip of a part, in the order of their starts.
    pub fn clip_words(&self, part: Id) -> Result<Vec<ClipWords<'_>>> {
        Ok(self
            .clips_in_order(part)?
            .into_iter()
            .map(|clip| ClipWords {
                id: clip.id,
                name: &clip.name,
                start: clip.start,
                comment: clip.meta.get("comment").and_then(|c| c.as_str()).filter(|c| !c.is_empty()),
                notes: match &clip.content {
                    ClipContent::Midi { notes, .. } => {
                        notes.iter().filter(|n| n.lyric.is_some() || !n.meta.is_empty()).collect()
                    }
                    _ => Vec::new(),
                },
            })
            .collect())
    }

    /// The rows of `parts` whose name the pattern finds, and the clips on
    /// them whose name it finds ([`NamePattern`]). Each row gives its part
    /// first, then its clips in the order of their starts.
    pub fn name_find(&self, parts: &[Id], pattern: &str) -> Result<Vec<NameHit>> {
        let wanted = NamePattern::new(pattern.as_bytes());
        let holds = |name: &str| wanted.find(name.as_bytes()).is_some();
        let mut hits = Vec::new();
        for (index, &id) in parts.iter().enumerate() {
            let row = index + 1;
            let part = self.project.part(id).with_context(|| format!("no part {id}"))?;
            if holds(&part.name) {
                hits.push(NameHit { row, start: None });
            }
            for clip in self.clips_in_order(id)? {
                if holds(&clip.name) {
                    hits.push(NameHit { row, start: Some(clip.start) });
                }
            }
        }
        Ok(hits)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::model::Part;

    /// Part 1 with the MIDI clip 3 at beat 8 ("Violins pizz", C4 "la", E4
    /// with a comment, G5 loud) and the audio clip 4 at beat 0 ("Take").
    fn document() -> Document {
        let midi: Clip = serde_json::from_value(json!({
            "id": 3, "name": "Violins pizz", "start": 8.0, "length": 4.0, "muted": true,
            "meta": { "comment": "check the bowing" },
            "content": { "kind": "midi", "notes": [
                { "start": 0.0, "length": 0.5, "pitch": 60, "velocity": 80, "id": 1, "lyric": "La" },
                { "start": 1.0, "length": 1.0, "pitch": 64, "velocity": 90, "id": 2, "meta": { "comment": "soft" } },
                { "start": 2.0, "length": 2.0, "pitch": 79, "velocity": 127, "id": 3 },
            ] },
        }))
        .unwrap();
        let audio: Clip = serde_json::from_value(json!({
            "id": 4, "name": "Take", "start": 0.0, "length": 2.0, "muted": false,
            "content": { "kind": "audio", "file": "take.wav", "offset": 0.0, "gain": 0.0 },
        }))
        .unwrap();
        let mut part = Part::new(1);
        part.name = "Strings".into();
        part.clips.push(Arc::new(midi));
        part.clips.push(Arc::new(audio));
        let mut doc = Document::default();
        doc.project.parts.push(Arc::new(part));
        doc
    }

    fn tests(value: serde_json::Value) -> Vec<FieldTest> {
        serde_json::from_value(value).unwrap()
    }

    /// The places in clip 3 of the notes that pass `query`.
    fn check_notes(query: serde_json::Value, want: &[usize]) {
        let doc = document();
        let found = doc.note_find(1, None, &tests(query.clone())).unwrap();
        let places: Vec<(Id, Vec<usize>)> = found.into_iter().map(|f| (f.clip.id, f.places)).collect();
        let want: Vec<(Id, Vec<usize>)> = if want.is_empty() { vec![] } else { vec![(3, want.to_vec())] };
        assert_eq!(places, want, "the notes of {query}");
    }

    /// Whether clip 3 or clip 4 passes `query`.
    fn check_clips(query: serde_json::Value, want: &[Id]) {
        let doc = document();
        let tests = tests(query.clone());
        let part = doc.project.part(1).unwrap();
        let passed: Vec<Id> = part.clips.iter().filter(|c| clip_passes(c, &tests)).map(|c| c.id).collect();
        assert_eq!(passed, want, "the clips of {query}");
    }

    #[test]
    fn note_tests_read_each_field_as_the_query_compares_it() {
        let cases = [
            (json!([]), vec![1, 2, 3]),
            (json!([{ "field": "pitch", "op": "ge", "values": [{ "text": "c5", "pitch": 72.0 }] }]), vec![3]),
            (json!([{ "field": "pitch", "op": "eq", "values": [{ "text": "e", "class": 4 }] }]), vec![2]),
            (json!([{ "field": "pitch", "op": "ne", "values": [{ "text": "e", "class": 4 }] }]), vec![1, 3]),
            (json!([{ "field": "vel", "op": "gt", "values": [{ "text": "90", "number": 90.0 }] }]), vec![3]),
            (json!([{ "field": "velocity", "op": "le", "values": [{ "text": "90", "number": 90.0 }] }]), vec![1, 2]),
            (json!([{ "field": "len", "op": "lt", "values": [{ "text": "1/4", "number": 1.0 }] }]), vec![1]),
            (json!([{ "field": "end", "op": "eq", "values": [{ "text": "4", "number": 4.0 }] }]), vec![3]),
            (json!([{ "field": "at", "op": "eq", "values": [{ "text": "9", "number": 9.0 }] }]), vec![2]),
            (json!([{ "field": "start", "op": "eq", "values": [{ "text": "0.0000001", "number": 0.000_000_1 }] }]), vec![1]),
            (json!([{ "field": "lyric", "op": "set" }]), vec![1]),
            (json!([{ "field": "lyric", "op": "unset" }]), vec![2, 3]),
            (json!([{ "field": "lyric", "op": "eq", "values": [{ "text": "la" }] }]), vec![1]),
            (json!([{ "field": "lyric", "op": "prefix", "values": [{ "text": "l" }] }]), vec![1]),
            (json!([{ "field": "lyric", "op": "suffix", "values": [{ "text": "" }] }]), vec![]),
            (json!([{ "field": "lyric", "op": "lt", "values": [{ "text": "lb" }] }]), vec![1]),
            (json!([{ "field": "lyric", "op": "eq", "values": [{ "text": "true", "truth": true }] }]), vec![1]),
            (json!([{ "field": "pitch", "op": "eq", "values": [{ "text": "c4", "pitch": 60.0 }, { "text": "g5", "pitch": 79.0 }] }]), vec![1, 3]),
            (json!([{ "field": "pitch", "op": "ne", "values": [{ "text": "c4", "pitch": 60.0 }, { "text": "g5", "pitch": 79.0 }] }]), vec![2]),
            (
                json!([
                    { "field": "pitch", "op": "gt", "values": [{ "text": "60", "pitch": 60.0 }] },
                    { "field": "vel", "op": "lt", "values": [{ "text": "100", "number": 100.0 }] },
                ]),
                vec![2],
            ),
        ];
        for (query, want) in cases {
            check_notes(query, &want);
        }
    }

    #[test]
    fn clip_tests_read_each_field_as_the_query_compares_it() {
        let cases = [
            (json!([{ "field": "name", "op": "contains", "values": [{ "text": "pizz" }] }]), vec![3]),
            (json!([{ "field": "name", "op": "eq", "values": [{ "text": "take" }] }]), vec![4]),
            (json!([{ "field": "kind", "op": "eq", "values": [{ "text": "audio" }] }]), vec![4]),
            (json!([{ "field": "notes", "op": "ge", "values": [{ "text": "3", "number": 3.0 }] }]), vec![3]),
            (json!([{ "field": "notes", "op": "unset" }]), vec![4]),
            (json!([{ "field": "muted", "op": "eq", "values": [{ "text": "yes", "truth": true }] }]), vec![3]),
            (json!([{ "field": "muted", "op": "eq", "values": [{ "text": "no", "truth": false }] }]), vec![4]),
            (json!([{ "field": "end", "op": "gt", "values": [{ "text": "2", "number": 2.0 }] }]), vec![3]),
            (json!([{ "field": "muted", "op": "prefix", "values": [{ "text": "tr" }] }]), vec![3]),
        ];
        for (query, want) in cases {
            check_clips(query, &want);
        }
    }

    #[test]
    fn a_query_of_some_clips_reads_only_their_notes() {
        let doc = document();
        let clips_of = |only: &[Id]| -> Vec<Id> {
            doc.note_find(1, Some(only), &[]).unwrap().into_iter().map(|f| f.clip.id).collect()
        };
        assert_eq!(clips_of(&[3]), [3], "the clip given");
        assert_eq!(clips_of(&[4, 9]), Vec::<Id>::new(), "an audio clip and a clip of another part have no notes");
    }

    #[test]
    fn a_test_of_a_field_that_the_thing_does_not_have_is_an_error() {
        let doc = document();
        let Err(error) = doc.note_find(1, None, &tests(json!([{ "field": "muted", "op": "set" }]))) else {
            panic!("a note has no field muted");
        };
        assert_eq!(error.to_string(), "a note has no field `Muted` to test");
        let Err(error) = check_clip_tests(&tests(json!([{ "field": "lyric", "op": "set" }]))) else {
            panic!("a clip has no lyric");
        };
        assert_eq!(error.to_string(), "a clip has no field `Lyric` to test");
    }

    #[test]
    fn the_words_of_a_clip_are_its_name_its_comment_and_the_notes_with_words() {
        let doc = document();
        let words = doc.clip_words(1).unwrap();
        let got: Vec<(Id, &str, Option<&str>, Vec<u64>)> =
            words.iter().map(|w| (w.id, w.name, w.comment, w.notes.iter().map(|n| n.id).collect())).collect();
        assert_eq!(got, [(4, "Take", None, vec![]), (3, "Violins pizz", Some("check the bowing"), vec![1, 2])]);
    }

    #[test]
    fn a_name_pattern_finds_its_text_and_holds_to_the_ends_that_it_names() {
        for (pattern, name, want) in [
            ("ass", "Bass DI", Some(1..4)),
            ("^bass", "Sub Bass", None),
            ("^bass", "Bass DI", Some(0..4)),
            ("bass$", "Sub Bass", Some(4..8)),
            ("bass$", "Bass DI", None),
            ("^bass$", "BASS", Some(0..4)),
            ("^bass$", "Bass 2", None),
            (r"\^", "a^b", Some(1..2)),
            (r"\$$", "10$", Some(2..3)),
            (r"a\\$", r"a\", Some(0..2)),
            (r"a\b", r"a\b", Some(0..3)),
            ("long name", "ab", None),
        ] {
            assert_eq!(NamePattern::new(pattern.as_bytes()).find(name.as_bytes()), want, "{pattern} in {name}");
        }
    }

    #[test]
    fn a_name_finds_parts_and_clips_without_regard_to_case() {
        let doc = document();
        let hit = |row, start| NameHit { row, start };
        assert_eq!(doc.name_find(&[1], "STR").unwrap(), [hit(1, None)]);
        assert_eq!(doc.name_find(&[1], "I").unwrap(), [hit(1, None), hit(1, Some(8.0))]);
        assert_eq!(doc.name_find(&[1], "").unwrap(), [hit(1, None), hit(1, Some(0.0)), hit(1, Some(8.0))]);
        let Err(error) = doc.name_find(&[9], "a") else { panic!("no part 9") };
        assert_eq!(error.to_string(), "no part 9");
    }
}
