//! The rows of the clip lanes and the take lanes of a part. A clip lane
//! (`view:draw_source_row` of `runtime/lua/paw/views/arrange.tl`) shows the
//! clips of the take that plays on it. A take lane
//! (`runtime/lua/paw/views/arrange_takes.tl`) shows one take of each clip
//! that has that many.

use std::rc::Rc;
use std::sync::Arc;

use paw_scene::cells::{Cells, Rect, fit, text_width};

use super::body::{BodyCells, Picture, Timeline, columns, ground, in_view, scope_cuts, scope_edges};
use super::canvas::{Area, Canvas};
use super::clip::{self, ClipBox, Content, Repeat, Timed};
use super::head::HeadCells;
use super::{Decline, Look, Sources, hue};
use crate::model::graph::{Body, Role};
use crate::model::{Clip, ClipContent, ClipLane, Id, Part};
use crate::model::arm::LaneInput;
use crate::session::Session;

/// The columns of the input of a clip lane on its head.
const INPUT_WIDTH: i32 = 4;

/// A row of a clip lane or of a take lane of `part`: its lines, and
/// whether the cursor is on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ClipRow {
    pub part: Id,
    pub height: u16,
    pub on: bool,
}

/// The cells of the head and of the timeline of a row.
pub(crate) type RowCells = (Rc<HeadCells>, Rc<BodyCells>);

/// The part of `row` and its color.
fn part_of<'a>(row: ClipRow, session: &'a Session, sources: &'a Sources) -> Result<(&'a Part, &'a str), Decline> {
    let project = &session.doc.project;
    let part = project.part(row.part).ok_or(Decline::NoPart)?;
    Ok((part, sources.look.colour(project, part)))
}

/// The ground of the head of a lane of a part, in the style `style`, with
/// its thin stripe in the style `stripe` (`lane_header`).
fn head_ground(width: u16, height: u16, style: &str, stripe: &str, sources: &Sources) -> Cells {
    let mut cells = Cells::new(width, height);
    let area = Area::of(&cells);
    let mut canvas = Canvas { cells: &mut cells, styles: sources.styles };
    canvas.fill(area, 0, 0, i32::from(width), i32::from(height), style);
    for y in 0..i32::from(height) {
        canvas.text(area, 0, y, "▏", stripe);
    }
    cells
}

/// The timeline of a lane of a part: its ground, the boxes of `boxes`
/// and the edges of the scope over them.
fn lane_body(timeline: &Timeline, height: u16, boxes: &[ClipBox], names: Vec<(i32, i32)>, pictures: Vec<Picture>, sources: &Sources) -> BodyCells {
    let look = sources.look;
    let mut cells = Cells::new(timeline.width, height);
    let area = Area::of(&cells);
    let mut canvas = Canvas { cells: &mut cells, styles: sources.styles };
    ground(&mut canvas, area, timeline, None, look, "TakeLane");
    for clip_box in boxes {
        clip_box.paint(&mut canvas, area, look);
    }
    scope_edges(&mut canvas, area, timeline, look);
    let covered = boxes.iter().map(|clip_box| (clip_box.x, clip_box.x + clip_box.w)).collect();
    BodyCells { cells, covered, names, clips: Vec::new(), pictures }
}

/// The box of `clip` on a lane: its name row and a body that `content`
/// fills, with no marks.
fn lane_box(clip: &Clip, timeline: &Timeline, label: String, groups: (String, String), content: Content) -> Option<ClipBox> {
    let (x, w) = columns(timeline, clip)?;
    let (cut_in, cut_out) = scope_cuts(clip, timeline);
    let (title_group, body_group) = groups;
    Some(ClipBox {
        x,
        w,
        phase: timeline.axis.phase_at(clip.start),
        zoom: timeline.axis.zoom(),
        label,
        mark: None,
        title_group,
        body_group,
        repeats: Vec::new(),
        warps: Vec::new(),
        moves: Vec::new(),
        cut_in,
        cut_out,
        content,
        frame: false,
    })
}

