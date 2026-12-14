---
type: C4 Component
title: Default
status: stable
groma:
  id: default
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/heads/default.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/heads/default.tl](../../../../../../runtime/lua/paw/heads/default.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.beat | teal |
| [runtime/lua/paw/heads/default.tl](../../../../../../runtime/lua/paw/heads/default.tl) | [runtime/lua/paw/heads.tl](../../../../../../runtime/lua/paw/heads.tl) | Invokes supplied callback: require("paw.heads") | teal |
| [runtime/lua/paw/heads/default.tl](../../../../../../runtime/lua/paw/heads/default.tl) | [runtime/lua/paw/heads/pieces.tl](../../../../../../runtime/lua/paw/heads/pieces.tl) | Invokes supplied callback: require("paw.heads.pieces") | teal |
| [runtime/lua/paw/heads/default.tl](../../../../../../runtime/lua/paw/heads/default.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/heads/default.tl](../../../../../../runtime/lua/paw/heads/default.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.fit | teal |
