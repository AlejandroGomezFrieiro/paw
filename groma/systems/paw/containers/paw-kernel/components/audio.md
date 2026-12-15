---
type: C4 Component
title: Audio
status: stable
groma:
  id: audio
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/audio.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callbacks: paw.api.audio_devices, paw.api.audio_use, paw.api.engine_get, paw.api.input_levels | teal |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_short, paw.api.input_device_short, paw.api.input_level, paw.api.part_get, paw.api.part_input_label, paw.api.part_set | teal |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.now | teal |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [runtime/lua/paw/lanes.tl](../../../../../../runtime/lua/paw/lanes.tl) | Invokes supplied callback: paw.lanes.clip_lanes | teal |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.midi, paw.objects.part | teal |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick | teal |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [runtime/lua/paw/reads.tl](../../../../../../runtime/lua/paw/reads.tl) | Invokes supplied callback: require("paw.reads") | teal |
| [runtime/lua/paw/audio.lua](../../../../../../runtime/lua/paw/audio.lua) | [runtime/lua/paw/routes.lua](../../../../../../runtime/lua/paw/routes.lua) | Invokes supplied callbacks: paw.routes.midi_out_form_order, paw.routes.midi_out_forms, paw.routes.midi_out_text | teal |