/// Whether a producer may write the clip lane `lane` of `part`: a producer
/// is in its graph, or a clip on a take of the lane plays a derived take.
/// The head of such a lane is the head of a lane of Lua (`paw.heads.draw_lane`).
fn derived(part: &Part, lane: &ClipLane) -> bool {
    let produced = part.graph.nodes.values().any(|node| matches!(node.body, Body::Producer(_)));
    let on_lane = |clip: &Clip| clip.take.is_some_and(|take| lane.takes.iter().any(|lane_take| lane_take.id == take));
    let plays_derived = |clip: &Clip| clip.takes.as_ref().is_some_and(|takes| takes.list.get(takes.active).is_some_and(|take| take.provenance.is_some()));
    produced || part.clips.iter().any(|clip| on_lane(clip) && plays_derived(clip))
}

/// Whether the painter draws the clip lane `lane` of `part`.
///
/// # Errors
///
/// A producer may write the lane, or a modifier of the lane is on.
fn lane_decline(part: &Part, lane: &ClipLane) -> Result<(), Decline> {
    if derived(part, lane) {
        return Err(Decline::Derived);
    }
    if lane.stack.0.iter().any(|m| !m.off) {
        return Err(Decline::Modifiers);
    }
    Ok(())
}

/// The switches of a clip lane, from the left, as letters and their
/// highlight groups: `M` for its mute, or the mark of silence when the
/// lane feeds no strip, then `R` for its arm when its kind records.
fn source_chips(part: &Part, lane: &ClipLane, look: &Look) -> Vec<(String, &'static str)> {
    let feeds = matches!(part.role(), Some(Role::Strip | Role::Bus | Role::Master));
    let mut chips = vec![if feeds { ("M".to_owned(), if lane.mute { "Mute" } else { "FlagOff" }) } else { (look.silent.clone(), "Warn") }];
    if lane.records().is_some() {
        chips.push(("R".to_owned(), if lane.arm.armed { "Armed" } else { "FlagOff" }));
    }
    chips
}

/// The input of a clip lane as its head shows it (`paw.lanes.input_text`):
/// `in 1/2` for audio, a port and a channel for MIDI, `all` for MIDI from
/// each port.
fn input_text(lane: &ClipLane) -> Option<String> {
    match (&lane.arm.input, lane.kind.as_str()) {
        (Some(LaneInput::Audio(channels)), "audio") => Some(format!("in {}", String::from(*channels))),
        (Some(LaneInput::Audio(channels)), _) => Some(String::from(*channels)),
        (Some(LaneInput::Midi(midi)), _) => Some(format!("{}{}", midi.port.as_deref().unwrap_or("all"), midi.channel.map(|channel| format!(":{channel}")).unwrap_or_default())),
        (None, "midi") => Some("all".to_owned()),
        (None, _) => None,
    }
}

/// The head of a clip lane: `↳`, the mark of its kind and its name, its
/// input where there is room, and its switches at the right.
fn source_head(part: &Part, lane: &ClipLane, row: ClipRow, width: u16, stripe: &str, sources: &Sources) -> HeadCells {
    let look = sources.look;
    let style = if row.on { "PartHeaderSel" } else { "PartHeader" };
    let mut cells = head_ground(width, row.height, style, stripe, sources);
    let area = Area::of(&cells);
    let mut canvas = Canvas { cells: &mut cells, styles: sources.styles };
    let w = i32::from(width);
    let chips = source_chips(part, lane, look);
    let count = i32::try_from(chips.len()).unwrap_or(0);
    let chips_x = w - i32::from(w >= 20) - (count * 2 - 1);
    for (x, (letter, group)) in (0..).map(|i: i32| chips_x + i * 2).zip(&chips) {
        canvas.text(area.sub(x, 0, 1, 1), 0, 0, letter, *group);
    }
    let mark = match lane.kind.as_str() {
        "audio" => look.wave.as_str(),
        "midi" => look.notes.as_str(),
        _ => " ",
    };
    let name = format!("↳ {mark} {}", lane.name);
    let input_x = chips_x - 2 - INPUT_WIDTH;
    match input_text(lane) {
        Some(input) if text_width(&name) + 2 <= input_x - 2 => {
            canvas.text(area, input_x, 0, &fit(&input, INPUT_WIDTH + 1, &look.ellipsis), "PartInfo");
            canvas.text(area, 2, 0, &fit(&name, input_x - 4, &look.ellipsis), style);
        }
        _ => canvas.text(area, 2, 0, &fit(&name, (chips_x - 4).max(1), &look.ellipsis), style),
    }
    HeadCells { cells, hits: Vec::new(), meter: None, input: None, name_at: None }
}

