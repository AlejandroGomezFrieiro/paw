---
type: C4 Component
title: Ruler builtin
status: stable
groma:
  id: ruler-builtin
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/ruler_builtin.tl
      symbol: M
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.project_get, require("paw.api") | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/extmarks.tl](../../../../../../runtime/lua/paw/extmarks.tl) | Invokes supplied callbacks: paw.extmarks.namespace, require("paw.extmarks") | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | Invokes supplied callbacks: paw.harmony.parse_key, paw.harmony.pc_name | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callbacks: paw.marks.kinds, paw.marks.label, paw.marks.list, paw.marks.timeline | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callbacks: paw.regions.label, paw.regions.walk | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | Invokes supplied callbacks: paw.ruler.bars_of, paw.ruler.loop_text, paw.ruler.row, require("paw.ruler") | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.bar_offset, paw.scope.origin, paw.scope.span | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callback: paw.tempo.marks | teal |
| [runtime/lua/paw/ruler_builtin.tl](../../../../../../runtime/lua/paw/ruler_builtin.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.transport | teal |
