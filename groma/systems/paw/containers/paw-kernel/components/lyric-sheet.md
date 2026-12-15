---
type: C4 Component
title: Lyric sheet
status: stable
groma:
  id: lyric-sheet
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/lyric_sheet.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.undo_label | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.clip | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.focused | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/lyrics.tl](../../../../../../runtime/lua/paw/lyrics.tl) | Invokes supplied callbacks: paw.lyrics.apply, paw.lyrics.describe, paw.lyrics.join, paw.lyrics.ordered, paw.lyrics.place, paw.lyrics.shown, paw.lyrics.split, paw.lyrics.waiting, require("paw.lyrics") | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/note_objects.tl](../../../../../../runtime/lua/paw/note_objects.tl) | Invokes supplied callbacks: paw.note_objects.phrases, require("paw.note_objects") | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.clip | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/views/lyric_sheet.tl](../../../../../../runtime/lua/paw/views/lyric_sheet.tl) | [runtime/lua/paw/textbuf.tl](../../../../../../runtime/lua/paw/textbuf.tl) | Invokes supplied callbacks: paw.textbuf.kind, paw.textbuf.open | teal |
