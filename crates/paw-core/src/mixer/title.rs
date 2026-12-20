//! The words of the title bar of the mixer: how many strips, buses, VCAs
//! and folders the scope has, and what the row of the cursor is called and
//! holds. `K` names a row with the same words.

use schemars::JsonSchema;
use serde::Serialize;

use super::db_text;
use super::rows::{RowKind, StripRow};
use crate::model::graph::{Role, Routes};
use crate::model::{Id, Part, Project, Target};
use crate::session::Session;

/// The words of the title of the mixer for the parts `parts` of its scope:
/// `3 strips, 1 bus`, or `no parts`.
pub(crate) fn counts(project: &Project, parts: &[Id]) -> String {
    let mut n = [0_usize; 4];
    for part in parts.iter().filter_map(|&id| project.part(id)) {
        match part.role() {
            Some(Role::Strip) => n[0] += 1,
            Some(Role::Bus) => n[1] += 1,
            Some(Role::Vca) => n[2] += 1,
            None => n[3] += 1,
            Some(_) => {}
        }
    }
    let names = [("strip", "strips"), ("bus", "buses"), ("VCA", "VCAs"), ("folder", "folders")];
    let words: Vec<String> = n
        .iter()
        .zip(names)
        .filter(|(count, _)| **count > 0)
        .map(|(&count, (one, many))| format!("{count} {}", if count == 1 { one } else { many }))
        .collect();
    if words.is_empty() { "no parts".to_owned() } else { words.join(", ") }
}

/// What a row of a strip is called and what it holds: `volume` and
/// `-6.0`, `send to Reverb` and `-9.0 dB`, `insert 1 EQ` and `on`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "MixerRowText")]
pub(crate) struct RowText {
    pub name: String,
    pub value: String,
    /// The text of the title bar: the part, the name and the value.
    pub title: String,
}

/// The words of the row `row` of the strip of `part`.
pub(crate) fn row_text(session: &Session, routes: &Routes, part: &Part, row: &StripRow) -> RowText {
    let project = &session.doc.project;
    let index = row.here.index.wrapping_sub(1);
    let (name, value) = match row.here.kind {
        RowKind::Volume => match session.lane_value(part, &Target::Volume) {
            Some(value) => ("volume".to_owned(), format!("{} A", db_text(value))),
            None => ("volume".to_owned(), db_text(part.volume())),
        },
        RowKind::Pan => ("pan".to_owned(), format!("{:+.2}", session.lane_value(part, &Target::Pan).unwrap_or_else(|| part.pan()))),
        RowKind::Send => match routes.sends(part).get(index) {
            Some(send) => {
                let target = project.part(send.target).map_or("?", |t| t.name.as_str());
                (format!("send to {target}"), format!("{:+.1} dB", send.level))
            }
            None => ("send to ?".to_owned(), String::new()),
        },
        RowKind::Insert => match part.devices().get(index) {
            Some(device) => (format!("insert {} {}", row.here.index, session.device_shown_name(device)), on_off(!device.bypass)),
            None => (format!("insert {}", row.here.index), String::new()),
        },
        RowKind::Toggle => {
            let field = row.here.field.as_deref().unwrap_or_default();
            (switch_word(field).to_owned(), on_off(switch_on(part, field)))
        }
    };
    let title = format!("{} {name} {value}", part.name);
    RowText { name, value, title }
}

/// The word of a switch in the title: `arm` for `armed`.
fn switch_word(field: &str) -> &str {
    if field == "armed" { "arm" } else { field }
}

/// Whether the switch `field` of the head of `part` is on.
pub(crate) fn switch_on(part: &Part, field: &str) -> bool {
    match field {
        "mute" => part.is_muted(),
        "solo" => part.solo(),
        "armed" => part.armed(),
        _ => part.monitor(),
    }
}

fn on_off(on: bool) -> String {
    (if on { "on" } else { "off" }).to_owned()
}
