---
type: C4 Component
title: Command
status: stable
groma:
  id: editor-command
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/editor/command.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/editor/command.tl](../../../../../../runtime/lua/paw/editor/command.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/editor/command.tl](../../../../../../runtime/lua/paw/editor/command.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.clip | teal |
| [runtime/lua/paw/editor/command.tl](../../../../../../runtime/lua/paw/editor/command.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor.default, paw.editor.focused, paw.editor.get, paw.editor.list, paw.editor.open, paw.editor.switch, require("paw.editor") | teal |
| [runtime/lua/paw/editor/command.tl](../../../../../../runtime/lua/paw/editor/command.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/editor/command.tl](../../../../../../runtime/lua/paw/editor/command.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
