---
type: C4 Component
title: Surface
status: stable
groma:
  id: paw-surface
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/surface.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.surface_animate, paw.api.surface_changed, paw.api.surface_forget, paw.api.surface_make, paw.api.surface_pushed, paw.api.surface_set, paw.api.surface_window_closed, require("paw.api") | teal |
| [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.cpu_ms | teal |
| [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.windows, paw.layout.within | teal |
| [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callbacks: paw.limit.within, require("paw.limit") | teal |
| [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.arrange, paw.ui.views | teal |
