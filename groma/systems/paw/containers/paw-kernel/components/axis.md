---
type: C4 Component
title: Axis
status: stable
groma:
  id: axis
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/axis.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/axis.tl](../../../../../../runtime/lua/paw/axis.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.fold_unview, paw.api.fold_view, require("paw.api") | teal |
