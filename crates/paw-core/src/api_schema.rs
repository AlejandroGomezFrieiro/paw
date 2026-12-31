//! The JSON Schema of the data that crosses `paw.api`, from the Rust types
//! that read and write it (schemars). `paw.api.api_schema` gives it:
//! tools/apidoc.lua makes the records of runtime/types/paw/types/schema.d.tl
//! from it, and paw-mcp asks the kernel for it to type the fields of its
//! tools, so that the Teal records, the MCP tools and the kernel cannot
//! differ.
//!
//! A field or a type with the keyword `x-teal` has that Teal type: a name
//! that runtime/lua/paw/types/base.tl defines by hand, such as `Meta`.

use schemars::generate::SchemaSettings;
use schemars::{Schema, SchemaGenerator};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::model::meta_times::ListTimes;
use crate::model::{Control, Note};
use crate::session::{
    ClipPatch, ClipView, DevicePatch, DeviceView, LanePatch, LaneView, NodePatch, NodeView, PartPatch, PartView, ProjectPatch, ProjectView, WireEnd,
    KindInfo, TransportPatch, TransportView,
};

/// The definitions of each type of `paw.api` that has a schema, by the name
/// of its Teal record, with each type that they hold.
pub(crate) fn definitions() -> Map<String, Value> {
    described().0
}

/// The typed functions of `paw.api` (`api::functions!`): the name, the doc
/// comment, the arguments and the results of each, with schemas that name
/// the [`definitions`].
pub(crate) fn functions() -> Vec<crate::api::Signature> {
    described().1
}

/// Every function of `paw.api` that its areas define, with its call and
/// its doc comment, for `paw.api.api_reference`.
pub(crate) fn reference(lua: &mlua::Lua) -> Vec<crate::api::reference::Entry> {
    crate::api::reference::entries(lua, &functions())
}

/// The definitions and the typed functions, from one generator, so that
/// each name of a definition is the same in both.
fn described() -> (Map<String, Value>, Vec<crate::api::Signature>) {
    let mut generator = SchemaGenerator::new(SchemaSettings::draft2020_12());
    let functions = crate::api::signatures(&mut generator);
    crate::api::named_types(&mut generator);
    // What a getter gives and what its setter takes, for each kind of data.
    generator.subschema_for::<ClipView<'static>>();
    generator.subschema_for::<ClipPatch>();
    generator.subschema_for::<PartView<'static>>();
    generator.subschema_for::<PartPatch>();
    generator.subschema_for::<NodeView>();
    generator.subschema_for::<NodePatch>();
    generator.subschema_for::<WireEnd>();
    generator.subschema_for::<crate::session::ProjectGraphView>();
    generator.subschema_for::<ProjectView<'static>>();
    generator.subschema_for::<ProjectPatch>();
    generator.subschema_for::<TransportView>();
    generator.subschema_for::<TransportPatch>();
    generator.subschema_for::<LaneView<'static>>();
    generator.subschema_for::<LanePatch>();
    generator.subschema_for::<crate::session::ClipLanePatch>();
    generator.subschema_for::<DeviceView<'static>>();
    generator.subschema_for::<DevicePatch>();
    // The data of a MIDI clip.
    generator.subschema_for::<Note>();
    generator.subschema_for::<Control>();
    generator.subschema_for::<crate::session::written::WrittenFields>();
    generator.subschema_for::<ListTimes>();
    // The takes of a clip, with what each holds.
    generator.subschema_for::<crate::session::TakesData>();
    generator.subschema_for::<crate::model::provenance::Freshness>();
    generator.subschema_for::<crate::session::Detached>();
    // A recipe of a stack, as `modifier_recipe_read` reads it.
    generator.subschema_for::<crate::model::modifiers::recipe::Recipe>();
    // What a clip plays through its stacks, as `clip_played` and
    // `clip_played_note` give it.
    generator.subschema_for::<crate::session::Played>();
    generator.subschema_for::<crate::session::Trace>();
    // A kind of a family, as `kinds_list` gives it.
    generator.subschema_for::<KindInfo>();
    // The words of a parameter of a Lua device (`dsp.lua`) and of a kind
    // of the chain language.
    generator.subschema_for::<chain_syntax::ParamSchema>();
    // The tools of the chain language: a lint, an apply.
    generator.subschema_for::<crate::chain_text::ChainLinted>();
    generator.subschema_for::<crate::chain_text::ChainApplied>();
    generator.subschema_for::<crate::chain_text::ChainLintOptions>();
    generator.subschema_for::<crate::chain_text::ChainApplyOptions>();
    generator.subschema_for::<crate::chain_text::GraphApplied>();
    generator.subschema_for::<crate::chain_text::GraphApplyOptions>();
    generator.subschema_for::<crate::session::dry_run::DryRunWords>();
    // A bake of a render, and the state of a freeze.
    generator.subschema_for::<crate::session::RenderAsk>();
    generator.subschema_for::<crate::session::RenderBaked>();
    generator.subschema_for::<crate::session::FreezeState>();
    generator.subschema_for::<paw_scene::surface::Surface>();
    generator.subschema_for::<crate::api::Operate>();
    generator.subschema_for::<crate::events::InsertEdge>();
    (generator.take_definitions(true), functions)
}

