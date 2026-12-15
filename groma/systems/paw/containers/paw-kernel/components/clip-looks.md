---
type: C4 Component
title: Clip looks
status: stable
groma:
  id: clip-looks
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/clip_looks.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_controls, paw.api.clip_notes, paw.api.clip_peaks, require("paw.api") | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/axis.tl](../../../../../../runtime/lua/paw/axis.tl) | Invokes supplied callbacks: paw.axis.cell, require("paw.axis") | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.g, paw.draw.miniroll, paw.draw.mix, paw.draw.waveform | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changed, require("paw.events.kernel") | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callbacks: paw.kinds.define, require("paw.kinds") | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callbacks: paw.nest.content_key, paw.nest.letter, paw.nest.notes, paw.nest.places | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/plot.tl](../../../../../../runtime/lua/paw/plot.tl) | Invokes supplied callbacks: paw.plot.wave, paw.plot.wave_cells | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/stretch.lua](../../../../../../runtime/lua/paw/stretch.lua) | Invokes supplied callback: paw.stretch.sounding | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callbacks: paw.takes.content, paw.takes.peaks | teal |
| [runtime/lua/paw/views/clip_looks.tl](../../../../../../runtime/lua/paw/views/clip_looks.tl) | [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | Invokes supplied callback: require("paw.theme") | teal |
