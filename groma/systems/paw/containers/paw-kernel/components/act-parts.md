---
type: C4 Component
title: Parts
status: stable
groma:
  id: act-parts
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/frontend/act/parts.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/frontend/act/parts.tl](../../../../../../runtime/lua/paw/frontend/act/parts.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.automation_hold, paw.api.part_get, paw.api.part_move, paw.api.part_set, require("paw.api") | teal |
| [runtime/lua/paw/frontend/act/parts.tl](../../../../../../runtime/lua/paw/frontend/act/parts.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.exec, require("paw.commands") | teal |
| [runtime/lua/paw/frontend/act/parts.tl](../../../../../../runtime/lua/paw/frontend/act/parts.tl) | [runtime/lua/paw/frontend/core.tl](../../../../../../runtime/lua/paw/frontend/core.tl) | Invokes supplied callbacks: paw.frontend.core.act, require("paw.frontend.core") | teal |
| [runtime/lua/paw/frontend/act/parts.tl](../../../../../../runtime/lua/paw/frontend/act/parts.tl) | [runtime/lua/paw/frontend/host.tl](../../../../../../runtime/lua/paw/frontend/host.tl) | Invokes supplied callbacks: paw.frontend.host.devices, paw.frontend.host.paw, require("paw.frontend.host") | teal |
| [runtime/lua/paw/frontend/act/parts.tl](../../../../../../runtime/lua/paw/frontend/act/parts.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fader_db, require("paw.util") | teal |
