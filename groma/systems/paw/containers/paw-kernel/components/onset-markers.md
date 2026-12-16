---
type: C4 Component
title: Onset markers
status: stable
groma:
  id: onset-markers
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/onset_markers.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/onset_markers.tl](../../../../../../runtime/lua/paw/onset_markers.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_set, paw.api.clip_warp_add, require("paw.api") | teal |
| [runtime/lua/paw/onset_markers.tl](../../../../../../runtime/lua/paw/onset_markers.tl) | [crates/paw-core/src/measure/mod.rs](../../../../../../crates/paw-core/src/measure/mod.rs) | Invokes supplied callbacks: paw.api.measure_onsets, paw.api.measure_poll | teal |
| [runtime/lua/paw/onset_markers.tl](../../../../../../runtime/lua/paw/onset_markers.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callbacks: paw.messages.notify, require("paw.messages") | teal |
| [runtime/lua/paw/onset_markers.tl](../../../../../../runtime/lua/paw/onset_markers.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callbacks: paw.timers.cancel, paw.timers.every, require("paw.timers") | teal |
| [runtime/lua/paw/onset_markers.tl](../../../../../../runtime/lua/paw/onset_markers.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.merge, require("paw.util") | teal |
