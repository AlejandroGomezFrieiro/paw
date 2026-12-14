---
type: C4 Component
title: Lanes
status: stable
groma:
  id: editor-lanes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/editor/lanes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.g, require("paw.draw") | teal |
| [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
