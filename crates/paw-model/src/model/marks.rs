//! The marks, the regions and the key changes of a timeline: the song, or
//! one nest. `project.toml` and `nest.toml` keep them as lists.
//!
//! - A mark is a place: a beat, and optional fields. A mark with
//!   `seconds` holds that time, and its beat follows the tempo map.
//! - Two marks that name each other in `pair` are the two ends of a span.
//!   An edit of the time treats the span as it treats a region, but it
//!   never stops at one ([`Markings::pairs`]).
//! - A region is a named time: a beat and a length.
//! - A key change is the key of the song from its beat on.
//!
//! The letter rules: a lowercase letter is on one mark of a timeline at
//! most, and an uppercase letter is on one mark of the project at most.
//! [`Project::validate`] refuses a project that breaks them, and
//! [`Project::take_double_letters`] takes the second use off a project
//! that a file gave.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use anyhow::{Result, bail};
use paw_types::TempoMap;
use paw_types::tempo::EPS;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Id, Nest, NestId, Project};

/// The letter of a mark: `a` to `z` for a mark of its timeline, `A` to `Z`
/// for a mark of the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Letter(char);

impl Letter {
    /// True for `A` to `Z`: the letter is unique in the project, not only
    /// in its timeline.
    pub(crate) fn is_uppercase(self) -> bool {
        self.0.is_ascii_uppercase()
    }
}

impl TryFrom<String> for Letter {
    type Error = String;

    fn try_from(text: String) -> std::result::Result<Self, Self::Error> {
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if c.is_ascii_alphabetic() => Ok(Self(c)),
            _ => Err(format!("a mark's letter is one of a to z or A to Z, not {text:?}")),
        }
    }
}

impl From<Letter> for String {
    fn from(letter: Letter) -> Self {
        letter.0.to_string()
    }
}

impl fmt::Display for Letter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A place in a timeline. Each field after `beat` is optional.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    /// Its own number for good, unique among the marks of its timeline.
    pub id: Id,
    /// Its place, in beats of its timeline.
    pub beat: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `a` to `z`, or `A` to `Z`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub letter: Option<Letter>,
    /// The part at the cursor when the mark was put.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
    /// A color of the theme, or `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Free text, more than one line allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What the mark is for: `cue`, `sync`, `chapter` or another word,
    /// which paw keeps as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The time that the mark holds, in seconds from the start of its
    /// timeline. Its beat follows the tempo map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    /// The id of the mark at the other end of a span. The other mark has
    /// the id of this one in its own `pair`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair: Option<Id>,
    #[serde(default, skip_serializing_if = "Map::is_empty", deserialize_with = "meta")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
}

/// The `meta` of a mark. An empty Lua table arrives as an empty list, and
/// means an empty map here.
fn meta<'de, D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Map<String, Value>, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::Array(list) if list.is_empty() => Ok(Map::new()),
        value => serde_json::from_value(value).map_err(serde::de::Error::custom),
    }
}

impl Mark {
    /// A mark at `beat` with no optional field.
    #[cfg(any(test, feature = "test-support"))]
    pub fn new(id: Id, beat: f64) -> Self {
        Self {
            id,
            beat,
            name: None,
            letter: None,
            part: None,
            color: None,
            note: None,
            kind: None,
            seconds: None,
            pair: None,
            meta: Map::new(),
        }
    }
}

/// A named time of a timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Region {
    /// Its own number for good, unique among the regions of its timeline.
    pub id: Id,
    /// Where it starts, in beats of its timeline.
    pub beat: f64,
    /// Beats, above 0.
    pub length: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The key over its time, as `paw.harmony` names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// The key of a timeline from `beat` on, to the next key change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyChange {
    pub beat: f64,
    /// The key as `paw.harmony` names it (`"D minor"`). The kernel keeps
    /// the text and does not read it.
    pub key: String,
}

/// The marks, the regions and the key changes of one timeline, each list
/// in the order that it was given.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Markings {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<Region>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_changes: Vec<KeyChange>,
}

impl Markings {
    /// Give each mark that holds a time its beat in `map`.
    pub(crate) fn hold(&mut self, map: &TempoMap) {
        for mark in &mut self.marks {
            if let Some(seconds) = mark.seconds {
                mark.beat = map.beat(seconds).max(0.0);
            }
        }
    }

