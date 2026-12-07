//! The matcher of the pickers: how well a query matches a line, and the
//! lines that match, best first.
//!
//! The score follows fzf's. Each matched character is worth [`MATCH`]. A
//! gap costs [`GAP_START`], and [`GAP_EXTEND`] for each more character
//! skipped. A character gets a bonus for where it is: after a space, after
//! a separator, at the start of a word, at a change from lower to upper
//! case, or in a run of matches. The bonus of the first character counts
//! two times. Of all the ways that a term is in a line, the best is taken.
//! Equal scores go to the match that ends nearer the start, then to the
//! shorter line.
//!
//! The matcher reads bytes, as the Lua matcher did: a byte of a character
//! that is not ASCII counts as a lower case letter. A regular expression
//! (the mode `regex`) is Lua's (`paw.regex`), so it is not here.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const MATCH: f64 = 16.0;
const GAP_START: f64 = -3.0;
const GAP_EXTEND: f64 = -1.0;
const BONUS_BOUNDARY: f64 = MATCH / 2.0;
const BONUS_WHITE: f64 = BONUS_BOUNDARY + 2.0;
const BONUS_DELIMITER: f64 = BONUS_BOUNDARY + 1.0;
const BONUS_NONWORD: f64 = BONUS_BOUNDARY;
const BONUS_CAMEL: f64 = BONUS_BOUNDARY + GAP_EXTEND;
const BONUS_CONSECUTIVE: f64 = -(GAP_START + GAP_EXTEND);
const FIRST_MULTIPLIER: f64 = 2.0;
const NONE: f64 = -1e9;

/// What a match in the primary part of a line (the name of a command) is
/// worth over a match only in the rest of the line.
const PRIMARY_BONUS: f64 = 1000.0;
/// A line that has each term at the start of a word.
const WORD_BONUS: f64 = 200.0;
/// A primary part that starts with the one term.
const PREFIX_BONUS: f64 = 300.0;
/// A primary part that is the one term.
const EXACT_BONUS: f64 = 600.0;
/// The most that the boost of a line adds: more than the difference
/// between two matches in the same name, less than a prefix match.
pub(crate) const BOOST_MAX: f64 = 120.0;

/// How a query is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "PickMode")]
pub(crate) enum Mode {
    /// The letters in order, with fzf's `'`, `^`, `$` and `!` on a word.
    #[default]
    Fuzzy,
    /// Each word as it is written, anywhere in the line.
    Exact,
    /// The whole query as a regular expression of `paw.regex`, in Lua.
    Regex,
}

/// The class of a byte, for the bonus of a character.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    White,
    NonWord,
    Delimiter,
    Lower,
    Upper,
    Number,
}

const fn class_of(byte: u8) -> Class {
    match byte {
        b' ' | b'\t' | b'\n' | b'\r' => Class::White,
        b'a'..=b'z' | 128..=255 => Class::Lower,
        b'A'..=b'Z' => Class::Upper,
        b'0'..=b'9' => Class::Number,
        b'/' | b':' | b',' | b';' | b'|' => Class::Delimiter,
        _ => Class::NonWord,
    }
}

/// The class of the byte before `at`, or white space at the start.
fn class_before(text: &[u8], at: usize) -> Class {
    at.checked_sub(1).map_or(Class::White, |before| class_of(text[before]))
}

fn bonus(prev: Class, cur: Class) -> f64 {
    if cur > Class::Delimiter {
        match prev {
            Class::White => return BONUS_WHITE,
            Class::Delimiter => return BONUS_DELIMITER,
            Class::NonWord => return BONUS_BOUNDARY,
            _ => {}
        }
    }
    if prev == Class::Lower && cur == Class::Upper || prev != Class::Number && cur == Class::Number {
        return BONUS_CAMEL;
    }
    match cur {
        Class::NonWord | Class::Delimiter => BONUS_NONWORD,
        Class::White => BONUS_WHITE,
        _ => 0.0,
    }
}

