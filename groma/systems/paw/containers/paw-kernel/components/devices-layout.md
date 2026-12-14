---
type: C4 Component
title: Devices layout
status: stable
groma:
  id: devices-layout
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/devices_layout.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/devices_layout.tl](../../../../../../runtime/lua/paw/views/devices_layout.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/views/devices_layout.tl](../../../../../../runtime/lua/paw/views/devices_layout.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/views/devices_layout.tl](../../../../../../runtime/lua/paw/views/devices_layout.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, require("paw.util") | teal |
