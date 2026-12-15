---
type: C4 Component
title: Eventlist
status: stable
groma:
  id: views-eventlist
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/eventlist.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/canvas.tl](../../../../../../runtime/lua/paw/canvas.tl) | Invokes supplied callback: paw.canvas.open_views | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/controls.lua](../../../../../../runtime/lua/paw/controls.lua) | Invokes supplied callbacks: paw.controls.add, paw.controls.cells, paw.controls.columns, paw.controls.edit, paw.controls.remove_row, paw.controls.rows | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.part_hue | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor.define, paw.editor.opened, require("paw.editor") | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, require("paw.events") | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.alternate, paw.layout.clip_named, paw.layout.close, paw.layout.current | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callback: paw.music.name | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.clip, paw.objects.time | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.count_words, paw.selection.last, paw.selection.objects, paw.selection.set_last, require("paw.selection") | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.tick, require("paw.timegrid") | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.close, paw.ui.edit, paw.ui.input, paw.ui.keybar, paw.ui.titlebar, paw.ui.view | teal |
| [runtime/lua/paw/views/eventlist.tl](../../../../../../runtime/lua/paw/views/eventlist.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
