---
type: C4 Component
title: Attr
status: stable
groma:
  id: attr
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/attr.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/attr.tl](../../../../../../runtime/lua/paw/attr.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.attr_describe, paw.api.attr_tag, paw.api.part_attr_delay, require("paw.api") | teal |