/// A constant of the Rust source that Teal reads from
/// runtime/lua/paw/types/consts.tl: its name, what it is, the schema of its
/// type and its value.
#[derive(Serialize)]
pub(crate) struct Constant {
    name: &'static str,
    doc: &'static str,
    schema: Schema,
    value: Value,
}

/// The constants of runtime/lua/paw/types/consts.tl, and the definitions
/// that their schemas name.
#[derive(Serialize)]
pub(crate) struct Constants {
    constants: Vec<Constant>,
    #[serde(rename = "$defs")]
    definitions: Map<String, Value>,
}

/// The constants that cross to Teal.
pub(crate) fn constants() -> serde_json::Result<Constants> {
    let mut generator = SchemaGenerator::new(SchemaSettings::draft2020_12());
    let constant = |name: &'static str, doc: &'static str, schema: Schema, value: Value| Constant { name, doc, schema, value };
    let constants = vec![
        constant(
            "TPQ",
            "Ticks to a beat in the clip files that paw writes.",
            generator.subschema_for::<u32>(),
            serde_json::to_value(crate::clipfile::TPQ)?,
        ),
        constant(
            "PITCH_NAMES",
            "The names of the twelve pitch classes, from C, with sharps.",
            generator.subschema_for::<Vec<String>>(),
            serde_json::to_value(paw_types::pitch::NAMES)?,
        ),
        constant(
            "NO_ITEM",
            "The value of a column of the change list that has no id, part or stamp.",
            generator.subschema_for::<i64>(),
            serde_json::to_value(crate::events::NO_ITEM)?,
        ),
        constant(
            "RANGE_EPS",
            "How near the start of a range of the Ex line a note may start and still be in it, in beats.",
            generator.subschema_for::<f64>(),
            serde_json::to_value(crate::session::snap::RANGE_EPS)?,
        ),
        constant(
            "STREAMS",
            "The stream kinds that the core defines when paw starts, in order.",
            generator.subschema_for::<Vec<crate::session::CoreStream>>(),
            serde_json::to_value(crate::session::CORE_STREAMS)?,
        ),
        constant(
            "CLIPS",
            "The clip kinds that the core defines, and the stream that each gives.",
            generator.subschema_for::<Vec<crate::session::CoreClip>>(),
            serde_json::to_value(crate::session::CORE_CLIPS)?,
        ),
        constant(
            "MAX_CLOCK_PORTS",
            "The most MIDI ports that get the song's clock.",
            generator.subschema_for::<usize>(),
            serde_json::to_value(paw_engine::midi_out::MAX_CLOCK_PORTS)?,
        ),
    ];
    Ok(Constants { constants, definitions: generator.take_definitions(true) })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use schemars::JsonSchema;

    use super::*;
    use crate::session::{Checkpoint, ProjectFileView, UndoFileOpen};

    /// The names of the properties that the schema of `T` lists.
    fn schema_fields<T: JsonSchema>() -> BTreeSet<String> {
        let schema = SchemaGenerator::new(SchemaSettings::draft2020_12()).into_root_schema_for::<T>();
        schema.get("properties").and_then(Value::as_object).expect("a record").keys().cloned().collect()
    }

    /// The keys of `value` as Lua gets it.
    fn value_fields(value: impl Serialize) -> BTreeSet<String> {
        serde_json::to_value(value).unwrap().as_object().expect("a table").keys().cloned().collect()
    }

    #[test]
    fn a_schema_lists_each_field_that_its_value_gives() {
        let checkpoint = Checkpoint { file: PathBuf::from("1-verse.json"), name: "verse".into(), time: 1.0, state: Some(3) };
        assert_eq!(schema_fields::<Checkpoint>(), value_fields(checkpoint), "a checkpoint");
        let file = ProjectFileView { path: PathBuf::from("parts/bass/part.json"), modified: true, what: "part", part: Some(2), clip: Some(5) };
        assert_eq!(schema_fields::<ProjectFileView>(), value_fields(file), "a file of a project");
        let opened = UndoFileOpen { states: Some(4), stale: true };
        assert_eq!(schema_fields::<UndoFileOpen>(), value_fields(opened), "an undo file read");
    }

    #[test]
    fn no_two_types_of_the_api_take_the_same_name() {
        let names: Vec<String> = definitions().keys().cloned().collect();
        let clashes: Vec<&String> = names
            .iter()
            .filter(|name| {
                let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
                base.len() < name.len() && names.iter().any(|other| other == base)
            })
            .collect();
        assert!(clashes.is_empty(), "two types share a name, so the generator numbers one by the order of the areas: give each a #[schemars(rename = \"...\")]: {clashes:?}");
    }
}
