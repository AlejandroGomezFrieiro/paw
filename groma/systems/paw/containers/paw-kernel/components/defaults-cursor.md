---
type: C4 Component
title: Cursor
status: stable
groma:
  id: defaults-cursor
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/defaults/cursor.lua
      symbol: clip_edges
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: paw.api.clip_list | teal |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.move_part, paw.cursor.move_tick, paw.cursor.part, paw.cursor.set_beat, paw.cursor.set_part, paw.cursor.set_tick, paw.cursor.tick | teal |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callback: paw.groups.row_map | teal |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [runtime/lua/paw/motion.tl](../../../../../../runtime/lua/paw/motion.tl) | Invokes supplied callbacks: paw.motion.grid, paw.motion.object | teal |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.time, paw.objects.transport | teal |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope.parts, paw.scope.song_bar | teal |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [runtime/lua/paw/tempo.tl](../../../../../../runtime/lua/paw/tempo.tl) | Invokes supplied callback: paw.tempo.is_bar_line | teal |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.beat, paw.timegrid.tick | teal |
| [runtime/lua/paw/defaults/cursor.lua](../../../../../../runtime/lua/paw/defaults/cursor.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.clamp | teal |
