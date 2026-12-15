---
type: C4 Component
title: Changes
status: stable
groma:
  id: changes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/changes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/changes.tl](../../../../../../runtime/lua/paw/changes.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callback: require("paw.events.kernel") | teal |
| [runtime/lua/paw/changes.tl](../../../../../../runtime/lua/paw/changes.tl) | [runtime/lua/paw/types/consts.tl](../../../../../../runtime/lua/paw/types/consts.tl) | Invokes supplied callbacks: paw.types.consts.NO_ITEM, require("paw.types.consts") | teal |
