---
type: C4 Component
title: Graph
status: stable
groma:
  id: views-graph
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/graph.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.surface_cursor, paw.api.surface_cursor_set, require("paw.api") | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part_id | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changed, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/graph_layout.tl](../../../../../../runtime/lua/paw/graph_layout.tl) | Invokes supplied callbacks: paw.graph_layout.lay, require("paw.graph_layout") | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.device_part, paw.graph.export, paw.graph.head, paw.graph.inserts, paw.graph.name, paw.graph.node, paw.graph.part_of, paw.graph.project, paw.graph.send_word, require("paw.graph") | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.folded, paw.groups.is_group, paw.groups.of | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callbacks: paw.lanes, paw.lanes.clip_lanes, paw.lanes.name | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.alternate, paw.layout.current, paw.layout.maximize, paw.layout.show_in, paw.layout.windows | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | Invokes supplied callbacks: paw.surface.changed, paw.surface.ready | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.titlebar, paw.ui.view, paw.ui.view_focused | teal |
| [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, require("paw.util") | teal |
