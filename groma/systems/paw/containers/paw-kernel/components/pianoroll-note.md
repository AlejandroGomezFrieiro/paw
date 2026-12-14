---
type: C4 Component
title: Pianoroll note
status: stable
groma:
  id: pianoroll-note
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/pianoroll_note.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callback: paw.address.clip | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callback: paw.edit.roll | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | Invokes supplied callbacks: paw.editor.controls.absent, paw.editor.controls.controls, paw.editor.controls.curve, paw.editor.controls.singer, require("paw.editor.controls") | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | Invokes supplied callbacks: paw.editor.lanes.add, paw.editor.lanes.define, paw.editor.lanes.find, paw.editor.lanes.focus, paw.editor.lanes.focused, paw.editor.lanes.label, require("paw.editor.lanes") | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/editor/noteline.tl](../../../../../../runtime/lua/paw/editor/noteline.tl) | Invokes supplied callbacks: paw.editor.noteline.describe, paw.editor.noteline.draw, paw.editor.noteline.field, paw.editor.noteline.fields, paw.editor.noteline.step, require("paw.editor.noteline") | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.mode | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.name, require("paw.music") | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | Invokes supplied callbacks: paw.note_data.BEND_RANGE, paw.note_data.beats, paw.note_data.cents, paw.note_data.format, paw.note_data.own, require("paw.note_data") | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/roll_draw.tl](../../../../../../runtime/lua/paw/roll_draw.tl) | Invokes supplied callbacks: paw.roll_draw.owners_of, require("paw.roll_draw") | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.input, paw.ui.keybar, paw.ui.views | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
| [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | [runtime/lua/paw/views/pianoroll_strip.tl](../../../../../../runtime/lua/paw/views/pianoroll_strip.tl) | Invokes supplied callbacks: paw.views.pianoroll_strip.all_controls, require("paw.views.pianoroll_strip") | teal |
