---
type: C4 Component
title: Query
status: stable
groma:
  id: query
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/query.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_controls, paw.api.clip_find, paw.api.clip_list, paw.api.device_get, paw.api.lane_list, paw.api.lane_points, paw.api.note_find, paw.api.part_get, paw.api.part_list, require("paw.api") | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.log | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.clip, paw.address.device, paw.address.lane, paw.address.mark, paw.address.note, paw.address.part, paw.address.project, paw.address.region, require("paw.address") | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/attr.tl](../../../../../../runtime/lua/paw/attr.tl) | Invokes supplied callback: paw.attr.describe | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | Invokes supplied callbacks: paw.ex, paw.ex.fields | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callback: paw.frontend.choose | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callbacks: paw.lanes, paw.lanes.name | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks, paw.marks.label, paw.marks.list | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.MusicModule, paw.music.name, require("paw.music") | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/qf.tl](../../../../../../runtime/lua/paw/qf.tl) | Invokes supplied callbacks: paw.qf.go, paw.qf.set | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/regex.tl](../../../../../../runtime/lua/paw/regex.tl) | Invokes supplied callback: paw.regex.try | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions, paw.regions.label, paw.regions.list | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.parts | teal |
| [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.sorted_ids, require("paw.util") | teal |
