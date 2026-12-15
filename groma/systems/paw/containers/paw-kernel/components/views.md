---
type: C4 Component
title: Views
status: stable
groma:
  id: views
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/defaults/views.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: paw.api.project_get | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/canvas.tl](../../../../../../runtime/lua/paw/canvas.tl) | Invokes supplied callbacks: paw.canvas.dock, paw.canvas.focus, paw.canvas.open_view, paw.canvas.open_views | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.clip | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.step | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.find, paw.layout.homes, paw.layout.only, paw.layout.split | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.check, paw.options.opt, paw.options.spec | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.label, paw.timegrid.step | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.close, paw.ui.float, paw.ui.focus, paw.ui.focus_next, paw.ui.focused, paw.ui.hide, paw.ui.layout, paw.ui.show, paw.ui.toggle, paw.ui.views, paw.ui.visible | teal |
| [runtime/lua/paw/defaults/views.lua](../../../../../../runtime/lua/paw/defaults/views.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.clamp | teal |
