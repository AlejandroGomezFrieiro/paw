---
type: C4 Component
title: Ripple keys
status: stable
groma:
  id: ripple-keys
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/ripple_keys.tl
      symbol: M
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/ripple_keys.tl](../../../../../../runtime/lua/paw/ripple_keys.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: require("paw.command") | teal |
| [runtime/lua/paw/ripple_keys.tl](../../../../../../runtime/lua/paw/ripple_keys.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.set, require("paw.keymap") | teal |
| [runtime/lua/paw/ripple_keys.tl](../../../../../../runtime/lua/paw/ripple_keys.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callbacks: paw.messages.notify, require("paw.messages") | teal |
| [runtime/lua/paw/ripple_keys.tl](../../../../../../runtime/lua/paw/ripple_keys.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
