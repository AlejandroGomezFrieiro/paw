---
type: C4 Component
title: Formats
status: stable
groma:
  id: formats
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/formats.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/formats.tl](../../../../../../runtime/lua/paw/formats.tl) | [runtime/lua/paw/help.tl](../../../../../../runtime/lua/paw/help.tl) | Invokes supplied callback: paw.help | teal |
| [runtime/lua/paw/formats.tl](../../../../../../runtime/lua/paw/formats.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/formats.tl](../../../../../../runtime/lua/paw/formats.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, paw.registry.registry, require("paw.registry") | teal |
| [runtime/lua/paw/formats.tl](../../../../../../runtime/lua/paw/formats.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.page | teal |
