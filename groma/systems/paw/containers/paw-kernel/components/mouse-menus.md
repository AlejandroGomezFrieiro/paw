---
type: C4 Component
title: Mouse menus
status: stable
groma:
  id: mouse-menus
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/mouse_menus.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/mouse_menus.tl](../../../../../../runtime/lua/paw/mouse_menus.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_notes, paw.api.lane_get, paw.api.part_get, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/mouse_menus.tl](../../../../../../runtime/lua/paw/mouse_menus.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
