---
type: C4 Component
title: Recent
status: stable
groma:
  id: paw-recent
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/recent.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callbacks: paw.api.json_decode, paw.api.json_encode | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.env | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, paw.events.kernel.project_saved, require("paw.events.kernel") | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: paw.open | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.project | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/recent.tl](../../../../../../runtime/lua/paw/recent.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callbacks: paw.pick.sources, require("paw.pick") | teal |
