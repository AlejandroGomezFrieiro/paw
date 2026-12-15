---
type: C4 Component
title: Arrange mouse
status: stable
groma:
  id: views-arrange-mouse
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/arrange_mouse.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.beat_columns_limits, paw.api.clip_get, paw.api.clip_list, paw.api.lane_get, paw.api.lane_points, paw.api.part_get, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/axis.tl](../../../../../../runtime/lua/paw/axis.tl) | Invokes supplied callbacks: paw.axis.cell, paw.axis.new, require("paw.axis") | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.exec, paw.commands.run | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.set_part | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.clear_peak, paw.draw.g, paw.draw.part_colour, paw.draw.part_hue | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callbacks: paw.frontend.act, paw.frontend.lane_span | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.is_folder, paw.groups.rows, paw.groups.share | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | Invokes supplied callback: require("paw.heads") | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.mode | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.format | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks.get, paw.marks.label | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | Invokes supplied callbacks: paw.motion.pointer_by, paw.motion.pointer_edge, paw.motion.press, require("paw.motion") | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/mouse_menus.tl](../../../../../../runtime/lua/paw/mouse_menus.tl) | Invokes supplied callbacks: paw.mouse_menus.clip, paw.mouse_menus.lane, paw.mouse_menus.part, paw.mouse_menus.place, paw.mouse_menus.selection, paw.mouse_menus.takes, paw.mouse_menus.tempo_lane, paw.mouse_menus.tempo_mark, paw.mouse_menus.timeline, paw.mouse_menus.warp, require("paw.mouse_menus") | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/mouse.tl](../../../../../../runtime/lua/paw/mouse.tl) | Invokes supplied callbacks: paw.mouse.gesture, paw.mouse.grab, paw.mouse.has, paw.mouse.hint, paw.mouse.mode, paw.mouse.wheel | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/partcolumn.tl](../../../../../../runtime/lua/paw/partcolumn.tl) | Invokes supplied callback: paw.partcolumn.click | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions.find, paw.regions.label | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | Invokes supplied callback: paw.ruler.at | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.chosen, paw.selection.get, paw.selection.span, require("paw.selection") | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callback: paw.takes.comp | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callback: paw.tempo.at | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/tempolane.tl](../../../../../../runtime/lua/paw/tempolane.tl) | Invokes supplied callbacks: paw.tempolane.bpm, paw.tempolane.fraction, paw.tempolane.points | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.step, require("paw.timegrid") | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.menu, paw.ui.views | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.round | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | Invokes supplied callback: paw.vzoom.step | teal |
| [runtime/lua/paw/views/arrange_mouse.tl](../../../../../../runtime/lua/paw/views/arrange_mouse.tl) | [runtime/lua/paw/window_menus.tl](../../../../../../runtime/lua/paw/window_menus.tl) | Invokes supplied callback: require("paw.window_menus") | teal |
