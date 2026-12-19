//! `returns=own`: a return is a stem of its own, and the stems of its
//! senders are dry.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::Deserialize;

use crate::model::{Id, Part, Project, Send};

/// What a stem does with the returns that its sends reach (`returns=`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "RenderReturns")]
pub(crate) enum Returns {
    /// Each return plays in the stem of each part that sends to it.
    #[default]
    In,
    /// A stem of one return holds the return alone, and the other stems
    /// are dry: the returns are muted in them. No send is cut, so each
    /// stem keeps the paths and the latency of the mix, and the stems
    /// still add up to the mix.
    Own,
}

/// The outputs and sends of each part of a project.
struct Routing {
    outputs: HashMap<Id, Option<Id>>,
    sends: HashMap<Id, Vec<Send>>,
}

impl Routing {
    fn of(project: &Project) -> Self {
        let mut outputs = HashMap::new();
        let mut sends = HashMap::new();
        for (id, (output, to)) in project.routes_of_parts() {
            outputs.insert(id, output);
            sends.insert(id, to);
        }
        Self { outputs, sends }
    }

    fn senders_of(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        self.sends.iter().filter(move |(_, sends)| sends.iter().any(|s| s.target == id)).map(|(from, _)| *from)
    }

    /// Whether a part with clips plays into part `id` through its output,
    /// at any depth.
    fn fed_with_clips(&self, project: &Project, id: Id) -> bool {
        self.outputs.iter().filter(|(_, to)| **to == Some(id)).any(|(&from, _)| {
            project.part(from).is_some_and(|p| !p.clips.is_empty()) || self.fed_with_clips(project, from)
        })
    }

    /// The returns of the project: each part that a send reaches, with no
    /// clips in it or in a part that plays into it.
    fn returns(&self, project: &Project) -> HashSet<Id> {
        project
            .parts
            .iter()
            .filter(|p| p.clips.is_empty() && self.senders_of(p.id()).next().is_some())
            .map(|p| p.id())
            .filter(|&id| !self.fed_with_clips(project, id))
            .collect()
    }

    /// The parts that the output of part `id` goes through, at any depth.
    fn fed_by(&self, id: Id) -> HashSet<Id> {
        let mut out = HashSet::new();
        let mut at = id;
        while let Some(Some(next)) = self.outputs.get(&at) {
            if !out.insert(*next) {
                break;
            }
            at = *next;
        }
        out
    }

    /// Return `id` and each part whose sound reaches it through sends, at
    /// any depth.
    fn sent_into(&self, id: Id) -> HashSet<Id> {
        let mut found = HashSet::from([id]);
        let mut ahead = vec![id];
        while let Some(at) = ahead.pop() {
            for from in self.senders_of(at) {
                if found.insert(from) {
                    ahead.push(from);
                }
            }
        }
        found
    }
}

/// Mute each part of `ids` in the copy. A muted part stays in the graph,
/// so the latency of each path, and the frames that the render trims, are
/// those of the mix.
fn mute(project: &mut Project, ids: impl IntoIterator<Item = Id>) {
    for id in ids {
        if let Some(part) = project.part_mut(id) {
            part.set_mute(true);
        }
    }
}

