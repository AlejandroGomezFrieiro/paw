---
type: C4 Component
title: Bakes
status: stable
groma:
  id: paw-bakes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/bakes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/bakes.tl](../../../../../../runtime/lua/paw/bakes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.bake_key, paw.api.bakes_list, paw.api.bakes_retry, paw.api.bakes_run, require("paw.api") | teal |
| [runtime/lua/paw/bakes.tl](../../../../../../runtime/lua/paw/bakes.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.Context, paw.command.Result, paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/bakes.tl](../../../../../../runtime/lua/paw/bakes.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/bakes.tl](../../../../../../runtime/lua/paw/bakes.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.page | teal |
