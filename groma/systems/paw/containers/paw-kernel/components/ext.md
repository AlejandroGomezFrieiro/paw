---
type: C4 Component
title: Ext
status: stable
groma:
  id: ext
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/ext.lua
---

## Relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/ara/init.lua](../../../../../../extensions/ara/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/articulations/init.lua](../../../../../../extensions/articulations/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/continue/init.lua](../../../../../../extensions/continue/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/doctor/init.lua](../../../../../../extensions/doctor/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/drums/init.lua](../../../../../../extensions/drums/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/interop/init.tl](../../../../../../extensions/interop/init.tl) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/launcher/init.lua](../../../../../../extensions/launcher/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/luafx/manifest.lua](../../../../../../extensions/luafx/manifest.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/midilsp/init.lua](../../../../../../extensions/midilsp/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/mixdiag/init.lua](../../../../../../extensions/mixdiag/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/musicops/init.lua](../../../../../../extensions/musicops/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/notation/init.lua](../../../../../../extensions/notation/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/pattern/init.lua](../../../../../../extensions/pattern/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/plugstate/init.tl](../../../../../../extensions/plugstate/init.tl) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/projdiff/init.lua](../../../../../../extensions/projdiff/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/sampler/init.lua](../../../../../../extensions/sampler/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/sections/init.lua](../../../../../../extensions/sections/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/snippets/manifest.lua](../../../../../../extensions/snippets/manifest.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/templates/init.lua](../../../../../../extensions/templates/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/tutor/init.lua](../../../../../../extensions/tutor/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/undotree/init.lua](../../../../../../extensions/undotree/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/utau/init.lua](../../../../../../extensions/utau/init.lua) | Loads the extension at startup | Lua: manifest and init |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [extensions/vinput/init.lua](../../../../../../extensions/vinput/init.lua) | Loads the extension at startup | Lua: manifest and init |

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callback: paw.api.chain_kinds_unload | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.part_get, paw.api.part_list, paw.api.version, paw.api.view_unload | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.build, paw.api.env, paw.api.read_dir, paw.api.startup_enter, paw.api.startup_leave | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.emit | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/lang.tl](../../../../../../runtime/lua/paw/lang.tl) | Invokes supplied callbacks: paw.lang.find, paw.lang.loadfile, paw.lang.of, paw.lang.searchpath | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callback: paw.limit.untrusted | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/luadev.tl](../../../../../../runtime/lua/paw/luadev.tl) | Invokes supplied callbacks: paw.luadev, paw.luadev.add_dir, paw.luadev.dirs, paw.luadev.kinds_in | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/plugins.tl](../../../../../../runtime/lua/paw/plugins.tl) | Invokes supplied callback: paw.plugins.dirs | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.all, require("paw.registry") | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/snippet.tl](../../../../../../runtime/lua/paw/snippet.tl) | Invokes supplied callback: paw.snippet.load_dir | teal |
| [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | Invokes supplied callback: paw.store.add_folder | teal |
