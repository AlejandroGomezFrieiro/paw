//! The words of a step: what changed between two states of the project, in
//! phrases that a user reads on the command row (ADR 0233). The undo
//! history keeps each state as a snapshot that shares its parts through
//! `Arc`, so the walk skips each part that the two states share.
//!
//! The same words serve three needs: the report of an action that gave no
//! message, the message of `u` and `Ctrl-r`, and the losses of a plan.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use crate::model::{Clip, ClipContent, DeviceInst, Id, Lane, Note, Notes, Part, Project, Target};

/// The most phrases that the words of a step show. The rest is a count.
const SHOWN: usize = 3;

/// The one phrase of the changed notes of a step, and what it counts.
#[derive(Debug, PartialEq)]
struct NotesSaid {
    /// Where the phrase is in the list.
    at: usize,
    added: usize,
    changed: usize,
    removed: usize,
    /// The one shift of every changed note, while notes only changed.
    shift: Option<NoteShift>,
    clips: usize,
    /// The first clip, which the phrase names while it is the only one.
    clip: String,
}

impl NotesSaid {
    /// The phrase: each kind of change with its total over the clips.
    fn words(&self) -> String {
        let count = |notes: usize| format!("{notes} note{}", if notes == 1 { "" } else { "s" });
        let alone = self.clips == 1;
        let place = if alone { self.clip.clone() } else { format!("{} clips", self.clips) };
        let of = |many: usize| if alone { format!("{} of {place}", count(many)) } else { format!("{} in {place}", count(many)) };
        match (self.added, self.changed, self.removed) {
            (added, 0, 0) => format!("added {} to {place}", count(added)),
            (0, 0, removed) => format!("removed {}", of(removed)),
            (0, changed, 0) => match self.shift {
                Some(shift) if alone => shift.words(&of(changed)),
                Some(shift) => format!("{} in {place}", shift.words(&count(changed))),
                None => format!("changed {}", of(changed)),
            },
            (added, changed, removed) => {
                let kinds: Vec<String> = [("added", added), ("changed", changed), ("removed", removed)]
                    .into_iter()
                    .filter(|(_, notes)| *notes > 0)
                    .enumerate()
                    .map(|(i, (verb, notes))| if i == 0 { format!("{verb} {}", count(notes)) } else { format!("{verb} {notes}") })
                    .collect();
                format!("{} in {place}", and_list(&kinds))
            }
        }
    }
}

/// What a step changed, in phrases, in the order of the project: the
/// project, then each part, its devices, its lanes and its clips.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct StepWords {
    phrases: Vec<String>,
    /// The phrase of the changed notes, which every clip adds to.
    notes: Option<NotesSaid>,
    /// A phrase gives only a count of changed notes (`changed 12 notes of
    /// riff`), not what changed: the description of the key names the
    /// step better.
    vague: bool,
}

impl StepWords {
    /// The words of the change from `before` to `after`.
    pub(crate) fn of(before: &Project, after: &Project) -> Self {
        let mut words = Self::default();
        words.project(before, after);
        let parts_before: HashMap<Id, &Arc<Part>> = before.all_parts().map(|part| (part.id(), part)).collect();
        let parts_after: HashMap<Id, &Arc<Part>> = after.all_parts().map(|part| (part.id(), part)).collect();
        words.part_order(before, after);
        for part in after.all_parts() {
            match parts_before.get(&part.id()) {
                None => words.say(format!("added the part {}", part_name(part))),
                Some(was) if Arc::ptr_eq(was, part) => {}
                Some(was) => words.part(was, part),
            }
        }
        words.moved_members(&parts_before, &parts_after);
        for part in before.all_parts().filter(|part| !parts_after.contains_key(&part.id())) {
            words.say(format!("removed the part {}", part_name(part)));
        }
        words
    }

