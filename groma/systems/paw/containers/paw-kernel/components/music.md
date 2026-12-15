---
type: C4 Component
title: Music
status: stable
groma:
  id: music
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/music.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | [runtime/lua/paw/types/consts.tl](../../../../../../runtime/lua/paw/types/consts.tl) | Invokes supplied callback: require("paw.types.consts") | teal |
