//! `paw.api`: parts.

use std::path::Path;

use serde_json::Value;

use anyhow::Context;

use crate::model::nest::Pace;
use crate::model::{Id, NestId};
use paw_model::attr_map::SentNote;
use paw_types::EventKind;
use paw_types::played::MidiEv;
use crate::session::{ArrangeRow, ExportOpts, Exported, NestOpts, PartListOpts, PartOpts, PartPatch, PartSnapshot, Promoted, SaveOpts, Saved};

use super::typed::{Data, Many, Raw};

/// What the attribute of a note is, for people
/// (`paw_types::articulation::Described`).
#[derive(serde::Serialize, schemars::JsonSchema)]
pub(crate) struct AttrDescription {
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
    tag: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    class: Option<&'static str>,
    text: String,
}

/// A note as the attribute map of a part sends it (`part_attr_sent`).
#[derive(serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "AttrSentNote")]
pub(crate) struct AttrSentNote {
    start: f64,
    length: f64,
    pitch: u8,
    velocity: u8,
    channel: u8,
}

/// A controller move or a program change that the attribute map of a
/// part sends (`part_attr_sent`).
#[derive(serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "AttrSentControl")]
pub(crate) struct AttrSentControl {
    #[serde(flatten)]
    control: crate::model::Control,
    channel: u8,
}

/// What the instrument of a part gets through its attribute map
/// (`part_attr_sent`).
#[derive(serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "AttrSent")]
pub(crate) struct AttrSent {
    /// The notes given, in their order.
    notes: Vec<AttrSentNote>,
    /// The keys that the map strikes or holds, in the order they start.
    keys: Vec<AttrSentNote>,
    controls: Vec<AttrSentControl>,
}

impl AttrSent {
    fn of(notes: &[SentNote], events: &[MidiEv]) -> Self {
        let velocity = |vel: f32| crate::model::Velocity::from_unit(vel).0;
        let mut keys = Vec::new();
        let mut controls = Vec::new();
        for (i, event) in events.iter().enumerate() {
            match event.kind {
                EventKind::NoteOn { key, vel, ch, .. } => {
                    let end = events[i + 1..]
                        .iter()
                        .find(|e| matches!(e.kind, EventKind::NoteOff { key: k, ch: c } if k == key && c == ch))
                        .map_or(event.beat, |e| e.beat);
                    keys.push(AttrSentNote { start: event.beat, length: end - event.beat, pitch: key, velocity: velocity(vel), channel: ch });
                }
                kind => {
                    if let (Some(control), Some(channel)) = (crate::model::Control::from_event(event.beat, kind), kind.channel()) {
                        controls.push(AttrSentControl { control, channel });
                    }
                }
            }
        }
        let notes = notes
            .iter()
            .map(|n| AttrSentNote { start: n.start, length: n.end - n.start, pitch: n.key, velocity: velocity(n.vel), channel: n.ch })
            .collect();
        Self { notes, keys, controls }
    }
}

impl From<paw_types::articulation::Described> for AttrDescription {
    fn from(said: paw_types::articulation::Described) -> Self {
        Self { code: said.code, tag: said.tag, name: said.name, class: said.class, text: said.text }
    }
}
use super::{LiveAttr, LuaResult, changes, field_to_lua, from_lua, patch, to_lua};

