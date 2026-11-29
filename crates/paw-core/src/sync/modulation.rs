//! The macros, modulators and links of a chain as the engine plays them:
//! the sources that a link reads, the links in the units of their
//! parameters, and the parameters of each device that links move.
//!
//! Only a source that a link reads goes to the engine, so a modulator
//! that moves nothing costs nothing there.

use std::collections::HashMap;
use std::sync::Arc;

use paw_engine::plan::modulation::{LfoShape, MidiSource, ModLink, ModTarget, Modulation, Source};
use paw_engine::{DeviceSlot, ParamInfo};
use serde_json::{Map, Value};

use crate::model::chain::{self, BuiltinModulator, Modulator};
use crate::model::{DeviceInst, Id};

use super::devices::param_value;

/// The parameters that a device numbers, by its id.
pub(super) type Params<'a> = dyn Fn(Id) -> Option<Arc<Vec<ParamInfo>>> + 'a;

/// The modulation of one chain while its tree is built.
#[derive(Default)]
pub(super) struct Modulations {
    pub mods: Vec<Modulation>,
    pub links: Vec<ModLink>,
    /// The parameters that links move, for each device.
    pub targets: HashMap<DeviceSlot, Vec<ModTarget>>,
}

impl Modulations {
    /// Take the links of `split` whose source, device and parameter the
    /// engine has.
    pub(super) fn add(
        &mut self,
        split: &chain::Split,
        slots: &HashMap<Id, DeviceSlot>,
        devices: &HashMap<Id, &DeviceInst>,
        params: &Params,
    ) {
        for link in &split.links {
            let Some(source) = self.source(split, link.source) else { continue };
            let device = link.device.get();
            let (Some(&slot), Some(list)) = (slots.get(&device), params(device)) else { continue };
            let Some(at) = list.iter().position(|p| p.key == link.param.as_str()) else { continue };
            let Ok(index) = u32::try_from(at) else { continue };
            let info = &list[at];
            let span = f64::from(info.max - info.min);
            self.links.push(ModLink { source, device: slot, param: index, depth: narrow(link.depth * span) });
            let targets = self.targets.entry(slot).or_default();
            if !targets.iter().any(|t| t.param == index) {
                let set = devices.get(&device).and_then(|d| d.params.get(link.param.as_str())).copied();
                let base = param_value(info, set.unwrap_or(f64::from(info.default)));
                targets.push(ModTarget::new(index, narrow(base), info.min, info.max));
            }
        }
    }

    /// The index of the source `id` of `split` in the list for the engine,
    /// which takes it when it is not there yet. `None` for a modulator of a
    /// kind that the engine does not run: its links leave the base values.
    fn source(&mut self, split: &chain::Split, id: crate::model::ids::NodeId) -> Option<usize> {
        let tag = id.get();
        if let Some(at) = self.mods.iter().position(|m| m.tag == tag) {
            return Some(at);
        }
        let (source, hears) = if let Some(m) = split.macros.iter().find(|m| m.id == id) {
            (Source::Macro { value: narrow(m.value.clamp(0.0, 1.0)) }, None)
        } else {
            let m = split.modulators.iter().find(|m| m.id == id)?;
            let source = source_of(m)?;
            let hears = matches!(source, Source::Follower { .. }).then_some(split.id.get());
            (source, hears)
        };
        self.mods.push(Modulation { tag, source, hears });
        Some(self.mods.len() - 1)
    }
}

/// `v` at the width of the engine's values.
#[expect(clippy::cast_possible_truncation, reason = "the engine plays its values as f32")]
pub(crate) fn narrow(v: f64) -> f32 {
    v as f32
}

fn number(values: &Map<String, Value>, key: &str, default: f64) -> f64 {
    values.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(default)
}

fn word<'a>(values: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    values.get(key).and_then(Value::as_str)
}

