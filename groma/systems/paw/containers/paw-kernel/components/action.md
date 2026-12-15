---
type: C4 Component
title: Action
status: stable
groma:
  id: action
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/action.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/action.tl](../../../../../../runtime/lua/paw/action.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.action_run, require("paw.api") | teal |
| [runtime/lua/paw/action.tl](../../../../../../runtime/lua/paw/action.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.exec | teal |
| [runtime/lua/paw/action.tl](../../../../../../runtime/lua/paw/action.tl) | [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | Invokes supplied callbacks: paw.keymap.native.shape, require("paw.keymap.native") | teal |
