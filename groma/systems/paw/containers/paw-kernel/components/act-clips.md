---
type: C4 Component
title: Clips
status: stable
groma:
  id: act-clips
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/frontend/act/clips.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.clip_controls, paw.api.clip_get, paw.api.clip_list, paw.api.clip_notes, paw.api.clip_set, paw.api.clip_set_controls, paw.api.clip_set_notes, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.now | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.exec, require("paw.commands") | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [runtime/lua/paw/frontend/core.tl](../../../../../../runtime/lua/paw/frontend/core.tl) | Invokes supplied callbacks: paw.frontend.core.act, paw.frontend.core.choose_set, paw.frontend.core.openers, paw.frontend.core.refresh, require("paw.frontend.core") | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [runtime/lua/paw/frontend/host.tl](../../../../../../runtime/lua/paw/frontend/host.tl) | Invokes supplied callbacks: paw.frontend.host.paw, paw.frontend.host.relative, require("paw.frontend.host") | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callbacks: paw.seats.keep, require("paw.seats") | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.chosen, paw.selection.get, paw.selection.objects, paw.selection.set, paw.selection.span, require("paw.selection") | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.step, require("paw.timegrid") | teal |
| [runtime/lua/paw/frontend/act/clips.tl](../../../../../../runtime/lua/paw/frontend/act/clips.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
