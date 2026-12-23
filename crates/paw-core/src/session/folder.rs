//! A project as a folder of files.
//!
//! ```text
//! song/
//! ├── project.toml            the tempo, the meter, the marks, the order of the parts
//! ├── meta.json               the project's `meta`, when it has some
//! ├── racks.json              the definitions of the linked racks, when it has some
//! ├── screen.json             the tabs and windows it opens with
//! ├── .gitattributes          `*.midi2 diff=paw-midi2`
//! ├── master/                 the master part, as a part folder
//! ├── parts/<name>/
//! │   ├── part.json          the part, its cues, the folders of its lanes and,
//! │   │                      when they do not give it, the order of its clips
//! │   ├── devices.chain       the part graph: the fader, the devices, the sends
//! │   │                      and the wires that end in the part
//! │   ├── <n>-<kind>.state    a plugin's state, as the plugin gives it
//! │   ├── lanes/<lane>/lane.json   a curve or state lane: its kind, name and
//! │   │                       points; `devices.chain` holds its wire
//! │   ├── lanes/<lane>/lane.json   a clip lane and the folders of its takes
//! │   ├── lanes/<lane>/takes/<take>/take.json
//! │   │                       the take and its clips, without their notes
//! │   ├── lanes/<lane>/takes/<take>/<name>.midi2
//! │   │                       a MIDI 2.0 clip file (crate::clipfile)
//! │   ├── lanes/<lane>/takes/<take>/<name>.<kind>.json, .signals.json, .sound.midi2
//! │   │                       the parts of a custom clip (`Writer::custom_clip`)
//! │   └── clips/<name>.midi2  the file of a cue
//! ├── media.json              what each file the clips use is: hash, size, header
//! ├── media/                  sound files, and `derived/` for those a kind makes
//! ├── nests/<name>/           a nest (subproject): see `folder/nests.rs`
//! ├── linked/notes/<link>.midi2  the notes of each definition of linked clips
//! │                          (`model/links.rs`)
//! ├── ext/<name>/             the files of an extension, kept as bytes
//! ├── templates/<kind>/       the project layer of the template store
//! └── unused/                 files the project does not use any more, and
//!                             `unused/nests/`, the nests no clip places
//! ```
//!
//! `kinds.rs` names each file and folder. `layout.rs` turns a project
//! into the bytes of each file and reads no disk. `commit.rs` writes the
//! files that changed and moves those the project no longer uses to
//! `unused/` at the same path. `read.rs` puts the project together again,
//! with new ids for a part from outside (`renumber.rs`). The JSON files are
//! written with their keys in order, so the same project gives the same
//! bytes. The commands of the session that open and save a folder are in
//! `session/project/as_folder.rs`.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use serde_json::{Map, Value, json};

use super::BASE64;
use super::project_files::{Contents, DiskFiles, KnownFiles, ProjectFiles, Recorded};
use super::files_watch::OwnWrites;
use crate::clipfile;
use crate::model::sections::{RelPath, SECTION_ROOTS, Sections};
use crate::model::linked::Defs;
use crate::model::{Chain, Clip, ClipContent, ClipLane, Control, DeviceInst, KindData, KindText, Notes, NotesDef, Part, PartLane, Project, RackDef};

pub(crate) mod chain_file;
mod commit;
pub(crate) mod kinds;
mod kept;
mod layout;
mod left_out;
#[cfg(test)]
mod markings;
mod names;
pub(crate) mod older;
mod nests;
mod read;
mod renumber;
#[cfg(test)]
mod corpus;
#[cfg(test)]
mod props;
#[cfg(test)]
mod tests;

/// The threads that read, check or flush the files of a project at once:
/// a fixed count, as the work waits on the disk more than on a core, so
/// that a save and an open run the same way on each machine.
pub(crate) const FILE_THREADS: usize = 8;

pub(crate) use commit::{ChangedOutside, CommitScope, Committed, commit, files_to_save, is_on_disk, unused_place};
#[cfg(test)]
pub(crate) use commit::{Plan, Step};
use commit::is_paws;
pub(crate) use kinds::*;
pub(crate) use layout::{Layout, PartCache, SaveFolder, chain_file_bytes, layout, layout_cached};
pub use left_out::LeftOut;
pub(crate) use left_out::{BrokenPart, LeftOutParts};
pub use names::Home;
pub(crate) use names::{dir_of, file_name, tidy};
pub(super) use nests::read_nested;
pub use read::{Orphan, Read, read_from};
pub(crate) use read::{OutsidePart, read, read_chain_file, read_lane_folder, read_part_folder, read_with};

#[cfg(test)]
use commit::managed_files;
use layout::{Writer, pretty, to_toml};
use left_out::{Since, leave_out, place_in};
use renumber::{ids_in, is_curve_lane, renumber};
use names::unique;
use read::{PartEntry, from_toml, read_at, read_json, read_sections};

/// An entry of a list of parts in `project.toml` or a `nest.toml`: the
/// name of a folder in `parts/`, or a part folder outside the project with
/// the id that the project gives its part. The id stays the same at each
/// open, so that the sends, outputs, groups and VCAs of other parts that
/// name the part stay true. A path with no id (written by hand) takes the
/// part's id in its folder, or a new one when the project has that id. A
/// part that was left out of a save has what changed since its file.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub(crate) enum PartListEntry {
    Name(String),
    Outside { folder: String, id: u64 },
    Since { folder: String, since: Since },
}

/// The key of `part.json` that gives the order of the part's clips, by
/// id, when the order of its lanes and takes does not give it.
const CLIP_ORDER: &str = "clip_order";
