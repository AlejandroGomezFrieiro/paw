---
type: C4 Component
title: Keymap
status: stable
groma:
  id: paw-keymap
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/keymap.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.change_get, paw.api.change_keep_offer, paw.api.change_offer, paw.api.change_set, paw.api.cmdline_keys_take, paw.api.jump_serial, paw.api.keymap_done_take, paw.api.keymap_get, paw.api.keymap_group, paw.api.keymap_groups, paw.api.keymap_held, paw.api.keymap_ids, paw.api.keymap_leaders, paw.api.keymap_lookup, paw.api.keymap_put, paw.api.keymap_remove, paw.api.keymap_shown, paw.api.keymap_typing, paw.api.keymap_typing_take, paw.api.message_key, paw.api.register_all, paw.api.register_get, paw.api.register_put, paw.api.undo_current, paw.api.undo_join, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.ui_moved, paw.api.ui_redraw, paw.api.ui_redraw_line, paw.api.ui_redraws, paw.api.ui_whole_asked | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.log, paw.api.now, paw.api.timer_start, paw.api.timer_stop | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.exec, paw.commands.owner | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor, paw.editor.follow, paw.editor.open | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.mode_changed, require("paw.events.kernel") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/keymap/marks.tl](../../../../../../runtime/lua/paw/keymap/marks.tl) | Invokes supplied callbacks: paw.keymap.marks.Place, paw.keymap.marks.auto, paw.keymap.marks.change, paw.keymap.marks.changes, paw.keymap.marks.goto_mark, paw.keymap.marks.grid, paw.keymap.marks.jump, paw.keymap.marks.jumps, paw.keymap.marks.push_change, paw.keymap.marks.push_jump, paw.keymap.marks.set_auto, paw.keymap.marks.shada_project, paw.keymap.marks.shada_set_project, require("paw.keymap.marks") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/keymap/registers.tl](../../../../../../runtime/lua/paw/keymap/registers.tl) | Invokes supplied callbacks: paw.keymap.registers.getreg, paw.keymap.registers.macro, paw.keymap.registers.play, paw.keymap.registers.record, paw.keymap.registers.recording, paw.keymap.registers.registers, paw.keymap.registers.setreg, paw.keymap.registers.stop, paw.keymap.registers.typed, require("paw.keymap.registers") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callback: paw.limit.named | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callbacks: paw.messages.counts, paw.messages.last_text, paw.messages.notify, paw.messages.traceback, paw.messages.try, require("paw.messages") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.clip | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callbacks: paw.seats.current, paw.seats.keep, paw.seats.within | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.close, paw.selection.count_words, paw.selection.each, paw.selection.follow, paw.selection.get, paw.selection.go, paw.selection.growing, paw.selection.guarded, paw.selection.kinds, paw.selection.made_by, paw.selection.member_name, paw.selection.object_range, paw.selection.object_things, paw.selection.objects, paw.selection.ranges, paw.selection.region, paw.selection.restore, paw.selection.span, paw.selection.start, paw.selection.swap, require("paw.selection") | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | Invokes supplied callback: paw.statusline.winbar | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | Invokes supplied callback: paw.surface.shows | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.grabber, paw.ui.hover_close, paw.ui.hovered, paw.ui.rects, paw.ui.views | teal |
| [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.mode, paw.view_state.set_mode, require("paw.view_state") | teal |
