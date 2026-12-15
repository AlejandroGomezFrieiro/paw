---
type: C4 Component
title: Native
status: stable
groma:
  id: native
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/keymap/native.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.keymap_native, require("paw.api") | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.lens | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.kernel_may_take, paw.keymap.scopes, paw.keymap.view_scopes, require("paw.keymap") | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.current, require("paw.layout") | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | Invokes supplied callbacks: paw.motion.cell, require("paw.motion") | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callback: paw.scope.window | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | Invokes supplied callback: paw.statusline.winbar | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | Invokes supplied callbacks: paw.surface.shows, require("paw.surface") | teal |
| [runtime/lua/paw/keymap/native.tl](../../../../../../runtime/lua/paw/keymap/native.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.float, paw.ui.focused, paw.ui.grabber, paw.ui.hovered | teal |
