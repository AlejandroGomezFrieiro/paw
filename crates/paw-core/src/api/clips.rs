//! `paw.api`: clips, their media, notes and controllers, and cues.

#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::borrow::Cow;

use mlua::{FromLua, Lua, Table, Value as LuaValue};
use schemars::{JsonSchema, Schema, SchemaGenerator};

use crate::doorbell::Woken;
use crate::model::{AudioEdit, ClipContent, Control, CustomContent, Id, Note, Velocity};
use crate::rows::WindowTime;
use crate::session::controls::reads::ControlChanges;
use crate::session::controls::{ControlRange, owner_places};
use crate::session::cues::{CueOpts, CueState};
use crate::session::file_marks::{Cues, read_cues};
use crate::session::media::{MediaCollected, MediaFile, MediaFound};
use crate::session::notes::{NoteChange, NoteColumns, NoteRange, NotesEdit};
use crate::session::snap::{NoteSelection, NoteSpan, Snap};
use crate::session::written::{WrittenChange, WrittenTime};
use crate::session::search::{ClipWords, FieldTest, NameHit};
use crate::keymap::NoteGrid;
use crate::session::{FoundNotes, ClipEdits, ClipSnapshot, ClipJobApplied, ClipJobAsked, ClipOpts, ClipView, CustomSet, Lines, Played, Rendered, Session, TakeData, TakesData, Trace};
use crate::model::provenance::Freshness;

use super::kind_data::KindOptions;
use super::typed::{Data, Last, Many, Raw};
use super::{LuaResult, from_lua, patch};

/// A table of `meta`, or of one key of it.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
struct MetaTable(#[serde(deserialize_with = "crate::session::table")] serde_json::Map<String, serde_json::Value>);

impl MetaTable {
    /// The table that `f` makes of this one.
    fn change(self, f: impl FnOnce(serde_json::Value) -> serde_json::Value) -> Self {
        match f(serde_json::Value::Object(self.0)) {
            serde_json::Value::Object(table) => Self(table),
            _ => Self(serde_json::Map::new()),
        }
    }
}

impl JsonSchema for MetaTable {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Meta".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "x-teal": "Meta" })
    }
}

/// A size that a script gives in `unit` bytes, in whole bytes. It is refused
/// when it is not a number, is below 0, or is more than a disk holds.
fn size_in_bytes(what: &str, amount: f64, unit: f64) -> anyhow::Result<u64> {
    const MOST: f64 = 9.0e15;
    let bytes = amount * unit;
    if !bytes.is_finite() || !(0.0..=MOST).contains(&bytes) {
        anyhow::bail!("{what} is a number of at least 0 and not more than a disk holds, not {amount}");
    }
    Ok(bytes.round() as u64)
}

/// A note's place in its clip as Lua counts it, from 1, turned into ours.
fn note_index(index: usize) -> mlua::Result<usize> {
    index
        .checked_sub(1)
        .ok_or_else(|| mlua::Error::runtime("notes are counted from 1"))
}

/// A warp marker's place as Lua counts it, from 1, turned into ours.
fn warp_index(index: usize) -> mlua::Result<usize> {
    index
        .checked_sub(1)
        .ok_or_else(|| mlua::Error::runtime("warp markers count from 1"))
}

/// The columns of `paw.api.notes_set`, read straight from their lists: no
/// table for each note. A key that is not a column is an error, as
/// `deny_unknown_fields` gives for the other note calls.
struct Columns(NoteColumns);

impl FromLua for Columns {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        const KEYS: [&str; 6] = ["clip", "place", "start", "length", "pitch", "velocity"];
        let table = Table::from_lua(value, lua)?;
        for pair in table.pairs::<LuaValue, LuaValue>() {
            let (key, _) = pair?;
            let known = matches!(&key, LuaValue::String(name) if name.to_str().is_ok_and(|name| KEYS.contains(&&*name)));
            if !known {
                return Err(mlua::Error::runtime(format!(
                    "the columns are {}, not `{}`",
                    KEYS.join(", "),
                    key.to_string()?
                )));
            }
        }
        let needed = |name: &str| mlua::Error::runtime(format!("the columns need `{name}`"));
        let place: Vec<usize> = table.raw_get::<Option<_>>("place")?.ok_or_else(|| needed("place"))?;
        Ok(Self(NoteColumns {
            clip: table.raw_get::<Option<_>>("clip")?.ok_or_else(|| needed("clip"))?,
            place: place.into_iter().map(note_index).collect::<mlua::Result<_>>()?,
            start: table.raw_get("start")?,
            length: table.raw_get("length")?,
            pitch: table.raw_get("pitch")?,
            velocity: table.raw_get("velocity")?,
        }))
    }
}

impl JsonSchema for Columns {
    fn schema_name() -> Cow<'static, str> {
        NoteColumns::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        NoteColumns::json_schema(generator)
    }
}

/// Notes from Lua. Well-formed lists of note tables are read directly;
/// anything else goes through serde, so that what is accepted and the errors
/// for what is not stay exactly those of `from_lua`.
struct NoteList(Vec<Note>);