    /// The spans of the marks that name each other in `pair`: for each, the
    /// place in `marks` of its first mark and of its last one. A mark whose
    /// other end is gone, does not name it, or is at its beat has no span.
    pub(crate) fn pairs(&self) -> Vec<(usize, usize)> {
        if self.marks.iter().all(|m| m.pair.is_none()) {
            return Vec::new();
        }
        let places: HashMap<Id, usize> = self.marks.iter().enumerate().map(|(i, m)| (m.id, i)).collect();
        let other = |i: usize| self.marks[i].pair.and_then(|id| places.get(&id).copied());
        (0..self.marks.len())
            .filter_map(|i| {
                let j = other(i).filter(|&j| i < j && other(j) == Some(i))?;
                Some(if self.marks[i].beat <= self.marks[j].beat { (i, j) } else { (j, i) })
            })
            .filter(|&(first, last)| self.marks[last].beat - self.marks[first].beat > EPS)
            .collect()
    }

    /// The lists of `self` that fit in `from..to`, moved so that `from` is
    /// beat 0: a mark and a key change in the time, and a region or a span
    /// of two marks that starts and ends in it. A held time moves by `seconds`, the time of
    /// `from`.
    pub(crate) fn over(&self, from: f64, to: f64, seconds: f64) -> Self {
        let inside = |beat: f64| beat >= from - EPS && beat < to - EPS;
        let mut fits: Vec<bool> = self.marks.iter().map(|m| inside(m.beat)).collect();
        for (first, last) in self.pairs() {
            let whole = fits[first] && self.marks[last].beat <= to + EPS;
            (fits[first], fits[last]) = (whole, whole);
        }
        Self {
            marks: self
                .marks
                .iter()
                .zip(fits)
                .filter_map(|(m, fits)| fits.then_some(m))
                .map(|m| Mark { beat: m.beat - from, seconds: m.seconds.map(|s| s - seconds), ..m.clone() })
                .collect(),
            regions: self
                .regions
                .iter()
                .filter(|r| inside(r.beat) && r.beat + r.length <= to + EPS)
                .map(|r| Region { beat: r.beat - from, ..r.clone() })
                .collect(),
            key_changes: self
                .key_changes
                .iter()
                .filter(|k| inside(k.beat))
                .map(|k| KeyChange { beat: k.beat - from, ..k.clone() })
                .collect(),
        }
    }

    /// The last beat that the lists reach: the end of the last region, or
    /// the last mark or key change. 0 when they hold nothing.
    pub(crate) fn end(&self) -> f64 {
        let marks = self.marks.iter().map(|m| m.beat);
        let regions = self.regions.iter().map(|r| r.beat + r.length);
        let keys = self.key_changes.iter().map(|k| k.beat);
        marks.chain(regions).chain(keys).fold(0.0, f64::max)
    }

    /// The uppercase letters of the marks.
    pub(crate) fn uppercase(&self) -> impl Iterator<Item = Letter> + '_ {
        self.marks.iter().filter_map(|m| m.letter).filter(|l| l.is_uppercase())
    }

    /// Check the lists of a timeline that `what` names: the beats, the
    /// lengths, one id for each mark and region, and each lowercase
    /// letter once.
    pub(crate) fn check(&self, what: &str) -> Result<()> {
        let place = |beat: f64| beat.is_finite() && (0.0..=1e9).contains(&beat);
        let mut ids = HashSet::new();
        let mut letters = HashSet::new();
        for m in &self.marks {
            if !place(m.beat) {
                bail!("the mark {} of {what} is at beat {}: a mark is at a beat from 0 up", m.id, m.beat);
            }
            if m.seconds.is_some_and(|s| !s.is_finite()) {
                bail!("the mark {} of {what} holds a time that is not a number", m.id);
            }
            if !ids.insert(m.id) {
                bail!("{what} has two marks with the id {}", m.id);
            }
            if let Some(letter) = m.letter.filter(|l| !l.is_uppercase())
                && !letters.insert(letter)
            {
                bail!("{what} has two marks with the letter {letter}");
            }
        }
        ids.clear();
        for r in &self.regions {
            if !place(r.beat) || !r.length.is_finite() || r.length <= 0.0 {
                bail!("the region {} of {what} is at beat {} for {} beats: a region is at a beat from 0 up, for more than 0 beats", r.id, r.beat, r.length);
            }
            if !ids.insert(r.id) {
                bail!("{what} has two regions with the id {}", r.id);
            }
        }
        if let Some(k) = self.key_changes.iter().find(|k| !place(k.beat)) {
            bail!("{what} has a key change at beat {}: a key change is at a beat from 0 up", k.beat);
        }
        Ok(())
    }

    /// Take the letter off each mark whose letter is in `taken` or on a
    /// mark before it in this timeline. Each letter that goes adds to
    /// `messages`, with `what` as the name of the timeline.
    fn take_double_letters(&mut self, taken: &mut HashSet<Letter>, what: &str, messages: &mut Vec<String>) {
        let mut own = HashSet::new();
        for mark in &mut self.marks {
            let Some(letter) = mark.letter else { continue };
            let first = if letter.is_uppercase() { taken.insert(letter) } else { own.insert(letter) };
            if !first {
                mark.letter = None;
                messages.push(format!("the letter {letter} was on two marks of {what}: the mark {} lost it", mark.id));
            }
        }
    }
}

