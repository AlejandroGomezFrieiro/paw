---
type: C4 Component
title: Options
status: stable
groma:
  id: options
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/options.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.beat_columns_limits, require("paw.api") | teal |
| [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.env | teal |
| [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.hear, paw.events.on, paw.events.unhear, require("paw.events") | teal |
| [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.shallow_copy, require("paw.util") | teal |
| [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.columns, paw.view_state.set_columns, require("paw.view_state") | teal |
