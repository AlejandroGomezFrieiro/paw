---
type: C4 Component
title: Transport
status: stable
groma:
  id: transport
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/defaults/transport.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callback: paw.api.engine_follow | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_list, paw.api.cursor_follow, paw.api.part_get, paw.api.transport_get, paw.api.transport_set, paw.api.undo_current, paw.api.undo_join, paw.api.undo_limits | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/changes.tl](../../../../../../runtime/lua/paw/changes.tl) | Invokes supplied callbacks: paw.changes.count, paw.changes.payload, require("paw.changes") | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.part_id | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/defaults/common.lua](../../../../../../runtime/lua/paw/defaults/common.lua) | Invokes supplied callback: require("paw.defaults.common") | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callback: paw.edit.arrange | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.mode, paw.keymap.set_mode | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.time, paw.objects.transport | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | Invokes supplied callback: paw.ruler.loop_text | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callback: paw.seats.current | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callback: paw.selection.extent | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, require("paw.songmaster") | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes.count, paw.takes.record_over | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callback: paw.tempo.commands | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | Invokes supplied callback: paw.tempolane.commands | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/types/consts.tl](../../../../../../runtime/lua/paw/types/consts.tl) | Invokes supplied callbacks: paw.types.consts.NO_ITEM, require("paw.types.consts") | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.views | teal |
| [runtime/lua/paw/defaults/transport.lua](../../../../../../runtime/lua/paw/defaults/transport.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.clamp | teal |
