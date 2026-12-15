---
type: C4 Component
title: Freeze block
status: stable
groma:
  id: freeze-block
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/freeze_block.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/freeze_block.tl](../../../../../../runtime/lua/paw/freeze_block.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.freeze_played, paw.api.freeze_stale, paw.api.freeze_state, require("paw.api") | teal |
