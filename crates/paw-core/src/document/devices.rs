//! Devices as the model holds them: their place in a chain, their routes
//! and their fields. What loads, asks or calls a plugin is the session's,
//! in `session/devices.rs`.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use paw_types::chain::MAX_PAIRS;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::Document;
use super::routing::LineError;
use super::values::{Given, NoTable, Patch, patch, whole};
use crate::model::chain::edit::KeyFrom;
use crate::model::ids::DeviceId;
use crate::model::owner::OwnerRef;
use crate::model::{Id, Lane, Part, Project, Target};

impl Document {
    pub(crate) fn device_remove(&mut self, id: Id) -> Result<()> {
        self.edit(|p| {
            let (part, index) = p
                .find_device(id)
                .with_context(|| format!("no device {id}"))?;
            let t = p.part_in(part)?;
            t.devices_mut()?.remove(index);
            t.drop_lanes_of(id);
            Ok(())
        })
    }

    /// Move a device to `index` in the chain of `part`.
    pub(crate) fn device_move(&mut self, id: Id, part: Id, index: usize) -> Result<()> {
        self.edit(|p| {
            let (from, at) = p
                .find_device(id)
                .with_context(|| format!("no device {id}"))?;
            if p.part(part).is_none() {
                bail!("no part {part}");
            }
            if let Some(source) = p.device(id).and_then(|d| d.sidechain)
                && from != part
                && let Some(refusal) = p.loop_refusal(source, part)
            {
                bail!("the device listens to its side-chain: {refusal}");
            }
            if let Some(source) = p.device(id).and_then(|d| d.sidechain)
                && from != part
            {
                p.check_route(source, part, crate::model::Route::SideChain)?;
            }
            if from != part {
                for (pair, to) in p.device(id).map(|d| d.outputs.clone()).unwrap_or_default() {
                    check_output(p, part, pair, to)?;
                }
            }
            let source = p.part_in(from)?;
            let device = source.devices_mut()?.remove(at);
            // In a chain, the device goes where the list puts it: after the
            // top node that holds the device before it (`Chain::fit`).
            if let Some(chain) = source.chain_in_place_mut() {
                std::sync::Arc::make_mut(chain).root.take(id.into());
            }
            // A device's lanes live on the part it is on, so they go with it.
            let lanes: Vec<(Lane, Target)> = if from == part {
                Vec::new()
            } else {
                source.targeted_lanes().filter(|(_, target)| target.device() == Some(id)).map(|(lane, target)| ((**lane).clone(), target)).collect()
            };
            source.drop_lanes_of(id);
            let t = p.part_in(part)?;
            let at = index.min(t.devices().len());
            t.devices_mut()?.insert(at, device);
            for (lane, target) in lanes {
                t.add_lane(lane, &target);
            }
            Ok(())
        })
    }
}

patch! {
    /// What `paw.api.device_set` changes in a device: each field as
    /// `device_get` gives it, and what is left out stays.
    #[schemars(rename = "DeviceChanges")]
    pub(crate) struct DevicePatch => DeviceChange, "devices have no settable field" {
        "bypass" bypass: bool => Bypass value,
        #[schemars(extend("x-teal" = "Meta"))]
        "meta" meta: Map<String, Value> => Meta default,
        /// The device is not made: it keeps its state and plays nothing.
        "offline" offline: bool => Offline value,
        /// The part that each further output pair plays into, by the
        /// pair's number from 2; nil or an empty table for none.
        #[schemars(with = "Option<BTreeMap<String, Id>>", extend("x-teal" = "{integer | string: integer}"))]
        "outputs" outputs: PairOutputs => Outputs default,
        /// The part it listens to; nil for none.
        #[schemars(with = "Option<Id>")]
        "sidechain" sidechain: Given<NoTable> => Sidechain clear,
        /// It listens to the side-chain before the fader of its part.
        "sidechain_pre" sidechain_pre: bool => SidechainPre value,
        /// The plugin's state in base64, as `device_state` gives it; nil for
        /// none.
        "state" state: String => State clear,
    }
}

impl DevicePatch {
    /// The numbers of the further output pairs that the patch routes.
    pub(crate) fn pairs(&self) -> Vec<u32> {
        match &self.outputs {
            Patch::Set(PairOutputs(outputs)) => outputs.keys().copied().collect(),
            _ => Vec::new(),
        }
    }
}

