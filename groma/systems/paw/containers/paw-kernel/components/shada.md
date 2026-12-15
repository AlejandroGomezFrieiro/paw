---
type: C4 Component
title: Shada
status: stable
groma:
  id: shada
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/shada.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callback: paw.api.json_encode | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.cursor_closed, paw.api.cursor_get, require("paw.api") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.env | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/cmdline.tl](../../../../../../runtime/lua/paw/cmdline.tl) | Invokes supplied callbacks: paw.cmdline.history, require("paw.cmdline") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.Place, paw.cursor.set_beat, paw.cursor.set_part, require("paw.cursor") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.exit, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | Invokes supplied callbacks: paw.fs.read_json, paw.fs.write_json, require("paw.fs") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | Invokes supplied callback: require("paw.loading") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callback: paw.seats.within | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, require("paw.timegrid") | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focus, paw.ui.focused, paw.ui.views | teal |
| [runtime/lua/paw/shada.tl](../../../../../../runtime/lua/paw/shada.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.Data, require("paw.util") | teal |
