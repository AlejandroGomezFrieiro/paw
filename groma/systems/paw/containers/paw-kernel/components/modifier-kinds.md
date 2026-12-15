---
type: C4 Component
title: Modifier kinds
status: stable
groma:
  id: modifier-kinds
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/modifier_kinds.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/modifier_kinds.tl](../../../../../../runtime/lua/paw/modifier_kinds.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/modifier_kinds.tl](../../../../../../runtime/lua/paw/modifier_kinds.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.real_ms | teal |
| [runtime/lua/paw/modifier_kinds.tl](../../../../../../runtime/lua/paw/modifier_kinds.tl) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callbacks: paw.kinds.family, paw.kinds.mirror, paw.kinds.put, paw.kinds.registry, require("paw.kinds") | teal |
| [runtime/lua/paw/modifier_kinds.tl](../../../../../../runtime/lua/paw/modifier_kinds.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callbacks: paw.limit.within, require("paw.limit") | teal |
| [runtime/lua/paw/modifier_kinds.tl](../../../../../../runtime/lua/paw/modifier_kinds.tl) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callback: require("paw.modifiers") | teal |
| [runtime/lua/paw/modifier_kinds.tl](../../../../../../runtime/lua/paw/modifier_kinds.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, require("paw.options") | teal |
| [runtime/lua/paw/modifier_kinds.tl](../../../../../../runtime/lua/paw/modifier_kinds.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
