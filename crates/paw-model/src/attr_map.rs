//! How a part's attribute map plays (`model/attr_map.rs` gives the map).
//!
//! [`downgrade`] puts the events in a part's sorted events, each change
//! just before the note it is for, on the note's beat (the order a
//! keyswitched sampler needs), and lists the changes as switches the engine
//! sends again when playback starts after them.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use paw_types::played::{self, MidiEv, Switch, Switches};
use paw_types::{Attr, Ctl, EventKind, TempoMap};

use crate::model::attr_map::{Art, AttrMap, SendWhen};

/// How long a keyswitch that is struck is held, in beats.
const STRIKE: f64 = 1.0 / 64.0;

/// How far a note may be moved by a delay, in milliseconds, each way.
const MOST_DELAY: f64 = 2000.0;

/// One event an articulation sends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    /// A keyswitch struck and let go.
    Strike { key: u8, vel: f32 },
    /// A keyswitch held while the articulation lasts.
    Hold { key: u8, vel: f32 },
    /// A controller, a program change or the pitch wheel, on channel 0.
    Event(EventKind),
}

/// One articulation as it is played.
#[derive(Clone, Debug, Default, PartialEq)]
struct Compiled {
    outs: Vec<Out>,
    /// The channel the note goes out on, from 0.
    channel: Option<u8>,
    /// Whether the note keeps its attribute.
    attr: bool,
    /// Milliseconds the note is moved, and its articulation's events with it.
    delay: f64,
}

/// A map made ready to play.
pub struct Plan {
    every: bool,
    chase: Vec<u8>,
    arts: Vec<Compiled>,
    default: Option<usize>,
    by_code: HashMap<String, usize>,
    by_type: HashMap<u8, usize>,
    /// The delay of a note with no articulation found.
    delay: f64,
}

/// The map ready to play, or what is wrong with it.
impl TryFrom<&AttrMap> for Plan {
    type Error = anyhow::Error;

    fn try_from(map: &AttrMap) -> Result<Self> {
        let check = |delay: Option<f64>, what: &str| -> Result<f64> {
            match delay {
                Some(d) if !d.is_finite() || d.abs() > MOST_DELAY => bail!(
                    "{what}: a delay is milliseconds from -{MOST_DELAY} to {MOST_DELAY}, not {d}"
                ),
                d => Ok(d.unwrap_or(0.0)),
            }
        };
        let delay = check(map.delay, "`delay`")?;
        let mut arts = Vec::new();
        let mut compile = |art: &Art, what: &str| -> Result<usize> {
            let mut c = compile(art.out(), map.attribute).with_context(|| format!("in {what}"))?;
            c.delay = match art.delay() {
                Some(_) => check(art.delay(), what)?,
                None => delay,
            };
            arts.push(c);
            Ok(arts.len() - 1)
        };
        // The default is an entry of its own, or names one by its code.
        let named = match &map.default {
            Some(Art::Line(line)) => normal_code(line),
            _ => None,
        };
        let default = match &map.default {
            Some(art) if named.is_none() => Some(compile(art, "`default`")?),
            _ => None,
        };
        let mut by_code = HashMap::new();
        for (code, art) in &map.arts {
            let key = normal_code(code).with_context(|| {
                format!("`{code}` is not an articulation's code like \"11.A\" or \"10.23\"")
            })?;
            by_code.insert(key, compile(art, &format!("`arts[\"{code}\"]`"))?);
        }
        let mut by_type = HashMap::new();
        for (kind, art) in &map.by_type {
            by_type.insert(kind.0, compile(art, &format!("`by_type[{}]`", kind.0))?);
        }
        for cc in &map.chase {
            if *cc > 127 {
                bail!("controllers to chase go up to 127, not {cc}");
            }
        }
        let mut plan = Plan {
            every: map.send == SendWhen::Every,
            chase: map.chase.clone(),
            arts,
            default,
            by_code,
            by_type,
            delay,
        };
        if let Some(code) = named {
            plan.default = plan.find(code_attr(&code));
        }
        Ok(plan)
    }
}

