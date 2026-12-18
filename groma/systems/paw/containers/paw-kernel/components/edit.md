---
type: C4 Component
title: Edit
status: stable
groma:
  id: edit
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/edit.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.arrange_clear, paw.api.arrange_copy, paw.api.arrange_paste, paw.api.arrange_ripple, paw.api.arrange_ripple_timeline, paw.api.clip_controls, paw.api.clip_list, paw.api.clip_notes, paw.api.clip_piece, paw.api.clip_remove, paw.api.clip_set, paw.api.clip_set_controls, paw.api.clip_set_notes, paw.api.part_remove, paw.api.pieces_said, paw.api.pieces_span, paw.api.roll_delete, paw.api.roll_inside_each, paw.api.roll_notes, paw.api.roll_put, paw.api.roll_yank, require("paw.api") | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.on_master, paw.cursor.part_id, paw.cursor.set_beat, paw.cursor.set_part | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.row_map, paw.groups.rows, paw.groups.sounding | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callbacks: paw.modifiers.key, paw.modifiers.prefix, paw.modifiers.reversible, paw.modifiers.shift, paw.modifiers.velocity, require("paw.modifiers") | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | Invokes supplied callbacks: paw.motion.edge, paw.motion.nearest, paw.motion.relative, require("paw.motion") | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | Invokes supplied callback: require("paw.note_data") | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/notes.tl](../../../../../../runtime/lua/paw/notes.tl) | Invokes supplied callbacks: paw.notes.quantize, require("paw.notes") | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.clip, paw.objects.part, paw.objects.time | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.window | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/stretch.lua](../../../../../../runtime/lua/paw/stretch.lua) | Invokes supplied callback: paw.stretch.sounding | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.step, paw.timegrid.tick, paw.timegrid.window, require("paw.timegrid") | teal |
| [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.merge, paw.util.sorted_ids, require("paw.util") | teal |