    /// What the change from `before` to `after` deleted of the data inside
    /// the parts: each lane with its points and each clip with its notes,
    /// also those of a part that went. A part or a device that went is not
    /// a loss here: the plan of the change names it.
    pub(crate) fn losses(before: &Project, after: &Project) -> Vec<String> {
        let parts_after: HashMap<Id, &Arc<Part>> = after.all_parts().map(|part| (part.id(), part)).collect();
        let clips_after: BTreeSet<Id> = after.all_parts().flat_map(|part| part.clips.iter().map(|clip| clip.id)).collect();
        let mut losses = Vec::new();
        for was in before.all_parts() {
            let now = parts_after.get(&was.id()).copied();
            if now.is_some_and(|now| Arc::ptr_eq(now, was)) {
                continue;
            }
            let lanes: Vec<&Arc<Lane>> = match now {
                Some(now) => gone_lanes(was, now),
                None => was.curve_lanes().collect(),
            };
            losses.extend(lanes.into_iter().map(|lane| format!("the lane {}", lane_words(lane))));
            let clips = was.clips.iter().filter(|clip| !clips_after.contains(&clip.id));
            losses.extend(clips.map(|clip| format!("the clip {}{}", clip_name(clip), note_count(clip))));
        }
        losses
    }

    /// The words as one line: three phrases at most, then a count of the
    /// rest. `None` when the step changed nothing.
    pub(crate) fn text(&self) -> Option<String> {
        let (shown, rest) = self.phrases.split_at(self.phrases.len().min(SHOWN));
        let mut text = shown.join(", ");
        match rest.len() {
            0 => {}
            1 => text.push_str(", and 1 more change"),
            more => text.push_str(&format!(", and {more} more changes")),
        }
        (!text.is_empty()).then_some(text)
    }

    /// True when a phrase gives only a count of changed notes.
    pub(crate) fn vague(&self) -> bool {
        self.vague
    }

    /// Every phrase, with no limit.
    pub(crate) fn phrases(&self) -> &[String] {
        &self.phrases
    }

    fn say(&mut self, phrase: String) {
        self.phrases.push(phrase);
    }

    /// Add the changed notes of the clip `clip` to the phrase of the notes.
    /// `shift` is what every one of them did, when they only changed.
    fn say_notes(&mut self, count: super::diff::Count, shift: Option<NoteShift>, clip: &str) {
        let said = match self.notes.take() {
            None => NotesSaid {
                at: self.phrases.len(),
                added: count.added,
                changed: count.changed,
                removed: count.removed,
                shift,
                clips: 1,
                clip: clip.to_owned(),
            },
            Some(said) => NotesSaid {
                added: said.added + count.added,
                changed: said.changed + count.changed,
                removed: said.removed + count.removed,
                shift: said.shift.zip(shift).filter(|(a, b)| a.same(*b)).map(|(a, _)| a),
                clips: said.clips + 1,
                ..said
            },
        };
        self.vague = said.added == 0 && said.removed == 0 && said.shift.is_none();
        if said.at == self.phrases.len() {
            self.say(said.words());
        } else {
            self.phrases[said.at] = said.words();
        }
        self.notes = Some(said);
    }

    /// The fields of the project itself.
    fn project(&mut self, a: &Project, b: &Project) {
        if a.name != b.name {
            self.say(format!("renamed the project to {}", b.name));
        }
        if differs(a.tempo, b.tempo) {
            self.say(format!("the tempo is {} now (was {})", number(b.tempo), number(a.tempo)));
        } else if a.tempo_changes != b.tempo_changes || a.tempo_ramp != b.tempo_ramp {
            self.say("changed the tempo changes".into());
        }
        if (a.sig_num, a.sig_den) != (b.sig_num, b.sig_den) {
            self.say(format!("the meter is {}/{} now (was {}/{})", b.sig_num, b.sig_den, a.sig_num, a.sig_den));
        } else if a.sig_changes != b.sig_changes {
            self.say("changed the meter changes".into());
        }
        if a.key != b.key {
            self.say(format!("the key is {} now", b.key.as_deref().unwrap_or("none")));
        }
        if a.markings != b.markings {
            self.say("changed the marks".into());
        }
    }

