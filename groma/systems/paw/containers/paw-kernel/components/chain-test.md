---
type: C4 Component
title: Chain test
status: stable
groma:
  id: chain-test
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/chain_test.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.chain_apply, paw.api.chain_lint, paw.api.chain_meters | teal |
| [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callback: paw.api.render | teal |
| [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_add, paw.api.clip_remove, paw.api.part_add, paw.api.part_remove, require("paw.api") | teal |
| [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | [crates/paw-core/src/api/system.rs](../../../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callback: paw.api.env | teal |
| [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.settle | teal |
| [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | [crates/paw-core/src/fs_api.rs](../../../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callbacks: paw.api.fs_mkdir, paw.api.fs_remove, paw.api.fs_write | teal |
| [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | [crates/paw-core/src/tempo_api.rs](../../../../../../crates/paw-core/src/tempo_api.rs) | Invokes supplied callback: paw.api.tempo_beat | teal |
| [runtime/lua/paw/chain_test.tl](../../../../../../runtime/lua/paw/chain_test.tl) | [runtime/lua/paw/chain_lint.tl](../../../../../../runtime/lua/paw/chain_lint.tl) | Invokes supplied callbacks: paw.chain_lint.routes, require("paw.chain_lint") | teal |
