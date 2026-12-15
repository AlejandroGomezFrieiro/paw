---
type: C4 Component
title: Annotation
status: stable
groma:
  id: paw-annotation
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/annotation.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/annotation.tl](../../../../../../runtime/lua/paw/annotation.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/annotation.tl](../../../../../../runtime/lua/paw/annotation.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/annotation.tl](../../../../../../runtime/lua/paw/annotation.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.device, paw.address.part, paw.address.within, require("paw.address") | teal |
| [runtime/lua/paw/annotation.tl](../../../../../../runtime/lua/paw/annotation.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/annotation.tl](../../../../../../runtime/lua/paw/annotation.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/annotation.tl](../../../../../../runtime/lua/paw/annotation.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.layer, paw.ui.views | teal |
| [runtime/lua/paw/annotation.tl](../../../../../../runtime/lua/paw/annotation.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, require("paw.util") | teal |