    /// A part that both states have and that moved in the order of the
    /// parts: its row in the later order.
    fn part_order(&mut self, a: &Project, b: &Project) {
        let rows = |p: &Project| p.parts.iter().map(|part| part.id()).collect::<Vec<_>>();
        let (rows_a, rows_b) = (rows(a), rows(b));
        if rows_a == rows_b {
            return;
        }
        let row_of = |rows: &[Id]| rows.iter().enumerate().map(|(at, id)| (*id, at)).collect::<HashMap<Id, usize>>();
        let (row_a, row_b) = (row_of(&rows_a), row_of(&rows_b));
        let common = |rows: &[Id], other: &HashMap<Id, usize>| rows.iter().copied().filter(|id| other.contains_key(id)).collect::<Vec<_>>();
        let (kept_a, kept_b) = (common(&rows_a, &row_b), common(&rows_b, &row_a));
        if kept_a == kept_b {
            return;
        }
        let kept_row_a = row_of(&kept_a);
        let moved = kept_b.iter().enumerate().filter(|&(at, id)| kept_a.get(at) != Some(id)).max_by_key(|&(at, id)| {
            let was = kept_row_a.get(id).copied().unwrap_or(at);
            was.abs_diff(at)
        });
        if let Some((_, &id)) = moved
            && let (Some(&was), Some(&now)) = (row_a.get(&id), row_b.get(&id))
            && let Some(part) = b.parts.get(now)
        {
            let way = if now > was { "down" } else { "up" };
            self.say(format!("{} moved {way} to row {} of {}", part_name(part), now + 1, rows_b.len()));
        }
    }

    /// The fields of a part that both states have, then its devices, lanes
    /// and clips that stayed on it.
    fn part(&mut self, was: &Part, part: &Part) {
        let name = part_name(part);
        for field in part.changed_fields(was) {
            match field {
                "name" => self.say(format!("renamed {} to {name}", part_name(was))),
                "volume" => self.say(format!("{name} volume {} (was {})", decibels(part.volume()), decibels(was.volume()))),
                "pan" => self.say(format!("{name} pan {} (was {})", number(part.pan()), number(was.pan()))),
                "mute" => self.say(format!("{name} {}", if part.is_muted() { "muted" } else { "not muted" })),
                "solo" => self.say(format!("{name} {}", if part.solo() { "soloed" } else { "not soloed" })),
                "armed" => self.say(format!("{name} {}", if part.armed() { "armed" } else { "not armed" })),
                "devices" | "clips" | "lanes" | "cues" | "graph" | "height" | "meta" => {}
                other => self.say(format!("changed the {} of {name}", other.replace('_', " "))),
            }
        }
        self.devices(was, part);
        self.lanes(was, part);
        self.clips(was, part);
    }

    /// The devices of a part that came, went or changed on it.
    fn devices(&mut self, was: &Part, part: &Part) {
        let before = by_id(was.devices(), |device| device.id);
        let after = by_id(part.devices(), |device| device.id);
        let name = part_name(part);
        let mut bypassed: BTreeMap<bool, Vec<String>> = BTreeMap::new();
        for device in part.devices() {
            let Some(prev) = before.get(&device.id) else {
                if !in_project_before(was, device.id) {
                    self.say(format!("added {} to {name}", device_name(device)));
                }
                continue;
            };
            if Arc::ptr_eq(prev, device) {
                continue;
            }
            if prev.bypass != device.bypass {
                bypassed.entry(device.bypass).or_default().push(device_name(device));
            }
            let params: BTreeSet<&String> = device.params.keys().chain(prev.params.keys()).filter(|key| prev.params.get(*key) != device.params.get(*key)).collect();
            match params.len() {
                0 => {}
                1 => self.say(format!("changed {} of {} on {name}", params.iter().next().map_or("", |key| key.as_str()), device_name(device))),
                many => self.say(format!("changed {many} parameters of {} on {name}", device_name(device))),
            }
            if prev.loaded != device.loaded {
                self.say(format!("loaded a preset into {} on {name}", device_name(device)));
            }
        }
        for (bypass, names) in bypassed {
            let verb = if bypass { "bypassed" } else { "play again" };
            self.say(format!("{} on {name} {verb}", and_list(&names)));
        }
        for device in was.devices().iter().filter(|device| !after.contains_key(&device.id)) {
            let mut phrase = format!("removed {} from {name}", device_name(device));
            let lanes: Vec<&Arc<Lane>> = gone_lanes(was, part).into_iter().filter(|lane| lane_device(was, lane) == Some(device.id)).collect();
            match lanes.as_slice() {
                [] => {}
                [lane] => phrase.push_str(&format!(" and its lane {}", lane_words(lane))),
                many => phrase.push_str(&format!(" and its lanes {}", and_list(&many.iter().map(|lane| lane_words(lane)).collect::<Vec<_>>()))),
            }
            self.say(phrase);
        }
    }