impl Document {
    /// Make the changes of `patch` to device `id`, in the order of their
    /// keys.
    pub(crate) fn device_patch(&mut self, id: Id, patch: DevicePatch) -> Result<()> {
        for change in patch.changes()? {
            self.device_set(id, change)?;
        }
        Ok(())
    }

    /// Make one change of device `id`.
    pub(crate) fn device_set(&mut self, id: Id, change: DeviceChange) -> Result<()> {
        self.edit(|p| {
            let (part, _) = p.find_device(id).with_context(|| format!("no device {id}"))?;
            match change {
                DeviceChange::Sidechain(given) => {
                    let source = given.map(|g| g.id("a side-chain's part")).transpose()?.flatten();
                    if let Some(source) = source {
                        check_sidechain(p, part, source)?;
                        untap(p.part_in(part)?, id);
                    }
                    p.device_in(id)?.sidechain = source;
                }
                DeviceChange::Outputs(PairOutputs(outputs)) => {
                    for (pair, to) in &outputs {
                        check_output(p, part, *pair, *to)?;
                    }
                    p.device_in(id)?.outputs = outputs;
                }
                DeviceChange::SidechainPre(on) => p.device_in(id)?.sidechain_pre = on,
                DeviceChange::Bypass(on) => p.device_in(id)?.bypass = on,
                DeviceChange::Offline(on) => p.device_in(id)?.offline = on,
                DeviceChange::Meta(meta) => p.device_in(id)?.meta = meta,
                DeviceChange::State(state) => {
                    if let Some(text) = &state {
                        BASE64
                            .decode(text)
                            .context("a device's state is given in base64")?;
                    }
                    p.device_in(id)?.state = state;
                }
            }
            Ok(())
        })
    }
}

impl Document {
    /// Make device `id` listen to `key`, a part and whether it takes the
    /// sound before the fader, or to no part, as one undo step. Gives
    /// whether the device changed.
    pub(crate) fn device_key_set(&mut self, id: Id, key: Option<(Id, bool)>) -> Result<bool> {
        let now = self.project.device(id).with_context(|| format!("no device {id}"))?;
        let (source, pre) = key.map_or((None, false), |(source, pre)| (Some(source), pre));
        if now.sidechain == source && now.sidechain_pre == pre {
            return Ok(false);
        }
        self.edit(|p| {
            let (part, _) = p.find_device(id).with_context(|| format!("no device {id}"))?;
            if let Some(source) = source {
                check_sidechain(p, part, source)?;
                untap(p.part_in(part)?, id);
            }
            let device = p.device_in(id)?;
            device.sidechain = source;
            device.sidechain_pre = pre;
            Ok(true)
        })
    }

    /// Make the further output pair `pair` of device `id` play into part
    /// `to`, or into none, as one undo step. Gives whether the pair changed.
    pub(crate) fn device_output_set(&mut self, id: Id, pair: u32, to: Option<Id>) -> Result<bool> {
        let now = self.project.device(id).with_context(|| format!("no device {id}"))?;
        if now.outputs.get(&pair).copied() == to {
            return Ok(false);
        }
        self.edit(|p| {
            let (part, _) = p.find_device(id).with_context(|| format!("no device {id}"))?;
            if let Some(to) = to {
                check_output(p, part, pair, to)?;
            }
            let outputs = &mut p.device_in(id)?.outputs;
            match to {
                Some(to) => outputs.insert(pair, to),
                None => outputs.remove(&pair),
            };
            Ok(true)
        })
    }
}

/// The fields of a device that the text of a part graph gives besides
/// its parameters, as the file of its part keeps them (ADR 0089).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DeviceFields {
    pub device: Id,
    /// The line of the device in the text.
    pub line: u32,
    pub bypass: bool,
    pub offline: bool,
    /// The part that the device listens to.
    pub key: Option<Id>,
    /// The node of the chain of the part that the device listens to. It
    /// and `key` are never both set.
    pub tap: Option<KeyFrom>,
    pub key_pre: bool,
    /// The part that each further output pair plays into.
    pub outputs: BTreeMap<u32, Id>,
}

/// Where the chain of `part` gives device `id` its key, if it does.
fn tap_of(p: &Project, part: Id, id: Id) -> Option<KeyFrom> {
    let tap = p.part(part)?.chain()?.tap_of(DeviceId::new(id))?;
    Some(tap.from.map_or(KeyFrom::Input, KeyFrom::Node))
}