/// The attribute of a code as the map keeps it.
fn code_attr(code: &str) -> Attr {
    let hex = |s: &str| u16::from_str_radix(s, 16).unwrap_or(0);
    let (c, sv) = code.split_once('.').unwrap_or((code, "0"));
    let (s, v) = sv.split_at(1);
    Attr {
        kind: hex(c) as u8,
        data: hex(s) << 12 | if v.is_empty() { 0 } else { hex(v) << 8 },
    }
}

/// A code as the map keeps it, in capitals: "11.A", "10.23" with a
/// variation ("10.2.3" is read as that too).
fn normal_code(code: &str) -> Option<String> {
    let parts: Vec<&str> = code.trim().split('.').collect();
    let hex = |s: &str| u8::from_str_radix(s, 16).ok().filter(|_| s.len() == 1);
    let (c, s, v) = match parts.as_slice() {
        [c, s] if s.len() == 1 => (*c, *s, None),
        [c, sv] if sv.len() == 2 => (*c, &sv[..1], Some(&sv[1..])),
        [c, s, v] => (*c, *s, Some(*v)),
        _ => return None,
    };
    let c = u8::from_str_radix(c, 16).ok().filter(|_| c.len() == 2)?;
    let (s, v) = (hex(s)?, v.map(hex));
    if !(0x10..=0x1f).contains(&c) {
        return None;
    }
    Some(match v {
        None | Some(Some(0)) => format!("{c:X}.{s:X}"),
        Some(Some(v)) => format!("{c:X}.{s:X}{v:X}"),
        Some(None) => return None,
    })
}

/// A pitch by name ("D1", "C#-1", "Eb4", with C4 as 60) or number.
fn pitch(text: &str) -> Option<u8> {
    if let Ok(n) = text.parse::<u8>() {
        return (n < 128).then_some(n);
    }
    let mut chars = text.chars();
    let base = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let accidentals = rest.len() - rest.trim_start_matches(['#', 'b']).len();
    let shift: i32 = rest[..accidentals]
        .chars()
        .map(|c| if c == '#' { 1 } else { -1 })
        .sum();
    let octave: i32 = rest[accidentals..].parse().ok()?;
    u8::try_from((octave + 1) * 12 + base + shift)
        .ok()
        .filter(|p| *p < 128)
}

/// The events of one `out` line.
fn compile(line: &str, keep_attr: bool) -> Result<Compiled> {
    let mut art = Compiled {
        attr: keep_attr,
        ..Default::default()
    };
    for word in line.split_whitespace() {
        let (what, value) = word.split_once('=').unwrap_or((word, ""));
        let number = |v: &str| -> Result<f64> {
            v.parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .with_context(|| format!("`{word}` needs a number"))
        };
        let seven = |v: &str| -> Result<u8> {
            let n = number(v)?;
            if !(0.0..=127.0).contains(&n) || n.fract() != 0.0 {
                bail!("`{word}`: a value from 0 to 127");
            }
            Ok(n as u8)
        };
        match what {
            "ks" | "hold" => {
                let (key, vel) = value.split_once(':').unwrap_or((value, "127"));
                let key = pitch(key).with_context(|| format!("`{word}`: no such key"))?;
                let vel = crate::model::Velocity(seven(vel)?.max(1)).unit();
                art.outs.push(if what == "ks" {
                    Out::Strike { key, vel }
                } else {
                    Out::Hold { key, vel }
                });
            }
            "pc" => {
                let (program, bank) = match value.split_once('/') {
                    Some((p, b)) => {
                        let bank = number(b)?;
                        if !(0.0..=16383.0).contains(&bank) || bank.fract() != 0.0 {
                            bail!("`{word}`: a bank from 0 to 16383");
                        }
                        (seven(p)?, Some(bank as u16))
                    }
                    None => (seven(value)?, None),
                };
                art.outs.push(Out::Event(EventKind::Program {
                    program,
                    bank,
                    ch: 0,
                }));
            }
            "bend" => {
                let value = number(value)?;
                if !(-1.0..=1.0).contains(&value) {
                    bail!("`{word}`: a bend from -1 to 1");
                }
                art.outs.push(Out::Event(EventKind::Control {
                    ctl: Ctl::Bend,
                    value,
                    ch: 0,
                }));
            }
            "ch" => {
                let ch = seven(value)?;
                if !(1..=16).contains(&ch) {
                    bail!("`{word}`: a channel from 1 to 16");
                }
                art.channel = Some(ch - 1);
            }
            "attr" if value.is_empty() => art.attr = true,
            _ if what.starts_with("cc") => {
                let cc =
                    seven(&what[2..]).with_context(|| format!("`{word}`: no such controller"))?;
                art.outs.push(Out::Event(EventKind::Control {
                    ctl: Ctl::Cc(cc),
                    value: seven(value)? as f64 / 127.0,
                    ch: 0,
                }));
            }
            _ => bail!(
                "`{word}` is not an event an articulation sends (ks=, hold=, ccN=, pc=, bend=, ch=, attr)"
            ),
        }
    }
    Ok(art)
}