    /// The lanes of a part that came, went or changed. A lane that went
    /// with a device is in the phrase of the device.
    fn lanes(&mut self, was: &Part, part: &Part) {
        let before = by_id(was.curve_lanes(), |lane| lane.id);
        let after = by_id(part.curve_lanes(), |lane| lane.id);
        let name = part_name(part);
        for lane in part.curve_lanes() {
            match before.get(&lane.id) {
                None => self.say(format!("added the lane \"{}\" to {name}", lane.name)),
                Some(prev) if !Arc::ptr_eq(prev, lane) && (prev.points != lane.points || prev.shapes != lane.shapes) => {
                    self.say(format!("changed the points of the lane \"{}\" on {name}", lane.name));
                }
                Some(prev) if !Arc::ptr_eq(prev, lane) && prev.enabled != lane.enabled => {
                    self.say(format!("the lane \"{}\" on {name} is {}", lane.name, if lane.enabled { "on" } else { "off" }));
                }
                Some(_) => {}
            }
        }
        let went_with_device = |lane: &Lane| lane_device(was, lane).is_some_and(|device| !part.devices().iter().any(|now| now.id == device));
        for lane in was.curve_lanes().filter(|lane| !after.contains_key(&lane.id) && !went_with_device(lane)) {
            self.say(format!("removed the lane {} from {name}", lane_words(lane)));
        }
    }

    /// The clips of a part that came, went or changed on it.
    fn clips(&mut self, was: &Part, part: &Part) {
        let before = by_id(&was.clips, |clip| clip.id);
        let after = by_id(&part.clips, |clip| clip.id);
        let name = part_name(part);
        for clip in &part.clips {
            let Some(prev) = before.get(&clip.id) else {
                if !in_project_before(was, clip.id) {
                    self.say(format!("added the clip {} to {name}", clip_name(clip)));
                }
                continue;
            };
            if Arc::ptr_eq(prev, clip) {
                continue;
            }
            self.clip(prev, clip);
        }
        for clip in was.clips.iter().filter(|clip| !after.contains_key(&clip.id)) {
            if !part_holds_elsewhere(part, clip.id) {
                self.say(format!("removed the clip {}{}", clip_name(clip), note_count(clip)));
            }
        }
    }

    /// A clip that both states have on the same part.
    fn clip(&mut self, prev: &Clip, clip: &Clip) {
        let name = clip_name(clip);
        if prev.name != clip.name {
            self.say(format!("renamed the clip {} to {name}", clip_name(prev)));
        }
        if differs(prev.start, clip.start) {
            self.say(format!("moved the clip {name} to beat {}", number(clip.start)));
        }
        if differs(prev.length, clip.length) {
            let way = if clip.length > prev.length { "longer" } else { "shorter" };
            self.say(format!("made the clip {name} {way}: {} beats", number(clip.length)));
        }
        if prev.muted != clip.muted {
            self.say(format!("the clip {name} is {}", if clip.muted { "muted" } else { "not muted" }));
        }
        if let (ClipContent::Midi { notes: was, controls: moves_were }, ClipContent::Midi { notes: now, controls: moves }) = (&prev.content, &clip.content) {
            let count = super::diff::note_changes(was, now);
            if count.added + count.removed + count.changed > 0 {
                let shift = (count.added + count.removed == 0).then(|| NoteShift::shared(was, now, count.changed)).flatten();
                self.say_notes(count, shift, &name);
            } else if moves_were != moves {
                self.say(format!("changed the controller points of {name}"));
            }
        }
    }

