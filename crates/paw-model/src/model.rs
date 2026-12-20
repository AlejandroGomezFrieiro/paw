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

pub mod arm;
pub(crate) mod attr_map;
mod by_key;
mod check;
mod clip;
mod clips;
mod collect;
pub mod comps;
pub mod chain;
mod custom;
mod device_rewrite;
pub use device_rewrite::DeviceRewrite;
mod curves;
pub mod graph;
pub mod project_graph;
pub mod ids;
pub use ids::{LaneId, TakeId};
mod lanes;
pub mod walk;
/// The kinds core lives in `paw-types`, so that the model and other
/// crates that build for wasm32 share it.
pub use paw_types::kinds;
pub mod linked;
mod links;
pub mod marks;
pub mod rearrange;
pub mod ripple;
pub mod modifiers;
pub mod nest;
mod notes;
mod runs;
mod part;
mod project;
pub mod record;
pub mod scope;
pub mod freeze;
pub mod provenance;
pub mod takes;
pub use record::lost_at_load;
pub mod owner;
pub mod racks;
pub mod sections;
pub mod serde_util;
mod audio_edit;
mod source_hash;
mod stretch;

#[cfg(any(test, feature = "test-support"))]
pub mod props;
pub use clips::Clips;
pub use runs::Runs;
pub(crate) use serde_util::is_default;
pub use serde_util::{Factor, Velocity};
pub use custom::{
    CustomContent, KindData, KindText, MediaRef, Signal, Sound, Timeline,
};
pub use nest::{MAX_DEPTH, Nest, NestId, NestMeter, NestPlay, NestTempo, Route, Standalone, check_nest};
pub use chain::Chain;
pub use lanes::{ClipLane, PartLane};
#[cfg(any(test, feature = "test-support"))]
pub use lanes::Take;
pub use curves::{Lane, LaneBase, LaneState, MACRO_VALUE, Segment, SendParam, Shape, StateCall, Target, end_text};
pub use walk::{IdField, IdKind};
pub use links::{Links, NotesDef};
pub use marks::{KeyChange, Mark, Markings, Region};
pub use notes::{Notes, owners};
pub use modifiers::{Modifier, Stack};
pub use racks::RackDef;
pub use project::Project;
pub use project::{SigChange, TempoChange};
pub use part::{InputChannels, Part};
pub use part::{AutoMode, DeviceInst, MidiInput, MidiOutput, OutForm, Quantize, Send};
pub use clip::{
    Clip, ClipContent, Control, ControlKind, LostSound, Note, NoteAttr, Timebase, WarpMarker,
};
pub use clip::{changed_clips, de_attr, name_notes, repeats};
pub use check::{
    MAX_BEATS, MAX_FRAME_RATE, MIN_FRAME_RATE, MIN_LOOP_LENGTH, OLDER_FILE_FIX, check_clip_beat, check_loop_length, check_notes,
};
pub use by_key::{ById, ByKey};
pub use stretch::StretchMode;
pub use stretch::{PITCH_RANGE, RATIO_RANGE};
pub use source_hash::SourceHash;
pub use audio_edit::{AudioEdit, check_audio_edits};
pub(crate) use attr_map::AttrMap;
pub(crate) use scope::ScopeLevel;

pub type Id = u64;
