//! The paste of a register in the arrange view (`paw.edit.arrange.paste`):
//! parts below or above the part of the cursor, and a stretch of time or
//! pieces after the clip under the cursor, on the parts of the rows.

use std::collections::BTreeSet;

use anyhow::Result;
use serde_json::{Value, json};

use super::{RippleMode, Session, Timeline};
use super::clip_time::EPS;
use super::register::{Pieces, Range, Register, kind_word, pieces_span};
use super::snapshot::{ClipSnapshot, PartSnapshot};
use crate::rows::{Lens, RowMap, WindowTime, lens, no_block, skipped_words};
use super::words::{NOTHING_TO_PASTE, Notice, amount, say_pieces};
use crate::model::{Clip, Id, NestId, Project};

/// Where a paste of the kernel puts a register: the view and the cursor
/// as `paw.edit.arrange.paste` reads them.
#[derive(Clone, Debug)]
pub(crate) struct PastePlace<'a> {
    /// The row map of the window: its parts drawn, its subproject where
    /// new parts go, its time and the blocks of its parts open in place.
    pub map: &'a RowMap,
    /// The part of the cursor, or none.
    pub part: Option<Id>,
    /// The cursor is on the master.
    pub on_master: bool,
    /// The beat of the cursor.
    pub beat: f64,
    /// `paw.opt.ripple`: what a stretch of time pushes along.
    pub ripple: RippleMode,
    /// Where the last paste of the seat ended.
    pub last: Option<LastPaste>,
}

/// Where a paste of a stretch of time or of notes put the cursor and where
/// it ended, at a count of the edits of the project: a paste right after
/// it goes on from its end. A seat keeps one, for the arrange view and the
/// piano roll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LastPaste {
    pub on: PastedOn,
    pub beat: f64,
    pub finish: f64,
    /// Whether `finish` is a beat that a page can have (`LineAt`).
    pub written: bool,
    pub edits: u64,
}

/// What a paste was on: a row of the arrange view (from 1), or the active
/// clip of the piano roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PastedOn {
    Row(i64),
    Clip(Id),
}

/// Where a paste puts the cursor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PasteMove {
    /// On the first part that it made.
    Part(Id),
    /// At the beat where the stretch of time starts.
    Beat(f64),
}

/// What a paste did: its messages in order, where the cursor goes, and
/// the place of a paste of a stretch of time.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pasted {
    pub said: Vec<Notice>,
    pub moved: Option<PasteMove>,
    pub last: Option<LastPaste>,
}

impl Pasted {
    fn said(notice: Notice) -> Self {
        Self { said: vec![notice], ..Self::default() }
    }
}

/// The stretches of time of a register that a paste puts: each with its
/// row and its beat from the cursor, the beats that one copy fills, and
/// whether they are the pieces of a set of visual mode.
struct Stretch {
    ranges: Vec<(i64, f64, Range)>,
    span: f64,
    pieces: bool,
}

/// The clip of `part` under the beat `beat`: the later one in the order of
/// the timeline where two overlap (`paw.cursor.clip`). A clip of the part's
/// own lanes comes before the sound of a freeze over it, which is reached
/// on its own lane.
pub(crate) fn clip_under(project: &Project, part: Id, beat: f64) -> Option<&Clip> {
    let mut clips: Vec<&Clip> = project.part(part)?.clips.iter().map(AsRef::as_ref).filter(|clip| beat >= clip.start && beat < clip.start + clip.length).collect();
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    let source = clips.iter().rev().find(|clip| crate::model::freeze::freeze_of(clip).is_none());
    source.or(clips.last()).copied()
}

/// The clip of `part` that the window shows under its beat `beat`, with
/// the shift of the part there when a block of a return row open in place
/// shows it (`paw.cursor.clip`).
pub(crate) fn clip_shown<'a>(project: &'a Project, map: &RowMap, part: Id, beat: f64) -> Option<(&'a Clip, f64)> {
    let shift = lens(project, &map.places, part, beat, WindowTime::default())?.shift;
    clip_under(project, part, beat - shift).map(|clip| (clip, shift))
}

