---
type: C4 Component
title: Surface
status: stable
groma:
  id: defaults-surface
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/defaults/surface.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/defaults/surface.tl](../../../../../../runtime/lua/paw/defaults/surface.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.surface_act, require("paw.api") | teal |
| [runtime/lua/paw/defaults/surface.tl](../../../../../../runtime/lua/paw/defaults/surface.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.Context, paw.commands.define, require("paw.commands") | teal |
| [runtime/lua/paw/defaults/surface.tl](../../../../../../runtime/lua/paw/defaults/surface.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set | teal |
| [runtime/lua/paw/defaults/surface.tl](../../../../../../runtime/lua/paw/defaults/surface.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.current, require("paw.layout") | teal |
| [runtime/lua/paw/defaults/surface.tl](../../../../../../runtime/lua/paw/defaults/surface.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/defaults/surface.tl](../../../../../../runtime/lua/paw/defaults/surface.tl) | [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | Invokes supplied callbacks: paw.surface.ready, paw.surface.shows, require("paw.surface") | teal |
