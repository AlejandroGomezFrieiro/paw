---
type: C4 Component
title: Subjects
status: stable
groma:
  id: subjects
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/lsp/subjects.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callback: paw.api.engine_get | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_list, paw.api.device_get, paw.api.part_get, paw.api.part_list, paw.api.project_get, require("paw.api") | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.clip, paw.address.device, paw.address.parse, paw.address.part, paw.address.project, paw.address.render, paw.address.renders, require("paw.address") | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part_id | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/editor.tl](../../../../../../runtime/lua/paw/editor.tl) | Invokes supplied callbacks: paw.editor.clips, paw.editor.list, require("paw.editor") | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | Invokes supplied callback: paw.harmony.is_drums | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/lsp/document.tl](../../../../../../runtime/lua/paw/lsp/document.tl) | Invokes supplied callbacks: paw.lsp.document.build, paw.lsp.document.key_of, require("paw.lsp.document") | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks, paw.marks.list | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions, paw.regions.list | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callbacks: paw.seats, paw.seats.list, paw.seats.within | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callbacks: paw.tempo.points, paw.tempo.signatures | teal |
| [runtime/lua/paw/lsp/subjects.tl](../../../../../../runtime/lua/paw/lsp/subjects.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.views | teal |
