---
type: C4 Component
title: Devices key list
status: stable
groma:
  id: devices-key-list
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/devices_key_list.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/devices_key_list.tl](../../../../../../runtime/lua/paw/views/devices_key_list.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/views/devices_key_list.tl](../../../../../../runtime/lua/paw/views/devices_key_list.tl) | [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | Invokes supplied callback: paw.chain.keys | teal |
| [runtime/lua/paw/views/devices_key_list.tl](../../../../../../runtime/lua/paw/views/devices_key_list.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/devices_key_list.tl](../../../../../../runtime/lua/paw/views/devices_key_list.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/devices_key_list.tl](../../../../../../runtime/lua/paw/views/devices_key_list.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.page | teal |
| [runtime/lua/paw/views/devices_key_list.tl](../../../../../../runtime/lua/paw/views/devices_key_list.tl) | [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | Invokes supplied callbacks: paw.views.devices.view, require("paw.views.devices") | teal |
