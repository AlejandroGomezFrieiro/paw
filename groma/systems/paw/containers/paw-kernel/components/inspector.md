---
type: C4 Component
title: Inspector
status: stable
groma:
  id: inspector
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/inspector.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callback: paw.api.chain_get | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.device_set_param, paw.api.lane_list, paw.api.lane_value_at, paw.api.part_get, paw.api.project_get, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | Invokes supplied callbacks: paw.chain.find, paw.chain.get, paw.chain.link, paw.chain.set | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callback: require("paw.events.kernel") | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callbacks: paw.frontend.format_value, paw.frontend.revision, paw.frontend.routing | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/fx.lua](../../../../../../runtime/lua/paw/fx.lua) | Invokes supplied callback: paw.fx | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.alive, paw.layout.find, paw.layout.within | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/learn.lua](../../../../../../runtime/lua/paw/learn.lua) | Invokes supplied callbacks: paw.learn.bound_params, paw.learn.learning | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.device, paw.objects.part | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/params.lua](../../../../../../runtime/lua/paw/params.lua) | Invokes supplied callbacks: paw.params, paw.params.step | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | Invokes supplied callback: paw.routes | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callback: paw.seats.current | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui, paw.ui.close, paw.ui.float, paw.ui.layout, paw.ui.open, paw.ui.paint, paw.ui.size, paw.ui.titlebar, paw.ui.view | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
| [runtime/lua/paw/views/inspector.tl](../../../../../../runtime/lua/paw/views/inspector.tl) | [runtime/lua/paw/views/devices.tl](../../../../../../runtime/lua/paw/views/devices.tl) | Invokes supplied callbacks: paw.views.devices.view, require("paw.views.devices") | teal |
