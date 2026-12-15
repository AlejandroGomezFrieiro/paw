---
type: C4 Component
title: Notes
status: stable
groma:
  id: notes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/roles/notes.lua
      symbol: playhead_column
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/roles/notes.lua](../../../../../../runtime/lua/paw/roles/notes.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: paw.api.fold_view | teal |
| [runtime/lua/paw/roles/notes.lua](../../../../../../runtime/lua/paw/roles/notes.lua) | [runtime/lua/paw/axis.tl](../../../../../../runtime/lua/paw/axis.tl) | Invokes supplied callback: paw.axis.cell | teal |
| [runtime/lua/paw/roles/notes.lua](../../../../../../runtime/lua/paw/roles/notes.lua) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.g, paw.draw.piano_key, paw.draw.playhead_cap | teal |
| [runtime/lua/paw/roles/notes.lua](../../../../../../runtime/lua/paw/roles/notes.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/roles/notes.lua](../../../../../../runtime/lua/paw/roles/notes.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.cut, paw.util.fit | teal |
