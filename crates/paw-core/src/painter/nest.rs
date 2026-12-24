//! A subproject on the rows of the arrange view, as the Lua runtime draws
//! it: the name of its return row (`name_text` of
//! `runtime/lua/paw/heads/pieces.tl`), its blocks (`nest_look` of
//! `runtime/lua/paw/views/clip_looks.tl`), the ground and the edges of
//! the rows of its parts in place (`part_lane` of
//! `runtime/lua/paw/views/arrange.tl`), and the closing line under them
//! (`draw_closing_line`).

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use paw_scene::cells::{Cells, Rect, fit, text_width};

use super::canvas::{Area, Canvas};
use super::clip::Timed;
use super::{BodyCells, HeadCells, Look, Sources, Timeline};
use crate::model::nest::Pace;
use crate::model::{Clip, ClipContent, Id, Nest, NestId, NestPlay, Part, Project};
use crate::rows::InPlace;
use crate::session::Session;

/// The most notes that the picture of a block shows (`paw.nest.notes`).
const NOTES: usize = 2000;

/// How many places the song plays each subproject in, counted once for a
/// frame when a row first asks.
#[derive(Default)]
pub(crate) struct Places {
    counts: OnceCell<HashMap<NestId, usize>>,
}

impl Places {
    /// How many places the song plays `nest` in: its blocks on any part,
    /// the blocks at one start and one offset once (the stems of one
    /// block), as `paw.nest.places` counts them.
    pub(crate) fn of(&self, project: &Project, nest: NestId) -> usize {
        let counts = self.counts.get_or_init(|| {
            let mut seen: HashSet<(NestId, String, String)> = HashSet::new();
            for clip in project.parts.iter().flat_map(|part| &part.clips) {
                if let ClipContent::Nest { nest, offset, .. } = clip.content {
                    seen.insert((nest, place_digit(clip.start), place_digit(offset)));
                }
            }
            let mut counts = HashMap::new();
            for (nest, _, _) in seen {
                *counts.entry(nest).or_insert(0) += 1;
            }
            counts
        });
        counts.get(&nest).copied().unwrap_or(0)
    }

    /// ` ×2` when the song plays `nest` in more places than one, else
    /// nothing.
    fn text(&self, project: &Project, nest: NestId, look: &Look) -> String {
        match self.of(project, nest) {
            count if count > 1 => format!(" {}{count}", look.places),
            _ => String::new(),
        }
    }
}

/// A beat as `paw.nest.places` tells two places apart: to nine significant
/// digits, as `%.9g` rounds it.
fn place_digit(beat: f64) -> String {
    format!("{beat:.8e}")
}

/// The name that the head of the return row `part` shows: `⧉ Bridge ×2`,
/// with the places that the song plays its subproject in.
pub(super) fn return_name(project: &Project, part: &Part, nest: NestId, places: &Places, look: &Look) -> String {
    format!("{}{}{}", look.nest, part.name, places.text(project, nest, look))
}

/// What a block shows of its subproject, which no revision of its own row
/// follows: the subproject, its parts, the places that the song plays it
/// in, the letter of its kind, and how its beats lie in the block.
#[derive(Clone, Debug)]
pub(super) struct Shown {
    nest: Arc<Nest>,
    parts: Vec<Arc<Part>>,
    places: usize,
    letter: Option<String>,
    pace: Option<Pace>,
}

impl PartialEq for Shown {
    /// The project changes a subproject or a part through
    /// `Arc::make_mut`, so the same `Arc` is the same value.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.nest, &other.nest)
            && self.parts.len() == other.parts.len()
            && self.parts.iter().zip(&other.parts).all(|(a, b)| Arc::ptr_eq(a, b))
            && self.places == other.places
            && self.letter == other.letter
            && self.pace == other.pace
    }
}

/// The letter of the kind of `nest` after `⧉` on its blocks, as the view
/// gives the letters of the kinds that extensions define: none for a plain
/// subproject and for a kind that no extension here defines.
fn letter<'a>(nest: &Nest, letters: &'a HashMap<String, String>) -> Option<&'a str> {
    nest.kind.as_ref().and_then(|kind| letters.get(kind)).map(String::as_str)
}

/// What the block `clip` shows of its subproject, or none for a clip that
/// is not a block or plays a subproject that is gone.
pub(super) fn shown(project: &Project, clip: &Clip, start: f64, timeline: &Timeline, sources: &Sources) -> Option<Shown> {
    let ClipContent::Nest { nest, .. } = clip.content else { return None };
    let held = project.nest(nest)?;
    Some(Shown {
        nest: Arc::clone(held),
        parts: project.place_parts(Some(nest)).cloned().collect(),
        places: sources.places.of(project, nest),
        letter: letter(held, timeline.letters).map(str::to_owned),
        pace: pace(project, clip, start, timeline),
    })
}

/// The label of the block `clip`: `⧉ Bridge`, `⧉D Groove` for a kind of
/// subproject with the letter `D`, and ` ×2` after it when the song plays
/// the subproject in more places than one. `named` is the name of the clip
/// with its marks.
pub(super) fn block_label(project: &Project, nest: NestId, named: &str, timeline: &Timeline, sources: &Sources) -> String {
    let look = sources.look;
    let mark = match project.nest(nest).and_then(|held| letter(held, timeline.letters)) {
        Some(letter) => format!("{}{letter} ", look.nest.trim_end()),
        None => look.nest.clone(),
    };
    format!("{mark}{named}{}", sources.places.text(project, nest, look))
}

