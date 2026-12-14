---
type: C4 Component
title: Fs
status: stable
groma:
  id: fs
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/fs.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callbacks: paw.api.json_decode, paw.api.json_encode | teal |
| [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.Data, paw.util.dirname, paw.util.write_file, require("paw.util") | teal |
