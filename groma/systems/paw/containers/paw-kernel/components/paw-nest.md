---
type: C4 Component
title: Nest
status: stable
groma:
  id: paw-nest
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/nest.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.clip_get, paw.api.clip_notes, paw.api.clip_remove, paw.api.clip_set, paw.api.freeze_played, paw.api.lane_list, paw.api.lane_points, paw.api.lane_set_points, paw.api.nest_add, paw.api.nest_export, paw.api.nest_get, paw.api.nest_import, paw.api.nest_list, paw.api.nest_own, paw.api.nest_promote, paw.api.nest_returned, paw.api.nest_save, paw.api.nest_set, paw.api.nest_unique, paw.api.node_set, paw.api.part_add, paw.api.part_get, paw.api.part_list, paw.api.part_remove, paw.api.part_set, paw.api.project_get, paw.api.project_set, paw.api.row_returns, paw.api.scope_export, paw.api.undo_discard, paw.api.undo_pending, require("paw.api") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callbacks: paw.api.signature_remove, paw.api.signature_set, paw.api.tempo_at, paw.api.tempo_bar_of, paw.api.tempo_points, paw.api.tempo_seconds, paw.api.tempo_set_points, paw.api.tempo_signature | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.define, paw.command.run, require("paw.command") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip, paw.cursor.part_id, paw.cursor.set_beat, paw.cursor.set_part | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.listened, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.nest_copied, require("paw.events.kernel") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.head, require("paw.graph") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.add, paw.groups.home, paw.groups.is_group, paw.groups.members, paw.groups.row_map | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | Invokes supplied callback: paw.loading.open | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.add_part, paw.objects.time | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/part_kinds.lua](../../../../../../runtime/lua/paw/part_kinds.lua) | Invokes supplied callback: paw.part_kinds | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions, paw.regions.add, paw.regions.find, paw.regions.list, paw.regions.path, paw.regions.set | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.bar_offset, paw.scope.breadcrumb, paw.scope.current, paw.scope.enter, paw.scope.name, paw.scope.nest, paw.scope.nest_time, paw.scope.parts, paw.scope.path, paw.scope.shown, paw.scope.span, paw.scope.widen | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.expand_path, require("paw.util") | teal |
| [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.open_rows, paw.view_state.set_in_place, require("paw.view_state") | teal |
