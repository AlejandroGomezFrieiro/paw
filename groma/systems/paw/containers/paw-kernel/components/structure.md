---
type: C4 Component
title: Structure
status: stable
groma:
  id: structure
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/structure.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/structure.tl](../../../../../../runtime/lua/paw/structure.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.clip_list, paw.api.part_list, require("paw.api") | teal |
| [runtime/lua/paw/structure.tl](../../../../../../runtime/lua/paw/structure.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.Context, paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/structure.tl](../../../../../../runtime/lua/paw/structure.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.beat, paw.cursor.clip, paw.cursor.part, paw.cursor.part_id, paw.cursor.set_beat, paw.cursor.set_part | teal |
| [runtime/lua/paw/structure.tl](../../../../../../runtime/lua/paw/structure.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.fold, paw.groups.folded, paw.groups.is_group, paw.groups.members, paw.groups.of, paw.groups.rows | teal |
| [runtime/lua/paw/structure.tl](../../../../../../runtime/lua/paw/structure.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.set, paw.keymap.textobject | teal |
| [runtime/lua/paw/structure.tl](../../../../../../runtime/lua/paw/structure.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/structure.tl](../../../../../../runtime/lua/paw/structure.tl) | [runtime/lua/paw/query.tl](../../../../../../runtime/lua/paw/query.tl) | Invokes supplied callbacks: paw.query.KINDS, paw.query.select | teal |
