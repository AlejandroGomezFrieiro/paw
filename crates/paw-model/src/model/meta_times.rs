//! The times that a key of a clip's `meta` declares (ADR 0287), and how an
//! edit of the clip moves them.
//!
//! An extension declares where its key holds times: lists of items, each
//! with a field for its start and a field for its end or its length. The
//! model moves those items with the notes, and reads nothing else of the
//! value. It knows no name of an extension.
//!
//! An item keeps its true place, in beats from the start of the clip, also
//! before 0 and after the end. So a cut shortens no item, and a join of the
//! two pieces gives the items of the start. The piece after a cut keeps two
//! kinds of item from before it: an item that crosses the cut, and the last
//! item that holds until the next one (a dynamic, a key).
//! [`KeyTimes::shown`] gives the items as the clip shows them, and
//! [`KeyTimes::put_back`] turns an edit of the shown items into the kept
//! ones.

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

use super::is_default;

#[cfg(test)]
mod props;

/// Two places nearer than this are one place: far under a tick (1/61440 of
/// a beat), and far over the error of a sum of beats.
const EPS: f64 = 1e-6;

/// How far before the end of the clip an item ends that goes on to it or over
/// it. A place at the end is in the bar after the clip.
const EDGE: f64 = 1e-3;

/// The field that [`KeyTimes::shown`] puts on an item that starts before
/// the clip.
const PAST: &str = "past";

/// How a field of an item holds until the next item that has the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FieldHold {
    /// The value holds as a whole: a key signature.
    Whole,
    /// Each entry of the value holds by itself: a clef for each staff.
    Each,
}

/// The items of a list that hold until the next one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemHold {
    /// The values that each field of such an item can have.
    #[serde(rename = "items")]
    fields: BTreeMap<String, Vec<String>>,
    /// The field that tells apart the rows that hold one by one: a staff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
}

/// The times of one list of items.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTimes {
    /// The field of the start, in beats of the clip.
    at: String,
    /// The field of the end, in beats of the clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    /// The field of the length in beats, in place of an end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    length: Option<String>,
    /// The items that hold until the next one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    holds: Option<ItemHold>,
    /// The fields that hold until the next item that has them.
    #[serde(default, skip_serializing_if = "is_default")]
    keeps: BTreeMap<String, FieldHold>,
    /// The fields that are the extension's own record of an item, and say
    /// nothing of what the item is. Two items that differ only in these are
    /// one item at a join, and the first keeps its record.
    #[serde(default, skip_serializing_if = "is_default")]
    own: BTreeSet<String>,
}

/// The times of one key of `meta`: each list of items by its path in the
/// value (`marks`, `layout.breaks`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct KeyTimes(BTreeMap<String, ListTimes>);

/// The times of each key of `meta` that declares some. The project keeps
/// them, so that an edit moves the times with the extension not loaded.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MetaTimes(BTreeMap<String, Arc<KeyTimes>>);

/// Where an item starts and ends.
#[derive(Clone, Copy)]
struct Span {
    start: f64,
    end: f64,
}

/// Whether two values say the same: numbers that are one place are equal,
/// and a list is equal to the table of its entries by number, as Lua has
/// one form for both.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() <= EPS,
            _ => x == y,
        },
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(key, x)| y.get(key).is_some_and(|y| same(x, y)))
        }
        (Value::Array(_), Value::Object(_)) | (Value::Object(_), Value::Array(_)) => {
            same(&Value::Object(entries(a)), &Value::Object(entries(b)))
        }
        _ => a == b,
    }
}

/// The entries of a table by name: those of a list by their number from 1.
fn entries(value: &Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map.clone(),
        Value::Array(list) => {
            list.iter().enumerate().filter(|(_, v)| !v.is_null()).map(|(i, v)| ((i + 1).to_string(), v.clone())).collect()
        }
        _ => Map::new(),
    }
}

/// `beats` as JSON: a whole number stays one in the file.
fn number(beats: f64) -> Value {
    #[expect(clippy::cast_possible_truncation, reason = "a whole number far under 2^53")]
    let whole = (beats.fract() == 0.0 && beats.abs() < 1e15).then_some(beats as i64);
    whole.map_or_else(|| Number::from_f64(beats).map_or(Value::Null, Value::Number), Value::from)
}

/// The list at `path` in `value`.
fn list_at<'a>(value: &'a Value, path: &str) -> Option<&'a Vec<Value>> {
    path.split('.').try_fold(value, |at, word| at.get(word))?.as_array()
}

/// The list at `path` in `value`, to change.
fn list_mut<'a>(value: &'a mut Value, path: &str) -> Option<&'a mut Vec<Value>> {
    path.split('.').try_fold(value, |at, word| at.get_mut(word))?.as_array_mut()
}

