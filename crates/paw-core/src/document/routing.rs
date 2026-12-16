//! The routes of one part as the text of its part graph gives them: the
//! fields of its head, its sends and MIDI output, the part that it plays
//! into, the parts and sends that play into it, and its VCAs. Each route
//! is kept in the part of its `to` end, so one text can change several
//! parts. The changes are made on a copy of the project first, so a route
//! that paw refuses changes nothing.

use std::sync::Arc;

use super::Document;
use super::parts::PartChange;
use crate::model::graph::{Channels, ClipStreams, Role, Routes};
use crate::model::ids::NodeId;
use crate::model::{AutoMode, Id, MidiOutput, Project, Send};

/// The fields of the head of a part.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HeadFields {
    pub gain: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub automation: AutoMode,
    pub channels: Channels,
}

/// A value of a route and the line of the text that gives it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lined<T> {
    pub value: T,
    pub line: u32,
}

/// The routes of one part, as its text gives them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Routing {
    pub head: Lined<HeadFields>,
    /// The sends, in their order.
    pub sends: Vec<Lined<Send>>,
    pub midi_output: Lined<Option<MidiOutput>>,
    /// The part that the head plays into: `None` for its default.
    pub output: Lined<Option<Id>>,
    /// The parts whose head plays into this part.
    pub feeds: Vec<Lined<Id>>,
    /// The sends of other parts that play into this part: the part and the
    /// index of the send.
    pub send_feeds: Vec<Lined<(Id, usize)>>,
    /// The VCAs that control the head.
    pub vcas: Vec<Lined<Id>>,
    /// For a VCA: the parts that it controls.
    pub members: Vec<Lined<Id>>,
}

/// Why paw refuses a route, and the line of the text that gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LineError {
    pub line: u32,
    pub message: String,
}

impl LineError {
    fn at(line: u32) -> impl Fn(anyhow::Error) -> Self {
        move |error| Self { line, message: format!("{error:#}") }
    }
}

impl Document {
    /// The changes, in words, that `routing` makes to the routes of part
    /// `id`. The project does not change.
    pub(crate) fn routing_plan(&self, id: Id, routing: &Routing) -> Result<Vec<String>, LineError> {
        route(&mut self.project.clone(), id, routing, &self.kinds.clip_streams())
    }

    /// Make the changes of `routing` to the routes of part `id`, as one
    /// edit. Gives the changes in words. An edit that paw refuses changes
    /// nothing.
    pub(crate) fn routing_apply(&mut self, id: Id, routing: &Routing) -> Result<Vec<String>, LineError> {
        let mut refused = None;
        let streams = self.kinds.clip_streams();
        let changes = self.edit(|p| {
            let mut copy = p.clone();
            match route(&mut copy, id, routing, &streams) {
                Ok(changes) => {
                    *p = copy;
                    Ok(changes)
                }
                Err(error) => {
                    let message = error.message.clone();
                    refused = Some(error);
                    Err(anyhow::anyhow!(message))
                }
            }
        });
        changes.map_err(|error| refused.unwrap_or(LineError { line: 0, message: format!("{error:#}") }))
    }
}

/// The name of part `id`, for a message.
fn name(p: &Project, id: Id) -> String {
    p.part(id).map_or_else(|| format!("part {id}"), |t| t.name.clone())
}

/// A gain in decibels, as a message writes it: `-9 dB`, `-4.5 dB`.
fn decibels(value: f64) -> String {
    format!("{} dB", number(value))
}

fn number(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}

