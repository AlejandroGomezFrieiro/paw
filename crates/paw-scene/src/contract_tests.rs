//! The values of the view contract on the wire: the description of a view,
//! the marks of a layer and a surface.

use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::description::{Align, Column, ColumnInsert, Content, ContractError, Place, Rows, Size, ViewDescription, ViewExtension, WaveScale};
use crate::marks::{Mark, MarkLayer, MarkPlace, Target};
use crate::surface::{InfoSlot, Surface, SurfaceBox, SurfaceLink};
use crate::{Axis, Kind, Node, Picture, Plane};

/// `value` as JSON, and that JSON read again.
fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T, what: &str) -> Value {
    let wire = serde_json::to_value(value).unwrap();
    let back: T = serde_json::from_value(wire.clone()).unwrap_or_else(|error| panic!("{what}: {error} in {wire}"));
    assert_eq!(&back, value, "{what} comes back the same from {wire}");
    wire
}

fn read<T: DeserializeOwned>(wire: Value) -> Result<T, String> {
    serde_json::from_value(wire).map_err(|error| error.to_string())
}

fn column(content: Content, size: Size, align: Align) -> Column {
    Column { name: None, content, size, align }
}

fn arrange() -> ViewDescription {
    ViewDescription {
        rows: Rows::Parts,
        columns: vec![
            column(Content::Field { field: "index".into(), format: None }, Size::Width(3), Align::Right),
            column(Content::Stripe, Size::Fit, Align::Left),
            column(Content::Field { field: "name".into(), format: None }, Size::Flex(1), Align::Left),
            column(Content::Chips { items: vec!["mute".into(), "solo".into()] }, Size::Fit, Align::Center),
            column(Content::Field { field: "volume".into(), format: Some("%.1f".into()) }, Size::Width(5), Align::Left),
            column(Content::Timeline { lane: "clips".into() }, Size::Flex(4), Align::Left),
        ],
        layers: vec!["grid".into(), "clips".into(), "cursor".into()],
        status: vec!["mode".into(), "position".into()],
        glyphs: BTreeMap::new(),
        hues: Vec::new(),
        ascii: false,
        wave_scale: WaveScale::Linear,
        bands: Vec::new(),
    }
}

fn names(description: &ViewDescription) -> Vec<&str> {
    description.columns.iter().map(Column::name).collect()
}

