---
type: C4 Component
title: Media
status: stable
groma:
  id: media
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/media.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_collect, paw.api.clip_edit_add, paw.api.clip_edits, paw.api.clip_edits_clear, paw.api.clip_get, paw.api.clip_glue, paw.api.clip_job_apply, paw.api.clip_job_cancel, paw.api.clip_normalize, paw.api.clip_reverse, paw.api.media_collect, paw.api.media_list, paw.api.media_missing, paw.api.media_relink, paw.api.media_search, paw.api.media_store, paw.api.part_collect, paw.api.project_get, paw.api.undo_checkpoint, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.Context, paw.command.Result, paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.clip | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.chain_copied, paw.events.kernel.clip_copied, paw.events.kernel.clip_job, paw.events.kernel.part_copied, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callbacks: paw.pick.file, paw.pick.open | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.page | teal |
| [runtime/lua/paw/media.tl](../../../../../../runtime/lua/paw/media.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: require("paw.util") | teal |
