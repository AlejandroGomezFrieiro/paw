---
type: C4 Component
title: Songmaster
status: stable
groma:
  id: songmaster
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/songmaster.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