/// Check the markings of the song, `song`, and that no uppercase letter is
/// on two marks of the song and the nests, `nests`. Each nest checks its
/// own lists (`check_nest`).
pub(crate) fn check_all<'a>(song: &'a Markings, nests: impl Iterator<Item = &'a Markings>) -> Result<()> {
    song.check("the song")?;
    let mut taken = HashSet::new();
    for letter in std::iter::once(song).chain(nests).flat_map(Markings::uppercase) {
        if !taken.insert(letter) {
            bail!("the uppercase letter {letter} is on two marks of the project: an uppercase letter is on one mark");
        }
    }
    Ok(())
}

impl Project {
    /// Check the marks, the regions and the key changes of the song, and
    /// that no uppercase letter is in two places.
    pub(crate) fn check_markings(&self) -> Result<()> {
        check_all(&self.markings, self.nests.values().map(|n| &n.markings))
    }

    /// Take off the second use of each letter: a lowercase letter that a
    /// mark before it in its timeline has, and an uppercase letter that a
    /// mark of the song or of a nest before it has. The song comes first,
    /// then the nests in the order of their ids. Returns a message for
    /// each letter that went.
    pub fn take_double_letters(&mut self) -> Vec<String> {
        let mut messages = Vec::new();
        let mut taken = HashSet::new();
        self.markings.take_double_letters(&mut taken, "the song", &mut messages);
        for nest in self.nests.values_mut() {
            let mut copy = nest.markings.clone();
            copy.take_double_letters(&mut taken, &format!("the subproject {}", nest.name), &mut messages);
            if copy != nest.markings {
                Arc::make_mut(nest).markings = copy;
            }
        }
        messages
    }

