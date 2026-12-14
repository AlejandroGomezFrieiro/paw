---
type: C4 Component
title: Takes
status: stable
groma:
  id: editor-takes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/editor/takes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/editor/takes.tl](../../../../../../runtime/lua/paw/editor/takes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_list, require("paw.api") | teal |
| [runtime/lua/paw/editor/takes.tl](../../../../../../runtime/lua/paw/editor/takes.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/editor/takes.tl](../../../../../../runtime/lua/paw/editor/takes.tl) | [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | Invokes supplied callbacks: paw.editor.lanes.define, require("paw.editor.lanes") | teal |
| [runtime/lua/paw/editor/takes.tl](../../../../../../runtime/lua/paw/editor/takes.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes.Provenance, paw.takes.count, paw.takes.of, require("paw.takes") | teal |
| [runtime/lua/paw/editor/takes.tl](../../../../../../runtime/lua/paw/editor/takes.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, require("paw.util") | teal |
