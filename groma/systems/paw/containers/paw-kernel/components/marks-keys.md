---
type: C4 Component
title: Keys
status: stable
groma:
  id: marks-keys
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/marks/keys.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, paw.api.project_set, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.Context, paw.command.Result, paw.command.alias, paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.exec | teal |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.auto, paw.keymap.changes, paw.keymap.goto_mark, paw.keymap.grid, paw.keymap.hint_key, paw.keymap.jumps, paw.keymap.push_jump, paw.keymap.set_auto | teal |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks.at, paw.marks.delete, paw.marks.get, paw.marks.held_text, paw.marks.is_letter, paw.marks.label, paw.marks.list, paw.marks.move, paw.marks.next, paw.marks.prev, paw.marks.remove, paw.marks.set, paw.marks.timeline, paw.marks.update, require("paw.marks") | teal |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callbacks: paw.nest.get, paw.nest.show | teal |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/marks/keys.tl](../../../../../../runtime/lua/paw/marks/keys.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.input, paw.ui.page | teal |
