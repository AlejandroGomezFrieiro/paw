---
type: C4 Component
title: Cursor
status: stable
groma:
  id: paw-cursor
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/cursor.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_list, require("paw.api") | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.ui_moved, paw.api.ui_redraw | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.row_map, paw.groups.rows | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.mode, paw.keymap.motion_for | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callbacks: paw.lanes.any_open, paw.lanes.shown, paw.lanes.sources | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.part | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes, paw.takes.lane_count | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.bounds, paw.timegrid.checked, paw.timegrid.tick, paw.timegrid.window, require("paw.timegrid") | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
| [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.open_rows, paw.view_state.set_cursor, require("paw.view_state") | teal |
