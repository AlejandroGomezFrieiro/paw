//! The words of the model in the text of a part graph. The text that
//! `paw.chain` shows and the file `devices.chain` of a project folder
//! write a node, a port, a wire end and a MIDI output with these words, so
//! that the two texts agree.

use chain_syntax::{Dimension, End as TextEnd, Field, Number, Value};

use super::print::field;
use crate::model::graph::{End, PartPaths, Port, PortRef, made_of, made_word};
use crate::model::ids::NodeId;
use crate::model::{MidiOutput, OutForm};

/// The word of an output pair before its number: `out2`.
pub(crate) const OUT_PORT: &str = "out";

/// The local id of node `id` in the text of its part: `s1`, `midi`, or
/// its number.
pub(crate) fn local(id: NodeId) -> String {
    made_of(id).map_or_else(|| id.get().to_string(), made_word)
}

/// The word of a port in the text.
pub(crate) fn port_word(port: Port) -> String {
    match port {
        Port::Notes => "notes".into(),
        Port::Pre => "pre".into(),
        Port::Midi => "midi".into(),
        Port::Key => "key".into(),
        Port::Pair(pair) => format!("{OUT_PORT}{pair}"),
        Port::State => "state".into(),
    }
}

pub(crate) fn decibels(value: f64) -> Value {
    Value::Number(Number::with(value, Dimension::Gain))
}

/// The end `end` of a wire: a node of the part by its local id when
/// `is_own` says so, else the path of the node in the project.
pub(crate) fn text_end(end: &PortRef, is_own: impl Fn(NodeId) -> bool, paths: &PartPaths) -> TextEnd {
    let (node, port) = match &end.end {
        End::Node(id) => (*id, end.port.map(port_word)),
        End::Param(id, key) => (*id, Some(key.to_string())),
    };
    if is_own(node) {
        return TextEnd::Node { id: local(node), port };
    }
    TextEnd::Outside(match port {
        Some(port) => format!("{}.{port}", paths.path_with_id(node)),
        None => paths.path(node),
    })
}

/// The fields of the node of a MIDI output: its port, and its channel,
/// form and members when they are set.
pub(crate) fn midi_out_fields(out: &MidiOutput) -> Vec<Field> {
    let mut fields = vec![field("port", Value::Text(out.port.clone()))];
    fields.extend(out.channel.map(|channel| field("channel", Value::Number(Number::plain(f64::from(channel))))));
    if out.form != OutForm::default()
        && let Ok(serde_json::Value::String(form)) = serde_json::to_value(out.form)
    {
        fields.push(field("form", Value::Text(form)));
    }
    fields.extend(out.members.map(|members| field("members", Value::Number(Number::plain(f64::from(members))))));
    fields
}
