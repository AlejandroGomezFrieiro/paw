---
type: C4 Component
title: Rack keys
status: stable
groma:
  id: rack-keys
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/rack_keys.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/rack_keys.tl](../../../../../../runtime/lua/paw/rack_keys.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callback: paw.api.chain_kinds | teal |
| [runtime/lua/paw/rack_keys.tl](../../../../../../runtime/lua/paw/rack_keys.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.device_set, paw.api.part_get, paw.api.part_list, require("paw.api") | teal |
