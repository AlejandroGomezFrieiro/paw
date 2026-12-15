---
type: C4 Component
title: Limit
status: stable
groma:
  id: limit
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/limit.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.limit_async, paw.api.lua_heap_cycles, paw.api.lua_heap_is_full, paw.api.lua_heap_refused, paw.api.lua_heap_stop, require("paw.api") | teal |
| [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.cpu_ms, paw.api.limit_deadline, paw.api.limit_hook, paw.api.limit_runner, paw.api.limit_stall, paw.api.limit_stalled, paw.api.limit_watch, paw.api.real_ms | teal |
| [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callbacks: paw.messages.REFUSED, paw.messages.STOPPED, paw.messages.notify, paw.messages.try, require("paw.messages") | teal |
| [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, paw.options.opt, require("paw.options") | teal |
