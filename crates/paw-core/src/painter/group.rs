//! What the row of a group shows over its timeline, as `group_overview`
//! of `runtime/lua/paw/views/arrange.tl` draws it: on its first line the
//! overview `━` where a part inside it has clips, and on the other lines
//! of a folded group a line for each member, its clips and its name.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use rustc_hash::FxHasher;

use super::body::Timeline;
use super::canvas::{Area, Canvas};
use super::clip::{self, Repeat, Timed};
use super::time::TimeAxis;
use super::wave;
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

/// The columns from and up to which each clip of `part` is in the first
/// `w` columns of `axis`, between the beats `from` and `to` when they are
/// given: one span for
/// each piece of a clip that the time folds leave.
pub(super) fn clip_columns(part: &Part, axis: TimeAxis<'_>, w: i32, span: Option<(f64, f64)>) -> Vec<(i32, i32)> {
    let (mut first, mut last) = (axis.left(), axis.beat_of(f64::from(w)));
    if let Some((from, to)) = span {
        (first, last) = (first.max(from), last.min(to));
    }
    if last <= first {
        return Vec::new();
    }
    Session::clips_in(part, Some((first, last)))
        .into_iter()
        .flat_map(|clip| axis.unfolded(clip.start.max(first), (clip.start + clip.length).min(last)))
        .filter_map(|(a, b)| {
            let (x0, x1) = (axis.x_of(a).max(0), axis.x_of(b).min(w));
            (x1 > x0).then_some((x0, x1))
        })
        .collect()
}

/// The columns where a part inside `group` has clips in view.
fn group_columns(project: &Project, group: Id, timeline: &Timeline) -> Vec<(i32, i32)> {
    let mut parts = Vec::new();
    inside(project, group, &mut parts, GROUP_DEPTH);
    parts.iter().filter_map(|&id| project.part(id)).flat_map(|part| clip_columns(part, timeline.axis, i32::from(timeline.width), None)).collect()
}

/// The overview on line `y` over the spans of columns `spans`.
fn overview(canvas: &mut Canvas, area: Area, y: i32, spans: &[(i32, i32)], style: &str, look: &Look) {
    for &(x0, x1) in spans {
        let count = usize::try_from(x1 - x0).unwrap_or(0);
        canvas.text(area, x0, y, &look.overview.repeat(count), style);
    }
}

/// The waveform of each sound of the members of a folded group in one
/// line, by the id of its clip, which `sounds` reads before the row is
/// drawn.
pub(super) type Sounds = HashMap<Id, String>;

/// The notes of `clip` in one line `width` columns wide, or its waveform
/// from `sounds`: none for a clip with no notes.
///
/// # Errors
///
/// The clip is of a kind of an extension.
fn notes_line(clip: &crate::model::Clip, width: i32, timeline: &Timeline, look: &Look, sounds: &Sounds) -> Result<Option<String>, Decline> {
    match &clip.content {
        ClipContent::Midi { notes, .. } if !notes.is_empty() => {
            let repeat = clip.loop_length.map(|length| Repeat { start: clip.loop_start, length }).filter(|_| clip.looped);
            let notes = notes.iter().map(|n| Timed { start: n.start, length: n.length, value: f64::from(n.pitch) }).collect();
            let axis = timeline.axis;
            let rows = clip::miniroll(&clip::sounding(notes, repeat, clip.length), width, 1, axis.phase_at(clip.start), axis.zoom(), look);
            Ok(rows.into_iter().next())
        }
        ClipContent::Midi { .. } | ClipContent::Nest { .. } => Ok(None),
        ClipContent::Audio { .. } => Ok(sounds.get(&clip.id).cloned()),
        ClipContent::Custom(_) => Err(Decline::ClipKind),
    }
}

/// The members of the folded group `group` that a row `height` lines tall
/// draws: one line each under the overview, and when they do not fit the
/// last line holds `+2 more` in place of the last one that would fit.
fn drawn(project: &Project, group: Id, height: u16) -> Vec<&Part> {
    let list: Vec<&Part> = members(project, group).collect();
    let lines = i32::from(height) - 1;
    let count = i32::try_from(list.len()).unwrap_or(i32::MAX);
    let shown = if count > lines { lines - 1 } else { count };
    list.into_iter().take(usize::try_from(shown).unwrap_or(0)).collect()
}

/// The clips in view of the members of the folded group `group` that a
/// row `height` lines tall draws, and that are not groups.
fn member_clips<'a>(project: &'a Project, group: Id, timeline: &Timeline, height: u16) -> impl Iterator<Item = &'a crate::model::Clip> {
    let view = (timeline.axis.left(), timeline.axis.beat_of(f64::from(timeline.width)));
    drawn(project, group, height).into_iter().filter(|member| !is_group(member)).flat_map(move |member| Session::clips_in(member, Some(view))).map(AsRef::as_ref)
}

