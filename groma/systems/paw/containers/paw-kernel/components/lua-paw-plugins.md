---
type: C4 Component
title: Plugins
status: stable
groma:
  id: lua-paw-plugins
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/plugins.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/plugins.tl](../../../../../../runtime/lua/paw/plugins.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.device_note_names, paw.api.device_restart, paw.api.part_get, paw.api.part_list, paw.api.plugins_add_dir, paw.api.plugins_attach, paw.api.plugins_remove_dir, require("paw.api") | teal |
| [runtime/lua/paw/plugins.tl](../../../../../../runtime/lua/paw/plugins.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.log, paw.api.now | teal |
| [runtime/lua/paw/plugins.tl](../../../../../../runtime/lua/paw/plugins.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.owner | teal |
| [runtime/lua/paw/plugins.tl](../../../../../../runtime/lua/paw/plugins.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/plugins.tl](../../../../../../runtime/lua/paw/plugins.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.device_changed, paw.events.kernel.device_removed, require("paw.events.kernel") | teal |
| [runtime/lua/paw/plugins.tl](../../../../../../runtime/lua/paw/plugins.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
