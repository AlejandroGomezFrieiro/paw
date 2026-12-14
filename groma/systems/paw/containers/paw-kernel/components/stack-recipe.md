---
type: C4 Component
title: Stack recipe
status: stable
groma:
  id: stack-recipe
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/stack_recipe.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [crates/paw-core/src/api/kinds.rs](../../../../../../crates/paw-core/src/api/kinds.rs) | Invokes supplied callbacks: paw.api.modifier_recipe, paw.api.modifier_recipe_read | teal |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.part_list | teal |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.clip_lanes | teal |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [runtime/lua/paw/qf.tl](../../../../../../runtime/lua/paw/qf.tl) | Invokes supplied callback: paw.qf.set | teal |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [runtime/lua/paw/textbuf.tl](../../../../../../runtime/lua/paw/textbuf.tl) | Invokes supplied callbacks: paw.textbuf.kind, paw.textbuf.open | teal |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.focused | teal |
| [runtime/lua/paw/views/stack_recipe.tl](../../../../../../runtime/lua/paw/views/stack_recipe.tl) | [runtime/lua/paw/views/stack.tl](../../../../../../runtime/lua/paw/views/stack.tl) | Invokes supplied callbacks: paw.views.stack.entries, paw.views.stack.here, paw.views.stack.name, paw.views.stack.owner, paw.views.stack.set, require("paw.views.stack") | teal |
