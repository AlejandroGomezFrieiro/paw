---
type: C4 Component
title: Store
status: stable
groma:
  id: store
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/store.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.section_get, paw.api.section_list, paw.api.section_set, require("paw.api") | teal |
| [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.env, paw.api.read_dir | teal |
| [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, require("paw.options") | teal |
| [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.write_file, require("paw.util") | teal |