    /// Give each held mark of each nest that `which` takes its beat again,
    /// in the map of the nest as its first block plays it
    /// ([`Project::played_map`]). A mark with no `seconds` keeps its beat.
    pub(crate) fn hold_nest_marks(&mut self, which: impl Fn(&Nest) -> bool) {
        let held: Vec<(NestId, Markings)> = self
            .nests
            .values()
            .filter(|n| which(n) && n.markings.marks.iter().any(|m| m.seconds.is_some()))
            .filter_map(|n| {
                let mut markings = n.markings.clone();
                markings.hold(&self.played_map(n));
                (markings != n.markings).then_some((n.id, markings))
            })
            .collect();
        for (id, markings) in held {
            if let Some(nest) = self.nests.get_mut(&id) {
                Arc::make_mut(nest).markings = markings;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use paw_types::{SigPoint, TempoPoint};
    use serde_json::json;

    use super::*;


    fn lettered(id: Id, beat: f64, letter: &str) -> Mark {
        Mark { letter: Some(Letter::try_from(letter.to_string()).unwrap()), ..Mark::new(id, beat) }
    }

    fn nest_with(id: u64, marks: Vec<Mark>) -> Nest {
        let mut nest: Nest = serde_json::from_value(json!({ "id": id, "name": format!("N{id}"), "length": 16.0, "master": id + 1 })).unwrap();
        nest.markings.marks = marks;
        nest
    }

    #[test]
    fn a_letter_is_one_letter_of_the_alphabet() {
        assert!(Letter::try_from("a".to_string()).is_ok());
        assert!(Letter::try_from("Z".to_string()).unwrap().is_uppercase());
        for bad in ["", "ab", "1", "é", "'"] {
            assert!(Letter::try_from(bad.to_string()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_second_lowercase_letter_of_a_timeline_and_uppercase_letter_of_the_project_go() {
        let mut p = Project::default();
        p.markings.marks = vec![lettered(1, 0.0, "a"), lettered(2, 4.0, "a"), lettered(3, 8.0, "B")];
        let nest = nest_with(10, vec![lettered(1, 0.0, "a"), lettered(2, 2.0, "B")]);
        p.nests.insert(nest.id, Arc::new(nest));
        assert!(p.check_markings().is_err(), "the project breaks both rules");

        let messages = p.take_double_letters();

        assert_eq!(
            messages,
            [
                "the letter a was on two marks of the song: the mark 2 lost it",
                "the letter B was on two marks of the subproject N10: the mark 2 lost it",
            ]
        );
        let letters = |marks: &[Mark]| marks.iter().map(|m| m.letter.map(String::from)).collect::<Vec<_>>();
        assert_eq!(letters(&p.markings.marks), [Some("a".into()), None, Some("B".into())]);
        let nest = &p.nests[&NestId(10)].markings.marks;
        assert_eq!(letters(nest), [Some("a".into()), None], "a nest keeps its own lowercase a");
        p.check_markings().expect("the letters are unique now");
    }

    #[test]
    fn a_held_mark_follows_the_tempo_and_a_mark_with_no_time_keeps_its_beat() {
        let mut m = Markings {
            marks: vec![Mark { seconds: Some(10.0), ..Mark::new(1, 20.0) }, Mark::new(2, 8.0)],
            ..Markings::default()
        };
        let slower = TempoMap::new(&[TempoPoint { beat: 0.0, bpm: 60.0, ramp: false }], &[SigPoint { beat: 0.0, num: 4, den: 4 }]);

        m.hold(&slower);

        assert!((m.marks[0].beat - 10.0).abs() < 1e-9, "10 seconds at 60 bpm is beat 10");
        assert_eq!(m.marks[0].seconds, Some(10.0));
        assert_eq!(m.marks[1].beat, 8.0);
    }

    #[test]
    fn the_lists_over_a_time_start_at_its_start() {
        let m = Markings {
            marks: vec![Mark { seconds: Some(5.0), ..Mark::new(1, 10.0) }, Mark::new(2, 20.0)],
            regions: vec![
                Region { id: 3, beat: 8.0, length: 4.0, name: None, color: None, key: None },
                Region { id: 4, beat: 14.0, length: 8.0, name: None, color: None, key: None },
            ],
            key_changes: vec![KeyChange { beat: 9.0, key: "D minor".into() }, KeyChange { beat: 4.0, key: "C".into() }],
        };

        let over = m.over(8.0, 16.0, 4.0);

        assert_eq!(over.marks.len(), 1);
        assert_eq!((over.marks[0].beat, over.marks[0].seconds), (2.0, Some(1.0)));
        assert_eq!(over.regions.iter().map(|r| (r.id, r.beat)).collect::<Vec<_>>(), [(3, 0.0)], "the region past the end stays out");
        assert_eq!(over.key_changes, [KeyChange { beat: 1.0, key: "D minor".into() }]);
    }

    #[test]
    fn a_span_of_two_marks_is_over_a_time_only_when_both_ends_are() {
        let pair = |id: Id, beat: f64, pair: Id| Mark { pair: Some(pair), ..Mark::new(id, beat) };
        let marks = vec![pair(1, 8.0, 2), pair(2, 16.0, 1), pair(3, 12.0, 4), pair(4, 20.0, 3), pair(5, 10.0, 9)];
        let m = Markings { marks, ..Markings::default() };

        let over = m.over(8.0, 16.0, 0.0);

        assert_eq!(over.marks.iter().map(|m| (m.id, m.beat)).collect::<Vec<_>>(), [(1, 0.0), (2, 8.0), (5, 2.0)]);
    }

    #[test]
    fn a_region_with_no_length_and_two_marks_of_one_id_are_refused() {
        let regionless = Markings {
            regions: vec![Region { id: 1, beat: 0.0, length: 0.0, name: None, color: None, key: None }],
            ..Markings::default()
        };
        assert!(regionless.check("the song").is_err());
        let twice = Markings { marks: vec![Mark::new(1, 0.0), Mark::new(1, 2.0)], ..Markings::default() };
        assert!(twice.check("the song").is_err());
    }
}
