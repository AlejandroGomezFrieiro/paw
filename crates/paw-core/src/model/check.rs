//! The checks of a project as it is read: the ranges of numbers, the ids,
//! the routing loops, and the times that a clip holds.

use super::{
    Clip, ClipContent, Id, IdKind, Lane, LaneBase, NestId, Note, Part, Project, SendParam, Target,
    graph, nest,
};

/// What the user does with a file that an older paw saved.
pub(crate) const OLDER_FILE_FIX: &str = "open it with the paw that saved it, save it, and open it here again";

/// The shortest loop of a clip, in beats or seconds. A loop under it is
/// refused when it is set and when a project is read.
pub(crate) const MIN_LOOP_LENGTH: f64 = 1e-6;

/// The loop length `length` of a clip, when it is a number that a clip can
/// repeat: from [`MIN_LOOP_LENGTH`] to 10^9.
pub(crate) fn check_loop_length(length: f64) -> anyhow::Result<f64> {
    check_range("loop_length", length, MIN_LOOP_LENGTH, 1e9)?;
    Ok(length)
}

/// The furthest from a clip's start, either way, that its notes and
/// controller moves go, and the longest a clip is, in beats: about 139 hours
/// at 120 BPM. A clip file writes a gap as one 4-byte Delta Clockstamp for
/// each 17 beats, so in this range the file of a clip holds at most about
/// 120 000 clockstamps, and its ticks are far from an overflow.
pub(crate) const MAX_BEATS: f64 = 1e6;

/// Whether `beat` is a time that a clip holds: a number within
/// [`MAX_BEATS`] of the clip's start, either way. NaN is in no range.
pub(super) fn in_clip_range(beat: f64) -> bool {
    (-MAX_BEATS..=MAX_BEATS).contains(&beat)
}

/// An error unless `beat` is a time that a clip holds (see
/// [`MAX_BEATS`]). `what` names the time in the message.
pub(crate) fn check_clip_beat(what: &str, beat: f64) -> anyhow::Result<()> {
    if !in_clip_range(beat) {
        anyhow::bail!(
            "{what} is at beat {beat}, too far for a clip: a clip holds times up to a million beats from its start"
        );
    }
    Ok(())
}

/// Notes that the engine plays and a clip file holds: a finite start, a
/// length above 0, a start and an end within [`MAX_BEATS`] of the clip's
/// start, and a pitch and a velocity of at most 127.
pub(crate) fn check_notes<'a>(notes: impl IntoIterator<Item = &'a Note>) -> anyhow::Result<()> {
    for n in notes {
        if !n.start.is_finite() || !n.length.is_finite() || n.length <= 0.0 {
            anyhow::bail!(
                "a note needs a finite start and a length above 0, not start {} length {}",
                n.start,
                n.length
            );
        }
        check_clip_beat("a note", n.start)?;
        check_clip_beat("the end of a note", n.start + n.length)?;
        if n.pitch > 127 || n.velocity.0 > 127 {
            anyhow::bail!(
                "a note's pitch and velocity go up to 127, not pitch {} velocity {}",
                n.pitch,
                n.velocity.0
            );
        }
    }
    Ok(())
}

