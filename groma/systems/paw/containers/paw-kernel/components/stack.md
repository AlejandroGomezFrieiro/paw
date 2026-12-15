---
type: C4 Component
title: Stack
status: stable
groma:
  id: stack
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/stack.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [crates/paw-core/src/api/kinds.rs](../../../../../../crates/paw-core/src/api/kinds.rs) | Invokes supplied callbacks: paw.api.kinds_list, paw.api.modifier_recipe, paw.api.modifier_recipe_read | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_render, paw.api.clip_set, paw.api.lane_set, require("paw.api") | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.clip, paw.cursor.part_id, paw.cursor.source | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.focused | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.getreg, paw.keymap.group, paw.keymap.operator, paw.keymap.set, paw.keymap.setreg | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.clip_lanes | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.current, paw.layout.set_previous | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callbacks: paw.modifiers.Stack, paw.modifiers.copy, paw.modifiers.describe, paw.modifiers.kinds, require("paw.modifiers") | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick.open | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.span, require("paw.selection") | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focus, paw.ui.focused, paw.ui.input, paw.ui.keybar, paw.ui.toggle, paw.ui.view, paw.ui.visible | teal |
| [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
