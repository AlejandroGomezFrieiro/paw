---
type: C4 Component
title: Vca
status: stable
groma:
  id: vca
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/vca.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.node_set, paw.api.part_list, paw.api.part_remove, paw.api.wire_add, paw.api.wire_remove, require("paw.api") | teal |
| [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, paw.events.stamp, require("paw.events") | teal |
| [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.part_removed, require("paw.events.kernel") | teal |
| [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.head, paw.graph.part_of, paw.graph.role, paw.graph.vca_heads, require("paw.graph") | teal |
| [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.add_part | teal |
