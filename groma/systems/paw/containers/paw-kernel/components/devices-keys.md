---
type: C4 Component
title: Devices keys
status: stable
groma:
  id: devices-keys
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/devices_keys.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.chain_branch_add, paw.api.chain_get, paw.api.chain_link, paw.api.chain_macro_add, paw.api.chain_move, paw.api.chain_remove, paw.api.chain_set, paw.api.chain_split_add | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_add, paw.api.device_get, paw.api.device_load, paw.api.device_move, paw.api.device_remove, paw.api.device_set, paw.api.device_set_param, paw.api.lane_add, paw.api.lane_list, paw.api.lane_points, paw.api.part_get, paw.api.transport_get, paw.api.undo_group_close, paw.api.undo_group_join, paw.api.undo_group_open, require("paw.api") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | Invokes supplied callbacks: paw.chain.add_branch, paw.chain.add_macro, paw.chain.add_modulator, paw.chain.bake, paw.chain.find, paw.chain.link, paw.chain.meters, paw.chain.move, paw.chain.remove, paw.chain.set, paw.chain.sources, paw.chain.unwrap, paw.chain.wrap | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/insert.tl](../../../../../../runtime/lua/paw/insert.tl) | Invokes supplied callbacks: paw.insert.add, paw.insert.view_kinds | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.del, paw.keymap.getreg, paw.keymap.insert_once, paw.keymap.mode, paw.keymap.mode_changed, paw.keymap.motion_for, paw.keymap.operator, paw.keymap.set, paw.keymap.set_mode, paw.keymap.setreg, paw.keymap.textobject | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callback: paw.music.pitch | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.device, paw.objects.restore_device | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callbacks: paw.pick, paw.pick.sources | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.get, paw.selection.ids, paw.selection.kind, paw.selection.last, paw.selection.span, require("paw.selection") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focus, paw.ui.input, paw.ui.message, paw.ui.views | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/views/devices_ab.tl](../../../../../../runtime/lua/paw/views/devices_ab.tl) | Invokes supplied callbacks: paw.views.devices_ab.SILENCE, paw.views.devices_ab.chips, paw.views.devices_ab.gain_to_match, require("paw.views.devices_ab") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/views/devices_key_list.tl](../../../../../../runtime/lua/paw/views/devices_key_list.tl) | Invokes supplied callback: require("paw.views.devices_key_list") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/views/devices_layout.tl](../../../../../../runtime/lua/paw/views/devices_layout.tl) | Invokes supplied callbacks: paw.views.devices_layout.FLOW, require("paw.views.devices_layout") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/views/devices_racks.tl](../../../../../../runtime/lua/paw/views/devices_racks.tl) | Invokes supplied callbacks: paw.views.devices_racks.choose, paw.views.devices_racks.extras, paw.views.devices_racks.format, paw.views.devices_racks.is_extra, paw.views.devices_racks.preview, paw.views.devices_racks.rank, require("paw.views.devices_racks") | teal |
| [runtime/lua/paw/views/devices_keys.tl](../../../../../../runtime/lua/paw/views/devices_keys.tl) | [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | Invokes supplied callbacks: paw.views.devices.view, require("paw.views.devices") | teal |