/// Turn a copy of the project into what a stem of `parts` plays with
/// `returns=own`, and give the parts to solo. No send and no output goes
/// away, so the latency of the graph stays that of the mix.
///
/// - A stem of one return holds the return alone: the parts that send to
///   it are soloed, and the output of each goes through a muted part that
///   the copy adds before the part that it feeds. A sender whose output
///   goes into another sender (a part in a group that sends too) keeps its
///   output, as the send of the group carries it. Each other part that
///   their sends reach is muted, except the parts that the return feeds.
/// - Each other stem is dry: each return is muted.
pub(super) fn own(project: &mut Project, parts: &[Id]) -> Vec<Id> {
    let routing = Routing::of(project);
    let returns = routing.returns(project);
    let alone = match parts {
        [one] if returns.contains(one) => *one,
        _ => {
            mute(project, returns);
            return parts.to_vec();
        }
    };
    let heard = routing.sent_into(alone);
    let fed = routing.fed_by(alone);
    let reached: HashSet<Id> = routing.sends.values().flatten().map(|send| send.target).collect();
    mute(project, reached.into_iter().filter(|id| !heard.contains(id) && !fed.contains(id)));
    let outermost = |id: Id| !routing.fed_by(id).iter().any(|to| *to != alone && heard.contains(to));
    let mut senders: Vec<Id> = heard.iter().copied().filter(|id| *id != alone && outermost(*id)).collect();
    senders.sort_unstable();
    let mut sink = project.max_id();
    for sender in senders {
        sink += 1;
        let mut silent = Part::new(sink);
        silent.set_mute(true);
        project.parts.push(Arc::new(silent));
        project.set_output(sink, routing.outputs.get(&sender).copied().flatten());
        project.set_output(sender, Some(sink));
    }
    let mut soloed: Vec<Id> = heard.into_iter().collect();
    soloed.sort_unstable();
    soloed
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::json;

    use super::*;
    use crate::model::Clip;

    const KICK: Id = 1;
    const BASS: Id = 2;
    const VERB: Id = 3;
    const ECHO: Id = 4;
    const PAD: Id = 5;
    const CHOIR: Id = 6;
    const GROUP: Id = 7;
    const LEAD: Id = 8;
    const MID: Id = 9;

    fn part(id: Id, clips: bool, muted: bool) -> Arc<Part> {
        let mut part = Part::new(id);
        part.set_mute(muted);
        if clips {
            let clip: Clip = serde_json::from_value(json!({ "id": id * 100, "name": "", "start": 0.0, "length": 4.0,
                "muted": false, "content": { "kind": "midi", "notes": [] } }))
            .unwrap();
            part.clips.push(Arc::new(clip));
        }
        Arc::new(part)
    }

    fn send(target: Id, pre: bool) -> Send {
        Send { target, level: -6.0, pre }
    }

    /// Kick sends after its fader and Bass before it to Verb, a return.
    /// Verb and Bass send to Echo, a return that a return feeds. Pad is
    /// muted and sends to Verb. Choir has clips and takes a send of Bass,
    /// so it is no return. Lead plays into Group through Mid, a part that
    /// sends nowhere, and Lead and Group send to Verb.
    fn song() -> Project {
        let parts = [part(KICK, true, false), part(BASS, true, false), part(VERB, false, false), part(ECHO, false, false), part(PAD, true, true), part(CHOIR, true, false), part(GROUP, false, false), part(LEAD, true, false), part(MID, false, false)];
        let mut project = Project::default();
        project.parts.extend(parts);
        project.set_output(LEAD, Some(MID));
        project.set_output(MID, Some(GROUP));
        project.set_sends(GROUP, &[send(VERB, false)]);
        project.set_sends(LEAD, &[send(VERB, false)]);
        project.set_sends(KICK, &[send(VERB, false)]);
        project.set_sends(BASS, &[send(VERB, true), send(ECHO, false), send(CHOIR, false)]);
        project.set_sends(VERB, &[send(ECHO, false)]);
        project.set_sends(PAD, &[send(VERB, false)]);
        project
    }

    /// A stem of `parts`: the parts that it solos, the parts that it mutes
    /// (with a part muted already), and the parts whose outputs go through
    /// a muted part that it adds.
    struct Row {
        parts: &'static [Id],
        soloed: &'static [Id],
        silent: &'static [Id],
        senders: &'static [Id],
    }

    fn muted(project: &Project) -> BTreeSet<Id> {
        project.parts.iter().filter(|p| p.is_muted()).map(|p| p.id()).collect()
    }

    #[test]
    fn a_return_is_heard_alone_and_other_stems_mute_the_returns_with_each_send_and_output_kept() {
        let rows = [
            Row { parts: &[VERB], soloed: &[KICK, BASS, VERB, PAD, GROUP, LEAD], silent: &[ECHO, PAD, CHOIR], senders: &[KICK, BASS, PAD, GROUP] },
            Row { parts: &[ECHO], soloed: &[KICK, BASS, VERB, ECHO, PAD, GROUP, LEAD], silent: &[PAD, CHOIR], senders: &[KICK, BASS, VERB, PAD, GROUP] },
            Row { parts: &[KICK], soloed: &[KICK], silent: &[VERB, ECHO, PAD], senders: &[] },
            Row { parts: &[CHOIR], soloed: &[CHOIR], silent: &[VERB, ECHO, PAD], senders: &[] },
            Row { parts: &[KICK, VERB], soloed: &[KICK, VERB], silent: &[VERB, ECHO, PAD], senders: &[] },
        ];
        let original = song();
        let before = original.routes_of_parts();
        for Row { parts, soloed, silent, senders: through_sinks } in rows {
            let mut copy = original.clone();
            assert_eq!(own(&mut copy, parts), soloed, "the parts soloed for {parts:?}");
            let sinks: Vec<Id> = copy.parts.iter().map(|p| p.id()).filter(|id| *id > MID).collect();
            let mut expected_muted: BTreeSet<Id> = silent.iter().copied().collect();
            expected_muted.extend(&sinks);
            assert_eq!(muted(&copy), expected_muted, "the muted parts for {parts:?}");
            assert_eq!(sinks.len(), through_sinks.len(), "one muted part for each sender of {parts:?}");
            for (sender, sink) in through_sinks.iter().zip(&sinks) {
                assert_eq!(copy.output(*sender), Some(*sink), "{sender} plays into its muted part for {parts:?}");
                assert_eq!(copy.output(*sink), before[sender].0, "which plays where {sender} played, for {parts:?}");
            }
            let after = copy.routes_of_parts();
            for (id, (output, sends)) in &before {
                assert_eq!(&after[id].1, sends, "the sends of {id} stay for {parts:?}");
                if !through_sinks.contains(id) {
                    assert_eq!(&after[id].0, output, "the output of {id} stays for {parts:?}");
                }
            }
        }
        assert_eq!(original.routes_of_parts(), before, "the project that was copied keeps its routes");
        assert_eq!(muted(&original), BTreeSet::from([PAD]), "and its mutes");
    }
}
