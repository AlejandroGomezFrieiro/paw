---
type: C4 Component
title: Ruler example extension
status: stable
groma:
  id: rulerplus-extension
  parent: paw-kernel
  code:
    - scanner: teal
      file: extensions/rulerplus/init.tl
    - scanner: teal
      file: extensions/rulerplus/manifest.lua
      symbol: rulerplus
  group: Bundled extensions
  technology: Teal
description: Shows how to change the bar labels of the ruler.
---

An example for configuration authors. Through paw.ruler.add, it adds phrase marks, the key, the chords and signed relative bars to the bar labels of the ruler.

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callbacks: paw.draw.bar_lines, paw.draw.grid_lines | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/extmarks.tl](../../../../../../runtime/lua/paw/extmarks.tl) | Invokes supplied callback: paw.extmarks.namespace | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/harmony.tl](../../../../../../runtime/lua/paw/harmony.tl) | Invokes supplied callbacks: paw.harmony.at, paw.harmony.key, paw.harmony.label, paw.harmony.pc_name | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callback: paw.keymap.set | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.changed, paw.options.define, paw.options.opt | teal |
| [extensions/rulerplus/init.tl](../../../../../../extensions/rulerplus/init.tl) | [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | Invokes supplied callbacks: paw.ruler.row, paw.ruler.set | teal |
| [extensions/rulerplus/manifest.lua](../../../../../../extensions/rulerplus/manifest.lua) | [runtime/lua/paw/init.lua](../../../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: requires paw ^1.0 | teal |
