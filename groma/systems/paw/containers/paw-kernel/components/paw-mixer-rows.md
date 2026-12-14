---
type: C4 Component
title: Mixer rows
status: stable
groma:
  id: paw-mixer-rows
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/mixer_rows.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_editor, paw.api.mixer_row_text, paw.api.mixer_rows, paw.api.node_get, paw.api.node_set, paw.api.part_get, paw.api.part_list, paw.api.part_set, require("paw.api") | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callback: paw.address.lane | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.define, paw.commands.exec | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.master_reachable, paw.cursor.part_id, paw.cursor.row, paw.cursor.set_part | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.db_text | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callback: paw.edit.arrange | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.off, paw.events.on | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.cursor_moved, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callback: paw.frontend.act | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.is_folder, paw.graph.part_of, paw.graph.role, require("paw.graph") | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.fold, paw.groups.folded, paw.groups.is_group, paw.groups.members, paw.groups.rows, paw.groups.sounding | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | Invokes supplied callbacks: paw.head_kind.records, require("paw.head_kind") | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.classic, paw.keymap.getreg, paw.keymap.mode, paw.keymap.operator, paw.keymap.setreg | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | Invokes supplied callback: require("paw.keymap.native") | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callback: paw.layout.current | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.device, paw.objects.part, paw.objects.restore_device | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callback: paw.seats.current | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.each, paw.selection.for_each, paw.selection.kind, require("paw.selection") | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, require("paw.songmaster") | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.ask_value, paw.ui.float, paw.ui.focused, paw.ui.grabber, paw.ui.hovered | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fader_db, paw.util.round, require("paw.util") | teal |
| [runtime/lua/paw/mixer_rows.tl](../../../../../../runtime/lua/paw/mixer_rows.tl) | [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | Invokes supplied callbacks: paw.views.mixer.columns, paw.views.mixer.current, paw.views.mixer.lane_strip, paw.views.mixer.row, require("paw.views.mixer") | teal |