impl Plan {
    /// The articulation a note plays, by its attribute.
    fn find(&self, attr: Attr) -> Option<usize> {
        if attr.is_none() {
            return self.default;
        }
        let code = |s: u16| format!("{:X}.{:X}", attr.kind, s);
        let (subclass, variation) = (attr.data >> 12, (attr.data >> 8) & 15);
        let found = if (0x10..=0x1f).contains(&attr.kind) {
            let exact = (variation > 0)
                .then(|| {
                    self.by_code
                        .get(&format!("{}{variation:X}", code(subclass)))
                })
                .flatten();
            exact
                .or_else(|| self.by_code.get(&code(subclass)))
                .or_else(|| self.by_type.get(&attr.kind))
                .or_else(|| self.by_code.get(&code(0)))
                .or_else(|| self.by_code.get("10.0"))
        } else {
            self.by_type.get(&attr.kind)
        };
        found.copied().or(self.default)
    }

    /// The milliseconds a note with `attr` is moved by: below 0, earlier.
    pub(crate) fn delay_of(&self, attr: Attr) -> f64 {
        self.find(attr).map_or(self.delay, |i| self.arts[i].delay)
    }

    /// What to send ahead of a note played live with `attr`: the events,
    /// and the channel the note goes out on.
    pub fn live(&self, attr: Attr) -> (Vec<EventKind>, Option<u8>, bool) {
        let Some(art) = self.find(attr).map(|i| &self.arts[i]) else {
            return (Vec::new(), None, true);
        };
        let ch = art.channel.unwrap_or(0);
        let mut events = Vec::new();
        for out in &art.outs {
            match *out {
                Out::Strike { key, vel } | Out::Hold { key, vel } => {
                    events.push(EventKind::NoteOn {
                        key,
                        vel,
                        ch,
                        attr: Attr::NONE,
                    });
                    events.push(EventKind::NoteOff { key, ch });
                }
                Out::Event(kind) => events.push(kind.on_channel(Some(ch))),
            }
        }
        (events, art.channel, art.attr)
    }

    /// The channels other than the first that notes are sent to.
    pub fn channels(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.arts.iter().filter_map(|a| a.channel).collect();
        out.sort();
        out.dedup();
        out.retain(|ch| *ch != 0);
        out
    }
}

/// `beat` moved by `delay` milliseconds at the tempo of `tempo`.
fn moved(tempo: &TempoMap, beat: f64, delay: f64) -> f64 {
    if delay == 0.0 {
        beat
    } else {
        tempo.beat(tempo.seconds(beat) + delay / 1000.0)
    }
}

/// A note that [`sent`] takes and gives back, in beats of the song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SentNote {
    pub start: f64,
    pub end: f64,
    pub key: u8,
    pub vel: f32,
    /// The channel from 0: 0 is the channel of the part.
    pub ch: u8,
    pub attr: Attr,
}

impl Plan {
    /// `note` as the map sends it: moved by the delay of its
    /// articulation, on the channel of its articulation.
    fn route(&self, note: &SentNote, tempo: &TempoMap) -> SentNote {
        let found = self.find(note.attr).map(|i| &self.arts[i]);
        let delay = found.map_or(self.delay, |a| a.delay);
        SentNote {
            start: moved(tempo, note.start, delay),
            end: moved(tempo, note.end, delay),
            ch: found.and_then(|a| a.channel).unwrap_or(note.ch),
            ..*note
        }
    }
}

