---
type: C4 Component
title: Roll context
status: stable
groma:
  id: roll-context
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/roll_context.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/roll_context.tl](../../../../../../runtime/lua/paw/roll_context.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.roll_context, require("paw.api") | teal |
| [runtime/lua/paw/roll_context.tl](../../../../../../runtime/lua/paw/roll_context.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/roll_context.tl](../../../../../../runtime/lua/paw/roll_context.tl) | [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | Invokes supplied callbacks: paw.theme.hues, paw.theme.palette, require("paw.theme") | teal |
