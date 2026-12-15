---
type: C4 Component
title: Arrange part
status: stable
groma:
  id: arrange-part
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/arrange_part.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/axis.tl](../../../../../../runtime/lua/paw/axis.tl) | Invokes supplied callbacks: paw.axis.cell, require("paw.axis") | teal |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/clip_kinds.tl](../../../../../../runtime/lua/paw/clip_kinds.tl) | Invokes supplied callbacks: paw.clip_kinds.look, paw.clip_kinds.spec, require("paw.clip_kinds") | teal |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/frontend.tl](../../../../../../runtime/lua/paw/frontend.tl) | Invokes supplied callback: paw.frontend.content_key | teal |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/modifiers.tl](../../../../../../runtime/lua/paw/modifiers.tl) | Invokes supplied callbacks: paw.modifiers.label, require("paw.modifiers") | teal |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/stretch.lua](../../../../../../runtime/lua/paw/stretch.lua) | Invokes supplied callbacks: paw.stretch.badge, paw.stretch.repeats | teal |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callback: paw.takes.badge | teal |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.scene_drawing | teal |
| [runtime/lua/paw/views/arrange_part.tl](../../../../../../runtime/lua/paw/views/arrange_part.tl) | [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | Invokes supplied callbacks: paw.views.clip_looks.places_text, require("paw.views.clip_looks") | teal |
