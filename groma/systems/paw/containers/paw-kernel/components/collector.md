---
type: C4 Component
title: Collector
status: stable
groma:
  id: collector
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/collector.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/collector.tl](../../../../../../runtime/lua/paw/collector.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.free_pages, paw.api.lua_heap, paw.api.lua_heap_cap, paw.api.turn_heap, require("paw.api") | teal |
| [runtime/lua/paw/collector.tl](../../../../../../runtime/lua/paw/collector.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/collector.tl](../../../../../../runtime/lua/paw/collector.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/collector.tl](../../../../../../runtime/lua/paw/collector.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/collector.tl](../../../../../../runtime/lua/paw/collector.tl) | [runtime/lua/paw/slices.tl](../../../../../../runtime/lua/paw/slices.tl) | Invokes supplied callbacks: paw.slices.job, paw.slices.run, paw.slices.stop, require("paw.slices") | teal |
