---
type: C4 Component
title: Parts
status: stable
groma:
  id: defaults-parts
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/defaults/parts.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.node_set, paw.api.part_get, paw.api.part_list, paw.api.undo_label | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | Invokes supplied callbacks: paw.audio.choices, paw.audio.choose, paw.audio.label, paw.audio.owner, paw.audio.pick | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.index, paw.cursor.on_master, paw.cursor.part, paw.cursor.part_id, paw.cursor.set_part, paw.cursor.source, paw.cursor.take | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/defaults/common.lua](../../../../../../runtime/lua/paw/defaults/common.lua) | Invokes supplied callbacks: paw.defaults.common.change_parts, require("paw.defaults.common") | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | Invokes supplied callbacks: paw.folds.all, paw.folds.at, paw.folds.clear, paw.folds.close, paw.folds.delete, paw.folds.describe, paw.folds.level, paw.folds.name, paw.folds.open, paw.folds.toggle | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callbacks: paw.frontend.act, paw.frontend.routing | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/fx.lua](../../../../../../runtime/lua/paw/fx.lua) | Invokes supplied callback: paw.fx.preferred | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.add, paw.groups.bus, paw.groups.dissolve, paw.groups.home, paw.groups.is_folder, paw.groups.is_group, paw.groups.link, paw.groups.linked, paw.groups.make, paw.groups.members, paw.groups.of, paw.groups.remove, paw.groups.rows, paw.groups.switch | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.hint_key, paw.keymap.mode, paw.keymap.set_mode | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/lane_arm.tl](../../../../../../runtime/lua/paw/lane_arm.tl) | Invokes supplied callbacks: paw.lane_arm, paw.lane_arm.arm_part, paw.lane_arm.choices, paw.lane_arm.label, paw.lane_arm.records, paw.lane_arm.set_input, paw.lane_arm.strip | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callbacks: paw.lanes.clip_lanes, paw.lanes.is_open, paw.lanes.open | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callback: paw.nest.toggle | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.add_part, paw.objects.master, paw.objects.midi, paw.objects.parts | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/part_kinds.lua](../../../../../../runtime/lua/paw/part_kinds.lua) | Invokes supplied callbacks: paw.part_kinds.add, paw.part_kinds.clear, paw.part_kinds.kinds, paw.part_kinds.known_words, paw.part_kinds.list, paw.part_kinds.of, paw.part_kinds.set | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | Invokes supplied callback: paw.routes.peers | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callback: paw.scope.parts | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callback: paw.selection.extent | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callback: paw.takes.fold_at_cursor | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | Invokes supplied callback: require("paw.theme") | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.input | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.clamp | teal |
| [runtime/lua/paw/defaults/parts.lua](../../../../../../runtime/lua/paw/defaults/parts.lua) | [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | Invokes supplied callbacks: paw.vca.assign, paw.vca.dissolve, paw.vca.is_vca, paw.vca.list, paw.vca.make, paw.vca.unassign | teal |
