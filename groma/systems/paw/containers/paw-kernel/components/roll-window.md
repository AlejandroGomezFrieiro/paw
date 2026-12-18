---
type: C4 Component
title: Roll window
status: stable
groma:
  id: roll-window
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/roll_window.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/roll_window.tl](../../../../../../runtime/lua/paw/roll_window.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.pitch_map, require("paw.api") | teal |
| [runtime/lua/paw/roll_window.tl](../../../../../../runtime/lua/paw/roll_window.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/roll_window.tl](../../../../../../runtime/lua/paw/roll_window.tl) | [runtime/lua/paw/roll_rows.tl](../../../../../../runtime/lua/paw/roll_rows.tl) | Invokes supplied callbacks: paw.roll_rows.fit, paw.roll_rows.rows, require("paw.roll_rows") | teal |
| [runtime/lua/paw/roll_window.tl](../../../../../../runtime/lua/paw/roll_window.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.step_of, paw.timegrid.window, require("paw.timegrid") | teal |
| [runtime/lua/paw/roll_window.tl](../../../../../../runtime/lua/paw/roll_window.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.draws | teal |
| [runtime/lua/paw/roll_window.tl](../../../../../../runtime/lua/paw/roll_window.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, require("paw.util") | teal |
| [runtime/lua/paw/roll_window.tl](../../../../../../runtime/lua/paw/roll_window.tl) | [runtime/lua/paw/view_state.tl](../../../../../../runtime/lua/paw/view_state.tl) | Invokes supplied callbacks: paw.view_state.copy_roll, paw.view_state.forget_roll, paw.view_state.roll, paw.view_state.roll_folds, paw.view_state.set_roll, paw.view_state.set_roll_folds, require("paw.view_state") | teal |
| [runtime/lua/paw/roll_window.tl](../../../../../../runtime/lua/paw/roll_window.tl) | [runtime/lua/paw/vzoom.tl](../../../../../../runtime/lua/paw/vzoom.tl) | Invokes supplied callbacks: paw.vzoom.key_rows, paw.vzoom.window | teal |