/// What an instrument gets from `notes` and the moves of controllers
/// `controls` through `plan`, as [`downgrade`] sends them: each note as it
/// is sent, in the order of `notes`, and the events of the map among them
/// (keyswitches struck and held, controllers, programs, and the
/// controllers that the map chases after a keyswitch), sorted, without
/// the notes and without `controls`. A file that holds all of them plays
/// the articulations on an instrument with no attributes.
pub fn sent(notes: &[SentNote], controls: &[MidiEv], plan: &Plan, tempo: &TempoMap) -> (Vec<SentNote>, Vec<MidiEv>) {
    let mut midi: Vec<MidiEv> = notes
        .iter()
        .flat_map(|n| {
            let on = EventKind::NoteOn { key: n.key, vel: n.vel, ch: 0, attr: n.attr };
            let off = EventKind::NoteOff { key: n.key, ch: 0 };
            [MidiEv { beat: n.start, kind: on }, MidiEv { beat: n.end, kind: off }]
        })
        .chain(controls.iter().copied())
        .collect();
    played::sort(&mut midi);
    downgrade(&mut midi, &mut Switches::default(), plan, tempo);
    let routed: Vec<SentNote> = notes.iter().map(|n| plan.route(n, tempo)).collect();
    let mut take = |matches: &dyn Fn(&MidiEv) -> bool| {
        if let Some(at) = midi.iter().position(matches) {
            midi.remove(at);
        }
    };
    for given in controls {
        take(&|e| e.beat.to_bits() == given.beat.to_bits() && e.kind == given.kind);
    }
    for n in &routed {
        let at = |e: &MidiEv, beat: f64| e.beat.to_bits() == beat.to_bits();
        take(&|e| at(e, n.start) && matches!(e.kind, EventKind::NoteOn { key, vel, .. } if key == n.key && vel.to_bits() == n.vel.to_bits()));
        take(&|e| at(e, n.end) && matches!(e.kind, EventKind::NoteOff { key, .. } if key == n.key));
    }
    (routed, midi)
}

