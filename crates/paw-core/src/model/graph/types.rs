//! The types at the ports of the mix (ADR 0028): a lane gives the stream
//! of its clip kind with the properties of the lane, and a strip, a bus or
//! a master takes and gives audio with its count of channels. A feed
//! between two types that differ gets a built-in live converter, or paw
//! refuses it with a message that names the missing property.
//!
//! Each way to make a feed reaches [`Project::check_feed`] (an output or
//! a send) or [`Project::check_types_of`] (a change of the channels of a
//! head or of the properties of a lane), so the refusal is the same for
//! the keys, the text of a part graph, `paw.graph` and an import.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Result, bail};
use paw_types::kinds::{ClipFamily, KindId};
use paw_types::stream::{Join, StreamType};

use super::{Body, Routes};
use crate::model::{ClipLane, Id, Part, Project};

/// The stream that the clips of each kind give to their lane, as the
/// kinds of clip that `paw.kinds` defines give it.
#[derive(Clone, Debug, Default)]
pub(crate) struct ClipStreams(BTreeMap<String, String>);

impl ClipStreams {
    /// The streams of the clip kinds `kinds`, by kind.
    pub(crate) fn new(kinds: impl IntoIterator<Item = (String, String)>) -> Self {
        Self(kinds.into_iter().collect())
    }

    /// The stream that the clips of `kind` give. A kind that is not
    /// defined gives the stream of the built-in kind of its name, and else
    /// a stream of its own name.
    pub(crate) fn of<'a>(&'a self, kind: &'a KindId<ClipFamily>) -> &'a str {
        self.0.get(kind.as_str()).map_or_else(
            || match kind.as_str() {
                "nest" => "audio",
                other => other,
            },
            String::as_str,
        )
    }

    /// The type of the stream that `lane` gives: the stream of its clip
    /// kind with the properties of the lane.
    pub(crate) fn lane_type(&self, lane: &ClipLane) -> Option<StreamType> {
        let base = self.of(&lane.kind).parse().ok()?;
        Some(StreamType { base, props: lane.props.clone() })
    }
}

/// The type of the sound that the head of `part` takes and gives, or
/// `None` when it has no sound: a VCA or a folder.
fn head_type(part: &Part) -> Option<StreamType> {
    let body = &part.head()?.body;
    matches!(body, Body::Strip(_) | Body::Bus(_) | Body::Master(_)).then(|| part.channels().audio())
}

/// Whether `now` takes and gives what `was` did: the same id, group,
/// place, wires, send nodes and type of head, and lanes of the same kinds
/// and properties.
fn same_feeds(now: &Part, was: &Part) -> bool {
    let same_graph = Arc::ptr_eq(&now.graph, &was.graph)
        || (head_type(now) == head_type(was)
            && now.graph.wires == was.graph.wires
            && now.send_nodes().map(|(id, _)| id).eq(was.send_nodes().map(|(id, _)| id)));
    let same_lanes = now.clip_lanes().count() == was.clip_lanes().count()
        && now.clip_lanes().zip(was.clip_lanes()).all(|(a, b)| a.kind == b.kind && a.props == b.props);
    now.id() == was.id() && now.parent == was.parent && now.nest == was.nest && same_graph && same_lanes
}

/// The refusal of `join`, with the names of the two ends.
fn refusal(join: Join, from: &str, to: &str) -> Result<()> {
    match join {
        Join::Same | Join::Convert(_) => Ok(()),
        Join::Gap(gap) => bail!("{}", gap.message(from, to)),
    }
}

impl Project {
    /// How the sound of the head of part `from` joins the head of part
    /// `to`: `None` when one of them has no sound.
    pub(crate) fn feed_join(&self, from: Id, to: Id) -> Option<Join> {
        let given = head_type(self.part(from)?)?;
        let wanted = head_type(self.part(to)?)?;
        Some(given.join(&wanted))
    }

    /// The sound of part `from` may play into part `to`: their types
    /// agree, or a converter joins them.
    pub(crate) fn check_feed_type(&self, from: Id, to: Id) -> Result<()> {
        let (Some(join), Some(source), Some(target)) = (self.feed_join(from, to), self.part(from), self.part(to)) else {
            return Ok(());
        };
        refusal(join, &source.name, &target.name)
    }

