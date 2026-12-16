//! What a model sees of each tool: its name, description and input schema.
//!
//! The schemas stay in the plain subset every client reads: `anyOf` for a
//! value that may be of two kinds (never a list of types, which some clients
//! read as the first only), arrays with one `items` schema (never
//! `prefixItems`), and a description on every property.

use serde_json::{Map, Value, json};

/// The keyword of a field that [`api_field`] makes: the kernel's type and
/// the field, `["ClipChanges", "name"]`. [`typed`] replaces it.
const KERNEL_FIELD: &str = "x-paw-kernel-field";

/// The kernel's schema of the data of `paw.api`, by the name of each type
/// (`ClipChanges`), as `paw.api.api_schema` gives it.
pub(crate) type KernelTypes = Map<String, Value>;

/// The field `key` of the kernel's type `of` (a setter's changes, such as
/// `ClipChanges`), with `description` for the model. [`typed`] gives it
/// the kernel's type.
pub(crate) fn api_field(of: &str, key: &str, description: &str) -> Value {
    json!({ "description": description, KERNEL_FIELD: [of, key] })
}

/// `schema` with the kernel's type on each field of [`api_field`]. Without
/// the kernel's schema such a field takes any value, and the kernel
/// refuses a wrong one when the tool runs.
pub(crate) fn typed(schema: &Value, kernel: Option<&KernelTypes>) -> Value {
    match schema {
        Value::Object(map) => {
            if let Some(field) = map.get(KERNEL_FIELD) {
                return kernel_field(field, &map["description"], kernel);
            }
            Value::Object(map.iter().map(|(k, v)| (k.clone(), typed(v, kernel))).collect())
        }
        Value::Array(list) => Value::Array(list.iter().map(|v| typed(v, kernel)).collect()),
        other => other.clone(),
    }
}

/// The schema of one field of [`api_field`]: the kernel's, in the plain
/// subset, with the description of the tool.
fn kernel_field(field: &Value, description: &Value, kernel: Option<&KernelTypes>) -> Value {
    let (of, key) = (field[0].as_str().unwrap_or(""), field[1].as_str().unwrap_or(""));
    let found = kernel.and_then(|kernel| Some((kernel, kernel.get(of)?.pointer(&format!("/properties/{key}"))?)));
    let mut out = match found {
        Some((kernel, schema)) => plain(schema, kernel),
        None => {
            if kernel.is_some() {
                tracing::error!("the kernel's `{of}` has no field `{key}`: the tools take any value there");
            }
            json!({})
        }
    };
    out["description"] = description.clone();
    out
}

/// A schema of the kernel in the plain subset: a definition in place of its
/// `$ref`, the type alone where the kernel also takes nil (a model leaves
/// the field out), and no words that are only for paw (`x-teal`, the Rust
/// `format` of a number).
fn plain(schema: &Value, kernel: &KernelTypes) -> Value {
    if let Some(name) = schema.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/$defs/"))
        && let Some(definition) = kernel.get(name)
    {
        return plain(definition, kernel);
    }
    if let Some(choices) = schema.get("anyOf").and_then(Value::as_array) {
        let kept: Vec<&Value> = choices.iter().filter(|c| c.get("type") != Some(&json!("null"))).collect();
        if let [one] = kept[..] {
            return plain(one, kernel);
        }
    }
    let mut out = schema.clone();
    if let Some(map) = out.as_object_mut() {
        for word in ["x-teal", "format", "default", "description"] {
            map.remove(word);
        }
        if let Some(kinds) = map.get("type").and_then(Value::as_array) {
            let kind = kinds.iter().find(|k| k.as_str() != Some("null")).cloned().unwrap_or_default();
            map.insert("type".into(), kind);
        }
    }
    out
}

/// Tools that change the project: each is one undo step, and any of them may
/// be a step of a `batch`.
pub(crate) const BATCHABLE: [&str; 13] = [
    "add_part",
    "set_part",
    "add_clip",
    "edit_clip",
    "add_device",
    "set_device",
    "automate",
    "set_project",
    "mark",
    "duplicate_clip",
    "repeat_bars",
    "remove",
    "chain_apply",
];

pub(crate) const UNDO: &str =
    "Undoable: the whole call is one undo step, and a call that fails changes nothing.";

/// Either of two kinds of value, as `anyOf`.
pub(crate) fn either(first: Value, second: Value, description: String) -> Value {
    json!({ "anyOf": [first, second], "description": description })
}

pub(crate) fn number() -> Value {
    json!({"type": "number"})
}

pub(crate) fn text() -> Value {
    json!({"type": "string"})
}

pub(crate) fn integer() -> Value {
    json!({"type": "integer"})
}

pub(crate) fn part_ref(what: &str) -> Value {
    either(
        integer(),
        text(),
        format!("{what}: its id, its name (any unique part of it, ignoring case), or \"master\""),
    )
}

pub(crate) fn position(what: &str) -> Value {
    either(
        number(),
        text(),
        format!("{what}. A JSON number is beats (quarter notes) from the start, 0 being the start; a string counts bars and beats from 1: \"3.1\" or \"3:1\" or \"bar 3 beat 1\" is the downbeat of bar 3, \"2.3.50\" half a beat after beat 3 of bar 2"),
    )
}

pub(crate) fn length(what: &str) -> Value {
    either(
        number(),
        text(),
        format!("{what}: beats as a number (1 is a quarter note), \"2 bars\", or a note value such as \"1/8\", \"1/16\" or dotted \"1/4.\""),
    )
}

