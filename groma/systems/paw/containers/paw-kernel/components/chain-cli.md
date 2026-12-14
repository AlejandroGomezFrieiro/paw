---
type: C4 Component
title: Chain cli
status: stable
groma:
  id: chain-cli
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/chain_cli.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/chain_cli.tl](../../../../../../runtime/lua/paw/chain_cli.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.chain_apply, paw.api.chain_format, paw.api.chain_lint, paw.api.part_graph_apply, paw.api.part_graph_text | teal |
| [runtime/lua/paw/chain_cli.tl](../../../../../../runtime/lua/paw/chain_cli.tl) | [crates/paw-core/src/api/formats.rs](../../../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callbacks: paw.api.json_decode, paw.api.json_encode | teal |
| [runtime/lua/paw/chain_cli.tl](../../../../../../runtime/lua/paw/chain_cli.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.part_get, paw.api.part_list, paw.api.project_save, require("paw.api") | teal |
| [runtime/lua/paw/chain_cli.tl](../../../../../../runtime/lua/paw/chain_cli.tl) | [runtime/lua/paw/chain_lint.tl](../../../../../../runtime/lua/paw/chain_lint.tl) | Invokes supplied callbacks: paw.chain_lint.run, require("paw.chain_lint") | teal |
| [runtime/lua/paw/chain_cli.tl](../../../../../../runtime/lua/paw/chain_cli.tl) | [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | Invokes supplied callbacks: paw.chain_test.run, require("paw.chain_test") | teal |
