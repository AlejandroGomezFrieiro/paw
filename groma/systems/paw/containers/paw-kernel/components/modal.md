---
type: C4 Component
title: Modal
status: stable
groma:
  id: modal
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/defaults/modal.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.lane_list, paw.api.part_get | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.quit | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.tempo_bbt | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/bounce.tl](../../../../../../runtime/lua/paw/bounce.tl) | Invokes supplied callback: paw.bounce.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | Invokes supplied callback: paw.clip_kinds.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command.alias | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.get, paw.commands.run | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.clip, paw.cursor.take | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/defaults/common.lua](../../../../../../runtime/lua/paw/defaults/common.lua) | Invokes supplied callback: require("paw.defaults.common") | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callback: paw.edit.pieces_span | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/freeze_block.tl](../../../../../../runtime/lua/paw/freeze_block.tl) | Invokes supplied callback: paw.freeze_block.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | Invokes supplied callback: paw.freeze.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/fx.lua](../../../../../../runtime/lua/paw/fx.lua) | Invokes supplied callback: paw.fx.preferred | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | Invokes supplied callbacks: paw.head_kind.describe, require("paw.head_kind") | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | Invokes supplied callback: paw.heads.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.changes, paw.keymap.hint_key, paw.keymap.push_jump, paw.keymap.registers, paw.keymap.search, paw.keymap.set, paw.keymap.visual_start | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.clip_lanes | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callback: paw.limit.reserve | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/meta.tl](../../../../../../runtime/lua/paw/meta.tl) | Invokes supplied callback: paw.meta.owner | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callback: paw.modifiers.text | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | Invokes supplied callback: paw.motion.offset | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callback: paw.nest.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/onset_markers.tl](../../../../../../runtime/lua/paw/onset_markers.tl) | Invokes supplied callback: require("paw.onset_markers") | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/part_kinds.lua](../../../../../../runtime/lua/paw/part_kinds.lua) | Invokes supplied callback: paw.part_kinds.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/partcolumn.tl](../../../../../../runtime/lua/paw/partcolumn.tl) | Invokes supplied callback: paw.partcolumn.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callback: paw.scope.format | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | Invokes supplied callback: paw.statusline.offset_text | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callback: paw.takes.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | Invokes supplied callback: paw.templates.describe | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.hover, paw.ui.hover_enter, paw.ui.hovered, paw.ui.input, paw.ui.page, paw.ui.views | teal |
| [runtime/lua/paw/defaults/modal.lua](../../../../../../runtime/lua/paw/defaults/modal.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.amount, paw.util.basename | teal |