fn switch(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The error of a route from `from` into `to` that makes a loop, with the
/// parts of the loop.
fn check_loop(p: &Project, from: Id, to: Id, line: u32) -> Result<(), LineError> {
    match p.loop_refusal(from, to) {
        Some(message) => Err(LineError { line, message }),
        None => Ok(()),
    }
}

/// Make the changes of `routing` to `p`, and give them in words.
fn route(p: &mut Project, id: Id, routing: &Routing, streams: &ClipStreams) -> Result<Vec<String>, LineError> {
    let mut changes = Vec::new();
    head(p, id, &routing.head, &mut changes)?;
    channels(p, id, &routing.head, &mut changes)?;
    sends(p, id, &routing.sends, &mut changes)?;
    midi_output(p, id, &routing.midi_output, &mut changes)?;
    output(p, id, &routing.output, &mut changes)?;
    feeds(p, id, &routing.feeds, &mut changes)?;
    send_feeds(p, id, &routing.send_feeds, &mut changes)?;
    vcas(p, id, &routing.vcas, &mut changes)?;
    members(p, id, &routing.members, &mut changes)?;
    p.check_types_of(id, streams).map_err(LineError::at(routing.head.line))?;
    let t = p.part_in(id).map_err(LineError::at(0))?;
    if !t.graph.unresolved.is_empty() {
        changes.push(format!("removed {} wires that named no part", t.graph.unresolved.len()));
        Arc::make_mut(&mut t.graph).unresolved.clear();
    }
    Ok(changes)
}

#[expect(clippy::float_cmp, reason = "a value that the text did not change makes no change")]
fn head(p: &mut Project, id: Id, asked: &Lined<HeadFields>, changes: &mut Vec<String>) -> Result<(), LineError> {
    let err = LineError::at(asked.line);
    let t = p.part(id).ok_or_else(|| err(anyhow::anyhow!("no part {id}")))?;
    let fields = &asked.value;
    let mut set = Vec::new();
    if t.volume() != fields.gain {
        changes.push(format!("gain {} to {}", decibels(t.volume()), decibels(fields.gain)));
        set.push(PartChange::Volume(fields.gain));
    }
    if t.role() != Some(Role::Vca) && t.pan() != fields.pan {
        changes.push(format!("pan {} to {}", number(t.pan()), number(fields.pan)));
        set.push(PartChange::Pan(fields.pan));
    }
    if t.is_muted() != fields.mute {
        changes.push(format!("mute {}", switch(fields.mute)));
        set.push(PartChange::Mute(fields.mute));
    }
    if t.solo() != fields.solo {
        changes.push(format!("solo {}", switch(fields.solo)));
        set.push(PartChange::Solo(fields.solo));
    }
    if t.role() != Some(Role::Vca) && t.automation() != fields.automation {
        changes.push(format!("automation {} to {}", mode(t.automation()), mode(fields.automation)));
        set.push(PartChange::Automation(fields.automation));
    }
    for change in set {
        change.set_routed(p, id).map_err(&err)?;
    }
    Ok(())
}

/// Give the head of part `id` the channels of `asked`.
fn channels(p: &mut Project, id: Id, asked: &Lined<HeadFields>, changes: &mut Vec<String>) -> Result<(), LineError> {
    let err = LineError::at(asked.line);
    let t = p.part_in(id).map_err(&err)?;
    let channels = asked.value.channels;
    if t.strip().is_none() || t.channels() == channels {
        return Ok(());
    }
    changes.push(format!("channels {} to {}", t.channels().get(), channels.get()));
    t.set_channels(channels);
    Ok(())
}

fn mode(mode: AutoMode) -> String {
    serde_json::to_value(mode).ok().and_then(|json| json.as_str().map(str::to_owned)).unwrap_or_default()
}

#[expect(clippy::float_cmp, reason = "a value that the text did not change makes no change")]
fn sends(p: &mut Project, id: Id, asked: &[Lined<Send>], changes: &mut Vec<String>) -> Result<(), LineError> {
    let now = p.sends(id);
    let new: Vec<Send> = asked.iter().map(|send| send.value.clone()).collect();
    if now == new {
        return Ok(());
    }
    for (at, send) in asked.iter().enumerate() {
        let to = |target: Id| format!("To {}", name(p, target));
        match now.get(at) {
            None => changes.push(format!("added send {} {}", to(send.value.target), decibels(send.value.level))),
            Some(was) => {
                if was.target != send.value.target {
                    changes.push(format!("send {} {} to {}", at + 1, to(was.target), to(send.value.target)));
                }
                if was.level != send.value.level {
                    changes.push(format!("send {} {} to {}", to(send.value.target), decibels(was.level), decibels(send.value.level)));
                }
                if was.pre != send.value.pre {
                    changes.push(format!("send {} pre {}", to(send.value.target), switch(send.value.pre)));
                }
            }
        }
        if now.get(at).is_none_or(|was| was.target != send.value.target) {
            check_loop(p, id, send.value.target, send.line)?;
        }
    }
    for was in now.iter().skip(asked.len()) {
        changes.push(format!("removed send To {}", name(p, was.target)));
    }
    let line = asked.first().map_or(0, |send| send.line);
    PartChange::Sends(new).set_routed(p, id).map_err(LineError::at(line))
}

fn midi_output(p: &mut Project, id: Id, asked: &Lined<Option<MidiOutput>>, changes: &mut Vec<String>) -> Result<(), LineError> {
    let t = p.part_in(id).map_err(LineError::at(asked.line))?;
    if t.midi_output() == asked.value.as_ref() {
        return Ok(());
    }
    let port = |out: Option<&MidiOutput>| out.map_or_else(|| "none".to_owned(), |out| out.port.clone());
    changes.push(format!("MIDI output {} to {}", port(t.midi_output()), port(asked.value.as_ref())));
    t.set_midi_output(asked.value.clone());
    Ok(())
}

fn output(p: &mut Project, id: Id, asked: &Lined<Option<Id>>, changes: &mut Vec<String>) -> Result<(), LineError> {
    if p.is_root(id) {
        return match asked.value {
            Some(_) => Err(LineError { line: asked.line, message: format!("{} is the master: it plays into no part", name(p, id)) }),
            None => Ok(()),
        };
    }
    let target = asked.value.unwrap_or_else(|| p.default_output(id));
    let now = p.output_or_root(id);
    if target == now {
        return Ok(());
    }
    check_loop(p, id, target, asked.line)?;
    changes.push(format!("output {} to {}", name(p, now), name(p, target)));
    PartChange::Output(Some(target)).set_routed(p, id).map_err(LineError::at(asked.line))
}

/// The parts that play into part `id` through a wire that the part graph
/// of `id` keeps: an output that is not their default.
fn fed_by(p: &Project, id: Id) -> Vec<Id> {
    let routes = Routes::of(p);
    p.all_parts().map(|t| t.id()).filter(|from| *from != id && routes.output_wire(*from) == Some(id)).collect()
}

fn feeds(p: &mut Project, id: Id, asked: &[Lined<Id>], changes: &mut Vec<String>) -> Result<(), LineError> {
    let now = fed_by(p, id);
    for feed in asked.iter().filter(|feed| !now.contains(&feed.value)) {
        let from = feed.value;
        if p.output_or_root(from) == id {
            continue;
        }
        check_loop(p, from, id, feed.line)?;
        changes.push(format!("output of {} {} to {}", name(p, from), name(p, p.output_or_root(from)), name(p, id)));
        PartChange::Output(Some(id)).set_routed(p, from).map_err(LineError::at(feed.line))?;
    }
    for from in now.into_iter().filter(|from| !asked.iter().any(|feed| feed.value == *from)) {
        let back = p.default_output(from);
        changes.push(format!("output of {} {} to {}", name(p, from), name(p, id), name(p, back)));
        PartChange::Output(Some(back)).set_routed(p, from).map_err(LineError::at(0))?;
    }
    Ok(())
}

/// The sends of other parts that play into part `id`: the part and the
/// index of each.
fn sent_by(p: &Project, id: Id) -> Vec<(Id, usize)> {
    let routes = Routes::of(p);
    p.all_parts()
        .filter(|t| t.id() != id)
        .flat_map(|t| routes.sends(t).into_iter().enumerate().filter(|(_, send)| send.target == id).map(|(at, _)| (t.id(), at)).collect::<Vec<_>>())
        .collect()
}

fn send_feeds(p: &mut Project, id: Id, asked: &[Lined<(Id, usize)>], changes: &mut Vec<String>) -> Result<(), LineError> {
    let now = sent_by(p, id);
    for feed in asked.iter().filter(|feed| !now.contains(&feed.value)) {
        let (from, at) = feed.value;
        let mut sends = p.sends(from);
        let Some(send) = sends.get_mut(at) else {
            return Err(LineError { line: feed.line, message: format!("{} has no send s{}", name(p, from), at + 1) });
        };
        check_loop(p, from, id, feed.line)?;
        changes.push(format!("send {} of {} {} to {}", at + 1, name(p, from), name(p, send.target), name(p, id)));
        send.target = id;
        PartChange::Sends(sends).set_routed(p, from).map_err(LineError::at(feed.line))?;
    }
    let mut gone: Vec<(Id, usize)> = now.into_iter().filter(|sent| !asked.iter().any(|feed| feed.value == *sent)).collect();
    gone.sort_unstable_by(|a, b| b.cmp(a));
    for (from, at) in gone {
        let mut sends = p.sends(from);
        sends.remove(at);
        changes.push(format!("removed send To {} of {}", name(p, id), name(p, from)));
        PartChange::Sends(sends).set_routed(p, from).map_err(LineError::at(0))?;
    }
    Ok(())
}

/// The error of a VCA that would control the part `member`, when it is a
/// VCA too.
fn check_member(p: &Project, member: Id, line: u32) -> Result<(), LineError> {
    if p.part(member).and_then(|t| t.role()) == Some(Role::Vca) {
        return Err(LineError { line, message: format!("a VCA controls strips and buses, not the VCA {}", name(p, member)) });
    }
    Ok(())
}

fn vcas(p: &mut Project, id: Id, asked: &[Lined<Id>], changes: &mut Vec<String>) -> Result<(), LineError> {
    let now: Vec<Id> = p.part(id).map(|t| t.vcas().collect()).unwrap_or_default();
    for vca in asked.iter().filter(|vca| !now.contains(&vca.value)) {
        if p.part(vca.value).and_then(|t| t.role()) != Some(Role::Vca) {
            return Err(LineError { line: vca.line, message: format!("{} is not a VCA", name(p, vca.value)) });
        }
        check_member(p, id, vca.line)?;
        changes.push(format!("under VCA {}", name(p, vca.value)));
        p.part_in(id).and_then(|t| t.add_vca(NodeId::new(vca.value))).map_err(LineError::at(vca.line))?;
    }
    for vca in now.into_iter().filter(|vca| !asked.iter().any(|asked| asked.value == *vca)) {
        changes.push(format!("out of VCA {}", name(p, vca)));
        p.part_in(id).map_err(LineError::at(0))?.remove_vca(NodeId::new(vca));
    }
    Ok(())
}

fn members(p: &mut Project, id: Id, asked: &[Lined<Id>], changes: &mut Vec<String>) -> Result<(), LineError> {
    let now: Vec<Id> = p.all_parts().filter(|t| t.vcas().any(|vca| vca == id)).map(|t| t.id()).collect();
    if !asked.is_empty() && p.part(id).and_then(|t| t.role()) != Some(Role::Vca) {
        return Err(LineError { line: asked[0].line, message: format!("{} is not a VCA: it controls no part", name(p, id)) });
    }
    for member in asked.iter().filter(|member| !now.contains(&member.value)) {
        check_member(p, member.value, member.line)?;
        changes.push(format!("{} under VCA {}", name(p, member.value), name(p, id)));
        p.part_in(member.value).and_then(|t| t.add_vca(NodeId::new(id))).map_err(LineError::at(member.line))?;
    }
    for member in now.into_iter().filter(|member| !asked.iter().any(|asked| asked.value == *member)) {
        changes.push(format!("{} out of VCA {}", name(p, member), name(p, id)));
        p.part_in(member).map_err(LineError::at(0))?.remove_vca(NodeId::new(id));
    }
    Ok(())
}
