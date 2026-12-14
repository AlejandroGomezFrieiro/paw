---
type: C4 Component
title: Articulations extension
status: stable
groma:
  id: articulations-extension
  parent: paw-kernel
  code:
    - scanner: teal
      file: extensions/articulations/init.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/commands.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/diagnostics.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/gen.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/init.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/linked.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/m2.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/maps.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/measure.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/notation.lua
      symbol: marks_of
    - scanner: teal
      file: extensions/articulations/lua/articulations/roll.lua
    - scanner: teal
      file: extensions/articulations/lua/articulations/toml.lua
    - scanner: teal
      file: extensions/articulations/manifest.lua
      symbol: articulations
  group: Bundled extensions
  technology: Lua
description: Gives each note an articulation.
---

The articulation of a note is its MIDI 2.0 attribute, so the clip data stays MIDI. Maps give the articulations a name for each instrument. For an instrument that reads only MIDI 1.0, the extension sends the articulation as a keyswitch.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [extensions/articulations/init.lua](../../../../../../extensions/articulations/init.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.define | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_notes, paw.api.decode, paw.api.device_call, paw.api.device_get, paw.api.midi_send, paw.api.part_get, paw.api.part_list, paw.api.undo_checkpoint | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.env, paw.api.read_dir | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/audition.tl](../../../../../../runtime/lua/paw/audition.tl) | Invokes supplied callbacks: paw.audition.phrase, paw.audition.revert, paw.audition.try | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/cmdline.tl](../../../../../../runtime/lua/paw/cmdline.tl) | Invokes supplied callback: paw.cmdline.ran | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.exec, paw.commands.get | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.clip, paw.cursor.part | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | Invokes supplied callbacks: paw.ex.field, paw.ex.items, paw.ex.selection_range | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | Invokes supplied callback: paw.fs.read | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.mode, paw.keymap.set, paw.keymap.set_mode, paw.keymap.textobject | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callback: paw.music.name | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.clip | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/roll_clips.tl](../../../../../../runtime/lua/paw/roll_clips.tl) | Invokes supplied callback: paw.roll_clips.ids | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callback: paw.selection.extent | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.page, paw.ui.views | teal |
| [extensions/articulations/lua/articulations/commands.lua](../../../../../../extensions/articulations/lua/articulations/commands.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.merge, paw.util.sorted_keys | teal |
| [extensions/articulations/lua/articulations/diagnostics.lua](../../../../../../extensions/articulations/lua/articulations/diagnostics.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_list, paw.api.clip_notes, paw.api.part_list | teal |
| [extensions/articulations/lua/articulations/diagnostics.lua](../../../../../../extensions/articulations/lua/articulations/diagnostics.lua) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [extensions/articulations/lua/articulations/diagnostics.lua](../../../../../../extensions/articulations/lua/articulations/diagnostics.lua) | [runtime/lua/paw/diagnostic.tl](../../../../../../runtime/lua/paw/diagnostic.tl) | Invokes supplied callbacks: paw.diagnostic.set, paw.diagnostic.setqflist | teal |
| [extensions/articulations/lua/articulations/diagnostics.lua](../../../../../../extensions/articulations/lua/articulations/diagnostics.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [extensions/articulations/lua/articulations/diagnostics.lua](../../../../../../extensions/articulations/lua/articulations/diagnostics.lua) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callback: paw.music.name | teal |
| [extensions/articulations/lua/articulations/diagnostics.lua](../../../../../../extensions/articulations/lua/articulations/diagnostics.lua) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
| [extensions/articulations/lua/articulations/gen.lua](../../../../../../extensions/articulations/lua/articulations/gen.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.read_dir | teal |
| [extensions/articulations/lua/articulations/gen.lua](../../../../../../extensions/articulations/lua/articulations/gen.lua) | [runtime/lua/paw/attr.tl](../../../../../../runtime/lua/paw/attr.tl) | Invokes supplied callback: paw.attr.describe | teal |
| [extensions/articulations/lua/articulations/gen.lua](../../../../../../extensions/articulations/lua/articulations/gen.lua) | [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | Invokes supplied callback: paw.fs.read | teal |
| [extensions/articulations/lua/articulations/gen.lua](../../../../../../extensions/articulations/lua/articulations/gen.lua) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.name, paw.music.pitch | teal |
| [extensions/articulations/lua/articulations/gen.lua](../../../../../../extensions/articulations/lua/articulations/gen.lua) | [runtime/lua/paw/zip.tl](../../../../../../runtime/lua/paw/zip.tl) | Invokes supplied callback: paw.zip.read | teal |
| [extensions/articulations/lua/articulations/init.lua](../../../../../../extensions/articulations/lua/articulations/init.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_notes, paw.api.part_get, paw.api.part_set, paw.api.undo_label | teal |
| [extensions/articulations/lua/articulations/init.lua](../../../../../../extensions/articulations/lua/articulations/init.lua) | [runtime/lua/paw/attr.tl](../../../../../../runtime/lua/paw/attr.tl) | Invokes supplied callbacks: paw.attr, paw.attr.m2 | teal |
| [extensions/articulations/lua/articulations/init.lua](../../../../../../extensions/articulations/lua/articulations/init.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event | teal |
| [extensions/articulations/lua/articulations/init.lua](../../../../../../extensions/articulations/lua/articulations/init.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.clip | teal |
| [extensions/articulations/lua/articulations/init.lua](../../../../../../extensions/articulations/lua/articulations/init.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.merge | teal |
| [extensions/articulations/lua/articulations/linked.lua](../../../../../../extensions/articulations/lua/articulations/linked.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_controls, paw.api.clip_get, paw.api.clip_set_controls | teal |
| [extensions/articulations/lua/articulations/linked.lua](../../../../../../extensions/articulations/lua/articulations/linked.lua) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [extensions/articulations/lua/articulations/linked.lua](../../../../../../extensions/articulations/lua/articulations/linked.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.exec | teal |
| [extensions/articulations/lua/articulations/linked.lua](../../../../../../extensions/articulations/lua/articulations/linked.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip | teal |
| [extensions/articulations/lua/articulations/linked.lua](../../../../../../extensions/articulations/lua/articulations/linked.lua) | [runtime/lua/paw/curves.tl](../../../../../../runtime/lua/paw/curves.tl) | Invokes supplied callbacks: paw.curves.editor, paw.curves.provide | teal |
| [extensions/articulations/lua/articulations/linked.lua](../../../../../../extensions/articulations/lua/articulations/linked.lua) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.view | teal |
| [extensions/articulations/lua/articulations/linked.lua](../../../../../../extensions/articulations/lua/articulations/linked.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set | teal |
| [extensions/articulations/lua/articulations/linked.lua](../../../../../../extensions/articulations/lua/articulations/linked.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.clamp | teal |
| [extensions/articulations/lua/articulations/maps.lua](../../../../../../extensions/articulations/lua/articulations/maps.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.part_get | teal |
| [extensions/articulations/lua/articulations/maps.lua](../../../../../../extensions/articulations/lua/articulations/maps.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.env, paw.api.read_dir | teal |
| [extensions/articulations/lua/articulations/maps.lua](../../../../../../extensions/articulations/lua/articulations/maps.lua) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.now | teal |
| [extensions/articulations/lua/articulations/maps.lua](../../../../../../extensions/articulations/lua/articulations/maps.lua) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [extensions/articulations/lua/articulations/maps.lua](../../../../../../extensions/articulations/lua/articulations/maps.lua) | [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | Invokes supplied callback: paw.ext.list | teal |
| [extensions/articulations/lua/articulations/maps.lua](../../../../../../extensions/articulations/lua/articulations/maps.lua) | [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | Invokes supplied callback: paw.fs.read | teal |
| [extensions/articulations/lua/articulations/maps.lua](../../../../../../extensions/articulations/lua/articulations/maps.lua) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.name, paw.music.pitch | teal |
| [extensions/articulations/lua/articulations/maps.lua](../../../../../../extensions/articulations/lua/articulations/maps.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.dirname, paw.util.write_file | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.part_get, paw.api.part_list, paw.api.part_set | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.env, paw.api.sound_envelope | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/audition.tl](../../../../../../runtime/lua/paw/audition.tl) | Invokes supplied callbacks: paw.audition.revert, paw.audition.try | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.view | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | Invokes supplied callback: paw.fs.read | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: paw.flush | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.part, paw.objects.time | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | Invokes supplied callback: paw.render | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.page | teal |
| [extensions/articulations/lua/articulations/measure.lua](../../../../../../extensions/articulations/lua/articulations/measure.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.merge | teal |
| [extensions/articulations/lua/articulations/notation.lua](../../../../../../extensions/articulations/lua/articulations/notation.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on | teal |
| [extensions/articulations/lua/articulations/notation.lua](../../../../../../extensions/articulations/lua/articulations/notation.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.clip | teal |
| [extensions/articulations/lua/articulations/notation.lua](../../../../../../extensions/articulations/lua/articulations/notation.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [extensions/articulations/lua/articulations/notation.lua](../../../../../../extensions/articulations/lua/articulations/notation.lua) | [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | Invokes supplied callback: paw.query.marks | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.g, paw.draw.hue, paw.draw.note_style | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.layer | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [runtime/lua/paw/roll_draw.tl](../../../../../../runtime/lua/paw/roll_draw.tl) | Invokes supplied callbacks: paw.roll_draw, paw.roll_draw.articulation | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.get, paw.selection.notes | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | Invokes supplied callback: paw.theme.palette | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.hl, paw.ui.views | teal |
| [extensions/articulations/lua/articulations/roll.lua](../../../../../../extensions/articulations/lua/articulations/roll.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.fit | teal |
| [extensions/articulations/lua/articulations/toml.lua](../../../../../../extensions/articulations/lua/articulations/toml.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.decode, paw.api.encode | teal |
| [extensions/articulations/lua/articulations/toml.lua](../../../../../../extensions/articulations/lua/articulations/toml.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.merge | teal |
| [extensions/articulations/manifest.lua](../../../../../../extensions/articulations/manifest.lua) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: requires paw ^1.0 | teal |
