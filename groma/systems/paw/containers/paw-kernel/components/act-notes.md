---
type: C4 Component
title: Notes
status: stable
groma:
  id: act-notes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/frontend/act/notes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_notes, require("paw.api") | teal |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [crates/paw-core/src/api/processes.rs](../../../../../../crates/paw-core/src/api/processes.rs) | Invokes supplied callback: paw.api.flush | teal |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [runtime/lua/paw/frontend/core.tl](../../../../../../runtime/lua/paw/frontend/core.tl) | Invokes supplied callbacks: paw.frontend.core.act, paw.frontend.core.choose, require("paw.frontend.core") | teal |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [runtime/lua/paw/frontend/host.tl](../../../../../../runtime/lua/paw/frontend/host.tl) | Invokes supplied callbacks: paw.frontend.host.Point, paw.frontend.host.paw, require("paw.frontend.host") | teal |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callbacks: paw.modifiers.shift, require("paw.modifiers") | teal |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [runtime/lua/paw/notes.tl](../../../../../../runtime/lua/paw/notes.tl) | Invokes supplied callbacks: paw.notes.quantize, require("paw.notes") | teal |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.get, paw.selection.notes, require("paw.selection") | teal |
| [runtime/lua/paw/frontend/act/notes.tl](../../../../../../runtime/lua/paw/frontend/act/notes.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