impl PastePlace<'_> {
    /// How the window shows `part` at the cursor: a paste puts each count
    /// and each piece on the part with it.
    fn lens(&self, project: &Project, part: Id) -> Option<Lens> {
        self.map.lens(project, part, self.beat)
    }
}

impl Session {
    /// The place of `part` among the parts of its place, from 1
    /// (`paw.cursor.index`).
    fn index_in_place(&self, part: Id) -> Option<usize> {
        let project = &self.doc.project;
        let nest = project.part(part)?.nest;
        project.place_parts(nest).position(|other| other.id() == part).map(|index| index + 1)
    }

    /// Put the register `value` at the place `place`, `count` times one
    /// after another (`paw.edit.arrange.paste`). Parts go below the part of
    /// the cursor, or above it with `before`. A stretch of time goes on the
    /// row of the cursor in the view and the rows below it, after
    /// the clip under the cursor, or at the cursor with `before`, or after
    /// the last paste when the cursor and the project did not change since.
    pub(crate) fn arrange_paste(&mut self, value: Option<&Value>, before: bool, count: u32, place: &PastePlace) -> Result<Pasted> {
        let Some(value) = value else { return Ok(Pasted::said(Notice::warn(NOTHING_TO_PASTE))) };
        let count = count.max(1);
        let stretch = match Register::of(value)? {
            Register::Parts { parts } => return self.paste_parts(&parts, before, count, place),
            Register::Range(range) => Stretch { span: range.length, ranges: vec![(0, 0.0, range)], pieces: false },
            Register::Pieces(Pieces { pieces }) => {
                let span = pieces_span(&pieces);
                let ranges: Option<Vec<_>> = pieces.into_iter().map(|piece| match Register::of(&piece.value) {
                    Ok(Register::Range(range)) => Some((piece.row, piece.beat, range)),
                    _ => None,
                }).collect();
                let Some(ranges) = ranges else {
                    return Ok(Pasted::said(Notice::warn(
                        "the register holds pieces of whole parts: `p` in visual mode on as many members puts them",
                    )));
                };
                Stretch { span, ranges, pieces: true }
            }
            Register::Other => {
                let kind = kind_word(value);
                return Ok(Pasted::said(Notice::warn(format!("that register holds {kind}, which does not go on the timeline"))));
            }
        };
        let row_of = |part: Id| place.map.parts.iter().position(|&row| row == part).and_then(|index| i64::try_from(index + 1).ok());
        let Some((part, row)) = place.part.and_then(|part| Some((part, row_of(part)?))) else {
            let text = if place.on_master { "the master part has no clips: paste on a part" } else { "no part to paste on" };
            return Ok(Pasted::said(Notice::warn(text)));
        };
        if place.lens(&self.doc.project, part).is_none() {
            return Ok(Pasted::said(Notice::warn(no_block(&self.doc.project, part))));
        }
        let mut at = place.beat;
        if !before {
            match place.last {
                Some(last) if last.on == PastedOn::Row(row) && (last.beat - at).abs() < EPS && last.edits == self.doc.changes() => at = last.finish,
                _ => at = clip_shown(&self.doc.project, place.map, part, at).map_or(at, |(clip, shift)| clip.start + clip.length + shift),
            }
        }
        let length = stretch.span;
        let (mut start, mut landed, mut skipped) = (at, 0, BTreeSet::new());
        for _ in 0..count {
            start = at;
            for (rows, beat, range) in &stretch.ranges {
                if self.put_range(range, place, row + rows, at + beat, &mut skipped)? {
                    landed += 1;
                }
            }
            at += length;
        }
        let total = usize::try_from(count).unwrap_or(usize::MAX);
        let said = if stretch.pieces {
            say_pieces(landed, stretch.ranges.len().saturating_mul(total), length)
        } else if landed == 0 {
            return Ok(Pasted::said(Notice::warn("the register does not fit here: too few parts below, or a time before the song")));
        } else {
            Notice::info(format!("pasted {}", amount(length * f64::from(count), "beat")))
        };
        let mut said = vec![said];
        said.extend(skipped.into_iter().map(|part| Notice::warn(skipped_words(&self.doc.project, part))));
        let last = LastPaste { on: PastedOn::Row(row), beat: start, finish: at, written: true, edits: self.doc.changes() };
        Ok(Pasted { said, moved: Some(PasteMove::Beat(start)), last: Some(last) })
    }