/// Put `items` as the list at `path` in `value`. An empty list makes no
/// new entry.
fn put_list(value: &mut Value, path: &str, items: Vec<Value>) {
    if let Some(list) = list_mut(value, path) {
        *list = items;
        return;
    }
    if items.is_empty() {
        return;
    }
    let mut at = value;
    for word in path.split('.') {
        if !at.is_object() {
            *at = Value::Object(Map::new());
        }
        let Value::Object(map) = at else { return };
        at = map.entry(word).or_insert(Value::Null);
    }
    *at = Value::Array(items);
}

impl ItemHold {
    /// The row that `item` holds on, when it holds.
    fn row(&self, item: &Value) -> Option<String> {
        let held = self.fields.iter().all(|(field, values)| {
            item.get(field).and_then(Value::as_str).is_some_and(|value| values.iter().any(|v| v == value))
        });
        held.then(|| self.by.as_ref().and_then(|by| item.get(by)).map(ToString::to_string).unwrap_or_default())
    }
}

impl ListTimes {
    fn span(&self, item: &Value) -> Option<Span> {
        let beat = |field: &String| item.get(field).and_then(Value::as_f64);
        let start = beat(&self.at)?;
        let to = self.to.as_ref().and_then(beat);
        let length = self.length.as_ref().and_then(beat);
        Some(Span { start, end: to.or_else(|| length.map(|length| start + length)).unwrap_or(start) })
    }

    fn start(&self, item: &Value) -> f64 {
        self.span(item).map_or(f64::NEG_INFINITY, |span| span.start)
    }

    /// Put `item` at `span`. An item with no end keeps none.
    fn set_span(&self, item: &mut Value, span: Span) {
        let Value::Object(item) = item else { return };
        item.insert(self.at.clone(), number(span.start));
        for (field, value) in [(&self.to, span.end), (&self.length, span.end - span.start)] {
            if let Some(field) = field.as_ref().filter(|field| item.contains_key(*field)) {
                item.insert(field.clone(), number(value));
            }
        }
    }

    /// Give each time of `items` through `f`.
    fn map(&self, items: &mut [Value], f: impl Fn(Span) -> Span) {
        for item in items {
            if let Some(span) = self.span(item) {
                self.set_span(item, f(span));
            }
        }
    }

    /// Whether two items say the same, wherever they are and whatever the
    /// extension recorded of each.
    fn says_same(&self, a: &Value, b: &Value) -> bool {
        let says = |item: &Value| -> Option<Map<String, Value>> {
            let times = [Some(&self.at), self.to.as_ref(), self.length.as_ref()];
            let said = |field: &String| !self.own.contains(field) && !times.contains(&Some(field));
            Some(item.as_object()?.iter().filter(|(field, _)| said(field)).map(|(field, value)| (field.clone(), value.clone())).collect())
        };
        match (says(a), says(b)) {
            (Some(a), Some(b)) => same(&Value::Object(a), &Value::Object(b)),
            _ => same(a, b),
        }
    }

    /// Whether two items start at one place.
    fn start_together(&self, a: &Value, b: &Value) -> bool {
        (self.start(a) - self.start(b)).abs() <= EPS
    }

    fn end(&self, item: &Value) -> f64 {
        self.span(item).map_or(f64::NEG_INFINITY, |span| span.end)
    }

    fn sort(&self, items: &mut [Value]) {
        items.sort_by(|a, b| self.start(a).total_cmp(&self.start(b)));
    }

    /// The last item of each row that holds, of those that start before
    /// `at`: its place in `items` by its row.
    fn held_at<V: Borrow<Value>>(&self, items: &[V], at: f64) -> HashMap<String, usize> {
        let mut held: HashMap<String, usize> = HashMap::new();
        let Some(holds) = &self.holds else { return held };
        for (i, item) in items.iter().map(Borrow::borrow).enumerate() {
            let Some(row) = self.span(item).filter(|span| span.start < at - EPS).and_then(|_| holds.row(item)) else { continue };
            let last = held.entry(row).or_insert(i);
            if self.start(item) >= self.start(items[*last].borrow()) {
                *last = i;
            }
        }
        held
    }

    /// What `items` that start before `at` say there of the field `field`,
    /// and the places of the items that say it.
    fn field_at<V: Borrow<Value>>(
        &self,
        items: &[V],
        field: &str,
        hold: FieldHold,
        at: f64,
    ) -> Option<(Value, HashSet<usize>)> {
        let mut past: Vec<(usize, &Value)> = items
            .iter()
            .map(Borrow::borrow)
            .enumerate()
            .filter(|(_, item)| self.span(item).is_some_and(|span| span.start < at - EPS))
            .filter_map(|(i, item)| Some((i, item.get(field).filter(|value| !value.is_null())?)))
            .collect();
        past.sort_by(|a, b| self.start(items[a.0].borrow()).total_cmp(&self.start(items[b.0].borrow())));
        match hold {
            FieldHold::Whole => past.last().map(|(i, value)| ((*value).clone(), HashSet::from([*i]))),
            FieldHold::Each => {
                let mut all: BTreeMap<String, (usize, Value)> = BTreeMap::new();
                for (i, value) in &past {
                    all.extend(entries(value).into_iter().map(|(key, value)| (key, (*i, value))));
                }
                let from = all.values().map(|(i, _)| *i).collect();
                let value: Map<String, Value> = all.into_iter().map(|(key, (_, value))| (key, value)).collect();
                (!value.is_empty()).then_some((Value::Object(value), from))
            }
        }
    }

