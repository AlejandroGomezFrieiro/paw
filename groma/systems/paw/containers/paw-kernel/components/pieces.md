---
type: C4 Component
title: Pieces
status: stable
groma:
  id: pieces
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/heads/pieces.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.lane_list, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | Invokes supplied callbacks: paw.audio.label, paw.audio.level | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.beat | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.db_text, paw.draw.g, paw.draw.pan_text, paw.draw.part_peak | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.device_changed, paw.events.kernel.device_ready, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | Invokes supplied callbacks: paw.folds.count, paw.folds.name, paw.folds.row | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | Invokes supplied callbacks: paw.freeze, paw.freeze.state | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.role, require("paw.graph") | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.depth, paw.groups.folded, paw.groups.is_group, paw.groups.linked, paw.groups.members | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | Invokes supplied callbacks: paw.head_kind.chip, paw.head_kind.flags, paw.head_kind.records, paw.head_kind.word, require("paw.head_kind") | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | Invokes supplied callbacks: paw.heads.gestures, paw.heads.live_place, paw.heads.piece, require("paw.heads") | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | Invokes supplied callbacks: paw.lane_derive.bake, paw.lane_derive.sources, require("paw.lane_derive") | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callbacks: paw.lanes.format, paw.lanes.name, paw.lanes.value_at | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callback: paw.modifiers.label | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callback: paw.nest.returns | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/part_kinds.lua](../../../../../../runtime/lua/paw/part_kinds.lua) | Invokes supplied callback: paw.part_kinds.spec | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/partcolumn.tl](../../../../../../runtime/lua/paw/partcolumn.tl) | Invokes supplied callback: paw.partcolumn.shows | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | Invokes supplied callback: paw.vca.members | teal |
| [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | Invokes supplied callback: require("paw.views.clip_looks") | teal |