    /// Put the parts `parts` `count` times below the part of the cursor, or
    /// above it with `before`; on the master, after the last part.
    fn paste_parts(&mut self, parts: &[PartSnapshot], before: bool, count: u32, place: &PastePlace) -> Result<Pasted> {
        let mut at = if place.on_master {
            self.doc.project.place_parts(None).count() + 1
        } else {
            place.part.and_then(|part| self.index_in_place(part)).unwrap_or(0) + usize::from(!before)
        };
        let mut pasted = Pasted::default();
        let mut first = None;
        for _ in 0..count {
            for snap in parts {
                let restored = self.part_restore(snap, Some(at), place.map.nest.map(NestId))?;
                pasted.said.extend(restored.warnings.into_iter().map(Notice::warn));
                first = first.or(Some(restored.id));
                at += 1;
            }
        }
        pasted.moved = first.map(PasteMove::Part);
        let n = parts.len().saturating_mul(usize::try_from(count).unwrap_or(usize::MAX));
        pasted.said.push(Notice::info(if n == 1 { "pasted 1 part".to_owned() } else { format!("pasted {n} parts") }));
        Ok(pasted)
    }

    /// Put the stretch of time `value` at the beat `at` of the window on
    /// the part of row `row` of `place` and the parts below it: it replaces
    /// what is there, or with `ripple` pushes it along. A part open in place
    /// takes it at its own beat, by the block under the cursor; one with no
    /// block there takes nothing and goes into `skipped`. Gives false, and
    /// puts nothing, when it does not fit: a row with no part, or a time
    /// before the song.
    fn put_range(&mut self, range: &Range, place: &PastePlace, row: i64, at: f64, skipped: &mut BTreeSet<Id>) -> Result<bool> {
        let rows = &range.rows;
        let part_at = |index: i64| usize::try_from(index - 1).ok().and_then(|index| place.map.parts.get(index)).copied();
        let count = i64::try_from(rows.len()).unwrap_or(i64::MAX);
        let first = part_at(row).and_then(|part| place.lens(&self.doc.project, part));
        if row < 1 || part_at(row + count - 1).is_none() || first.is_some_and(|lens| at - lens.shift < 0.0) {
            return Ok(false);
        }
        let length = range.length;
        let mut rippled = Vec::new();
        for (i, clips) in (0..).zip(rows) {
            let Some(part) = part_at(row + i) else { continue };
            let Some(lens) = place.lens(&self.doc.project, part) else {
                skipped.insert(part);
                continue;
            };
            let at = at - lens.shift;
            if place.ripple.is_on() {
                self.arrange_clear(part, (at, at), None, lens.time)?;
                self.arrange_ripple(part, at, length)?;
                rippled.push(part);
            } else {
                self.arrange_clear(part, (at, at + length), None, lens.time)?;
            }
            self.paste_clips(clips, at, part)?;
        }
        let timeline = Timeline { nest: place.map.nest.map(NestId), time: place.map.time };
        self.ripple_timeline(place.ripple, timeline, &rippled, at, length)?;
        Ok(true)
    }

    /// Put the clips of one row of a register on `part` from beat `at`. The
    /// copies of the pieces of one comp are a comp of their own, so that a
    /// note of the comp does not play on into a copy beside it.
    pub(super) fn paste_clips(&mut self, clips: &[ClipSnapshot], at: f64, part: Id) -> Result<()> {
        let mut comps: Vec<(Id, Id)> = Vec::new();
        for snap in clips {
            let mut copy = snap.clone();
            copy.fields.start = Some(at + snap.fields.start.unwrap_or(0.0));
            let comp = copy.fields.comp.take();
            let id = self.clip_restore(copy, part)?;
            if let Some(comp) = comp {
                let made = match comps.iter().find(|&&(key, _)| key == comp) {
                    Some(&(_, made)) => made,
                    None => {
                        comps.push((comp, id));
                        id
                    }
                };
                self.clip_patch(id, serde_json::from_value(json!({ "comp": made }))?)?;
            }
        }
        Ok(())
    }
}
