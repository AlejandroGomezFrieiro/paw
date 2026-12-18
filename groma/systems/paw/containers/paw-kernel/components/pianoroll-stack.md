---
type: C4 Component
title: Pianoroll stack
status: stable
groma:
  id: pianoroll-stack
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/pianoroll_stack.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_plays, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.part_hue | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor.opened, require("paw.editor") | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.hint_key, paw.keymap.set | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.lane_of_take | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callbacks: paw.modifiers.ghost, paw.modifiers.label, paw.modifiers.played_key, paw.modifiers.plays, paw.modifiers.prefix, paw.modifiers.reversible, require("paw.modifiers") | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.name, require("paw.music") | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | Invokes supplied callbacks: paw.note_data.beats, require("paw.note_data") | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/roll_clips.tl](../../../../../../runtime/lua/paw/roll_clips.tl) | Invokes supplied callbacks: paw.roll_clips.editable_portions, paw.roll_clips.own_refusal | teal |
| [runtime/lua/paw/views/pianoroll_stack.tl](../../../../../../runtime/lua/paw/views/pianoroll_stack.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.views | teal |
