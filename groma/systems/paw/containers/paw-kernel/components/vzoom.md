---
type: C4 Component
title: Vzoom
status: stable
groma:
  id: vzoom
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/vzoom.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.define, require("paw.commands") | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.lane_id, paw.cursor.row | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callback: paw.groups.rows | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.mode, paw.keymap.set_mode | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.bound, paw.layout.current | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.extent, require("paw.selection") | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.drawing_win, paw.ui.focused, paw.ui.views | teal |
| [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.set_zoom, paw.view_state.zoom, paw.view_state.zoom_has_parts, paw.view_state.zoom_part, paw.view_state.zoom_rows, require("paw.view_state") | teal |
