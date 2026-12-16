---
type: C4 Component
title: Workspace
status: stable
groma:
  id: workspace
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/workspace.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, paw.api.part_list, paw.api.project_mark_changed, paw.api.project_screen, paw.api.project_screen_set, require("paw.api") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.Candidate, paw.commands.define, paw.commands.run, require("paw.commands") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.set_part, require("paw.cursor") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.hint_key | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.capture, paw.layout.layout_names, paw.layout.layout_spec, paw.layout.restore, paw.layout.save, require("paw.layout") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callbacks: paw.pick.sources, require("paw.pick") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callbacks: paw.seats.current, paw.seats.keep, paw.seats.list, paw.seats.within, require("paw.seats") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | Invokes supplied callbacks: paw.statusline.status, require("paw.statusline") | teal |
| [runtime/lua/paw/workspace.tl](../../../../../../runtime/lua/paw/workspace.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.input | teal |
