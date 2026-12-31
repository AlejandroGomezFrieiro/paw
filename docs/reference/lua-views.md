# Views and buffers in Lua

The reference page describes how Lua draws on the screen, and it covers views, roles, buffer types, windows and tabs, text buffers, the pointer, curves, completion and the layers of the views. The terms window, buffer and tab have the meanings that [Windows, buffers and tabs](windows.md) gives under "Windows, buffers and tabs".

## `paw.ui.view`

A view is a table with a `render` function, and `render` draws into a buffer of cells. An error in a view shows in the place of the view, and the other views are not affected.

```lua
paw.ui.view("clock", {
  render = function(self, buf, ctx)
    buf:fill(0, 0, buf.width, buf.height, " ", "StatusLine")
    buf:text(1, 0, paw.time.format(paw.transport.position), { fg = "#ff9e64", bold = true })
  end,
  on_key = function(self, key) end,           -- keys with no mapping
  on_mouse = function(self, event) end,
})
paw.ui.dock("clock", { side = "top", size = 1 })
paw.ui.toggle("mixer")   paw.ui.focus("arrange")   paw.ui.open("help", { title = "Keys" })
paw.ui.input({ prompt = "Name: " }, function(text) end)
paw.ui.menu({ { label = "Rename", run = function() end }, "-", { label = "Delete", keys = "x", run = function() end } }, { x = 10, y = 4 })
paw.notify("message", "warn")
```

A view has the same fields in both frontends, and the graphical window shows a view of an extension with no code of its own. [Extensions](extensions.md) lists the fields for the graphical window (`title`, `window`, `paint`, `pointer`, `painted`).

