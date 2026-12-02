//! The versions that stretched clips want, and the bakes as
//! `paw.api.bakes_list` gives them.

use std::collections::HashSet;

use crate::bake::scheduler::Status;
use crate::media::Sources;
use crate::model::Project;
use crate::stretched::Key;

/// The versions every stretched clip of `project` plays at `rate`.
pub(super) fn wanted(project: &Project, rate: u32, sources: &Sources) -> HashSet<Key> {
    let map = project.tempo_map();
    project
        .all_parts()
        .flat_map(|t| t.clips.iter().chain(&t.cues))
        .filter_map(|c| Key::of(c, rate, map, sources))
        .collect()
}

/// One bake, as `paw.api.bakes_list` gives it.
#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "Bake")]
pub(crate) struct BakeRow {
    pub what: String,
    /// `running`, `waiting`, `held`, `failed` or `ready`.
    #[schemars(with = "String", extend("x-teal" = "BakeState"))]
    pub state: &'static str,
    /// `playing`, `visible`, `export` or `background`.
    #[schemars(with = "String", extend("x-teal" = "BakeWhy"))]
    pub why: &'static str,
    pub progress: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The input key of its job (`bake::BakeJob::input_key`), in hex.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Made: found kept in the bake cache, not made in this run.
    pub kept: bool,
    /// The kept result was made from other bytes of its file: it waits to
    /// be made again.
    pub stale: bool,
}

/// The place of a state in the list of the bakes: the ones at work first.
pub(super) fn rank(status: Status) -> u8 {
    match status {
        Status::Running => 0,
        Status::Waiting => 1,
        Status::Held => 2,
        Status::Failed => 3,
        Status::Ready => 4,
        Status::Unknown => 5,
    }
}

pub(crate) fn state_name(status: Status) -> &'static str {
    match status {
        Status::Running => "running",
        Status::Waiting => "waiting",
        Status::Held => "held",
        Status::Failed => "failed",
        Status::Ready => "ready",
        Status::Unknown => "unknown",
    }
}