/// How a term of a query matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TermKind {
    Fuzzy,
    /// As written, anywhere.
    Exact,
    /// At the start of the line.
    Prefix,
    /// At the end of the line.
    Suffix,
}

/// A word of a query.
#[derive(Clone, Debug)]
struct Term {
    kind: TermKind,
    /// The word, in lower case unless it matches case.
    text: Vec<u8>,
    /// The word has a capital: it matches case.
    case: bool,
    /// The word must not be in the line.
    negate: bool,
}

/// The ASCII white space of Lua's `%s`.
const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// The terms of a query in the mode `mode` (not [`Mode::Regex`]). A term
/// with a capital letter matches case. A term with no capital ignores case.
/// In fuzzy mode, a term can say how it matches, as in fzf: `'word` as
/// written, `^word` at the start of the line, `word$` at its end, `!word`
/// not in the line.
fn terms_of(query: &str, mode: Mode) -> Vec<Term> {
    query
        .as_bytes()
        .split(|&b| is_space(b))
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut word = word;
            let mut kind = if mode == Mode::Exact { TermKind::Exact } else { TermKind::Fuzzy };
            let mut negate = false;
            if mode != Mode::Exact {
                if word.len() > 1 && word[0] == b'!' {
                    (negate, word, kind) = (true, &word[1..], TermKind::Exact);
                }
                if word.len() > 1 && word[0] == b'\'' {
                    (kind, word) = (TermKind::Exact, &word[1..]);
                } else if word.len() > 1 && word[0] == b'^' {
                    (kind, word) = (TermKind::Prefix, &word[1..]);
                } else if word.len() > 1 && word[word.len() - 1] == b'$' {
                    (kind, word) = (TermKind::Suffix, &word[..word.len() - 1]);
                }
            }
            let case = word.iter().any(u8::is_ascii_uppercase);
            let text = if case { word.to_vec() } else { word.to_ascii_lowercase() };
            Term { kind, text, case, negate }
        })
        .collect()
}

/// The rows that the fuzzy match of one term reuses for each line, so that
/// a filter of many lines makes no garbage.
#[derive(Default)]
struct Scratch {
    bonus: Vec<f64>,
    first: Vec<usize>,
    last: Vec<usize>,
    prev_score: Vec<f64>,
    prev_run: Vec<usize>,
    score_row: Vec<f64>,
    run_row: Vec<usize>,
}

/// Where a term matched: the score, and the end of the match (from 1, as
/// the order of equal scores reads it; 0 for a term that must not be
/// there).
type Found = (f64, usize);

impl Scratch {
    /// Score the fuzzy term `term` against `text` (the line as it is
    /// compared, lowered when the term is) and `orig` (the line). With
    /// `trace`, push the bytes matched (from 0), last first.
    fn fuzzy(&mut self, term: &[u8], text: &[u8], orig: &[u8], trace: Option<&mut Vec<usize>>) -> Option<Found> {
        let m = term.len();
        if m == 0 {
            return Some((0.0, 0));
        }
        let (lo, hi) = self.bounds(term, text)?;
        self.first_row(term[0], text, orig, lo, hi);
        let mut from: Vec<Vec<Option<usize>>> = if trace.is_some() { vec![Vec::new(); m] } else { Vec::new() };
        for (i, &c) in term.iter().enumerate().skip(1) {
            let row = self.next_row(i, c, text, lo, hi, trace.is_some());
            if let Some(slot) = from.get_mut(i) {
                *slot = row;
            }
        }
        let (best, mut at) = self.prev_score[lo..=hi]
            .iter()
            .enumerate()
            .fold((NONE, lo), |(best, at), (k, &score)| if score > best { (score, lo + k) } else { (best, at) });
        if best == NONE {
            return None;
        }
        let finish = at + 1;
        if let Some(trace) = trace {
            for i in (0..m).rev() {
                trace.push(at);
                if i > 0 {
                    at = from[i][at]?;
                }
            }
        }
        Some((best, finish))
    }

