---
type: C4 Component
title: Read
status: stable
groma:
  id: read
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/harmony/read.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/harmony/read.tl](../../../../../../runtime/lua/paw/harmony/read.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.harmony_chords_of, paw.api.harmony_keys_of, paw.api.harmony_qualities, require("paw.api") | teal |
