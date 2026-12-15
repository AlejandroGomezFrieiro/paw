---
type: C4 Component
title: Param lane
status: stable
groma:
  id: param-lane
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/editor/param_lane.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/editor/param_lane.tl](../../../../../../runtime/lua/paw/editor/param_lane.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.lane_list, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/editor/param_lane.tl](../../../../../../runtime/lua/paw/editor/param_lane.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.encode, paw.address.part | teal |
| [runtime/lua/paw/editor/param_lane.tl](../../../../../../runtime/lua/paw/editor/param_lane.tl) | [runtime/lua/paw/curves.tl](../../../../../../runtime/lua/paw/curves.tl) | Invokes supplied callbacks: paw.curves, paw.curves.target, paw.curves.value_at | teal |
| [runtime/lua/paw/editor/param_lane.tl](../../../../../../runtime/lua/paw/editor/param_lane.tl) | [runtime/lua/paw/editor/controls.tl](../../../../../../runtime/lua/paw/editor/controls.tl) | Invokes supplied callbacks: paw.editor.controls.controls, paw.editor.controls.param_device, paw.editor.controls.singer, require("paw.editor.controls") | teal |
| [runtime/lua/paw/editor/param_lane.tl](../../../../../../runtime/lua/paw/editor/param_lane.tl) | [runtime/lua/paw/editor/lanes.tl](../../../../../../runtime/lua/paw/editor/lanes.tl) | Invokes supplied callbacks: paw.editor.lanes.define, paw.editor.lanes.id, require("paw.editor.lanes") | teal |
| [runtime/lua/paw/editor/param_lane.tl](../../../../../../runtime/lua/paw/editor/param_lane.tl) | [runtime/lua/paw/editor/velocity.tl](../../../../../../runtime/lua/paw/editor/velocity.tl) | Invokes supplied callbacks: paw.editor.velocity.bar, require("paw.editor.velocity") | teal |
| [runtime/lua/paw/editor/param_lane.tl](../../../../../../runtime/lua/paw/editor/param_lane.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/editor/param_lane.tl](../../../../../../runtime/lua/paw/editor/param_lane.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
