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
    /// are dry: their sends to the returns are cut. The stems still add up
    /// to the mix.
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

/// Keep only the sends of each part that `keep` takes.
fn keep_sends(project: &mut Project, routing: &Routing, keep: impl Fn(Id, &Send) -> bool) {
    for (&id, sends) in &routing.sends {
        let kept: Vec<Send> = sends.iter().filter(|s| keep(id, s)).cloned().collect();
        if kept.len() != sends.len() {
            project.set_sends(id, &kept);
        }
    }
}

/// Turn a copy of the project into what a stem of `parts` plays with
/// `returns=own`, and give the parts to solo. A stem of one return holds
/// the return alone: the parts that send to it play into it, and their own
/// outputs go to a muted part that the copy adds. Each other stem is dry:
/// no part sends to a return.
pub(super) fn own(project: &mut Project, parts: &[Id]) -> Vec<Id> {
    let routing = Routing::of(project);
    let returns = routing.returns(project);
    let alone = match parts {
        [one] if returns.contains(one) => *one,
        _ => {
            keep_sends(project, &routing, |_, send| !returns.contains(&send.target));
            return parts.to_vec();
        }
    };
    let heard = routing.sent_into(alone);
    keep_sends(project, &routing, |from, send| heard.contains(&from) && heard.contains(&send.target));
    let sink = project.max_id() + 1;
    let mut silent = Part::new(sink);
    silent.set_mute(true);
    project.parts.push(Arc::new(silent));
    for &sender in heard.iter().filter(|id| **id != alone) {
        project.set_output(sender, Some(sink));
    }
    heard.into_iter().collect()
}
