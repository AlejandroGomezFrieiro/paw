# The status line

<!-- tags: statusline lualine paw.statusline -->

The status line has six sections, as lualine has in Neovim, where sections `a`,
`b` and `c` are on the left and `x`, `y` and `z` are at the right edge. Each section is a
list of components. `paw.statusline.setup` changes the sections that you
give it, and the other sections keep their defaults.

## The default line

| Section | Components |
| --- | --- |
| `a` | `mode` |
| `b` | (empty) |
| `c` | `macro`, `transport`, `clock`, `tempo`, `flags`, `render`, `diagnostics`, `qf`, `pointer`, `grid`, `selection`, `view` |
| `x` | `keys`, `workspace`, `scope`, `project`, `engine`, `cpu` |
| `y`, `z` | (empty) |

Each component has the narrowest screen that shows it, so the line does
not change its shape when the width changes by one column. paw shortens the
name of the project before it removes a component.

## Components

| Component | Shows |
| --- | --- |
| `mode` | The mode, and the view that has the keys: `NORMAL·mixer`. In insert mode, a view can name the kind of insert mode that it is in (`mode_name` in [Views](lua-views.md)), and the pill shows that name in place of `INSERT`: `STEP` for step input in the piano roll, `PUSH` and `REPITCH` in notation. While paw records, the pill reads `REC` on red in normal and insert mode. Under 80 columns the pill shows a short name, such as `NOR`, `INS` or `STP`, and no view. |
| `macro` | The register of a macro that paw records. |
| `transport` | The transport state and a place. While the song plays, records or counts in, the place is the playhead's, as in `▶ 30.2.50`. When the song stops in a view with time (the arrange view, the piano roll, the score, the curve editor, the audio clip view and the drum grid), it's the cursor's, as in `cur 29.1.00`. In a view with no time, such as the mixer or the devices view, it's the playhead's, as in `■ 1.1.00`. In a scope with time, the place is in the bars of the scope, and outside the time of the scope it's the place in the song with `@` before it: `@1.1.00`. |
| `clock` | The time of the place that `transport` shows. |
| `tempo` | The tempo, and the time signature at the playhead. |
| `flags` | What is on: `loop 3–5` (the bars of the playback loop, while looping is on), `click`, punch, count-in, `rec` (only where the mode pill does not read `REC`), `write`, and `edit q` while `paw.opt.quality` is `"edit"` (see [Edit quality](engine.md#edit-quality)). |
| `take` | The take that records. |
| `render` | The progress of a render. |
| `pack` | The progress of `:pack`: `packing song-pack 3/12 40%`, and from 100 columns how to stop it. |
| `rescan` | The progress of `:plugins.rescan` while it reads plugin files: `reading plugin files 3/12`, or `plugins 3/12` under 100 columns. |
| `work` | Work in the background and how far it is. When paw takes more than a second to read the chords of the song again after an edit, it shows `chords 40%`, and while `mixdiag` measures the mix it shows `measuring the song 40%`. An extension adds its own work with `paw.status.work:put(name, fn)`: `fn()` gives `{ label, fraction }`, or nil while the work doesn't run. |
| `diagnostics` | The count of diagnostics. |
| `qf` | The entries of the quickfix list: `qf E2 W5`, or `qf 3/7 E2 W5` after you go to one. |
| `pointer` | What is under the mouse pointer, and what a click there does. |
| `grid` | The grid. |
| `selection` | What a visual selection of the arrange view holds, the same in each visual mode: `bars 3–10 · 3 parts`, or `2 parts` for `V`. A selection that does not start and end on bar lines gives its two places, as in `3.2.00–4.1.00 · 1 part`. |
| `view` | The `status` of the view, buffer type or text buffer that has the keys. |
| `cursor` | The part and the clip under the cursor. |
| `buffer` | The text buffer that has the keys. |
| `keys` | The keys typed until now, as `3d` or `"a`. paw draws them itself on each frame, and the status line is the one place that shows them. |
| `workspace` | The name of the workspace that you are in: `mix` (see [Workspaces](windows.md#workspaces)). Nothing before you go to a workspace. |
| `scope` | The path of the scope of the window, without `Song`: `Strings`. In a scope with time, also the place of the cursor in its bars and in the bars of the song: `Bridge 3.2 @19.2`. |
| `project` | The name of the project, with an amber dot if it has changes that are not saved. |
| `engine` | The audio engine. |
| `cpu` | The load of the engine, and the dropouts, if there are any: `xrun 3`. |
| `midi` | Lights for a moment after MIDI comes in. |

## paw.statusline.setup

```lua
paw.statusline.setup({
  sections = {
    a = { "mode" },
    b = { "take" },
    c = { "transport", "clock", "tempo", "flags", "cursor", "grid" },
    x = { "midi", "keys" },
    y = { "engine", "cpu" },
    z = { "project" },
  },
  separators = { component = "│", section = "│" },   -- "" for a space
  theme = "default",                                 -- "mono", or a table of highlight groups
  views = { pianoroll = { sections = { c = { "cursor", "grid" } } } },
})
```

| Field | Effect |
| --- | --- |
| `sections` | The sections to change, by letter. |
| `separators` | `component` and `section`: the text between components and between sections. `""` gives a space. |
| `theme` | `"default"`, `"mono"` (one color for all modes), or a table of highlight groups: `mode = { n = "...", i = "..." }` for each mode, or by the name that the pill shows (`mode = { STEP = "..." }`), which comes before the group of the mode, a letter for each section (`c = "StatusDim"`), and `sep` for the separators. |
| `views` | Sections for the time that a view has the keys: `views = { mixer = { sections = { ... } } }`. |
| `inactive_sections` | Sections for the time that a float has the keys (a picker, help, the plan of a write). |
| `winbar` | Sections added to the title bar of the window that has the keys. |
| `inactive_winbar` | Sections added to the title bars of the other windows. |
| `tabline` | `{ sections = { z = { ... } }, always = true }`: sections at the right end of the row of tabs. With `always`, the row shows also with one tab. The graphical window does not show it yet. |

## Components

A component is one of the following:

- a name: `"tempo"`.
- a function, `function(ctx) return "text" end`. It returns nothing when it has nothing to show, or a string, or a list of `{ text, group }` pieces.
- a table with a name or a function first, and options after it:
  `{ "grid", min = 120 }`,
  `{ fn, rank = 2, style = "StatusDim", cond = function(ctx) return ... end, fmt = function(text) return text:upper() end }`.

| Option | Effect |
| --- | --- |
| `min` | The narrowest screen, in columns, that shows the component. |
| `rank` | When the line is too long, a component with a higher rank goes first. `0` never goes. |
| `style` | The highlight group of the text. |
| `cond` | A function. The component shows only when it gives `true`. |
| `fmt` | A function that changes the text. |
| `key` | A function. paw calls the component again only when the value of `key(ctx)` changes. The `project` component uses it. |
| `bind` | In place of a function, a value that paw reads and formats itself on each frame: `"transport"`, `"clock"`, `"tempo"`, `"cpu"`, `"engine"`, `"take"`, `"cursor"` or `"keys"`. |
| `update` | When paw calls the function again. `"events"`, the default, calls it each time the whole screen is drawn again, after a key, an edit or another change. `"stopped"` does the same, but never while the song plays: it keeps the text it gave before. `{ every = 250 }` also calls it at most every 250 milliseconds while something moves. The interval is from 1 millisecond to a day, and another value is an error. |

The options `key`, `bind` and `update` go on a component that `paw.status.component` adds. While the song plays, and for a moment after paw plays a note, the terminal draws the meters, the playhead and the status line again many times a second. paw draws the status line itself on those frames, with the values of `bind` as they are then and the text each function gave last. A function runs on those frames only with `update = { every = ms }`.

A component that still gives the old options `still` or `moves` gets a warning that names the option to give in its place.

The `transport`, `clock`, `tempo`, `take`, `cursor`, `keys`, `engine` and `cpu` components are values of `bind`. The `render`, `pack`, `rescan` and `work` components have `update = { every = 250 }`, and the `project` component has a `key`.

`ctx` holds the fields below.

| Field | Value |
| --- | --- |
| `width` | The width of the screen. |
| `mode` | The mode. |
| `view` | The view that has the keys. |
| `focused` | For a winbar: the window has the keys. |
| `g` | The characters, as `paw.draw.g`. |
| `transport`, `project`, `engine` | The tables of `paw.api.transport_get`, `project_get` and `engine_get`. paw reads them only when a component asks. |

## Functions

| Function | Effect |
| --- | --- |
| `paw.statusline.setup(opts)` | Changes the line (above). |
| `paw.status.component(name, spec)` | Adds a component that a configuration can name: `paw.status.component("pulse", { fn = function(ctx) return "♥" end, min = 90, rank = 6 })`. `paw.status.components` holds them by name. |
| `paw.statusline.reset()` | Gives back the default line. |
| `paw.statusline.mode_name(mode)` | The name of the mode as the pill shows it, and its short name: `"STEP", "STP"`. Without `mode`, the mode of the keys. The graphical window gets the same name as `modal.name`. |
| `paw.statusline.line(width)` | The line for a width. Its `errors` field lists the errors of components. An error does not show on the line. |

## In the graphical window

Until `setup` runs, the graphical window shows its own line, and after
`setup` the kernel sends the pieces of the line as `modal.statusline`
(`{ left, right }`, each a list of `{ text, group }`), and the window shows
them. See [The graphical frontend](window.md).
