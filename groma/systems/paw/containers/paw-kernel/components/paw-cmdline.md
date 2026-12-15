---
type: C4 Component
title: Cmdline
status: stable
groma:
  id: paw-cmdline
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/cmdline.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/cmdline.tl](../../../../../../runtime/lua/paw/cmdline.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/cmdline.tl](../../../../../../runtime/lua/paw/cmdline.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.state_set | teal |
| [runtime/lua/paw/cmdline.tl](../../../../../../runtime/lua/paw/cmdline.tl) | [runtime/lua/paw/cmdline/history.tl](../../../../../../runtime/lua/paw/cmdline/history.tl) | Invokes supplied callbacks: paw.cmdline.history.History, paw.cmdline.history.remember, require("paw.cmdline.history") | teal |
