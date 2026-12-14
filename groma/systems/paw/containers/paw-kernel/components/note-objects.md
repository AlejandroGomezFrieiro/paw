---
type: C4 Component
title: Note objects
status: stable
groma:
  id: note-objects
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/note_objects.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/note_objects.tl](../../../../../../runtime/lua/paw/note_objects.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.note_voice, require("paw.api") | teal |
