---
type: C4 Component
title: Extmarks
status: stable
groma:
  id: extmarks
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/extmarks.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/extmarks.tl](../../../../../../runtime/lua/paw/extmarks.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/extmarks.tl](../../../../../../runtime/lua/paw/extmarks.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/extmarks.tl](../../../../../../runtime/lua/paw/extmarks.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
