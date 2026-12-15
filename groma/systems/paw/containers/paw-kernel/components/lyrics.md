---
type: C4 Component
title: Lyrics
status: stable
groma:
  id: lyrics
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/lyrics.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/lyrics.tl](../../../../../../runtime/lua/paw/lyrics.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_set, require("paw.api") | teal |
| [runtime/lua/paw/lyrics.tl](../../../../../../runtime/lua/paw/lyrics.tl) | [runtime/lua/paw/meta.tl](../../../../../../runtime/lua/paw/meta.tl) | Invokes supplied callbacks: paw.meta.define, require("paw.meta") | teal |
