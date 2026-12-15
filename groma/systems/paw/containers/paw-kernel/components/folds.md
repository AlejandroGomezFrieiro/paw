---
type: C4 Component
title: Folds
status: stable
groma:
  id: folds
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/folds.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.part_id, paw.cursor.set_beat, paw.cursor.set_part | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, require("paw.events") | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.is_group, paw.groups.members, paw.groups.of, paw.groups.rows | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions, paw.regions.find, paw.regions.path, paw.regions.walk | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.bar_offset, paw.scope.current, paw.scope.holder, paw.scope.parts, paw.scope.window | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callback: require("paw.timegrid") | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.exists, require("paw.util") | teal |
| [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.folds, paw.view_state.row_map, paw.view_state.set_folds, require("paw.view_state") | teal |
