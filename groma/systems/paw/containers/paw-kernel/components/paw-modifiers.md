---
type: C4 Component
title: Modifiers
status: stable
groma:
  id: paw-modifiers
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/modifiers.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | [crates/paw-core/src/api/kinds.rs](../../../../../../crates/paw-core/src/api/kinds.rs) | Invokes supplied callbacks: paw.api.kinds_list, paw.api.modifier_words | teal |
| [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_played, paw.api.clip_played_note, require("paw.api") | teal |
| [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callbacks: paw.music.name, require("paw.music") | teal |
| [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.time, require("paw.objects") | teal |
