---
type: C4 Component
title: Editor
status: stable
groma:
  id: paw-editor
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/editor.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_note_at, require("paw.api") | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.log | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.clip, paw.address.find_note, paw.address.location, paw.address.note, paw.address.parse, require("paw.address") | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.exec | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, require("paw.events") | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.current, paw.layout.find, paw.layout.show_in, paw.layout.windows | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.clip | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.get, require("paw.selection") | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.step_of, paw.timegrid.window, require("paw.timegrid") | teal |
| [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui, paw.ui.edit, paw.ui.focused, paw.ui.instance, paw.ui.instance_of, paw.ui.layout, paw.ui.locator, paw.ui.locators, paw.ui.views, paw.ui.visible | teal |
