---
type: C4 Component
title: Tempolane
status: stable
groma:
  id: tempolane
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/tempolane.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.nest_get, paw.api.nest_set, require("paw.api") | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.state_get, paw.api.state_set | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callbacks: paw.api.tempo_points, paw.api.tempo_set_points | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.beat | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, require("paw.events") | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callback: paw.tempo.place | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.step, require("paw.timegrid") | teal |
| [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
