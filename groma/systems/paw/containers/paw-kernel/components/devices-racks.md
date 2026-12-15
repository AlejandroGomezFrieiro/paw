---
type: C4 Component
title: Devices racks
status: stable
groma:
  id: devices-racks
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/devices_racks.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callback: paw.api.rack_reset | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.device_types, paw.api.part_get, paw.api.part_list, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.device, require("paw.address") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.alias, require("paw.commands") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/diagnostic.tl](../../../../../../runtime/lua/paw/diagnostic.tl) | Invokes supplied callbacks: paw.diagnostic.set, require("paw.diagnostic") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.device_added, paw.events.kernel.device_changed, paw.events.kernel.device_removed, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.group, paw.keymap.set | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.part | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callbacks: paw.pick.match, paw.pick.open | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/rack_keys.tl](../../../../../../runtime/lua/paw/rack_keys.tl) | Invokes supplied callbacks: paw.rack_keys.META, paw.rack_keys.count, paw.rack_keys.fill, paw.rack_keys.part_named, paw.rack_keys.wanted, require("paw.rack_keys") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callback: paw.seats.fields | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | Invokes supplied callback: require("paw.store") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | Invokes supplied callbacks: paw.template_kinds.rack_body, paw.template_kinds.refill, require("paw.template_kinds") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | Invokes supplied callbacks: paw.templates.definition, paw.templates.find, paw.templates.here, paw.templates.insert, paw.templates.instances, paw.templates.kinds, paw.templates.link, paw.templates.list, paw.templates.pull, paw.templates.read, paw.templates.save, paw.templates.share, paw.templates.unlink, require("paw.templates") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.close, paw.ui.input, paw.ui.open, paw.ui.view, require("paw.ui") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, paw.util.tilde, require("paw.util") | teal |
| [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | Invokes supplied callbacks: paw.views.devices.view, require("paw.views.devices") | teal |