/// Put what a part's map sends into its sorted events `midi`: before each
/// note whose articulation is not the one before it (or every note), the
/// articulation's events on the note's beat, ahead of it; the note on its
/// articulation's channel; the attribute kept or dropped. Every change is
/// listed in `switches` for chasing. A note whose articulation has a
/// delay is moved by it, its events with it and its end too, by `tempo`;
/// one moved before where playback starts is started there as a held note
/// is, as early as it can be.
#[expect(clippy::too_many_lines, reason = "a sequence of steps in one place; the split into named steps is open work")]
pub fn downgrade(midi: &mut Vec<MidiEv>, switches: &mut Switches, plan: &Plan, tempo: &TempoMap) {
    let given = std::mem::take(midi);
    let mut out = Vec::with_capacity(given.len() + given.len() / 2);
    // The articulation in force, and the keyswitches it holds down.
    let mut current: Option<usize> = None;
    let mut held: Vec<(u8, u8)> = Vec::new();
    // Where each key's sounding notes were sent and how far they were
    // moved, oldest first, when not 0 and not at all.
    let mut routed: HashMap<u8, Vec<(u8, f64)>> = HashMap::new();
    let moved = |beat: f64, delay: f64| moved(tempo, beat, delay);
    let mut controllers = [f64::NAN; 128];
    let mut last_beat = 0.0f64;
    for ev in given {
        let beat = ev.beat;
        last_beat = last_beat.max(beat);
        let push = |out: &mut Vec<MidiEv>, kind| out.push(MidiEv { beat, kind });
        match ev.kind {
            EventKind::NoteOn { key, vel, ch, attr } => {
                let found = plan.find(attr);
                let delay = found.map_or(plan.delay, |i| plan.arts[i].delay);
                let beat = moved(beat, delay);
                let push = |out: &mut Vec<MidiEv>, kind| out.push(MidiEv { beat, kind });
                if let Some(i) = found
                    && (plan.every || current != Some(i))
                {
                    let art = &plan.arts[i];
                    let ch = art.channel.unwrap_or(0);
                    for (key, ch) in held.drain(..) {
                        push(&mut out, EventKind::NoteOff { key, ch });
                    }
                    let first = switches.events.len();
                    for o in &art.outs {
                        let kind = match *o {
                            Out::Strike { key, vel } | Out::Hold { key, vel } => {
                                EventKind::NoteOn {
                                    key,
                                    vel,
                                    ch,
                                    attr: Attr::NONE,
                                }
                            }
                            Out::Event(kind) => kind.on_channel(Some(ch)),
                        };
                        push(&mut out, kind);
                        switches.events.push(kind);
                        match *o {
                            Out::Strike { key, .. } => out.push(MidiEv {
                                beat: beat + STRIKE,
                                kind: EventKind::NoteOff { key, ch },
                            }),
                            Out::Hold { key, .. } => held.push((key, ch)),
                            Out::Event(_) => {}
                        }
                    }
                    // Some instruments put their controllers back when told
                    // to change: they are told again where they are.
                    for &cc in &plan.chase {
                        let value = controllers[cc as usize & 127];
                        if !value.is_nan() {
                            let ctl = Ctl::Cc(cc);
                            push(&mut out, EventKind::Control { ctl, value, ch });
                        }
                    }
                    if current != Some(i) {
                        let events = first..switches.events.len();
                        switches.list.push(Switch { beat, events });
                    }
                    current = Some(i);
                }
                let art = found.map(|i| &plan.arts[i]);
                let ch = art.and_then(|a| a.channel).unwrap_or(ch);
                if ch != 0 || delay != 0.0 {
                    routed.entry(key).or_default().push((ch, delay));
                }
                let attr = if art.is_none_or(|a| a.attr) {
                    attr
                } else {
                    Attr::NONE
                };
                push(&mut out, EventKind::NoteOn { key, vel, ch, attr });
            }
            EventKind::NoteOff { key, ch: 0 } => {
                let (ch, delay) = match routed.get_mut(&key) {
                    Some(list) if !list.is_empty() => list.remove(0),
                    _ => (0, 0.0),
                };
                out.push(MidiEv {
                    beat: moved(beat, delay),
                    kind: EventKind::NoteOff { key, ch },
                });
            }
            EventKind::NoteControl {
                key,
                ctl,
                value,
                ch: 0,
            } => {
                let ch = routed.get(&key).and_then(|l| l.first()).map_or(0, |r| r.0);
                push(
                    &mut out,
                    EventKind::NoteControl {
                        key,
                        ctl,
                        value,
                        ch,
                    },
                );
            }
            kind => {
                if let EventKind::Control {
                    ctl: Ctl::Cc(cc),
                    value,
                    ..
                } = kind
                {
                    controllers[cc as usize & 127] = value;
                }
                push(&mut out, kind);
            }
        }
    }
    // What is held down is let go after the last note.
    for (key, ch) in held {
        out.push(MidiEv {
            beat: last_beat,
            kind: EventKind::NoteOff { key, ch },
        });
    }
    played::sort(&mut out);
    *midi = out;
    // Moved notes may have moved their switches past one another.
    switches.list.sort_by(|a, b| a.beat.total_cmp(&b.beat));
}

/// The map of a part from JSON data, as the tests write it: nothing for
/// null, an empty table or `false`.
#[cfg(test)]
fn parse(value: serde_json::Value) -> Result<Option<AttrMap>> {
    use serde_json::Value;
    match value {
        Value::Null | Value::Bool(false) => Ok(None),
        Value::Array(a) if a.is_empty() => Ok(None),
        Value::Object(o) if o.is_empty() => Ok(None),
        value => {
            let map: AttrMap = serde_json::from_value(value)
                .map_err(|err| anyhow::anyhow!("an attr_map cannot be that: {err}"))?;
            Plan::try_from(&map)?;
            Ok(Some(map))
        }
    }
}

#[cfg(test)]
mod props;
#[cfg(test)]
mod tests {
    use super::*;

