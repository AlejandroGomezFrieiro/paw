---
type: C4 Component
title: Lazy
status: stable
groma:
  id: lazy
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/lazy.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.timer_start | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.exec, paw.commands.line_handlers, paw.commands.run, paw.commands.specs | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit_since, paw.events.next_handle, paw.events.off, paw.events.on, paw.events.pattern, require("paw.events") | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | Invokes supplied callback: paw.ex.range | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | Invokes supplied callbacks: paw.ext, paw.ext.load, paw.ext.loaded, paw.ext.manifest, paw.ext.missing_needs, paw.ext.name_of | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.del, paw.keymap.normal, paw.keymap.set | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callback: require("paw.registry") | teal |
| [runtime/lua/paw/lazy.tl](../../../../../../runtime/lua/paw/lazy.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.views | teal |
