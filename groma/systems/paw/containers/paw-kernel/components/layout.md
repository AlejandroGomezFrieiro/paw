---
type: C4 Component
title: Layout
status: stable
groma:
  id: layout
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/layout.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callbacks: paw.api.json_decode, paw.api.json_encode | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_list, paw.api.part_list, paw.api.project_files, paw.api.project_screen, paw.api.project_screen_set, paw.api.transport_get, paw.api.view_scroll_copy, paw.api.view_scroll_forget, paw.api.view_scroll_id, require("paw.api") | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.env, paw.api.read_dir | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/canvas.tl](../../../../../../runtime/lua/paw/canvas.tl) | Invokes supplied callbacks: paw.canvas, paw.canvas.contracts, paw.canvas.inside, paw.canvas.open_views | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.Candidate, paw.command.Context, paw.command.Result, paw.command.completers, paw.command.get, paw.command.run, require("paw.command") | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, paw.events.startup, require("paw.events") | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.operator, paw.keymap.set, paw.keymap.textobject | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.clip, paw.objects.project, paw.objects.time | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.current, paw.scope.levels, paw.scope.start | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callbacks: paw.seats.copy, paw.seats.current, paw.seats.keep, paw.seats.kind, paw.seats.list, paw.seats.within, require("paw.seats") | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui, paw.ui.close, paw.ui.float, paw.ui.focus, paw.ui.focused, paw.ui.layout, paw.ui.page, paw.ui.tab, paw.ui.tabs | teal |
| [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.folds, paw.view_state.roll_folds, paw.view_state.scroll, paw.view_state.set_folds, paw.view_state.set_roll_folds, paw.view_state.set_scroll, paw.view_state.set_zoom, paw.view_state.zoom, require("paw.view_state") | teal |
