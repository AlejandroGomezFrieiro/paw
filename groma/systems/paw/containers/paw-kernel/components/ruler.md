---
type: C4 Component
title: Ruler
status: stable
groma:
  id: ruler
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/ruler.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.ruler_compose, paw.api.ruler_label_spans, paw.api.ruler_paint, paw.api.ruler_placed, paw.api.ruler_serial, require("paw.api") | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.beat | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/ext.lua](../../../../../../runtime/lua/paw/ext.lua) | Invokes supplied callback: paw.ext.caller | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/extmarks.tl](../../../../../../runtime/lua/paw/extmarks.tl) | Invokes supplied callbacks: paw.extmarks.copy, paw.extmarks.namespaces, paw.extmarks.of, paw.extmarks.within, require("paw.extmarks") | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.bar_offset, paw.scope.span | teal |
| [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, require("paw.util") | teal |
