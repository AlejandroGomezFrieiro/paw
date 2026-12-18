---
type: C4 Component
title: Singing extension
status: stable
groma:
  id: utau-extension
  parent: paw-kernel
  code:
    - scanner: teal
      file: extensions/utau/devices/utau.lua
    - scanner: teal
      file: extensions/utau/init.lua
    - scanner: teal
      file: extensions/utau/lua/utau/audition.lua
    - scanner: teal
      file: extensions/utau/lua/utau/batch.lua
    - scanner: teal
      file: extensions/utau/lua/utau/commands.lua
    - scanner: teal
      file: extensions/utau/lua/utau/engine.lua
    - scanner: teal
      file: extensions/utau/lua/utau/export.lua
    - scanner: teal
      file: extensions/utau/lua/utau/follow.lua
    - scanner: teal
      file: extensions/utau/lua/utau/freeze.lua
    - scanner: teal
      file: extensions/utau/lua/utau/harmony.lua
    - scanner: teal
      file: extensions/utau/lua/utau/import.lua
    - scanner: teal
      file: extensions/utau/lua/utau/init.lua
    - scanner: teal
      file: extensions/utau/lua/utau/install.lua
    - scanner: teal
      file: extensions/utau/lua/utau/json.lua
    - scanner: teal
      file: extensions/utau/lua/utau/kana.lua
    - scanner: teal
      file: extensions/utau/lua/utau/msgpack.lua
    - scanner: teal
      file: extensions/utau/lua/utau/notes.lua
    - scanner: teal
      file: extensions/utau/lua/utau/payload.lua
    - scanner: teal
      file: extensions/utau/lua/utau/proto.lua
    - scanner: teal
      file: extensions/utau/lua/utau/renderer.lua
    - scanner: teal
      file: extensions/utau/lua/utau/shapes.lua
    - scanner: teal
      file: extensions/utau/lua/utau/singer_picker.lua
    - scanner: teal
      file: extensions/utau/lua/utau/singer_presets.lua
    - scanner: teal
      file: extensions/utau/lua/utau/singer.tl
    - scanner: teal
      file: extensions/utau/lua/utau/sung.tl
    - scanner: teal
      file: extensions/utau/lua/utau/voices.lua
    - scanner: teal
      file: extensions/utau/manifest.lua
      symbol: utau
  group: Bundled extensions
  technology: Lua
description: Adds vocal parts that OpenUtau engines sing in the piano roll.
---