    /// The items of the piece of a clip `length` long from beat `from` to beat
    /// `to`, from the start of the piece. Of the items that start before the
    /// piece, those that end there and those that a later one replaced say
    /// nothing in it, and stay out.
    fn piece(&self, items: &[Value], (from, to): (f64, f64), length: f64) -> Vec<Value> {
        let within = |item: &&Value| to >= length - EPS || self.start(item) < to - EPS;
        let kept: Vec<&Value> = items.iter().filter(within).collect();
        if from <= EPS {
            return kept.into_iter().cloned().collect();
        }
        let mut says: HashSet<usize> = self.held_at(&kept, from).into_values().collect();
        for (field, hold) in &self.keeps {
            says.extend(self.field_at(&kept, field, *hold, from).into_iter().flat_map(|(_, said)| said));
        }
        let ended = |item: &Value| self.span(item).is_some_and(|span| span.start < from - EPS && span.end <= from + EPS);
        let speaks = |(i, item): (usize, &Value)| (says.contains(&i) || !ended(item)).then(|| item.clone());
        let mut out: Vec<Value> = kept.into_iter().enumerate().filter_map(speaks).collect();
        self.map(&mut out, |s| Span { start: s.start - from, end: s.end - from });
        out
    }

    /// The item of `items`, of a clip that ends at `length`, that `item` of the
    /// next clip goes on: both say the same, the first goes on over its clip's
    /// end, and `item` starts before its own clip. They start at one place, or
    /// the clips touch: then bars were taken out between them, or put in.
    fn goes_on(&self, items: &[Value], item: &Value, length: f64, touch: bool, taken: &HashSet<usize>) -> Option<usize> {
        let ones = || {
            items
                .iter()
                .enumerate()
                .filter(|(i, mine)| !taken.contains(i) && self.end(mine) > length + EPS && self.says_same(mine, item))
        };
        let together = ones().find(|(_, mine)| self.start_together(mine, item));
        together.or_else(|| ones().next().filter(|_| touch)).map(|(i, _)| i)
    }

    /// Join `next`, in beats from `by`, to `items` of a clip `length` long.
    fn join(&self, items: &mut Vec<Value>, length: f64, mut next: Vec<Value>, by: f64) {
        self.map(&mut next, |s| Span { start: s.start + by, end: s.end + by });
        let touch = (by - length).abs() <= EPS;
        let (past, mut own): (Vec<Value>, Vec<Value>) =
            next.into_iter().partition(|item| self.start(item) < by - EPS);
        let held = self.held_at(&past, by);
        items.retain(|item| {
            let start = self.start(item);
            let row = || self.holds.as_ref().and_then(|holds| holds.row(item));
            let said = || row().is_some_and(|row| held.contains_key(&row) || self.replaced(&own, &row, by));
            start <= length + EPS && !(touch && start >= by - EPS && said())
        });
        let mut whole: HashSet<usize> = HashSet::new();
        let mut seam: Vec<Value> = Vec::new();
        for (i, item) in past.iter().enumerate() {
            let span = self.span(item);
            if span.is_none_or(|span| span.end > by + EPS) {
                let Some(mine) = self.goes_on(items, item, length, touch, &whole) else {
                    seam.push(item.clone());
                    continue;
                };
                whole.insert(mine);
                if let (Some(span), Some(first)) = (span, self.span(&items[mine])) {
                    self.set_span(&mut items[mine], Span { end: span.end, ..first });
                }
            } else if held.iter().any(|(row, last)| *last == i && !self.replaced(&own, row, by) && !self.level_is(items, row, item, by)) {
                seam.push(item.clone());
            }
        }
        self.map(&mut seam, |s| Span { start: by, end: s.end.max(by) });
        for (i, item) in items.iter_mut().enumerate() {
            if let Some(span) = self.span(item).filter(|span| span.end > length + EPS && !whole.contains(&i)) {
                self.set_span(item, Span { end: length, ..span });
            }
        }
        self.join_fields(items, &mut own, &past, by);
        let twice = |mine: &Value, item: &Value| {
            self.start_together(mine, item) && (self.end(mine) - self.end(item)).abs() <= EPS && self.says_same(mine, item)
        };
        own.retain(|item| !items.iter().any(|mine| twice(mine, item)));
        items.append(&mut seam);
        items.append(&mut own);
        self.sort(items);
    }

