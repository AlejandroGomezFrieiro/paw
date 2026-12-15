---
type: C4 Component
title: View
status: stable
groma:
  id: view
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/view.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/view.tl](../../../../../../runtime/lua/paw/view.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.view_define, paw.api.view_extend, paw.api.view_get, paw.api.view_marks, paw.api.view_marks_remove, paw.api.view_marks_set, paw.api.view_remove, require("paw.api") | teal |
| [runtime/lua/paw/view.tl](../../../../../../runtime/lua/paw/view.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/view.tl](../../../../../../runtime/lua/paw/view.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.owner, require("paw.registry") | teal |