    fn map(lua_like: serde_json::Value) -> Plan {
        Plan::try_from(&parse(lua_like).unwrap().unwrap()).unwrap()
    }

    #[test]
    fn a_map_keeps_the_attribute_unless_it_says_false_and_writes_only_false() {
        let read = |value| parse(value).unwrap().unwrap();
        let plain = read(serde_json::json!({ "chase": [1] }));
        assert!(plain.attribute);
        assert_eq!(serde_json::to_value(&plain).unwrap(), serde_json::json!({ "send": "change", "chase": [1] }));
        let off = read(serde_json::json!({ "chase": [1], "attribute": false }));
        assert_eq!(serde_json::to_value(&off).unwrap()["attribute"], false);
    }

    /// The events of a part and its switches, as the sync gives them.
    #[derive(Default)]
    struct Set {
        midi: Vec<MidiEv>,
        switches: Switches,
    }

    fn note(set: &mut Set, beat: f64, key: u8, attr: Attr) {
        let on = EventKind::NoteOn { key, vel: 0.8, ch: 0, attr };
        set.midi.push(MidiEv { beat, kind: on });
        set.midi.push(MidiEv { beat: beat + 0.5, kind: EventKind::NoteOff { key, ch: 0 } });
    }

    fn play(set: &mut Set, plan: &Plan, tempo: &TempoMap) {
        played::sort(&mut set.midi);
        downgrade(&mut set.midi, &mut set.switches, plan, tempo);
    }

    fn m2(kind: u8, subclass: u16) -> Attr {
        Attr {
            kind,
            data: subclass << 12,
        }
    }

    /// The events as short words, in order.
    fn words(set: &Set) -> Vec<String> {
        let beat = |b: f64| (b * 1e6).round() / 1e6;
        set.midi
            .iter()
            .map(|e| match e.kind {
                EventKind::NoteOn { key, ch, .. } => format!("{} on{key}/{ch}", beat(e.beat)),
                EventKind::NoteOff { key, ch } => format!("{} off{key}/{ch}", beat(e.beat)),
                EventKind::Control {
                    ctl: Ctl::Cc(n),
                    value,
                    ch,
                } => format!("{} cc{n}={}/{ch}", beat(e.beat), (value * 127.0).round()),
                EventKind::Program { program, ch, .. } => format!("{} pc{program}/{ch}", beat(e.beat)),
                other => format!("{} {other:?}", beat(e.beat)),
            })
            .collect()
    }

    #[test]
    fn names_of_keys_and_codes_are_read() {
        assert_eq!(pitch("C4"), Some(60));
        assert_eq!(pitch("D1"), Some(26));
        assert_eq!(pitch("C#1"), Some(25));
        assert_eq!(pitch("Eb-1"), Some(3));
        assert_eq!(pitch("G9"), Some(127));
        assert_eq!(pitch("A9"), None);
        assert_eq!(pitch("24"), Some(24));
        assert_eq!(normal_code("11.a").as_deref(), Some("11.A"));
        assert_eq!(normal_code("10.2.3").as_deref(), Some("10.23"));
        assert_eq!(normal_code("10.23").as_deref(), Some("10.23"));
        assert_eq!(normal_code("11.a0").as_deref(), Some("11.A"));
        assert_eq!(code_attr("11.A3"), Attr { kind: 0x11, data: 0xA300 });
        assert_eq!(normal_code("20.0"), None);
        assert!(
            compile(
                "ks=D1 cc32=40 pc=3/258 bend=0.5 ch=2 attr hold=E1:90",
                false
            )
            .is_ok()
        );
        assert!(compile("ks=H1", false).is_err());
        assert!(compile("cc1=200", false).is_err());
        assert!(compile("ch=17", false).is_err());
        assert!(compile("xyz", false).is_err());
    }

