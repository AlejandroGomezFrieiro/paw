---
type: C4 Component
title: External
status: stable
groma:
  id: paw-external
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/external.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/external.tl](../../../../../../runtime/lua/paw/external.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.project_changed_files, paw.api.project_keep_changes, paw.api.project_reload, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/external.tl](../../../../../../runtime/lua/paw/external.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/external.tl](../../../../../../runtime/lua/paw/external.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.files_changed, require("paw.events.kernel") | teal |
| [runtime/lua/paw/external.tl](../../../../../../runtime/lua/paw/external.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.on_next_key | teal |
| [runtime/lua/paw/external.tl](../../../../../../runtime/lua/paw/external.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/external.tl](../../../../../../runtime/lua/paw/external.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, require("paw.options") | teal |
| [runtime/lua/paw/external.tl](../../../../../../runtime/lua/paw/external.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.desktop_focus | teal |
