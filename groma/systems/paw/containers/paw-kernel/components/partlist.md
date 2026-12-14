---
type: C4 Component
title: Partlist
status: stable
groma:
  id: partlist
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/partlist.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.node_set, paw.api.part_get, paw.api.part_list, paw.api.part_move, paw.api.part_remove, paw.api.part_set | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callbacks: paw.api.tempo_bbt, paw.api.tempo_signature | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.set_beat | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/graph_text.tl](../../../../../../runtime/lua/paw/graph_text.tl) | Invokes supplied callback: require("paw.graph_text") | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callback: paw.graph.head | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.add, paw.groups.is_group, paw.groups.of, paw.groups.remove | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: paw.device_types | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks.add, paw.marks.held_seconds, paw.marks.held_text, paw.marks.list, paw.marks.move, paw.marks.remove, paw.marks.timeline, paw.marks.update | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.add_part, paw.objects.part, paw.objects.restore_part, paw.objects.time | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions.add, paw.regions.list, paw.regions.remove, paw.regions.set | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.contains, paw.scope.limits_parts, paw.scope.parts | teal |
| [runtime/lua/paw/views/partlist.lua](../../../../../../runtime/lua/paw/views/partlist.lua) | [runtime/lua/paw/textbuf.tl](../../../../../../runtime/lua/paw/textbuf.tl) | Invokes supplied callbacks: paw.textbuf.kind, paw.textbuf.open, paw.textbuf.same | teal |
