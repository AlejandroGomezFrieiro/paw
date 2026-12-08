//! What the row of a group shows over its timeline, as `group_overview`
//! of `runtime/lua/paw/views/arrange.tl` draws it: on its first line the
//! overview `━` where a part inside it has clips, and on the other lines
//! of a folded group a line for each member, its clips and its name.

use std::hash::{Hash, Hasher};

use rustc_hash::FxHasher;

use super::body::Timeline;
use super::canvas::{Area, Canvas};
use super::clip::{self, Repeat, Timed};
use super::{Decline, GROUP_DEPTH, Look, hue, is_group};
use crate::model::{ClipContent, Id, Part, Project};
use crate::session::Session;

/// The members of `group`, in the order of the parts.
fn members(project: &Project, group: Id) -> impl Iterator<Item = &Part> {
    project.parts.iter().filter(move |part| part.parent == Some(group)).map(AsRef::as_ref)
}

/// Every part inside `group`, down to `depth` groups more: each member,
/// then the parts inside it. The depth ends a cycle of parents that a
/// file brought in.
fn inside(project: &Project, group: Id, out: &mut Vec<Id>, depth: usize) {
    for member in members(project, group) {
        out.push(member.id());
        if is_group(member) && depth > 0 {
            inside(project, member.id(), out, depth - 1);
        }
    }
}

/// A hash of what the row of `group` shows of the parts inside it: their
/// ids and the revisions of their data.
pub(super) fn stamp(session: &Session, group: Id) -> u64 {
    let mut parts = Vec::new();
    inside(&session.doc.project, group, &mut parts, GROUP_DEPTH);
    let mut hash = FxHasher::default();
    for id in parts {
        (id, session.doc.revisions.of(id)).hash(&mut hash);
    }
    hash.finish()
}

/// The columns from and up to which each clip of `part` in view is,
/// between the beats `from` and `to` when they are given.
fn clip_columns(part: &Part, timeline: &Timeline, span: Option<(f64, f64)>) -> Vec<(i32, i32)> {
    let axis = timeline.axis;
    let w = i32::from(timeline.width);
    let (mut first, mut last) = (axis.left, axis.beat_of(f64::from(w)));
    if let Some((from, to)) = span {
        (first, last) = (first.max(from), last.min(to));
    }
    if last <= first {
        return Vec::new();
    }
    Session::clips_in(part, Some((first, last)))
        .into_iter()
        .filter_map(|clip| {
            let (a, b) = (clip.start.max(first), (clip.start + clip.length).min(last));
            let (x0, x1) = (axis.x_of(a).max(0), axis.x_of(b).min(w));
            (x1 > x0).then_some((x0, x1))
        })
        .collect()
}

/// The columns where a part inside `group` has clips in view.
fn group_columns(project: &Project, group: Id, timeline: &Timeline) -> Vec<(i32, i32)> {
    let mut parts = Vec::new();
    inside(project, group, &mut parts, GROUP_DEPTH);
    parts.iter().filter_map(|&id| project.part(id)).flat_map(|part| clip_columns(part, timeline, None)).collect()
}

/// The overview on line `y` over the spans of columns `spans`.
fn overview(canvas: &mut Canvas, area: Area, y: i32, spans: &[(i32, i32)], style: &str, look: &Look) {
    for &(x0, x1) in spans {
        let count = usize::try_from(x1 - x0).unwrap_or(0);
        canvas.text(area, x0, y, &look.overview.repeat(count), style);
    }
}

/// The notes of `clip` in one line `width` columns wide: none for a clip
/// with no notes.
///
/// # Errors
///
/// The clip is a sound, or of a kind of an extension.
fn notes_line(clip: &crate::model::Clip, width: i32, timeline: &Timeline, look: &Look) -> Result<Option<String>, Decline> {
    match &clip.content {
        ClipContent::Midi { notes, .. } if !notes.is_empty() => {
            let repeat = clip.loop_length.map(|length| Repeat { start: clip.loop_start, length }).filter(|_| clip.looped);
            let notes = notes.iter().map(|n| Timed { start: n.start, length: n.length, value: f64::from(n.pitch) }).collect();
            let axis = timeline.axis;
            let rows = clip::miniroll(&clip::sounding(notes, repeat, clip.length), width, 1, axis.phase_at(clip.start), axis.zoom, look);
            Ok(rows.into_iter().next())
        }
        ClipContent::Midi { .. } | ClipContent::Nest { .. } => Ok(None),
        ClipContent::Audio { .. } => Err(Decline::GroupSound),
        ClipContent::Custom(_) => Err(Decline::ClipKind),
    }
}

/// Whether the painter can draw the lines of the members of the folded
/// group `group`.
///
/// # Errors
///
/// A member has a clip in view that is a sound or of a kind of an
/// extension.
pub(super) fn check(project: &Project, group: Id, timeline: &Timeline, look: &Look) -> Result<(), Decline> {
    for member in members(project, group).filter(|member| !is_group(member)) {
        for clip in Session::clips_in(member, Some((timeline.axis.left, timeline.axis.beat_of(f64::from(timeline.width))))) {
            notes_line(clip, 1, timeline, look)?;
        }
    }
    Ok(())
}

/// The line of the member `member` of a folded group on line `y`: its
/// clips, then its name from the second column.
fn member_line(canvas: &mut Canvas, area: Area, y: i32, project: &Project, member: &Part, timeline: &Timeline, look: &Look) {
    let colour = look.colour(project, member).to_owned();
    let (fg, title) = (hue("fg", &colour), hue("title", &colour));
    if is_group(member) {
        overview(canvas, area, y, &group_columns(project, member.id(), timeline), &fg, look);
    } else {
        let axis = timeline.axis;
        for clip in Session::clips_in(member, Some((axis.left, axis.beat_of(f64::from(timeline.width))))) {
            let finish = clip.start + clip.length;
            let x0 = axis.x_of(clip.start);
            let x1 = (x0 + 1).max(axis.x_of(finish));
            match notes_line(clip, x1 - x0, timeline, look).ok().flatten() {
                Some(line) => canvas.text(area, x0, y, &line, fg.as_str()),
                None => overview(canvas, area, y, &clip_columns(member, timeline, Some((clip.start, finish))), &fg, look),
            }
        }
    }
    canvas.text(area, 1, y, &format!("{} ", member.name), title.as_str());
}

/// Draw on the timeline of the group `group` what it shows of its parts: the overview on its first line, and when it is
/// folded a line for each member, with `+2 more` on its last line when
/// they do not fit.
pub(super) fn paint(canvas: &mut Canvas, area: Area, project: &Project, group: Id, folded: bool, timeline: &Timeline, look: &Look) {
    let Some(part) = project.part(group) else { return };
    let colour = look.colour(project, part);
    let list: Vec<&Part> = members(project, group).collect();
    if list.is_empty() {
        return;
    }
    overview(canvas, area, 0, &group_columns(project, group, timeline), &hue("fg", colour), look);
    if !folded {
        return;
    }
    let lines = area.clip.h - 1;
    let count = i32::try_from(list.len()).unwrap_or(i32::MAX);
    let shown = if count > lines { lines - 1 } else { count };
    for (y, member) in (1..=shown).zip(&list) {
        member_line(canvas, area, y, project, member, timeline, look);
    }
    if shown < count && lines > 0 {
        canvas.text(area, 1, lines, &format!("+{} more", count - shown), "Faint");
    }
}