/// How the subproject of the block `clip` plays in it, for a block that
/// the window of `timeline` shows start at its beat `start`.
pub(super) fn pace(project: &Project, clip: &Clip, start: f64, timeline: &Timeline) -> Option<Pace> {
    let at = timeline.time.clock(project).timing().song_beat(start);
    Pace::of(project, clip, at, timeline.time.path.as_slice())
}

/// The notes that the block `clip` plays at `pace`, from its start: those
/// of each part of its subproject, or of the one part that it plays, at
/// most `NOTES` (`paw.nest.notes`).
pub(super) fn notes(project: &Project, clip: &Clip, pace: &Pace) -> Vec<Timed> {
    let ClipContent::Nest { nest, offset, play } = &clip.content else { return Vec::new() };
    let only = match play {
        NestPlay::Part(part) => Some(*part),
        NestPlay::Master => None,
    };
    let mut out = Vec::new();
    for part in project.place_parts(Some(*nest)).filter(|part| only.is_none_or(|only| only == part.id())) {
        for inner in Session::clips_in(part, Some((*offset, pace.beat(clip.length)))) {
            let ClipContent::Midi { notes, .. } = &inner.content else { continue };
            for note in notes.iter() {
                let from = inner.start + note.start;
                let at = pace.after_start(from);
                if note.start < inner.length && at >= 0.0 && at < clip.length && out.len() < NOTES {
                    out.push(Timed { start: at, length: pace.after_start(from + note.length) - at, value: f64::from(note.pitch) });
                }
            }
        }
    }
    out
}

/// The ground of the row of a part in place, in `lane`: blank outside the
/// blocks of its return row, and inside each block in view the ground of
/// a row.
pub(super) fn ground(canvas: &mut Canvas, area: Area, timeline: &Timeline, blocks: &[InPlace], look: &Look, lane: &str) {
    let axis = timeline.axis;
    canvas.fill(area, 0, 0, area.w, area.clip.h, "Lane");
    let last = axis.beat_of(f64::from(timeline.width));
    for block in blocks {
        let (from, to) = (axis.left().max(block.from), last.min(block.to));
        if to > from {
            let (x, w) = axis.along(from, to - from);
            super::body::ground(canvas, area.cut(x, x + w), timeline, timeline.looped, look, lane);
        }
    }
}

/// The dotted edges of each block of `blocks` down a row of a part in
/// place: in the first and the last column of the block.
pub(super) fn edges(canvas: &mut Canvas, area: Area, timeline: &Timeline, blocks: &[InPlace], look: &Look) {
    let glyph = Some(look.nest_guide);
    for block in blocks {
        let (x0, w) = timeline.axis.along(block.from, block.to - block.from);
        for x in [x0, x0 + w - 1] {
            if (0..area.w).contains(&x) {
                canvas.paint(area, Rect { x, y: 0, w: 1, h: area.clip.h }, glyph, "NestGuide");
            }
        }
    }
}

/// The cells of the closing line under the parts in place of the return
/// row `row`: `end of ⧉Bridge` in the head, `width` columns wide, and
/// under each block of the row a dotted line between its edges.
pub(super) fn closing_line(project: &Project, row: Id, blocks: &[InPlace], width: u16, timeline: &Timeline, sources: &Sources) -> (HeadCells, BodyCells) {
    let look = sources.look;
    let close = Some(look.nest_close);
    let mut head = Cells::new(width, 1);
    {
        let area = Area::of(&head);
        let mut canvas = Canvas { cells: &mut head, styles: sources.styles };
        canvas.fill(area, 0, 0, area.w, 1, "PartHeader");
        canvas.paint(area, Rect { x: 0, y: 0, w: area.w, h: 1 }, close, "NestGuide");
        let name = project.part(row).and_then(|part| part.returned_nest()).and_then(|nest| project.nest(nest)).map_or("?", |nest| nest.name.as_str());
        let mut words = format!(" end of ⧉{name} ");
        if text_width(&words) > area.w - 2 {
            words = fit(&words, (area.w - 2).max(1), &look.ellipsis);
        }
        canvas.text(area, 1, 0, &words, "PartFold");
    }
    let mut body = Cells::new(timeline.width, 1);
    {
        let area = Area::of(&body);
        let mut canvas = Canvas { cells: &mut body, styles: sources.styles };
        canvas.fill(area, 0, 0, area.w, 1, "Lane");
        let first = blocks.iter().find(|block| block.row == row).map(|block| block.part);
        for block in blocks.iter().filter(|block| Some(block.part) == first) {
            let (x0, x1) = (timeline.axis.x_of(block.from), timeline.axis.x_of(block.to) - 1);
            if x1 > x0 {
                canvas.paint(area, Rect { x: x0, y: 0, w: x1 - x0, h: 1 }, close, "NestGuide");
                canvas.text(area, x0, 0, &look.frame.bottom_left, "NestGuide");
                canvas.text(area, x1, 0, &look.frame.bottom_right, "NestGuide");
            }
        }
        super::body::scope_edges(&mut canvas, area, timeline, look);
    }
    (HeadCells { cells: head, hits: Vec::new(), meter: None, input: None, name_at: None }, BodyCells { cells: body, covered: Vec::new(), names: Vec::new(), clips: Vec::new(), pictures: Vec::new() })
}
