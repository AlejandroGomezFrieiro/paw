---
type: C4 Component
title: Lanes
status: stable
groma:
  id: paw-lanes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/lanes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.lane_get, paw.api.lane_list, paw.api.lane_points, paw.api.lane_set_points, paw.api.lane_value_at, paw.api.node_get, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.pan_text | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.part_removed, require("paw.events.kernel") | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callback: paw.frontend.format_value | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.lanes_feed, require("paw.graph") | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callback: paw.groups.row_map | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes, paw.takes.any_lanes_shown | teal |
| [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.open_rows, paw.view_state.set_open, require("paw.view_state") | teal |
