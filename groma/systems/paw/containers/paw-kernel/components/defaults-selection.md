---
type: C4 Component
title: Selection
status: stable
groma:
  id: defaults-selection
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/defaults/selection.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.Context, paw.commands.define, paw.commands.owner, paw.commands.run, require("paw.commands") | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callback: paw.editor.open | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callback: paw.frontend.choose_set | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.mode, paw.keymap.normal, paw.keymap.set, paw.keymap.set_mode, paw.keymap.visual_restore | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.clip | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | Invokes supplied callbacks: paw.query.KINDS, paw.query.field_names, paw.query.run, require("paw.query") | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/roll_clips.tl](../../../../../../runtime/lua/paw/roll_clips.tl) | Invokes supplied callback: paw.roll_clips.open | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.count_words, paw.selection.declared, paw.selection.describe, paw.selection.drop, paw.selection.exchange, paw.selection.get, paw.selection.keep, paw.selection.keep_primary, paw.selection.kinds, paw.selection.kinds_of, paw.selection.last, paw.selection.main, paw.selection.member_name, paw.selection.objects, paw.selection.remember, paw.selection.split, paw.selection.step, paw.selection.toggle, paw.selection.toggle_first, paw.selection.within, require("paw.selection") | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/structure.tl](../../../../../../runtime/lua/paw/structure.tl) | Invokes supplied callback: require("paw.structure") | teal |
| [runtime/lua/paw/defaults/selection.tl](../../../../../../runtime/lua/paw/defaults/selection.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.hover | teal |
