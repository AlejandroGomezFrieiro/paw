---
type: C4 Component
title: Marks
status: stable
groma:
  id: marks
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/keymap/marks.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/keymap/marks.tl](../../../../../../runtime/lua/paw/keymap/marks.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.jump_list, paw.api.jump_push, paw.api.jump_swap, paw.api.jump_walk, paw.api.jumps_all, paw.api.jumps_replace, paw.api.mark_auto, paw.api.mark_auto_set, paw.api.marks_auto, paw.api.marks_auto_replace, require("paw.api") | teal |
| [runtime/lua/paw/keymap/marks.tl](../../../../../../runtime/lua/paw/keymap/marks.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks, paw.marks.timeline | teal |
| [runtime/lua/paw/keymap/marks.tl](../../../../../../runtime/lua/paw/keymap/marks.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/keymap/marks.tl](../../../../../../runtime/lua/paw/keymap/marks.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.chain, paw.scope.current, paw.scope.levels_of, paw.scope.restore | teal |
| [runtime/lua/paw/keymap/marks.tl](../../../../../../runtime/lua/paw/keymap/marks.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.views | teal |