    #[test]
    fn a_keyswitch_goes_before_its_note_on_the_same_beat_and_only_on_a_change() {
        let plan = map(serde_json::json!({
            "default": "ks=C1",
            "arts": { "11.0": { "out": "ks=D1" }, "11.A": "ks=E1" },
        }));
        let mut set = Set::default();
        note(&mut set, 0.0, 60, Attr::NONE);
        note(&mut set, 1.0, 62, Attr::NONE);
        note(&mut set, 2.0, 64, m2(0x11, 0));
        note(&mut set, 3.0, 65, m2(0x11, 0));
        // Staccatissimo is not mapped: subclass 0 of its classification plays.
        note(&mut set, 4.0, 67, m2(0x11, 4));
        note(&mut set, 5.0, 69, m2(0x11, 0xA));
        play(&mut set, &plan, &TempoMap::constant(120.0, 4, 4));
        let on: Vec<String> = words(&set)
            .into_iter()
            .filter(|w| w.contains(" on"))
            .collect();
        assert_eq!(
            on,
            [
                "0 on24/0", "0 on60/0", "1 on62/0", "2 on26/0", "2 on64/0", "3 on65/0", "4 on67/0",
                "5 on28/0", "5 on69/0"
            ]
        );
        assert_eq!(
            set.switches.list.iter().map(|s| s.beat).collect::<Vec<_>>(),
            [0.0, 2.0, 5.0]
        );
        assert_eq!(set.switches.before(4.5).len(), 1);
        assert!(matches!(
            set.switches.before(4.5)[0],
            EventKind::NoteOn { key: 26, .. }
        ));
        assert!(set.switches.before(0.0).is_empty());
    }

    #[test]
    fn sent_before_every_note_held_routed_and_chased() {
        let plan = map(serde_json::json!({
            "send": "every",
            "chase": [1],
            "attribute": false,
            "arts": { "11.0": "hold=D1 cc32=40", "11.A": "ks=E1 ch=3 attr" },
        }));
        let mut set = Set::default();
        set.midi.push(MidiEv {
            beat: 0.0,
            kind: EventKind::Control {
                ctl: Ctl::Cc(1),
                value: 0.5,
                ch: 0,
            },
        });
        note(&mut set, 0.0, 60, m2(0x11, 0));
        note(&mut set, 1.0, 62, m2(0x11, 0));
        note(&mut set, 2.0, 64, m2(0x11, 0xA));
        play(&mut set, &plan, &TempoMap::constant(120.0, 4, 4));
        let w = words(&set);
        // Every note is told again; the held keyswitch is let go at the change.
        assert!(w.contains(&"1 on26/0".to_string()), "{w:?}");
        assert!(w.contains(&"2 off26/0".to_string()), "{w:?}");
        // The pizzicato and its keyswitch go out on channel 3, with the controller chased.
        assert!(w.contains(&"2 on28/2".to_string()), "{w:?}");
        assert!(w.contains(&"2 on64/2".to_string()), "{w:?}");
        assert!(w.contains(&"2.5 off64/2".to_string()), "{w:?}");
        assert!(w.contains(&"2 cc1=64/2".to_string()), "{w:?}");
        let attr_of = |key| {
            set.midi.iter().find_map(|e| match e.kind {
                EventKind::NoteOn { key: k, attr, .. } if k == key => Some(attr),
                _ => None,
            })
        };
        assert_eq!(attr_of(60), Some(Attr::NONE), "the map drops attributes");
        assert_eq!(
            attr_of(64),
            Some(m2(0x11, 0xA)),
            "but `attr` keeps this one's"
        );
        // The order on a beat: controllers, then the keyswitch, then the note.
        let at2: Vec<&String> = w.iter().filter(|x| x.starts_with("2 ")).collect();
        let pos = |s: &str| at2.iter().position(|x| x.as_str() == s).unwrap();
        assert!(pos("2 on28/2") < pos("2 on64/2"), "{at2:?}");
    }