    /// Whether an item of `items` at `at` is the next one of `row`.
    fn replaced(&self, items: &[Value], row: &str, at: f64) -> bool {
        let Some(holds) = &self.holds else { return false };
        items.iter().any(|item| (self.start(item) - at).abs() <= EPS && holds.row(item).as_deref() == Some(row))
    }

    /// Whether what holds on `row` at `at` in `items` says what `item` does.
    fn level_is(&self, items: &[Value], row: &str, item: &Value, at: f64) -> bool {
        let Some(holds) = &self.holds else { return false };
        self.held_at(items, at)
            .get(row)
            .is_some_and(|i| holds.fields.keys().all(|field| items[*i].get(field) == item.get(field)))
    }

    /// Put the fields that `past`, the items of the next clip from before
    /// the seam at `at`, say there on the item of `own` at `at`, when `items`
    /// say another thing there.
    fn join_fields(&self, items: &[Value], own: &mut Vec<Value>, past: &[Value], at: f64) {
        for (field, hold) in &self.keeps {
            let Some((value, _)) = self.field_at(past, field, *hold, at) else { continue };
            let mine = self.field_at(items, field, *hold, at).map(|(mine, _)| mine);
            let new = match hold {
                FieldHold::Whole => mine.is_none_or(|mine| !same(&mine, &value)).then_some(value),
                FieldHold::Each => {
                    let mine = mine.map(|mine| entries(&mine)).unwrap_or_default();
                    let new: Map<String, Value> = entries(&value)
                        .into_iter()
                        .filter(|(key, value)| mine.get(key).is_none_or(|mine| !same(mine, value)))
                        .collect();
                    (!new.is_empty()).then_some(Value::Object(new))
                }
            };
            let Some(new) = new else { continue };
            let i = own.iter().position(|item| (self.start(item) - at).abs() <= EPS).unwrap_or_else(|| {
                own.insert(0, Value::Object(Map::from_iter([(self.at.clone(), number(at))])));
                0
            });
            put_under(&mut own[i], field, *hold, new);
        }
    }

    /// The items as the clip shows them, each with its place in `items`:
    /// one from no item is made of the fields that hold at `from`.
    fn shown(&self, items: &[Value], from: f64, length: f64) -> Vec<(Value, Option<usize>)> {
        let held = self.held_at(items, from);
        let mut out: Vec<(Value, Option<usize>)> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let Some(span) = self.span(item) else {
                out.push((item.clone(), Some(i)));
                continue;
            };
            let holds = || held.iter().any(|(row, last)| *last == i && !self.replaced(items, row, from));
            if span.start > length + EPS || (span.start < from - EPS && span.end <= from + EPS && !holds()) {
                continue;
            }
            let mut item = item.clone();
            let start = span.start.max(from);
            let edge = if self.to.is_some() { length - EDGE } else { length };
            let end = span.end.min(edge);
            let now = Span { start, end: end.max(start) };
            if (now.start - span.start).abs() > EPS || (now.end - span.end).abs() > EPS {
                self.set_span(&mut item, now);
            }
            if span.start < -EPS {
                item[PAST] = number(span.start);
            }
            out.push((item, Some(i)));
        }
        for (field, hold) in &self.keeps {
            let Some((value, says)) = self.field_at(items, field, *hold, from) else { continue };
            let at = out.iter().position(|(item, _)| (self.start(item) - from).abs() <= EPS);
            let i = at.unwrap_or_else(|| {
                let last = says.iter().map(|&i| self.start(&items[i])).fold(f64::NEG_INFINITY, f64::max);
                let made = Map::from_iter([(self.at.clone(), number(from)), (PAST.to_owned(), number(last))]);
                out.insert(0, (Value::Object(made), None));
                0
            });
            put_under(&mut out[i].0, field, *hold, value);
        }
        out
    }

    /// The items to keep, after an edit made `after` of the shown items of
    /// `items`: see [`KeyTimes::put_back`].
    fn put_back(&self, items: &[Value], mut after: Vec<Value>, from: f64, length: f64) -> Vec<Value> {
        let shown = self.shown(items, from, length);
        let mut out: Vec<Option<Value>> = items.iter().cloned().map(Some).collect();
        let at_start = |item: &Value| (self.start(item) - from).abs() <= EPS;
        for (field, hold) in &self.keeps {
            if self.field_at(items, field, *hold, from).is_none() {
                continue;
            }
            let was = shown.iter().find(|(item, _)| at_start(item));
            let mine = after.iter().position(at_start);
            let now = mine.and_then(|i| after[i].get(field)).cloned().unwrap_or(Value::Null);
            if was.and_then(|(item, _)| item.get(field)).is_some_and(|was| same(was, &now)) {
                let before = was.and_then(|(_, i)| items[(*i)?].get(field)).cloned();
                if let Some(Value::Object(item)) = mine.map(|i| &mut after[i]) {
                    match before {
                        Some(before) => item.insert(field.clone(), before),
                        None => item.remove(field),
                    };
                }
            } else {
                for item in out.iter_mut().flatten().filter(|item| self.start(item) < from - EPS) {
                    if let Value::Object(item) = item {
                        item.remove(field);
                    }
                }
            }
        }
        for (item, i) in &shown {
            let Some(i) = *i else { continue };
            let restored = {
                let mut kept = item.clone();
                for field in self.keeps.keys().filter(|_| at_start(item)) {
                    match (items[i].get(field), &mut kept) {
                        (Some(value), Value::Object(kept)) => drop(kept.insert(field.clone(), value.clone())),
                        (None, Value::Object(kept)) => drop(kept.remove(field)),
                        _ => {}
                    }
                }
                kept
            };
            if restored == items[i] {
                out[i] = None;
            } else if let Some(mine) = after.iter().position(|mine| same(mine, &restored)) {
                after.remove(mine);
            } else {
                out[i] = None;
                if self.start(&items[i]) < from - EPS
                    && let Some(row) = self.holds.as_ref().and_then(|holds| holds.row(&items[i]))
                {
                    self.drop_row(&mut out, &row, from);
                }
            }
        }
        for item in &mut after {
            let past = item.get(PAST).and_then(Value::as_f64);
            let holds = self.holds.as_ref().is_some_and(|holds| holds.row(item).is_some());
            if let (Some(start), Some(span), false) = (past, self.span(item).filter(|span| span.end > from + EPS && (span.start - from).abs() <= EPS), holds) {
                self.set_span(item, Span { start, ..span });
            }
            if let Value::Object(item) = item {
                item.remove(PAST);
            }
        }
        let says = |item: &Value| item.as_object().is_none_or(|item| item.keys().any(|key| *key != self.at));
        let mut all: Vec<Value> = out.into_iter().flatten().chain(after).filter(says).collect();
        self.sort(&mut all);
        all
    }

    /// Take the items of `row` before `at` out of `items`.
    fn drop_row(&self, items: &mut [Option<Value>], row: &str, at: f64) {
        for slot in items {
            let gone = slot.as_ref().is_some_and(|item| {
                self.start(item) < at - EPS && self.holds.as_ref().and_then(|holds| holds.row(item)).as_deref() == Some(row)
            });
            if gone {
                *slot = None;
            }
        }
    }
}

