---
type: C4 Component
title: Autosave
status: stable
groma:
  id: paw-autosave
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/autosave.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.part_get, paw.api.part_list, paw.api.process_started, paw.api.project_backup_failing, paw.api.project_backup_forget, paw.api.project_backup_list, paw.api.project_backup_queue, paw.api.project_backup_remove, paw.api.project_backup_wait, paw.api.project_get, paw.api.project_load, paw.api.project_recover, paw.api.trial_active, require("paw.api") | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.env, paw.api.read_dir | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.exit, paw.events.on, paw.events.startup, require("paw.events") | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changes, paw.events.kernel.project_loaded, paw.events.kernel.project_saved, paw.events.kernel.safety_copy_failed, paw.events.kernel.transport_record, require("paw.events.kernel") | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/fs.tl](../../../../../../runtime/lua/paw/fs.tl) | Invokes supplied callbacks: paw.fs.read, require("paw.fs") | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: paw.import_audio | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callbacks: paw.messages.notify, paw.messages.try, require("paw.messages") | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.parts, paw.objects.project | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callbacks: paw.timers.cancel, paw.timers.defer, require("paw.timers") | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.page | teal |
| [runtime/lua/paw/autosave.tl](../../../../../../runtime/lua/paw/autosave.tl) | [runtime/lua/paw/views/files.lua](../../../../../../runtime/lua/paw/views/files.lua) | Invokes supplied callback: paw.views.files | teal |
