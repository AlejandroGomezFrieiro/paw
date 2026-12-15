---
type: C4 Component
title: Freeze
status: stable
groma:
  id: paw-freeze
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/freeze.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.bake_render_wait, paw.api.clip_get, paw.api.freeze_apply, paw.api.freeze_played, paw.api.freeze_remove, paw.api.freeze_state, paw.api.part_list, paw.api.undo_checkpoint, paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: require("paw.command") | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.clip, paw.cursor.part_id | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changes, paw.events.kernel.clip_added, paw.events.kernel.clip_changed, paw.events.kernel.clip_removed, paw.events.kernel.device_added, paw.events.kernel.device_changed, paw.events.kernel.device_removed, paw.events.kernel.part_changed, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/freeze_block.tl](../../../../../../runtime/lua/paw/freeze_block.tl) | Invokes supplied callbacks: paw.freeze_block.ask, paw.freeze_block.frozen, paw.freeze_block.name, paw.freeze_block.words, require("paw.freeze_block") | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/producers.tl](../../../../../../runtime/lua/paw/producers.tl) | Invokes supplied callbacks: paw.producers.bake, paw.producers.cancel, paw.producers.define, require("paw.producers") | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.current, paw.scope.parts | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/types/consts.tl](../../../../../../runtime/lua/paw/types/consts.tl) | Invokes supplied callbacks: paw.types.consts.NO_ITEM, require("paw.types.consts") | teal |
| [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.input | teal |
