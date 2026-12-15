---
type: C4 Component
title: Controls
status: stable
groma:
  id: editor-controls
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/editor/controls.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_param, paw.api.device_param_text, paw.api.lane_list, paw.api.lane_value_at, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.tempo_seconds | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.stamp, require("paw.events") | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.of, require("paw.graph") | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callbacks: paw.lanes.clip_lanes, require("paw.lanes") | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | Invokes supplied callback: require("paw.note_data") | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [runtime/lua/paw/part_kinds.lua](../../../../../../runtime/lua/paw/part_kinds.lua) | Invokes supplied callback: paw.part_kinds.spec | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | Invokes supplied callbacks: paw.producers.get, require("paw.producers") | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, require("paw.timegrid") | teal |
| [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
