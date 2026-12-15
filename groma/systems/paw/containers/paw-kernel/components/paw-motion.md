---
type: C4 Component
title: Motion
status: stable
groma:
  id: paw-motion
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/motion.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.tick, require("paw.cursor") | teal |
| [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.tick, paw.timegrid.window, require("paw.timegrid") | teal |
