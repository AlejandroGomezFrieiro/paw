---
type: C4 Component
title: Graph keys
status: stable
groma:
  id: graph-keys
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/graph_keys.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.run | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.part_id, paw.cursor.set_part | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.connect, paw.graph.disconnect, paw.graph.export, paw.graph.head, paw.graph.import, paw.graph.inserts, paw.graph.name, paw.graph.node, paw.graph.part, paw.graph.project, paw.graph.send_word, paw.graph.set, require("paw.graph") | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.fold, paw.groups.is_group, paw.groups.of | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.hint_key, paw.keymap.set | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callback: paw.layout.current | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/surface.tl](../../../../../../runtime/lua/paw/surface.tl) | Invokes supplied callback: paw.surface.changed | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focus, paw.ui.show | teal |
| [runtime/lua/paw/views/graph_keys.tl](../../../../../../runtime/lua/paw/views/graph_keys.tl) | [runtime/lua/paw/views/graph.tl](../../../../../../runtime/lua/paw/views/graph.tl) | Invokes supplied callbacks: paw.views.graph.close, paw.views.graph.open, paw.views.graph.view, require("paw.views.graph") | teal |
