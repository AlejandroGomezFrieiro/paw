---
type: C4 Component
title: Producers
status: stable
groma:
  id: paw-producers
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/producers.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.bake_render, paw.api.bake_render_cancel, require("paw.api") | teal |
| [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.bake_rendered, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callbacks: paw.kinds.define, paw.kinds.family, paw.kinds.mirror, paw.kinds.put, paw.kinds.registry, require("paw.kinds") | teal |
| [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
