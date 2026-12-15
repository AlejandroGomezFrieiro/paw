---
type: C4 Component
title: Arrange takes
status: stable
groma:
  id: arrange-takes
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/arrange_takes.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/arrange_takes.tl](../../../../../../runtime/lua/paw/views/arrange_takes.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/views/arrange_takes.tl](../../../../../../runtime/lua/paw/views/arrange_takes.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/views/arrange_takes.tl](../../../../../../runtime/lua/paw/views/arrange_takes.tl) | [runtime/lua/paw/axis.tl](../../../../../../runtime/lua/paw/axis.tl) | Invokes supplied callback: require("paw.axis") | teal |
| [runtime/lua/paw/views/arrange_takes.tl](../../../../../../runtime/lua/paw/views/arrange_takes.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.g, paw.draw.part_colour, paw.draw.part_hue | teal |
| [runtime/lua/paw/views/arrange_takes.tl](../../../../../../runtime/lua/paw/views/arrange_takes.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callback: paw.frontend.take_rows | teal |
| [runtime/lua/paw/views/arrange_takes.tl](../../../../../../runtime/lua/paw/views/arrange_takes.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callback: paw.takes.of | teal |
| [runtime/lua/paw/views/arrange_takes.tl](../../../../../../runtime/lua/paw/views/arrange_takes.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.fit | teal |
| [runtime/lua/paw/views/arrange_takes.tl](../../../../../../runtime/lua/paw/views/arrange_takes.tl) | [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | Invokes supplied callbacks: paw.views.arrange_part.cuts, paw.views.arrange_part.take_body, paw.views.arrange_part.waves, require("paw.views.arrange_part") | teal |