impl NoteList {
    fn direct(value: &LuaValue) -> Option<Vec<Note>> {
        let LuaValue::Table(list) = value else {
            return None;
        };
        let len = list.raw_len();
        if list.pairs::<LuaValue, LuaValue>().count() != len {
            return None;
        }
        let int = |v: LuaValue| match v {
            LuaValue::Integer(i) => u8::try_from(i).ok(),
            _ => None,
        };
        let num = |v: LuaValue| match v {
            LuaValue::Integer(i) => Some(i as f64),
            LuaValue::Number(n) => Some(n),
            _ => None,
        };
        let mut notes = Vec::with_capacity(len);
        for i in 1..=len {
            let LuaValue::Table(note) = list.raw_get::<LuaValue>(i).ok()? else {
                return None;
            };
            let velocity = match note.raw_get::<LuaValue>("velocity").ok()? {
                LuaValue::Nil => 100,
                v => int(v)?,
            };
            // A note that carries a lyric, data of an extension's, or an
            // attribute, goes the long way.
            if ["meta", "attr", "lyric"].iter().any(|key| note.raw_get::<LuaValue>(*key).map_or(true, |v| !v.is_nil())) {
                return None;
            }
            notes.push(Note {
                start: num(note.raw_get("start").ok()?)?,
                length: num(note.raw_get("length").ok()?)?,
                pitch: int(note.raw_get("pitch").ok()?)?,
                velocity: Velocity(velocity),
                meta: Default::default(),
                lyric: None,
                id: match note.raw_get::<LuaValue>("id").ok()? {
                    LuaValue::Nil => 0,
                    LuaValue::Integer(i) => u64::try_from(i).ok()?,
                    LuaValue::Number(n) if n >= 0.0 && n.fract() == 0.0 => n as u64,
                    _ => return None,
                },
                attr: None,
            });
        }
        Some(notes)
    }
}

impl FromLua for NoteList {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        match Self::direct(&value) {
            Some(notes) => Ok(Self(notes)),
            None => from_lua(lua, value).map(Self),
        }
    }
}

impl JsonSchema for NoteList {
    fn schema_name() -> Cow<'static, str> {
        Vec::<Note>::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        Vec::<Note>::json_schema(generator)
    }
}

/// What `clip_notes` gives: the notes, and with a range the place of each.
type NotesFound<'a> = Many<(Vec<&'a Note>, Last<Vec<usize>>)>;

/// The notes of a MIDI clip, or with `range` only those in it and the place
/// of each in the whole list, from 1.
fn notes_of(session: &Session, id: Id, range: Option<NoteRange>) -> mlua::Result<NotesFound<'_>> {
    let Some(range) = range else {
        return Ok(Many((session.doc.clip_notes(id).lua()?.iter().collect(), Last(None))));
    };
    let (places, notes) = session.doc.clip_notes_in(id, &range).lua()?.into_iter().map(|(index, note)| (index + 1, note)).unzip();
    Ok(Many((notes, Last(Some(places)))))
}

/// The moves of a MIDI clip, or with `range` only those in it.
fn controls_of(session: &Session, id: Id, range: Option<ControlRange>) -> mlua::Result<Vec<&Control>> {
    match range {
        None => Ok(session.doc.clip_controls(id).lua()?.iter().collect()),
        Some(range) => session.doc.clip_controls_in(id, &range).lua(),
    }
}

/// The edits of an audio clip, none for a clip of another kind.
fn edits_of(session: &Session, id: Id) -> mlua::Result<Vec<AudioEdit>> {
    let clip = session.doc.project.clip(id).ok_or_else(|| mlua::Error::runtime(format!("no clip {id}")))?;
    Ok(match &clip.content {
        ClipContent::Audio { edits, .. } => edits.clone(),
        _ => Vec::new(),
    })
}

/// Set the media store (`megabytes`, 0 for none) and the size to keep, and
/// tidy the store and the bakes in jobs, because a big cache takes a while
/// to look through. Both sizes are checked before any is set. Gives what
/// is set: megabytes, directory.
fn media_store(session: &mut Session, megabytes: Option<f64>, keep: Option<f64>) -> anyhow::Result<Many<(f64, Option<String>)>> {
    let limit = megabytes.map(|m| size_in_bytes("the size of the media store", m, 1_048_576.0)).transpose()?;
    let keep = keep.map(|k| size_in_bytes("the size to keep", k, 1_073_741_824.0)).transpose()?;
    let jobs = session.jobs().clone();
    if let (Some(megabytes), Some(limit)) = (megabytes, limit) {
        let dir = crate::peaks::media_dir(&session.places.dirs);
        session.set_media_store(Some(dir), megabytes);
        if let (Some(keep), Some((dir, _))) = (keep, session.media_store()) {
            let store = paw_engine::DiskStore { dir, limit };
            let _ = jobs.submit(Woken::BAKES, "tidy", move || store.tidy(keep));
        }
        let pins = session.bake_pins();
        if let (Some(keep), Some(bakes)) = (keep, session.bakes_mut()) {
            bakes.limit = keep;
            let bakes = bakes.clone();
            let _ = jobs.submit(Woken::BAKES, "tidy", move || {
                bakes.tidy(&pins);
                bakes.forget_old_peaks();
            });
        }
    }
    Ok(Many(match session.media_store() {
        Some((dir, megabytes)) => (megabytes, Some(dir.to_string_lossy().into_owned())),
        None => (0.0, None),
    }))
}

/// The Teal record of a type whose schema is not made yet: the record of
/// that name in runtime/lua/paw/types.tl, which is written by hand.
fn hand_record(name: &str) -> Schema {
    schemars::json_schema!({ "x-teal": name })
}

/// The `{ min, max, rms }` of each column of a waveform. Teal names one
/// column `types.Peak`.
#[derive(serde::Serialize)]
#[serde(transparent)]
struct Peaks(Vec<[f32; 3]>);

impl JsonSchema for Peaks {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Peaks".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "type": "array", "items": hand_record("Peak") })
    }
}

