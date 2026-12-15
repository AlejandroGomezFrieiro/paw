---
type: C4 Component
title: Regions
status: stable
groma:
  id: regions
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/regions.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.project_get, paw.api.project_set, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.Context, paw.command.Result, paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.set_beat | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | Invokes supplied callbacks: paw.derived.node, require("paw.derived") | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks.list, paw.marks.move, require("paw.marks") | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.time, paw.objects.transport | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | Invokes supplied callback: paw.ruler.loop_text | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callback: paw.selection.extent | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.input | teal |
| [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.amount, require("paw.util") | teal |
