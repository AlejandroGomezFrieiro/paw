---
type: C4 Component
title: Learn
status: stable
groma:
  id: paw-learn
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/learn.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.device_set_param, paw.api.part_get, paw.api.part_list, paw.api.project_get, paw.api.undo_checkpoint, require("paw.api") | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.complete, paw.commands.define, paw.commands.exec, paw.commands.main, paw.commands.parse, paw.commands.range, paw.commands.run, paw.commands.specs, paw.commands.unknown, require("paw.commands") | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part_id | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, paw.events.startup, require("paw.events") | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.midi_in, paw.events.kernel.param_touched, paw.events.kernel.part_added, paw.events.kernel.part_changed, paw.events.kernel.project_changed, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, require("paw.options") | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/params.lua](../../../../../../runtime/lua/paw/params.lua) | Invokes supplied callbacks: paw.params.fraction, paw.params.from_fraction | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, require("paw.songmaster") | teal |
| [runtime/lua/paw/learn.tl](../../../../../../runtime/lua/paw/learn.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.views | teal |
