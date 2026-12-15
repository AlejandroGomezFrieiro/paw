---
type: C4 Component
title: Theme
status: stable
groma:
  id: theme
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/theme.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callback: require("paw.api") | teal |
| [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_caps | teal |
| [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
