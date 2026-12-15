---
type: C4 Component
title: Template keys
status: stable
groma:
  id: template-keys
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/template_keys.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.undo_label, require("paw.api") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: require("paw.command") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callbacks: paw.cursor.set_part, require("paw.cursor") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.group, paw.keymap.set, require("paw.keymap") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callbacks: paw.messages.notify, require("paw.messages") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callbacks: paw.objects.part, require("paw.objects") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/pick.tl](../../../../../../runtime/lua/paw/pick.tl) | Invokes supplied callbacks: paw.pick.open, require("paw.pick") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/store.tl](../../../../../../runtime/lua/paw/store.tl) | Invokes supplied callbacks: paw.store.read, paw.store.user_dir, require("paw.store") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/templates.tl](../../../../../../runtime/lua/paw/templates.tl) | Invokes supplied callbacks: paw.templates.absent_reason, paw.templates.definition, paw.templates.delete, paw.templates.encode, paw.templates.file_name, paw.templates.find, paw.templates.here, paw.templates.insert, paw.templates.instances, paw.templates.keep, paw.templates.kinds, paw.templates.link, paw.templates.list, paw.templates.pull, paw.templates.save, paw.templates.unlink, paw.templates.update, require("paw.templates") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.input, require("paw.ui") | teal |
| [runtime/lua/paw/template_keys.tl](../../../../../../runtime/lua/paw/template_keys.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.tilde, require("paw.util") | teal |