functions! {
    /// The ids of the song's parts, in their order. `{ nest = id }`
    /// gives the parts of that subproject instead (without its master),
    /// and `{ all = true }` every part: the song's and each
    /// subproject's. Views list the parts of their scope with
    /// `paw.scope.parts()`.
    fn part_list(_, sh, opts: Option<Data<PartListOpts>>) -> Vec<Id> {
        Ok(sh.session.borrow().doc.part_ids(&opts.map(|o| o.0).unwrap_or_default()))
    }
    /// A part as a table. With `key`, only that entry of the table: this
    /// is quicker, because the table lists each clip of the part.
    /// @type function(id: integer): types.Part
    fn part_get(lua, sh, id: Id, key: Option<String>) -> Raw {
        let session = sh.session.borrow();
        let view = session.doc.part_view(id).lua()?;
        match key {
            Some(key) => field_to_lua(lua, |lua| view.field(&key, lua)),
            None => to_lua(lua, &view),
        }
        .map(Raw)
    }
    /// The revision of the part `id`: a number that each edit of the part
    /// raises once it reaches the engine (`paw.flush`). What a view drew of
    /// a part stays true while its revision stays. 0 for a part that no
    /// edit changed since paw started.
    fn part_revision(_, sh, id: Id) -> u64 {
        Ok(sh.session.borrow().doc.revisions.of(id))
    }
    /// The rows of `parts` that the arrange view draws between the beats
    /// `from` and `to`, in the order of `parts`: for each part, the
    /// fields of its head and its color, and a `stamp` of its clips there
    /// that changes when one of them changes, comes or goes. A frame asks
    /// for its rows with one call, and reads the clips of a row only to
    /// draw it.
    fn arrange_rows(_, sh, parts: Vec<Id>, from: f64, to: f64) -> Vec<ArrangeRow<'_>> =
        sh.session.borrow().arrange_rows(&parts, from, to).lua();
    /// Add a part, and give its id.
    fn part_add(_, sh, opts: Option<Data<PartOpts>>) -> Id {
        sh.session.borrow_mut().doc.part_add(opts.map(|o| o.0).unwrap_or_default()).lua()
    }
    /// The part as plain data, as `paw.restore_part` takes it: its
    /// settings, its devices with the state of their plugins, its clips,
    /// its cues and its automation (`Part:snapshot`).
    fn part_snapshot(_, sh, id: Id) -> PartSnapshot {
        sh.session.borrow_mut().part_snapshot(id).lua()
    }
    /// Take a part away.
    fn part_remove(_, sh, id: Id) -> () { sh.session.borrow_mut().doc.part_remove(id).lua() }
    /// Move a part to place `index` (from 1) among the parts of its place.
    fn part_move(_, sh, id: Id, index: usize) -> () {
        sh.session.borrow_mut().doc.part_move(id, index.saturating_sub(1)).lua()
    }
    /// Change a part: a table of the entries to change, as `part_get`
    /// gives them (`{ name = "Bass", volume = -6 }`), or one `key` and its
    /// value. Only the key form clears an entry (`part_set(id, "output",
    /// nil)`). An entry that is as it was is no change.
    /// @type function(id: integer, patch: types.PartChanges)
    /// @type function(id: integer, key: string, value: nil)
    fn part_set(lua, sh, id: Id, key: Raw, value: Raw) -> () {
        let patch: PartPatch = patch(lua, key.0, value.0)?;
        sh.session.borrow_mut().part_patch(id, patch).lua()
    }
    /// The level after the fader of a part, or of a lane strip by the id
    /// of its node, from 0 to 1, left and right, as the meters show it:
    /// the peak, the RMS level or the momentary loudness, as
    /// `paw.opt.strip_meter` chooses. The momentary loudness is the same
    /// on both sides, and its level in dB is the number of LUFS.
    fn part_meter(_, sh, id: Id) -> Many<(f32, f32)> {
        let (left, right) = sh.session.borrow().meter(id);
        Ok(Many((left, right)))
    }
    /// The peak level after the fader of a part, or of a lane strip by the
    /// id of its node, from 0 to 1, left and right, held and falling,
    /// whatever `paw.opt.strip_meter` chooses.
    fn part_peak(_, sh, id: Id) -> Many<(f32, f32)> {
        let (left, right) = sh.session.borrow().peak(id);
        Ok(Many((left, right)))
    }
    /// The milliseconds that the attribute map of the part moves a note with
    /// `attr` (below 0: earlier). 0 when the part has no attribute map.
    fn part_attr_delay(_, sh, id: Id, attr: LiveAttr) -> f64 {
        sh.session.borrow().doc.attr_delay(id, attr.engine()).lua()
    }
    /// What the instrument of a part gets from `notes` and the controller
    /// moves `controls` through the attribute map of the part, as a song
    /// plays them: each note as it is sent (moved by the delay of its
    /// articulation, on its channel), and the keys that the map strikes or
    /// holds and the controllers and programs that it sends, with their
    /// beats. The controllers that the map chases are there too: their
    /// last value in `controls`, again on the beat of each change of
    /// articulation.
    /// The moves of `controls` themselves are not in the answer. A
    /// `start` is the beat of the song. A channel counts from 0, and 0 is
    /// the channel of the part. With no map, the notes as they are.
    fn part_attr_sent(_, sh, id: Id, notes: Data<Vec<crate::model::Note>>, controls: Option<Data<Vec<crate::model::Control>>>) -> AttrSent {
        let moves: Vec<MidiEv> = controls.map(|c| c.0).unwrap_or_default().iter().map(|c| MidiEv { beat: c.start, kind: c.event(0) }).collect();
        let given: Vec<SentNote> = notes.0.iter().map(|n| SentNote {
            start: n.start,
            end: n.start + n.length,
            key: n.pitch,
            vel: n.velocity.unit(),
            ch: 0,
            attr: n.attr.map_or(paw_types::Attr::NONE, Into::into),
        }).collect();
        sh.session.borrow().doc.attr_sent(id, &given, &moves).map(|(notes, events)| AttrSent::of(&notes, &events)).lua()
    }
    /// What the attribute `attr` of a note is, for people: `code` and
    /// `class` for an articulation of M2-123, `tag` (a few letters for the
    /// piano roll), `name`, and `text` (one line for `K`). Nil for none.
    fn attr_describe(_, _, attr: LiveAttr) -> Option<AttrDescription> {
        Ok(paw_types::articulation::describe(attr.engine()).map(AttrDescription::from))
    }

    /// The `tag` of `attr_describe` alone: a few letters for the piano
    /// roll. Nil for none.
    fn attr_tag(_, _, attr: LiveAttr) -> Option<String> {
        Ok(paw_types::articulation::tag(attr.engine()))
    }

    /// The subproject that the first block on a part plays whole (the
    /// mix of the subproject, not one of its parts), in timeline order,
    /// or nil.
    fn nest_returned(_, sh, part: Id) -> Option<NestId> {
        let session = sh.session.borrow();
        session.doc.project.part(part).with_context(|| format!("no part {part}")).map(|part| part.returned_nest()).lua()
    }
    /// The ids of the subprojects, in the order they were made.
    fn nest_list(_, sh) -> Vec<NestId> { Ok(sh.session.borrow().doc.nest_list()) }
    /// A subproject as a table: its fields, `parts` (its parts in order,
    /// without its master) and `used` (whether the song plays it). With
    /// `key`, only that field of its own (`name`, `length`, `master`...):
    /// this is quicker.
    /// @type function(id: integer): types.Nest
    fn nest_get(lua, sh, id: u64, key: Option<String>) -> Raw {
        let session = sh.session.borrow();
        match key {
            Some(key) => to_lua(lua, &session.doc.nest_field(NestId(id), &key).lua()?),
            None => to_lua(lua, &session.doc.nest_view(NestId(id)).lua()?),
        }
        .map(Raw)
    }
    /// The seconds from beat 0 of subproject `id` to its beat `beat`, in
    /// its tempo as its first block plays it. A mark of the subproject
    /// that holds a time keeps these seconds.
    fn nest_held_seconds(_, sh, id: u64, beat: f64) -> f64 {
        sh.session.borrow().doc.nest_held_seconds(NestId(id), beat).lua()
    }
    /// Make a subproject with its master part and no other part, as one
    /// undo step, for example `{ name = "Bridge", length = 32 }`. The length
    /// is in beats, and 32 when you leave it out. Add its parts with
    /// `part_add({ nest = id })`. Returns its id.
    fn nest_add(_, sh, opts: Option<Data<NestOpts>>) -> NestId {
        sh.session.borrow_mut().doc.nest_add(opts.map(|o| o.0).unwrap_or_default()).lua()
    }
    /// Promote the subproject of a block (`clip`) to song data, as one
    /// undo step: its parts come back in a group named after it at the
    /// place of its return row, their clips at the row's beats, cut at
    /// the block. The group part gets the master's devices and then the
    /// row's, the sum of their faders in dB, the row's pan and sends, and
    /// their lanes (two volume lanes added in dB). The row, the master
    /// and the subproject go. A subproject saved per part (`<Space>zw`)
    /// gives its clips back to the rows of its blocks instead, with no
    /// group. Returns `group`, `parts`, `from`, `to`, `zero` (the song's
    /// beat of the subproject's beat 0) and `combined` (the targets of
    /// the lanes made one). `paw.nest.promote` does the rest: regions,
    /// the meter, the view.
    fn nest_promote(_, sh, clip: Id) -> Promoted { sh.session.borrow_mut().nest_promote(clip).lua() }
    /// Make the block `clip` a subproject of its own, as one undo step: a
    /// copy of its subproject (parts, devices, lanes and clips) named
    /// `Ballad 2`, which the block and the stems of the same block then
    /// play. The other blocks keep the subproject. Returns the copy's id.
    fn nest_unique(_, sh, clip: Id) -> NestId { sh.session.borrow_mut().doc.nest_unique(clip).lua() }
    /// The blocks that place block `clip` in the song: a block of the
    /// song first, and `clip` last. For a block inside a subproject, its
    /// block in `through` places each subproject on the way, or else its
    /// first block does. Fails when no block of the song plays it.
    fn block_path(_, sh, clip: Id, through: Option<Vec<Id>>) -> Vec<Id> {
        let session = sh.session.borrow();
        crate::model::freeze::block_path(&session.doc.project, clip, &through.unwrap_or_default()).lua()
    }
    /// The song's beat of beat `beat` of the place of the last block of
    /// `path` (a `block_path`): the song, or the subproject that holds
    /// the block.
    fn block_song_beat(_, sh, path: Vec<Id>, beat: f64) -> f64 {
        let session = sh.session.borrow();
        let timing = crate::model::freeze::path_timing(&session.doc.project, &path).lua()?;
        Ok(timing.map_or(beat, |t| t.song_beat(beat)))
    }
    /// The beat of the place of the last block of `path` (a `block_path`)
    /// at the song's beat `beat`: the inverse of `block_song_beat`.
    fn block_beat(_, sh, path: Vec<Id>, beat: f64) -> f64 {
        let session = sh.session.borrow();
        let timing = crate::model::freeze::path_timing(&session.doc.project, &path).lua()?;
        Ok(timing.map_or(beat, |t| t.nest_beat(beat)))
    }
    /// The song's beat of beat `beat` of the subproject that the last
    /// block of `path` plays, by the tempo of the song and of each
    /// subproject on the way. `path` has the blocks from the song inwards,
    /// as `scope_path` and `block_path` give them. An empty path is the
    /// song, whose beat it is already.
    fn nest_song_beat(_, sh, path: Vec<Id>, beat: f64) -> f64 {
        let session = sh.session.borrow();
        let timing = crate::model::freeze::inner_timing(&session.doc.project, &path).lua()?;
        Ok(timing.map_or(beat, |t| t.song_beat(beat)))
    }
    /// The beat of the subproject that the last block of `path` plays at
    /// the song's beat `beat`: the inverse of `nest_song_beat`.
    fn nest_beat(_, sh, path: Vec<Id>, beat: f64) -> f64 {
        let session = sh.session.borrow();
        let timing = crate::model::freeze::inner_timing(&session.doc.project, &path).lua()?;
        Ok(timing.map_or(beat, |t| t.nest_beat(beat)))
    }
    /// The beats after the start of block `clip` at which the beats
    /// `beats` of its subproject play, by the tempos on the way. `path` has
    /// the blocks that the window was entered through (a `scope_path`).
    fn block_beats(_, sh, clip: Id, beats: Vec<f64>, path: Option<Vec<Id>>) -> Vec<f64> {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let block = project.need_clip(clip).lua()?;
        let path = path.unwrap_or_default();
        let timing = crate::model::freeze::inner_timing(project, &path).lua()?;
        let pace = Pace::of(project, block, timing.map_or(block.start, |t| t.song_beat(block.start)), &path);
        Ok(beats.into_iter().map(|beat| pace.as_ref().map_or(beat, |pace| pace.after_start(beat))).collect())
    }
    /// Save a view as a subproject, as one undo step: the clips of
    /// `parts` from `from` to `to` (beats of their place) move into a
    /// new subproject named `name` with the meter `meter`. Per part,
    /// each row keeps its devices and gets a part of the subproject
    /// with its clips; add a block on the row that plays it. With
    /// `own_row`, the parts go in (whole, or as copies with copies of
    /// their devices and lanes) and one return row plays the mix; add
    /// its block. `paw.nest.save` does the rest: blocks, regions, the
    /// window. Returns `nest`, `rows`, `row`, `parts`, `changes`, and with
    /// a row of its own the song's `group` it is in or the `buses` that no
    /// longer get the time.
    fn nest_save(_, sh, opts: Data<SaveOpts>) -> Saved { sh.session.borrow_mut().nest_save(opts.0).lua() }
    /// Make the project folder `dir` a subproject, as one undo step with
    /// the block that places it. The subproject refers to the folder: the
    /// song keeps no copy and reads the folder again when it opens. Its
    /// parts, its master and the subprojects inside come from the folder.
    /// It follows the song's tempo (its own is kept, for `nest.time own`)
    /// and keeps the meter of the folder. Its first edit, or `nest_own`,
    /// makes it the song's own copy. Nothing places it yet: add a block.
    /// Returns its id.
    fn nest_import(_, sh, dir: String) -> NestId { sh.session.borrow_mut().nest_import(Path::new(&dir)).lua() }
    /// Make subproject `id`, which refers to a project folder, the song's
    /// own copy now, as one undo step, with the subprojects that came with
    /// it. Returns the folder it referred to, which it keeps as `origin`.
    fn nest_own(_, sh, id: u64) -> String {
        let folder = sh.session.borrow_mut().nest_own(NestId(id)).lua()?;
        Ok(folder.to_string_lossy().into_owned())
    }
    /// Write a subproject as a project folder of its own at `dir`, a new
    /// or empty folder. Its parts become the project's parts and its
    /// master the master. A subproject that follows the song's tempo or
    /// meter gets the song's from its first block. Its media are copied
    /// into `media/`. The song does not change. Returns `path` (the
    /// new `project.toml`), `parts`, `media` (the files copied),
    /// `missing` and `changes`.
    fn nest_export(_, sh, id: u64, dir: String) -> Exported {
        sh.session.borrow_mut().nest_export(NestId(id), Path::new(&dir)).lua()
    }
    /// Write a view as a project folder of its own at `dir`, a new or
    /// empty folder: copies of `parts` with their devices, their clips
    /// and lanes from `from` to `to` (beats of their place) from beat
    /// 0, the markers and regions inside, and the tempo and meter of the
    /// time. A route to a part outside the view is cut, and `changes`
    /// tells each cut. The song does not change. Returns what
    /// `nest_export` returns.
    fn scope_export(_, sh, opts: Data<ExportOpts>, dir: String) -> Exported {
        sh.session.borrow_mut().scope_export(opts.0, Path::new(&dir)).lua()
    }
    /// Write the whole song as a project folder of its own at `dir`, a
    /// new or empty folder, with its media copied into `media/`. The
    /// song does not change, and its own folder stays the same. Returns
    /// what `nest_export` returns.
    fn song_export(_, sh, dir: String) -> Exported { sh.session.borrow_mut().song_export(Path::new(&dir)).lua() }
    /// Change a subproject: a table of the entries to change (`name`,
    /// `length`, `tempo`, `meter`, `kind`, `marks`, `regions`,
    /// `key_changes`, `meta`), as `nest_get` gives them, or one `key` and
    /// its value.
    /// @type function(id: integer, patch: types.Nest)
    /// @type function(id: integer, key: string, value: nil)
    fn nest_set(lua, sh, id: u64, key: Raw, value: Raw) -> () {
        let mut session = sh.session.borrow_mut();
        for (key, value) in changes(lua, key.0, value.0)? {
            let value: Value = from_lua(lua, value)?;
            session.doc.nest_set(NestId(id), &key, value).lua()?;
        }
        Ok(())
    }
}
