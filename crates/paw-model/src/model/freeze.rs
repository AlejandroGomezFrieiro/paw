//! Frozen parts and blocks: a render with replace (ADR 0025). A freeze
//! renders what a part or a block of a subproject plays to a sound file,
//! and puts the file in a clip of a lane of base audio, `Freeze`. The take
//! of that clip keeps, as `rendered`, the provenance of the render: the
//! producer `freeze`, what it replaces, the devices that it holds and the
//! key of what it was made from ([`key`]). While that clip plays, it
//! replaces what was rendered, so the devices rest:
//!
//! - A part freeze replaces the part: the engine plays the file from the
//!   start of the song in place of the clips and devices of the part, and
//!   of every part whose sound reaches it through outputs (the members of
//!   a group). The fader, pan, mute and sends stay live. The devices of
//!   the part are held (bypassed in the engine, not in the model) and the
//!   parts that feed it are held and silent, as the file holds them.
//! - A block freeze replaces one block (a nest clip) of the part: the clip
//!   of the file plays into the row at the place of the block, and the
//!   block places nothing of its subproject (`sync/nests.rs`). The devices
//!   of the subproject rest when no live block plays it. A block inside a
//!   subproject is rendered where the blocks of its [`block_path`] place
//!   it in the song ([`block_alone`]).
//!
//! - The file of a part inside a subproject starts with the song too, and
//!   has the part at each place where a block plays it. It plays only
//!   while these are the places of the part ([`places`]).
//!
//! A muted `Freeze` lane, or a removed freeze clip, plays the part live
//! again. The bake of the file runs through the bake scheduler
//! (`session/freezing.rs`); the project keeps only the clip.
//!
//! The session can hold further parts the same way without touching the
//! project (`Mapper::held_files` of `sync/mapper.rs`): what narrowing to a
//! group does to the rest of the song, when asked to.

pub mod key;
pub mod places;
pub mod whole;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};

use crate::model::graph::{Role, Routes};
use crate::model::nest::{Blocks, Place, Timing};
use crate::model::provenance::Provenance;
use crate::model::takes::{ClipTake, ClipTakes};
use crate::model::{Clip, ClipContent, Id, NestId, NestPlay, Part, Project, SourceHash, Timebase};
use paw_types::kinds::Version;

/// The kind of the producer of a freeze (`paw.producers`).
pub(crate) const PRODUCER: &str = "freeze";

/// The name that a new lane of the clips of the freezes of a part asks
/// for. The lane is found by the provenance of its clips, not by its name:
/// the part can have a lane of that name already.
pub(crate) const LANE: &str = "Freeze";

/// What the engine plays of a part.
#[derive(Clone, Debug, PartialEq)]
pub enum Played {
    /// Its clips through its devices.
    Live,
    /// This file, from the start of the song, with its devices held.
    Frozen(PathBuf),
    /// Nothing: its sound is in a frozen part it feeds.
    Held,
}

/// What the clip of a freeze replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replaces {
    /// The part that holds the clip.
    Part,
    /// The block (a nest clip) of that part with this id.
    Block(Id),
}

impl Replaces {
    /// What a freeze with the provenance `made` replaces: a block when its
    /// params say `scope = "block"` and its one input is the block.
    fn of(made: &Provenance) -> Self {
        match (made.params.get("scope").and_then(serde_json::Value::as_str), made.inputs.first()) {
            (Some("block"), Some(&block)) => Self::Block(block),
            _ => Self::Part,
        }
    }
}

/// The provenance of the freeze that `clip` plays: the `rendered` record
/// of its playing take, when the producer `freeze` made it.
pub fn freeze_of(clip: &Clip) -> Option<&Provenance> {
    let takes = clip.takes.as_deref()?;
    let made = takes.list.get(takes.active)?.rendered.as_ref()?;
    (made.producer.as_str() == PRODUCER).then_some(made)
}

/// What `clip` replaces, when it is the clip of a freeze.
pub fn replaces(clip: &Clip) -> Option<Replaces> {
    freeze_of(clip).map(Replaces::of)
}

/// The clips of freezes of `part` that play, with what each replaces.
fn playing_freezes(part: &Part) -> impl Iterator<Item = (&Arc<Clip>, Replaces)> {
    part.clips.iter().filter_map(|c| replaces(c).map(|r| (c, r))).filter(|(c, _)| part.plays(c))
}

/// The playing take of the lane of `part` that holds the clips of its
/// freezes: the lane of a clip that the producer `freeze` made.
pub(crate) fn freeze_take(part: &Part) -> Option<crate::model::TakeId> {
    part.clips.iter().filter(|c| freeze_of(c).is_some()).find_map(|c| c.take)
}

