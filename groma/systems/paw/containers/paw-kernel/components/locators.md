---
type: C4 Component
title: Locators
status: stable
groma:
  id: locators
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/locators.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/locators.tl](../../../../../../runtime/lua/paw/locators.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.nest_get, paw.api.part_list, require("paw.api") | teal |
| [runtime/lua/paw/locators.tl](../../../../../../runtime/lua/paw/locators.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/locators.tl](../../../../../../runtime/lua/paw/locators.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.clip, paw.address.device, paw.address.location, paw.address.param, paw.address.parse, paw.address.part, paw.address.part_of | teal |
| [runtime/lua/paw/locators.tl](../../../../../../runtime/lua/paw/locators.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip, paw.cursor.part_id, paw.cursor.set_beat, paw.cursor.set_part | teal |
| [runtime/lua/paw/locators.tl](../../../../../../runtime/lua/paw/locators.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callback: paw.scope.nest | teal |
| [runtime/lua/paw/locators.tl](../../../../../../runtime/lua/paw/locators.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/locators.tl](../../../../../../runtime/lua/paw/locators.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.locator, paw.ui.views | teal |
