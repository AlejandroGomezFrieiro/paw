---
type: C4 Component
title: Derived lanes
status: stable
groma:
  id: derived-lanes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/derived_lanes.tl
      symbol: M
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/derived_lanes.tl](../../../../../../runtime/lua/paw/views/derived_lanes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, require("paw.api") | teal |
| [runtime/lua/paw/views/derived_lanes.tl](../../../../../../runtime/lua/paw/views/derived_lanes.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/derived_lanes.tl](../../../../../../runtime/lua/paw/views/derived_lanes.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip, paw.cursor.part_id, paw.cursor.source | teal |
| [runtime/lua/paw/views/derived_lanes.tl](../../../../../../runtime/lua/paw/views/derived_lanes.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.focused | teal |
| [runtime/lua/paw/views/derived_lanes.tl](../../../../../../runtime/lua/paw/views/derived_lanes.tl) | [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | Invokes supplied callbacks: paw.lane_derive.clips, paw.lane_derive.derive, paw.lane_derive.detach, paw.lane_derive.is_derived, paw.lane_derive.name, paw.lane_derive.render_clip, paw.lane_derive.render_lane, require("paw.lane_derive") | teal |
| [runtime/lua/paw/views/derived_lanes.tl](../../../../../../runtime/lua/paw/views/derived_lanes.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.lane_of_take | teal |
| [runtime/lua/paw/views/derived_lanes.tl](../../../../../../runtime/lua/paw/views/derived_lanes.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/derived_lanes.tl](../../../../../../runtime/lua/paw/views/derived_lanes.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callback: paw.takes.provenance | teal |
