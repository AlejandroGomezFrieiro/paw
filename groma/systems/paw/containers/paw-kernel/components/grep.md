---
type: C4 Component
title: Grep
status: stable
groma:
  id: grep
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/grep.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_get, paw.api.clip_words, paw.api.device_get, paw.api.part_list, paw.api.project_get, require("paw.api") | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.log, paw.api.real_ms | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/address.tl](../../../../../../runtime/lua/paw/address.tl) | Invokes supplied callbacks: paw.address.clip, paw.address.device, paw.address.mark, paw.address.note, paw.address.part, paw.address.project, paw.address.region, require("paw.address") | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.Context, paw.command.Result, paw.command.alias, paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/marks.tl](../../../../../../runtime/lua/paw/marks.tl) | Invokes supplied callback: paw.marks.list | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/music.tl](../../../../../../runtime/lua/paw/music.tl) | Invokes supplied callback: paw.music.name | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callback: paw.pick.match | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/qf.tl](../../../../../../runtime/lua/paw/qf.tl) | Invokes supplied callbacks: paw.qf.current, paw.qf.jump, paw.qf.loc_stack, paw.qf.set, paw.qf.stack | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | Invokes supplied callback: paw.query.articulations | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/regex.tl](../../../../../../runtime/lua/paw/regex.tl) | Invokes supplied callback: paw.regex.compile | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/regions.tl](../../../../../../runtime/lua/paw/regions.tl) | Invokes supplied callback: paw.regions.list | teal |
| [runtime/lua/paw/grep.tl](../../../../../../runtime/lua/paw/grep.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