Adds the vocal kind of part, its singer for the piano roll and the device that plays the singing. It starts the paw-utau-engine container and talks to it through a Unix socket. The engine renders the phrases with OpenUtau engines and sends the audio back.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [extensions/utau/devices/utau.lua](../../../../../../extensions/utau/devices/utau.lua) | [runtime/lua/paw/dsp.lua](../../../../../../runtime/lua/paw/dsp.lua) | Invokes supplied callbacks: paw.dsp.buffer, paw.dsp.device, paw.dsp.map, require("paw.dsp") | teal |
| [extensions/utau/init.lua](../../../../../../extensions/utau/init.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [extensions/utau/init.lua](../../../../../../extensions/utau/init.lua) | [runtime/lua/paw/health.lua](../../../../../../runtime/lua/paw/health.lua) | Invokes supplied callback: paw.health.register | teal |
| [extensions/utau/init.lua](../../../../../../extensions/utau/init.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/utau/init.lua](../../../../../../extensions/utau/init.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt | teal |
| [extensions/utau/lua/utau/audition.lua](../../../../../../extensions/utau/lua/utau/audition.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_notes | teal |
| [extensions/utau/lua/utau/audition.lua](../../../../../../extensions/utau/lua/utau/audition.lua) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.now | teal |
| [extensions/utau/lua/utau/audition.lua](../../../../../../extensions/utau/lua/utau/audition.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [extensions/utau/lua/utau/audition.lua](../../../../../../extensions/utau/lua/utau/audition.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt | teal |
| [extensions/utau/lua/utau/batch.lua](../../../../../../extensions/utau/lua/utau/batch.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_notes, paw.api.clip_set_notes | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.part_get | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip, paw.cursor.part, paw.cursor.part_id, paw.cursor.set_beat, paw.cursor.set_part | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/insert.tl](../../../../../../runtime/lua/paw/insert.tl) | Invokes supplied callback: paw.insert.add | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.group | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callback: paw.kinds.define | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/meta.tl](../../../../../../runtime/lua/paw/meta.tl) | Invokes supplied callback: paw.meta.define | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/part_kinds.lua](../../../../../../runtime/lua/paw/part_kinds.lua) | Invokes supplied callback: paw.part_kinds.set | teal |
| [extensions/utau/lua/utau/commands.lua](../../../../../../extensions/utau/lua/utau/commands.lua) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callbacks: paw.pick, paw.pick.sources | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: paw.api.utau_link | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [crates/paw-core/src/api/processes.rs](../../../../../../crates/paw-core/src/api/processes.rs) | Invokes supplied callbacks: paw.api.proc_kill, paw.api.proc_spawn, paw.api.proc_status, paw.api.sock_accept, paw.api.sock_close, paw.api.sock_listen, paw.api.sock_read, paw.api.sock_write | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.env | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.now, paw.api.real_ms, paw.api.sleep | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | Invokes supplied callback: paw.ext.loaded | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | Invokes supplied callback: paw.fs.read | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callbacks: paw.messages.notify, paw.messages.try | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [extensions/utau/lua/utau/engine.lua](../../../../../../extensions/utau/lua/utau/engine.lua) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callbacks: paw.timers.cancel, paw.timers.every | teal |
| [extensions/utau/lua/utau/export.lua](../../../../../../extensions/utau/lua/utau/export.lua) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callback: paw.api.base64_encode | teal |
| [extensions/utau/lua/utau/export.lua](../../../../../../extensions/utau/lua/utau/export.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.project_get | teal |
| [extensions/utau/lua/utau/export.lua](../../../../../../extensions/utau/lua/utau/export.lua) | [crates/paw-core/src/api/processes.rs](../../../../../../crates/paw-core/src/api/processes.rs) | Invokes supplied callback: paw.api.proc_spawn | teal |
| [extensions/utau/lua/utau/export.lua](../../../../../../extensions/utau/lua/utau/export.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.env | teal |
| [extensions/utau/lua/utau/export.lua](../../../../../../extensions/utau/lua/utau/export.lua) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [extensions/utau/lua/utau/export.lua](../../../../../../extensions/utau/lua/utau/export.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [extensions/utau/lua/utau/follow.lua](../../../../../../extensions/utau/lua/utau/follow.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_list, paw.api.clip_set, paw.api.device_get, paw.api.lane_get, paw.api.lane_list, paw.api.lane_points, paw.api.lane_set_points, paw.api.part_get | teal |
| [extensions/utau/lua/utau/follow.lua](../../../../../../extensions/utau/lua/utau/follow.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [extensions/utau/lua/utau/freeze.lua](../../../../../../extensions/utau/lua/utau/freeze.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, paw.api.part_remove | teal |
| [extensions/utau/lua/utau/freeze.lua](../../../../../../extensions/utau/lua/utau/freeze.lua) | [runtime/lua/paw/bounce.tl](../../../../../../runtime/lua/paw/bounce.tl) | Invokes supplied callback: paw.bounce | teal |
| [extensions/utau/lua/utau/freeze.lua](../../../../../../extensions/utau/lua/utau/freeze.lua) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: paw.flush | teal |
| [extensions/utau/lua/utau/freeze.lua](../../../../../../extensions/utau/lua/utau/freeze.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.part | teal |
| [extensions/utau/lua/utau/freeze.lua](../../../../../../extensions/utau/lua/utau/freeze.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [extensions/utau/lua/utau/freeze.lua](../../../../../../extensions/utau/lua/utau/freeze.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.exists | teal |
| [extensions/utau/lua/utau/harmony.lua](../../../../../../extensions/utau/lua/utau/harmony.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.clip_notes, paw.api.part_list | teal |
| [extensions/utau/lua/utau/harmony.lua](../../../../../../extensions/utau/lua/utau/harmony.lua) | [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | Invokes supplied callbacks: paw.harmony.key_name, paw.harmony.project_key | teal |
| [extensions/utau/lua/utau/harmony.lua](../../../../../../extensions/utau/lua/utau/harmony.lua) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music, paw.music.scales | teal |
| [extensions/utau/lua/utau/harmony.lua](../../../../../../extensions/utau/lua/utau/harmony.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.part, paw.objects.restore_part | teal |
| [extensions/utau/lua/utau/import.lua](../../../../../../extensions/utau/lua/utau/import.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.device_add, paw.api.lane_add, paw.api.part_add, paw.api.part_set | teal |
| [extensions/utau/lua/utau/import.lua](../../../../../../extensions/utau/lua/utau/import.lua) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.signature_set | teal |
| [extensions/utau/lua/utau/import.lua](../../../../../../extensions/utau/lua/utau/import.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/utau/lua/utau/import.lua](../../../../../../extensions/utau/lua/utau/import.lua) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callbacks: paw.tempo.bar_start, paw.tempo.set_points | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.clip_notes, paw.api.device_get, paw.api.device_set, paw.api.device_set_param, paw.api.lane_list, paw.api.lane_points, paw.api.part_get, paw.api.part_list, paw.api.transport_get | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.now, paw.api.real_ms, paw.api.sleep | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.beat | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.controls | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callbacks: paw.tempo.beats_to_seconds, paw.tempo.points, paw.tempo.seconds_between, paw.tempo.signatures | teal |
| [extensions/utau/lua/utau/init.lua](../../../../../../extensions/utau/lua/utau/init.lua) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
| [extensions/utau/lua/utau/install.lua](../../../../../../extensions/utau/lua/utau/install.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.read_dir | teal |
| [extensions/utau/lua/utau/install.lua](../../../../../../extensions/utau/lua/utau/install.lua) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callbacks: paw.api.fs_copy, paw.api.fs_mkdir, paw.api.fs_stat | teal |
| [extensions/utau/lua/utau/json.lua](../../../../../../extensions/utau/lua/utau/json.lua) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callbacks: paw.api.json_array, paw.api.json_decode, paw.api.json_encode | teal |
| [extensions/utau/lua/utau/notes.lua](../../../../../../extensions/utau/lua/utau/notes.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_notes, paw.api.clip_set_notes, paw.api.device_get, paw.api.lane_add, paw.api.lane_list, paw.api.lane_points, paw.api.lane_set_points | teal |
| [extensions/utau/lua/utau/renderer.lua](../../../../../../extensions/utau/lua/utau/renderer.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_notes, paw.api.device_set_param, paw.api.lane_remove | teal |
| [extensions/utau/lua/utau/renderer.lua](../../../../../../extensions/utau/lua/utau/renderer.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [extensions/utau/lua/utau/renderer.lua](../../../../../../extensions/utau/lua/utau/renderer.lua) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.now | teal |
| [extensions/utau/lua/utau/renderer.lua](../../../../../../extensions/utau/lua/utau/renderer.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/utau/lua/utau/singer_picker.lua](../../../../../../extensions/utau/lua/utau/singer_picker.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [extensions/utau/lua/utau/singer_picker.lua](../../../../../../extensions/utau/lua/utau/singer_picker.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/utau/lua/utau/singer_picker.lua](../../../../../../extensions/utau/lua/utau/singer_picker.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.close, paw.ui.open, paw.ui.view | teal |
| [extensions/utau/lua/utau/singer_picker.lua](../../../../../../extensions/utau/lua/utau/singer_picker.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.clamp | teal |
| [extensions/utau/lua/utau/singer_presets.lua](../../../../../../extensions/utau/lua/utau/singer_presets.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.device_set_param | teal |
| [extensions/utau/lua/utau/singer_presets.lua](../../../../../../extensions/utau/lua/utau/singer_presets.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.env, paw.api.read_dir | teal |
| [extensions/utau/lua/utau/singer_presets.lua](../../../../../../extensions/utau/lua/utau/singer_presets.lua) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [extensions/utau/lua/utau/singer_presets.lua](../../../../../../extensions/utau/lua/utau/singer_presets.lua) | [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | Invokes supplied callback: paw.fs.read | teal |
| [extensions/utau/lua/utau/singer.tl](../../../../../../extensions/utau/lua/utau/singer.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: paw.api.clip_get | teal |
| [extensions/utau/lua/utau/singer.tl](../../../../../../extensions/utau/lua/utau/singer.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.tempo_seconds | teal |
| [extensions/utau/lua/utau/singer.tl](../../../../../../extensions/utau/lua/utau/singer.tl) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callback: paw.tempo.seconds_to_beats | teal |
| [extensions/utau/lua/utau/sung.tl](../../../../../../extensions/utau/lua/utau/sung.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callback: paw.timegrid.TPQ | teal |
| [extensions/utau/lua/utau/voices.lua](../../../../../../extensions/utau/lua/utau/voices.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_alias, paw.api.device_call, paw.api.device_get, paw.api.device_post | teal |
| [extensions/utau/lua/utau/voices.lua](../../../../../../extensions/utau/lua/utau/voices.lua) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.env, paw.api.read_dir | teal |
| [extensions/utau/lua/utau/voices.lua](../../../../../../extensions/utau/lua/utau/voices.lua) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callbacks: paw.api.fs_mkdir, paw.api.fs_remove | teal |
| [extensions/utau/lua/utau/voices.lua](../../../../../../extensions/utau/lua/utau/voices.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [extensions/utau/manifest.lua](../../../../../../extensions/utau/manifest.lua) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: requires paw ^1.0 | teal |
