---
type: C4 Component
title: Complete
status: stable
groma:
  id: complete
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/complete.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_notes, paw.api.note_off, paw.api.note_on, paw.api.part_get, paw.api.transport_get, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.log | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.g, paw.draw.part_colour | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor.focused, paw.editor.layer, paw.editor.step, paw.editor.view, require("paw.editor") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changes, paw.events.kernel.clip_changed, paw.events.kernel.clip_removed, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callback: paw.frontend | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | Invokes supplied callbacks: paw.harmony, paw.harmony.key | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.pending | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callbacks: paw.limit.named, require("paw.limit") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.name, require("paw.music") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.clip, paw.objects.time | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callbacks: paw.seats.keep, require("paw.seats") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.extent, paw.selection.get, paw.selection.notes, require("paw.selection") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | Invokes supplied callbacks: paw.theme.palette, require("paw.theme") | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callbacks: paw.timers.cancel, paw.timers.defer | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.float, paw.ui.hl, paw.ui.keybar, paw.ui.poke | teal |
| [runtime/lua/paw/complete.tl](../../../../../../runtime/lua/paw/complete.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.shallow_copy, require("paw.util") | teal |
