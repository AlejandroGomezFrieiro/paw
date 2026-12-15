---
type: C4 Component
title: Velocity
status: stable
groma:
  id: velocity
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/editor/velocity.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/editor/velocity.tl](../../../../../../runtime/lua/paw/editor/velocity.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/editor/velocity.tl](../../../../../../runtime/lua/paw/editor/velocity.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.part_hue, require("paw.draw") | teal |
| [runtime/lua/paw/editor/velocity.tl](../../../../../../runtime/lua/paw/editor/velocity.tl) | [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | Invokes supplied callbacks: paw.editor.lanes.define, require("paw.editor.lanes") | teal |
| [runtime/lua/paw/editor/velocity.tl](../../../../../../runtime/lua/paw/editor/velocity.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
