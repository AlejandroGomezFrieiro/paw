---
type: C4 Component
title: Bounce
status: stable
groma:
  id: bounce
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/bounce.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/bounce.tl](../../../../../../runtime/lua/paw/bounce.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.clip_get, paw.api.clip_list, paw.api.clip_notes, paw.api.clip_remove, paw.api.clip_set, paw.api.clip_set_notes, paw.api.lane_add, paw.api.lane_list, paw.api.lane_points, paw.api.lane_set_shapes, paw.api.lane_shapes, paw.api.media_new_path, paw.api.part_add, paw.api.part_get, paw.api.part_list, paw.api.part_set, require("paw.api") | teal |
| [runtime/lua/paw/bounce.tl](../../../../../../runtime/lua/paw/bounce.tl) | [runtime/lua/paw/edit.tl](../../../../../../runtime/lua/paw/edit.tl) | Invokes supplied callbacks: paw.edit.arrange, require("paw.edit") | teal |
| [runtime/lua/paw/bounce.tl](../../../../../../runtime/lua/paw/bounce.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.sounding, require("paw.groups") | teal |
| [runtime/lua/paw/bounce.tl](../../../../../../runtime/lua/paw/bounce.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.part, require("paw.objects") | teal |
| [runtime/lua/paw/bounce.tl](../../../../../../runtime/lua/paw/bounce.tl) | [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | Invokes supplied callbacks: paw.render.render, require("paw.render") | teal |
| [runtime/lua/paw/bounce.tl](../../../../../../runtime/lua/paw/bounce.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.merge, paw.util.sorted_ids, require("paw.util") | teal |