impl Project {
    /// Check what a project file holds against what the editing calls allow,
    /// so that a damaged or hand-made file cannot load into a state the rest
    /// of the program does not expect: a tempo of 0 (renders that never
    /// end), two things with one id, routing loops, numbers out of range.
    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        self.check_tempo_and_signature()?;
        self.check_master_and_ids()?;
        let parts: std::collections::HashMap<Id, &Part> =
            self.all_parts().map(|t| (t.id, &**t)).collect();
        let routes = graph::Routes::of(self);
        for t in self.all_parts() {
            check_part(t, &parts, &routes, self.master.id)?;
            t.check_lanes()?;
            for clip in t.clips.iter().chain(&t.cues) {
                if let Some(takes) = &clip.takes {
                    anyhow::Context::with_context(takes.check(clip.content.kind()), || format!("the takes of clip {}", clip.name))?;
                }
            }
        }
        self.check_routing_loops(&parts)?;
        self.check_links()?;
        self.check_linked_racks()?;
        self.check_markings()?;
        nest::check(self)
    }

    /// Each linked rack in a chain names a definition of the project.
    fn check_linked_racks(&self) -> anyhow::Result<()> {
        for (owner, chain) in self.chains() {
            for (split, of) in chain.root.linked().into_iter().map(|(split, link)| (split, link.of)) {
                if self.rack(of).is_none() {
                    let name = self.owner(owner).map_or("?", |t| t.name.as_str());
                    anyhow::bail!(
                        "the part {name} links the rack {of} in its split {split}, which the project does not have: look in the racks.json of the song folder that the part came from"
                    );
                }
            }
        }
        Ok(())
    }

    /// The tempo, the tempo changes and the time signatures are in range.
    fn check_tempo_and_signature(&self) -> anyhow::Result<()> {
        check_range("the tempo", self.tempo, 1.0, 999.0)?;
        for c in &self.tempo_changes {
            check_range("a tempo change's tempo", c.bpm, 1.0, 999.0)?;
            check_range("a tempo change's beat", c.beat, 0.0, 1e9)?;
        }
        for c in &self.sig_changes {
            check_range("a signature change's beat", c.beat, 0.0, 1e9)?;
            check_range("a signature's numerator", c.num as f64, 1.0, 64.0)?;
            check_range("a signature's denominator", c.den as f64, 1.0, 64.0)?;
        }
        check_range(
            "the time signature's numerator",
            self.sig_num as f64,
            1.0,
            64.0,
        )?;
        check_range(
            "the time signature's denominator",
            self.sig_den as f64,
            1.0,
            64.0,
        )?;
        if let Some(rate) = self.frame_rate {
            check_range("the frame rate", rate, MIN_FRAME_RATE, MAX_FRAME_RATE)?;
        }
        Ok(())
    }

    /// The master has no output and no sends, and no two things have one id.
    fn check_master_and_ids(&self) -> anyhow::Result<()> {
        use anyhow::bail;
        if graph::Routes::of(self).output_wire(self.master.id).is_some() || self.master.send_nodes().next().is_some() {
            bail!("the master part must have no output or sends");
        }
        let mut ids = std::collections::HashSet::new();
        let mut twice = None;
        for t in self.all_parts() {
            t.ids(&mut |field, id| {
                if !field.own {
                    return;
                }
                let lane_on_nest = matches!(field.kind, IdKind::ClipLane | IdKind::Take) && self.nests.contains_key(&NestId(id));
                if !ids.insert(id) || lane_on_nest {
                    twice.get_or_insert(id);
                }
            });
        }
        if let Some(id) = twice {
            bail!("id {id} is used twice");
        }
        Ok(())
    }

    /// Routing must not go round in a circle: a depth-first walk along
    /// outputs and sends that never comes back to a part on its own path.
    fn check_routing_loops(
        &self,
        parts: &std::collections::HashMap<Id, &Part>,
    ) -> anyhow::Result<()> {
        use anyhow::bail;
        let feeds = self.feeds();
        let mut state: std::collections::HashMap<Id, u8> = std::collections::HashMap::new();
        for start in &self.parts {
            if state.contains_key(&start.id) {
                continue;
            }
            let mut stack: Vec<(Id, usize)> = vec![(start.id, 0)];
            state.insert(start.id, 1);
            while let Some(&mut (id, ref mut next)) = stack.last_mut() {
                let t = parts[&id];
                let targets = feeds.get(&id).map_or(&[][..], Vec::as_slice);
                match targets.get(*next) {
                    Some(&to) => {
                        *next += 1;
                        match state.get(&to) {
                            Some(1) => bail!("part {} ({}) is routed in a loop", t.id, t.name),
                            Some(_) => {}
                            None => {
                                state.insert(to, 1);
                                stack.push((to, 0));
                            }
                        }
                    }
                    None => {
                        state.insert(id, 2);
                        stack.pop();
                    }
                }
            }
        }
        Ok(())
    }
}

