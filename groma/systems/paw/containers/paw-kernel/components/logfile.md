---
type: C4 Component
title: Logfile
status: stable
groma:
  id: logfile
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/logfile.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callback: paw.api.engine_get | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.device_types, require("paw.api") | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.ui_redraw | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.log, paw.api.log_dump, paw.api.log_files, paw.api.log_level, paw.api.log_level_check | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [runtime/lua/paw/command.tl](../../../../../../runtime/lua/paw/command.tl) | Invokes supplied callbacks: paw.command.define, require("paw.command") | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [runtime/lua/paw/layout.tl](../../../../../../runtime/lua/paw/layout.tl) | Invokes supplied callbacks: paw.layout.buf_create, paw.layout.current, paw.layout.show_in | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.Value, paw.options.changed, paw.options.list, paw.options.opt, paw.options.show, require("paw.options") | teal |
| [runtime/lua/paw/logfile.tl](../../../../../../runtime/lua/paw/logfile.tl) | [runtime/lua/paw/textbuf.tl](../../../../../../runtime/lua/paw/textbuf.tl) | Invokes supplied callbacks: paw.textbuf.here, paw.textbuf.kind, paw.textbuf.reload | teal |
