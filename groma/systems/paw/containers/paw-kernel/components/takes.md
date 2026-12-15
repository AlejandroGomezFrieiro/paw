---
type: C4 Component
title: Takes
status: stable
groma:
  id: takes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/takes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_controls, paw.api.clip_get, paw.api.clip_list, paw.api.clip_notes, paw.api.clip_remove, paw.api.clip_set, paw.api.clip_set_controls, paw.api.clip_set_notes, paw.api.clip_take, paw.api.clip_take_detach, paw.api.clip_take_freshness, paw.api.clip_take_new, paw.api.clip_take_remove, paw.api.clip_take_render, paw.api.clip_take_select, paw.api.clip_takes_join, paw.api.clip_takes_set, paw.api.clip_takes_shift, paw.api.clip_takes_within, paw.api.clips_hash, paw.api.part_get, paw.api.take_peaks, require("paw.api") | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.Context, paw.command.Result, paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip, paw.cursor.lane_id, paw.cursor.part_id, paw.cursor.set_part, paw.cursor.take | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callback: paw.edit.arrange | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.part_removed, require("paw.events.kernel") | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set_mode | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callbacks: paw.lanes.changed, paw.lanes.lane_of_take | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.add_part, paw.objects.read_clip, paw.objects.restore_clip, paw.objects.time, require("paw.objects") | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | Invokes supplied callbacks: paw.producers.get, paw.producers.start, require("paw.producers") | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callback: paw.selection.extent | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/stretch.lua](../../../../../../runtime/lua/paw/stretch.lua) | Invokes supplied callbacks: paw.stretch.carry, paw.stretch.file_seconds, paw.stretch.moved | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.amount, paw.util.shallow_copy, require("paw.util") | teal |
| [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.open_rows, paw.view_state.set_open, require("paw.view_state") | teal |