/// The sound file that a part is frozen to: the file of a clip of a part
/// freeze that plays.
pub fn frozen_file(part: &Part) -> Option<PathBuf> {
    playing_freezes(part).find_map(|(c, replaces)| match (&c.content, replaces) {
        (ClipContent::Audio { file, .. }, Replaces::Part) => Some(file.clone()),
        _ => None,
    })
}

/// How the freeze of a part that is not muted stands.
enum Standing {
    /// Its file plays in place of the part.
    Plays(PathBuf),
    /// The file has the part at other places than the blocks of now
    /// ([`places`]): the part plays live.
    Rests,
}

/// How the freeze of `part` stands: None for a part with no freeze, and for
/// a part that no live block plays.
fn standing(blocks: &Blocks<'_>, part: &Part) -> Option<Standing> {
    let mut files = playing_freezes(part)
        .filter_map(|(clip, replaces)| match (&clip.content, replaces) {
            (ClipContent::Audio { file, .. }, Replaces::Part) => Some((clip, file)),
            _ => None,
        })
        .peekable();
    files.peek()?;
    let now = places::Now::of(blocks, part);
    if let Some((_, file)) = files.find(|(clip, _)| now.are_those_of(clip)) {
        return Some(Standing::Plays(file.clone()));
    }
    (!now.is_nowhere()).then_some(Standing::Rests)
}

/// Whether the freeze of `part` rests, so that the part plays live.
pub fn rests(project: &Project, part: &Part) -> bool {
    matches!(standing(&Blocks::of(project), part), Some(Standing::Rests))
}

/// How the freeze of each part stands that has one.
fn standings(project: &Project) -> HashMap<Id, Standing> {
    let blocks = Blocks::of(project);
    project.parts.iter().filter_map(|part| Some((part.id(), standing(&blocks, part)?))).collect()
}

/// The blocks of `part` that a clip of a block freeze replaces now.
pub(crate) fn replaced_blocks(part: &Part) -> impl Iterator<Item = Id> + '_ {
    playing_freezes(part).filter_map(|(_, replaces)| match replaces {
        Replaces::Block(block) => Some(block),
        Replaces::Part => None,
    })
}

/// The provenance of a freeze that replaces `replaces`, with `params`
/// (the devices it holds, its tail, its key) and the input key of its bake
/// as `source`.
pub fn provenance(replaces: Replaces, mut params: serde_json::Map<String, serde_json::Value>, source: SourceHash) -> Provenance {
    let (scope, inputs) = match replaces {
        Replaces::Part => ("part", Vec::new()),
        Replaces::Block(block) => ("block", vec![block]),
    };
    params.insert("scope".into(), scope.into());
    Provenance {
        producer: PRODUCER.parse().expect("the name of the producer is a kind id"),
        version: Version::default(),
        params,
        inputs,
        source,
        seed: None,
    }
}

/// Where the clip of a freeze goes on its part, in beats of the part.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub start: f64,
    pub length: f64,
    /// The seconds of the file that are before the start.
    pub offset: f64,
}

/// The clip of a freeze: `file` at `spot`, on its beats, with one take that
/// keeps `made` as `rendered`.
pub(crate) fn freeze_clip(id: Id, file: PathBuf, spot: Spot, made: Provenance) -> Clip {
    let take = ClipTake { name: PRODUCER.into(), provenance: None, rendered: Some(made), content: None };
    Clip {
        name: LANE.to_lowercase(),
        start: spot.start,
        length: spot.length,
        timebase: Some(Timebase::Beats),
        takes: Some(Arc::new(ClipTakes { active: 0, origin: None, list: vec![take] })),
        ..Clip::new(id, ClipContent::Audio { file, offset: spot.offset, gain: 0.0, edits: Vec::new() })
    }
}

/// The parts whose outputs lead, one after another, into `id`.
fn feeders(project: &Project, id: Id) -> HashSet<Id> {
    feeders_by(project, &outputs(project), id)
}

/// The output of each part, made one time for the feeders of many parts.
fn outputs(project: &Project) -> HashMap<Id, Option<Id>> {
    let routes = Routes::of(project);
    project.parts.iter().map(|t| (t.id(), project.output_with(&routes, t.id()))).collect()
}

