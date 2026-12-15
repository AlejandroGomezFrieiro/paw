---
type: C4 Component
title: Notes
status: stable
groma:
  id: paw-notes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/notes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/notes.tl](../../../../../../runtime/lua/paw/notes.tl) | [crates/paw-core/src/api/kinds.rs](../../../../../../crates/paw-core/src/api/kinds.rs) | Invokes supplied callbacks: paw.api.modifier_run, paw.api.notes_chords, paw.api.notes_quantize | teal |
| [runtime/lua/paw/notes.tl](../../../../../../runtime/lua/paw/notes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_notes_reach, require("paw.api") | teal |
| [runtime/lua/paw/notes.tl](../../../../../../runtime/lua/paw/notes.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.tick, paw.timegrid.window, require("paw.timegrid") | teal |
| [runtime/lua/paw/notes.tl](../../../../../../runtime/lua/paw/notes.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.shallow_copy, require("paw.util") | teal |
