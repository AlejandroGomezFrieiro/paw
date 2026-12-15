---
type: C4 Component
title: Pianoroll description
status: stable
groma:
  id: pianoroll-description
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/pianoroll_description.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/pianoroll_description.tl](../../../../../../runtime/lua/paw/views/pianoroll_description.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.glyphs, require("paw.draw") | teal |
| [runtime/lua/paw/views/pianoroll_description.tl](../../../../../../runtime/lua/paw/views/pianoroll_description.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/views/pianoroll_description.tl](../../../../../../runtime/lua/paw/views/pianoroll_description.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/views/pianoroll_description.tl](../../../../../../runtime/lua/paw/views/pianoroll_description.tl) | [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | Invokes supplied callbacks: paw.theme.hues, require("paw.theme") | teal |
| [runtime/lua/paw/views/pianoroll_description.tl](../../../../../../runtime/lua/paw/views/pianoroll_description.tl) | [runtime/lua/paw/view.tl](../../../../../../runtime/lua/paw/view.tl) | Invokes supplied callbacks: paw.view.define, require("paw.view") | teal |
