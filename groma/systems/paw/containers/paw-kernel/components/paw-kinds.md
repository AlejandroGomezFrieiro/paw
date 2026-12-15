---
type: C4 Component
title: Kinds
status: stable
groma:
  id: paw-kinds
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/kinds.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | [crates/paw-core/src/api/kinds.rs](../../../../../../crates/paw-core/src/api/kinds.rs) | Invokes supplied callbacks: paw.api.kinds_list, paw.api.kinds_put | teal |
| [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, paw.registry.owner, require("paw.registry") | teal |
| [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | [runtime/lua/paw/types/consts.tl](../../../../../../runtime/lua/paw/types/consts.tl) | Invokes supplied callbacks: paw.types.consts.STREAMS, require("paw.types.consts") | teal |
