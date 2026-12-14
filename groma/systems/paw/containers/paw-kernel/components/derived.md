---
type: C4 Component
title: Derived
status: stable
groma:
  id: derived
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/derived.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.part_get, paw.api.part_list, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.ui_redraw, paw.api.view_ranges, paw.api.view_ranges_set | teal |
| [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.clock, paw.api.now, paw.api.real_ms | teal |
| [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.hear, paw.events.on, paw.events.unhear, require("paw.events") | teal |
| [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.clip_added, paw.events.kernel.clip_changed, paw.events.kernel.clip_removed, paw.events.kernel.device_added, paw.events.kernel.device_changed, paw.events.kernel.device_removed, paw.events.kernel.part_added, paw.events.kernel.part_changed, paw.events.kernel.part_moved, paw.events.kernel.part_removed, paw.events.kernel.project_changed, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, require("paw.options") | teal |
| [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | [runtime/lua/paw/slices.tl](../../../../../../runtime/lua/paw/slices.tl) | Invokes supplied callbacks: paw.slices.job, paw.slices.run, paw.slices.stop, require("paw.slices") | teal |