fn tap_words(from: Option<KeyFrom>) -> String {
    match from {
        None => "no node".into(),
        Some(KeyFrom::Input) => "@in".into(),
        Some(KeyFrom::Node(node)) => format!("@{node}"),
    }
}

impl Document {
    /// The changes, in words, that `asked` makes to the devices of part
    /// `part`. The project does not change.
    pub(crate) fn device_fields_plan(&self, part: Id, asked: &[DeviceFields]) -> Result<Vec<String>, LineError> {
        for fields in asked {
            self.tap_plan(part, fields)?;
        }
        set_fields(&mut self.project.clone(), part, asked)
    }

    /// Check that device `fields.device` may take the tap of `fields`,
    /// when it is not the tap that it has now. The project does not change.
    fn tap_plan(&self, part: Id, fields: &DeviceFields) -> Result<(), LineError> {
        if tap_of(&self.project, part, fields.device) == fields.tap {
            return Ok(());
        }
        self.tap_check(OwnerRef::Part(part.into()), DeviceId::new(fields.device), fields.tap)
            .map_err(|error| LineError { line: fields.line, message: format!("{error:#}") })
    }

    /// Make the changes of `asked` to the devices of part `part`, as one
    /// edit. A change that paw refuses changes nothing.
    pub(crate) fn device_fields_apply(&mut self, part: Id, asked: &[DeviceFields]) -> Result<(), LineError> {
        for fields in asked {
            if tap_of(&self.project, part, fields.device) != fields.tap {
                let owner = OwnerRef::Part(part.into());
                self.chain_tap(owner, DeviceId::new(fields.device), fields.tap)
                    .map_err(|error| LineError { line: fields.line, message: format!("{error:#}") })?;
            }
        }
        let mut refused = None;
        let done = self.edit(|p| {
            set_fields(p, part, asked).map(drop).map_err(|error| {
                let message = error.message.clone();
                refused = Some(error);
                anyhow::anyhow!(message)
            })
        });
        done.map_err(|error| refused.unwrap_or(LineError { line: 0, message: format!("{error:#}") }))
    }
}

/// Set the fields of `asked` on the devices of part `part` in `p`, and
/// give each change in words.
fn set_fields(p: &mut Project, part: Id, asked: &[DeviceFields]) -> Result<Vec<String>, LineError> {
    let mut changes = Vec::new();
    let name = |p: &Project, id: Id| p.part(id).map_or_else(|| format!("part {id}"), |t| t.name.clone());
    for fields in asked {
        let at = |error: anyhow::Error| LineError { line: fields.line, message: format!("{error:#}") };
        let id = fields.device;
        let now = match p.find_device(id) {
            Some((owner, _)) if owner == part => p.device(id).cloned(),
            _ => None,
        };
        let now = now.ok_or_else(|| at(anyhow::anyhow!("the part has no device #{id}")))?;
        let tap = tap_of(p, part, id);
        let same = (now.sidechain, now.bypass, now.offline, now.sidechain_pre) == (fields.key, fields.bypass, fields.offline, fields.key_pre)
            && now.outputs == fields.outputs;
        if same && tap == fields.tap {
            continue;
        }
        if tap != fields.tap {
            changes.push(format!("#{id} takes its key from {}", tap_words(fields.tap)));
        }
        if now.sidechain != fields.key && !(fields.key.is_none() && fields.tap.is_some()) {
            match fields.key {
                Some(source) => {
                    check_sidechain(p, part, source).map_err(at)?;
                    untap(p.part_in(part).map_err(at)?, id);
                    changes.push(format!("#{id} listens to {}", name(p, source)));
                }
                None => changes.push(format!("#{id} listens to no part")),
            }
        }
        for (pair, to) in &fields.outputs {
            if now.outputs.get(pair) != Some(to) {
                check_output(p, part, *pair, *to).map_err(at)?;
                changes.push(format!("#{id} out{pair} plays into {}", name(p, *to)));
            }
        }
        for pair in now.outputs.keys().filter(|pair| !fields.outputs.contains_key(pair)) {
            changes.push(format!("#{id} out{pair} plays into no part"));
        }
        let switches = [("bypass", now.bypass, fields.bypass), ("offline", now.offline, fields.offline), ("key_pre", now.sidechain_pre, fields.key_pre)];
        for (word, before, after) in switches {
            if before != after {
                changes.push(format!("#{id} {word} {}", if after { "on" } else { "off" }));
            }
        }
        let device = p.device_in(id).map_err(at)?;
        device.sidechain = fields.key;
        device.bypass = fields.bypass;
        device.offline = fields.offline;
        device.sidechain_pre = fields.key_pre;
        device.outputs.clone_from(&fields.outputs);
    }
    Ok(changes)
}

