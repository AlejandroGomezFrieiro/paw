---
type: C4 Component
title: Midifile
status: stable
groma:
  id: midifile
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/midifile.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_controls, paw.api.clip_get, paw.api.clip_notes, paw.api.device_types, paw.api.midi2_read, paw.api.midi2_write, paw.api.project_get, paw.api.project_mark_saved, paw.api.project_new, paw.api.project_set, paw.api.undo_reset, require("paw.api") | teal |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor, paw.cursor.index, paw.cursor.set_part | teal |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.open | teal |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks.list, paw.marks.set | teal |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [runtime/lua/paw/notes.tl](../../../../../../runtime/lua/paw/notes.tl) | Invokes supplied callbacks: paw.notes.as_played, require("paw.notes") | teal |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.add_part, paw.objects.clip, paw.objects.part, paw.objects.parts | teal |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callbacks: paw.tempo.at, paw.tempo.points, paw.tempo.set_points, paw.tempo.signature_at, paw.tempo.signatures | teal |
| [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.write_file, require("paw.util") | teal |