/// Decline a clip of a take or source lane that a time fold cuts or
/// hides: the view draws each piece of it with its own edges.
fn whole(clip: &Clip, timeline: &Timeline) -> Result<(), Decline> {
    let pieces = timeline.axis.unfolded(clip.start, clip.start + clip.length);
    if pieces.len() == 1 && pieces[0] == (clip.start, clip.start + clip.length) { Ok(()) } else { Err(Decline::FoldedLane) }
}

/// The cells of the row of the clip lane `lane` of the part of `row`.
///
/// # Errors
///
/// The lane or its part is gone, a producer may write the lane, or the
/// lane has modifiers.
pub(crate) fn source_row(row: ClipRow, lane: Id, head_width: u16, timeline: &Timeline, session: &Session, sources: &Sources) -> Result<RowCells, Decline> {
    let (part, colour) = part_of(row, session, sources)?;
    let lane = part.clip_lanes().find(|l| l.id.get() == lane).ok_or(Decline::NoPart)?;
    lane_decline(part, lane)?;
    let head = source_head(part, lane, row, head_width, &hue("fg", colour), sources);
    let groups = || if lane.mute { ("TakeLaneName".to_owned(), "TakeLane".to_owned()) } else { (hue("title", colour), hue("body", colour)) };
    let shown: Vec<&Arc<Clip>> = in_view(part, timeline).into_iter().filter(|clip| clip.take == Some(lane.active)).collect();
    shown.iter().try_for_each(|clip| whole(clip, timeline))?;
    let boxes: Vec<ClipBox> = shown
        .into_iter()
        .filter_map(|clip| lane_box(clip, timeline, clip.name.clone(), groups(), Content::Nothing))
        .collect();
    let body = lane_body(timeline, row.height, &boxes, Vec::new(), Vec::new(), sources);
    Ok((Rc::new(head), Rc::new(body)))
}

/// What take `take` (from 1) of `clip` holds as a take lane draws it.
enum TakeShows {
    /// The notes that it plays, as the clip plays them: none for a take
    /// that the clip does not have.
    Notes(Vec<Timed>),
    /// A sound: its waveform.
    Sound,
}

/// What take `take` (from 1) of `clip` holds.
///
/// # Errors
///
/// It is a kind of an extension or a subproject.
fn take_shows(clip: &Clip, take: usize) -> Result<TakeShows, Decline> {
    let takes = clip.takes.as_ref().ok_or(Decline::NoPart)?;
    let content = if takes.active + 1 == take { Some(&clip.content) } else { takes.list.get(take - 1).and_then(|entry| entry.content.as_ref()) };
    match content {
        Some(ClipContent::Midi { notes, .. }) => Ok(TakeShows::Notes(notes.iter().map(|n| Timed { start: n.start, length: n.length, value: f64::from(n.pitch) }).collect())),
        Some(ClipContent::Audio { .. }) => Ok(TakeShows::Sound),
        Some(ClipContent::Nest { .. } | ClipContent::Custom(_)) => Err(Decline::ClipKind),
        None => Ok(TakeShows::Notes(Vec::new())),
    }
}

/// A take on a take lane: the take (from 1), the color of its part, and
/// whether it plays.
struct LaneTake<'a> {
    take: usize,
    colour: &'a str,
    on: bool,
}

