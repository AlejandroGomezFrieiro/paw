//! What a freeze of a part or a block renders, where its clip goes, and
//! the stamps of what it plays: the rules that the ask, the apply and the
//! state of a freeze share.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use paw_engine::Registry;
use serde_json::{Map, Value, json};

use super::super::RenderOpts;
use super::super::render::select_render_parts;
use crate::model::freeze::key::{Scope, Stamps};
use crate::model::freeze::places::{self, Places};
use crate::model::freeze::{self, Replaces, Spot};
use crate::model::nest::Blocks;
use crate::model::{ClipContent, Id, Project};

/// The seconds that a freeze renders after the end when none are given.
pub(in crate::session) const TAIL: f64 = 2.0;

/// What `paw.api.freeze_state` gives: what a freeze was made from, what
/// it would be made from now, and the groups that differ, in the order of
/// `clips`, `devices`, `automation`, `mix`, `tempo` and `blocks`.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "FreezeState")]
pub(crate) struct FreezeState {
    /// The file that plays in place of what was frozen.
    pub file: Option<PathBuf>,
    /// For a block: the blocks that it was rendered through, from the song
    /// to the block.
    pub path: Vec<Id>,
    pub key: Option<Stamps>,
    pub now: Option<Stamps>,
    pub changed: Vec<&'static str>,
    /// True when the file does not play, because the blocks of the
    /// subproject play the part at other places than when it was made: the
    /// part plays live.
    pub resting: bool,
}

/// What a freeze renders and keeps.
pub(in crate::session) struct Plan {
    /// What the clip of the freeze replaces, and on which part.
    pub replaces: Replaces,
    pub part: Id,
    /// How the render plays the project.
    pub opts: RenderOpts,
    /// Where the clip of the file goes on the part.
    pub spot: Spot,
    /// The file name in the media folder, made from the name of what is
    /// frozen.
    pub name: String,
    /// What the provenance of the clip keeps besides its scope.
    pub params: Map<String, Value>,
}

impl Plan {
    /// What the freeze of `replaces` on part `part` of `project` renders
    /// now, with `tail` seconds after the end: a block plays through the
    /// blocks of `through`.
    ///
    /// # Errors
    ///
    /// A part or block that cannot be frozen, with the reason.
    pub(in crate::session) fn of(project: &Project, registry: &Registry, replaces: Replaces, part: Id, through: &[Id], tail: f64) -> Result<Self> {
        match replaces {
            Replaces::Part => Self::of_part(project, registry, part, tail),
            Replaces::Block(block) => Self::of_block(project, block, through, tail),
        }
    }

    /// What a freeze of part `part` renders and keeps.
    pub(in crate::session) fn of_part(project: &Project, registry: &Registry, part: Id, tail: f64) -> Result<Self> {
        let t = project.part(part).with_context(|| format!("no part {part} to freeze"))?;
        if t.is_folder() {
            bail!("{} is a folder, which plays nothing of its own: freeze the parts in it, or give it a bus with `:group.bus` first", t.name);
        }
        let kinds: Vec<&str> = t.devices().iter().map(|d| d.kind.as_str()).collect();
        let instrument = t
            .devices()
            .iter()
            .find(|d| registry.get(&d.kind).is_some_and(|f| f.info().category == paw_engine::Category::Instrument))
            .or(t.devices().first())
            .map(|d| d.kind.clone());
        let mut params = Map::new();
        params.insert("devices".into(), json!(kinds));
        if let Some(instrument) = instrument {
            params.insert("instrument".into(), json!(instrument));
        }
        let end = project.end();
        let map = project.tempo_map();
        let spot = if t.nest.is_some() {
            let live = places::live(&Blocks::of(project), part);
            params.insert(places::PARAM.into(), serde_json::to_value(Places::of(project, &live))?);
            live.iter().min_by(|a, b| a.from.total_cmp(&b.from)).map_or_else(Spot::default, |first| {
                let start = first.beat(first.from).max(0.0);
                Spot { start, length: first.beat(first.to) - start, offset: map.seconds(first.song_beat(start)) }
            })
        } else {
            Spot { length: map.beat(map.seconds(end) + tail), ..Spot::default() }
        };
        Ok(Self {
            replaces: Replaces::Part,
            part,
            opts: RenderOpts { freeze: Some(part), start: 0.0, tail, bits: 32, master: false, ..RenderOpts::default() },
            spot,
            name: format!("{}-frozen", crate::session::folder::file_name(&t.name)),
            params,
        })
    }

