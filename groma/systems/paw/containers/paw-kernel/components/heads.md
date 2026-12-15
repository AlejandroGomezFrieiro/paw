---
type: C4 Component
title: Heads
status: stable
groma:
  id: heads
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/heads.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.arrange_head_keep, paw.api.arrange_heads, paw.api.keymap_head_scopes, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | Invokes supplied callback: paw.audio.level | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part_id | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.colour_of, paw.draw.g, paw.draw.hue, paw.draw.part_colour, paw.draw.part_hue, paw.draw.part_peak | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changed, paw.events.kernel.device_changed, paw.events.kernel.device_ready, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | Invokes supplied callbacks: paw.folds.generation, paw.folds.row, require("paw.folds") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.del, paw.keymap.each, paw.keymap.groups, paw.keymap.human, paw.keymap.parse, paw.keymap.set | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | Invokes supplied callback: require("paw.keymap.native") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | Invokes supplied callbacks: paw.lane_derive.wire, require("paw.lane_derive") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callbacks: paw.limit.within, require("paw.limit") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callback: paw.nest.returns | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt, paw.options.watch, require("paw.options") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/part_kinds.lua](../../../../../../runtime/lua/paw/part_kinds.lua) | Invokes supplied callbacks: paw.part_kinds.of, paw.part_kinds.spec | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | Invokes supplied callbacks: paw.producers.get, require("paw.producers") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/reads.tl](../../../../../../runtime/lua/paw/reads.tl) | Invokes supplied callbacks: paw.reads.reads, paw.reads.watching, require("paw.reads") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callback: paw.scope.nest | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.can_picture, paw.ui.focused, paw.ui.paint, paw.ui.painting, paw.ui.scene_drawing | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.fit | teal |
| [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.cursor, paw.view_state.row_map, paw.view_state.row_serial, require("paw.view_state") | teal |
