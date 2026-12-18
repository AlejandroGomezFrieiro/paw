---
type: C4 Component
title: Clips
status: stable
groma:
  id: clips
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/defaults/clips.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_link, paw.api.clip_render, paw.api.clip_set, paw.api.clip_source_length, paw.api.clip_takes_piece, paw.api.clip_unlink, paw.api.media_adopt, paw.api.media_cues, paw.api.part_chain_file, paw.api.part_import_folder, paw.api.project_new, paw.api.project_set, paw.api.undo_reset | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | Invokes supplied callback: paw.clip_kinds.add | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.about, paw.commands.not_adjustable, paw.commands.run | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip, paw.cursor.index, paw.cursor.part_id, paw.cursor.row, paw.cursor.set_beat, paw.cursor.set_part, paw.cursor.set_tick, paw.cursor.tick | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/defaults/common.lua](../../../../../../runtime/lua/paw/defaults/common.lua) | Invokes supplied callback: require("paw.defaults.common") | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callback: paw.edit.arrange | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor.open, paw.editor.step, paw.editor.view | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/formats.tl](../../../../../../runtime/lua/paw/formats.tl) | Invokes supplied callbacks: paw.formats.extensions, paw.formats.for_path, paw.formats.import, paw.formats.register, paw.formats.split_args | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callbacks: paw.frontend.act, paw.frontend.openers | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callbacks: paw.chain_document, paw.import_audio, paw.is_audio_file, paw.is_chain_file, paw.open, paw.open_chain | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set_mode | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/loading.tl](../../../../../../runtime/lua/paw/loading.tl) | Invokes supplied callback: paw.loading.open | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callback: paw.marks.add_all | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | Invokes supplied callbacks: paw.midifile.export, paw.midifile.extensions, paw.midifile.import, paw.midifile.import_clip, paw.midifile.is_clip_file, paw.midifile.is_midi_file, paw.midifile.lost_text, paw.midifile.open, paw.midifile.open_clip | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callbacks: paw.modifiers.copy, paw.modifiers.describe, paw.modifiers.find, paw.modifiers.kinds, paw.modifiers.main, paw.modifiers.text | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | Invokes supplied callbacks: paw.motion.edge, paw.motion.relative | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callbacks: paw.nest.import, paw.nest.open, paw.nest.song_of | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.add_part, paw.objects.clip, paw.objects.part, paw.objects.project, paw.objects.time | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/onset_markers.tl](../../../../../../runtime/lua/paw/onset_markers.tl) | Invokes supplied callbacks: paw.onset_markers.DEFAULT, paw.onset_markers.kept, paw.onset_markers.measure, paw.onset_markers.place, require("paw.onset_markers") | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.full, paw.options.list, paw.options.opt, paw.options.read, paw.options.show | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/part_kinds.lua](../../../../../../runtime/lua/paw/part_kinds.lua) | Invokes supplied callback: paw.part_kinds.clip_kind | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callbacks: paw.pick, paw.pick.file | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | Invokes supplied callback: require("paw.render") | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.describe, paw.scope.enter, paw.scope.of_clip | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/stretch.lua](../../../../../../runtime/lua/paw/stretch.lua) | Invokes supplied callbacks: paw.stretch.carry, paw.stretch.fit, paw.stretch.follow, paw.stretch.loop, paw.stretch.pitch, paw.stretch.reset, paw.stretch.set, paw.stretch.to, paw.stretch.warp_add, paw.stretch.warp_move, paw.stretch.warp_near, paw.stretch.warp_remove, paw.stretch.warp_snap | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes.of, paw.takes.start_comp | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.step, paw.timegrid.tick | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.input, paw.ui.show | teal |
| [runtime/lua/paw/defaults/clips.lua](../../../../../../runtime/lua/paw/defaults/clips.lua) | [runtime/lua/paw/views/files.lua](../../../../../../runtime/lua/paw/views/files.lua) | Invokes supplied callbacks: paw.views.files.is_dir, paw.views.files.open, paw.views.files.path | teal |