    /// The devices and clips that left one part for another.
    fn moved_members(&mut self, before: &HashMap<Id, &Arc<Part>>, after: &HashMap<Id, &Arc<Part>>) {
        let homes = |parts: &HashMap<Id, &Arc<Part>>| {
            let mut home: HashMap<Id, Id> = HashMap::new();
            for part in parts.values() {
                home.extend(part.devices().iter().map(|device| (device.id, part.id())));
                home.extend(part.clips.iter().map(|clip| (clip.id, part.id())));
            }
            home
        };
        let (was, now) = (homes(before), homes(after));
        let mut moved: Vec<(Id, Id)> = now.iter().filter(|(id, part)| was.get(id).is_some_and(|old| old != *part)).map(|(id, part)| (*id, *part)).collect();
        moved.sort_unstable();
        for (id, to) in moved {
            let Some(part) = after.get(&to) else { continue };
            let thing = part
                .devices()
                .iter()
                .find(|device| device.id == id)
                .map(|device| device_name(device))
                .or_else(|| part.clips.iter().find(|clip| clip.id == id).map(|clip| format!("the clip {}", clip_name(clip))));
            if let Some(thing) = thing {
                self.say(format!("moved {thing} to {}", part_name(part)));
            }
        }
    }
}

/// The one value that each changed note of a clip changed by the same
/// amount: a move of the notes by a key or a command.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NoteShift {
    /// Semitones.
    Pitch(i32),
    /// Beats.
    Start(f64),
    /// Beats.
    Length(f64),
    Velocity(i32),
}

impl NoteShift {
    /// The shift that every one of the `changed` notes that differ from
    /// `was` to `now` shares, paired by their id. `None` when a note
    /// changed two values or another amount, or has no id.
    fn shared(was: &Notes, now: &Notes, changed: usize) -> Option<Self> {
        let before: HashMap<u64, &Note> = was.iter().filter(|note| note.id != 0).map(|note| (note.id, note)).collect();
        let mut pairs = now.iter().filter_map(|note| before.get(&note.id).filter(|old| **old != note).map(|old| (*old, note)));
        let mut seen = 1;
        let first = pairs.next().and_then(|(old, note)| Self::of(old, note))?;
        for (old, note) in pairs {
            seen += 1;
            if !Self::of(old, note).is_some_and(|shift| shift.same(first)) {
                return None;
            }
        }
        (seen == changed).then_some(first)
    }

    /// The shift from `was` to `now`, when they differ in one value only.
    fn of(was: &Note, now: &Note) -> Option<Self> {
        if was.meta != now.meta || was.lyric != now.lyric || was.attr != now.attr {
            return None;
        }
        let shifts = [
            (was.pitch != now.pitch).then(|| Self::Pitch(i32::from(now.pitch) - i32::from(was.pitch))),
            differs(was.start, now.start).then_some(Self::Start(now.start - was.start)),
            differs(was.length, now.length).then_some(Self::Length(now.length - was.length)),
            (was.velocity != now.velocity).then(|| Self::Velocity(i32::from(now.velocity.0) - i32::from(was.velocity.0))),
        ];
        let mut found = shifts.into_iter().flatten();
        match (found.next(), found.next()) {
            (Some(shift), None) => Some(shift),
            _ => None,
        }
    }