    #[test]
    #[expect(clippy::float_cmp, reason = "debt: pay down")]
    fn a_delay_moves_a_note_its_end_and_its_keyswitch_by_seconds() {
        let plan = map(serde_json::json!({
            "default": "ks=C1",
            "arts": { "11.0": { "out": "ks=D1", "delay": -100 } },
        }));
        assert_eq!(plan.delay_of(m2(0x11, 0)), -100.0);
        assert_eq!(plan.delay_of(Attr::NONE), 0.0);
        let mut set = Set::default();
        note(&mut set, 0.0, 60, Attr::NONE);
        note(&mut set, 2.0, 62, m2(0x11, 0));
        // At 60 beats a minute a tenth of a second is a tenth of a beat.
        play(&mut set, &plan, &TempoMap::constant(60.0, 4, 4));
        let w = words(&set);
        let at = |s: &str| w.iter().any(|x| x == s);
        assert!(at("1.9 on26/0") && at("1.9 on62/0") && at("2.4 off62/0"), "{w:?}");
        assert!(at("0 on24/0") && at("0 on60/0") && at("0.5 off60/0"), "{w:?}");
        assert_eq!(
            set.switches
                .list
                .iter()
                .map(|s| (s.beat * 1e6).round() / 1e6)
                .collect::<Vec<_>>(),
            [0.0, 1.9]
        );
        let map = parse(serde_json::json!({ "arts": { "11.0": { "out": "ks=D1", "delay": -100 } } }))
            .unwrap()
            .unwrap();
        assert!(map.has_delay());
        assert!(parse(serde_json::json!({ "delay": 3000 })).is_err());
    }

    #[test]
    fn sent_gives_the_notes_as_routed_and_the_events_of_the_map_without_them() {
        let plan = map(serde_json::json!({
            "default": "ks=C#1",
            "chase": [1],
            "arts": { "17.C": "ks=F#1 cc65=0", "11.A": { "out": "ch=3", "delay": -500 } },
        }));
        let note = |start: f64, key: u8, attr: Attr| SentNote { start, end: start + 1.0, key, vel: 0.8, ch: 0, attr };
        let notes = [note(0.0, 40, Attr::NONE), note(2.0, 30, m2(0x17, 0xC)), note(4.0, 43, m2(0x11, 0xA))];
        let wheel = MidiEv { beat: 1.0, kind: EventKind::Control { ctl: Ctl::Cc(1), value: 0.5, ch: 0 } };
        let (routed, events) = sent(&notes, &[wheel], &plan, &TempoMap::constant(120.0, 4, 4));
        assert_eq!(
            routed.iter().map(|n| format!("{}-{} on{}/{}", n.start, n.end, n.key, n.ch)).collect::<Vec<_>>(),
            ["0-1 on40/0", "2-3 on30/0", "3-4 on43/2"],
            "each note on the beat and channel it is sent"
        );
        let set = Set { midi: events, switches: Switches::default() };
        assert_eq!(
            words(&set),
            ["0 on25/0", "0.015625 off25/0", "2 cc65=0/0", "2 cc1=64/0", "2 on30/0", "2.015625 off30/0", "3 cc1=64/2"],
            "the keyswitches, the controller and the wheel chased after each change, and not the wheel given \
             or the note on key 30 that slap strikes too"
        );
    }

    #[test]
    fn a_default_may_name_an_articulation_by_its_code() {
        let plan = map(serde_json::json!({
            "default": "10.0",
            "arts": { "10.0": "ks=C1", "11.A2": "ks=E1" },
        }));
        let mut set = Set::default();
        note(&mut set, 0.0, 60, Attr::NONE);
        note(&mut set, 1.0, 62, Attr { kind: 0x11, data: 0xA200 });
        play(&mut set, &plan, &TempoMap::constant(120.0, 4, 4));
        let w = words(&set);
        assert!(w.contains(&"0 on24/0".to_string()) && w.contains(&"1 on28/0".to_string()), "{w:?}");
    }

    #[test]
    fn a_map_keeps_what_it_was_given() {
        let value = serde_json::json!({
            "send": "change",
            "by_type": { "17": { "out": "pc=3", "name": "Shorts" } },
            "arts": { "10.0": "ks=C1" },
        });
        let map = parse(value).unwrap().unwrap();
        let back = serde_json::to_value(&map).unwrap();
        assert_eq!(back["by_type"]["17"]["name"], "Shorts");
        assert_eq!(parse(back).unwrap(), Some(map));
        assert!(parse(serde_json::json!({ "arts": { "11.0": "ks=Q" } })).is_err());
        assert_eq!(parse(serde_json::json!([])).unwrap(), None);
    }
}