    /// How the lane `lane` of part `part` joins the head of its part:
    /// `None` when the head does not sum the stream of the lane.
    pub(crate) fn lane_join(part: &Part, lane: &ClipLane, streams: &ClipStreams) -> Option<Join> {
        let given = streams.lane_type(lane)?;
        let wanted = head_type(part)?;
        (given.base == wanted.base).then(|| given.join(&wanted))
    }

    /// The part that the head of part `id` plays into, the root of its
    /// place included: `None` for a root, which plays into no head.
    fn feed_of(&self, routes: &Routes, id: Id) -> Option<Id> {
        (!self.is_root(id)).then(|| self.output_with(routes, id).unwrap_or_else(|| self.root_of(id)))
    }

    /// Whether an edit from `before` can change a feed or the type at one
    /// of its ends: a part comes or goes, or a part that changed has other
    /// wires, send nodes, channels or role of its head, group, place, or
    /// lanes of other kinds or properties. A part that an edit did not touch
    /// is the same `Arc`, and a note, a clip, a fader or a value of a device
    /// changes none of these. So the cost is a pointer for each part and a
    /// look at the wires and lanes of each part that changed. It never
    /// grows with the count of notes.
    pub(crate) fn feeds_may_change_since(&self, before: &Project) -> bool {
        let masters = |project: &Project| project.nests.values().map(|nest| nest.master).collect::<Vec<_>>();
        self.parts.len() != before.parts.len()
            || masters(self) != masters(before)
            || !self.all_parts().zip(before.all_parts()).all(|(now, was)| Arc::ptr_eq(now, was) || same_feeds(now, was))
    }

    /// Give a new part `id` the channels of the part that it plays into,
    /// when no converter joins its own channels to them: a part made in a
    /// subproject of six channels has six.
    pub(crate) fn take_channels_of_output(&mut self, id: Id) {
        let to = self.output_or_root(id);
        if let (Some(Join::Gap(_)), Some(channels)) = (self.feed_join(id, to), self.part(to).map(|t| t.channels()))
            && let Some(part) = self.part_mut(id)
        {
            part.set_channels(channels);
        }
    }

    /// Each feed that touches part `id` joins: its lanes into its head,
    /// the parts and sends that play into it (the default output into a
    /// group or a master included), and its own output and sends.
    pub(crate) fn check_types_of(&self, id: Id, streams: &ClipStreams) -> Result<()> {
        let Some(part) = self.part(id) else { return Ok(()) };
        self.check_lanes(part, streams)?;
        let routes = Routes::of(self);
        for from in self.all_parts().filter(|t| t.id() != id) {
            if self.feed_of(&routes, from.id()) == Some(id) || routes.sends(from).iter().any(|send| send.target == id) {
                self.check_feed_type(from.id(), id)?;
            }
        }
        self.check_feeds_from(&routes, part)
    }

    /// Each feed of the project joins: the lanes of each part into its
    /// head, and the output and sends of each part.
    pub(crate) fn check_all_types(&self, streams: &ClipStreams) -> Result<()> {
        let routes = Routes::of(self);
        for part in self.all_parts() {
            self.check_lanes(part, streams)?;
            self.check_feeds_from(&routes, part)?;
        }
        Ok(())
    }

    /// The lanes of `part` join its head.
    fn check_lanes(&self, part: &Part, streams: &ClipStreams) -> Result<()> {
        for lane in part.clip_lanes() {
            if let Some(join) = Self::lane_join(part, lane, streams) {
                refusal(join, &format!("\"{}\"", lane.name), &part.name)?;
            }
        }
        Ok(())
    }

    /// The output and the sends of `part` join their targets.
    fn check_feeds_from(&self, routes: &Routes, part: &Part) -> Result<()> {
        if let Some(to) = self.feed_of(routes, part.id()) {
            self.check_feed_type(part.id(), to)?;
        }
        for send in routes.sends(part) {
            self.check_feed_type(part.id(), send.target)?;
        }
        Ok(())
    }

    /// [`Self::check_types_of`] on a copy of the project after `change`
    /// of part `id`, so that a refused change touches nothing.
    pub(crate) fn check_types_after(&self, id: Id, streams: &ClipStreams, change: impl FnOnce(&mut Part) -> Result<()>) -> Result<()> {
        let mut after = self.clone();
        change(after.part_in(id)?)?;
        after.check_types_of(id, streams)
    }
}
