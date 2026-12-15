---
type: C4 Component
title: Util
status: stable
groma:
  id: util
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/util.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.amount, require("paw.api") | teal |
| [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.fs_tmpname | teal |
| [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_write | teal |
| [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw, paw.draw.g | teal |
