---
type: C4 Component
title: Voice
status: stable
groma:
  id: voice
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/harmony/voice.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/harmony/voice.tl](../../../../../../runtime/lua/paw/harmony/voice.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.shallow_copy, require("paw.util") | teal |
