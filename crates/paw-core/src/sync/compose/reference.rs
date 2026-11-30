//! The routing of today's model, as the sync planned it before the
//! project graph: where each part's signal goes, solo, the faders, and the
//! order of the parts. The tests of compose check the composed graph
//! against it, until the model keeps the graph itself.

use std::collections::{HashMap, HashSet};

use paw_engine::db_to_gain;

use super::tests::Entry;
use crate::model::graph::Role;
use crate::model::{Id, Part, Project};

/// Whether a part is a VCA: a fader, mute and solo that belong to other
/// parts and carry no audio of their own. The runtime marks it in its meta.
pub(super) fn is_vca(part: &Part) -> bool {
    part.role() == Some(Role::Vca)
}

/// The VCAs a part is assigned to (named in its meta) that exist.
fn vcas_of<'a>(part: &Part, project: &'a Project) -> Vec<&'a Part> {
    let ids: Vec<Id> = part.vcas().collect();
    if is_vca(part) {
        return Vec::new();
    }
    project
        .parts
        .iter()
        .filter(|t| is_vca(t) && ids.contains(&t.id()))
        .map(|t| &**t)
        .collect()
}

/// Where a part's signal goes, and how late it is when it leaves.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Route {
    part: Id,
    output: Id,
    sends: Vec<SendRoute>,
    /// Devices on other parts that listen to this one: see [`Key`].
    pub keys: Vec<Key>,
    /// Further output pairs of this part's devices: see [`Out`].
    pub outs: Vec<Out>,
}

/// A send, as the part it leaves sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SendRoute {
    target: Id,
    gain: f32,
    /// Taken before the fader.
    pre: bool,
}

/// A side-chain, as the part it is taken from sees it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Key {
    /// The part the listening device is on, and the device.
    part: Id,
    pub device: Id,
    /// Taken before the fader.
    pre: bool,
}

/// One of a device's further output pairs, played into another part.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Out {
    pub device: Id,
    /// 0 for the device's second pair.
    pub pair: usize,
    target: Id,
}

pub(super) type Routing = Vec<Route>;

/// Where the master of a nest that the song does not place plays: nowhere.
const NOWHERE: Id = Id::MAX;

/// The parts that count as soloed: those that are, and the members of a
/// soloed VCA.
pub(super) fn soloed_parts(project: &Project) -> HashSet<Id> {
    let mut out = HashSet::new();
    for t in project.all_parts() {
        if (t.solo() && !is_vca(t)) || vcas_of(t, project).iter().any(|v| v.solo()) {
            out.insert(t.id());
        }
    }
    out
}

/// With some part soloed, a part still sounds if it is soloed itself, feeds a
/// soloed part, or carries a soloed part's signal on to the master: through
/// its output or a send (the reverb a soloed part sends to is heard with
/// it, and the stems of a song add up to its mix). The parts that still
/// sound, found in one pass over the outputs.
pub(super) fn solo_paths(project: &Project, soloed: &HashSet<Id>) -> HashSet<Id> {
    let by_id: HashMap<Id, &Part> = project.parts.iter().map(|t| (t.id(), &**t)).collect();
    let routes = project.routes_of_parts();
    let mut sounding = HashSet::new();
    // Soloed parts, and every part their sound passes through.
    let mut ahead: Vec<Id> = project.parts.iter().map(|t| t.id()).filter(|id| soloed.contains(id)).collect();
    while let Some(id) = ahead.pop() {
        if !sounding.insert(id) {
            continue;
        }
        if let Some((output, sends)) = routes.get(&id).filter(|_| by_id.contains_key(&id)) {
            ahead.extend(output.iter().chain(sends.iter().map(|s| &s.target)).filter(|id| by_id.contains_key(id)));
        }
    }
    // Parts whose output reaches a soloed part. `feeds` remembers the
    // answer for every part walked through, so each is walked once.
    let mut feeds: HashMap<Id, bool> = HashMap::new();
    for t in &project.parts {
        let mut path: Vec<&Part> = Vec::new();
        let mut beyond = false;
        let mut at = routes[&t.id()].0;
        while let Some(&next) = at.and_then(|id| by_id.get(&id)) {
            if let Some(&known) = feeds.get(&next.id()) {
                beyond = known || soloed.contains(&next.id());
                break;
            }
            if path.len() > by_id.len() {
                break;
            }
            path.push(next);
            at = routes[&next.id()].0;
        }
        for n in path.iter().rev() {
            feeds.insert(n.id(), beyond);
            beyond |= soloed.contains(&n.id());
        }
        feeds.insert(t.id(), beyond);
        if beyond {
            sounding.insert(t.id());
        }
    }
    sounding
}