/// Take away the tap of the chain of `part` that gives device `id` its
/// key: a side-chain from a part takes its place.
fn untap(part: &mut Part, id: Id) {
    if part.chain().is_none_or(|c| c.tap_of(id.into()).is_none()) {
        return;
    }
    if let Some(chain) = part.chain_in_place_mut() {
        Arc::make_mut(chain).taps.retain(|t| t.device.get() != id);
    }
}

/// Whether a device on `part` may listen to part `source`.
fn check_sidechain(p: &Project, part: Id, source: Id) -> Result<()> {
    if p.part(source).is_none() {
        bail!("no part {source} to take a side-chain from");
    }
    if source == p.master.id() {
        bail!("the master part feeds nothing, so it cannot be a side-chain");
    }
    if source == part {
        bail!("a device cannot take a side-chain from its own part");
    }
    if let Some(refusal) = p.loop_refusal(source, part) {
        bail!("a side-chain from {refusal}");
    }
    p.check_route(source, part, crate::model::Route::SideChain)
}

/// A device's routed output pairs as a script gives them: a table of pair
/// number to part (`{ [2] = 5 }`, which may arrive as a list with holes or
/// with the numbers as text), or nil for none.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PairOutputs(BTreeMap<u32, Id>);

impl<'de> Deserialize<'de> for PairOutputs {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_any(PairsVisitor)
    }
}

struct PairsVisitor;

impl<'de> serde::de::Visitor<'de> for PairsVisitor {
    type Value = PairOutputs;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a table of pair number to part")
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<PairOutputs, A::Error> {
        let mut out = BTreeMap::new();
        let mut pair = 0;
        while let Some(to) = seq.next_element::<Option<Id>>()? {
            pair += 1;
            if let Some(to) = to {
                out.insert(pair, to);
            }
        }
        Ok(PairOutputs(out))
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> std::result::Result<PairOutputs, A::Error> {
        let mut out = BTreeMap::new();
        while let Some(PairNumber(pair)) = map.next_key()? {
            if let Some(to) = map.next_value::<Option<Id>>()? {
                out.insert(pair, to);
            }
        }
        Ok(PairOutputs(out))
    }
}

/// The number of an output pair, as a number or as text.
struct PairNumber(u32);

impl<'de> Deserialize<'de> for PairNumber {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        match Given::<NoTable>::deserialize(deserializer)? {
            Given::Number(n) => match whole(n) {
                Some(pair) if pair >= 1 => Ok(PairNumber(pair)),
                _ => Err(serde::de::Error::custom("output pairs are numbered from 1")),
            },
            Given::Word(word) => word
                .parse()
                .map(PairNumber)
                .map_err(|_| serde::de::Error::custom(format!("output pairs are numbered: `{word}` is not a number"))),
            _ => Err(serde::de::Error::custom("output pairs are numbered from 1")),
        }
    }
}

/// Whether a device on `part` may play its pair `pair` into part `to`.
fn check_output(p: &Project, part: Id, pair: u32, to: Id) -> Result<()> {
    if !(2..=MAX_PAIRS as u32).contains(&pair) {
        bail!("output pair {pair} is not one that can be routed: from 2 to {MAX_PAIRS}");
    }
    if part == p.master.id() {
        bail!("the master feeds nothing, so its devices' outputs cannot be routed");
    }
    if p.part(to).is_none() {
        bail!("no part {to} for output pair {pair}");
    }
    if to == part {
        bail!("output pair {pair} cannot play into the device's own part");
    }
    if to != p.master.id()
        && let Some(refusal) = p.loop_refusal(part, to)
    {
        bail!("output pair {pair} of {refusal}");
    }
    p.check_feed(part, to)?;
    p.check_route(part, to, crate::model::Route::Pair)
}
