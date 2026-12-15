---
type: C4 Component
title: Meta
status: stable
groma:
  id: meta
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/meta.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/meta.tl](../../../../../../runtime/lua/paw/meta.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.clip_notes, paw.api.part_get, paw.api.part_list, paw.api.project_files, paw.api.project_get, require("paw.api") | teal |
| [runtime/lua/paw/meta.tl](../../../../../../runtime/lua/paw/meta.tl) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callbacks: paw.kinds.builtin, paw.kinds.core, paw.kinds.define, paw.kinds.family, paw.kinds.mirror, paw.kinds.put, require("paw.kinds") | teal |
| [runtime/lua/paw/meta.tl](../../../../../../runtime/lua/paw/meta.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
