---
type: C4 Component
title: Init
status: stable
groma:
  id: comments-init
  parent: paw
  code:
    - scanner: teal
      file: extensions/comments/init.tl
    - scanner: teal
      file: extensions/comments/manifest.lua
      symbol: comments
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [extensions/comments/init.tl](../../../../extensions/comments/init.tl) | [runtime/lua/paw/command.tl](../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [extensions/comments/init.tl](../../../../extensions/comments/init.tl) | [runtime/lua/paw/contracts.tl](../../../../runtime/lua/paw/contracts.tl) | Invokes supplied callbacks: paw.contracts, paw.contracts.ClipHandle | teal |
| [extensions/comments/init.tl](../../../../extensions/comments/init.tl) | [runtime/lua/paw/cursor.tl](../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip | teal |
| [extensions/comments/init.tl](../../../../extensions/comments/init.tl) | [runtime/lua/paw/kinds.tl](../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callback: paw.kinds.define | teal |
| [extensions/comments/init.tl](../../../../extensions/comments/init.tl) | [runtime/lua/paw/messages.tl](../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/comments/init.tl](../../../../extensions/comments/init.tl) | [runtime/lua/paw/objects.tl](../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [extensions/comments/init.tl](../../../../extensions/comments/init.tl) | [runtime/lua/paw/ui.tl](../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.input | teal |
| [extensions/comments/manifest.lua](../../../../extensions/comments/manifest.lua) | [runtime/lua/paw/init.lua](../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: requires paw ^1.0 | teal |
