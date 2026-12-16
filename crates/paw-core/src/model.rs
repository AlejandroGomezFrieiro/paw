//! The project: plain data, cheap to clone.
//!
//! Parts, devices and clips sit behind `Arc`, and edits go through
//! `Arc::make_mut`. A clone of a [`Project`] therefore shares everything that
//! did not change, which is what makes snapshot undo and pointer-comparing
//! diffs cheap.

#![expect(clippy::redundant_clone, reason = "debt: pay down")]
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![expect(clippy::float_cmp, reason = "debt: pay down")]

pub(crate) mod arm;
pub(crate) mod attr_map;
mod by_key;
mod check;
mod clip;
mod clips;
pub(crate) mod comps;
pub mod chain;
mod custom;
mod curves;
pub(crate) mod graph;
pub(crate) mod project_graph;
pub mod ids;
pub(crate) use ids::{LaneId, TakeId};
mod lanes;
pub(crate) mod walk;
/// The kinds core lives in `paw-types`, so that the model and other
/// crates that build for wasm32 share it.
pub use paw_types::kinds;
pub mod linked;
mod links;
pub(crate) mod marks;
pub(crate) mod ripple;
pub mod modifiers;
pub(crate) mod nest;
mod notes;
mod part;
mod project;
pub(crate) mod record;
pub(crate) mod scope;
pub(crate) mod freeze;
pub(crate) mod provenance;
pub(crate) mod takes;
pub(crate) use record::lost_at_load;
pub mod owner;
pub mod racks;
pub mod sections;
pub mod serde_util;
mod audio_edit;
mod source_hash;
mod stretch;

#[cfg(test)]
pub(crate) mod props;
pub(crate) use clips::Clips;
pub(crate) use serde_util::is_default;
pub use serde_util::{Factor, Velocity};
pub(crate) use custom::{
    CustomContent, KindData, MediaRef, Signal, Sound, Timeline,
};
pub(crate) use nest::{MAX_DEPTH, Nest, NestId, NestMeter, NestPlay, NestTempo, Route, Standalone, check_nest};
pub(crate) use chain::Chain;
pub(crate) use lanes::{ClipLane, PartLane};
#[cfg(test)]
pub(crate) use lanes::Take;
pub(crate) use curves::{Lane, LaneBase, LaneState, MACRO_VALUE, Segment, SendParam, Shape, StateCall, Target, end_text};
pub(crate) use walk::{IdField, IdKind};
pub(crate) use links::{Links, NotesDef};
pub(crate) use marks::{KeyChange, Mark, Markings, Region};
pub(crate) use notes::{Notes, owners};
pub(crate) use modifiers::{Modifier, Stack};
pub(crate) use racks::RackDef;
pub use project::Project;
pub(crate) use project::{SigChange, TempoChange};
pub use part::{InputChannels, Part};
pub(crate) use part::{AutoMode, DeviceInst, MidiInput, MidiOutput, OutForm, Quantize, Send};
pub use clip::{
    Clip, ClipContent, Control, ControlKind, LostSound, Note, NoteAttr, Timebase, WarpMarker,
};
pub(crate) use clip::{changed_clips, de_attr, name_notes, repeats};
pub(crate) use check::{
    MAX_BEATS, MAX_FRAME_RATE, MIN_FRAME_RATE, MIN_LOOP_LENGTH, OLDER_FILE_FIX, check_clip_beat, check_loop_length, check_notes,
};
pub(crate) use by_key::{ById, ByKey};
pub use stretch::StretchMode;
pub(crate) use stretch::{PITCH_RANGE, RATIO_RANGE};
pub(crate) use source_hash::SourceHash;
pub(crate) use audio_edit::{AudioEdit, check_audio_edits};
pub(crate) use attr_map::AttrMap;
pub(crate) use scope::ScopeLevel;

pub(crate) type Id = u64;