/// [`feeders`] with the [`outputs`] of the project.
fn feeders_by(project: &Project, output: &HashMap<Id, Option<Id>>, id: Id) -> HashSet<Id> {
    let mut out = HashSet::new();
    for t in &project.parts {
        let mut at = output.get(&t.id()).copied().flatten();
        // Routing has no loops (the model refuses them); the bound is a guard.
        for _ in 0..64 {
            match at {
                Some(next) if next == id => {
                    out.insert(t.id());
                    break;
                }
                Some(next) if next != project.master.id() => at = output.get(&next).copied().flatten(),
                _ => break,
            }
        }
    }
    out
}

/// How each part and block that is not live plays, as `K` and the views
/// say it: a part `frozen` or `held`, a block `frozen`.
#[derive(Debug, Default)]
pub struct States {
    pub parts: HashMap<Id, &'static str>,
    pub blocks: HashSet<Id>,
    /// The parts that play live because their freeze rests ([`Standing::Rests`]).
    pub resting: Vec<Id>,
}

impl States {
    pub fn of(project: &Project) -> Self {
        let standings = standings(project);
        let parts: HashMap<Id, &'static str> = played_by(project, &standings, &HashMap::new())
            .into_iter()
            .filter_map(|(id, played)| match played {
                Played::Frozen(_) => Some((id, "frozen")),
                Played::Held => Some((id, "held")),
                Played::Live => None,
            })
            .collect();
        let blocks = project.all_parts().flat_map(|t| replaced_blocks(t)).collect();
        let rests = |id: &Id| !parts.contains_key(id) && matches!(standings.get(id), Some(Standing::Rests));
        let resting = project.parts.iter().map(|part| part.id()).filter(rests).collect();
        Self { parts, blocks, resting }
    }
}

/// What the engine plays of every part that is not live: frozen in the
/// project or in `extra`, or held inside a frozen part. A part frozen
/// inside another frozen part is held.
pub fn played(project: &Project, extra: &HashMap<Id, PathBuf>) -> HashMap<Id, Played> {
    played_by(project, &standings(project), extra)
}

fn played_by(project: &Project, standings: &HashMap<Id, Standing>, extra: &HashMap<Id, PathBuf>) -> HashMap<Id, Played> {
    let mut out = HashMap::new();
    let frozen: HashMap<Id, PathBuf> = project
        .parts
        .iter()
        .filter_map(|t| {
            let file = match standings.get(&t.id()) {
                Some(Standing::Plays(file)) => Some(file),
                _ => extra.get(&t.id()),
            };
            file.map(|file| (t.id(), file.clone()))
        })
        .collect();
    if frozen.is_empty() {
        return out;
    }
    let output = outputs(project);
    for (&id, file) in &frozen {
        out.entry(id)
            .or_insert_with(|| Played::Frozen(file.clone()));
        for fed in feeders_by(project, &output, id) {
            out.insert(fed, Played::Held);
        }
    }
    out
}

/// Turn a copy of the project into what freezing `id` renders: the part
/// and the parts that feed it, as they sound before its fader, with every
/// other part silent and the master's own processing left to the caller.
/// A part inside a subproject sounds at each place where a live block plays
/// it. The part itself plays live, even when it is frozen now; parts frozen
/// inside it play their files.
///
/// # Errors
///
/// A part that has no sound of its own to freeze, with the reason.
pub fn alone(project: &mut Project, id: Id) -> Result<()> {
    if id == project.master.id() {
        bail!("the master part cannot be frozen");
    }
    let part = project.part(id).with_context(|| format!("no part {id} to freeze"))?;
    if project.is_root(id) {
        bail!("{} is the mix of a subproject: freeze a block of the subproject instead", part.name);
    }
    if part.is_folder() {
        bail!("{} is a folder, which plays nothing of its own: freeze the parts in it, or give it a bus with `:group.bus` first", part.name);
    }
    let paths = freeze_paths(project, part)?;
    parts_alone(project, &[id], Fader::Out, Subprojects::Silent { paths: &paths })?;
    project.part_mut(id).expect("checked above").clips.retain(|c| replaces(c) != Some(Replaces::Part));
    Ok(())
}

/// The paths of the live blocks that play `part`: none for a part of the
/// song.
fn freeze_paths(project: &Project, part: &Part) -> Result<Vec<Vec<Id>>> {
    let Some(nest) = part.nest.and_then(|nest| project.nest(nest)) else {
        return Ok(Vec::new());
    };
    let live = places::live(&Blocks::of(project), part.id());
    if live.is_empty() {
        if Place::sounding(project, part.id()).is_empty() {
            bail!("no block plays {}: put a block of {} in the song first", part.name, nest.name);
        }
        bail!("each block that plays {} is frozen, with its sound: unfreeze a block first", part.name);
    }
    if let Some(row) = places::passed_to(project, part, &live).and_then(|row| project.part(row)) {
        bail!("{} plays through the devices of {}: freeze {} instead", part.name, row.name, row.name);
    }
    Ok(live.into_iter().map(|place| place.path).collect())
}

