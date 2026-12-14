---
type: C4 Component
title: Statusline
status: stable
groma:
  id: statusline
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/statusline.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [crates/paw-core/src/api/engine.rs](../../../../../../crates/paw-core/src/api/engine.rs) | Invokes supplied callbacks: paw.api.engine_get, paw.api.render_status | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.keys_held, paw.api.project_get, paw.api.status_answer, paw.api.status_format, paw.api.status_line, paw.api.status_set, paw.api.transport_playhead, require("paw.api") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callbacks: paw.api.str_width, paw.api.ui_redraw | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [crates/paw-core/src/api/timers.rs](../../../../../../crates/paw-core/src/api/timers.rs) | Invokes supplied callbacks: paw.api.log, paw.api.now | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.beat | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/derived.tl](../../../../../../runtime/lua/paw/derived.tl) | Invokes supplied callbacks: paw.derived.progress, require("paw.derived") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/diagnostic.tl](../../../../../../runtime/lua/paw/diagnostic.tl) | Invokes supplied callbacks: paw.diagnostic, paw.diagnostic.status | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/events.tl](../../../../../../runtime/lua/paw/events.tl) | Invokes supplied callbacks: paw.events.on, require("paw.events") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/events/kernel.tl](../../../../../../runtime/lua/paw/events/kernel.tl) | Invokes supplied callbacks: paw.events.kernel.midi_in, require("paw.events.kernel") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/folds.tl](../../../../../../runtime/lua/paw/folds.tl) | Invokes supplied callbacks: paw.folds, paw.folds.time_at | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/keymap.tl](../../../../../../runtime/lua/paw/keymap.tl) | Invokes supplied callbacks: paw.keymap.held, paw.keymap.recording, paw.keymap.shown_mode | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/messages.tl](../../../../../../runtime/lua/paw/messages.tl) | Invokes supplied callbacks: paw.messages.failure, paw.messages.notify, require("paw.messages") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/mouse.tl](../../../../../../runtime/lua/paw/mouse.tl) | Invokes supplied callback: paw.mouse.hint_text | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/objects.tl](../../../../../../runtime/lua/paw/objects.tl) | Invokes supplied callback: paw.objects.time | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/options.tl](../../../../../../runtime/lua/paw/options.tl) | Invokes supplied callbacks: paw.options.opt, require("paw.options") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/qf.tl](../../../../../../runtime/lua/paw/qf.tl) | Invokes supplied callbacks: paw.qf, paw.qf.status | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/registry.tl](../../../../../../runtime/lua/paw/registry.tl) | Invokes supplied callbacks: paw.registry.new, require("paw.registry") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/render.tl](../../../../../../runtime/lua/paw/render.tl) | Invokes supplied callback: paw.render.batch | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/ruler.tl](../../../../../../runtime/lua/paw/ruler.tl) | Invokes supplied callback: paw.ruler.bars_of | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callbacks: paw.scope, paw.scope.bar_offset, paw.scope.current, paw.scope.place, paw.scope.span, paw.scope.where | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/seats.tl](../../../../../../runtime/lua/paw/seats.tl) | Invokes supplied callbacks: paw.seats.current, require("paw.seats") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.chip, paw.selection.get, paw.selection.shape, paw.selection.span | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/textbuf.tl](../../../../../../runtime/lua/paw/textbuf.tl) | Invokes supplied callback: paw.textbuf.buf | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/timegrid.tl](../../../../../../runtime/lua/paw/timegrid.tl) | Invokes supplied callbacks: paw.timegrid.TPQ, paw.timegrid.label, paw.timegrid.note_text, require("paw.timegrid") | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/timers.tl](../../../../../../runtime/lua/paw/timers.tl) | Invokes supplied callback: paw.timers.defer | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.float, paw.ui.focused, paw.ui.transport, paw.ui.views | teal |
| [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, paw.util.merge, require("paw.util") | teal |
