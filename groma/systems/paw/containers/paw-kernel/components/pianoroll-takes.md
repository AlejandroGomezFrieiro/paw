---
type: C4 Component
title: Pianoroll takes
status: stable
groma:
  id: pianoroll-takes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/pianoroll_takes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_list, require("paw.api") | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor.opened, require("paw.editor") | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/editor/takes.tl](../../../../../../runtime/lua/paw/editor/takes.tl) | Invokes supplied callbacks: paw.editor.takes.piece_at, paw.editor.takes.pieces, paw.editor.takes.source_of, require("paw.editor.takes") | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/keybar.tl](../../../../../../runtime/lua/paw/keybar.tl) | Invokes supplied callbacks: paw.keybar.lines, paw.keybar.set, require("paw.keybar") | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.hint_key, paw.keymap.mode, paw.keymap.set_mode | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/roll_clips.tl](../../../../../../runtime/lua/paw/roll_clips.tl) | Invokes supplied callbacks: paw.roll_clips.activate, paw.roll_clips.add, paw.roll_clips.open, paw.roll_clips.portions | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.extent, require("paw.selection") | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes.choose_at, paw.takes.comp, paw.takes.content, paw.takes.count, paw.takes.freshness, paw.takes.of, paw.takes.provenance, paw.takes.select | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callback: paw.timegrid.tick | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.views | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, require("paw.util") | teal |
| [runtime/lua/paw/views/pianoroll_takes.tl](../../../../../../runtime/lua/paw/views/pianoroll_takes.tl) | [runtime/lua/paw/view.tl](../../../../../../runtime/lua/paw/view.tl) | Invokes supplied callbacks: paw.view.get, require("paw.view") | teal |
