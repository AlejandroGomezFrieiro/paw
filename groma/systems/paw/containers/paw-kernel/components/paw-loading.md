---
type: C4 Component
title: Loading
status: stable
groma:
  id: paw-loading
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/loading.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callbacks: paw.api.json_decode, paw.api.json_encode | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.project_load, require("paw.api") | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.env | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.device_ready, paw.events.kernel.device_stopped, require("paw.events.kernel") | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.master, paw.objects.parts | teal |
| [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.views | teal |