    /// Find the first and the last place where each character of `term`
    /// can match in `text`, in order. Gives the bytes that a match can
    /// take, or none when `term` is not in `text` in order.
    fn bounds(&mut self, term: &[u8], text: &[u8]) -> Option<(usize, usize)> {
        let (m, n) = (term.len(), text.len());
        if m > n {
            return None;
        }
        self.first.resize(m, 0);
        self.last.resize(m, 0);
        let mut j = 0;
        for (i, &c) in term.iter().enumerate() {
            j += text.get(j..)?.iter().position(|&t| t == c)?;
            self.first[i] = j;
            j += 1;
        }
        let mut j = n;
        for (i, &c) in term.iter().enumerate().rev() {
            j = text[..j].iter().rposition(|&t| t == c)?;
            self.last[i] = j;
        }
        for row in [&mut self.bonus, &mut self.prev_score, &mut self.score_row] {
            row.resize(n, NONE);
        }
        self.prev_run.resize(n, 0);
        self.run_row.resize(n, 0);
        Some((self.first[0], self.last[m - 1]))
    }

    /// The bonus of each byte from `lo` to `hi`, and the scores of the
    /// first character `c` of the term.
    fn first_row(&mut self, c: u8, text: &[u8], orig: &[u8], lo: usize, hi: usize) {
        let mut prev_class = class_before(orig, lo);
        for (k, &ch) in orig.iter().enumerate().take(hi + 1).skip(lo) {
            let cur = class_of(ch);
            self.bonus[k] = bonus(prev_class, cur);
            prev_class = cur;
        }
        let last = self.last[0];
        for (k, &t) in text.iter().enumerate().take(hi + 1).skip(lo) {
            (self.prev_score[k], self.prev_run[k]) =
                if k <= last && t == c { (MATCH + self.bonus[k] * FIRST_MULTIPLIER, 1) } else { (NONE, 0) };
        }
    }

    /// The scores of the character `c` at place `i` of the term, from the
    /// scores of the character before it. With `trace`, gives for each byte
    /// the byte that the best match of the character before took.
    fn next_row(&mut self, i: usize, c: u8, text: &[u8], lo: usize, hi: usize, trace: bool) -> Vec<Option<usize>> {
        let (a, b) = (self.first[i], self.last[i]);
        let (mut gap, mut gap_at) = (NONE, 0);
        let mut row_from = if trace { vec![None; text.len()] } else { Vec::new() };
        for (k, &t) in text.iter().enumerate().take(hi + 1).skip(lo) {
            if k >= lo + 2 {
                let p = self.prev_score[k - 2];
                if gap != NONE {
                    gap += GAP_EXTEND;
                }
                if p != NONE && p + GAP_START > gap {
                    (gap, gap_at) = (p + GAP_START, k - 2);
                }
            }
            let (mut s, mut r, mut src) = (NONE, 0, None);
            if k >= a && k <= b && t == c {
                let own = self.bonus[k];
                let d = if k > lo { self.prev_score[k - 1] } else { NONE };
                if d != NONE {
                    let mut run = self.prev_run[k - 1];
                    let start_bonus = self.bonus[k - run];
                    let mut with = own;
                    if own >= BONUS_BOUNDARY && own > start_bonus {
                        run = 0;
                    } else {
                        with = own.max(BONUS_CONSECUTIVE).max(start_bonus);
                    }
                    (s, r, src) = (d + MATCH + with, run + 1, Some(k - 1));
                }
                if gap != NONE && gap + MATCH + own > s {
                    (s, r, src) = (gap + MATCH + own, 1, Some(gap_at));
                }
            }
            (self.score_row[k], self.run_row[k]) = (s, r);
            if let Some(slot) = row_from.get_mut(k) {
                *slot = src;
            }
        }
        self.prev_score[lo..=hi].copy_from_slice(&self.score_row[lo..=hi]);
        self.prev_run[lo..=hi].copy_from_slice(&self.run_row[lo..=hi]);
        row_from
    }

