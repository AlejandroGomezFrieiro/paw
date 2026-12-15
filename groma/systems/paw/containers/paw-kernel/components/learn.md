---
type: C4 Component
title: Learn
status: stable
groma:
  id: learn
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/learn.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.device_set_param, paw.api.part_get, paw.api.part_list, paw.api.part_set, paw.api.project_get, paw.api.project_set | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part_id | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/params.lua](../../../../../../runtime/lua/paw/params.lua) | Invokes supplied callbacks: paw.params.fraction, paw.params.from_fraction | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callback: require("paw.registry") | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, require("paw.songmaster") | teal |
| [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.views | teal |
