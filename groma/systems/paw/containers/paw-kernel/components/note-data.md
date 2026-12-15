---
type: C4 Component
title: Note data
status: stable
groma:
  id: note-data
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/note_data.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_control_owners, require("paw.api") | teal |
| [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.tempo_signature | teal |
| [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.name, paw.music.pitch, require("paw.music") | teal |
| [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