/// Put `value` on `item` under what it says itself of `field`.
fn put_under(item: &mut Value, field: &str, hold: FieldHold, value: Value) {
    let Value::Object(item) = item else { return };
    match (item.get_mut(field).filter(|own| !own.is_null()), hold) {
        (None, _) => {
            item.insert(field.to_owned(), value);
        }
        (Some(_), FieldHold::Whole) => {}
        (Some(own), FieldHold::Each) => {
            let mut all = entries(&value);
            all.extend(entries(own));
            *own = Value::Object(all);
        }
    }
}

impl KeyTimes {
    /// # Errors
    ///
    /// A path or a field with no name, or a list with an end and a length.
    pub fn check(&self) -> Result<()> {
        for (path, list) in &self.0 {
            if path.split('.').any(str::is_empty) {
                bail!("`times` names a list by its path, as `marks` or `layout.breaks`, not `{path}`");
            }
            if list.at.is_empty() {
                bail!("`times.{path}.at` names the field of the start");
            }
            if list.to.is_some() && list.length.is_some() {
                bail!("`times.{path}` has `to` or `length`, not both");
            }
        }
        Ok(())
    }

    /// Change each declared list of `value`.
    fn each(&self, value: &mut Value, mut f: impl FnMut(&ListTimes, &mut Vec<Value>)) {
        for (path, times) in &self.0 {
            if let Some(items) = list_mut(value, path) {
                f(times, items);
            }
        }
    }

    /// The part of `value` for a piece of a clip `length` long. Only what the
    /// piece keeps is copied.
    fn piece(&self, value: &Value, span: (f64, f64), length: f64) -> Value {
        let mut out = self.bare(value, "");
        for (path, times) in &self.0 {
            if let (Some(items), Some(list)) = (list_at(value, path), list_mut(&mut out, path)) {
                *list = times.piece(items, span, length);
            }
        }
        out
    }

    /// A copy of `value`, which is at `path`, with each declared list empty.
    fn bare(&self, value: &Value, path: &str) -> Value {
        let Value::Object(map) = value else { return value.clone() };
        let entry = |(word, value): (&String, &Value)| {
            let at = if path.is_empty() { word.clone() } else { format!("{path}.{word}") };
            let copy = if self.0.contains_key(&at) && value.is_array() {
                Value::Array(Vec::new())
            } else if self.0.keys().any(|list| list.strip_prefix(&at).is_some_and(|rest| rest.starts_with('.'))) {
                self.bare(value, &at)
            } else {
                value.clone()
            };
            (word.clone(), copy)
        };
        Value::Object(map.iter().map(entry).collect())
    }