/// The beats of a note length such as `1/4` (a quarter note, one beat),
/// `1/8.` (dotted) or `1/8t` (a triplet).
pub(crate) fn note_beats(text: &str) -> Option<f64> {
    let (text, scale) = match text.strip_suffix('.') {
        Some(rest) => (rest, 1.5),
        None => match text.strip_suffix('t') {
            Some(rest) => (rest, 2.0 / 3.0),
            None => (text, 1.0),
        },
    };
    let (num, den) = text.split_once('/').unwrap_or((text, "1"));
    let (num, den): (f64, f64) = (num.trim().parse().ok()?, den.trim().parse().ok()?);
    (num > 0.0 && den > 0.0).then(|| 4.0 * num / den * scale)
}

/// The shape of an LFO by its name.
pub(crate) fn lfo_shape(name: &str) -> Option<LfoShape> {
    Some(match name {
        "sine" => LfoShape::Sine,
        "triangle" => LfoShape::Triangle,
        "square" => LfoShape::Square,
        "saw" => LfoShape::Saw,
        _ => return None,
    })
}

/// What a MIDI source reads, by its name, and the controller of `cc`.
pub(crate) fn midi_source(name: &str, cc: u8) -> Option<MidiSource> {
    Some(match name {
        "velocity" => MidiSource::Velocity,
        "key" => MidiSource::Key,
        "cc" => MidiSource::Cc(cc.min(127)),
        "pressure" => MidiSource::Pressure,
        "bend" => MidiSource::Bend,
        _ => return None,
    })
}

/// The source of a modulator of a kind that the engine runs, from its
/// values. A value that is not there has its default; see the reference of
/// the devices view for each value.
pub(crate) fn source_of(m: &Modulator) -> Option<Source> {
    let v = &m.values;
    Some(match BuiltinModulator::of(&m.kind)? {
        BuiltinModulator::Lfo => Source::Lfo {
            rate: narrow(number(v, "rate", 1.0).max(0.0)),
            sync: word(v, "sync").and_then(note_beats),
            shape: word(v, "shape").and_then(lfo_shape).unwrap_or(LfoShape::Sine),
            phase: narrow((number(v, "phase", 0.0) / 100.0).rem_euclid(1.0)),
        },
        BuiltinModulator::Follower => Source::Follower {
            attack: narrow(number(v, "attack", 10.0).max(0.0) / 1000.0),
            release: narrow(number(v, "release", 200.0).max(0.0) / 1000.0),
        },
        BuiltinModulator::Midi => {
            let cc = v.get("cc").and_then(Value::as_u64).and_then(|c| u8::try_from(c).ok()).unwrap_or(1);
            Source::Midi(word(v, "source").and_then(|s| midi_source(s, cc)).unwrap_or(MidiSource::Velocity))
        }
        BuiltinModulator::Random => Source::Random {
            rate: narrow(number(v, "rate", 4.0).max(0.0)),
            smooth: narrow(number(v, "smooth", 0.0).clamp(0.0, 1.0)),
            seed: v.get("seed").and_then(Value::as_u64).unwrap_or(m.id.get()),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_length_gives_its_beats() {
        let cases = [("1/4", Some(1.0)), ("1/1", Some(4.0)), ("1/8.", Some(0.75)), ("1/4t", Some(2.0 / 3.0)), ("2", Some(8.0)), ("0/4", None), ("x", None)];
        for (text, beats) in cases {
            assert_eq!(note_beats(text), beats, "{text}");
        }
    }

    #[test]
    fn a_modulator_with_no_values_has_the_defaults_of_its_kind_and_one_of_another_kind_moves_nothing() {
        let m = |kind: &str| Modulator { id: 5.into(), kind: kind.parse().unwrap(), name: String::new(), values: Map::new() };
        assert_eq!(source_of(&m("lfo")), Some(Source::Lfo { rate: 1.0, sync: None, shape: LfoShape::Sine, phase: 0.0 }));
        assert_eq!(source_of(&m("follower")), Some(Source::Follower { attack: 0.01, release: 0.2 }));
        assert_eq!(source_of(&m("midi")), Some(Source::Midi(MidiSource::Velocity)));
        assert_eq!(source_of(&m("random")), Some(Source::Random { rate: 4.0, smooth: 0.0, seed: 5 }));
        assert_eq!(source_of(&m("drums.envelope")), None);
    }
}
