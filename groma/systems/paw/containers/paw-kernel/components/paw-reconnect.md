---
type: C4 Component
title: Reconnect
status: stable
groma:
  id: paw-reconnect
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/reconnect.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/reconnect.tl](../../../../../../runtime/lua/paw/reconnect.tl) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callbacks: paw.api.audio_reconnect, paw.api.audio_watch, paw.api.engine_get | teal |
| [runtime/lua/paw/reconnect.tl](../../../../../../runtime/lua/paw/reconnect.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/reconnect.tl](../../../../../../runtime/lua/paw/reconnect.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/reconnect.tl](../../../../../../runtime/lua/paw/reconnect.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/reconnect.tl](../../../../../../runtime/lua/paw/reconnect.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.audio_lost, paw.events.kernel.audio_restored, paw.events.kernel.midi_lost, paw.events.kernel.midi_returned, require("paw.events.kernel") | teal |
| [runtime/lua/paw/reconnect.tl](../../../../../../runtime/lua/paw/reconnect.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/reconnect.tl](../../../../../../runtime/lua/paw/reconnect.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, paw.options.opt, require("paw.options") | teal |