/// The frame rates that a project takes, in frames per second.
pub(crate) const MIN_FRAME_RATE: f64 = 1.0;
pub(crate) const MAX_FRAME_RATE: f64 = 1000.0;

fn check_range(what: &str, v: f64, lo: f64, hi: f64) -> anyhow::Result<()> {
    if !(lo..=hi).contains(&v) {
        anyhow::bail!("{what} is {v}, which is outside {lo} to {hi}");
    }
    Ok(())
}

/// One part: its levels, routing, devices, clips and lanes.
fn check_part(t: &Part, parts: &std::collections::HashMap<Id, &Part>, routes: &graph::Routes, master: Id) -> anyhow::Result<()> {
    use anyhow::bail;
    let name = format!("part {} ({})", t.id, t.name);
    check_range(&format!("the volume of {name}"), t.volume(), -120.0, 24.0)?;
    check_range(&format!("the pan of {name}"), t.pan(), -1.0, 1.0)?;
    let sends = routes.sends(t);
    let output = routes.output_wire(t.id).filter(|o| *o == t.id || !parts.contains_key(o));
    if let Some(target) = output.iter().chain(sends.iter().map(|s| &s.target).filter(|s| **s == master || **s == t.id)).next() {
        bail!("{name} is routed to part {target}, which it cannot be");
    }
    if let Some(wire) = t.graph.wires.iter().find(|w| !t.graph.owns(&w.to)) {
        bail!("{name} keeps a wire that ends in another part: {wire:?}");
    }
    if let Some(group) = t.parent.filter(|g| !parts.contains_key(g)) {
        bail!("{name} is in the group {group}, which the project does not have");
    }
    for d in t.devices() {
        let mut heard = d.sidechain.iter().chain(d.outputs.values());
        if let Some(other) = heard.find(|p| !parts.contains_key(p)) {
            bail!("device {} of {name} is routed to part {other}, which the project does not have", d.id);
        }
    }
    for s in &sends {
        check_range(&format!("a send level of {name}"), s.level, -120.0, 24.0)?;
    }
    for d in t.devices() {
        if let Some((key, v)) = d.params.iter().find(|(_, v)| !v.is_finite()) {
            bail!("parameter {key} of device {} is {v}", d.id);
        }
    }
    if t.cues.iter().any(|c| c.start != 0.0) {
        bail!("{name} has a clip off the timeline that does not start at 0");
    }
    for c in t.clips.iter().chain(&t.cues) {
        check_clip(c)?;
    }
    for l in t.curve_lanes() {
        check_lane(t, l)?;
    }
    let mut names = std::collections::HashSet::new();
    if let Some(twice) = t.curve_lanes().map(|l| l.name.as_str()).find(|n| !names.insert(*n)) {
        anyhow::bail!("{name} has two lanes named \"{twice}\"");
    }
    if let Some(wire) = t.graph.lane_wires.iter().find(|w| t.curve_lane(w.lane).is_none()) {
        anyhow::bail!("{name} has a wire from lane {}, which it does not have", wire.lane);
    }
    Ok(())
}