#[test]
fn each_value_of_the_contract_comes_back_the_same_from_the_wire() {
    let wire = round_trip(&arrange(), "a description");
    assert_eq!(wire["columns"][0], json!({ "field": "index", "width": 3, "align": "right" }), "a column as Lua writes it");
    assert_eq!((wire.get("ascii"), wire.get("wave_scale")), (None, None), "plain glyphs and a linear waveform are the default");
    let wire = round_trip(&ViewDescription { ascii: true, wave_scale: WaveScale::Db, ..arrange() }, "a description in ASCII in dB");
    assert_eq!((&wire["ascii"], &wire["wave_scale"]), (&json!(true), &json!("db")), "the glyphs and the scale as Lua writes them");
    let roll = ViewDescription {
        rows: Rows::Pitches,
        columns: vec![column(Content::Keys, Size::Width(5), Align::Left), column(Content::Timeline { lane: "notes".into() }, Size::Flex(1), Align::Left)],
        bands: vec!["ruler".into(), "velocity".into()],
        ..arrange()
    };
    let wire = round_trip(&roll, "a description of the rows of pitch");
    assert_eq!((&wire["rows"], &wire["columns"][0], &wire["bands"]), (&json!("pitches"), &json!({ "widget": "keys", "width": 5 }), &json!(["ruler", "velocity"])), "a roll as Lua writes it");
    let extension = ViewExtension {
        columns: vec![
            ColumnInsert { column: column(Content::Field { field: "meta.lyrics".into(), format: None }, Size::Width(8), Align::Left), place: Place::After("name".into()) },
            ColumnInsert { column: column(Content::Stripe, Size::Fit, Align::Left), place: Place::Before("index".into()) },
            ColumnInsert { column: column(Content::Field { field: "pan".into(), format: None }, Size::Fit, Align::Left), place: Place::End },
            ColumnInsert { column: Column { name: Some("lint".into()), ..column(Content::Chips { items: vec!["error".into()] }, Size::Fit, Align::Left) }, place: Place::End },
        ],
    };
    round_trip(&extension, "an extension");
    let mark = |target, place| Mark { target, text: "E".into(), style: "DiagnosticError".into(), place };
    let layer = MarkLayer {
        priority: 30,
        marks: vec![
            mark(Target::Part(3), MarkPlace::Start),
            mark(Target::Clip(12), MarkPlace::End),
            mark(Target::Time { from: 4.0, to: 8.5 }, MarkPlace::Over),
            mark(Target::Time { from: 2.0, to: 2.0 }, MarkPlace::Start),
        ],
    };
    let wire = round_trip(&layer, "the marks of a layer");
    assert_eq!(wire["marks"][3], json!({ "from": 2.0, "text": "E", "style": "DiagnosticError" }), "a mark at one beat");
    let plane = Plane { x: Axis { domain: "beat".into(), from: 0.0, per: 4.0 }, y: Axis { domain: "line".into(), from: 0.0, per: 1.0 } };
    let mut head = Node::new("head:7", Kind::Run { text: "●".into() }, [2.0, 3.0, 0.25, 1.0]);
    head.hit = Some(json!({ "kind": "note", "id": 7 }));
    head.kids = vec!["head:7/stem".into()];
    head.hl = Some("Normal".into());
    let stem = Node::new("head:7/stem", Kind::Fill { ch: Some('|') }, [0.0, -2.0, 0.25, 2.0]);
    let ink = Node::new("ink", Kind::Picture(Picture { ops: serde_json::from_value(json!([["r", 0, 0, 8, 4, "#ffffff"]])).ok(), blob: None, px: [64.0, 32.0], under: true }), [0.0, 0.0, 16.0, 8.0]);
    let surface = Surface {
        size: [40.0, 10.0],
        plane: Some(plane),
        root: vec!["ink".into(), "head:7".into()],
        nodes: vec![ink, head, stem],
        boxes: vec![
            SurfaceBox { id: 7, kind: "note".into(), rect: [2.0, 3.0, 0.25, 1.0], beat: Some(2.0), row: Some(3.0), more: Vec::new(), info: Some("C4".into()) },
            SurfaceBox { id: 1, kind: "measure".into(), rect: [0.0, 0.0, 4.0, 5.0], beat: None, row: None, more: vec![[0.0, 6.0, 4.0, 2.0]], info: None },
        ],
        pinned: vec!["title".into()],
        viewport: Some([0.0, 1.0, 40.0, 9.0]),
        info: Some(InfoSlot { rect: [20.0, 0.0, 20.0, 1.0], hl: Some("Dim".into()), style: crate::cells::Style::default() }),
        links: vec![SurfaceLink { from: 1, to: 7, kind: Some("audio".into()) }],
        focus: Some(7),
    };
    round_trip(&surface, "a surface");
}

#[test]
fn a_column_takes_the_keys_of_its_kind_only() {
    let cases: [(Value, &str); 12] = [
        (json!({ "field": "name", "widget": "stripe" }), "a column has `field` and `widget`: give one of them"),
        (json!({ "width": 4 }), "a column has no `field` and no `widget`: give one of them"),
        (json!({ "widget": "chips" }), "the widget `chips` needs `items`, the names of its chips"),
        (json!({ "widget": "timeline" }), "the widget `timeline` needs `lane`, the name of what it shows"),
        (json!({ "widget": "stripe", "format": "%d" }), "the column `stripe` has `format`, which only a column of a `field` takes"),
        (json!({ "field": "name", "lane": "clips" }), "the column `name` has `lane`, which only a column of the widget `timeline` takes"),
        (json!({ "field": "name", "width": 4, "flex": 1 }), "the column `name` has `width` and `flex`: give one of them"),
        (json!({ "field": "name", "flex": 0 }), "the column `name` has a width or a flex of 0"),
        (json!({ "field": "name", "after": "index" }), "the column `name` has `after`: only `paw.view.extend` places a column"),
        (json!({ "field": "volume", "format": "%.1f dB %d" }), "the column `volume` has the format `%.1f dB %d`: give a format of one number, such as `%.1f` or `%3d`"),
        (json!({ "field": "volume", "format": "%s" }), "the column `volume` has the format `%s`: give a format of one number, such as `%.1f` or `%3d`"),
        (json!({ "field": "volume", "name": "gain", "format": "%100d" }), "the column `gain` has the format `%100d`: give a format of one number, such as `%.1f` or `%3d`"),
    ];
    for (wire, message) in cases {
        assert_eq!(read::<Column>(wire.clone()), Err(message.to_string()), "{wire}");
    }
    let unknown = read::<Column>(json!({ "field": "name", "widht": 4 })).unwrap_err();
    assert!(unknown.starts_with("unknown field `widht`"), "a misspelled key: {unknown}");
    let widget = read::<Column>(json!({ "widget": "knob" })).unwrap_err();
    assert!(widget.starts_with("unknown variant `knob`, expected one of `stripe`, `chips`, `timeline`"), "{widget}");
    for format in ["%.1f", "%+5.2f dB", "%3d%%", "%-#x"] {
        assert!(read::<Column>(json!({ "field": "volume", "format": format })).is_ok(), "the format {format}");
    }
    let both = read::<ColumnInsert>(json!({ "field": "pan", "after": "a", "before": "b" }));
    assert_eq!(both, Err("the column `pan` has `after` and `before`: give one of them".to_string()));
}

