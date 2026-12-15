---
type: C4 Component
title: View state
status: stable
groma:
  id: paw-view-state
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/view_state.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.beat_columns, paw.api.beat_columns_set, paw.api.cursor_get, paw.api.cursor_set, paw.api.folds_get, paw.api.folds_set, paw.api.in_place_set, paw.api.mode_get, paw.api.mode_set, paw.api.open_rows, paw.api.open_rows_set, paw.api.roll_window, paw.api.roll_window_copy, paw.api.roll_window_forget, paw.api.roll_window_set, paw.api.row_map, paw.api.row_map_forget, paw.api.view_revision, paw.api.view_scroll, paw.api.view_scroll_set, paw.api.view_zoom, paw.api.view_zoom_set, require("paw.api") | teal |
| [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | [runtime/lua/paw/reads.tl](../../../../../../runtime/lua/paw/reads.tl) | Invokes supplied callbacks: paw.reads.note, require("paw.reads") | teal |