/// One clip: its place, its content and its loop.
fn check_clip(c: &Clip) -> anyhow::Result<()> {
    use anyhow::{Context, bail};
    if !c.start.is_finite() || c.start < 0.0 || !c.length.is_finite() || c.length <= 0.0 {
        bail!(
            "clip {} starts at {} and is {} long: it needs a start of at least 0 and a length above 0",
            c.id,
            c.start,
            c.length
        );
    }
    check_clip_beat(&format!("the end of clip {}", c.id), c.length)?;
    match &c.content {
        ClipContent::Midi { notes, controls } => {
            if let Some((control, problem)) = controls
                .iter()
                .find_map(|c| c.problem().map(|problem| (c, problem)))
            {
                bail!(
                    "clip {} holds a controller move {control:?}: {problem}",
                    c.id
                );
            }
            check_notes(notes.iter()).with_context(|| format!("clip {}", c.id))?;
        }
        ClipContent::Audio { offset, gain, .. } => {
            if !offset.is_finite() || *offset < 0.0 {
                bail!("audio clip {} has offset {offset}", c.id);
            }
            check_range(&format!("the gain of clip {}", c.id), *gain, -120.0, 24.0)?;
            let (lo, hi) = super::RATIO_RANGE;
            check_range(&format!("the stretch of clip {}", c.id), c.stretch.0, lo, hi)?;
            let most = super::PITCH_RANGE;
            check_range(&format!("the pitch of clip {}", c.id), c.pitch, -most, most)?;
            if let Some(bpm) = c.source_tempo {
                check_range(&format!("the tempo of clip {}", c.id), bpm, 1.0, 999.0)?;
            }
            let finite = c
                .warp
                .iter()
                .all(|m| m.source.is_finite() && m.target.is_finite());
            let ordered = c
                .warp
                .windows(2)
                .all(|w| w[1].source > w[0].source && w[1].target > w[0].target);
            if !finite || !ordered {
                bail!("the warp markers of clip {} are out of order", c.id);
            }
        }
        ClipContent::Custom(custom) => {
            if !custom.offset.is_finite() {
                bail!("{} clip {} has offset {}", custom.kind, c.id, custom.offset);
            }
        }
        ClipContent::Nest { offset, .. } => {
            if !offset.is_finite() || *offset < 0.0 {
                bail!("subproject clip {} has offset {offset}", c.id);
            }
        }
    }
    if let Some(length) = c.loop_length {
        check_loop_length(length).with_context(|| format!("clip {}", c.id))?;
    }
    let what = format!("the loop start of clip {}", c.id);
    check_range(&what, c.loop_start, -1e9, 1e9)
}

/// One curve or state lane of part `t`: its points, its shapes, and the
/// target of its wire. A lane with no wire moves nothing.
fn check_lane(t: &Part, l: &Lane) -> anyhow::Result<()> {
    use anyhow::{Context, bail};
    if l.points
        .iter()
        .any(|(b, v)| !b.is_finite() || !v.is_finite() || *b < 0.0)
    {
        bail!(
            "automation lane {} has a point that is not a finite beat and value",
            l.id
        );
    }
    if l.shapes.iter().any(|s| !s.beat.is_finite() || !s.tension.is_finite()) {
        bail!("automation lane {} has a shape that is not at a finite beat", l.id);
    }
    let Some(end) = t.lane_end(l.id) else {
        return Ok(());
    };
    let target = t.target_at(end).with_context(|| {
        format!("automation lane {} has a wire to {}, which its part does not have", l.id, end.end.node().get())
    })?;
    if target.base() != l.base {
        bail!("automation lane {} is not of the kind of its wire", l.id);
    }
    let limits = match &target {
        Target::Volume | Target::Send { param: SendParam::Level, .. } => Some((-120.0, 24.0)),
        Target::Pan => Some((-1.0, 1.0)),
        Target::Send { param: SendParam::Mute, .. } | Target::Mute | Target::Macro { .. } => Some((0.0, 1.0)),
        Target::Param { .. } => None,
        Target::State { .. } => Some((0.0, l.states.len().saturating_sub(1) as f64)),
    };
    if let Some((lo, hi)) = limits {
        for (_, v) in &l.points {
            check_range(&format!("a point of automation lane {}", l.id), *v, lo, hi)?;
        }
    }
    if l.base == LaneBase::State && !l.points.is_empty() && l.states.is_empty() {
        bail!("state lane {} has points but no states", l.id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_length_under_the_floor_is_refused_with_its_name() {
        for bad in [1e-300, 1e-9, 9.9e-7, 0.0, -1.0, f64::NAN, 1e10] {
            let error = check_loop_length(bad).unwrap_err().to_string();
            assert!(error.starts_with("loop_length is"), "{bad}: {error}");
        }
        assert_eq!(check_loop_length(MIN_LOOP_LENGTH).unwrap(), MIN_LOOP_LENGTH);
    }
}