functions! {
    // --- clips ---
    /// The clips of a part, in timeline order. With `from` and `to`
    /// (beats), only those that overlap that stretch: a view that shows
    /// part of the song asks for what it shows.
    fn clip_list(_, sh, part: Id, from: Option<f64>, to: Option<f64>) -> Vec<ClipView<'_>> =
        sh.session.borrow().clip_list_in(part, from.zip(to)).lua();
    /// A clip, with its kind and the fields of its kind.
    fn clip_get(_, sh, id: Id) -> ClipView<'_> = sh.session.borrow().clip_view(id).lua();
    /// The id of the clip of the part `part` that covers `beat`: the later
    /// one where two clips overlap. Nil when no clip covers it.
    fn clip_under(_, sh, part: Id, beat: f64) -> Option<Id> {
        Ok(crate::session::clip_under(&sh.session.borrow().doc.project, part, beat).map(|clip| clip.id))
    }
    /// How many beats after its start a MIDI clip plays its notes: its
    /// length, or for a piece of a comp the end of its run of pieces
    /// that touch end to start, so a note plays whole across an edge
    /// between them. `paw.notes.as_played` reads it.
    fn clip_notes_reach(_, sh, id: Id) -> f64 { sh.session.borrow().clip_notes_reach(id).lua() }
    /// The takes of a clip, each with what it holds as the clip would
    /// hold it if the take played; the take that plays holds nothing, as
    /// it is the clip's own. Nil for a clip with one take. `clip_get`
    /// gives the names without the content, which is quicker. With
    /// `start` and `stop` (beats from the start of the clip), the takes
    /// of that piece of it, as `clip_takes_piece` gives them.
    fn clip_takes(_, sh, id: Id, start: Option<f64>, stop: Option<f64>, shift: Option<f64>) -> Option<TakesData> {
        sh.session.borrow().doc.clip_takes(id, start.zip(stop), shift).lua()
    }
    /// Take `index` of a clip (from 1): its name, its provenance when a
    /// producer made it, and what the clip would hold if it played.
    fn clip_take(_, sh, id: Id, index: usize) -> TakeData { sh.session.borrow().doc.clip_take(id, index).lua() }
    /// Play take `index` of a clip (from 1). The clip and the take swap
    /// what they hold, so a clip of many notes changes take at once.
    fn clip_take_select(_, sh, id: Id, index: usize) -> () {
        sh.session.borrow_mut().doc.clip_take_select(id, index).lua()
    }
    /// Keep what a clip plays as a take, named `first` when it has no
    /// takes yet, and go on in a copy of it named `name`, which plays.
    /// Gives the number of the new take.
    fn clip_take_new(_, sh, id: Id, first: String, name: String) -> usize {
        sh.session.borrow_mut().doc.clip_take_new(id, &first, &name).lua()
    }
    /// Throw away take `index` of a clip. When it plays, the take before
    /// it plays. With one take left, the clip has no takes.
    fn clip_take_remove(_, sh, id: Id, index: usize) -> () {
        sh.session.borrow_mut().doc.clip_take_remove(id, index).lua()
    }
    /// Put a list of takes in place of the takes of a clip, as
    /// `clip_takes` gives them; nil takes them away and the clip keeps
    /// what it plays. An entry can say `from = n` in place of its
    /// content: it holds what take `n` of the clip holds now.
    fn clip_takes_set(_, sh, id: Id, takes: Option<Data<TakesData>>) -> () {
        sh.session.borrow_mut().doc.clip_takes_set(id, takes.map(|t| t.0)).lua()
    }
    /// Give clip `into` the takes of the piece of clip `from` between
    /// `start` and `stop`, in beats from the start of `from`: what a cut
    /// gives each piece. Each take keeps the notes that start in the
    /// piece, whole, and their moves. A looped clip gives all its notes,
    /// moved by `shift`.
    fn clip_takes_piece(_, sh, into: Id, from: Id, start: f64, stop: f64, shift: Option<f64>) -> () {
        sh.session.borrow_mut().doc.clip_takes_piece(into, from, (start, stop), shift).lua()
    }
    /// Move the notes of the takes of a clip that do not play by `by`
    /// beats, as a trim of its start moves its own.
    fn clip_takes_shift(_, sh, id: Id, by: f64) -> () {
        sh.session.borrow_mut().doc.clip_takes_shift(id, by).lua()
    }
    /// Add the takes of clip `next` to those of clip `id`, as from the end
    /// of `id`: the takes of a join of two pieces side by side.
    fn clip_takes_join(_, sh, id: Id, next: Id) -> () {
        sh.session.borrow_mut().doc.clip_takes_join(id, next).lua()
    }
    /// What clip `id` keeps in `meta` for the piece of it from beat `from`
    /// to beat `to` of the clip: the keys that declare their times
    /// (`paw.meta.define`), cut to the piece. The other keys aren't in it.
    fn clip_meta_piece(_, sh, id: Id, from: f64, to: f64) -> MetaTable {
        sh.session.borrow().clip_meta_piece(id, (from, to)).map(MetaTable).lua()
    }
    /// Move what a clip keeps in `meta` at a time (`paw.meta.define`) by
    /// `by` beats, as a trim of its start moves the notes. With `scale`, the
    /// times are first made that many times as far from the start. The other
    /// clips of a link have the same notes, so theirs move too.
    fn clip_move_times(_, sh, id: Id, by: f64, scale: Option<f64>) -> () {
        sh.session.borrow_mut().clip_move_times(id, by, scale).lua()
    }
    /// Add what clip `next` keeps in `meta` at a time (`paw.meta.define`)
    /// to clip `id`, which starts before it: the marks of a join. What a
    /// cut put in both clips is there once.
    fn clip_join_times(_, sh, id: Id, next: Id) -> () {
        sh.session.borrow_mut().clip_join_times(id, next).lua()
    }
    /// The value `value` of the key `key` of a clip's `meta`, as the clip
    /// shows it from beat `from` to beat `length`: without the items that
    /// lie outside. An item from before the clip that still holds is at
    /// `from`, and has its own beat in `past`. An item that goes on to the
    /// end stops a thousandth of a beat before it. Nil when the key declares
    /// no times.
    fn meta_shown(_, sh, key: String, value: Data<MetaTable>, from: f64, length: f64) -> Option<MetaTable> {
        let times = sh.session.borrow().doc.meta_times();
        Ok(times.get(&key).map(|times| value.0.change(|value| times.shown(&value, from, length))))
    }
    /// The value of the key `key` to keep in a clip's `meta`, after an edit
    /// made `after` of what `meta_shown` gave of `value`: an item that the
    /// edit left alone keeps its place, also outside the clip.
    fn meta_put_back(_, sh, key: String, value: Data<MetaTable>, after: Data<MetaTable>, from: f64, length: f64) -> MetaTable {
        let times = sh.session.borrow().doc.meta_times();
        let kept = serde_json::Value::Object(value.0.0);
        Ok(match times.get(&key) {
            Some(times) => after.0.change(|after| times.put_back(&kept, after, from, length)),
            None => after.0,
        })
    }
    /// Whether take `index` of a clip (from 1) is what its producer makes
    /// now: "fresh", "stale" when a clip that the producer read changed
    /// or is gone, or "absent" when no producer of its kind is defined.
    /// Nil for a take that no producer made. paw computes it each time
    /// and never saves it.
    fn clip_take_freshness(_, sh, id: Id, index: usize) -> Option<Freshness> {
        sh.session.borrow().doc.clip_take_freshness(id, index).lua()
    }
    /// Make a source take of the derived take that a clip plays: a copy
    /// named `name`, which plays and can be edited, and which keeps the
    /// provenance of the derived take as `rendered`. The derived take
    /// stays. One undo step. Gives the number of the new take.
    fn clip_take_render(_, sh, id: Id, name: String) -> usize {
        sh.session.borrow_mut().doc.clip_take_render(id, &name).lua()
    }
    /// Cut the provenance of take `index` of a clip (from 1): a derived
    /// take becomes a source take that you can edit, and a rendered take
    /// forgets what it was rendered from. No producer makes it again. One
    /// undo step. Gives the kind of the producer that made it.
    fn clip_take_detach(_, sh, id: Id, index: usize) -> String {
        sh.session.borrow_mut().doc.clip_take_detach(id, index).lua()
    }
    /// The hash of the content of the clips `ids` now, in order, as the
    /// provenance of a derived take keeps it in `source`.
    fn clips_hash(_, sh, ids: Vec<Id>) -> String {
        Ok(sh.session.borrow().doc.clips_hash(&ids).lua()?.to_string())
    }
    /// True if every note of a clip, and of each of its takes, starts
    /// inside the clip.
    fn clip_takes_within(_, sh, id: Id) -> bool { sh.session.borrow().doc.clip_takes_within(id).lua() }
    /// Where new recordings and bounces go: `media` beside the project
    /// file, or the user's data directory before the project has one.
    fn media_dir(_, sh) -> String {
        Ok(sh.session.borrow().media_dir().to_string_lossy().into_owned())
    }
    /// A path in the media folder for a new file named from `name` (a
    /// name, not a path): `name`, or `stem-2.ext` and so on when a file
    /// has that name or paw writes one there now. The folder is made when
    /// it is missing. paw keeps the path as its own until a render to it
    /// starts, or for ten minutes.
    fn media_new_path(_, sh, name: String) -> String {
        let path = sh.session.borrow_mut().media_new_path(&name).lua()?;
        Ok(path.to_string_lossy().into_owned())
    }
    /// The sound files of the project (session/media.rs): the files that paw
    /// cannot find, links to new paths, and copies into the folder of the project.
    fn media_list(_, sh) -> Vec<MediaFile> { Ok(sh.session.borrow().media_list()) }
    /// Long files are played from the disk: past how many megabytes of
    /// decoded sound (0: never), and how many gigabytes of it are kept
    /// between runs. With no arguments, what is set: megabytes, directory.
    fn media_store(_, sh, megabytes: Option<f64>, keep: Option<f64>) -> Many<(f64, Option<String>)> {
        media_store(&mut sh.session.borrow_mut(), megabytes, keep).lua()
    }
    /// How many times paw gave back the pages of a sound file that it plays
    /// from the disk. For tests: resident memory also depends on the machine.
    fn media_releases(_, sh, file: String) -> u64 {
        Ok(sh.session.borrow().media_releases(file.as_ref()))
    }
    /// The files that the clips of the project play and that are not there.
    fn media_missing(_, sh) -> Vec<std::path::PathBuf> { Ok(sh.session.borrow().media_missing()) }
    /// Point the clips that play `from` at `to`, and look beside `to` for
    /// the other missing files. A file with other bytes than `from` had is
    /// refused, unless `anyway`.
    fn media_relink(_, sh, from: String, to: String, anyway: Option<bool>) -> MediaFound {
        sh.session.borrow_mut().media_relink(from.as_ref(), to.as_ref(), anyway.unwrap_or(false)).lua()
    }
    /// Look for each missing file in the folder `dir` and the folders in
    /// it, and point the clips at what it finds.
    fn media_search(_, sh, dir: String) -> MediaFound {
        sh.session.borrow_mut().media_search(dir.as_ref()).lua()
    }
    /// Copy each file that the project plays from outside its folder into
    /// `media` beside the project file, and point the clips at the copies.
    fn media_collect(_, sh) -> MediaCollected { sh.session.borrow_mut().media_collect().lua() }
    /// Copy the file `file` into the media folder of the project, and give
    /// the path of the copy.
    fn media_adopt(_, sh, file: String) -> String {
        let path = sh.session.borrow_mut().media_adopt(file.as_ref()).lua()?;
        Ok(path.to_string_lossy().into_owned())
    }
    /// The cue points of the sound file `file`, in the order of their
    /// time: seconds from the start of the file, and the label and the
    /// note that the file gives each. A file that is not a WAV has none.
    /// paw reads the first `limit` points (1000), and `left_out` counts
    /// the others.
    fn media_cues(_, _sh, file: String) -> Cues { read_cues(file.as_ref()).lua() }
    /// Play an audio clip backwards, an operation that leaves the source
    /// file alone (session/clipops.rs).
    fn clip_reverse(_, sh, id: Id) -> ClipEdits { sh.session.borrow_mut().clip_reverse(id).lua() }
    /// Add an edit to an audio clip's edit list (`edits.rs`): `{ kind =
    /// "gain", from, to, db }` or `{ kind = "pencil", at, channel, values }`,
    /// in seconds from where the clip starts in its sound. Returns how many
    /// edits it has.
    fn clip_edit_add(_, sh, id: Id, edit: Data<AudioEdit>) -> usize {
        sh.session.borrow_mut().clip_edit_add(id, edit.0).lua()
    }
    /// Take away an audio clip's edit list. Returns how many edits it had.
    fn clip_edits_clear(_, sh, id: Id) -> usize { sh.session.borrow_mut().clip_edits_clear(id).lua() }
    /// An audio clip's edit list, as `clip_edit_add` takes its edits (with
    /// times in seconds of its sound).
    fn clip_edits(_, sh, id: Id) -> Vec<AudioEdit> { edits_of(&sh.session.borrow(), id) }
    /// Start a job that brings the loudest sample of an audio clip to `level`
    /// dB (0) by its gain. It returns at once; `clip.job` says when the work
    /// ended, and `clip_job_apply` lands it.
    fn clip_normalize(_, sh, id: Id, level: Option<f64>) -> ClipJobAsked {
        sh.session.borrow_mut().clip_normalize(id, level.unwrap_or(0.0)).lua()
    }
    /// Start a job that glues audio clips of one part into one clip that plays a
    /// new file, as `clip_normalize` starts a normalize.
    fn clip_glue(_, sh, ids: Vec<Id>) -> ClipJobAsked { sh.session.borrow_mut().clip_glue(&ids).lua() }
    /// Land the result of a clip job that ended, as one edit: `state` is "done",
    /// or "changed" or "gone" when what the result depends on is not as it
    /// was. The file of a glue that lands nowhere goes to `unused/`.
    fn clip_job_apply(_, sh, job: u64) -> ClipJobApplied { sh.session.borrow_mut().clip_job_apply(job).lua() }
    /// Stop a clip job, or drop the result of one that ended: nothing lands,
    /// and the file of a glue goes to `unused/`. Returns whether it was there.
    fn clip_job_cancel(_, sh, job: u64) -> bool { Ok(sh.session.borrow_mut().clip_job_cancel(job)) }
    /// Add a warp marker to an audio clip at `beat` (`session/stretching.rs`).
    /// Gives its place, from 1.
    fn clip_warp_add(_, sh, id: Id, beat: f64) -> usize {
        Ok(sh.session.borrow_mut().warp_add(id, beat).lua()? + 1)
    }
    /// Move warp marker `index` (from 1) of an audio clip to `beat`. Gives
    /// its new place.
    fn clip_warp_move(_, sh, id: Id, index: usize, beat: f64) -> usize {
        let index = warp_index(index)?;
        Ok(sh.session.borrow_mut().warp_move(id, index, beat).lua()? + 1)
    }
    /// Take away warp marker `index` (from 1) of an audio clip.
    fn clip_warp_remove(_, sh, id: Id, index: usize) -> () {
        let index = warp_index(index)?;
        sh.session.borrow_mut().warp_remove(id, index).lua()
    }
    /// Beats of sound left in an audio clip's file from where the clip starts in it.
    fn clip_source_length(_, sh, id: Id) -> f64 { sh.session.borrow_mut().clip_source_length(id).lua() }
    /// A clip of a defined kind: `kind` is its name, with `data` and `length`, and
    /// `version`, `timeline`, `offset`, `media`, `sound` and `signals` as `clip_custom` gives them.
    fn clip_add(_, sh, part: Id, opts: Option<KindOptions<ClipOpts>>) -> Id {
        sh.session.borrow_mut().clip_add(part, opts.map(|o| o.0).unwrap_or_default()).lua()
    }
    /// The content of a clip of a defined kind, as the project saves it:
    /// `{ type, version?, timeline?, offset?, data, media?, sound?, signals? }`.
    /// `data` is `{ json = value }`, a plain value (tables, strings, numbers,
    /// booleans; a JSON null reads as nil), or `{ text = { ext, text } }`,
    /// UTF-8 text in the kind's own format.
    fn clip_custom(_, sh, id: Id) -> &CustomContent = sh.session.borrow().doc.clip_custom(id).lua();
    /// Replace what a custom clip's kind compiled, as one undo step: `data`
    /// (required), `media`, `sound` (a MIDI or audio content) and `signals`
    /// are all replaced (absent: none); `version`, `timeline` and `offset`
    /// stay as they are when absent. The data and the signals' bodies are
    /// plain values: a function, `userdata`, `cdata`, a table that holds itself,
    /// NaN, an infinite number or a string that is not UTF-8 is refused with
    /// where it is (`.frames[3]: a function is not data`), and so is data
    /// over 1 MB. Binary or big data goes in a media file.
    fn clip_set_custom(_, sh, id: Id, set: KindOptions<CustomSet>) -> () {
        sh.session.borrow_mut().doc.clip_set_custom(id, set.0).lua()
    }
    /// The clip as plain data, as `paw.restore_clip` takes it: what
    /// `clip_add` takes, whether it is muted, its takes, and the notes and
    /// moves of a MIDI clip (`Clip:snapshot`).
    fn clip_snapshot(_, sh, id: Id) -> ClipSnapshot {
        sh.session.borrow().clip_snapshot(id).lua()
    }
    /// Take a clip away.
    fn clip_remove(_, sh, id: Id) -> () { sh.session.borrow_mut().doc.clip_remove(id).lua() }
    /// Put a linked copy of a MIDI clip right after it, and return the
    /// id of the copy. The clips of a link share their notes and
    /// controller moves: an edit of one changes all of them. A clip that
    /// has no link yet starts one, named after the clip. `clip_get`
    /// gives a linked clip's `link` and `link_count`.
    fn clip_link(_, sh, id: Id) -> Id { sh.session.borrow_mut().doc.clip_link(id).lua() }
    /// Take a clip out of its link. It keeps its notes, and edits of it no
    /// longer change the other clips.
    fn clip_unlink(_, sh, id: Id) -> () { sh.session.borrow_mut().doc.clip_unlink(id).lua() }
    /// Render the first `count` modifiers of a MIDI clip, or all of them
    /// when `count` is nil, as one undo step. Their result becomes the
    /// notes and controller moves of the clip, and they leave its
    /// `modifiers`. It fails on a linked clip, and on a modifier in those
    /// entries that can't run. Gives the number of modifiers that it
    /// rendered, the number of notes of the clip after it, and the number
    /// of notes that a modifier left out.
    fn clip_render(_, sh, id: Id, count: Option<usize>) -> Rendered {
        sh.session.borrow_mut().clip_render(id, count).lua()
    }

    // --- cues (session/cues.rs) ---
    /// The cues of a part. A clip goes off the timeline with
    /// `clip_add(part, { cue = true, ... })`: it starts at 0, loops over
    /// its length, and plays only when cued. You edit it as a usual clip;
    /// `clip_set(id, "part", other)` moves it.
    fn cue_list(_, sh, part: Id) -> Vec<ClipView<'_>> = sh.session.borrow().cue_list(part).lua();
    /// Copy a clip, with its `meta`, off the timeline of a part. Returns the copy's id.
    fn clip_to_cues(_, sh, id: Id, part: Id) -> Id {
        sh.session.borrow_mut().doc.clip_to_cues(id, part).lua()
    }
    /// `{ { part =, clip = id }, { part =, stop = true },
    /// { part =, timeline = true }, ... }`, each with `quantize` (`bar`
    /// when not given: off 1/16 1/8 1/4 beat bar 2bars 4bars), `legato`
    /// and `from`: all on their boundary, timed together by the engine.
    fn cue(_, sh, list: Data<Vec<CueOpts>>) -> () { sh.session.borrow_mut().cue(list.0).lua() }
    /// What each part plays and has in its queue, in the last report of the engine.
    fn cue_state(_, sh) -> Vec<CueState> { Ok(sh.session.borrow().cue_state()) }
    /// Change a clip: a table of the entries to change, as `clip_get`
    /// gives them, or one `key` and its value. Only the key form clears
    /// an entry (`nil`).
    /// @type function(id: integer, patch: types.ClipChanges)
    /// @type function(id: integer, key: string, value: nil)
    fn clip_set(lua, sh, id: Id, key: Raw, value: Raw) -> () {
        let patch: crate::session::ClipPatch = patch(lua, key.0, value.0)?;
        sh.session.borrow_mut().clip_patch(id, patch).lua()
    }
    /// `n` { min, max, rms } for the sound that an audio clip plays, each
    /// for an equal stretch of beats: from beat `from` to beat `to` of the
    /// clip (0 is its start), else all of it. A point gives the sound
    /// that starts in its stretch, and silence outside the clip. Kept, so
    /// a view can ask for it each frame.
    fn clip_peaks(_, sh, id: Id, n: usize, from: Option<f64>, to: Option<f64>) -> Peaks {
        sh.session.borrow_mut().clip_peaks(id, n, from, to).lua().map(Peaks)
    }
    /// The slices of an audio clip, in beats from its start: where each
    /// hit or note of its sound starts and ends, and whether it is quiet
    /// (more than 24 dB under the loud level of its file). A slice starts
    /// at the foot of an onset (`measure_onsets`) that `sensitivity` keeps
    /// (0 to 1, 0.5 when not given), or where sound starts after a silence
    /// (45 dB under the loud level). The onsets of a file are measured once,
    /// on a job: until it ends, `measuring` is true and the list is empty,
    /// and the event `changed` says when it ends. A looped clip has none.
    fn clip_slices(_, sh, id: Id, sensitivity: Option<f64>) -> crate::session::ClipSlices {
        let sensitivity = sensitivity.unwrap_or(paw_measure::DEFAULT_SENSITIVITY);
        sh.session.borrow_mut().clip_slices(id, sensitivity).lua()
    }
    /// `n` { min, max, rms } for take `index` (from 1) of an audio clip,
    /// across the beats `from` to `to` of the clip (all of it when nil), as
    /// `clip_peaks` gives the clip's. The take that plays is the clip's own
    /// sound. Another take is its file, stretched in time as the clip
    /// stretches its own, in the time `time` of the window (`paw.time`), and
    /// repeated as a looped clip repeats. Nothing for a missing file.
    fn take_peaks(_, sh, id: Id, index: usize, n: usize, from: Option<f64>, to: Option<f64>, time: Option<Data<WindowTime>>) -> Peaks {
        let time = time.map(|t| t.0).unwrap_or_default();
        sh.session.borrow_mut().take_peaks(id, index, n, from, to, time).lua().map(Peaks)
    }
    /// `n` { min, max, rms } for `seconds` of a sound file from `offset`
    /// seconds: the sound that the other takes of a clip would play.
    fn media_peaks(_, sh, file: String, offset: f64, seconds: f64, n: usize) -> Peaks {
        sh.session.borrow_mut().media_peaks(file.as_ref(), offset, seconds, n).lua().map(Peaks)
    }
    /// The notes of a MIDI clip, in the order of their start. With a range
    /// `{ from, to, low, high }` (beats in the clip, pitches), only the notes
    /// that sound in it. The second value is then the place of each note in
    /// the whole list.
    fn clip_notes(_, sh, id: Id, range: Option<Data<NoteRange>>) -> NotesFound<'_> =
        notes_of(&sh.session.borrow(), id, range.map(|r| r.0));
    /// The MIDI clips of a part that have notes that pass every test of a
    /// query, in timeline order, each with those notes and the place of
    /// each in the clip (from 1). `paw.query` gives the tests that the
    /// fields of the project answer. With `only`, only the clips of the
    /// part that are in it.
    fn note_find(_, sh, part: Id, tests: Data<Vec<FieldTest>>, only: Option<Vec<Id>>) -> Vec<FoundNotes<'_>> =
        sh.session.borrow().note_find(part, only.as_deref(), &tests.0).lua();
    /// The clips of a part that pass every test of a query, in timeline
    /// order, as `clip_list` gives them.
    fn clip_find(_, sh, part: Id, tests: Data<Vec<FieldTest>>) -> Vec<ClipView<'_>> =
        sh.session.borrow().clip_find(part, &tests.0).lua();
    /// The words of the clips of a part that a search reads, in timeline
    /// order: the name and comment of each clip, and its notes that have
    /// a lyric or `meta`.
    fn clip_words(_, sh, part: Id) -> Vec<ClipWords<'_>> = sh.session.borrow().doc.clip_words(part).lua();
    /// The rows of `parts` whose part has a name that `pattern` finds, and
    /// the clips on them with such a name: a part's hit has no `start`, a
    /// clip's hit has the clip's start. The pattern is read as
    /// `name_match` reads it. `/` in the arrange view reads it.
    fn name_find(_, sh, parts: Vec<Id>, pattern: String) -> Vec<NameHit> =
        sh.session.borrow().doc.name_find(&parts, &pattern).lua();
    /// What a MIDI clip plays: its notes through the modifier stack of the
    /// clip and then the stack of its lane, as the engine plays them. Each
    /// note that plays keeps the `id` of the note it comes from. `ink` is
    /// how many entries at the top of the stack of the clip a view shows
    /// as the notes themselves (0 when nil): `moved`, `made` and
    /// `dropped` compare what plays with the notes after those entries.
    /// With a range `{ from, to, low, high }`, only what sounds in it.
    /// An entry of an extension that has not run yet passes its notes
    /// through, and `waits` says so.
    fn clip_played(_, sh, id: Id, range: Option<Data<NoteRange>>, ink: Option<usize>) -> Played {
        let range = range.map(|r| r.0).unwrap_or_default();
        sh.session.borrow().clip_played(id, &range, ink.unwrap_or(0)).lua()
    }
    /// What the note `note` (its id) of a MIDI clip plays, entry by entry
    /// after the first `ink` entries of the stack of the clip: the note
    /// as those entries leave it, and each entry that changes what it
    /// plays, with the notes after that entry. `K` in the piano roll
    /// says it in words.
    fn clip_played_note(_, sh, id: Id, note: u64, ink: Option<usize>) -> Trace {
        sh.session.borrow().clip_played_note(id, note, ink.unwrap_or(0)).lua()
    }
    /// The note on `pitch` that sounds at `beat`, and its place in the notes of
    /// the clip. Nothing when there is no such note.
    fn clip_note_at(_, sh, id: Id, pitch: u8, beat: f64) -> Many<(Option<&Note>, Option<usize>)> =
        sh.session.borrow().doc.clip_note_at(id, pitch, beat).lua().map(|found| {
            Many(found.map_or((None, None), |(index, note)| (Some(note), Some(index + 1))))
        });
    /// One note at a time, by its place in the notes of the clip (from 1).
    /// The functions that add and change a note return its new place,
    /// because the notes stay in the order of their start.
    fn clip_note_add(_, sh, id: Id, note: Data<Note>) -> usize {
        Ok(sh.session.borrow_mut().doc.clip_note_add(id, note.0).lua()? + 1)
    }
    /// Change the note at place `index` (from 1) of a clip, and give its new
    /// place.
    fn clip_note_set(_, sh, id: Id, index: usize, fields: Data<NoteChange>) -> usize {
        let index = note_index(index)?;
        Ok(sh.session.borrow_mut().doc.clip_note_set(id, index, &fields.0).lua()? + 1)
    }
    /// Take away the note at place `index` (from 1) of a clip.
    fn clip_note_remove(_, sh, id: Id, index: usize) -> () {
        sh.session.borrow_mut().doc.clip_note_remove(id, note_index(index)?).lua()
    }
    /// Several at once, as one edit: `{ set = { { index = 3, start = 1 } },
    /// remove = { 5, 6 }, add = { note, ... } }`. Every index is a note's
    /// place before the call.
    fn clip_notes_edit(_, sh, id: Id, edit: Data<NotesEdit>) -> () {
        let mut edit = edit.0;
        for change in &mut edit.set {
            change.index = change.index.map(note_index).transpose()?;
        }
        for index in &mut edit.remove {
            *index = note_index(*index)?;
        }
        sh.session.borrow_mut().doc.clip_notes_edit(id, edit).lua()
    }
    /// Many notes of many clips at once, as one edit, given as lists of the
    /// same length: `{ clip = { 4, 4, 7 }, place = { 1, 2, 1 }, start = { 0, 0.5, 2 } }`.
    /// Entry i is about the note at place `place[i]` of clip `clip[i]`,
    /// its place before the call. A list left out of `start`, `length`,
    /// `pitch` and `velocity` keeps that value of each note.
    fn notes_set(_, sh, columns: Columns) -> () { sh.session.borrow_mut().doc.notes_set(&columns.0).lua() }
    /// How many notes a range holds, and the first and the last beat of
    /// the song that one of them starts on: `{ parts = { 2, 3 }, from = 0,
    /// to = 16 }`, or `clips` in place of `parts`, with `only` (clip ids),
    /// `low` and `high` (pitches). A note is in it when it starts from
    /// `from` to before `to`.
    fn note_span(_, sh, selection: Data<NoteSelection>) -> NoteSpan = sh.session.borrow().doc.note_span(&selection.0).lua();
    /// Snap the starts of the notes of a range (as `note_span` takes it) to
    /// `lines`, beats of the song in order, `strength` of the way (0 to 1),
    /// as one edit. Gives how many notes moved.
    fn notes_snap(_, sh, selection: Data<NoteSelection>, snap: Data<Snap>) -> usize =
        sh.session.borrow_mut().doc.notes_snap(&selection.0, snap.0).lua();
    /// The written time that the `meta` of a note keeps: its place and its
    /// length in beats of the clip, for a note that starts at `start` now
    /// (`paw.written`). Nil when no key of it holds one.
    fn note_written(_, sh, meta: Data<MetaTable>, start: f64) -> Option<WrittenTime> {
        Ok(sh.session.borrow().doc.kinds.written_time(&meta.0.0, start))
    }
    /// The `meta` of a note that was at `start` for `length` beats, after
    /// `change`. Nil when it keeps no written time, or when something moved
    /// the note and said nothing: nothing changes then, until
    /// `paw.written.settle`.
    fn note_retime(_, sh, meta: Data<MetaTable>, start: f64, length: f64, change: Data<WrittenChange>) -> Option<MetaTable> {
        let mut meta = meta.0;
        let kept = sh.session.borrow().doc.kinds.retime(&mut meta.0, (start, length), &change.0);
        Ok(kept.then_some(meta))
    }
    /// Where a note with the data `meta` that starts at `start` for `length`
    /// beats starts and ends for a command: at its written time when it
    /// plays less than an eighth of a beat from it, else where it plays
    /// (`paw.written.stands`). With `swung`, a note grid that swings, a note
    /// that is written on a line of the page stands on that line of the grid;
    /// `origin` is the beat of the song where its clip starts.
    fn note_stands(_, sh, meta: Data<MetaTable>, start: f64, length: f64, swung: Option<Data<NoteGrid>>, origin: Option<f64>) -> Many<(f64, f64)> {
        let session = sh.session.borrow();
        let lines = Lines::new(&session.doc.kinds, swung.as_ref().map(|grid| &grid.0), origin.unwrap_or(0.0));
        Ok(Many(lines.stands(&meta.0.0, (start, length))))
    }
    /// The `meta` of a note of a register that a paste puts at `start` of a
    /// clip, at a line of a grid: it plays as late there as when it was
    /// yanked.
    fn note_put(_, sh, meta: Data<MetaTable>, start: f64) -> MetaTable {
        let mut meta = meta.0;
        let kinds = &sh.session.borrow().doc.kinds;
        if let Some(time) = kinds.written_time(&meta.0, start) {
            kinds.put_down(&mut meta.0, start, time.place);
        }
        Ok(meta)
    }
    /// Whether something changed the time of a note of a clip that keeps a
    /// written time, and said nothing (`paw.written.settle`).
    fn clip_unsettled(_, sh, id: Id) -> bool {
        let session = sh.session.borrow();
        Ok(session.doc.kinds.unsettled(session.doc.clip_notes(id).lua()?))
    }
    /// Put `notes` in place of the notes of a MIDI clip, as one edit.
    fn clip_set_notes(_, sh, id: Id, notes: NoteList) -> () {
        sh.session.borrow_mut().doc.clip_set_notes(id, notes.0, false).lua()
    }
    /// Add `notes` to the notes of a MIDI clip, as one edit.
    fn clip_add_notes(_, sh, id: Id, notes: NoteList) -> () {
        sh.session.borrow_mut().doc.clip_set_notes(id, notes.0, true).lua()
    }
    /// Controller, pitch wheel and pressure moves of a MIDI clip:
    /// { start, type = "cc" | "bend" | "pressure", number, value }. With a
    /// range `{ from, to, key, type, number, note }` (beats in the clip, `to`
    /// not included; `note` the id of the note that owns the moves), only
    /// the moves in it.
    fn clip_controls(_, sh, id: Id, range: Option<Data<ControlRange>>) -> Vec<&Control> =
        controls_of(&sh.session.borrow(), id, range.map(|r| r.0));
    /// The id of the note that owns each move of a MIDI clip, in the order
    /// of `clip_controls`: the note on its key that sounds at its start,
    /// and of two such notes the one that started last; 0 for none.
    fn clip_control_owners(_, sh, id: Id) -> Vec<u64> {
        sh.session.borrow().doc.clip_control_owners(id).lua()
    }
    /// What changed in the moves of a MIDI clip and their owners since the
    /// read that gave `token`: in the list of that read, the `removed`
    /// moves from the place `from` are now the moves `added`, which the
    /// notes `owners` own (0 for none). Each other move whose owner
    /// changed has its place in `places` and its new owner in `ids`. With
    /// no token, or a token that is not the last read of the clip, `full`
    /// is true and `added` is every move. A view keeps the moves of a long
    /// clip with this and changes its list in place.
    fn clip_control_changes(_, sh, id: Id, token: Option<u64>) -> ControlChanges<'_> = Ok(sh.control_reads.borrow_mut().read(
        id,
        token,
        sh.session.borrow().doc.clip_controls(id).lua()?,
        &sh.session.borrow().doc.clip_control_owners(id).lua()?,
    ));
    /// The note that owns each move of a list of notes and moves that no
    /// clip holds (a take that does not play), by the rule of
    /// `clip_control_owners`: the place of the note in `notes`, from 1, for
    /// each move in the order of `controls`; 0 for a move of no note.
    fn control_owners(_, _, notes: NoteList, controls: Data<Vec<Control>>) -> Vec<usize> {
        Ok(owner_places(notes.0, &controls.0))
    }
    /// Put `controls` in place of the moves of a MIDI clip in `range`
    /// (as `clip_controls` takes it), as one edit. Each move is in the range.
    fn clip_replace_controls(_, sh, id: Id, range: Data<ControlRange>, controls: Data<Vec<Control>>) -> () {
        sh.session.borrow_mut().doc.clip_replace_controls(id, &range.0, controls.0).lua()
    }
    /// Put `controls` in place of the moves of a MIDI clip, as one edit.
    fn clip_set_controls(_, sh, id: Id, controls: Data<Vec<Control>>) -> () {
        sh.session.borrow_mut().doc.clip_set_controls(id, controls.0).lua()
    }
}

#[cfg(test)]
mod size_tests {
    use super::size_in_bytes;

    #[test]
    fn a_size_is_refused_unless_it_is_a_number_from_0_up_that_a_disk_holds() {
        assert_eq!(size_in_bytes("a size", 0.0, 1_048_576.0).unwrap(), 0);
        assert_eq!(size_in_bytes("a size", 2.0, 1_048_576.0).unwrap(), 2_097_152);
        for bad in [-1.0, f64::NAN, f64::INFINITY, 1e300] {
            let error = size_in_bytes("a size", bad, 1_048_576.0).unwrap_err().to_string();
            assert!(error.starts_with("a size is a number of at least 0"), "{bad}: {error}");
        }
    }
}
