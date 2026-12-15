---
type: C4 Component
title: Head kind
status: stable
groma:
  id: head-kind
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/head_kind.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, paw.api.part_list, require("paw.api") | teal |
| [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.g, paw.draw.pan_text | teal |
| [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.is_folder, paw.graph.lanes_feed, paw.graph.role, paw.graph.sends_in, require("paw.graph") | teal |
| [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callback: paw.groups.share | teal |
| [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.clip_lanes | teal |
| [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callbacks: paw.nest, paw.nest.returns | teal |
| [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | Invokes supplied callbacks: paw.vca.members, paw.vca.of | teal |
