---
type: C4 Component
title: Events
status: stable
groma:
  id: events
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/events.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.events_listen, paw.api.events_listen_name, paw.api.project_get | teal |
| [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.log | teal |
| [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callback: paw.limit.named | teal |
| [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.try | teal |
| [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