/// Whether the painter can draw the lines of the members of the folded
/// group `group` in a row `height` lines tall, and whether a line shows a
/// sound, whose file the row reads each time that it is drawn.
///
/// # Errors
///
/// A member has a clip in view of a kind of an extension.
pub(super) fn check(project: &Project, group: Id, timeline: &Timeline, look: &Look, height: u16) -> Result<bool, Decline> {
    let mut sound = false;
    for clip in member_clips(project, group, timeline, height) {
        notes_line(clip, 1, timeline, look, &Sounds::new())?;
        sound |= matches!(clip.content, ClipContent::Audio { .. });
    }
    Ok(sound)
}

/// The waveform of each sound in view of the members of the folded group
/// `group`, in one line from the peaks of its file, as `notes_line` of
/// `runtime/lua/paw/views/arrange_part.tl` gives it.
pub(super) fn sounds(session: &mut Session, group: Id, timeline: &Timeline, look: &Look, height: u16) -> Sounds {
    let axis = timeline.axis;
    let clips: Vec<(Id, f64, f64)> = member_clips(&session.doc.project, group, timeline, height)
        .filter(|clip| matches!(clip.content, ClipContent::Audio { .. }))
        .map(|clip| (clip.id, clip.start, clip.length))
        .collect();
    let mut out = Sounds::new();
    for (id, start, length) in clips {
        let x0 = axis.x_of(start);
        let width = (x0 + 1).max(axis.x_of(start + length)) - x0;
        let phase = axis.phase_at(start);
        let (from, to) = (axis.beats(-phase), axis.beats(f64::from(width) - phase));
        let peaks = session.clip_peaks(id, usize::try_from(width).unwrap_or(0) * 2, Some(from), Some(to)).unwrap_or_default();
        let line = wave::cells(&peaks, 1, look).into_iter().next().unwrap_or_default();
        out.insert(id, line.into_iter().map(|(glyph, _)| glyph).collect());
    }
    out
}

/// What the lines of the members of a folded group are drawn from: the
/// project, the timeline, the look and the waveforms of the sounds.
struct Lines<'a> {
    project: &'a Project,
    timeline: &'a Timeline<'a>,
    look: &'a Look,
    sounds: &'a Sounds,
}

impl Lines<'_> {
    /// The line of the member `member` of a folded group on line `y`: its
    /// clips, then its name from the second column.
    fn member(&self, canvas: &mut Canvas, area: Area, y: i32, member: &Part) {
        let Self { project, timeline, look, sounds } = *self;
        let colour = look.colour(project, member).to_owned();
        let (fg, title) = (hue("fg", &colour), hue("title", &colour));
        if is_group(member) {
            overview(canvas, area, y, &group_columns(project, member.id(), timeline), &fg, look);
        } else {
            let axis = timeline.axis;
            for clip in Session::clips_in(member, Some((axis.left(), axis.beat_of(f64::from(timeline.width))))) {
                let finish = clip.start + clip.length;
                let x0 = axis.x_of(clip.start);
                let x1 = (x0 + 1).max(axis.x_of(finish));
                let whole = axis.unfolded(clip.start, finish).len() == 1;
                match notes_line(clip, x1 - x0, timeline, look, sounds).ok().flatten().filter(|_| whole) {
                    Some(line) => canvas.text(area, x0, y, &line, fg.as_str()),
                    None => overview(canvas, area, y, &clip_columns(member, timeline.axis, i32::from(timeline.width), Some((clip.start, finish))), &fg, look),
                }
            }
        }
        canvas.text(area, 1, y, &format!("{} ", member.name), title.as_str());
    }
}

/// Draw on the timeline of the group `group` what it shows of its parts: the overview on its first line, and when it is
/// folded a line for each member, with `+2 more` on its last line when
/// they do not fit. `folded` has the waveforms of the sounds of the
/// members of a folded group, and is none for a group that is open.
pub(super) fn paint(canvas: &mut Canvas, area: Area, project: &Project, group: Id, folded: Option<&Sounds>, timeline: &Timeline, look: &Look) {
    let Some(part) = project.part(group) else { return };
    let colour = look.colour(project, part);
    let list: Vec<&Part> = members(project, group).collect();
    if list.is_empty() {
        return;
    }
    overview(canvas, area, 0, &group_columns(project, group, timeline), &hue("fg", colour), look);
    let Some(sounds) = folded else { return };
    let lines_of = Lines { project, timeline, look, sounds };
    let lines = area.clip.h - 1;
    let count = i32::try_from(list.len()).unwrap_or(i32::MAX);
    let drawn = drawn(project, group, u16::try_from(area.clip.h).unwrap_or(0));
    for (y, member) in (1..).zip(&drawn) {
        lines_of.member(canvas, area, y, member);
    }
    let shown = i32::try_from(drawn.len()).unwrap_or(0);
    if shown < count && lines > 0 {
        canvas.text(area, 1, lines, &format!("+{} more", count - shown), "Faint");
    }
}
