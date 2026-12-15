---
type: C4 Component
title: Template kinds
status: stable
groma:
  id: template-kinds
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/template_kinds.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [crates/paw-core/src/api/chain.rs](../../../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.chain_apply, paw.api.chain_get, paw.api.chain_lint, paw.api.chain_remove, paw.api.chain_split_add, paw.api.chain_text, paw.api.rack_apply, paw.api.rack_define, paw.api.rack_list, paw.api.rack_overrides, paw.api.rack_place, paw.api.rack_redefine, paw.api.rack_text, paw.api.rack_unlink | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.lane_add, paw.api.lane_get, paw.api.lane_points, paw.api.node_set, paw.api.part_get, paw.api.part_list, paw.api.project_get, paw.api.project_set, require("paw.api") | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callback: paw.api.log | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [runtime/lua/paw/chain.tl](../../../../../../runtime/lua/paw/chain.tl) | Invokes supplied callbacks: paw.chain.find, require("paw.chain") | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.head, require("paw.graph") | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.add, paw.groups.is_group, paw.groups.members, require("paw.groups") | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [runtime/lua/paw/kinds.tl](../../../../../../runtime/lua/paw/kinds.tl) | Invokes supplied callbacks: paw.kinds.core, require("paw.kinds") | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.lane, paw.objects.part, paw.objects.restore_part, require("paw.objects") | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [runtime/lua/paw/rack_keys.tl](../../../../../../runtime/lua/paw/rack_keys.tl) | Invokes supplied callbacks: paw.rack_keys.apply, paw.rack_keys.devices_of, paw.rack_keys.fill, paw.rack_keys.wanted, paw.rack_keys.with_key, paw.rack_keys.words, require("paw.rack_keys") | teal |
| [runtime/lua/paw/template_kinds.tl](../../../../../../runtime/lua/paw/template_kinds.tl) | [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | Invokes supplied callbacks: paw.templates.define, require("paw.templates") | teal |
