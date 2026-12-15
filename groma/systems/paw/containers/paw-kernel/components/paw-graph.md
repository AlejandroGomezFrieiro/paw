---
type: C4 Component
title: Graph
status: stable
groma:
  id: paw-graph
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/graph.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.part_graph_apply, paw.api.part_graph_text | teal |
| [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.graph_project, paw.api.node_get, paw.api.node_set, paw.api.part_get, paw.api.part_list, paw.api.part_set, paw.api.undo_label, paw.api.wire_add, paw.api.wire_remove, require("paw.api") | teal |
| [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_write | teal |
| [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.stamp, require("paw.events") | teal |
| [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, require("paw.songmaster") | teal |
