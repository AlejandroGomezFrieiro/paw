---
type: C4 Component
title: Objects
status: stable
groma:
  id: objects
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/objects.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.clip_add_notes, paw.api.clip_controls, paw.api.clip_get, paw.api.clip_list, paw.api.clip_note_add, paw.api.clip_note_at, paw.api.clip_note_remove, paw.api.clip_note_set, paw.api.clip_notes, paw.api.clip_notes_edit, paw.api.clip_peaks, paw.api.clip_played, paw.api.clip_remove, paw.api.clip_restore, paw.api.clip_set, paw.api.clip_set_controls, paw.api.clip_set_notes, paw.api.clip_snapshot, paw.api.clip_under, paw.api.device_add, paw.api.device_editor, paw.api.device_find, paw.api.device_get, paw.api.device_move, paw.api.device_remove, paw.api.device_restart, paw.api.device_restore, paw.api.device_set, paw.api.device_set_param, paw.api.device_snapshot, paw.api.device_state, paw.api.lane_add, paw.api.lane_add_point, paw.api.lane_add_state, paw.api.lane_get, paw.api.lane_list, paw.api.lane_points, paw.api.lane_remove, paw.api.lane_set, paw.api.lane_set_points, paw.api.lane_states, paw.api.lane_value_at, paw.api.midi_close_output, paw.api.midi_close_port, paw.api.midi_inject, paw.api.midi_inject_ump, paw.api.midi_inputs, paw.api.midi_open_output, paw.api.midi_open_port, paw.api.midi_outputs, paw.api.midi_select, paw.api.midi_send, paw.api.midi_ump, paw.api.note_off, paw.api.note_on, paw.api.part_add, paw.api.part_get, paw.api.part_list, paw.api.part_meter, paw.api.part_move, paw.api.part_remove, paw.api.part_restore, paw.api.part_set, paw.api.part_snapshot, paw.api.project_get, paw.api.project_load, paw.api.project_new, paw.api.project_save, paw.api.project_set, paw.api.transport_get, paw.api.transport_play, paw.api.transport_record, paw.api.transport_seek, paw.api.transport_stop, require("paw.api") | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callbacks: paw.api.tempo_at, paw.api.tempo_bar_length, paw.api.tempo_bar_of, paw.api.tempo_bar_start, paw.api.tempo_bbt, paw.api.tempo_beat, paw.api.tempo_lines, paw.api.tempo_points, paw.api.tempo_seconds, paw.api.tempo_signature | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command, paw.command.get | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callback: paw.groups.row_map | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.pitch, require("paw.music") | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | Invokes supplied callback: paw.routes.set_output | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.nest, paw.scope.origin, paw.scope.own_time | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, require("paw.songmaster") | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.poke | teal |
| [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.merge, require("paw.util") | teal |
