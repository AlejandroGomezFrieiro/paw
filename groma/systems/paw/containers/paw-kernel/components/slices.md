---
type: C4 Component
title: Slices
status: stable
groma:
  id: slices
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/slices.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/slices.tl](../../../../../../runtime/lua/paw/slices.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/slices.tl](../../../../../../runtime/lua/paw/slices.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.clock, paw.api.real_ms, paw.api.timer_start | teal |
| [runtime/lua/paw/slices.tl](../../../../../../runtime/lua/paw/slices.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callback: require("paw.limit") | teal |
| [runtime/lua/paw/slices.tl](../../../../../../runtime/lua/paw/slices.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.try | teal |
| [runtime/lua/paw/slices.tl](../../../../../../runtime/lua/paw/slices.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callbacks: paw.timers.cancel, paw.timers.defer | teal |
