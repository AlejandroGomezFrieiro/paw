---
type: C4 Component
title: Track column example extension
status: stable
groma:
  id: columnplus-extension
  parent: paw-kernel
  code:
    - scanner: teal
      file: extensions/columnplus/init.tl
    - scanner: teal
      file: extensions/columnplus/manifest.lua
      symbol: columnplus
  group: Bundled extensions
  technology: Teal
description: Shows how to change the track column.
---

An example for configuration authors. Through paw.trackcolumn.add, it adds a color strip, clip counts, signs for takes and frozen tracks and other fold signs to the track column.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.part_get | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/contracts.tl](../../../../../../runtime/lua/paw/contracts.tl) | Invokes supplied callback: paw.contracts.ColumnCells | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.set_part | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.part_hue | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.changed, require("paw.events.kernel") | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/freeze.tl](../../../../../../runtime/lua/paw/freeze.tl) | Invokes supplied callback: paw.freeze.state | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, paw.options.opt | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/partcolumn.tl](../../../../../../runtime/lua/paw/partcolumn.tl) | Invokes supplied callbacks: paw.partcolumn.add, paw.partcolumn.components, paw.partcolumn.set, paw.partcolumn.shows, paw.partcolumn.sign | teal |
| [extensions/columnplus/init.tl](../../../../../../extensions/columnplus/init.tl) | [runtime/lua/paw/takes.tl](../../../../../../runtime/lua/paw/takes.tl) | Invokes supplied callback: paw.takes.count | teal |
| [extensions/columnplus/manifest.lua](../../../../../../extensions/columnplus/manifest.lua) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: requires paw ^1.0 | teal |