/// The body of the box of a take of `clip` on a take lane of `rows`
/// lines: the notes of the take as a small piano roll, or its waveform
/// (`take_wave_body` of `paw.views.clip_looks`). Where the terminal shows
/// pixels, the body of a waveform is blank and the view draws the
/// picture that this gives under it.
///
/// # Errors
///
/// The take is of a kind that the painter does not draw.
fn take_content(clip: &Clip, of: &LaneTake, rows: u16, timeline: &Timeline, session: &mut Session, look: &Look) -> Result<(Content, Option<Picture>), Decline> {
    let take = of.take;
    if rows < 2 {
        return Ok((Content::Nothing, None));
    }
    let phase = timeline.axis.phase_at(clip.start);
    let (_, w) = columns(timeline, clip).unwrap_or_default();
    match take_shows(clip, take)? {
        TakeShows::Notes(notes) => {
            let repeat = clip.loop_length.map(|length| Repeat { start: clip.loop_start, length }).filter(|_| clip.looped);
            let notes = clip::sounding(notes, repeat, clip.length);
            Ok((Content::Notes(clip::miniroll(&notes, w, i32::from(rows) - 1, phase, timeline.axis.zoom(), look)), None))
        }
        TakeShows::Sound if timeline.pixels => {
            let (x, w) = columns(timeline, clip).unwrap_or_default();
            let picture = Picture { clip: clip.id, take: Some(take), x, w, phase, colour: of.colour.to_owned(), faint: !of.on };
            Ok((Content::Wave(Vec::new()), Some(picture)))
        }
        TakeShows::Sound => {
            let (from, to) = (timeline.axis.beats(-phase), timeline.axis.beats(f64::from(w) - phase));
            let n = usize::try_from(w).unwrap_or(0) * 2;
            Ok((Content::Wave(session.take_peaks(clip.id, take, n, Some(from), Some(to), timeline.time).unwrap_or_default()), None))
        }
    }
}

/// The lines of the head of a take lane (`head_lines`): the take, with the
/// mark of play in place of the arrow when it plays under the cursor, and
/// how many of the `of` clips with the take play it, in the longest of
/// "1 of 3 pieces", "1 of 3" and "1/3" that fits.
fn take_lines(take: usize, plays: usize, of: usize, under: bool, width: u16, rows: u16, look: &Look) -> Vec<String> {
    let room = (i32::from(width) - 3).max(1);
    let arrow = if under { look.play.as_str() } else { "↳" };
    let mut lines = vec![fit(&format!("{arrow} take {take}"), room, &look.ellipsis)];
    if rows > 1 {
        let count = format!("{plays} of {of}");
        let pieces = format!("{count}{}", if of == 1 { " piece" } else { " pieces" });
        let short = format!("{plays}/{of}");
        let text = [pieces, count, short.clone()].into_iter().find(|text| text_width(text) <= room).unwrap_or(short);
        lines.push(fit(&text, room, &look.ellipsis));
    }
    lines
}

