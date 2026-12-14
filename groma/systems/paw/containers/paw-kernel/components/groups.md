---
type: C4 Component
title: Groups
status: stable
groma:
  id: groups
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/groups.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.node_set, paw.api.part_get, paw.api.part_list, paw.api.part_move, paw.api.part_remove, paw.api.part_set, require("paw.api") | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on, paw.events.pattern, paw.events.stamp, require("paw.events") | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callback: require("paw.events.kernel") | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | Invokes supplied callbacks: paw.folds, paw.folds.group_closed, paw.folds.set_group | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.head, paw.graph.is_folder, paw.graph.role, require("paw.graph") | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.lines | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.add_part | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.window | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
| [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.forget_row_map, paw.view_state.row_map, require("paw.view_state") | teal |
