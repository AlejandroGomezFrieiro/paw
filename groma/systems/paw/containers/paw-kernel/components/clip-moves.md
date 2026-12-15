---
type: C4 Component
title: Clip moves
status: stable
groma:
  id: clip-moves
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/clip_moves.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/clip_moves.tl](../../../../../../runtime/lua/paw/clip_moves.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_control_changes, require("paw.api") | teal |
