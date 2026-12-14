---
type: C4 Component
title: Address
status: stable
groma:
  id: address
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/address.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.clip_controls, paw.api.clip_get, paw.api.clip_list, paw.api.clip_remove, paw.api.device_add, paw.api.device_get, paw.api.device_remove, paw.api.device_set_param, paw.api.lane_get, paw.api.part_get, paw.api.part_list, paw.api.part_remove, paw.api.part_set, paw.api.project_get, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.now | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.tempo_points | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, paw.events.pattern, require("paw.events") | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changed, paw.events.kernel.changes, paw.events.kernel.project_loaded, paw.events.kernel.render_done, require("paw.events.kernel") | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks, paw.marks.get | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.clip | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions, paw.regions.find | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | Invokes supplied callbacks: paw.render, paw.render.before, paw.render.finished, require("paw.render") | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callbacks: paw.timers.cancel, paw.timers.defer | teal |
| [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.merge, require("paw.util") | teal |
