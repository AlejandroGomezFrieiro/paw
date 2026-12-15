---
type: C4 Component
title: Export
status: stable
groma:
  id: paw-export
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/export.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callbacks: paw.api.render_check, paw.api.render_formats | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_controls, paw.api.clip_get, paw.api.clip_list, paw.api.clip_notes, paw.api.clip_played, paw.api.device_get, paw.api.midi2_write, paw.api.part_get, paw.api.part_list, paw.api.project_get, require("paw.api") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw, paw.api.ui_size | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_mkdir | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callbacks: paw.commands.Arg, paw.commands.Args, paw.commands.Result, paw.commands.completers, paw.commands.define, paw.commands.exec, paw.commands.parse, require("paw.commands") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.clip | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.render_cancelled, paw.events.kernel.render_done, paw.events.kernel.render_failed, require("paw.events.kernel") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/ex.tl](../../../../../../runtime/lua/paw/ex.tl) | Invokes supplied callback: paw.ex.range | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/formats.tl](../../../../../../runtime/lua/paw/formats.tl) | Invokes supplied callbacks: paw.formats.export, paw.formats.for_path | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.is_group, paw.groups.members, paw.groups.of | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callbacks: paw.kinds.core, require("paw.kinds") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/midifile.tl](../../../../../../runtime/lua/paw/midifile.tl) | Invokes supplied callbacks: paw.midifile.export, paw.midifile.extensions, paw.midifile.lost_text, paw.midifile.waits_text | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callback: paw.nest.write | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, paw.options.render, require("paw.options") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions.find, paw.regions.label, paw.regions.walk | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | Invokes supplied callbacks: paw.render.Render, paw.render.batch, paw.render.cancel, paw.render.ranges, paw.render.render, paw.render.renders_dir, paw.render.tag_names, paw.render.tags, require("paw.render") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.contains, paw.scope.group, paw.scope.parts | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callback: paw.seats.fields | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | Invokes supplied callbacks: paw.store.find, paw.store.layers, paw.store.list, paw.store.provide, paw.store.write, require("paw.store") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | Invokes supplied callbacks: paw.templates.define, paw.templates.encode, paw.templates.entry, paw.templates.read, require("paw.templates") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.close, paw.ui.open, paw.ui.page, paw.ui.view | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, paw.util.merge, require("paw.util") | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | Invokes supplied callback: paw.vca.is_vca | teal |
| [runtime/lua/paw/export.tl](../../../../../../runtime/lua/paw/export.tl) | [runtime/lua/paw/views/files.lua](../../../../../../runtime/lua/paw/views/files.lua) | Invokes supplied callback: paw.views.files | teal |
