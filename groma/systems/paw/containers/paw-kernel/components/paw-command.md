---
type: C4 Component
title: Command
status: stable
groma:
  id: paw-command
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/command.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.ex_name_put, paw.api.ex_name_remove, require("paw.api") | teal |
| [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, paw.registry.owner, require("paw.registry") | teal |
