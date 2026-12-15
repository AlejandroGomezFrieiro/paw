---
type: C4 Component
title: Registers
status: stable
groma:
  id: registers
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/keymap/registers.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/keymap/registers.tl](../../../../../../runtime/lua/paw/keymap/registers.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.macro_keys, paw.api.macro_record, paw.api.macro_recording, paw.api.macro_stop, paw.api.macro_typed, paw.api.register_all, paw.api.register_get, paw.api.register_put, paw.api.register_set, require("paw.api") | teal |
| [runtime/lua/paw/keymap/registers.tl](../../../../../../runtime/lua/paw/keymap/registers.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/keymap/registers.tl](../../../../../../runtime/lua/paw/keymap/registers.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
