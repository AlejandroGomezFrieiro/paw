---
type: C4 Component
title: Harmony
status: stable
groma:
  id: harmony
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/harmony.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_get, paw.api.harmony_fresh, paw.api.harmony_is_drums, paw.api.harmony_notes, paw.api.harmony_reading, paw.api.harmony_reset, paw.api.harmony_revision, paw.api.part_get, paw.api.project_get, paw.api.project_set, require("paw.api") | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.emit, paw.events.event, paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changed, paw.events.kernel.project_loaded, require("paw.events.kernel") | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/harmony/read.tl](../../../../../../runtime/lua/paw/harmony/read.tl) | Invokes supplied callbacks: paw.harmony.read.ReadModule, paw.harmony.read.by_quality, paw.harmony.read.qualities, require("paw.harmony.read") | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/harmony/voice.tl](../../../../../../runtime/lua/paw/harmony/voice.tl) | Invokes supplied callbacks: paw.harmony.voice.VoiceModule, require("paw.harmony.voice") | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callback: paw.music.scales | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.define, paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callback: paw.regions.list | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/slices.tl](../../../../../../runtime/lua/paw/slices.tl) | Invokes supplied callbacks: paw.slices.job, paw.slices.run, require("paw.slices") | teal |
| [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, paw.util.shallow_copy, require("paw.util") | teal |
