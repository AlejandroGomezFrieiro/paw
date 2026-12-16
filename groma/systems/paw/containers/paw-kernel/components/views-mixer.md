---
type: C4 Component
title: Mixer
status: stable
groma:
  id: views-mixer
  parent: paw-kernel
  code:
    - scanner: teal
      file: runtime/lua/paw/views/mixer.tl
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [crates/paw-core/src/api/mod.rs](../../../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.mixer_counts, paw.api.mixer_moved, paw.api.mixer_paint, paw.api.mixer_row, paw.api.mixer_row_copy, paw.api.mixer_row_forget, paw.api.mixer_row_set, paw.api.mixer_row_text, paw.api.part_get, require("paw.api") | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [crates/paw-core/src/api/screen.rs](../../../../../../crates/paw-core/src/api/screen.rs) | Invokes supplied callback: paw.api.str_width | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/cursor_focus.tl](../../../../../../runtime/lua/paw/cursor_focus.tl) | Invokes supplied callbacks: paw.cursor_focus.style, require("paw.cursor_focus") | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/cursor.tl](../../../../../../runtime/lua/paw/cursor.tl) | Invokes supplied callback: paw.cursor.part_id | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/draw.tl](../../../../../../runtime/lua/paw/draw.tl) | Invokes supplied callback: paw.draw.g | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/graph.tl](../../../../../../runtime/lua/paw/graph.tl) | Invokes supplied callbacks: paw.graph.head, paw.graph.project, require("paw.graph") | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/groups.tl](../../../../../../runtime/lua/paw/groups.tl) | Invokes supplied callbacks: paw.groups.folded, paw.groups.is_group, paw.groups.members, paw.groups.of, paw.groups.rows | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/roles.tl](../../../../../../runtime/lua/paw/roles.tl) | Invokes supplied callback: paw.roles.registry | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/scope.tl](../../../../../../runtime/lua/paw/scope.tl) | Invokes supplied callback: paw.scope.window | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/selection.tl](../../../../../../runtime/lua/paw/selection.tl) | Invokes supplied callbacks: paw.selection.each, paw.selection.get, paw.selection.stamp, require("paw.selection") | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/songmaster.tl](../../../../../../runtime/lua/paw/songmaster.tl) | Invokes supplied callbacks: paw.songmaster.id, paw.songmaster.is, require("paw.songmaster") | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/statusline.tl](../../../../../../runtime/lua/paw/statusline.tl) | Invokes supplied callbacks: paw.statusline, paw.statusline.winbar | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/theme.tl](../../../../../../runtime/lua/paw/theme.tl) | Invokes supplied callback: paw.theme.palette | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/ui.tl](../../../../../../runtime/lua/paw/ui.tl) | Invokes supplied callbacks: paw.ui.kernel_live, paw.ui.live_drawing, paw.ui.painting, paw.ui.scene_drawing, paw.ui.titlebar, paw.ui.view | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/util.tl](../../../../../../runtime/lua/paw/util.tl) | Invokes supplied callbacks: paw.util.fit, require("paw.util") | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/vca.tl](../../../../../../runtime/lua/paw/vca.tl) | Invokes supplied callback: paw.vca.is_vca | teal |
| [runtime/lua/paw/views/mixer.tl](../../../../../../runtime/lua/paw/views/mixer.tl) | [runtime/lua/paw/views/mixer_strip.tl](../../../../../../runtime/lua/paw/views/mixer_strip.tl) | Invokes supplied callbacks: paw.views.mixer_strip.draw, paw.views.mixer_strip.draw_lane, paw.views.mixer_strip.draws, paw.views.mixer_strip.fader_position, paw.views.mixer_strip.fader_row, paw.views.mixer_strip.fader_volume, paw.views.mixer_strip.mark_row, require("paw.views.mixer_strip") | teal |