    /// `value` as the clip shows it from beat `from` (its start, or the
    /// start of the bar that it starts in) to `length`: with no item that
    /// says nothing there. An item that started before and still holds is at
    /// `from`, and each item from before the start of the clip has its true
    /// start in `past`. An item that goes on to the end stops just before it.
    #[must_use]
    pub fn shown(&self, value: &Value, from: f64, length: f64) -> Value {
        let mut out = value.clone();
        self.each(&mut out, |times, items| {
            *items = times.shown(items, from, length).into_iter().map(|(item, _)| item).collect();
        });
        out
    }

    /// The value to keep after an edit made `after` of what
    /// [`KeyTimes::shown`] gave of `value`. An item that the edit left as it
    /// was shown keeps its true place, and so does an item that was not
    /// shown. An item from before the clip that the edit took away or
    /// changed is gone, with those that it replaced. One that goes on into the
    /// clip keeps its true start when the edit changed another thing of it.
    #[must_use]
    pub fn put_back(&self, value: &Value, mut after: Value, from: f64, length: f64) -> Value {
        for (path, times) in &self.0 {
            let Some(items) = list_at(value, path) else {
                continue;
            };
            let edited = list_at(&after, path).cloned().unwrap_or_default();
            put_list(&mut after, path, times.put_back(items, edited, from, length));
        }
        after
    }
}

impl MetaTimes {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&KeyTimes> {
        self.0.get(key).map(|times| &**times)
    }

    pub(crate) fn put(&mut self, key: &str, times: KeyTimes) {
        self.0.insert(key.to_owned(), Arc::new(times));
    }

    /// Take the times of each key of `other`, in place of its own. A key that
    /// `other` knows to have none has none.
    pub fn learn(&mut self, other: &Self) {
        for (key, times) in &other.0 {
            if times.0.is_empty() {
                self.0.remove(key);
            } else if self.0.get(key) != Some(times) {
                self.0.insert(key.clone(), times.clone());
            }
        }
    }

    /// Only the times of the keys that `used` holds.
    #[must_use]
    pub fn only(&self, used: impl Fn(&str) -> bool) -> Self {
        Self(self.0.iter().filter(|(key, _)| used(key)).map(|(key, times)| (key.clone(), times.clone())).collect())
    }

    /// Change the times of `meta` through `f`.
    fn each(&self, meta: &mut Map<String, Value>, mut f: impl FnMut(&ListTimes, &mut Vec<Value>)) {
        for (key, times) in &self.0 {
            if let Some(value) = meta.get_mut(key) {
                times.each(value, &mut f);
            }
        }
    }

    /// The entries of `meta` whose key declares its times.
    #[must_use]
    pub fn declared(&self, meta: &Map<String, Value>) -> Map<String, Value> {
        self.of(meta).map(|(key, value, _)| (key.clone(), value.clone())).collect()
    }

