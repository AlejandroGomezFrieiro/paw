---
type: C4 Component
title: Lane arm
status: stable
groma:
  id: lane-arm
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/lane_arm.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/lane_arm.tl](../../../../../../runtime/lua/paw/lane_arm.tl) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callback: paw.api.engine_get | teal |
| [runtime/lua/paw/lane_arm.tl](../../../../../../runtime/lua/paw/lane_arm.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.lane_set, paw.api.part_set, require("paw.api") | teal |
| [runtime/lua/paw/lane_arm.tl](../../../../../../runtime/lua/paw/lane_arm.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/lane_arm.tl](../../../../../../runtime/lua/paw/lane_arm.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.midi | teal |