    /// What a freeze of block `block` renders and keeps: the block plays
    /// at the place of `through` in the song, or of the first blocks that
    /// place it.
    pub(in crate::session) fn of_block(project: &Project, block: Id, through: &[Id], tail: f64) -> Result<Self> {
        let (row, _) = project.find_clip(block).context("no block of a subproject here: `:freeze` freezes a part or a block")?;
        let clip = project.clip(block).context("no block of a subproject here")?;
        let ClipContent::Nest { nest, .. } = clip.content else {
            bail!("no block of a subproject here: `:freeze` freezes a part or a block");
        };
        let path = freeze::block_path(project, block, through)?;
        let timing = freeze::path_timing(project, &path)?;
        let song = |beat: f64| timing.as_ref().map_or(beat, |t| t.song_beat(beat));
        let place = |beat: f64| timing.as_ref().map_or(beat, |t| t.nest_beat(beat));
        let (from, to) = (song(clip.start), song(clip.start + clip.length));
        let map = project.tempo_map();
        let tail_end = map.beat(map.seconds(to) + tail);
        let name = project.nest(nest).map_or_else(|| "block".to_owned(), |n| n.name.clone());
        let mut params = Map::new();
        params.insert("subproject".into(), json!(name));
        params.insert("path".into(), json!(path));
        Ok(Self {
            replaces: Replaces::Block(block),
            part: row,
            opts: RenderOpts {
                block: Some(block),
                through: path,
                start: from,
                end: Some(to),
                tail,
                bits: 32,
                master: false,
                ..RenderOpts::default()
            },
            spot: Spot { start: clip.start, length: place(tail_end) - clip.start, offset: 0.0 },
            name: crate::session::folder::file_name(&name),
            params,
        })
    }

    /// The stamps of what the freeze plays in `project` now: a block plays
    /// through the blocks of `path`, from the song to the block.
    ///
    /// # Errors
    ///
    /// The parts that the render plays cannot be chosen.
    pub(in crate::session) fn stamps(&self, project: &Project, registry: &Registry, path: &[Id]) -> Result<Stamps> {
        let mut snapshot = project.clone();
        select_render_parts(&mut snapshot, &self.opts)?;
        let scope = match self.replaces {
            Replaces::Part => Scope::Part(self.part),
            Replaces::Block(_) => {
                let map = project.tempo_map();
                let to = map.beat(map.seconds(self.opts.end.unwrap_or(self.opts.start)) + self.opts.tail);
                Scope::Block { path, from: self.opts.start, to }
            }
        };
        let version = |kind: &str| registry.get(kind).map(|f| f.info().version.clone());
        Ok(Stamps::of(project, &snapshot, &scope, &version))
    }
}

/// What the freeze of `replaces` on part `row` of `project`, made with
/// `params`, was made from, what it would be made from now, and the groups
/// that differ.
pub(in crate::session) fn compare(project: &Project, registry: &Registry, row: Id, replaces: Replaces, params: &Map<String, Value>) -> FreezeState {
    let key: Option<Stamps> = params.get("key").and_then(|k| serde_json::from_value(k.clone()).ok());
    let tail = params.get("tail").and_then(Value::as_f64).unwrap_or(TAIL);
    let through: Vec<Id> = params.get("path").and_then(|p| serde_json::from_value(p.clone()).ok()).unwrap_or_default();
    let now = Plan::of(project, registry, replaces, row, &through, tail).and_then(|plan| plan.stamps(project, registry, &plan.opts.through)).ok();
    let changed = key.as_ref().zip(now.as_ref()).map(|(key, now)| key.changed(now)).unwrap_or_default();
    let resting = replaces == Replaces::Part && project.part(row).is_some_and(|part| freeze::rests(project, part));
    FreezeState { file: None, path: through, key, now, changed, resting }
}
