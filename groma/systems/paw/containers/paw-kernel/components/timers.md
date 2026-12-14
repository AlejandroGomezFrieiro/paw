---
type: C4 Component
title: Timers
status: stable
groma:
  id: timers
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/timers.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.timer_start, paw.api.timer_stop, paw.api.wait | teal |
| [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callbacks: paw.limit.timed, paw.limit.unhurried, require("paw.limit") | teal |
| [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
