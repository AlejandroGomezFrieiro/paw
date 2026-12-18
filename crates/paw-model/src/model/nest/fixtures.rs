//! Projects with nests, for the tests of paw-model and of paw-core.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::{Nest, NestId, NestMeter, NestTempo};
use crate::model::sections::Sections;
use crate::model::{Clip, Id, Markings, Part, Project};

/// Add to `p` a part Amp (id 4) whose chain holds a gain device (5) and
/// a linked rack of one gain device (6), with its definition Glue. The
/// ids of its chain are from 21.
pub fn add_amp_with_a_rack(p: &mut Project) {
    use crate::model::chain::{BuiltinSplit, Chain, Node, Split};
    use crate::model::ids::{DeviceId, NodeId, PartId};
    use crate::model::owner::OwnerRef;
    let gain = |id: u64| {
        let device = json!({ "id": id, "kind": "gain", "bypass": false, "params": { "gain": -6.0 } });
        Arc::new(serde_json::from_value(device).expect("a device"))
    };
    let mut node = 20;
    let mut new_id = move || {
        node += 1;
        NodeId::new(node)
    };
    let mut amp = Part::new(4);
    amp.name = "Amp".into();
    *amp.devices_mut().expect("a part has devices") = vec![gain(5), gain(6)];
    let mut chain = Chain::serial([DeviceId::new(5)], &mut new_id);
    let mut inner = Split::new(BuiltinSplit::CHAIN.kind(), serde_json::Map::new(), 1, &mut new_id);
    inner.branches[0].nodes.push(Node::Device(DeviceId::new(6)));
    let split = inner.id;
    chain.root.branches[0].nodes.push(Node::Split(Box::new(inner)));
    *amp.chain_mut().expect("a part has a chain") = Some(Arc::new(chain));
    p.parts.push(Arc::new(amp));
    p.rack_define(OwnerRef::Part(PartId::new(4)), split, "Glue", &mut new_id).expect("a linked rack");
}

/// A clip that places nest `nest` at `start`, playing `play`.
pub fn nest_clip(id: Id, nest: u64, start: f64, play: Value) -> Arc<Clip> {
    let clip = json!({
        "id": id, "name": "", "start": start, "length": 32.0, "muted": false,
        "content": { "kind": "nest", "nest": nest, "play": play },
    });
    Arc::new(serde_json::from_value(clip).expect("a nest clip"))
}

/// Add nest `id` named `name` to `p`, with its master (part `id + 1`)
/// and one more part (`id + 2`, `Keys`) that holds `clips`.
pub fn add_nest(p: &mut Project, id: u64, name: &str, clips: Vec<Arc<Clip>>) {
    let nest = NestId(id);
    let mut master = Part::new(id + 1);
    master.name = "Master".into();
    master.nest = Some(nest);
    let mut keys = Part::new(id + 2);
    keys.name = "Keys".into();
    keys.nest = Some(nest);
    for clip in clips {
        keys.clips.push(clip);
    }
    p.parts.push(Arc::new(keys));
    p.parts.push(Arc::new(master));
    p.nests.insert(
        nest,
        Arc::new(Nest {
            id: nest,
            name: name.into(),
            length: 32.0,
            tempo: NestTempo::default(),
            meter: NestMeter::default(),
            master: id + 1,
            kind: None,
            markings: Markings::default(),
            meta: Map::new(),
            source: None,
            origin: None,
            sections: Sections::default(),
        }),
    );
    p.mark_roots();
}

/// A song with one part (id 1) that places nest `first` with its mix.
pub fn song(first: u64) -> Project {
    let mut p = Project::default();
    let mut row = Part::new(1);
    row.name = "Ballad".into();
    row.clips.push(nest_clip(2, first, 0.0, json!("master")));
    p.parts.push(Arc::new(row));
    p
}
