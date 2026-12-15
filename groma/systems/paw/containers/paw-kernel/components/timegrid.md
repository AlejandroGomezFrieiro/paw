---
type: C4 Component
title: Timegrid
status: stable
groma:
  id: timegrid
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/timegrid.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | [runtime/lua/paw/axis.tl](../../../../../../runtime/lua/paw/axis.tl) | Invokes supplied callbacks: paw.axis.new, require("paw.axis") | teal |
| [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.time, require("paw.objects") | teal |
| [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.checks, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | [runtime/lua/paw/types/consts.tl](../../../../../../runtime/lua/paw/types/consts.tl) | Invokes supplied callbacks: paw.types.consts.TPQ, require("paw.types.consts") | teal |
