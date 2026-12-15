---
type: C4 Component
title: Chain lint
status: stable
groma:
  id: chain-lint
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/chain_lint.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/chain_lint.tl](../../../../../../runtime/lua/paw/chain_lint.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.chain_lint, paw.api.part_graph_apply | teal |
| [runtime/lua/paw/chain_lint.tl](../../../../../../runtime/lua/paw/chain_lint.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/chain_lint.tl](../../../../../../runtime/lua/paw/chain_lint.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
