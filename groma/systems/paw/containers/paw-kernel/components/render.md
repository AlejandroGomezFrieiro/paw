---
type: C4 Component
title: Render
status: stable
groma:
  id: render
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/render.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callbacks: paw.api.render, paw.api.render_cancel, paw.api.render_check, paw.api.render_start, paw.api.render_status | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_render, paw.api.clip_take_new, paw.api.clip_takes_set, paw.api.clips_hash, paw.api.project_get, paw.api.project_set, paw.api.transport_get, require("paw.api") | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.render_cancelled, paw.events.kernel.render_done, paw.events.kernel.render_failed, paw.events.kernel.render_progress, require("paw.events.kernel") | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/lane_derive.tl](../../../../../../runtime/lua/paw/lane_derive.tl) | Invokes supplied callbacks: paw.lane_derive.derive, paw.lane_derive.name, paw.lane_derive.part_of, paw.lane_derive.render_clip, paw.lane_derive.render_lane, paw.lane_derive.store_into, paw.lane_derive.wire, require("paw.lane_derive") | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | Invokes supplied callbacks: paw.producers.get, require("paw.producers") | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callback: paw.selection.extent | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes.of, paw.takes.select, require("paw.takes") | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.poke | teal |
| [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.expand_path, paw.util.shallow_copy, require("paw.util") | teal |
