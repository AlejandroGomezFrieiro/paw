---
type: C4 Component
title: Pianoroll singer
status: stable
groma:
  id: pianoroll-singer
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/pianoroll_singer.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.undo_group_close, paw.api.undo_group_join, paw.api.undo_group_open, require("paw.api") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | Invokes supplied callbacks: paw.editor.controls.absent, paw.editor.controls.absent_text, paw.editor.controls.data, paw.editor.controls.fields, paw.editor.controls.has_phonemes, paw.editor.controls.keep_phonemes, paw.editor.controls.phoneme_ms, paw.editor.controls.phonemes, paw.editor.controls.phonemes_text, paw.editor.controls.phrases, paw.editor.controls.singer, paw.editor.controls.split, paw.editor.controls.title, require("paw.editor.controls") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | Invokes supplied callbacks: paw.editor.lanes.add, paw.editor.lanes.define, paw.editor.lanes.find, paw.editor.lanes.focus, paw.editor.lanes.focused, require("paw.editor.lanes") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/extmarks.tl](../../../../../../runtime/lua/paw/extmarks.tl) | Invokes supplied callbacks: paw.extmarks.namespace, require("paw.extmarks") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/keybar.tl](../../../../../../runtime/lua/paw/keybar.tl) | Invokes supplied callbacks: paw.keybar.lines, paw.keybar.set, require("paw.keybar") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | Invokes supplied callbacks: paw.lane_derive.derive, paw.lane_derive.name, require("paw.lane_derive") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/lyrics.tl](../../../../../../runtime/lua/paw/lyrics.tl) | Invokes supplied callbacks: paw.lyrics.set_waiting, paw.lyrics.split, paw.lyrics.take_waiting, paw.lyrics.waiting, require("paw.lyrics") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callback: paw.music.name | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | Invokes supplied callbacks: paw.ruler.row, require("paw.ruler") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.TPQ, paw.timegrid.beat, require("paw.timegrid") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.input, paw.ui.keybar, paw.ui.views | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
| [runtime/lua/paw/views/pianoroll_singer.tl](../../../../../../runtime/lua/paw/views/pianoroll_singer.tl) | [runtime/lua/paw/views/pianoroll_note.tl](../../../../../../runtime/lua/paw/views/pianoroll_note.tl) | Invokes supplied callback: require("paw.views.pianoroll_note") | teal |