    /// Score the term `term` against a line: `orig` the line, `low` the line
    /// in lower case.
    fn term(&mut self, term: &Term, orig: &[u8], low: &[u8], trace: Option<&mut Vec<usize>>) -> Option<Found> {
        let text = if term.case { orig } else { low };
        if term.kind == TermKind::Fuzzy {
            return self.fuzzy(&term.text, text, orig, trace);
        }
        plain(term, text, orig, trace)
    }
}

/// Score a term that is not fuzzy: the place where it is, worth what the
/// same characters in a run would be, with the bonus of where it starts.
fn plain(term: &Term, text: &[u8], orig: &[u8], trace: Option<&mut Vec<usize>>) -> Option<Found> {
    let t = term.text.as_slice();
    let span = match term.kind {
        TermKind::Prefix => text.starts_with(t).then_some((0, t.len())),
        TermKind::Suffix => text.ends_with(t).then(|| (text.len() - t.len(), text.len())),
        TermKind::Exact | TermKind::Fuzzy => find(text, t, 0).map(|a| (a, a + t.len())),
    };
    if term.negate {
        return span.is_none().then_some((0.0, 0));
    }
    let (a, b) = span?;
    let start = bonus(class_before(orig, a), class_of(orig[a]));
    if let Some(trace) = trace {
        trace.extend(a..b);
    }
    let run = f64::from(u32::try_from(b - a).unwrap_or(u32::MAX));
    Some((run * (MATCH + BONUS_CONSECUTIVE) + start * FIRST_MULTIPLIER, b))
}

/// The first place of `needle` in `hay` at or after `from`.
fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from.min(hay.len()));
    }
    hay.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|at| at + from)
}

/// Whether `text` has `term` at the start of a word.
fn starts_word(text: &[u8], term: &[u8]) -> bool {
    let mut from = 0;
    while let Some(at) = find(text, term, from) {
        if at == 0 || !text[at - 1].is_ascii_alphanumeric() {
            return true;
        }
        from = at + 1;
    }
    false
}

/// How well `query` matches `text` in `mode` (not [`Mode::Regex`]): the
/// score, higher is better, and the bytes matched (from 0) in order. None
/// when a word of the query does not match.
pub(crate) fn match_text(query: &str, text: &str, mode: Mode) -> Option<(f64, Vec<usize>)> {
    let (orig, low) = (text.as_bytes(), text.to_ascii_lowercase());
    let mut scratch = Scratch::default();
    let mut positions = Vec::new();
    let mut total = 0.0;
    for term in terms_of(query, mode) {
        total += scratch.term(&term, orig, low.as_bytes(), Some(&mut positions))?.0;
    }
    positions.sort_unstable();
    Some((total, positions))
}

/// A line of a picker, as the matcher reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Line {
    /// The text shown and matched.
    pub text: String,
    low: String,
    /// The part of the line that counts first, when the picker gives one.
    pub primary: Option<String>,
    /// The whole text that a query matches, when the line shows only a
    /// part of it, and that text in lower case.
    hay: Option<(String, String)>,
    /// What the picker adds to the score of the line when it matches, from
    /// 0 to [`BOOST_MAX`].
    pub boost: f64,
}

impl Line {
    pub(crate) fn new(text: String, primary: Option<String>, search: Option<String>, boost: f64) -> Self {
        let low = text.to_ascii_lowercase();
        let hay = search.map(|hay| {
            let low = hay.to_ascii_lowercase();
            (hay, low)
        });
        Self { text, low, primary, hay, boost: boost.clamp(0.0, BOOST_MAX) }
    }

    fn matched(&self) -> (&[u8], &[u8]) {
        match &self.hay {
            Some((hay, low)) => (hay.as_bytes(), low.as_bytes()),
            None => (self.text.as_bytes(), self.low.as_bytes()),
        }
    }
}

