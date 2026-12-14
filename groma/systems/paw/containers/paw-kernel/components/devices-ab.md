---
type: C4 Component
title: Devices ab
status: stable
groma:
  id: devices-ab
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/devices_ab.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callback: paw.api.meter_watch_set | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_find, paw.api.device_get, paw.api.device_set, paw.api.device_set_param, paw.api.part_get, paw.api.part_list, paw.api.part_set, require("paw.api") | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | Invokes supplied callback: paw.chain.meters | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.part_added, paw.events.kernel.part_changed, paw.events.kernel.part_removed, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.copy, require("paw.util") | teal |
| [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | Invokes supplied callbacks: paw.views.devices.view, require("paw.views.devices") | teal |
