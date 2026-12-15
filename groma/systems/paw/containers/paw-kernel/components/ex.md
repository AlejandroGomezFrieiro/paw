---
type: C4 Component
title: Ex
status: stable
groma:
  id: ex
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/ex.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_list, paw.api.clip_notes, paw.api.clip_remove, paw.api.clip_set, paw.api.ex_command, paw.api.ex_range, paw.api.note_span, paw.api.notes_set, paw.api.notes_snap, paw.api.part_get, paw.api.part_list, paw.api.part_remove, paw.api.part_set, paw.api.project_get, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.clip, paw.address.find_note, paw.address.note, paw.address.parse, paw.address.part | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/attr.tl](../../../../../../runtime/lua/paw/attr.tl) | Invokes supplied callback: paw.attr.m2 | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.Entry, paw.commands.about, paw.commands.alias, paw.commands.define, paw.commands.exec, paw.commands.get, paw.commands.main, paw.commands.params, paw.commands.parse, paw.commands.run, paw.commands.sync_names, paw.commands.unknown, require("paw.commands") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.part_id, paw.cursor.set_beat, paw.cursor.set_part | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callback: paw.edit.arrange | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor.clips, paw.editor.focused, paw.editor.layer, paw.editor.of_view, paw.editor.step, require("paw.editor") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.rows, paw.groups.sounding | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks.get, paw.marks.list, paw.marks.timeline | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.name, require("paw.music") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/notes.tl](../../../../../../runtime/lua/paw/notes.tl) | Invokes supplied callbacks: paw.notes.snap_all, require("paw.notes") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.clip, paw.objects.part, paw.objects.restore_clip, paw.objects.restore_part, paw.objects.time | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/qf.tl](../../../../../../runtime/lua/paw/qf.tl) | Invokes supplied callbacks: paw.qf.go, paw.qf.set | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.bar_offset, paw.scope.nest, paw.scope.parts, paw.scope.span | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.ids, paw.selection.last, paw.selection.span, paw.selection.with, require("paw.selection") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.step, paw.timegrid.tick, paw.timegrid.window, require("paw.timegrid") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/types/consts.tl](../../../../../../runtime/lua/paw/types/consts.tl) | Invokes supplied callback: require("paw.types.consts") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui, paw.ui.views | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.amount, paw.util.clamp, paw.util.merge, paw.util.sorted_ids, require("paw.util") | teal |
| [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | [runtime/lua/paw/view.tl](../../../../../../runtime/lua/paw/view.tl) | Invokes supplied callbacks: paw.view.set_marks, require("paw.view") | teal |
