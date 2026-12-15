---
type: C4 Component
title: Chain templates
status: stable
groma:
  id: chain-templates
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/chain_templates.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/chain_templates.tl](../../../../../../runtime/lua/paw/chain_templates.tl) | [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | Invokes supplied callbacks: paw.store.provide, require("paw.store") | teal |
