---
type: C4 Component
title: Noteline
status: stable
groma:
  id: noteline
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/editor/noteline.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/editor/noteline.tl](../../../../../../runtime/lua/paw/editor/noteline.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/editor/noteline.tl](../../../../../../runtime/lua/paw/editor/noteline.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/editor/noteline.tl](../../../../../../runtime/lua/paw/editor/noteline.tl) | [runtime/lua/paw/clip_moves.tl](../../../../../../runtime/lua/paw/clip_moves.tl) | Invokes supplied callbacks: paw.clip_moves.of, paw.clip_moves.own_bends, require("paw.clip_moves") | teal |
| [runtime/lua/paw/editor/noteline.tl](../../../../../../runtime/lua/paw/editor/noteline.tl) | [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | Invokes supplied callbacks: paw.editor.controls.fields, paw.editor.controls.singer, require("paw.editor.controls") | teal |
| [runtime/lua/paw/editor/noteline.tl](../../../../../../runtime/lua/paw/editor/noteline.tl) | [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | Invokes supplied callback: require("paw.editor.lanes") | teal |
| [runtime/lua/paw/editor/noteline.tl](../../../../../../runtime/lua/paw/editor/noteline.tl) | [runtime/lua/paw/note_data.tl](../../../../../../runtime/lua/paw/note_data.tl) | Invokes supplied callbacks: paw.note_data.bend_text, paw.note_data.fields, require("paw.note_data") | teal |
| [runtime/lua/paw/editor/noteline.tl](../../../../../../runtime/lua/paw/editor/noteline.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
