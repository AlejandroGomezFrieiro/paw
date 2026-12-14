---
type: C4 Component
title: Cmdline
status: stable
groma:
  id: cmdline
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/cmdline.lua
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.cmdline_choose, paw.api.cmdline_close, paw.api.cmdline_complete, paw.api.cmdline_edit, paw.api.cmdline_matches_set, paw.api.cmdline_note, paw.api.cmdline_open, paw.api.cmdline_paste, paw.api.cmdline_set, paw.api.cmdline_settle, paw.api.cmdline_state, paw.api.cmdline_text, paw.api.cmdline_unselect, paw.api.cmdrow_set, paw.api.keys_held, paw.api.message_unread_error, paw.api.messages_read, paw.api.undo_label | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_cursor, paw.api.ui_redraw, paw.api.ui_redraw_line | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/cmdline.tl](../../../../../../runtime/lua/paw/cmdline.tl) | Invokes supplied callback: paw.cmdline.history | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/cmdwin.tl](../../../../../../runtime/lua/paw/cmdwin.tl) | Invokes supplied callback: require("paw.cmdwin") | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/commands.tl](../../../../../../runtime/lua/paw/commands.tl) | Invokes supplied callback: paw.commands.sync_names | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/help.tl](../../../../../../runtime/lua/paw/help.tl) | Invokes supplied callbacks: paw.help, paw.help.topic_of | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.first, paw.keymap.held, paw.keymap.human, paw.keymap.inserting, paw.keymap.mode, paw.keymap.set_mode | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/limit.tl](../../../../../../runtime/lua/paw/limit.tl) | Invokes supplied callback: paw.limit.full | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/mouse.tl](../../../../../../runtime/lua/paw/mouse.tl) | Invokes supplied callbacks: paw.mouse.overlays, paw.mouse.wheel | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.opt | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callback: paw.seats.keep | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.focused, paw.ui.grabber, paw.ui.keybar, paw.ui.live, paw.ui.message, paw.ui.view | teal |
| [runtime/lua/paw/views/cmdline.lua](../../../../../../runtime/lua/paw/views/cmdline.lua) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callback: paw.util.fit | teal |
