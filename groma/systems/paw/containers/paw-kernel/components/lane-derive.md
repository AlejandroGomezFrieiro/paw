---
type: C4 Component
title: Lane derive
status: stable
groma:
  id: lane-derive
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/lane_derive.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.part_graph_apply, paw.api.part_graph_text | teal |
| [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.clip_get, paw.api.clip_list, paw.api.clip_take_render, paw.api.clip_takes_set, paw.api.clips_hash, paw.api.lane_detach, paw.api.part_get, paw.api.part_list, require("paw.api") | teal |
| [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callbacks: paw.lanes.clip_lanes, require("paw.lanes") | teal |
| [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | Invokes supplied callbacks: paw.producers.get, paw.producers.start, require("paw.producers") | teal |
| [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes.content, paw.takes.freshness, paw.takes.of, paw.takes.provenance, require("paw.takes") | teal |
