---
type: C4 Component
title: Clip kinds
status: stable
groma:
  id: clip-kinds
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/clip_kinds.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.clip_custom, paw.api.clip_get, paw.api.clip_list, paw.api.clip_set_custom, paw.api.cue_list, paw.api.part_list, paw.api.undo_label, paw.api.undo_pending, paw.api.undo_reset, require("paw.api") | teal |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.tempo_seconds | teal |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callbacks: paw.kinds.builtin, paw.kinds.core_clip, paw.kinds.family, paw.kinds.mirror, paw.kinds.put, paw.kinds.registry, paw.kinds.streams, require("paw.kinds") | teal |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callbacks: paw.limit.within, require("paw.limit") | teal |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.clip, require("paw.objects") | teal |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, require("paw.options") | teal |
| [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, paw.registry.waiting, require("paw.registry") | teal |
