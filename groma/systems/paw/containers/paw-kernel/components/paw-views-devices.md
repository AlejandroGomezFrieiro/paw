---
type: C4 Component
title: Devices
status: stable
groma:
  id: paw-views-devices
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/devices.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.meter_watch_clear, paw.api.meter_watch_set, paw.api.meter_watches | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.part_get, paw.api.part_list, paw.api.project_get, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.now | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | Invokes supplied callbacks: paw.chain.get, paw.chain.kinds, paw.chain.meters | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part_id | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.g, require("paw.draw") | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, paw.events.kernel.transport_play, paw.events.kernel.transport_stop, require("paw.events.kernel") | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.inserting, paw.keymap.mode, paw.keymap.pending | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.bound, paw.layout.find, paw.layout.reveal, paw.layout.windows, paw.layout.within | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/params.lua](../../../../../../runtime/lua/paw/params.lua) | Invokes supplied callback: paw.params | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | Invokes supplied callback: paw.routes.sidechain_text | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callbacks: paw.seats.current, paw.seats.keep, paw.seats.list, paw.seats.within | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.get, paw.selection.ids, paw.selection.span, require("paw.selection") | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | Invokes supplied callbacks: paw.templates.instances, require("paw.templates") | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callbacks: paw.timers.cancel, paw.timers.every | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.drawing_win, paw.ui.float, paw.ui.focused, paw.ui.hide, paw.ui.layout, paw.ui.titlebar, paw.ui.view, paw.ui.views | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
| [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | [runtime/lua/paw/views/devices_layout.tl](../../../../../../runtime/lua/paw/views/devices_layout.tl) | Invokes supplied callbacks: paw.views.devices_layout.FLOW, paw.views.devices_layout.flow, paw.views.devices_layout.outline, require("paw.views.devices_layout") | teal |
