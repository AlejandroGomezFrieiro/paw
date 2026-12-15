---
type: C4 Component
title: Luadev
status: stable
groma:
  id: paw-luadev
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/luadev.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.env | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [crates/paw-core/src/luadev_api.rs](../../../../../../crates/paw-core/src/luadev_api.rs) | Invokes supplied callbacks: paw.api.lua_devices, paw.api.lua_devices_add, paw.api.lua_devices_remove, paw.api.lua_devices_rescan | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.master, paw.objects.parts | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, require("paw.options") | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callbacks: paw.timers.cancel, paw.timers.every | teal |
| [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.page, paw.ui.views | teal |