    /// The entries of `meta` whose key declares its times, with the times.
    fn of<'a>(&'a self, meta: &'a Map<String, Value>) -> impl Iterator<Item = (&'a String, &'a Value, &'a KeyTimes)> {
        meta.iter().filter_map(|(key, value)| Some((key, value, self.get(key)?)))
    }

    /// The entries of `meta` whose key declares its times, for the piece of a
    /// clip `length` long from beat `from` to beat `to`. A piece that keeps an
    /// edge of the clip keeps what lies past the edge.
    #[must_use]
    pub fn piece(&self, meta: &Map<String, Value>, span: (f64, f64), length: f64) -> Map<String, Value> {
        self.of(meta).map(|(key, value, times)| (key.clone(), times.piece(value, span, length))).collect()
    }

    /// Move the times of `meta` by `by` beats.
    pub fn shift(&self, meta: &mut Map<String, Value>, by: f64) {
        self.each(meta, |times, items| times.map(items, |s| Span { start: s.start + by, end: s.end + by }));
    }

    /// Make the times of `meta` `k` times as far from the start of the clip.
    pub fn scale(&self, meta: &mut Map<String, Value>, k: f64) {
        self.each(meta, |times, items| times.map(items, |s| Span { start: s.start * k, end: s.end * k }));
    }

    /// Turn the times of `meta` round in a clip `length` long.
    pub fn reverse(&self, meta: &mut Map<String, Value>, length: f64) {
        self.each(meta, |times, items| {
            times.map(items, |s| Span { start: length - s.end, end: length - s.start });
            times.sort(items);
        });
    }

    /// Join the `meta` of a clip that starts `by` beats after to `meta` of a
    /// clip `length` long. An item that a cut of one clip put in both is one
    /// item again. What held at the start of the next clip starts at the
    /// seam when the first clip says another thing there. Where both clips
    /// keep other data in a key, that of the first stays.
    pub fn join(&self, meta: &mut Map<String, Value>, length: f64, next: &Map<String, Value>, by: f64) {
        for (key, times) in &self.0 {
            let Some(next) = next.get(key) else { continue };
            let known = meta.contains_key(key);
            let mine = meta.entry(key.clone()).or_insert_with(|| next.clone());
            for (path, list) in &times.0 {
                let Some(more) = list_at(next, path) else { continue };
                let mut items = if known { list_at(mine, path).cloned().unwrap_or_default() } else { Vec::new() };
                list.join(&mut items, length, more.clone(), by);
                put_list(mine, path, items);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn times() -> MetaTimes {
        let score: KeyTimes = serde_json::from_value(json!({
            "marks": { "at": "at", "to": "to", "holds": { "items": { "kind": ["dynamic"], "value": ["p", "f", "ff"] }, "by": "staff" }, "own": ["wrote"] },
            "bars": { "at": "at", "keeps": { "key": "whole", "clef": "each" } },
            "layout.breaks": { "at": "at" },
        }))
        .expect("the times");
        score.check().expect("good times");
        let mut times = MetaTimes::default();
        times.put("score", score);
        times
    }

    fn meta(value: Value) -> Map<String, Value> {
        Map::from_iter([("score".to_owned(), value), ("other".to_owned(), json!({ "at": 1 }))])
    }

    fn cut(value: Value, at: f64, length: f64) -> (Map<String, Value>, Map<String, Value>) {
        let times = times();
        let whole = meta(value);
        (times.piece(&whole, (0.0, at), length), times.piece(&whole, (at, length), length))
    }

    #[test]
    fn the_piece_after_a_cut_keeps_what_crosses_it_and_what_holds_there() {
        let (left, right) = cut(
            json!({
                "version": 1,
                "marks": [
                    { "kind": "dynamic", "value": "ff", "at": 0 },
                    { "kind": "dynamic", "value": "p", "at": 2 },
                    { "kind": "slur", "at": 1, "to": 3 },
                    { "kind": "slur", "at": 6, "to": 10 },
                    { "kind": "text", "value": "dolce", "at": 2 },
                    { "kind": "dynamic", "value": "f", "at": 12 },
                ],
                "bars": [
                    { "at": 0, "key": { "fifths": 1 }, "clef": ["bass", "alto"] },
                    { "at": 4, "clef": { "2": "tenor" }, "barline": "||" },
                ],
            }),
            8.0,
            16.0,
        );
        assert_eq!(left["score"]["marks"].as_array().map(Vec::len), Some(5), "the f at 12 is not in the left piece");
        assert_eq!(left["score"]["marks"][3], json!({ "kind": "slur", "at": 6, "to": 10 }), "a slur stays whole");
        assert_eq!(
            right["score"],
            json!({
                "version": 1,
                "marks": [
                    { "kind": "dynamic", "value": "p", "at": -6 },
                    { "kind": "slur", "at": -2, "to": 2 },
                    { "kind": "dynamic", "value": "f", "at": 4 },
                ],
                "bars": [
                    { "at": -8, "key": { "fifths": 1 }, "clef": ["bass", "alto"] },
                    { "at": -4, "clef": { "2": "tenor" }, "barline": "||" },
                ],
            })
        );
        assert_eq!((left.get("other"), right.get("other")), (None, None), "a key that declares no times is in no piece");
    }

    #[test]
    fn a_join_of_two_clips_puts_at_the_seam_only_what_the_first_does_not_say_there() {
        let first = json!({
            "marks": [{ "kind": "dynamic", "value": "p", "at": 0 }, { "kind": "slur", "at": 3, "to": 6 }],
            "bars": [{ "at": 0, "key": { "fifths": 1 }, "clef": ["bass"] }],
        });
        let next = |level: &str, fifths: i32| {
            json!({
                "marks": [
                    { "kind": "dynamic", "value": level, "at": -4 },
                    { "kind": "slur", "at": -1, "to": 1 },
                    { "kind": "text", "value": "dolce", "at": 1 },
                ],
                "bars": [{ "at": -4, "key": { "fifths": fifths }, "clef": ["bass"] }],
                "layout": { "breaks": [{ "at": 0 }] },
            })
        };
        let joined = |next: Value| {
            let mut mine = meta(first.clone());
            times().join(&mut mine, 4.0, &meta(next), 4.0);
            mine["score"].clone()
        };
        let one = joined(next("p", 1));
        assert_eq!(
            one["marks"],
            json!([
                { "kind": "dynamic", "value": "p", "at": 0 },
                { "kind": "slur", "at": 3, "to": 5 },
                { "kind": "text", "value": "dolce", "at": 5 },
            ])
        );
        assert_eq!(one["bars"].as_array().map(Vec::len), Some(1), "the key and the clef are those of the first");
        assert_eq!(one["layout"]["breaks"], json!([{ "at": 4 }]));
        let other = joined(next("f", -2));
        let levels: Vec<Value> = list_at(&other, "marks").unwrap().iter().filter(|mark| mark["kind"] == "dynamic").cloned().collect();
        let level = |value: &str, at: u8| json!({ "kind": "dynamic", "value": value, "at": at });
        assert_eq!(levels, [level("p", 0), level("f", 4)]);
        assert_eq!(other["bars"][1], json!({ "at": 4, "key": { "fifths": -2 } }), "the clef is the same");
    }

    #[test]
    fn two_pieces_of_one_item_are_one_item_after_a_join() {
        let rit = |at: i32, to: i32| json!({ "id": "k1", "kind": "tempo", "value": "rit.", "at": at, "to": to });
        let with = |mut item: Value, field: &str, value: Value| {
            item[field] = value;
            item
        };
        let level = |value: &str, at: i32| json!({ "kind": "dynamic", "value": value, "at": at });
        let recorded = with(rit(2, 10), "wrote", json!({ "at": 2 }));
        for (what, first, next, by, joined) in [
            ("a cut", vec![recorded.clone()], vec![rit(-6, 2)], 8.0, vec![recorded]),
            ("bars taken out between", vec![rit(2, 14)], vec![rit(-8, 4)], 8.0, vec![rit(2, 12)]),
            ("another end in the next", vec![rit(2, 10)], vec![rit(-6, 5)], 8.0, vec![rit(2, 13)]),
            ("clips that do not touch", vec![rit(2, 14)], vec![rit(-8, 4)], 9.0, vec![rit(2, 8), rit(9, 13)]),
            ("another value", vec![rit(2, 10)], vec![with(rit(-6, 2), "value", json!("accel."))], 8.0, vec![
                rit(2, 8),
                with(rit(8, 10), "value", json!("accel.")),
            ]),
            ("a level at the end of the first", vec![level("p", 0), level("f", 8)], vec![level("p", -8)], 8.0, vec![level("p", 0)]),
            ("a level that only the first says", vec![level("f", 8)], vec![], 8.0, vec![level("f", 8)]),
        ] {
            let mut mine = meta(json!({ "marks": first }));
            times().join(&mut mine, 8.0, &meta(json!({ "marks": next })), by);
            assert_eq!(mine["score"]["marks"], json!(joined), "{what}");
        }
    }

    #[test]
    fn a_clip_shows_what_holds_at_its_start_and_an_edit_of_that_reaches_what_it_keeps() {
        let times = times();
        let score = times.get("score").expect("the times");
        let kept = json!({
            "marks": [
                { "kind": "dynamic", "value": "ff", "at": -9 },
                { "kind": "dynamic", "value": "p", "at": -6 },
                { "kind": "slur", "at": -2, "to": 2 },
                { "kind": "text", "value": "dolce", "at": 1 },
                { "kind": "slur", "at": 6, "to": 10 },
                { "kind": "text", "value": "late", "at": 20 },
            ],
            "bars": [{ "at": -8, "key": { "fifths": 1 }, "clef": ["bass", "alto"] }, { "at": -4, "clef": { "2": "tenor" } }],
        });
        let shown = score.shown(&kept, 0.0, 8.0);
        assert_eq!(
            shown,
            json!({
                "marks": [
                    { "kind": "dynamic", "value": "p", "at": 0, "past": -6 },
                    { "kind": "slur", "at": 0, "to": 2, "past": -2 },
                    { "kind": "text", "value": "dolce", "at": 1 },
                    { "kind": "slur", "at": 6, "to": 7.999 },
                ],
                "bars": [{ "at": 0, "past": -4, "key": { "fifths": 1 }, "clef": { "1": "bass", "2": "tenor" } }],
            })
        );
        assert_eq!(score.put_back(&kept, shown.clone(), 0.0, 8.0), kept, "an edit that changes nothing");

        let mut louder = shown.clone();
        louder["marks"][0]["value"] = json!("f");
        let now = score.put_back(&kept, louder, 0.0, 8.0);
        assert_eq!(now["marks"][1], json!({ "kind": "dynamic", "value": "f", "at": 0 }), "written by the user now");
        assert_eq!(now["marks"].as_array().map(Vec::len), Some(5), "the ff and the p from before are gone");

        let mut shorter = shown.clone();
        shorter["marks"][1]["to"] = json!(1);
        let now = score.put_back(&kept, shorter, 0.0, 8.0);
        assert_eq!(now["marks"][2], json!({ "kind": "slur", "at": -2, "to": 1 }), "a slur with another end keeps its start");

        let mut bare = shown;
        bare["marks"] = json!([]);
        bare["bars"] = json!([{ "at": 0, "key": { "fifths": 1 } }]);
        let now = score.put_back(&kept, bare, 0.0, 8.0);
        assert_eq!(now["marks"], json!([{ "kind": "text", "value": "late", "at": 20 }]), "only what was not shown");
        assert_eq!(now["bars"], json!([{ "at": -8, "key": { "fifths": 1 } }]), "the key still holds, and the clefs went");
    }
}