pub(crate) fn place_ref(what: &str) -> Value {
    either(
        integer(),
        text(),
        format!("{what}: its id, or its name (get_project lists them)"),
    )
}

pub(crate) fn pitch(what: &str) -> Value {
    json!({
        "anyOf": [
            {"type": "string"},
            {"type": "integer", "minimum": 0, "maximum": 127}
        ],
        "description": format!("{what}: a note name (\"C4\", \"F#3\", \"Bb2\", middle C is C4) or a MIDI number"),
    })
}

pub(crate) fn pitches(what: &str) -> Value {
    json!({
        "type": "array",
        "items": pitch("A pitch"),
        "description": what,
    })
}

pub(crate) fn notes_schema(what: &str) -> Value {
    json!({
        "type": "array",
        "description": format!("{what}. Each note is a string \"pitch start [length] [velocity]\" such as \"C4 0 1 100\", \"E4 2.5 1/8\", \"G4 2:1 1/4 90\" or a chord \"C4+E4+G4 2 2\", or an object. In strings the start is beats from the clip's start (\"2.5\"), or bar:beat within the clip with a colon (\"1:3\" = beat 3 of the clip's first bar); in objects a string start is bar.beat (\"1.3\") or bar:beat. Length defaults to 1 beat, velocity to 100. Middle C is C4 (MIDI 60)."),
        "items": {
            "anyOf": [
                {"type": "string", "description": "\"pitch start [length] [velocity]\""},
                {
                    "type": "object",
                    "description": "A note as an object",
                    "properties": {
                        "pitch": {
                            "anyOf": [
                                {"type": "string"},
                                {"type": "integer", "minimum": 0, "maximum": 127},
                                {"type": "array", "items": pitch("A pitch of the chord")}
                            ],
                            "description": "A note name (\"C4\", \"F#3\", \"Bb2\"), a MIDI number 0 to 127, or a chord (\"C4+E4+G4\" or a list of those)"
                        },
                        "start": either(number(), text(), "Beats from the clip's start, or \"bar.beat\" within the clip".into()),
                        "length": either(number(), text(), "Beats, or a note value like \"1/8\". Default 1".into()),
                        "velocity": {"type": "integer", "minimum": 1, "maximum": 127, "description": "1 to 127, default 100"}
                    },
                    "required": ["pitch"],
                    "additionalProperties": false
                }
            ]
        }
    })
}

pub(crate) fn device_spec() -> Value {
    json!({
        "anyOf": [
            {"type": "string", "description": "A device kind or a search such as \"synth\" or \"dragonfly hall\""},
            {
                "type": "object",
                "description": "A device with its settings",
                "properties": {
                    "kind": {"type": "string", "description": "Device kind (\"synth\", \"clap:...\") or words to search for; the first match is used, built-in devices first"},
                    "params": params_schema("Parameter values by key or name, e.g. {\"cutoff\": 800, \"wave\": \"saw\"}"),
                    "bypass": {"type": "boolean", "description": "Start bypassed"}
                },
                "required": ["kind"],
                "additionalProperties": false
            }
        ],
        "description": "A device by kind, or an object with its kind and parameters",
    })
}

pub(crate) fn params_schema(description: &str) -> Value {
    json!({
        "type": "object",
        "description": description,
        "additionalProperties": {
            "anyOf": [{"type": "number"}, {"type": "string"}],
            "description": "A number, or the name of a choice"
        },
    })
}

pub(crate) fn clip_spec() -> Value {
    json!({
        "type": "object",
        "description": "A clip",
        "properties": {
            "name": api_field("ClipChanges", "name", "Clip name"),
            "start": position("Where the clip starts on the timeline"),
            "length": length("Clip length; default whole bars covering the notes"),
            "notes": notes_schema("The clip's notes"),
            "file": api_field("ClipChanges", "file", "An audio file (WAV, AIFF, FLAC, MP3, Ogg) for an audio clip instead of notes"),
        },
        "additionalProperties": false
    })
}

pub(crate) fn send_spec(description: &str) -> Value {
    json!({
        "type": "array",
        "description": description,
        "items": {
            "type": "object",
            "description": "A send",
            "properties": {
                "target": part_ref("Part to send to"),
                "level": {"type": "number", "description": "Send level in dB (default 0)"}
            },
            "required": ["target"],
            "additionalProperties": false
        }
    })
}

pub(crate) fn obj(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// The note-range filter of `get_clip`.
pub(crate) fn note_filter() -> Value {
    json!({
        "from": position("Only notes starting at or after this point in the clip"),
        "to": position("Only notes starting before this point in the clip"),
        "pitches": pitches("Only these pitches"),
    })
}

/// Instructions for the model, sent with `server/discover`. They name the
/// skills to read first; the skills hold the conventions.
pub(crate) const INSTRUCTIONS: &str = "\
This server drives a session of paw, a personal audio workstation. Before the first tool call, \
read the skill skill://paw/paw-session/SKILL.md: ids, positions in beats or bars, pitches, undo, \
and how to check what you made without ears. To write or change music, read \
skill://paw/paw-music/SKILL.md; for instruments, effects, chains and the mix, read \
skill://paw/paw-sound/SKILL.md. skills/list gives every skill, those of the loaded extensions \
too, and resources/read reads each file of a skill. get_project shows the project and the ids \
that the other tools take.";
