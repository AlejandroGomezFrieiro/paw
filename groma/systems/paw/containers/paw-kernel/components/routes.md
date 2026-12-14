---
type: C4 Component
title: Routes
status: stable
groma:
  id: routes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/routes.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.device_set, paw.api.part_get, paw.api.part_list, paw.api.part_set | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | Invokes supplied callbacks: paw.chain.key_text, paw.chain.of, paw.chain.tap, paw.chain.tap_sources, paw.chain.tap_text | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.exec | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/fx.lua](../../../../../../runtime/lua/paw/fx.lua) | Invokes supplied callback: paw.fx.target | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.add, paw.groups.make, paw.groups.of | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.add_part, paw.objects.device, paw.objects.midi, paw.objects.part | teal |
| [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