| Field | Effect |
| --- | --- |
| `render(self, buf, ctx)` | draws the view in cells. It reads the state of the view and changes none of it |
| `settle(self, width, height, ctx)` | brings the state of the window in line with what the window can show, before each `render`, with the size of the window: a fit of the zoom to a new clip, or the scroll that keeps the cursor on screen. It's the one step of a draw that changes state |
| `stamp(self, ctx)` | a text of what `render` reads that no event tells, so that a window without the keyboard keeps its cells while the text stays the same (see [A stamp for each window](#a-stamp-for-each-window)) |
| `moved(self, buf, ctx)` | when only the cursor moved since the last whole frame and the window is the only one on the screen, with the keyboard: draw again on `buf` each part of the window that shows the cursor or depends on where it is, for example the marks of the ruler, the bands and the part column, and give true. Give false for a whole frame. The arrange view has it. |
| `operator_shown(self)` | true when the view draws something else while an operator such as `d` waits for its motion. Without it, paw draws only the status line and the command line after the operator key. |
| `mode_name(self)` | in insert mode, the name of the kind of insert mode that the view is in, such as `"STEP"`, and a short name for a screen under 80 columns, such as `"STP"`. The mode pill of the status line shows it in place of `INSERT`. Give nil for plain insert mode. Each seat has its own, so read the state of the seat that has the keys. When the variant changes, also draw again (`paw.frontend.refresh()` or `paw.api.ui_redraw()`), because the state that the graphical window gets is made again only after a redraw, a key or an edit. If the function fails, the pill shows `INSERT` and paw gives a warning once |
| `on_key(self, key)` | gets the keys that have no mapping |
| `takes_alt(self, key)` | true when `on_key` takes the Alt key `key`, such as `<A-d>`. Without it, the view gets `<Esc>` and then the key without Alt (see [The key rule](key-rule.md#an-alt-key-with-no-mapping)) |
| `on_mouse(self, event)` | gets the pointer (see [The pointer](#the-pointer)) |
| `gestures` | functions for the hit regions of roles (see [Roles](#roles)) |
| `grid` | the cursor of the view (see [Commands, keys and options](lua-commands.md#a-grid-for-a-view)) |
| `timed` | true when the view shows time: while the song stops, the status line shows the place of its cursor (`cur 29.1.00`), else the place of the playhead |
| `is_list` | true for a view that is a list or a page to read, and not a place where the user edits music. A list of changes to accept, or of the sections of the song, is a list too. A project that opens gives the keyboard to the window that had it, but when the view of that window is a list, another window gets it. A view without this field keeps the keyboard, and so does a view whose extension waits for its first use. It can be a function that gets the window, for a view that is a list in some of its windows. A buffer type has the field too, and a text buffer with `readonly` or `scratch` is a list without it |
| `status(self, line)` | the part of the status line for the view |
| `help` | the topic of `:help` for the key line of the view |
| `live_roles` | the roles that change while the song plays (see [Roles](#roles)) |
| `still` | true when nothing in the view changes while the song plays (see [Roles](#roles)) |
| `live_part` | true when all of the view changes while the song plays (see [Roles](#roles)) |
| `live_stamp(self, width)` | for a `live_part` view, a text of what it shows now, so that the terminal draws it again only when the text changes; for a `bar` view, a text of what it describes, so that paw asks `bar` again between whole frames only when the text changes (see [Roles](#roles)) |
| `bar(self, width)` | for a row along the bottom that paw draws itself, as the status line and the command line are: describes the row to paw and gives its kind, `"status"` or `"command"`, or nil to draw the view as any other (see [Roles](#roles)) |
| `live_values()` | values of its own for the live messages, by name (see [Roles](#roles)) |
| `moving(self)` | true while the view also shows something else that moves (see [Roles](#roles)) |
| `redraw_every` | the milliseconds between two scenes of a view that moves while the song plays |
| `scene_key(self)` | a string that says what the drawing of the view in a window shows, without the live values (see [Roles](#roles)) |
| `scene_roles` | the roles that a window must paint for `scene_key` (see [Roles](#roles)) |
| `caret` | the screen cell `{ x, y, w, h }` of the cursor at the last draw, or nil. The float of `K` opens under it, else at the top left of the window |
| `title_of(self)` | the title of its pane in the graphical window, for what the view shows now |
| `window_state` | the names of the fields of the view that each window has for itself (see [A state for each window](#a-state-for-each-window)) |
| `window_fresh` | the fields of `window_state` that a new window starts without, e.g., caches |
| `window_scroll` | the fields of `window_state` that are the scroll of the window, by side: `{ scroll = "left", top = "top" }`. paw keeps them for each window and seat, and a change sends `view.scrolled`. A field here always has a number |
| `window_kept` | the fields of `window_state` that paw keeps for each window and seat, with the functions that read and write them: `{ fields, get, set, copy, forget }`. No table of the window holds these fields. The piano roll keeps its clips, its cursor, its scroll and its look this way |
| `open_target(self, target)` | opens a thing by name in the window, for `:e view://target`. It returns false and a message when it cannot |
| `window_target(self)` | the name of what the window shows, for a saved layout. It gives nil when that thing is gone (undone or deleted) |
| `share` | the part of the room that the view keeps: `column`, `least` and `most`, fractions (see [Windows, buffers and tabs](windows.md#sizes)) |

### A state for each window

A view keeps its state in its own table, e.g., `self.clip_id`. Without `window_state`, the view shows in one window at a time, and with `window_state`, any number of windows show the view and each has its own values of those fields. Each window has its own table, which holds the fields of `window_state` and takes the other fields and the functions from the view. The view draws in a window with that table as `self`. The table of the view reads and writes the fields of `window_state` in the window that drew or acted last, so a key, the pointer or a command acts in that window, and the code of the view does not change. The view's table never holds those fields itself, so read them by name, not with `rawget` or `pairs`.

```lua
paw.ui.view("score", {
  clip_id = nil, beat = 0, cache = nil,
  window_state = { "clip_id", "beat", "cache" },
  window_fresh = { "cache" },
  open_target = function(self, target)
    local clip = paw.layout.clip_named(target)
    if not clip then return false, "no clip " .. target end
    self.clip_id, self.beat = clip.id, 0
  end,
  window_target = function(self)
    if self.clip_id and pcall(paw.api.clip_get, self.clip_id) then return self.clip_id end
  end,
  render = function(self, buf, ctx) end,
})
```

| Function | Effect |
| --- | --- |
| `paw.ui.instance(view)` | the table of a view with `window_state` in its window with the keyboard, else in the window that had it last. With no window, it gives the view |
| `paw.ui.instance_of(win)` | the table of the window `win`, for a view with `window_state` |
| `paw.layout.within(win, fn, ...)` | runs `fn` with the table of the view reading the window `win`, then the window before again |
| `paw.layout.bound(view)` | the window whose state the table of the view reads now |
| `paw.layout.clip_named(target)` | the clip of a number, an address or a name |
| `paw.layout.loose(view, from)` | a window in no tab, for a view in a window of its own of the graphical window, with the state of the window `from` to start |
| `paw.layout.hand_over(from, to)` | gives the state of the window `from` to the window `to` of the same view |
| `paw.layout.project_screen()` | the layouts that the project keeps: `{ default, seats }`, `seats` by the kind of seat |
| `paw.seats.kind(seat)` | the kind of a seat, `"window"` or `"terminal"`: the key of its layout in the project |

A command can act on a view from a different window, e.g., `Enter` on a clip in the arrange view, and it then acts in the window of that view that had the keyboard last. A view in a window of its own of the graphical window has a state of its own too, which starts from the state of the pane that it left. When the view returns to the main window, that pane takes its state.

### A stamp for each window

A view with `stamp(self, ctx)` gives a text of what its drawing reads, and paw keeps the cells of each of its windows under that text. On a later frame, a window that doesn't have the keyboard and has the same text gets its cells back, and paw doesn't call `render`. The playhead and the meters of the window still move. The window with the keyboard is always drawn, except while a menu is open and takes the keys from it.

```lua
stamp = function(self, ctx)
  return table.concat({ tostring(self.clip_id), self.beat, self.scroll, tostring(ctx.follower) }, " ")
end,
```

paw adds to the text what each window can read, so `stamp` gives only the rest:

| paw adds | Example |
| --- | --- |
| a number that changes with each event and each edit of the project (`paw.events.stamp()`) | a note, a fader, an option, the mode, the cursor of the arrange view, a chord that paw reads again |
| the transport | play, record, the playhead, the loop and the punch range |
| the place and the size of the window, its background, and its winbar | a window made larger |

What `stamp` gives is the state of the window that changes without an event, for example its cursor and its scroll, and what its drawing reads from other modules without an event. A change of a highlight group draws every window again. A window that shows pixels (`buf:surface`, `buf:strip`) is always drawn. A view without `stamp` is drawn on each frame.

A stamp that misses something shows an old picture. With `paw.opt.check_stamps`, paw draws each window anyway and logs each window that drew other cells with the same stamp. The test suite runs with it on, and a test fails on such a window. The arrange view, the piano roll and the mixer give a stamp.

### When a key draws the screen

A key draws the frame that its changes of state ask for, so the function of a key, of a command, of `on_key` or of `on_mouse` doesn't call `paw.api.ui_redraw()`. When nothing that the key changed asks for a frame, paw draws the whole screen after the key. A move of the cursor alone, such as `paw.cursor.move_tick` in normal mode, asks for the frame of the move, and paw then draws again only the parts that show the cursor (`moved`). If a key moves the cursor and also changes something else that the view shows, its function asks for the whole screen with `paw.api.ui_redraw()`.

A click, a drag, a turn of the wheel, a paste or a new size of the terminal always draws the whole screen, so `on_mouse` doesn't ask for a frame either. A command that runs from a key, from `:` or from `paw ctl cmd` ([Scripts and `paw ctl`](ctl.md)) draws the frame after it, and so does a command that a pad bound with `:learn` runs.

A change that comes from outside a key, such as a timer, an event of the kernel or the answer of a helper program, asks for its frame itself with `paw.api.ui_redraw()`. A function that runs a command from a timer or an event asks for the frame after the command.

### A surface of boxes

A view that a description cannot give, for example the staff of a score or the cards of a graph, draws a surface. A surface is a list of nodes, as a scene has, and a list of boxes: the things that the cursor and the pointer can reach. paw keeps the last surface of each window, scrolls it, and draws it with no call into Lua.

A view gives its surface in one of two ways:

- A maker, the field `surface` of the view, gives the surface of one window. paw calls it for the first frame of a window, when the size of the window changes, and after `paw.surface.changed(view)`.
- `paw.surface.set(view, surface)` gives one surface to each window of the view.

```lua
paw.ui.view("staff", {
  surface = function(self, ctx)
    return { size = { 40, 3 }, root = { "note" }, nodes = {
      { k = "note", t = "run", text = "C4", r = { 0, 1, 2, 1 } },
    }, boxes = { { id = 1, kind = "note", rect = { 0, 1, 2, 1 }, info = "C4, a quarter" } } }
  end,
})
```

`ctx` gives the number of the window (`window`) and its size in cells (`width`, `height`). When a maker fails, or a surface is too large, the window keeps the last good surface and shows the error in its top row. `paw.surface.set` gives the error to the caller.

A node can name a highlight group with `hl`, for example `{ k = "title", t = "run", text = "Bass", r = { 0, 0, 4, 1 }, hl = "Title" }`. The node then takes the style of the group, and its own style `s` goes over it. The `info` slot takes `hl` too. paw finds the style of the group each time it draws the surface, so a new theme, a `paw.api.hl_set` or the terminal colors show at the next frame with no new surface.

The field `focus` of a surface names the box where the cursor of a window goes when the window has no cursor yet, or when the box of its cursor is gone. A cursor whose box is still there stays on it.

In a window of a surface, these keys move the cursor over the boxes:

| Keys | Command | What it does |
| --- | --- | --- |
| `j`, `k`, `h`, `l` | `box.down`, `box.up`, `box.left`, `box.right` | The nearest box in that direction, in the column or the row of the cursor first |
| `w`, `b` | `box.next`, `box.prev` | The next or the previous box in the order of the page |
| `0`, `$` | `box.line_start`, `box.line_end` | The first or the last box of the row |
| `^`, `e` | `box.path_start`, `box.path_end` | Along the links to the start or the end |
| `gg`, `G` | `box.first`, `box.last` | The first or the last box, or box N with a count |
| `K` | `box.info` | Shows the `info` of the box |
| `Esc` | `surface.clear` | Clears the selection and the hover |
| `Ctrl-e`, `Ctrl-y`, `Ctrl-d`, `Ctrl-u` | `surface.scroll` | Scrolls by a row or by half a page |

Each motion takes `kind=` to go only to the boxes of some kinds, for example `box.next kind=note` or `box.next kind=note|rest`. `box.follow`, `box.back`, `box.path_start` and `box.path_end` also take `link=` to use only the links of one kind, and `before=` to end the walk before a box of some kinds: the walk does not go onto it.

A walk along links goes to the end of a link with the nearest row first, then in the order of the links. A box with no row, as a label, has the row of the box that it leads to. With `link=`, a path motion with no link to go on stays where it is. The keys are in the scope `surface`. A key that the view maps in its own scope wins.

`box.down` and `box.up` look first at the boxes that overlap the cursor across, that is the boxes in the column of the cursor, and go to the nearest of them. When no box is there, they go to the nearest box below or above. `box.left` and `box.right` do the same with the row of the cursor.

Some commands over the boxes have no key of their own:

| Command | What it does |
| --- | --- |
| `box.follow` | Goes along a link from the box of the cursor, for example `box.follow link=audio` |
| `box.back` | Goes back along a link to the box of the cursor |
| `box.at` | Goes to the box at a beat on the row of the cursor, for example `box.at beat=4` |

Two more functions change what a view shows:

| Function | What it does |
| --- | --- |
| `paw.surface.forget(view)` | Takes the surfaces of the view away: what `paw.surface.set` gave, and what its maker gave each window |
| `paw.api.surface_select(window, ids)` | Shows the boxes `ids` of the window as selected |

#### The mouse over a surface

paw takes the mouse over a window of a surface itself, with no Lua code, in the way the table shows:

| Event | What it does |
| --- | --- |
| The wheel | Scrolls the window by three rows or three columns |
| A move | Puts the hover on the box under the pointer |
| A press on a box | Puts the cursor on the box. A window without the keyboard gets it. |
| A press off the boxes | Goes to Lua, as in a window of another view |

A view with `on_box(self, id, event)` hears each press on a box, after paw puts the cursor there. It also hears each move of a drag that starts on a box, with no `id` when the pointer is off the boxes. `event.kind` is `down` or `drag`, and `event.x` and `event.y` give the cell of the screen.

A view with `on_mouse` takes each event of the mouse over its windows itself, as a view without a surface does.

To see each event of the mouse, also the ones that paw takes, listen for the event `mouse` with `paw.on("mouse", fn)`. It gives the seat, `kind`, `button`, `x`, `y` and `mods`.

#### Animations over a surface

A view can draw something that moves over its surface, for example a playhead or a meter, with `paw.surface.animate(view, { fps = n })`. paw then calls `animate(self, ctx)` of the view for each window of it on the screen, at most `n` times a second and never more often than `paw.opt.fps`. `ctx` is the same as for the maker, with `ctx.t`, the time of the frame in milliseconds. `animate` gives a list of nodes, as in a surface, and paw draws them over the surface, in cells of the window. `fps = 0` stops the animation.

paw keeps an animation from slowing the program down:

| Case | What paw does |
| --- | --- |
| A window that no cell of the screen shows | Calls no `animate` for it |
| A call that takes more than `paw.opt.animate_ms` of processor time | Draws nothing new for that frame |
| Three such calls in thirty frames | Stops the animation, with a message |
| A call that takes more than four times `paw.opt.animate_ms`, or an error | Stops the animation at once, with a message |

`paw.surface.animate` gives `false` and a message when `paw.opt.lua_limit` is `0`, because then nothing could stop a call that does not return. A frame that runs while `paw.opt.lua_limit` is `0` stops the animation with a message.

### Pictures

Where the terminal shows pictures, a view can keep a rectangle of its buffer for pixels under its cells, and it draws cells there only when it cannot show pixels.

```lua
local pictured = buf:strip(0, 1, buf.width, buf.height - 1, { key = "level", under = true,
  draw = function(g, px) paw.plot.curve(g, px, { points = points, from = 0, pixels_per_beat = 4 * px.cell.w }) end })
if not pictured then draw_it_in_cells() end
```

A picture of pixels (a frame of a video, a spectrogram) shows with `buf:image(x, y, w, h, key)`, and where there are no pictures, paw writes it in half blocks. `buf:strip`, `buf:surface`, `buf:image` and `paw.plot` are in [Pictures in the terminal](pictures.md).

## Roles

<a id="roles"></a>A view is written one time, and every frontend shows it, so the terminal draws its cells and the graphical window draws the same layout in its own font.

A control (a fader, a switch, a button) is a role. The view marks the role over a rectangle, with props that say what the role shows, and the terminal draws the cells of the role while the graphical window paints it as a widget.

The pointer works through hit regions. A press, a move or the wheel on a region goes to the gesture of the view for its `kind`. The terminal gives whole cells and the graphical window gives fractions of a cell (`e.fine`), and the same function gets both.

```lua
paw.ui.role("hit", {                                -- a role of an extension
  props = { velocity = "number 0..127" },
  cells = function(buf, p) buf:text(0, 0, p.velocity > 90 and "█" or "▄", "Title") end,
})
paw.ui.view("pads", {
  render = function(self, buf, ctx)
    buf:mark("hit", 2, 1, 2, 1, { velocity = 100, hit = { kind = "pad", n = 1 } })
    buf:mark("fader", 6, 1, 3, 8, { at = 0.7, zero = 0.8, hit = { kind = "level" } })
    buf:mark("meter", 10, 1, 2, 8, { levels = { l, r }, bind = "meter:" .. part })
    buf:mark("button", 0, 9, 6, 1, { text = "play", hit = { cmd = "play" } })
    buf:hit(0, 0, buf.width, 1, { kind = "title", hint = "the pads" })
    local left, right = buf:columns({ 12, "*" }, 1)   -- buffers side by side
  end,
  gestures = {
    pad = function(self, e)                           -- e.hit, e.rect, e.x, e.y, e.kind, e.button
      if e.kind == "down" then paw.mouse.grab(e, { drag = function(d) end, up = function(u) end }) end
    end,
  },
})
```

The widget roles are in this table.

| Role | Props |
| --- | --- |
| `label` | `text`, `align`, `font` (`sans` or `title` in the window), `capital`, `strike` |
| `button` | `text`, `on`, `menu`, `quiet`, `icon` (the window shows the icon in place of the glyph) |
| `switch` | `letter`, `on`, `style`, `tone` |
| `knob` | `value`, -1 to 1 |
| `fader` | `at` and `zero`, 0 to 1 along its travel |
| `meter` | `levels`, `hold`, `clipped` |
| `peak` | `hold`, `clipped`: the loudest recent level, in dB |
| `chip` | `text`, `style`, `color` |
| `param` | `fraction` (0 to 1), `text` (the value), `bar` (the columns of the slider), `centred`, `steps` |
| `power` | `on`: a device's power chip |
| `band` | `off`: the heading of a group of rows, a band in the window and nothing in cells |
| `selection` | `member`: a range of the set of visual mode, `"member"` or `"primary"`. The terminal lights its cells in `Visual` or `VisualPrimary`, and the window paints a fill |

- `style` is how the terminal draws the role, `tone` is a color of the palette of the graphical window, by name, and `label` is the name of the role for a screen reader.
- The action of a hit region can be `keys` to type or `cmd` to run, in place of a gesture, and `hint` is what the status line shows for the region.
- A gesture that returns false gives the event to `on_mouse`.
- `paw.ui.roles` is the registry of the roles (`paw.ui.roles:get("fader")` gives one with its props), and the mixer (`runtime/lua/paw/views/mixer.tl`, a column each from `runtime/lua/paw/views/mixer_strip.tl`) is made of roles.
- `view.live_roles` names the bound roles that change while the song plays, e.g., `{ "meter", "peak" }` in the mixer. If those are the only parts that change, and the graphical window paints them all, the window gets only the live values and no new scenes. The piano roll names `{ "playhead" }`, and the terminal also draws only these roles again while the song plays, not the whole view.
- A view with `still = true` shows nothing that changes while the song plays, e.g., the command line. A view with `live_part = true` is drawn again whole, as one part. paw draws the status line and the command line itself, with no Lua, from what their `bar` described at the last whole frame. While Lua draws a view on the screen on each frame, paw asks `bar` again only when the `live_stamp` of the row changes, for example when you type the first key of a mapping. A view with none of `live_roles`, `still` and `live_part` makes the terminal draw the whole screen for each frame while the song plays.
- The terminal draws a bound role again only when its value changes, so a playhead keeps its cells while the song is stopped. A role can also give `stamp(buf, props)`, a text of what its cells show for these props, and then the terminal draws it again only when the text changes. The meter of the arrange view uses it, because a falling level changes a cell only now and then, and so does the playhead, which changes a cell only when it moves to another column. A `live_part` view can give `live_stamp(self, width)` in the same way.
- While the song plays, paw draws a frame of what moves with no Lua at all when the live parts on the screen are the rows that paw draws (the status line and the command line), and each view on the screen is `still` or has `live_roles`, with no `moving`.
- A view can add values of its own to the live messages, because `view.live_values()` returns a table and each of its fields goes into the message under its name. The devices view sends `params`, the parameters that lanes move, for its `param` roles bound to `param:<device>:<key>`.
- `view:moving()` returns true while the view shows something else that moves, such as the gain reduction of a compressor, and the window then gets new scenes while the song plays. `view.redraw_every` is the time between the scenes, in milliseconds (30 by default, and 100 for the devices view).
- `view:scene_key()` returns a string that says what the drawing of the view in a window shows, other than what the live values move. While the song plays, the window gets a new scene of the view only when the key changes. Notation gives the system of the playhead, and the session view gives the cells that the slots that play fill. `view.scene_roles` names the roles that the window must paint, e.g., `{ "playhead" }`.
- A view that paints (`view:paint`) can put roles over its picture. When the context of the paint has `marks`, the view adds `{ role, x, y, w, h, props }` to it, in pixels, and Notation puts its playhead there, bound to `position`, with `segments`, which are the pieces of its systems as `{ from, to, x0, x1, top, bottom }`, in beats and pixels.
- A view whose title row has buttons of its own has `titled = true`, and a window then gives it no title of its own.
- A `button` with `menu` opens a menu (it shows a caret).

### Planes

A plane is a rectangle with a domain of its own on each axis, e.g., beats along and pitches up, or time down for a tracker. A mark in a plane has its place in the domain, not in cells.

- The terminal shows a mark on the cells that its edges round to.
- The graphical window paints the mark at its place, between cells.
- A press on the plane, or on a mark in it, comes with `e.at`, which is the place in the domain.

```lua
local roll = buf:plane(5, 2, buf.width - 5, 20, {
  key = "roll", hit = { kind = "grid" },                        -- its empty part is a hit region
  x = { domain = "beat", from = scroll, per = zoom },           -- `per` cells a beat, `from` at its left edge
  y = { domain = "pitch", from = top + 1, per = -1 },           -- a row a pitch, up
})
roll:mark("note", 1.5, 60, 0.5, 1, { label = "C4", style = "Title", color = "#e0a050", hit = { kind = "note", n = 1 } })
roll:hit(4, 60, 1, 1, { kind = "here" })
local x, y, w, h = roll:cells(1.5, 60, 0.5, 1)                  -- where the terminal shows it
```

The grid of the piano roll is a plane. Its notes are `note` roles on it,
with the props `label`, `style`, `color`, `velocity`, `selected`, `member`,
`cursor`, `pending`, `ghost`, `late` and `dropped`. Beside it are the roles `keyboard`, `playhead`
(bound to `position`) and `scrollbar`.

A thing in the set of visual mode has the prop `member`: `"member"`, or
`"primary"` for the primary member of a set of more than one. A `note` and a `clip` have it. The
terminal draws a member in the highlight group `Visual` and the primary
member in `VisualPrimary`. A window marks them from the prop, so a view
that draws things of a set gives each of them the prop and the style. A range of the set (a stretch of time, a block, whole parts or
pitches) is a `selection` role over its cells, with the same prop.

## Buffer types

A view is a buffer type with one buffer, and without `window_state` it shows in one window at a time. `paw.buftype` makes a type that has a buffer for each target, and any number of windows can show each buffer.

```lua
paw.buftype("notes", {
  create = function(target, buf) return { text = "notes on " .. target } end,  -- the state of the buffer
  render = function(win, canvas, ctx)        -- ctx.buf is the buffer, win.state the state of the window
    canvas:text(0, 0, ctx.buf.state.text, ctx.focused and "Title" or "Normal")
  end,
  on_key = function(win, key) end,           -- keys with no mapping
  takes_alt = function(win, key) end,        -- true for an Alt key that on_key takes
  on_mouse = function(win, event) end,
  title = function(buf) return "Notes" end,
  -- For `timebind`: the beat at the left edge, columns per beat, beats shown.
  time = { get = function(win) end, set = function(win, left, zoom) end },
  claims = function(name) end,               -- true when `:vs <name>` names one of its targets
  window = function() end,                   -- the window to draw when no tab has one (for a graphical frontend)
})
paw.keymap.set("x", function() end, { view = "notes" })   -- keys of its windows
```

`:vs notes://verse` then shows the buffer `notes://verse`.

A buffer type can do all that a view does, for each window. It can have a cursor that the keymap moves, and keys, motions, text objects and operators of its own, and it can give the text of `K` and its part of the status line. Counts, visual mode, operators, marks and `.` then work in its windows.

```lua
paw.buftype("tally", {
  create = function(target) return { marks = {} } end,
  render = function(win, canvas, ctx) canvas:text(0, 0, #ctx.buf.state.marks .. " marks") end,
  grid = function(win)                       -- the cursor of this window, as the grid of a view
    return { get = function() return 0, win.state.col or 0 end,
             set = function(_, col) win.state.col = math.max(0, col) end,
             step = function() return 1 end }
  end,
  keymaps = { ["<localleader>m"] = { function(ctx) table.insert(ctx.buf.state.marks, ctx.win.state.col) end, desc = "Mark" } },
  motions = { ["]t"] = function(ctx) ctx.win.state.col = (ctx.win.state.col or 0) + 4 end },
  textobjects = { it = function(ctx) return { kind = "char", r0 = 0, r1 = 0, c0 = ctx.win.state.col, c1 = ctx.win.state.col + 2 } end },
  operators = { ["g!"] = function(region, ctx) end },
  describe = function(win) return { only = true, title = "Tally", "at " .. (win.state.col or 0) } end,  -- K
  status = function(win, ctx) return "tally@" .. (win.state.col or 0) end,  -- the `view` component of the status line
  paint = function(win, g, ctx) end, pointer = function(win, e) end,          -- pixels, in the graphical window
})
```

`keymaps`, `motions`, `textobjects` and `operators` each map keys to one of these:

- A function, which gets `ctx.win` and `ctx.buf`.
- A command line.
- `{ fn, desc = ..., mode = ... }`, with the options of `paw.keymap.set`.

`paw.layout.powers(scope, def)` maps the same four tables for any scope of
keys.

### Buffers, windows and tabs

| Module | Functions |
| --- | --- |
| `paw.buf` | `list()`, `get(name)`, `create(type, target)`, `delete(name)`, `current()`, `of(win)` |
| `paw.win` | `current()`, `list()` (the windows of the tab on the screen, each with `id`, `view`, `opts`, `state`), `split({ vertical, view })`, `close(win)`, `only()`, `show(win, name)`, `enter(win)`, `resize(win, "height" or "width", n, relative)`, `equalize()`, `maximize()`, `option(win, name, value)` |
| `paw.tab` | `list()`, `current()`, `new(name, buffer)`, `go(i)`, `close(i)`, `move(i, to)` |
| `paw.layout` | `capture()` gives the tabs and windows as plain data. `restore(data)` makes them again |
| `paw.layouts` | `paw.layouts.name = {...}` names a layout for `:layout name` and `:workspace name` |

The events are `win.enter`, `win.leave`, `win.closed`, `win.resized`, `buf.enter`,
`buf.leave`, `tab.enter` and `view.focused` (see [Events](events.md)).

A view keeps a window of its own size and time with `view:time_axis()` and `view:set_time_axis(left, zoom)`, as the arrange view and the piano roll do, and `ctx.follower` draws a window that follows another window.

## Text buffers

`paw.textbuf.kind` adds a list that you edit as text, as `paw://parts` is (see "Lists edited as text" in [Lists edited as text](lists-edited-as-text.md)). First, the kind reads the project into items. Second, it writes each item as cells. Third, it reads a line back into fields. Fourth, it turns the differences into a plan.

The text core does the edits, the hidden ids, the comparison, the float that shows the plan, and the one undo step that applies the plan.

```lua
paw.textbuf.kind("clips", {
  pattern = "^paw://part/(%d+)/clips$",   -- the names it takes. The captures are ctx.args
  title = function(ctx) return "Clips of part " .. ctx.args[1] end,
  read = function(ctx)                      -- one item for each line, each with an id
    local out = {}
    for i, clip in ipairs(paw.api.clip_list(paw.api.part_list()[tonumber(ctx.args[1])])) do
      out[i] = { id = clip.id, clip = clip }
    end
    return out
  end,
  format = function(item)                   -- the cells, in columns two spaces apart
    return { paw.textbuf.quote(item.clip.name), "at " .. item.clip.start }
  end,
  parse = function(text)                    -- the fields of a line, or nil and the problem
    local cells = paw.textbuf.cells(text)
    local at = cells[2] and tonumber(cells[2].text:match("^at (%S+)$"))
    if not at then return nil, "a clip is a name and `at` a beat" end
    return { name = paw.textbuf.unquote(cells[1].text), start = at }
  end,
  plan = function(changes, ctx)             -- steps: { text, run(state) }, or an error
    local steps = {}
    for _, e in ipairs(changes.changed) do
      steps[#steps + 1] = { text = "move " .. e.fields.name .. " to " .. e.fields.start,
        run = function() paw.api.clip_set(e.id, "start", e.fields.start) end }
    end
    for _, d in ipairs(changes.deleted) do
      steps[#steps + 1] = { text = "delete " .. d.base.name, run = function() paw.api.clip_remove(d.id) end }
    end
    return steps
  end,
  keywords = { at = true },                 -- words drawn dim before a value. `if` skips them
  open = function(ctx, line, text) end,     -- Enter on a line
  parent = function(ctx) return "paw://parts" end,  -- `-`
})
```

`:e paw://part/1/clips` then shows the list.

The fields of `changes`:

| Field | Each entry |
| --- | --- |
| `changed` | `id`, `fields`, `base` (the fields as read), `keys` (the fields that are different) |
| `deleted` | `id`, `base` |
| `copied` | `copy_of`, `fields` |
| `added` | `fields` |
| `lines` | every line that paw can read, in order, with `place` |
| `moves` | the lines that moved, with `from` and `place` |

The steps of a plan:

- The `run` of a step gets a table that all the steps share, and `state.made[line]` holds what an earlier step made for a line.
- `quiet = true` keeps a step off the list that paw shows.
- paw checks the plan before a step runs, and an error in `plan` stops the write, with its message.
- If a step fails, paw undoes the steps before it. A step that changes something outside the project puts a function on `state.undo` that reverses the change, and these functions run with the last first. The file manager uses this.

Other fields of a kind:

| Field | Effect |
| --- | --- |
| `readonly` | the message when you try a change, and the text cannot change, as in help |
| `scratch` | the message of `:w`. paw never writes the lines, and `:q` closes the window with its changes, as in the command-line window |
| `gutter = false` | no line numbers |
| `static` | paw does not read it again when the project changes |
| `direct` | `:w` applies the plan and shows no float, unless a step of the plan has `loss = true`. The text of such a step says what is lost |
| `paint(canvas, x, y, text, kind, width, row, buf)` | draws a line |
| `keymaps`, `motions`, `textobjects`, `operators` | keys, as a buffer type has them. Their `ctx` has `buf`, `kind`, `args` and `target`. They are in the scope `textbuf.<kind>`, before the keys of the text |
| `describe(ctx)` | the text of `K` |
| `complete(ctx, before, row)` | what `Tab`, `Ctrl-n`, `Shift-Tab` and `Ctrl-p` put in insert mode, as `{ from, words }`. `before` is the text of line `row` up to the cursor. paw takes the words that begin with the text after column `from`, then those that hold it. Without `complete`, `Tab` types two spaces |
| `status(ctx, line)` | its part of the status line. `line` is what the status line gives the view (`paw.contracts.StatusContext`) |
| `keys` | the list for the key line |

A kind whose keys write to the project at once can map `u` and `Ctrl-r` to `paw.textbuf.undo_through(redo, count)`. It undoes the text while the text has a change left, and then the project.

`paw.textbuf.open(name, opts)` shows a buffer, with the options `here`, `vertical` and `window`. `paw.textbuf.buf()` is the current text buffer, and its `state.text.lines` are its lines, each `{ text, id }`.

The file manager is a kind of text buffer (`paw/views/files.tl`), with `paw.files.open(folder, { tree = true })` and `paw.files.sound_info(path)`. It uses `paw.api.fs_stat`, `fs_sound`, `fs_move`, `fs_copy`, `fs_trash` and the other `fs_` functions.

## The status line

`paw.statusline.setup` and `paw.status.component` change and add to the status line, a winbar and the tab line. See "The status line" in [The status line](status-line.md).

## The part column and the ruler

`paw.partcolumn` adds, changes and removes the components of the column at
the left of the part headers: the numbers, the signs and the folds of
groups. See [The part column](partcolumn.md). `paw.ruler` adds and changes
the rows of the ruler, and `paw.marks` puts marks on them in namespaces.
See [The ruler](ruler.md).

## Help

The `README.md` of an extension, and each `doc/*.md` beside it, are pages of `:help`, also when the extension is not loaded.

- The title of the page has the name of the extension as its tag, and `doc/more.md` has the tag `name-more`.
- Each heading has the tag of the page and the words of the heading, so `## About` in the README of notation is `notation-about`.
- Each key, command (`:name.open`), option and Lua name in code has a tag where the page describes it, which is the first column of a table or the start of a list item.
- `<!-- tags: name-popovers name-hover -->` on a line of its own adds tags at its place, and GitHub does not show it.

| Function | Effect |
| --- | --- |
| `paw.help.add(path, { tag, ext, dir })` | adds a Markdown file to help |
| `paw.help.open(topic)` | opens help at a topic |
| `paw.help.find(topic, limit)` | the tags of a topic, best first |
| `paw.help.lookup(topic)` | where a topic is |
| `paw.help.grep(words)` | the lines that have the words, for `:helpgrep` |
| `paw.help.index()` | every page and tag |
| `paw.markdown.parse(text)`, `paw.markdown.render(blocks, { width })` | change Markdown into lines of text with styles, links and code |

The `help` field of a view names its topic for the bottom line.

## The pointer

`on_mouse` gets the pointer of the terminal in the cells of the view, with these fields.

| Field | Value |
| --- | --- |
| `kind` | `down`, `up`, `drag`, `move`, `scroll_up`, `scroll_down`, `scroll_left`, `scroll_right` |
| `button` | the button |
| `x`, `y` | the cell, from the corner of the view |
| `mods` | any of `C`, `A`, `S` |
| `double` | true on the second press of a double click |
| `view_x`, `view_y`, `w`, `h` | the place and the size of the view |

`paw.mouse.grab(event, { drag = fn, up = fn })` on a press sends the drags and the release to the view, wherever the pointer goes, and they have `dx` and `dy` from the press. `paw.mouse.hint(text)` shows on the status line what is under the pointer. See `runtime/lua/paw/mouse.tl`.

## Curves

`paw.curves` reads and writes every curve the same way, by its address, and the points are `{ beat, value, shape, tension }`, in beats of the project.

The addresses of curves are `paw://lane/9`, `paw://part/3/device/5/param/cutoff`, `paw://clip/7/control/cc/74`, `paw://clip/7/control/bend#key=60` and `paw://tempo`. With `#key=`, the curve is the own moves of the note on that key. `&from=` and `&to=` add the start and the end of one note in beats of the clip, and `&note=` the id of the note, for example `paw://clip/7/control/bend#key=60&from=1&to=2&note=5`, and the curve then holds only the moves of that note. A bend of a note is in cents.

```lua
local c = paw.curves.target("paw://lane/9")    -- nil and the reason, for other addresses
c.points()   c.write(points)   c.format(-6)     -- "-6.0 dB"
c.lo, c.hi, c.min, c.max, c.step, c.has("smooth")
paw.curves.thin(points, 0.01, c.frac)   paw.curves.smooth(points, 2)   paw.curves.quantize(points, 0.25)
paw.curves.generate("sine", 0, 8, { rate = 1, depth = 0.5, unfrac = c.unfrac })
paw.curves.editor.open("paw://tempo", { vertical = true })
```

The curve editor is a buffer type named `curve` (see [The curve editor](curve-editor.md)).

`paw.curves.provide(name, fn)` adds curves for more addresses. `fn(uri, parts)` returns a target with the fields above (`points`, `write`, `name`, `format`, `lo`, `hi`, and others), or nil for an address that it does not know. The articulations extension shows several controllers as one curve this way (`paw://clip/7/control/cc/1#linked=dynamics`).

## Completion

`paw.complete` shows suggestions as ghost notes in the piano roll, and the suggestions come from sources that extensions register. "Writing a source" in [Completion](completion.md) describes the context and the items.

```lua
paw.complete.register({ name = "mine", priority = 10, views = { "pianoroll" }, auto = true,
  complete = function(ctx, done) done({ { label = "a fifth up", notes = { { pitch = ctx.pitch + 7, start = ctx.at, length = 1 } } } }) end })
paw.complete.request("manual")    paw.complete.current()    -- { items, index, item, clip } or nil
paw.complete.select(1)            paw.complete.select(3, true)   paw.complete.accept()   paw.complete.accept(true)  -- only the next notes
paw.complete.dismiss()            paw.complete.audition()   paw.complete.unregister("mine")
paw.complete.show(items, { keys = false })   -- ghost notes for a preview, from any module
paw.on("complete.changed", function(e) end)  -- e.shown
```

## Editors of clips

An editor of clips shows a clip and edits it. `paw.editor.define(name, spec)` registers one, and `:editor` opens the clip under the cursor in an editor of its kind. Each kind of clip can have several editors, and one of them is its default, which `Enter` on a clip opens. The piano roll is the default editor of MIDI clips, and `paw.opt.editors` chooses another one for a kind.

```lua
paw.editor.define("notelist", {
  kinds = { "midi" },     -- the kinds of clip that it edits
  placement = "view",     -- "view", "tool" or "program"
  view = "notelist",      -- the view that shows it, which paw.ui.view registers
  title = "Note list",    -- its name in the picker of :editor
})
```

| Field | Value |
| --- | --- |
| `kinds` | the kinds of clip that the editor edits, a list of names |
| `subject` | `"clip"` (the default), or `"lanes"` for an editor of lanes over a stretch of time |
| `placement` | `"view"`, a view of paw; `"tool"`, a tool program drawn in a view of paw; or `"program"`, an outside program in a window of its own |
| `title` | the name of the editor in the picker, the name when not given |
| `default` | `true` to make it the default editor of its kinds. A kind has one default, and a second one is an error |
| `view` | for placement view, the name of its view |
| `open(subject, win)` | for placement view, a function that opens the subject in the window, in place of `view:edit(clip)` |
| `program` | for placement tool or program, the program: `name`, `argv`, `version`, `install` and `network` |
| `live` | for placement tool, the version of the live protocol, `1` |
| `exchange` | for placement program, the format of the file that paw gives the program |
| `returns` | for placement program, `"take"`: what paw reads back, a take of the clip |

An unknown field, a field of the wrong type and a field of another placement are errors, and the message names the field. An editor with the name of another one takes its place until its extension unloads. paw does not open an editor of placement tool or program yet, and `:editor` says so.

A view of a note editor gives the fields and the functions of the `paw.contracts.NoteEditor` interface: `clip_id`, `pitch`, `tick`, `clip()`, `beat()`, `set(pitch, beat)` and `edit(clip)`, and `portions()` when it edits several clips at a time. `take_cursor(tick, pitch)` is optional: it puts the cursor where another window of the clip has it, and without it paw sets `tick` and `pitch`. `open_target(target)` opens a clip by its name or number, which `<Space>ve` uses. With them, the Ex ranges, the diagnostics, the quickfix list, snippets, completion and the language servers work in the editor, and paw adds its locator. A key that the editor wants, such as `]d`, it maps in its view.

| Function | Gives |
| --- | --- |
| `paw.editor.define(name, spec)` | registers the editor, and gives it |
| `paw.editor.get(name)` | the editor of the name, or nil |
| `paw.editor.list(kind)` | the editors of a kind of clip, by name |
| `paw.editor.default(kind)` | the default editor of a kind of clip, or nil |
| `paw.editor.open(clip, name)` | opens the clip in the editor `name`, or in the default editor of its kind. It gives false and the reason when it cannot |
| `paw.editor.current(kind)` | the subject of the editor with the keyboard: `{ editor, owner, lane, clip, take, cursor, selection }`, where `owner` is the part of the clip and `cursor` is `{ tick, pitch }`. Nil when no editor has the keyboard |
| `paw.editor.focused()` | the view of the note editor with the keyboard, or nil |
| `paw.editor.view(kind)` | the view of the note editor with the keyboard, else of the default editor |
| `paw.editor.layer(name, order, paint)` | adds a layer to each note editor (see below) |
| `paw.editor.switch(name)` | shows the clip of the window with the keyboard in the editor `name`, in the same window and with the same cursor. It gives false and the reason when it cannot |
| `paw.editor.follow()` | moves the cursor of each other window of the clip of the window with the keyboard to its cursor, while `paw.opt.editor_follow` is on. paw calls it after each key |

`paw.editor.opened` is the event `editor.opened`, which an editor sends when it opens a clip.

Each editor of placement view gets `zw` and `zW`, which go up to the arrange view and to the whole song, and `]z` and `[z`, which go to the next and the previous clip of the part. `<Space>ve` opens the picker of `:editor`. From a window of an editor, the chosen editor takes the window.

A note editor can reuse the parts of the piano roll, each a module:

| Module | What it gives |
| --- | --- |
| `paw.editor.lanes` | the lanes under the notes: the kinds of lane, the set of lanes of a window, and `paint(buf, frame)`, which draws the lanes of a window |
| `paw.editor.velocity` | the velocity lane, which the piano roll and the drum grid show |
| `paw.editor.noteline` | the note line: the fields of the note at the cursor, and the field that has the cursor |
| `paw.editor.takes` | the takes and the comp of a clip, and the takes lane |

### Kinds of lane

`paw.editor.lanes.define(kind)` adds a kind of lane, or defines it again. A kind draws its lane in one of two ways:

| Field | What it does |
| --- | --- |
| `draw(ctx)` | writes the cells of the lane on `ctx.buf` itself, and gives the text at the right of its first row. A window with such a lane draws the whole frame when the cursor moves. |
| `along(ctx)` | describes what the lane shows along its time, which a move of the cursor does not change: `marks` (each with `beat`, `text`, `style`, and `note` and `index` to light it) and `levels` (`columns`, a height from 0 to 1 in each column, or less than 0 for none, and `style`). paw asks it for each whole frame. |
| `here(ctx)` | describes what the lane shows of the cursor: `text` at the right of the first row, `line` (texts at a column `x` of the first row), `lit` (the mark of a `note` and `index` to light, in `style`) and `cell` (one cell at `x` and `row`). paw asks it for each whole frame and for each move of the cursor. |

A kind with `along` or `here` needs no `draw`. The kernel draws its lane, and a move of the cursor asks only `here` again, so the frame of the move stays small. The phoneme row, the note line and the lane of a parameter are such kinds. The `ctx` of a lane has `under_note`, the note at the cursor, with `under_place` and `under_portion`, so that `here` finds the note without a read of all the notes of the clip.

`view.pitch_line(name, fn)` on the piano roll adds a line of pitch over the grid, such as the pitch that a singer sang. `fn(clip, from, to)` gives `{ points = { { beat, pitch }, ... }, style = group }` for the beats that show, or nil. The kernel draws the line over the notes and under the cursor.

## Layers of the piano roll

A module draws over the grid of a note editor in a layer, with `paw.editor.layer(name, order, paint)`, and the layers have a fixed order from back to front, as the table shows. The piano roll and every other note editor that calls `paw.editor.paint_layers(p)` draw them.

| Order | Layer |
| --- | --- |
| 10 | the notes of other parts |
| 20 | the notes of the clip |
| 30 | diagnostics |
| 40 | an active snippet |
| 50 | suggestions |
| last | the cursor |

A layer draws with `paint(p)`, one time for both frontends.

- What a layer writes in cells shows in the graphical window as in the terminal, and when it draws after the notes, it is over them.
- What a layer marks on the plane of the roll (`p.plane:mark(role, beat, pitch, length, 1, props)`, e.g., a note) the graphical window paints at its place, between cells.
- A chip that does something is a hit region of kind `act`.
- Keys that apply while a state continues go in a scope of keys, before
  the keys of the piano roll.
- The row of tools of the roll takes switches.

```lua
paw.editor.layer("lint", 30,
  function(p)                           -- p.roll, p.plane, p.x(beat), p.row(pitch) (nil off the screen), p.data, p.hue
    local row = p.row(60)
    if not row then return end
    local w = p.roll:text(p.x(4), row, "! parallel fifths", "Error")
    p.roll:hit(p.x(4), row, w, 1, { kind = "act", act = "my_fix", arg = 1, tip = "fix it" })   -- a chip to click
  end)
local roll = paw.editor.view("midi")
roll:key_scope("pianoroll.lint", 30, function() return showing end)   -- then map keys in the view "pianoroll.lint"
roll:tool("lint", function() return { label = "Lint", on = enabled, act = "toggle_lint", tip = "..." } end)
paw.ui.keybar.set("pianoroll.lint", "n", { { "<C-y>", "fix" } })     -- the key line while the scope is on
```

- `p` also has `ruler`, `clip`, `parts` (every clip that the roll edits), `scroll`, `from` and `to` (the beats that show), `zoom`, `top`, `rows`, `width` and `focused`, and beats are the beats of the active clip.
- The `act` of a chip names a function of `paw.frontend.act`, which paw calls with the clip and `arg`, and `tip` is what the pointer over the chip shows.
- A scope of keys that maps `<Esc>` gets the key before paw leaves insert or visual mode.
- paw does not draw a layer that fails, and it draws the other layers.

`paw.roll_clips.portions()` and `paw.roll_clips.open(ids, active)` give and set the clips that the piano roll edits (see [Several clips in the piano roll](roll-clips.md)).

### Hooks for an instrument

Four more hooks tell the piano roll about an instrument whose keys are not only pitches (keyswitches, a range that it plays). Each hook has a name, and nil removes it.

```lua
local roll = paw.ui.views:get("pianoroll")
roll.rows("mine", function(pitch, part)       -- the edge of the keyboard and the shade of the row
  if pitch < 55 then return { shade = "RollOutside" } end
  if pitch == 24 then return { label = "sus", style = "PianoC" } end
end)
roll.band("mine", 10, {                         -- a row of its own above the ruler
  title = "art", active = function(clip) return true end,
  paint = function(buf, b) buf:text(b.x(0), 0, "│sus") end,   -- b.x(beat), b.from, b.to, b.width, b.clip
})
roll.describer("mine", function(note, part) return { "  played as  sustain" } end)   -- lines that K adds for a note
-- With `articulation = true` in the table, the lines give the articulation of the note, and K does not
roll.entering("mine", function(note, clip) note.velocity = 90 end)   -- a note that keys, insert mode or a click add
```

The articulations extension uses all four. Another view that shows notes
gets the lines of all describers of a note with
`paw.editor.described(note, portion)`, as the drum grid does for `K`.

## Layers of other views, and locators

A beat is in the column of the cell that holds it, in every view. The time
axis of a view, `paw.axis`, gives that column, so what a layer draws lines
up with the ruler, the clips and the playhead. `p.x(beat)` uses it, and
`p.axis` is the axis itself, with these functions:

- `p.axis:x_of(beat)` gives the column of a beat.
- `p.axis:range(from, to)` gives the first column of a stretch of time and
  the column after it.
- `p.axis:beat_of(x)` gives the beat at the left edge of a column.

| Function | Draws on |
| --- | --- |
| `paw.editor.layer(name, order, paint)` | each note editor, in order. Below 20 is under the notes of the clip. `paint(p)` gets the cells of the editor and the ruler, the clip, `p.x(beat)`, `p.axis` and `p.row(pitch)` |
| `paw.ui.views:get("arrange").layers[name] = function(view, layer)` | the timeline and its ruler |
| `paw.ui.layer(view, part, name, order, paint, active)` | a part of a view, where the view calls `paw.ui.paint(view, part, ctx)`: the `header` and `clip` of the arrange view, the `strip` and `strip_foot` of the mixer, the `device` and `param` of the devices view. While `active()` gives false, the layer draws nothing |

The `clip` layer of the arrange view gets `buf` (the cells of the clip),
`width`, `height` and `clip`. On each row, `clip` holds only the clip's
`id`, because a row that the view keeps from the frame before reads no
clip. A layer that needs more of the clip asks `paw.api.clip_get`.
`paw.ui.painting(view, part)` is true when a layer of that part may draw
now. The arrange view skips the cells of each clip of a kept row when it
is false.

A layer of the arrange view runs Lua on each frame, also when the cursor
only moves. To put a sign or a color on a clip, the head of a part or a
stretch of time, give marks with `paw.view.set_marks` instead: paw draws
them with no call to Lua. The diagnostics, the matches of an Ex command
and the edges of the sections use marks.

`paw.ui.locator(view, { at, position, place, go })` tells how a view
places locations:

| Field | Value |
| --- | --- |
| `at` | the location under the cursor |
| `position` | where the cursor is |
| `place` | where a location is in the view |
| `go` | moves the cursor to a location |

`paw.ui.location()` and `paw.ui.go(location)` use the locators.
`paw.ui.location(view, win)` gives the location under the cursor of the window `win`, because each window of a view has its own cursor. `paw.ui.go` goes first to a window that already shows the location.
