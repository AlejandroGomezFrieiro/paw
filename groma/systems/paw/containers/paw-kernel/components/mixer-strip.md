---
type: C4 Component
title: Mixer strip
status: stable
groma:
  id: mixer-strip
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/mixer_strip.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callback: paw.api.chain_get | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, require("paw.api") | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.db_text, paw.draw.fader_position, paw.draw.g, paw.draw.part_colour, paw.draw.part_hue, paw.draw.part_peak | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.device_changed, paw.events.kernel.device_ready, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | Invokes supplied callback: paw.freeze.state | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.is_folder, paw.graph.role, paw.graph.sends_in, require("paw.graph") | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/head_kind.tl](../../../../../../runtime/lua/paw/head_kind.tl) | Invokes supplied callbacks: paw.head_kind.Flag, paw.head_kind.chip, paw.head_kind.flags, require("paw.head_kind") | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/nest.tl](../../../../../../runtime/lua/paw/nest.tl) | Invokes supplied callback: paw.nest.returns | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.watch, require("paw.options") | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.paint, paw.ui.scene_drawing | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.clamp, paw.util.fit, require("paw.util") | teal |
| [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | Invokes supplied callbacks: paw.vca.members, paw.vca.of | teal |
