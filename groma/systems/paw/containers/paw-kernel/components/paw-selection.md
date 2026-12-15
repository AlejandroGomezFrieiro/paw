---
type: C4 Component
title: Selection
status: stable
groma:
  id: paw-selection
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/selection.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.selection_change, paw.api.selection_close, paw.api.selection_follow, paw.api.selection_keep, paw.api.selection_last, paw.api.selection_last_put, paw.api.selection_open, paw.api.selection_put, paw.api.selection_restore, paw.api.selection_revision, require("paw.api") | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor, paw.editor.subject_of | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/keymap/marks.tl](../../../../../../runtime/lua/paw/keymap/marks.tl) | Invokes supplied callbacks: paw.keymap.marks.grid, require("paw.keymap.marks") | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout, paw.layout.current | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.owner, require("paw.registry") | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.tick, paw.timegrid.window, require("paw.timegrid") | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui, paw.ui.focused | teal |
| [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.copy | teal |