/// Where the signal of each part goes.
pub(super) fn routing_of(project: &Project, placed: &crate::sync::nests::Placed) -> Routing {
    let ids: HashSet<Id> = project.all_parts().map(|t| t.id()).collect();
    let exists = |id: Id| ids.contains(&id);
    // Side-chains, by the part they are taken from. The master feeds
    // nothing, so it keys nothing. A tap of the chain comes before a
    // side-chain from a part.
    let mut keys: HashMap<Id, Vec<Key>> = HashMap::new();
    for t in project.all_parts() {
        for d in t.devices() {
            if let Some(source) = d
                .sidechain
                .filter(|_| t.chain().and_then(|c| c.tap_of(d.id.into())).is_none())
                .filter(|s| exists(*s) && *s != t.id() && *s != project.master.id())
            {
                keys.entry(source).or_default().push(Key {
                    part: t.id(),
                    device: d.id,
                    pre: d.sidechain_pre,
                });
            }
        }
    }
    // Further output pairs, by the part whose devices they come from. The
    // master feeds nothing, so its devices' pairs go nowhere.
    let outs_of = |t: &Part| -> Vec<Out> {
        let mut outs = Vec::new();
        for d in t.devices() {
            for (&pair, &target) in &d.outputs {
                if t.id() != project.master.id() && pair >= 2 && exists(target) && target != t.id() {
                    outs.push(Out {
                        device: d.id,
                        pair: pair as usize - 2,
                        target,
                    });
                }
            }
        }
        outs
    };
    project
        .all_parts()
        .map(|t| Route {
            keys: keys.remove(&t.id()).unwrap_or_default(),
            outs: outs_of(t),
            part: t.id(),
            output: output_of(project, t, placed, &exists),
            sends: project
                .sends(t.id())
                .iter()
                .filter(|s| exists(s.target) && s.target != t.id())
                .map(|s| SendRoute { target: s.target, gain: db_to_gain(s.level), pre: s.pre })
                .collect(),
        })
        .collect()
}

/// Where a part's output goes. A nest's part plays into the nest's
/// master unless it routes elsewhere inside the nest, and the nest's master
/// into the part that holds the nest's clip: its return row. A nest's
/// part that a clip plays alone (a stem) plays into that clip's row.
fn output_of(project: &Project, t: &Part, placed: &crate::sync::nests::Placed, exists: &dyn Fn(Id) -> bool) -> Id {
    let own = project.output(t.id()).filter(|id| exists(*id) && *id != t.id());
    if let Some(&row) = placed.stems.get(&t.id()).filter(|row| exists(**row)) {
        return row;
    }
    match t.nest.and_then(|n| Some((n, project.nest(n)?))) {
        Some((n, nest)) if nest.master == t.id() => {
            placed.hosts.get(&n).copied().filter(|h| exists(*h)).unwrap_or(NOWHERE)
        }
        Some((_, nest)) => own.unwrap_or(nest.master),
        None => own.unwrap_or(project.master.id()),
    }
}

/// The entries of the schedule of `routing`, by ids, in the order that
/// runs each part after everything that feeds it. The master and the
/// parts that `skip` names have none.
pub(super) fn entries(routing: &Routing, skip: &dyn Fn(Id) -> bool, master: Id) -> Vec<Entry> {
    let sources: Vec<&Route> = routing.iter().filter(|r| r.part != master).collect();
    let mut feeders: HashMap<Id, Vec<usize>> = HashMap::new();
    for (index, route) in sources.iter().enumerate() {
        feeders.entry(route.output).or_default().push(index);
        for target in route.sends.iter().map(|s| s.target).chain(route.keys.iter().map(|k| k.part)).chain(route.outs.iter().map(|o| o.target)) {
            feeders.entry(target).or_default().push(index);
        }
    }
    fn visit(index: usize, sources: &[&Route], feeders: &HashMap<Id, Vec<usize>>, seen: &mut [bool], order: &mut Vec<usize>) {
        if std::mem::replace(&mut seen[index], true) {
            return;
        }
        for &feeder in feeders.get(&sources[index].part).map_or(&[][..], Vec::as_slice) {
            visit(feeder, sources, feeders, seen, order);
        }
        order.push(index);
    }
    let mut seen = vec![false; sources.len()];
    let mut order = Vec::with_capacity(sources.len());
    for index in 0..sources.len() {
        visit(index, &sources, &feeders, &mut seen, &mut order);
    }
    order
        .into_iter()
        .map(|index| sources[index])
        .filter(|route| !skip(route.part))
        .map(|route| Entry {
            part: route.part,
            output: (route.output != NOWHERE).then_some(route.output),
            sends: route.sends.iter().map(|s| (s.target, s.gain, s.pre)).collect(),
            keys: route.keys.iter().map(|k| (k.device, k.part, k.pre)).collect(),
            outs: route.outs.iter().map(|o| (o.device, o.pair, o.target)).collect(),
        })
        .collect()
}

/// The fader of each part that is not a VCA, as the sync sent it before
/// the project graph: gain, pan, mute, and whether a solo silences it.
pub(super) fn faders(project: &Project) -> HashMap<Id, (f32, f64, bool, bool)> {
    let soloed = soloed_parts(project);
    let sounding = if soloed.is_empty() { HashSet::new() } else { solo_paths(project, &soloed) };
    project
        .all_parts()
        .filter(|part| !is_vca(part))
        .map(|part| {
            let quiet = part.id() != project.master.id() && !soloed.is_empty() && !sounding.contains(&part.id());
            let vcas = vcas_of(part, project);
            let gain = db_to_gain(part.volume() + vcas.iter().map(|v| v.volume()).sum::<f64>());
            (part.id(), (gain, part.pan(), part.is_muted() || vcas.iter().any(|v| v.is_muted()), quiet))
        })
        .collect()
}
