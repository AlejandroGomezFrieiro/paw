---
type: C4 Component
title: Pianoroll lanes
status: stable
groma:
  id: pianoroll-lanes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/pianoroll_lanes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, require("paw.api") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/curves.tl](../../../../../../runtime/lua/paw/curves.tl) | Invokes supplied callbacks: paw.curves.target, paw.curves.value_at | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callback: paw.edit.roll | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | Invokes supplied callbacks: paw.editor.lanes.add, paw.editor.lanes.choices, paw.editor.lanes.find, paw.editor.lanes.focus, paw.editor.lanes.focused, paw.editor.lanes.hits, paw.editor.lanes.id, paw.editor.lanes.kind, paw.editor.lanes.label, paw.editor.lanes.name_text, paw.editor.lanes.next_of, paw.editor.lanes.paint, paw.editor.lanes.pictures, paw.editor.lanes.remove, paw.editor.lanes.replace, paw.editor.lanes.resize, paw.editor.lanes.step, require("paw.editor.lanes") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/editor/velocity.tl](../../../../../../runtime/lua/paw/editor/velocity.tl) | Invokes supplied callbacks: paw.editor.velocity.chosen_range, require("paw.editor.velocity") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/mouse.tl](../../../../../../runtime/lua/paw/mouse.tl) | Invokes supplied callbacks: paw.mouse.gesture, require("paw.mouse") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callback: paw.music.name | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick.open | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/roll_clips.tl](../../../../../../runtime/lua/paw/roll_clips.tl) | Invokes supplied callback: paw.roll_clips.notes | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.each, paw.selection.get, paw.selection.notes, paw.selection.span, require("paw.selection") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.tick, require("paw.timegrid") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.ask_value, paw.ui.can_picture, paw.ui.focused, paw.ui.keybar, paw.ui.views | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/views/pianoroll_strip.tl](../../../../../../runtime/lua/paw/views/pianoroll_strip.tl) | Invokes supplied callbacks: paw.views.pianoroll_strip.all_controls, paw.views.pianoroll_strip.curve_of, paw.views.pianoroll_strip.is_control, paw.views.pianoroll_strip.kernel_lane, require("paw.views.pianoroll_strip") | teal |
| [runtime/lua/paw/views/pianoroll_lanes.tl](../../../../../../runtime/lua/paw/views/pianoroll_lanes.tl) | [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | Invokes supplied callback: paw.vzoom.window | teal |
