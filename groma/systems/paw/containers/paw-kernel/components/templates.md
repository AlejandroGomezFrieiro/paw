---
type: C4 Component
title: Templates
status: stable
groma:
  id: templates
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/templates.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callbacks: paw.api.json_decode, paw.api.json_encode | teal |
| [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.log | teal |
| [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_trash | teal |
| [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.index, paw.cursor.lane_id, paw.cursor.part_id, require("paw.cursor") | teal |
| [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callbacks: paw.kinds.define, paw.kinds.family, paw.kinds.mirror, paw.kinds.put, paw.kinds.registry, require("paw.kinds") | teal |
| [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | Invokes supplied callbacks: paw.store.find, paw.store.kinds, paw.store.list, paw.store.read, paw.store.remove, paw.store.write, require("paw.store") | teal |