/// A line that matches: its number in the list (from 0), its score and
/// the end of its first match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scored {
    pub index: usize,
    pub score: f64,
    pub finish: usize,
}

/// The order of the matches: the score, then the match that ends sooner,
/// then the shorter line, then the order of the list.
pub(crate) fn by_score(lines: &[Line]) -> impl Fn(&Scored, &Scored) -> std::cmp::Ordering + '_ {
    move |a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.finish.cmp(&b.finish))
            .then(lines[a.index].text.len().cmp(&lines[b.index].text.len()))
            .then(a.index.cmp(&b.index))
    }
}

/// The lines of `base` (numbers in `lines`) that match `query` in `mode`
/// (not [`Mode::Regex`]), best first. An empty query keeps each line of
/// `base` in its order, with no boost.
pub(crate) fn filter(query: &str, lines: &[Line], base: impl Iterator<Item = usize>, mode: Mode) -> Vec<Scored> {
    let terms = terms_of(query, mode);
    if terms.is_empty() {
        return base.map(|index| Scored { index, score: 0.0, finish: 0 }).collect();
    }
    let mut scratch = Scratch::default();
    let mut out: Vec<Scored> = base.filter_map(|index| score_line(&mut scratch, &terms, &lines[index], index)).collect();
    out.sort_by(by_score(lines));
    out
}

/// The score of one line for the terms, with the bonuses of its primary
/// part, of the starts of words, and its boost.
fn score_line(scratch: &mut Scratch, terms: &[Term], line: &Line, index: usize) -> Option<Scored> {
    let (orig, low) = line.matched();
    let mut total = 0.0;
    let mut finish = None;
    for term in terms {
        let (score, at) = scratch.term(term, orig, low, None)?;
        total += score;
        finish.get_or_insert(at);
    }
    if let Some(primary) = &line.primary {
        total += primary_bonus(scratch, terms, primary).unwrap_or(0.0);
    }
    let primary_counts = line.primary.is_some() && total >= PRIMARY_BONUS;
    if !primary_counts && terms.iter().filter(|t| !t.negate).all(|t| starts_word(if t.case { orig } else { low }, &t.text)) {
        total += WORD_BONUS;
    }
    Some(Scored { index, score: total + line.boost, finish: finish.unwrap_or(0) })
}

/// The bonus of a line whose primary part holds each term that must be
/// there: more when the one term is the primary part, or starts it. None
/// when a term is not in the primary part.
fn primary_bonus(scratch: &mut Scratch, terms: &[Term], primary: &str) -> Option<f64> {
    let (orig, low) = (primary.as_bytes(), primary.to_ascii_lowercase());
    let low = low.as_bytes();
    for term in terms.iter().filter(|t| !t.negate) {
        scratch.term(term, orig, low, None)?;
    }
    let mut bonus = PRIMARY_BONUS;
    if let [term] = terms {
        let whole = if term.case { orig } else { low };
        if whole == term.text.as_slice() {
            bonus += EXACT_BONUS;
        } else if whole.starts_with(&term.text) {
            bonus += PREFIX_BONUS;
        }
    }
    Some(bonus)
}

/// Whether a query typed on from `before` can only narrow what `before`
/// matched in `mode`: in fuzzy mode, unless a word says what must not be
/// in the line or what the line ends with, or `before` ends in a `'` or a
/// `^` alone, which is a character to find until a word follows it.
pub(crate) fn narrows(before: &str, query: &str, mode: Mode) -> bool {
    if before.is_empty() || !query.starts_with(before) || mode == Mode::Regex {
        return false;
    }
    if mode == Mode::Exact {
        return true;
    }
    let last_word = before.as_bytes().rsplit(|&b| is_space(b)).next().unwrap_or_default();
    let marker_alone = matches!(last_word, b"'" | b"^");
    !(query.contains('!') || query.contains('$') || marker_alone)
}
