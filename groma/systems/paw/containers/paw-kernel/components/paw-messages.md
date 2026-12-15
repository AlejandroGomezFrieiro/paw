---
type: C4 Component
title: Messages
status: stable
groma:
  id: paw-messages
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/messages.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.message_push, require("paw.api") | teal |
| [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.log | teal |
| [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, paw.registry.owner, require("paw.registry") | teal |
