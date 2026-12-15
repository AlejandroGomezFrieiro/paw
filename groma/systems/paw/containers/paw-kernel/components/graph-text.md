---
type: C4 Component
title: Graph text
status: stable
groma:
  id: graph-text
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/graph_text.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/graph_text.tl](../../../../../../runtime/lua/paw/graph_text.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.part_graph_apply, paw.api.part_graph_text | teal |
| [runtime/lua/paw/graph_text.tl](../../../../../../runtime/lua/paw/graph_text.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, paw.api.part_list | teal |
| [runtime/lua/paw/graph_text.tl](../../../../../../runtime/lua/paw/graph_text.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callback: paw.address.scheme | teal |
| [runtime/lua/paw/graph_text.tl](../../../../../../runtime/lua/paw/graph_text.tl) | [runtime/lua/paw/health.lua](../../../../../../runtime/lua/paw/health.lua) | Invokes supplied callback: paw.health.register | teal |
| [runtime/lua/paw/graph_text.tl](../../../../../../runtime/lua/paw/graph_text.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.master | teal |
| [runtime/lua/paw/graph_text.tl](../../../../../../runtime/lua/paw/graph_text.tl) | [runtime/lua/paw/qf.tl](../../../../../../runtime/lua/paw/qf.tl) | Invokes supplied callback: paw.qf.set | teal |
| [runtime/lua/paw/graph_text.tl](../../../../../../runtime/lua/paw/graph_text.tl) | [runtime/lua/paw/textbuf.tl](../../../../../../runtime/lua/paw/textbuf.tl) | Invokes supplied callbacks: paw.textbuf.kind, paw.textbuf.open | teal |