    /// The same value and amount, to a millionth of a beat.
    fn same(self, other: Self) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        match (self, other) {
            (Self::Pitch(a), Self::Pitch(b)) | (Self::Velocity(a), Self::Velocity(b)) => a == b,
            (Self::Start(a), Self::Start(b)) | (Self::Length(a), Self::Length(b)) => near(a, b),
            _ => false,
        }
    }

    /// The phrase of the shift of `notes` (`8 notes of riff`).
    fn words(self, notes: &str) -> String {
        let beats = |amount: f64| format!("{} beat{}", number(amount.abs()), if (amount.abs() - 1.0).abs() < 1e-9 { "" } else { "s" });
        match self {
            Self::Pitch(semitones) => {
                let way = if semitones > 0 { "up" } else { "down" };
                let unit = if semitones.abs() == 1 { "semitone" } else { "semitones" };
                format!("moved {notes} {way} {} {unit}", semitones.abs())
            }
            Self::Start(amount) => format!("moved {notes} {} by {}", if amount > 0.0 { "later" } else { "earlier" }, beats(amount)),
            Self::Length(amount) => format!("made {notes} {} by {}", if amount > 0.0 { "longer" } else { "shorter" }, beats(amount)),
            Self::Velocity(amount) => format!("velocity of {notes} {amount:+}"),
        }
    }
}

/// The curve lanes of `was` that `part` no longer has.
fn gone_lanes<'p>(was: &'p Part, part: &Part) -> Vec<&'p Arc<Lane>> {
    was.curve_lanes().filter(|lane| !part.curve_lanes().any(|now| now.id == lane.id)).collect()
}

/// The device whose parameter or state the lane moved on `part`.
fn lane_device(part: &Part, lane: &Lane) -> Option<Id> {
    match part.lane_target(lane.id)? {
        Target::Param { device, .. } | Target::State { device } => Some(device),
        _ => None,
    }
}

/// `A`, `A and B`, `A, B and C`.
fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn by_id<'a, T: 'a>(list: impl IntoIterator<Item = &'a Arc<T>>, id: impl Fn(&T) -> Id) -> HashMap<Id, &'a Arc<T>> {
    list.into_iter().map(|item| (id(item), item)).collect()
}

/// Whether a device or clip of `id` was on the part `was` before: a thing
/// that came from another part is a move, which [`StepWords::moved_members`]
/// names.
fn in_project_before(was: &Part, id: Id) -> bool {
    was.devices().iter().any(|device| device.id == id) || was.clips.iter().any(|clip| clip.id == id)
}

/// Whether the part holds the clip `id` now: a clip that moved in place.
fn part_holds_elsewhere(part: &Part, id: Id) -> bool {
    part.clips.iter().any(|clip| clip.id == id)
}

fn part_name(part: &Part) -> String {
    if part.nest.is_none() && part.role() == Some(crate::model::graph::Role::Master) {
        "Master".into()
    } else if part.name.is_empty() {
        format!("part {}", part.id())
    } else {
        part.name.clone()
    }
}

fn device_name(device: &DeviceInst) -> String {
    device.name.clone().unwrap_or_else(|| device.kind.clone())
}

fn clip_name(clip: &Clip) -> String {
    if clip.name.is_empty() { clip.id.to_string() } else { clip.name.clone() }
}

/// `"synth cutoff" (12 points)`.
fn lane_words(lane: &Lane) -> String {
    let count = lane.points.len();
    format!("\"{}\" ({count} point{})", lane.name, if count == 1 { "" } else { "s" })
}

/// ` (26 notes)` for a MIDI clip, else nothing.
fn note_count(clip: &Clip) -> String {
    match &clip.content {
        ClipContent::Midi { notes, .. } => {
            let count = notes.len();
            format!(" ({count} note{})", if count == 1 { "" } else { "s" })
        }
        _ => String::new(),
    }
}

/// A number as a message gives it: no decimals for a whole number, else two.
fn number(value: f64) -> String {
    if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.2}").trim_end_matches('0').to_owned() }
}

fn decibels(value: f64) -> String {
    format!("{value:.1} dB")
}