#[test]
fn an_extension_puts_each_column_at_its_place() {
    let mut description = arrange();
    let insert = |field: &str, place| ColumnInsert { column: column(Content::Field { field: field.into(), format: None }, Size::Fit, Align::Left), place };
    let extension = ViewExtension {
        columns: vec![insert("lyrics", Place::After("name".into())), insert("pan", Place::Before("index".into())), insert("cpu", Place::End)],
    };
    description.extend(&extension).unwrap();
    assert_eq!(names(&description), ["pan", "index", "stripe", "name", "lyrics", "chips", "volume", "timeline", "cpu"]);
}

#[test]
fn an_extension_that_cannot_place_a_column_changes_nothing() {
    let mut description = arrange();
    let insert = |field: &str, place| ColumnInsert { column: column(Content::Field { field: field.into(), format: None }, Size::Fit, Align::Left), place };
    let lost = ViewExtension { columns: vec![insert("lyrics", Place::End), insert("pan", Place::After("gain".into()))] };
    assert_eq!(description.extend(&lost), Err(ContractError::NoAnchor { column: "gain".into() }));
    let twice = ViewExtension { columns: vec![insert("name", Place::End)] };
    assert_eq!(description.extend(&twice), Err(ContractError::DuplicateColumn { column: "name".into() }));
    let chips = ViewExtension { columns: vec![ColumnInsert { column: column(Content::Chips { items: vec!["lint".into()] }, Size::Fit, Align::Left), place: Place::End }] };
    assert_eq!(description.extend(&chips), Err(ContractError::DuplicateColumn { column: "chips".into() }), "a second widget needs a name");
    assert_eq!(description, arrange(), "the description before the failed extensions");
}

#[test]
fn a_description_names_each_column_and_layer_once() {
    assert_eq!(arrange().check(), Ok(()));
    let mut twice = arrange();
    twice.columns.push(column(Content::Stripe, Size::Fit, Align::Left));
    assert_eq!(twice.check(), Err(ContractError::DuplicateColumn { column: "stripe".into() }));
    let mut layers = arrange();
    layers.layers.push("grid".into());
    assert_eq!(layers.check(), Err(ContractError::DuplicateLayer { layer: "grid".into() }));
}

#[test]
fn a_mark_is_on_one_thing() {
    let cases: [(Value, &str); 4] = [
        (json!({ "part": 1, "clip": 2, "style": "S" }), "a mark has 2 of `part`, `clip` and `from`: give one of them"),
        (json!({ "style": "S" }), "a mark has 0 of `part`, `clip` and `from`: give one of them"),
        (json!({ "clip": 2, "to": 4, "style": "S" }), "a mark has `to` and no `from`"),
        (json!({ "from": 4, "to": 2, "style": "S" }), "a mark ends at beat 2, before its start at beat 4"),
    ];
    for (wire, message) in cases {
        assert_eq!(read::<Mark>(wire.clone()), Err(message.to_string()), "{wire}");
    }
    for (from, to) in [(f64::NAN, 1.0), (0.0, f64::INFINITY)] {
        let wire = crate::marks::ViewMark { from: Some(from), to: Some(to), style: "S".into(), ..Default::default() };
        assert!(matches!(Mark::try_from(wire), Err(ContractError::NotFinite { .. })), "the beats {from} to {to}");
    }
    let point = read::<Mark>(json!({ "from": 4, "style": "S" })).unwrap();
    assert_eq!(point.target, Target::Time { from: 4.0, to: 4.0 }, "a mark at one beat");
}
