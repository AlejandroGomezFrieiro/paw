---
type: C4 Component
title: Marks
status: stable
groma:
  id: paw-marks
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/marks.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.nest_get, paw.api.nest_held_seconds, paw.api.nest_list, paw.api.nest_set, paw.api.project_get, paw.api.project_set, require("paw.api") | teal |
| [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.tempo_seconds | teal |
| [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | Invokes supplied callbacks: paw.motion.under, require("paw.motion") | teal |
| [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.time, require("paw.objects") | teal |
| [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.nest | teal |
| [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.tick, require("paw.timegrid") | teal |
