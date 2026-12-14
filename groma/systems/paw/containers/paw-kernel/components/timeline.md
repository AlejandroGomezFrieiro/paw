---
type: C4 Component
title: Timeline
status: stable
groma:
  id: timeline
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/frontend/act/timeline.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/frontend/act/timeline.tl](../../../../../../runtime/lua/paw/frontend/act/timeline.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_list, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/frontend/act/timeline.tl](../../../../../../runtime/lua/paw/frontend/act/timeline.tl) | [runtime/lua/paw/frontend/core.tl](../../../../../../runtime/lua/paw/frontend/core.tl) | Invokes supplied callbacks: paw.frontend.core.act, require("paw.frontend.core") | teal |
| [runtime/lua/paw/frontend/act/timeline.tl](../../../../../../runtime/lua/paw/frontend/act/timeline.tl) | [runtime/lua/paw/frontend/host.tl](../../../../../../runtime/lua/paw/frontend/host.tl) | Invokes supplied callbacks: paw.frontend.host.paw, require("paw.frontend.host") | teal |
| [runtime/lua/paw/frontend/act/timeline.tl](../../../../../../runtime/lua/paw/frontend/act/timeline.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.step, require("paw.timegrid") | teal |
| [runtime/lua/paw/frontend/act/timeline.tl](../../../../../../runtime/lua/paw/frontend/act/timeline.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: require("paw.util") | teal |