/// True when `a` and `b` are not the same value to the bit: the words
/// tell each change, also the smallest.
fn differs(a: f64, b: f64) -> bool {
    a.to_bits() != b.to_bits()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LaneBase;

    fn device(id: Id, kind: &str) -> Arc<DeviceInst> {
        Arc::new(DeviceInst {
            id,
            kind: kind.into(),
            bypass: false,
            params: Default::default(),
            state: None,
            meta: Default::default(),
            loaded: 0,
            name: None,
            offline: false,
            sidechain: None,
            sidechain_pre: false,
            outputs: Default::default(),
            param_ids: Default::default(),
            files: Default::default(),
        })
    }

    /// Parts named after `names`, in that order, with ids from 1.
    fn project(names: &[&str]) -> Project {
        let mut project = Project::default();
        for (at, name) in (1..).zip(names) {
            let mut part = Part::new(at);
            part.name = (*name).into();
            project.parts.push(Arc::new(part));
        }
        project
    }

    /// The project of `names`, with a synth and a limiter on the first part
    /// and a lane of 12 points on the cutoff of the synth, then the same
    /// project changed by `edit`.
    fn step(names: &[&str], edit: impl FnOnce(&mut Project)) -> StepWords {
        let (before, after) = states(names, edit);
        StepWords::of(&before, &after)
    }

    /// The two states of [`step`].
    fn states(names: &[&str], edit: impl FnOnce(&mut Project)) -> (Project, Project) {
        let mut before = project(names);
        let part = Arc::make_mut(&mut before.parts[0]);
        part.devices_mut().expect("a part has devices").extend([device(10, "synth"), device(12, "limiter")]);
        let lane = Lane { name: "synth cutoff".into(), points: (0..12).map(|beat| (f64::from(beat), 0.5)).collect(), ..Lane::new(11, LaneBase::Curve) };
        part.add_lane(lane, &Target::Param { device: 10, param: "cutoff".into() });
        let mut after = before.clone();
        edit(&mut after);
        (before, after)
    }

    #[test]
    fn the_same_change_of_notes_in_more_clips_is_one_phrase_with_its_total() {
        type Edit = fn(&mut Note);
        let rows: [(&str, Edit, &str); 4] = [
            ("a move", |note| note.pitch += 12, "moved 6 notes up 12 semitones in 3 clips"),
            ("no one amount", |note| note.pitch += 1 + u8::from(note.start > 0.0), "changed 6 notes in 3 clips"),
            ("new notes for old", |note| note.id += 100, "added 6 notes and removed 6 in 3 clips"),
            (
                "another kind in each clip",
                |note| match note.id {
                    2 => note.id += 100,
                    4 => note.pitch += 1,
                    _ => {}
                },
                "added 1 note, changed 1 and removed 1 in 2 clips",
            ),
        ];
        for (what, edit, want) in rows {
            let clips = |edit: Edit| {
                let mut before = project(&["Bass"]);
                Arc::make_mut(&mut before.parts[0]).clips.extend((1..=3).map(|id| {
                    let mut notes = vec![note(2 * id, 0.0), note(2 * id + 1, 1.0)];
                    notes.iter_mut().for_each(edit);
                    Arc::new(Clip::new(20 + id as Id, ClipContent::Midi { notes: notes.into(), controls: Vec::new() }))
                }));
                before
            };
            let words = StepWords::of(&clips(|_| {}), &clips(edit)).text();
            assert_eq!(words.as_deref(), Some(want), "{what}");
        }
    }

    #[test]
    fn the_losses_of_a_step_are_the_lanes_and_clips_that_went_with_their_part_or_device() {
        type Edit = fn(&mut Project);
        let lane = "the lane \"synth cutoff\" (12 points)";
        let rows: [(&str, Edit, &[&str]); 3] = [
            ("a renamed part", |p| Arc::make_mut(&mut p.parts[0]).name = "Low".into(), &[]),
            (
                "a removed device with a lane",
                |p| {
                    let part = Arc::make_mut(&mut p.parts[0]);
                    part.devices_mut().expect("devices").retain(|device| device.id != 10);
                    part.drop_lanes_of(10);
                },
                &[lane],
            ),
            ("a removed part", |p| drop(p.parts.remove(0)), &[lane]),
        ];
        for (what, edit, want) in rows {
            let (before, after) = states(&["Bass", "Drums"], edit);
            assert_eq!(StepWords::losses(&before, &after), want, "{what}");
        }
    }

    #[test]
    fn the_words_of_a_step_name_what_came_went_and_changed() {
        type Edit = fn(&mut Project);
        let rows: [(&str, Edit, &str); 5] = [
            ("nothing", |_| {}, ""),
            (
                "a removed device with a lane",
                |p| {
                    let part = Arc::make_mut(&mut p.parts[0]);
                    part.devices_mut().expect("devices").retain(|device| device.id != 10);
                    part.drop_lanes_of(10);
                },
                "removed synth from Bass and its lane \"synth cutoff\" (12 points)",
            ),
            ("a part moved down", |p| p.parts.swap(0, 2), "Bass moved down to row 3 of 3"),
            (
                "two devices bypassed",
                |p| {
                    let part = Arc::make_mut(&mut p.parts[0]);
                    for device in part.devices_mut().expect("devices").iter_mut() {
                        Arc::make_mut(device).bypass = true;
                    }
                },
                "synth and limiter on Bass bypassed",
            ),
            (
                "four changes",
                |p| {
                    p.tempo = 90.0;
                    p.parts.retain(|part| part.name != "Keys");
                    let bass = Arc::make_mut(&mut p.parts[0]);
                    bass.name = "Low".into();
                    bass.set_volume(-6.0);
                },
                "the tempo is 90 now (was 120), renamed Bass to Low, Low volume -6.0 dB (was 0.0 dB), and 1 more change",
            ),
        ];
        for (what, edit, want) in rows {
            let words = step(&["Bass", "Drums", "Keys"], edit);
            assert_eq!(words.text().unwrap_or_default(), want, "{what}");
        }
    }

    /// A note of the id `id`, a C4 a beat long at `start`, velocity 100.
    fn note(id: u64, start: f64) -> Note {
        Note { start, length: 1.0, pitch: 60, velocity: crate::model::Velocity(100), meta: Default::default(), lyric: None, id, attr: None }
    }

    #[test]
    fn notes_that_change_one_value_by_one_amount_are_named_by_that_amount() {
        type Edit = fn(usize, &mut Note);
        let rows: [(&str, Edit, Option<&str>); 7] = [
            ("up an octave", |_, n| n.pitch += 12, Some("moved 3 notes of riff up 12 semitones")),
            ("down a semitone", |_, n| n.pitch -= 1, Some("moved 3 notes of riff down 1 semitone")),
            ("a beat later", |_, n| n.start += 1.0, Some("moved 3 notes of riff later by 1 beat")),
            ("half a beat shorter", |_, n| n.length -= 0.5, Some("made 3 notes of riff shorter by 0.5 beats")),
            ("softer", |_, n| n.velocity.0 -= 10, Some("velocity of 3 notes of riff -10")),
            ("each by its own amount", |at, n| n.pitch += u8::try_from(at).unwrap_or(0) + 1, None),
            ("two values of one note", |at, n| if at == 0 { n.pitch += 1; n.start += 1.0 } else { n.pitch += 1 }, None),
        ];
        let was: Notes = (1..=3).map(|id| note(id, f64::from(u32::try_from(id).unwrap_or(0)))).collect();
        for (what, edit, want) in rows {
            let now: Notes = was.iter().cloned().enumerate().map(|(at, mut n)| { edit(at, &mut n); n }).collect();
            let words = NoteShift::shared(&was, &now, 3).map(|shift| shift.words("3 notes of riff"));
            assert_eq!(words.as_deref(), want, "{what}");
        }
    }
}