/// The cells of the row of take `take` (from 1) of the part of `row`, and
/// the columns of the names of its clips, which the playhead keeps. `beat`
/// is the beat of the cursor when it is on the part.
///
/// # Errors
///
/// The part is gone, or a clip with the take holds what the painter
/// cannot draw on a take lane: a sound, or a kind of an extension.
pub(crate) fn take_row(row: ClipRow, take: u32, beat: Option<f64>, head_width: u16, timeline: &Timeline, session: &mut Session, sources: &Sources) -> Result<RowCells, Decline> {
    let look = sources.look;
    let (part, colour) = part_of(row, session, sources)?;
    let colour = colour.to_owned();
    let take = usize::try_from(take).map_err(|_| Decline::NoPart)?;
    let clips: Vec<Arc<Clip>> = in_view(part, timeline).into_iter().filter(|clip| clip.takes.as_ref().is_some_and(|takes| takes.list.len() >= take)).cloned().collect();
    let mut boxes = Vec::with_capacity(clips.len());
    let mut names = Vec::with_capacity(clips.len());
    let mut pictures = Vec::new();
    let (mut plays, mut under) = (0, false);
    for clip in &clips {
        whole(clip, timeline)?;
        let Some(takes) = clip.takes.as_ref() else {
            continue;
        };
        let on = takes.active + 1 == take;
        if on {
            plays += 1;
            under |= beat.is_some_and(|beat| beat >= clip.start && beat < clip.start + clip.length);
        }
        let name = takes.list.get(take - 1).map_or("", |entry| entry.name.as_str());
        let label = if on { format!("{} {name}", look.play) } else { name.to_owned() };
        let (content, picture) = take_content(clip, &LaneTake { take, colour: &colour, on }, row.height, timeline, session, look)?;
        pictures.extend(picture);
        let groups = if on { (hue("title", &colour), hue("body", &colour)) } else { ("TakeLaneName".to_owned(), "TakeLane".to_owned()) };
        let Some(clip_box) = lane_box(clip, timeline, label, groups, content) else {
            continue;
        };
        let at = i32::from(clip_box.w > 2);
        names.push((clip_box.x + at, (clip_box.x + clip_box.w).min(clip_box.x + at + text_width(&clip_box.label))));
        boxes.push(clip_box);
    }
    let mut cells = head_ground(head_width, row.height, "PartHeader", &hue("fg", &colour), sources);
    let area = Area::of(&cells);
    let mut canvas = Canvas { cells: &mut cells, styles: sources.styles };
    for (y, line) in (0..).zip(take_lines(take, plays, clips.len(), under, head_width, row.height, look)) {
        canvas.text(area, 2, y, &line, "PartInfo");
    }
    if row.on {
        canvas.paint(area, Rect { x: 1, y: 0, w: i32::from(head_width) - 1, h: 1 }, None, "PartHeaderSel");
    }
    let head = HeadCells { cells, hits: Vec::new(), meter: None, input: None, name_at: None };
    let body = lane_body(timeline, row.height, &boxes, names, pictures, sources);
    Ok((Rc::new(head), Rc::new(body)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::{LaneId, Stack, Take, TakeId};
    use crate::model::takes::ClipTakes;

    /// A part with a clip lane of two takes, 1 that plays and 2, and a
    /// clip on take 2 whose takes are `takes`.
    fn lane_part(takes: serde_json::Value) -> Part {
        let mut part = Part::new(100);
        let mut lane = ClipLane::new(LaneId::new(130), TakeId::new(131), "midi".parse().expect("a kind"));
        lane.takes.push(Take { id: TakeId::new(132), name: "2".into() });
        part.lanes.push(lane.into());
        let takes: ClipTakes = serde_json::from_value(takes).expect("takes");
        let notes = ClipContent::Midi { notes: Default::default(), controls: Vec::new() };
        part.clips.push(Arc::new(Clip { take: Some(TakeId::new(132)), takes: Some(Arc::new(takes)), ..Clip::new(140, notes) }));
        part
    }

    #[test]
    fn a_clip_lane_that_a_producer_writes_or_that_a_modifier_changes_declines() {
        let derived = json!({ "active": 1, "list": [{ "name": "sung" }, { "name": "made", "provenance": { "producer": "test.up", "source": "b3:0000000000000000000000000000000000000000000000000000000000000000" } }] });
        let source = json!({ "active": 0, "list": [{ "name": "sung" }, { "name": "made", "provenance": { "producer": "test.up", "source": "b3:0000000000000000000000000000000000000000000000000000000000000000" } }] });
        let modifier = json!([{ "kind": "transpose", "params": { "semitones": 12 } }]);
        let cases = [
            ("a clip that plays a source take", source.clone(), None, Ok(())),
            ("a clip on the take of the lane that does not play, which plays a derived take", derived, None, Err(Decline::Derived)),
            ("a modifier of the lane that is on", source, Some(modifier), Err(Decline::Modifiers)),
        ];
        for (what, takes, stack, want) in cases {
            let mut part = lane_part(takes);
            if let Some(stack) = stack {
                let stack: Stack = serde_json::from_value(stack).expect("a stack");
                Arc::make_mut(part.clip_lanes_mut().next().expect("the lane")).stack = stack;
            }
            let lane = part.clip_lanes().next().expect("the lane");
            assert_eq!(lane_decline(&part, lane), want, "{what}");
        }
    }

    #[test]
    fn the_head_of_a_take_lane_counts_its_pieces_in_the_longest_words_that_fit() {
        let look = crate::painter::tests::look();
        let cases = [(20, ["↳ take 2", "1 of 3 pieces"]), (16, ["↳ take 2", "1 of 3 pieces"]), (15, ["↳ take 2", "1 of 3"]), (12, ["↳ take 2", "1 of 3"]), (8, ["↳ ta…", "1/3"])];
        for (width, want) in cases {
            let lines = take_lines(2, 1, 3, false, width, 2, &look);
            assert_eq!(lines.iter().map(|line| line.trim_end()).collect::<Vec<_>>(), want, "at {width} columns");
        }
    }
}