/// Whether a render of parts alone hears their faders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fader {
    /// Before the fader: no fader, pan, mute, VCA, or volume and pan lane.
    Out,
    /// After the fader, the pan and the mute.
    In,
}

/// What a render of parts alone does with the subprojects around and in
/// them. Parts inside a subproject reach the song through the blocks of
/// `paths` alone, which pass the sound on unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subprojects<'a> {
    /// The subprojects that the parts play are silent: the engine plays them
    /// live beside the file of a frozen part.
    Silent { paths: &'a [Vec<Id>] },
    /// The subprojects that the parts play sound as they are.
    Sound { paths: &'a [Vec<Id>] },
}

/// Turn a copy of the project into the sound of `ids` alone: each part
/// with the parts that feed it, straight into the master, with no sends
/// and no groups, and every other part silent. The caller leaves out the
/// master's own processing. A part of `ids` that feeds another part of
/// `ids` (a member of a listed group) is heard once, inside that part,
/// with its own fader.
pub fn parts_alone(project: &mut Project, ids: &[Id], fader: Fader, subprojects: Subprojects<'_>) -> Result<()> {
    if ids.contains(&project.master.id()) {
        bail!("the master is not a part to hear alone: leave it out of the parts");
    }
    if let Some(id) = ids.iter().find(|id| project.part(**id).is_none()) {
        bail!("no part {id} to render");
    }
    let fed: HashMap<Id, HashSet<Id>> =
        ids.iter().map(|&id| (id, feeders(project, id))).collect();
    // The listed parts that no other listed part holds.
    let outer: Vec<Id> = ids
        .iter()
        .copied()
        .filter(|id| !fed.values().any(|set| set.contains(id)))
        .collect();
    let mut heard: HashSet<Id> = outer.iter().copied().collect();
    for id in &outer {
        heard.extend(&fed[id]);
    }
    let (within, paths) = match subprojects {
        Subprojects::Silent { paths } => (HashSet::new(), paths),
        Subprojects::Sound { paths } => (nests_within(project, &heard), paths),
    };
    let way = Way::to_parts(project, paths);
    if !way.blocks.is_empty() {
        way.cut(project, &heard);
    }
    let is_vca = |t: &Part| t.role() == Some(Role::Vca);
    for part in project.parts.iter_mut() {
        // A VCA carries no sound, and muting it would mute its members.
        let sounds = heard.contains(&part.id()) || part.nest.is_some_and(|nest| within.contains(&nest));
        let mute = !sounds && !is_vca(part);
        if part.solo() || (mute && !part.is_muted()) {
            let t = Arc::make_mut(part);
            t.set_solo(false);
            t.set_mute(t.is_muted() || mute);
        }
    }
    for id in outer {
        // Not through its groups, and not into the returns of its sends.
        project.set_output(id, None);
        project.set_sends(id, &[]);
        let part = project.part_mut(id).expect("checked above");
        if fader == Fader::Out {
            part.set_volume(0.0);
            part.set_pan(0.0);
            part.set_mute(false);
            let head = part.graph.head;
            part.retain_lanes(|_, end| end.is_none_or(|end| Some(end.end.node()) != head));
            part.leave_vcas();
        }
    }
    way.pass_on(project, None);
    Ok(())
}

/// The subprojects that the blocks of `parts` play, with those inside them.
fn nests_within(project: &Project, parts: &HashSet<Id>) -> HashSet<NestId> {
    let mut within = HashSet::new();
    let mut rows: Vec<Id> = parts.iter().copied().collect();
    while let Some(row) = rows.pop() {
        for clip in project.part(row).into_iter().flat_map(|part| &part.clips) {
            if let ClipContent::Nest { nest, .. } = clip.content
                && within.insert(nest)
            {
                rows.extend(project.parts.iter().filter(|part| part.nest == Some(nest)).map(|part| part.id()));
            }
        }
    }
    within
}

/// The way of a sound from inside subprojects to the song: the blocks of
/// one or more paths, with the rows and masters that it goes through.
struct Way {
    blocks: HashSet<Id>,
    /// The places that the sound goes through: the song (None) and the
    /// subprojects on the paths.
    places: HashSet<Option<NestId>>,
    /// Every subproject that a path places.
    placed: HashSet<NestId>,
    /// The row of each block, and the master of each subproject of `places`.
    passing: HashSet<Id>,
}

impl Way {
    /// The way of parts of the subprojects that the last blocks of `paths`
    /// play.
    fn to_parts(project: &Project, paths: &[Vec<Id>]) -> Self {
        Self::along(project, paths, |_| true)
    }

    /// The way of the last block of `path`, whose sound starts on its row.
    fn to_block(project: &Project, path: Vec<Id>) -> Self {
        let own = path.last().copied();
        Self::along(project, &[path], |id| Some(id) != own)
    }

    /// The way along `paths`. The sound goes through the subproject of each
    /// block that `crosses` names.
    fn along(project: &Project, paths: &[Vec<Id>], crosses: impl Fn(Id) -> bool) -> Self {
        let blocks: HashSet<Id> = paths.iter().flatten().copied().collect();
        let mut places = HashSet::from([None]);
        let mut placed = HashSet::new();
        let mut passing = HashSet::new();
        for &id in &blocks {
            let Some((row, clip)) = block_on(project, id) else { continue };
            passing.insert(row.id());
            if let ClipContent::Nest { nest, .. } = clip.content {
                placed.insert(nest);
                if crosses(id) {
                    places.insert(Some(nest));
                }
            }
        }
        passing.extend(places.iter().flatten().filter_map(|n| project.nest(*n)).map(|n| n.master));
        Self { blocks, places, placed, passing }
    }

    /// Mute every part of the places of the way but `heard`, and keep only
    /// the clips that the way needs: on a part that passes the sound on, its
    /// blocks of the paths alone; elsewhere in the places, every clip but the
    /// blocks of parts that are not heard; and outside the places no other
    /// block of a subproject of a path, which could take the place of the
    /// path's.
    fn cut(&self, project: &mut Project, heard: &HashSet<Id>) {
        let is_vca = |t: &Part| t.role() == Some(Role::Vca);
        for part in project.parts.iter_mut() {
            let on = self.places.contains(&part.nest);
            let passes = self.passing.contains(&part.id());
            let silent = on && !heard.contains(&part.id());
            let kept = |c: &Clip| match c.content {
                _ if self.blocks.contains(&c.id) => true,
                ClipContent::Nest { nest, .. } => !silent && (on || !self.placed.contains(&nest)),
                _ => !passes,
            };
            // A VCA carries no sound, and muting it would mute its members.
            let mute = silent && !passes && !is_vca(part);
            let cut = part.clips.iter().any(|c| !kept(c));
            if !(cut || part.solo() || (mute && !part.is_muted())) {
                continue;
            }
            let t = Arc::make_mut(part);
            t.clips.retain(|c| kept(c));
            t.set_solo(false);
            t.set_mute(t.is_muted() || mute);
        }
    }

    /// Make each row and master of the way pass the sound on unchanged. A
    /// block other than `own` plays all of its subproject.
    fn pass_on(&self, project: &mut Project, own: Option<Id>) {
        for &id in &self.passing {
            project.set_output(id, None);
            project.set_sends(id, &[]);
            let Some(part) = project.part_mut(id) else {
                continue;
            };
            // Before the row: its devices, fader, lanes and sends stay live.
            part.retain_devices(|_| false);
            part.clear_curve_lanes();
            part.set_volume(0.0);
            part.set_pan(0.0);
            part.set_mute(false);
            part.leave_vcas();
            for c in part.clips.iter_mut() {
                let c = Arc::make_mut(c);
                c.muted = false;
                // A block above `own` plays all of its subproject, whose other
                // parts are silent: as a stem in pass mode, it would play
                // through its row, which has no devices now.
                if Some(c.id) != own
                    && let ClipContent::Nest { play, .. } = &mut c.content
                {
                    *play = NestPlay::Master;
                }
            }
        }
    }
}

/// The block `clip` and the part that holds it, or None when `clip` is
/// no block of a subproject.
fn block_on(project: &Project, clip: Id) -> Option<(&Arc<Part>, &Arc<Clip>)> {
    let (part, index) = project.find_clip(clip)?;
    let part = project.part(part)?;
    let c = part.clips.get(index)?;
    matches!(c.content, ClipContent::Nest { .. }).then_some((part, c))
}

/// The blocks that place block `clip` in the song, from a block of the
/// song down to `clip` itself. For a block inside a subproject, each
/// subproject on the way is placed by its block in `through`, or else by
/// its first block that plays the part that the block below is on.
pub fn block_path(project: &Project, clip: Id, through: &[Id]) -> Result<Vec<Id>> {
    let Some((mut part, _)) = block_on(project, clip) else {
        bail!("no block of a subproject {clip}");
    };
    let mut path = vec![clip];
    while let Some(nest) = part.nest {
        // The model keeps subprojects at most this deep; the bound is a guard.
        if path.len() > crate::model::MAX_DEPTH {
            bail!("block {clip} is too deep inside subprojects");
        }
        // A block of `nest` that is not muted and plays this part.
        let row = part.id();
        let plays = |c: &Clip| {
            !c.muted
                && matches!(c.content, ClipContent::Nest { nest: n, play, .. }
                    if n == nest && (play == NestPlay::Master || play == NestPlay::Part(row)))
        };
        let given = through
            .iter()
            .filter_map(|id| block_on(project, *id))
            .find(|(_, c)| plays(c));
        let first = || {
            project
                .parts
                .iter()
                .find_map(|t| t.clips.iter().find(|c| plays(c)).map(|c| (t, c)))
        };
        let Some((holder, block)) = given.or_else(first) else {
            let name = project.nest(nest).map_or(String::new(), |n| n.name.clone());
            bail!("no block plays {name}: put a block of {name} in the song first");
        };
        path.push(block.id);
        part = holder;
    }
    path.reverse();
    Ok(path)
}

/// Where the beats of the place of the last block of `path` (a
/// [`block_path`]) are in the song: None for a block of the song.
pub fn path_timing(project: &Project, path: &[Id]) -> Result<Option<Timing>> {
    inner_timing(project, &path[..path.len().saturating_sub(1)])
}

/// Where the beats of the subproject that the last block of `path` (a
/// [`block_path`]) plays are in the song: None for an empty path.
pub fn inner_timing(project: &Project, path: &[Id]) -> Result<Option<Timing>> {
    let mut timing: Option<Timing> = None;
    for &id in path {
        let Some((_, c)) = block_on(project, id) else {
            bail!("no block of a subproject {id}");
        };
        let ClipContent::Nest { nest, offset, .. } = c.content else {
            unreachable!("block_on gives blocks only");
        };
        let Some(held) = project.nest(nest) else {
            bail!("no subproject {} for block {id}", nest.0);
        };
        timing = Some(held.timing(project.tempo_map(), timing.as_ref(), c.start, offset));
    }
    Ok(timing)
}

/// Turn a copy of the project into what freezing block `clip` renders:
/// what the block plays into its row, before the row's devices and fader,
/// and nothing else. The block plays through the blocks of its
/// [`block_path`] (from `through`). On the song and in each subproject on
/// the way, the rows of the path keep their block alone and pass its sound
/// on unchanged (no devices, lanes, sends or fader), as do the masters of
/// those subprojects; every other part there is silent; and no other
/// block places a subproject of the path. The block itself plays live,
/// even when it is frozen now; blocks frozen inside its subproject play
/// their files.
pub fn block_alone(project: &mut Project, clip: Id, through: &[Id]) -> Result<()> {
    let path = block_path(project, clip, through)?;
    let Some((row, ClipContent::Nest { play, .. })) = block_on(project, clip).map(|(t, c)| (t.id(), &c.content)) else {
        unreachable!("block_path found the block");
    };
    // A stem in pass mode has no sound of its own: its notes play through
    // the devices of the row, so the row holds its sound.
    if let NestPlay::Part(stem) = *play
        && project.part(stem).is_some_and(|t| crate::model::nest::passes(t))
    {
        let name = project.part(row).map_or(String::new(), |t| t.name.clone());
        bail!("this block plays its notes through the devices of {name}: freeze {name} instead");
    }
    let way = Way::to_block(project, path);
    way.cut(project, &HashSet::new());
    way.pass_on(project, Some(clip));
    Ok(())
}

/// Put a clip of a freeze of `file` at `place` (start and length in beats)
/// that replaces `replaces` on the lane `Freeze` of `part`, which is made
/// when the part has none: a project as a freeze leaves it, for a test.
#[cfg(any(test, feature = "test-support"))]
pub fn freeze_on(part: &mut Part, id: Id, file: &std::path::Path, replaces: Replaces, place: (f64, f64)) {
    let spot = Spot { start: place.0, length: place.1, offset: 0.0 };
    let take = match freeze_take(part) {
        Some(take) => take,
        None => {
            let mut lane = crate::model::ClipLane::new(
                crate::model::LaneId::new(id + 1000),
                crate::model::TakeId::new(id + 2000),
                "audio".parse().expect("a kind"),
            );
            lane.name = LANE.into();
            let take = lane.active;
            part.add_clip_lane(lane);
            take
        }
    };
    let made = provenance(replaces, serde_json::Map::new(), SourceHash::from_bytes([7; 32]));
    let clip = freeze_clip(id, file.into(), spot, made);
    part.clips.push(Arc::new(Clip { take: Some(take), ..clip }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// Violins and cellos in Strings, which is frozen; drums apart.
    fn song() -> Project {
        let mut p = Project::default();
        let mut strings = Part::new(1);
        freeze_on(&mut strings, 90, "/m/strings.wav".as_ref(), Replaces::Part, (0.0, 8.0));
        strings.set_volume(-6.0);
        let mut violins = Part::new(2);
        violins.hold_routes(Some(1), &[]);
        let mut cellos = Part::new(3);
        cellos.hold_routes(Some(1), &[]);
        let drums = Part::new(4);
        p.parts = [strings, violins, cellos, drums]
            .into_iter()
            .map(Arc::new)
            .collect();
        p.settle_routes();
        p
    }

    #[test]
    fn a_frozen_part_plays_its_file_and_what_feeds_it_is_held() {
        let played = played(&song(), &HashMap::new());
        assert_eq!(
            played.get(&1),
            Some(&Played::Frozen("/m/strings.wav".into()))
        );
        assert_eq!(played.get(&2), Some(&Played::Held));
        assert_eq!(played.get(&3), Some(&Played::Held));
        assert_eq!(played.get(&4), None);
        let extra = HashMap::from([(4, PathBuf::from("/m/drums.wav"))]);
        assert_eq!(
            super::played(&song(), &extra).get(&4),
            Some(&Played::Frozen("/m/drums.wav".into()))
        );
    }

    #[test]
    fn a_freeze_renders_the_part_alone_before_its_fader() {
        let mut p = song();
        alone(&mut p, 1).unwrap();
        let t = p.part(1).unwrap();
        assert_eq!((t.volume(), t.is_muted(), p.output(1)), (0.0, false, None));
        assert!(frozen_file(t).is_none(), "the part itself plays live");
        assert!(
            !p.part(2).unwrap().is_muted() && !p.part(3).unwrap().is_muted(),
            "its members play"
        );
        assert!(p.part(4).unwrap().is_muted(), "the rest is silent");
        let master = p.master.id();
        assert!(alone(&mut p, master).is_err());
    }

    #[test]
    fn a_member_listed_with_its_group_is_heard_once_inside_the_group() {
        let mut p = song();
        Arc::make_mut(&mut p.parts[1]).set_volume(-3.0);
        parts_alone(&mut p, &[2, 1], Fader::In, Subprojects::Silent { paths: &[] }).unwrap();
        let violins = p.part(2).unwrap();
        assert_eq!(
            (p.output(2), violins.volume()),
            (Some(1), -3.0),
            "the violins still go into the strings, with their fader"
        );
        let strings = p.part(1).unwrap();
        assert_eq!((p.output(1), strings.volume()), (None, -6.0), "after the fader");
    }

    fn clip(id: Id, content: Value) -> Arc<Clip> {
        Arc::new(serde_json::from_value(json!({ "id": id, "name": "", "start": 8.0, "length": 4.0,
            "muted": false, "content": content })).unwrap())
    }

    /// A row with two frozen blocks of subproject 10 and a MIDI clip; Drums
    /// with a block of it too; Keys inside it with a block of subproject 20.
    fn blocks() -> Project {
        let block = json!({ "kind": "nest", "nest": 10, "play": "master" });
        let midi = json!({ "kind": "midi", "notes": [] });
        let mut row = Part::new(1);
        row.set_volume(-6.0);
        row.hold_routes(Some(4), &[]);
        row.clips.extend([clip(100, block.clone()), clip(101, block.clone()), clip(102, midi.clone())]);
        for (id, block) in [(106, 100), (107, 101)] {
            freeze_on(&mut row, id, "/m/block.wav".as_ref(), Replaces::Block(block), (0.0, 8.0));
        }
        let mut drums = Part::new(4);
        drums.clips.push(clip(103, midi));
        drums.clips.push(clip(104, block));
        let mut keys = Part::new(12);
        keys.nest = Some(crate::model::NestId(10));
        keys.clips.push(clip(105, json!({ "kind": "nest", "nest": 20, "play": "master" })));
        let mut p = Project { parts: [row, drums, keys].into_iter().map(Arc::new).collect(), ..Project::default() };
        p.settle_routes();
        p
    }

    #[test]
    fn parts_alone_in_a_subproject_sound_through_the_blocks_of_their_way() {
        let mut p = blocks();
        parts_alone(&mut p, &[12], Fader::In, Subprojects::Sound { paths: &[vec![101]] }).unwrap();
        let row = p.part(1).unwrap();
        let ids: Vec<Id> = row.clips.iter().map(|c| c.id).collect();
        assert_eq!((row.is_muted(), row.volume(), ids), (false, 0.0, vec![101]), "the row passes the block on");
        let (keys, drums) = (p.part(12).unwrap(), p.part(4).unwrap());
        assert_eq!((keys.is_muted(), keys.clips.len()), (false, 1), "the part plays, with its own block");
        assert!(drums.is_muted(), "the rest is silent");
    }

    #[test]
    fn parts_alone_sound_through_every_path_that_is_given() {
        let mut p = blocks();
        parts_alone(&mut p, &[12], Fader::In, Subprojects::Sound { paths: &[vec![100], vec![104]] }).unwrap();
        let left = |row: Id| p.part(row).unwrap().clips.iter().map(|c| c.id).collect::<Vec<Id>>();
        assert_eq!((left(1), left(4)), (vec![100], vec![104]));
    }

    #[test]
    fn a_part_that_is_heard_keeps_its_own_block_of_a_subproject_on_a_path() {
        let mut p = blocks();
        parts_alone(&mut p, &[4, 12], Fader::In, Subprojects::Sound { paths: &[vec![100]] }).unwrap();
        let ids: Vec<Id> = p.part(4).unwrap().clips.iter().map(|c| c.id).collect();
        assert_eq!(ids, vec![103, 104]);
    }

    #[test]
    fn a_return_row_alone_plays_the_parts_of_its_subprojects() {
        let mut p = blocks();
        parts_alone(&mut p, &[1], Fader::In, Subprojects::Sound { paths: &[] }).unwrap();
        assert!(!p.part(12).unwrap().is_muted(), "Keys, inside the block of the row");
        assert!(p.part(4).unwrap().is_muted(), "the rest is silent");
    }

    #[test]
    fn a_block_freeze_renders_the_block_alone_before_its_row() {
        let mut p = blocks();
        let replaced: Vec<Id> = replaced_blocks(p.part(1).unwrap()).collect();
        assert_eq!(replaced, [100, 101], "the clips of the freezes replace their blocks");
        block_alone(&mut p, 100, &[]).unwrap();
        let row = p.part(1).unwrap();
        let ids: Vec<Id> = row.clips.iter().map(|c| c.id).collect();
        assert_eq!(ids, vec![100], "the row keeps the block alone");
        assert_eq!(replaced_blocks(row).count(), 0, "the block plays live");
        assert_eq!((row.volume(), p.output(1)), (0.0, None), "before the row's fader");
        let drums = p.part(4).unwrap();
        let ids: Vec<Id> = drums.clips.iter().map(|c| c.id).collect();
        assert_eq!((drums.is_muted(), ids), (true, vec![103]), "the rest is silent, its blocks gone");
        let keys = p.part(12).unwrap();
        assert_eq!((keys.is_muted(), keys.clips.len()), (false, 1), "the subproject plays as it is");
        assert!(block_alone(&mut blocks(), 102, &[]).is_err(), "a clip that is not a block");
    }

    /// A block inside a subproject renders through the block of the song
    /// that it is entered through, or else the first one.
    #[test]
    fn a_block_inside_a_subproject_renders_through_a_block_of_the_song() {
        assert_eq!(block_path(&blocks(), 105, &[]).unwrap(), vec![100, 105], "the first block of the song");
        assert_eq!(block_path(&blocks(), 105, &[101]).unwrap(), vec![101, 105], "the block it is entered through");
        let mut p = blocks();
        block_alone(&mut p, 105, &[101]).unwrap();
        let row = p.part(1).unwrap();
        let ids: Vec<Id> = row.clips.iter().map(|c| c.id).collect();
        assert_eq!(ids, vec![101], "the song's row keeps the block of the path alone");
        assert_eq!(replaced_blocks(row).count(), 0, "which plays live");
        assert_eq!((row.volume(), p.output(1)), (0.0, None), "and passes the sound on");
        let drums = p.part(4).unwrap();
        let ids: Vec<Id> = drums.clips.iter().map(|c| c.id).collect();
        assert_eq!((drums.is_muted(), ids), (true, vec![103]), "the rest of the song is silent, its blocks gone");
        let keys = p.part(12).unwrap();
        let ids: Vec<Id> = keys.clips.iter().map(|c| c.id).collect();
        assert_eq!((keys.is_muted(), ids), (false, vec![105]), "the block's row plays it");
        let mut alone = blocks();
        Arc::make_mut(&mut alone.parts[0]).clips.retain(|c| c.id == 102);
        Arc::make_mut(&mut alone.parts[1]).clips.retain(|c| c.id == 103);
        assert!(block_path(&alone, 105, &[]).is_err(), "no block of the song plays it");
    }
}
