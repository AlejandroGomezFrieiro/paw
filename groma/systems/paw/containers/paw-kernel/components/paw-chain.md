---
type: C4 Component
title: Chain
status: stable
groma:
  id: paw-chain
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/chain.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.chain_apply, paw.api.chain_branch_add, paw.api.chain_get, paw.api.chain_kind_define, paw.api.chain_kinds, paw.api.chain_link, paw.api.chain_macro_add, paw.api.chain_meters, paw.api.chain_mod_bake, paw.api.chain_modulator_add, paw.api.chain_move, paw.api.chain_remove, paw.api.chain_set, paw.api.chain_tap, paw.api.chain_tap_sources, paw.api.chain_text, paw.api.chain_unwrap, paw.api.chain_wrap, paw.api.rack_define, paw.api.rack_list, paw.api.rack_overrides, paw.api.rack_place, paw.api.rack_set | teal |
| [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | [runtime/lua/paw/chain_lint.tl](../../../../../../runtime/lua/paw/chain_lint.tl) | Invokes supplied callbacks: paw.chain_lint.lint, require("paw.chain_lint") | teal |
| [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.owner, require("paw.registry") | teal |
