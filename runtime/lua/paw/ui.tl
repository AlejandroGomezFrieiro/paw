-- The screen: views, the tabs and windows that arrange them (laid out by
-- paw/layout.tl), focus, messages and highlight groups.
--
-- A view is a table with a `render(self, buf, ctx)` function that draws into a
-- cell buffer. Everything on screen, including the built-in arrange view and
-- status line, is a view registered through `paw.ui.view`.
--
-- A view that also paints (`paint`, see `paw.canvas`) can show its pixels
-- in a terminal that shows images: its `render` keeps an area for them
-- with `buf:surface`, or the view sets `surface = true` to be all pixels.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua. The modules
-- that draw (paw/canvas.tl, paw/roles.tl, paw/statusline.tl, paw/scene.tl)
-- name this module's types, so it declares only the parts of them that it
-- calls.
local api = require("paw.api")
local L = require("paw.layout")
local events = require("paw.events")
local derived = require("paw.derived")
local view_state = require("paw.view_state")
local kernel = require("paw.events.kernel")
local options = require("paw.options")
local theme = require("paw.theme")
local seats = require("paw.seats")
local grab = require("paw.grab")
local util = require("paw.util")
local registry = require("paw.registry")
local messages = require("paw.messages")
local timers = require("paw.timers")
local turn = require("paw.turn")
local Buf = require("paw.buf")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type KeymapModule = require("paw.keymap")
local type KeybarModule = require("paw.keybar")
local type role_props = require("paw.role_props")
local type command = require("paw.command")
local type DrawModule = require("paw.draw")

local type View = contracts.View
local type Node = L.Node
local type Tab = L.Tab
local type Arrangement = L.Arrangement
local type ScreenRect = contracts.ScreenRect
local type MouseEvent = contracts.MouseEvent
local type RenderContext = contracts.RenderContext
local type Style = string | types.CellStyle
local opt = options.opt

--- A bar along the bottom of every tab: the status line, the key line.
local record Bar
  view: string
  size: integer
  hidden: boolean
end

--- A message on the command line (`paw.notify`).
local type Message = messages.Message

--- What `paw.ui.titlebar` takes.
local record TitlebarOptions
  name: string | number
  pill: {string}
  context: string | number
  right: string | number
  reserve: integer
  focused: boolean
end

--- A strip a view drew in cells for a window (`render_scene`): where it
--- shows, where that is in the whole strip, and what draws it.
local record Picture
  x: integer
  y: integer
  w: integer
  h: integer
  left: integer
  top: integer
  whole_w: integer
  whole_h: integer
  draw: function(g: contracts.Painter, px: contracts.StripPixels)
end

--- What `paw.ui.strip` takes besides the area: as `buf:strip` takes, and
--- the view it is for, and `paint` for a view's whole drawing.
local record StripOptions
  key: string
  under: boolean
  draw: function(g: contracts.Painter, px: contracts.StripPixels)
  view: string
  paint: boolean
end

--- A live part of the screen: its buffer and what draws it. With a
--- `stamp`, a text of the values it is drawn from, it is drawn again only
--- when that changes (`last` is the stamp it was drawn with); a part
--- without one is drawn again on each frame of what moves.
local type Stamp = function(): string
local record LivePart
  buf: Buf
  draw: function(b: Buf)
  stamp: Stamp
  last: string
  --- A row that the kernel draws (`view:bar`): the view that describes
  --- it, and its width.
  bar: View
  width: integer
  --- A part that the kernel draws with no description (the playhead and
  --- the meters of a window that its painter drew).
  kernel: boolean
end
local record Live
  {LivePart}
  width: integer
  height: integer
end

--- A meter's values now: the levels of its two channels, the peak held,
--- and whether it clipped.
local record Meter
  levels: {number}
  hold: number
  clipped: boolean
  --- The live frame it was read for (`refreshing.frame`).
  frame: integer
end

--- The live values of now, while the live parts are drawn again.
local type Bound = {string:number | string | boolean}
local record Refreshing
  position: number
  views: {contracts.LiveValues}
  --- The number of the live frame: a meter read for another is read again.
  frame: integer
end

--- A layer of a part of a view (`paw.ui.layer`).
local type Paint<C> = function(ctx: C)
local record Layer
  view: string
  part: string
  name: string
  order: number
  paint: function(ctx: Bound)
  active: function(): boolean
end

--- What `paw.ui.input` takes (the command line's prompt, paw/views/cmdline.tl).
local record InputOptions
  prompt: string
  text: string
  history: string
  label: string
  complete: function(text: string): {string | command.Entry}
  --- Puts the candidates for the text in the prompt itself, in place of `complete`.
  fill: function(text: string)
  preview: function(text: string): string, string
  on_change: function(text: string): string, string
  anchor: function(): types.Point
  on_key: function(key: string, text: string): boolean | string
  mode: string
  ghost: string
  select: boolean
  still: boolean
  ex: boolean
end

--- What `paw.ui.ask_value` takes (paw/views/cmdline.tl).
local record AskOptions
  label: string
  now: number
  unit: string
  min: number
  max: number
  show: function(value: number): string
  parse: function(text: string): (number, string)
end

--- One answer of a question of `paw.ui.ask`: its key and what it does.
local record AskChoice
  key: string
  does: string
end

--- A plan that a float shows before paw changes anything (the plan of
--- an export, of a text buffer), for `paw.ui.plan_key`.
local record PlanKeys
  --- What the plan does, as its title says: `Export check.rpp`.
  what: string
  --- Close the float and do the plan.
  apply: function()
  --- Close the float with no change.
  back: function()
  --- Move the lines of the plan by `rows`.
  scroll: function(rows: integer)
end

--- What `paw.ui.page` takes besides the lines (paw/views/help.tl).
local record PageOptions
  bottom: boolean
  width: integer
  height: integer
  near_cursor: boolean
end

--- A box over the windows: a float, the hover, the hints, the command
--- line's list or a menu. The kernel composes the boxes after the windows
--- (`paw.api.ui_compose`): it draws the edge and the title, and it puts
--- the inside back with no call into Lua while `stamp` stays the same.
local record Overlay
  --- Its name in the frame of the seat.
  key: string
  --- The inside of the box, where `paint` draws.
  x: integer
  y: integer
  w: integer
  h: integer
  --- A box goes around the inside, with its lines in `border` and
  --- `title` on its top line.
  box: boolean
  border: string
  title: string
  --- A text of all that `paint` draws from. Nil: it draws in each frame.
  stamp: string
  paint: function(inside: Buf)
end

--- The prompt that is open (`paw.ui.prompt`): what it asks, the text
--- before and after the caret, the candidates and the chosen one, the
--- words of its preview with their level, whether it is drawn beside
--- what it is about, the name of its history and its ghost text.
local record PromptState
  prompt: string
  before: string
  after: string
  selected: boolean
  matches: {contracts.PromptCandidate}
  match: integer
  note: string
  note_level: string
  anchored: boolean
  history: string
  ghost: string
end

--- What `paw.ui.open` takes. The float is in the middle of the screen,
--- at the top with `top`, and under or over the cursor of the focused
--- window with `near_cursor`.
local record FloatOptions
  title: string
  width: integer
  height: integer
  top: boolean
  near_cursor: boolean
end

--- What `paw.ui.hover` shows: a small float next to the cursor that
--- does not take the keys. The next key closes it.
local record Hover
  title: string
  lines: {contracts.PageLine}
end

--- The state of each seat's screen.
local record SeatState
  focused: string
  float: contracts.Float
  hovered: Hover
  rects: Arrangement
  tabs: {Tab}
  tab: integer
  pressed: string
end

--- The key line (paw/keybar.tl): the keys of each view in each mode.
local type KeyHint = DrawModule.KeyHint
local type Keybar = KeybarModule

-- The parts of the modules above this one that it calls: they name this
-- module's types, so it cannot name theirs.
local record Drawing
  ops: {types.CanvasOp}
end
local function keymap(): KeymapModule return paw.keymap end

--- The payloads of the events this module sends and hears.
local record ViewFocused
  view: string
  old: string
end
local record WinResized
  win: integer
end
--- The payload of `ui.focus`: whether the terminal or the window has the
--- focus of the desktop.
local record DesktopFocus
  focused: boolean
end
local view_focused: events.Event<ViewFocused> = events.event("view.focused")
local win_resized: events.Event<WinResized> = events.event("win.resized")

local record M
  type PromptState = PromptState
  type FloatOptions = FloatOptions
  type Hover = Hover
  type DesktopFocus = DesktopFocus
  type ViewFocused = ViewFocused
  type Bar = Bar
  type Message = Message
  type TitlebarOptions = TitlebarOptions
  type Picture = Picture
  type StripOptions = StripOptions
  type Layer = Layer
  type InputOptions = InputOptions
  type AskOptions = AskOptions
  type AskChoice = AskChoice
  type PlanKeys = PlanKeys
  type PageOptions = PageOptions
  type Keybar = Keybar
  type Buf = Buf
  type Overlay = Overlay

  --- The views by name, with the extension that made each one.
  --- `paw.ui.view` puts one.
  views: registry.Registry<View>
  --- The view of the window with the keyboard.
  focused: string
  --- Every message that the kernel keeps, oldest first: the last 500
  --- (`paw.api.messages`). Each call gives a new list.
  messages: function(): {Message}
  --- The message on the command row now (`paw.api.message_shown`). Read
  --- through a metatable. Set to nil, it goes from the row.
  message: Message
  --- Give a message: the same as `paw.notify` (paw/messages.tl).
  notify: function(text: string, level?: string, opts?: messages.NotifyOptions)
  --- Push a grab of the keys of the current seat: `key` takes every key
  --- and every pasted text while the grab is on top (paw/grab.tl).
  --- `cancel` runs when paw ends the grab from outside.
  grab: function(key: function(key: string, pasted?: boolean), cancel?: function()): grab.Grab
  --- The grab on top in the current seat, or nil.
  grabbed: function(): grab.Grab
  --- Take every key, and every pasted text, until `release_keys`. The
  --- extension that calls owns the grab: its unload takes it off, and the
  --- grab below it has the keys again. A second call by the same
  --- extension replaces its grab.
  grab_keys: function(key: function(key: string, pasted?: boolean))
  --- Give the keys back: the grab that the calling extension took goes,
  --- and the grab below it has the keys again. Does nothing when the
  --- calling extension holds no grab.
  release_keys: function()
  --- True when a float, a hover or a grab takes the keys before the view
  --- with the keyboard.
  overlaid: function(): boolean
  prompt: function(): PromptState
  --- The floating view, if one is open.
  float: contracts.Float
  --- The float that `paw.ui.hover` shows next to the cursor, if one is
  --- open. It does not take the keys: the next key closes it.
  hovered: Hover
  hover_close: function()
  --- The state of a view in its window with the keyboard (below).
  instance: function(name: string): View
  --- Where each view was last drawn.
  rects: Arrangement
  --- The tabs, each a tree of windows, and the current one.
  tabs: {Tab}
  tab: integer
  --- The tree of the current tab.
  layout: Node
  --- The status line and the command line, along the bottom of every tab.
  bars: {Bar}
  --- The view the button held went down in.
  pressed: string
  --- The smallest screen the program draws on; below it a notice says so.
  min_width: integer
  min_height: integer
  --- Views drawn on a background of their own: the status line and the key line.
  backgrounds: {string:string}
  --- The view being drawn now, and its window.
  drawing: string
  drawing_win: Node
  --- How many draws of a window started: a module can keep what it read
  --- of the layout for one draw, because a draw does not change the
  --- layout.
  draws: integer
  --- True while the terminal's screen is drawn.
  screen: boolean
  --- With `paw.opt.check_stamps`: each window that drew other cells
  --- with the same stamp, as a message. The test suite reads it.
  stamp_misses: {string}
  --- A window of the layout that `render_view` draws, and the strips a
  --- view keeps for a scene while it is drawn (`render_scene`).
  view_win: Node
  pictures: {Picture}
  scene_drawing: boolean
  --- The layers of each part of each view: view -> part -> layers, in
  --- their order. Made from `layer_registry`.
  layers: {string:{string:{Layer}}}
  --- The layers by `"<view> <part> <name>"`, with the extension that put
  --- each one. `paw.ui.layer` puts one.
  layer_registry: registry.Registry<Layer>
  --- The locator of each view, by the view's name (`paw.ui.locator`).
  locators: {string:contracts.Locator}
  --- Whether the terminal has the keyboard focus of the desktop.
  has_focus: boolean
  --- The event `ui.focus`: the terminal (mode 1004) or the window got the focus of the desktop, or lost it.
  desktop_focus: events.Event<DesktopFocus>
  --- Call `fn` each time something starts to move (`poke`): the song, a
  --- note played. The frontends then show it at their pace.
  on_poke: function(fn: function())
  --- The event `view.focused`: a view got the keys (`view`, and `old` the view that had them).
  view_focused: events.Event<ViewFocused>
  --- The layout the configuration starts with (`paw.layout.start`).
  start_layout: L.Spec

  -- What other modules put here.
  --- The key line (paw/keybar.tl).
  keybar: Keybar
  --- A role (`paw.roles.define`) and every role.
  role: function<P is contracts.MarkProps>(name: string, spec: contracts.Role<P>)
  roles: registry.Registry<contracts.Role<contracts.MarkProps>>
  --- A menu at the pointer (paw/menu.tl), and its boxes over a screen of
  --- `width` by `height` cells: one for each menu open.
  menu: function(items: {contracts.MenuEntry}, opts?: contracts.MenuOptions)
  menu_overlays: function(width: integer, height: integer): {Overlay}
  --- True while a menu is open: it has the keys, and the window with the
  --- keyboard gets none of them.
  menu_open: function(): boolean
  --- The command line's list over a screen of `width` by `height` cells
  --- (paw/views/cmdline.tl): none while no list shows.
  popup_overlays: function(width: integer, height: integer): {Overlay}
  --- Ask for a value on the command line (paw/views/cmdline.tl).
  ask_value: function(opts: AskOptions, set: function(value: number))
  --- Ask a question that one key answers (paw/views/cmdline.tl).
  ask: function(question: string | function(): string, choices: {AskChoice}, on_answer: function(key: string))
  --- The key of a plan float, by the rule of each question (paw/views/cmdline.tl).
  plan_key: function(key: string, plan: PlanKeys)
  --- Show lines of text in a float (paw/views/help.tl).
  page: function(title: string, lines: {string | contracts.PageLine}, opts?: PageOptions)

  redraw: function()
  arrange: function(width?: integer, height?: integer): Arrangement
  focus_next: function(step?: integer)
  render_screen: function(buf: Buf)
  focus: function(name: string)
  edit: function(name: string)
  close: function()
  after_typed_ahead: function(open: function())
  ask_later: function(open: function())
  asks_now: function(): boolean
  float_unseen: function(): boolean
  say_unseen: function(key: string)
  modal_key: function(view: View, key: string): boolean
end

-- A change of a view draws the screen again. The view of a buffer type is
-- listed as the buffer type.
M.views = registry.new("views", "views", {
  label = function(name: string, view: View): string return not view.buftype and name or nil end,
  changed = function() api.ui_redraw() end,
})

M.grab = grab.push
M.grabbed = grab.top
M.grab_keys = grab.grab_keys
M.release_keys = grab.release_keys

--- True when a float, a hover or a grab takes the keys before the view
--- with the keyboard.
function M.overlaid(): boolean
  return M.float ~= nil or M.hovered ~= nil or grab.top() ~= nil
end

M.stamp_misses = {}
M.desktop_focus = events.event("ui.focus")
M.view_focused = view_focused
M.rects = {}
rawset(M as {string:Buf}, "Buf", Buf)

-- The tabs, each a tree of windows (see paw/layout.tl for how a tree is
-- laid out), and the current one, whose tree is `M.layout`. The status line
-- and the command line are drawn along the bottom of every tab.
M.tabs = { { layout = L.default_tree() } }
M.tab = 1
M.draws = 0
M.layout = M.tabs[1].layout
M.focused = L.windows(M.layout)[1].view
M.bars = { { view = "status", size = 1 }, { view = "cmdline", size = 1 } }

-- Each seat has its own focus, floating view, prompt, tabs and windows,
-- and the view a held button went down in; a new one starts with the tabs
-- and windows of the instance's terminal.
seats.keep("ui",
  function(): SeatState
    return { focused = M.focused, float = M.float, hovered = M.hovered, rects = M.rects, tabs = M.tabs, tab = M.tab, pressed = M.pressed }
  end,
  function(s: SeatState)
    M.focused, M.float, M.hovered, M.rects, M.pressed = s.focused, s.float, s.hovered, s.rects, s.pressed
    M.tabs, M.tab, M.layout = s.tabs, s.tab, s.tabs[s.tab].layout
  end,
  function(s: SeatState): SeatState
    local copied = L.copy_tabs(s.tabs)
    local t = copied[s.tab]
    local win = t and (t.win and L.find_id(t.layout, t.win) or L.windows(t.layout)[1])
    return { focused = win and win.view, rects = {}, tabs = copied, tab = s.tab }
  end)

--- Register a view. It replaces a view with the same name.
---   paw.ui.view("clock", { render = function(self, buf) buf:text(0, 0, os.date()) end })
--- Optional fields: `focusable` (default true), `on_key(self, key)` for keys
--- with no mapping, `modal` (each key goes to `on_key`; when `on_key` gives
--- false for `:`, the command line opens, and a float of the view closes
--- first), `on_mouse(self, event)`,
--- `on_show(self)`, `on_hide(self)`, and `hide_below`, a number of rows:
--- on a screen with fewer rows, the view's window gives its rows to the
--- others of its stack, and the view floats over them when it gets the keys.
--- A view can also have `fit_rows(self, width)`, the number of rows that its
--- window needs to show all of its content: in a stack, the window then gets
--- no more rows than that, and the other windows get the rest. A view is a
--- buffer type with one buffer, with the name of the view or the name from
--- `bufname`.
---
--- `window_state` names the fields of the view's table that are each
--- window's own (the cursor, the scroll, the open clip). Then any number of
--- windows show the view, and each window has its own table of these
--- fields, an instance, which takes the rest from the view
--- (`paw.ui.instance_of`). The view draws with that table as `self`. The
--- view's table reads and writes the fields in the window that drew or
--- acted last (`paw.layout.bind`): do not read it with `rawget`, `pairs`
--- or `next`. `window_fresh` names the fields a new window starts
--- without, such as caches. Without `window_state`, the view shows in one
--- window at a time.
---
--- `open_target(self, target)` opens a thing by name in the window (`:e roll://7`), and `window_target(self)` gives that name
--- back for a saved layout. `share` says what part of the room the view
--- keeps where windows share it: `{ column, least, most }`.
function M.view<V is contracts.View>(name: string, def: V): V
  def.name = name
  if def.window_state then
    L.instances(name, def, def.window_state, def.window_fresh, def.window_scroll, def.window_kept)
  end
  M.views:put(name, def)
  return def
end

local function bar(name: string): Bar
  for _, node in ipairs(M.bars) do
    if node.view == name then return node end
  end
end

--- True if a view is on the screen now.
function M.visible(name: string): boolean
  if M.float and M.float.name == name then return true end
  for _, rect in ipairs(M.arrange()) do
    if rect.name == name then return true end
  end
  return false
end

local function focusable(name: string): boolean
  local view = M.views:get(name)
  return view and view.focusable ~= false
end

--- Show a view: in its window if it has one in this tab, else where it was
--- docked. A view has one window at a time: one on screen in another tab
--- moves here.
function M.show(name: string)
  local node = bar(name)
  if node then
    node.hidden = false
  elseif not L.reveal(name) then
    error("view `" .. name .. "` is not in the layout", 2)
  end
  api.ui_redraw()
end

--- Close the window of a view, in each tab. The view keeps its place for
--- the next time. The last window of a tab does not close: it goes on
--- showing the view, as `Ctrl-w c` leaves it. An editor of a clip that
--- opened in a window (`paw.ui.edit`) gives the window back to what it
--- showed before.
function M.hide(name: string)
  local node = bar(name)
  local edited = L.find(M.layout, name, true)
  if edited and L.leave_editor(edited) then
    api.ui_redraw()
    return
  end
  if node then
    node.hidden = true
  elseif L.conceal(name) then
    local view = M.views:get(name)
    if view and view.on_hide then view:on_hide() end
  end
  if M.focused == name and not M.visible(name) then
    -- The keyboard goes to the window that had it before.
    if not L.back() then M.focus_next() end
  end
  api.ui_redraw()
end

--- Show the view `name` in its window, or hide it if it shows now.
function M.toggle(name: string)
  local win = L.find(M.layout, name)
  if win and not win.hidden and L.leave_editor(win) then
    api.ui_redraw()
    return
  end
  if (win and not win.hidden) or not (win or L.homes[name]) then
    -- The only window of the tab does not close, as `Ctrl-w c` does not:
    -- it goes on showing the view.
    local alone = win and focusable(name)
    for _, other in ipairs(win and L.windows(M.layout) or {}) do
      if other ~= win and focusable(other.view) then alone = false end
    end
    if alone then return paw.notify("the last window does not close: `:e <name>` shows something else in it", "warn") end
    -- A view in several windows: the one found closes.
    if win and not L.one_window(name) then
      L.close(win)
      return
    end
    return M.hide(name)
  end
  M.show(name)
  if focusable(name) then M.focus(name) end
end

--- Add a view to the layout along one side of the screen.
---   paw.ui.dock("clock", { side = "top", size = 5 })
--- `side` is "top", "bottom" (above the status line), "left" or "right" (next to
--- the arrange view). Without `size`, the view shares the space that is
--- left. To dock a view that is already in the layout moves it. Other tabs
--- put it in the same place when they show it.
function M.dock(name: string, opts?: L.DockOptions)
  L.dock(name, opts or {})
  api.ui_redraw()
end

--- Float a view whose window has no room (`hide_below`) over the others.
local float_squeezed: function(name: string)

--- Give a view the keyboard, and show it first if it is hidden. The window
--- that contains it gets the keys, and paw goes to the tab of that window.
--- A view that only a window of its own shows (`paw.canvas.open_view`)
--- gets the keys there.
function M.focus(name: string)
  local view = M.views:get(name)
  if not view then error("no view `" .. tostring(name) .. "`", 2) end
  local win = L.reveal(name, true)
  if win and view.hide_below and not M.visible(name) then return float_squeezed(name) end
  if win then return L.enter(win) end
  if paw.canvas.open_views[name] and not M.float then
    return paw.canvas.focus(name)
  end
  if not (M.float and M.float.name == name) then
    -- A view with no window and no place of its own (its window showed a
    -- buffer since) goes into the window with time, as `:b` would there:
    -- focus is never given to a view that is not drawn, and a panel keeps
    -- its view.
    local cur = L.time_window() or L.current()
    if not cur then error("no window to show `" .. name .. "` in", 2) end
    L.show_in(cur, name)
    return
  end
  if M.focused ~= name then
    local old = M.focused
    M.focused = name
    events.emit(view_focused, { view = name, old = old })
  end
  api.ui_redraw()
end

--- Go to the editor of a clip, the view `name`, as `paw.opt.editor_open`
--- says. With "replace", the editor opens in the window with time (the
--- current window, or from a panel the window with time that had the
--- keyboard last: `paw.layout.time_window`), and `zw` shows again what
--- the window showed (the window keeps it as its `origin`). With "split",
--- it opens at its own place beside the current window. A window that
--- shows the editor already gets the keyboard in both cases.
---   paw.ui.edit("pianoroll")
function M.edit(name: string)
  local shown = L.find(M.layout, name, true)
  local cur = L.time_window() or L.current()
  if opt.editor_open == "split" or shown or not cur or cur.view == name then
    return M.focus(name)
  end
  local from = cur.view
  L.show_in(cur, name)
  if cur.alt then
    cur.alt.edit = true
    if not cur.origin or cur.origin.view == from then
      cur.origin = cur.alt
    end
  end
end

--- Focus the next (or with -1 the previous) window that takes the keyboard.
function M.focus_next(step?: integer)
  local wins: {integer} = {}
  local at = 0
  local cur = L.current()
  for _, rect in ipairs(M.arrange()) do
    if rect.win and focusable(rect.name) then
      wins[#wins + 1] = rect.win
      if cur and rect.win == cur.id and cur.view == M.focused then at = #wins end
    end
  end
  if #wins == 0 then return end
  local win = L.find_id(M.layout, wins[(at - 1 + (step or 1)) % #wins + 1])
  if win then L.enter(win) end
end

--- A number of cells as the layout of the kernel takes it: a whole
--- number. A size that a user or an extension gave as a fraction is
--- floored, as the layout in Lua did.
local function whole(n: number): integer
  return n and math.floor(n) as integer
end

--- The `share` of a view as the layout of the kernel takes it: only the
--- fields that it reads, so that a view can keep other fields there.
local function share_of(share: types.LayoutShare): types.LayoutShare
  return share and { column = share.column, least = share.least, most = share.most }
end

--- The tree under `node` as the kernel lays it out, with each view's
--- `share`, `hide_below` and `fit_rows`. `nodes` gets the nodes in the
--- order of their numbers.
local function describe(node: Node, nodes: {Node}): types.LayoutNode
  nodes[#nodes + 1] = node
  local out: types.LayoutNode = {
    view = node.view, win = node.id, dir = node.dir as types.LayoutDir, size = whole(node.size),
    weight = node.weight, min = whole(node.min), float_below = whole(node.float_below), hidden = node.hidden == true,
  }
  local view = node.view and M.views:get(node.view)
  if view then
    out.share = share_of(view.share as types.LayoutShare)
    out.hide_below = whole(view.hide_below)
    out.fits = view.fit_rows ~= nil
  elseif not node.view then
    local children: {types.LayoutNode} = {}
    for i, child in ipairs(node) do children[i] = describe(child, nodes) end
    out.children = children
  end
  return out
end

--- The rows that the view of the node number `n` of `nodes` needs at
--- `width`, as the kernel asks them.
local function fit(nodes: {Node}): function(n: integer, width: integer): integer
  return function(n: integer, width: integer): integer
    local view = M.views:get(nodes[n + 1].view)
    return view and view.fit_rows and whole(view:fit_rows(width))
  end
end

--- The arrangement of `placed`, a layout of the kernel over `nodes`.
local function arrangement(placed: types.Placement, nodes: {Node}): Arrangement
  local out: Arrangement = { nodes = {}, borders = {} }
  for i, w in ipairs(placed.windows) do
    out[i] = { name = w.view, win = w.win, x = w.x, y = w.y, w = w.w, h = w.h, after = w.edge as string }
  end
  for _, n in ipairs(placed.nodes) do
    out.nodes[nodes[n.node + 1]] = { x = n.x, y = n.y, w = n.w, h = n.h }
  end
  for i, b in ipairs(placed.borders) do
    local across = b.dir == "v"
    out.borders[i] = {
      node = nodes[b.node + 1], a = nodes[b.a + 1], b = nodes[b.b + 1], dir = b.dir as L.Dir, x = b.x, y = b.y,
      w = across and b.length or nil, h = not across and b.length or nil,
    }
  end
  return out
end

--- Lay a tree of windows out over a rectangle, as `arrange` lays out a
--- tab's: in whatever unit its sizes are in (a graphical frontend's pixels).
function M.place(root: Node, x: integer, y: integer, w: integer, h: integer): Arrangement
  local nodes: {Node} = {}
  local tree = describe(root, nodes)
  return arrangement(api.ui_place(tree, x, y, w, h, fit(nodes)), nodes)
end

--- The size of the screen in cells. It is the size of the terminal. For
--- the seat of a graphical frontend that told the size of its main area, it
--- is the size of that area (`paw.panes`). So paw measures a split there
--- on what it shows.
function M.size(): integer, integer
  local cells = paw.panes and paw.panes.cells()
  if cells then return cells.w as integer, cells.h as integer end
  return api.ui_size()
end

--- The position of each visible view on a screen of the current size: a
--- list of `{ name, win, x, y, w, h }`. The tab line is along the top when
--- there is more than one tab. `.borders` contains the borders between
--- windows, and `.nodes` the position of each node of the tree, to resize them.
function M.arrange(width?: integer, height?: integer): Arrangement
  if not width then width, height = M.size() end
  local bars: {types.LayoutBar} = {}
  for i, node in ipairs(M.bars) do bars[i] = { view = node.view, size = whole(node.size) or 1, hidden = node.hidden == true } end
  local nodes: {Node} = {}
  local screen: types.ScreenLayout = {
    root = describe(M.layout, nodes), bars = bars, tabline = #M.tabs > 1 or paw.statusline.tabline_always(),
  }
  local placed = api.ui_arrange(screen, width, height, fit(nodes))
  local out = arrangement(placed, nodes)
  out.tabline = placed.tabline and { y = 0, w = width } or nil
  return out
end

M.min_width, M.min_height = 60, 16

-- Views drawn on a background of their own: the status line and the key line.
local backgrounds: {string:string} = { status = "StatusLine", cmdline = "KeyBar" }
M.backgrounds = backgrounds

--- A view's settle for the size of `buf` (`view.settle`), then its draw.
local function settle_and_render(view: View, buf: Buf, ctx: RenderContext)
  if view.settle then view:settle(buf.width, buf.height, ctx) end
  view:render(buf, ctx)
end

local function draw_view(view: View, buf: Buf, ctx: RenderContext)
  M.drawing = view.name
  if view.surface == true and view.paint and buf:surface(0, 0, buf.width, buf.height) then return end
  if view.paint and not view.render then
    -- A view that only paints, on a terminal that shows no pictures.
    if not buf:surface(0, 0, buf.width, buf.height) then
      buf:text(1, 0, util.fit((view.title or view.name) .. ": drawn in a graphical window, or a terminal that shows pictures", buf.width - 1), "Dim")
    end
    return
  end
  local ok, err = xpcall(settle_and_render, messages.traceback, view, buf, ctx) as (boolean, string)
  if not ok then
    buf:fill(0, 0, buf.width, buf.height, " ", "Normal")
    buf:text(0, 0, util.fit(messages.draw_failure(view.name, view.title or view.name, err), buf.width), "Error")
    if buf.height > 1 then
      buf:text(0, 1, util.fit(messages.DRAW_FAILED_HINT, buf.width), "Dim")
    end
  end
end

--- Draw a view; the strips it kept are its own until it is done, and what
--- is drawn over them after (a menu, a float) covers them.
local function draw(view: View, buf: Buf, ctx: RenderContext)
  M.drawing_win = ctx and ctx.win as Node
  M.draws = M.draws + 1
  -- The view draws with the state of its window.
  if ctx and ctx.win then L.bind(ctx.win as Node) end
  -- The hit regions it marks on the screen are where the pointer finds them.
  if M.screen then paw.roles.begin(view.name, ctx and ctx.win and ctx.win.id) end
  -- A view with instances draws with the instance of its window as `self`.
  local own = ctx and ctx.win and L.instance_of(ctx.win as Node)
  draw_view(own and own as View or view, buf, ctx)
  paw.roles.finish()
  M.drawing_win = nil
  if M.rects.surfaces then api.grid_surfaces_seal() end
end

--- The rectangle on the screen of the current window of view `name`,
--- and the cell of its cursor: the one the view drew last
--- (`view.caret`), else the window's top left cell.
local function cursor_anchor(name: string): ScreenRect, ScreenRect
  local current = L.current()
  local area: ScreenRect
  for _, r in ipairs(M.rects) do
    if r.name == name and (not area or (current and r.win == current.id)) then area = r end
  end
  area = area or { x = 0, y = 0, w = 80, h = 24 }
  local view = M.instance(name) or M.views:get(name)
  return area, view and view.caret or { x = area.x + 1, y = area.y, w = 1, h = 1 }
end

--- The top left cell of a float of `w` by `h` next to the cursor of view
--- `name`, on a screen of `width` by `height`: under the cursor's row,
--- else over it, at the cursor's column. So it covers the cursor only on
--- a screen with no room above or below it.
local function near_cursor(name: string, w: integer, h: integer, width: integer, height: integer): integer, integer
  local area, caret = cursor_anchor(name)
  local y = caret.y + 1
  if y + h > math.max(area.y + area.h, height - 2) then
    y = caret.y - h >= 0 and caret.y - h or math.max(0, height - h)
  end
  return math.max(0, math.min(caret.x, width - w)), y
end

local function float_rect(width: integer, height: integer): ScreenRect
  local f = M.float
  local w = math.min(f.width or 72, width - 2)
  local h = math.min(f.height or 24, height - 2)
  -- `top`: at the top of the screen, leaving what is below it in view.
  local y = f.top and 1 or math.floor((height - h) / 2)
  local x = math.floor((width - w) / 2)
  if f.near_cursor then
    x, y = near_cursor(f.back, w, h, width, height)
  end
  return { name = f.name, x = x, y = y, w = w, h = h }
end

-- A style that turns off every attribute of a cell. A highlight group
-- changes only what it names, so a fill with "Normal" keeps the bold of
-- the text under it.
local NO_ATTRIBUTES: types.CellStyle = {
  bold = false,
  dim = false,
  italic = false,
  underline = false,
  reverse = false,
  strike = false,
}

--- Draw a box around a buffer's edge and return a buffer for the inside.
function M.box(buf: contracts.Buf, title?: string, style?: string): contracts.Buf
  local w, h = buf.width, buf.height
  style = style or "Border"
  local g = paw.draw.g
  -- A box covers what is under it: its colors and its attributes.
  buf:fill(0, 0, w, h, " ", "Normal")
  buf:fill(0, 0, w, h, nil, NO_ATTRIBUTES)
  buf:text(0, 0, g.tl .. string.rep(g.h, w - 2) .. g.tr, style)
  for row = 1, h - 2 do
    buf:text(0, row, g.v, style)
    buf:text(w - 1, row, g.v, style)
  end
  buf:text(0, h - 1, g.bl .. string.rep(g.h, w - 2) .. g.br, style)
  if title then buf:text(2, 0, " " .. title .. " ", "Title") end
  return buf:sub(1, 1, w - 2, h - 2)
end

--- Draw a title bar of one row along the top of a docked panel, and return
--- a buffer for the rest of it. `opts`: `name`, `pill` (`{ text, group }`,
--- before the name), `context` (after the name), `right` (state, at the
--- right end), `reserve` (columns to keep free at the right end, for the
--- view's own items), `focused`. When the panel has focus, the whole bar is
--- in the accent color, inverted.
---   local body = paw.ui.titlebar(buf, { name = "Mixer", context = "5 parts", focused = ctx.focused })
function M.titlebar(buf: contracts.Buf, opts: TitlebarOptions): contracts.Buf
  local g = paw.draw.g
  local focused = opts.focused == true
  local right = opts.right and tostring(opts.right) or ""
  local winbar = paw.statusline and M.drawing and paw.statusline.winbar(M.drawing, focused)
  if winbar then right = right ~= "" and (winbar .. "  " .. right) or winbar end
  local laid = api.ui_titlebar(buf.width, {
    name = opts.name and tostring(opts.name) or nil,
    pill = opts.pill and {tostring(opts.pill[1]), opts.pill[2]} or nil,
    context = opts.context and tostring(opts.context) or nil,
    right = right,
    reserve = opts.reserve,
    focused = focused,
    mark = g.mark,
    ellipsis = g.ellipsis,
  })
  buf:fill(0, 0, buf.width, 1, " ", laid.plain)
  for _, piece in ipairs(laid.pieces) do
    buf:text(piece.x, 0, piece.text, piece.group)
  end
  return buf:sub(0, 1, buf.width, buf.height - 1)
end

--- The live parts that the screen being drawn lists, or nil (see "Live
--- parts" below).
local recording: Live

--- A row that the kernel draws, as a live part: the view that describes
--- it, and the stamp it was described with now. A live frame describes it
--- again only when its stamp changes, or when the view gives none.
local function bar_part(buf: Buf, view: View, width: integer): LivePart
  local stamp: Stamp = view.live_stamp and function(): string return view:live_stamp(width) end or nil
  return { buf = buf, bar = view, width = width, stamp = stamp, last = stamp and stamp() or nil }
end

--- What is shown on a screen too small to draw on: the status line, the
--- command line, and in the middle how big the screen is and needs to be.
local function too_small(buf: Buf)
  local w, h = buf.width, buf.height
  local g = paw.draw.g
  local lines = {
    "Terminal too small: " .. w .. (g.ellipsis == "…" and "×" or "x") .. h,
    "needs " .. M.min_width .. (g.ellipsis == "…" and "×" or "x") .. M.min_height,
  }
  local top = math.max(0, math.floor((h - 2 - #lines) / 2))
  for i, line in ipairs(lines) do
    local x = math.max(0, math.floor((w - api.str_width(line)) / 2))
    buf:text(x, top + i - 1, line, i == 1 and "TooSmallTitle" or "TooSmall")
  end
  M.rects = {}
  for i, name in ipairs({ "status", "cmdline" }) do
    local y = h - 3 + i
    local view = M.views:get(name)
    if view and y >= 0 then
      M.rects[#M.rects + 1] = { name = name, x = 0, y = y, w = w, h = 1 }
      buf:fill(0, y, w, 1, " ", backgrounds[name])
      local kind = view.bar and view:bar(w)
      if kind and recording then
        api.ui_draw_bar(kind, buf.x, buf.y + y, w)
        recording[#recording + 1] = bar_part(buf:sub(0, y, w, 1), view, w)
      else
        draw(view, buf:sub(0, y, w, 1), { focused = false, x = 0, y = y })
      end
    end
  end
end

--- True when the screen shows pixels in a strip, under the cells when
--- `under`: the terminal can, and `paw.opt.graphics` is not false.
function M.can_picture(under?: boolean): boolean
  if opt.graphics == false or not M.screen then return false end
  local caps = api.ui_caps()
  return caps.pixels and (caps.under or not under) or false
end

--- Keep an area of a buffer for pixels: see `Buf:strip`. Where it is kept
--- is in `paw.ui.rects.surfaces`: `{ key, name, win, x, y, w, h, cell = {
--- w, h }, under, draw, paint }` each, in cells of the screen (`name` the
--- view that kept it, `win` the id of its window, `paint` for a view's
--- whole drawing, `buf:surface`).
function M.strip(buf: Buf, x: number, y: number, w: number, h: number, opts?: StripOptions): boolean
  opts = opts or {}
  if opt.graphics == false then return false end
  if not M.screen then
    -- A view drawn in cells for a window (`M.render_scene`,
    -- `paw.canvas.paint_cells`): the window draws the strip's picture with
    -- the cells, under their text.
    if not (M.pictures and opts.draw and opts.under) then return false end
    local px, py, pw, ph = math.floor(buf.x + x), math.floor(buf.y + y), math.floor(w), math.floor(h)
    local x0, y0 = math.max(px, buf.cx), math.max(py, buf.cy)
    local x1, y1 = math.min(px + pw, buf.cx + buf.cw), math.min(py + ph, buf.cy + buf.ch)
    if x1 <= x0 or y1 <= y0 then return false end
    M.pictures[#M.pictures + 1] = { x = x0, y = y0, w = x1 - x0, h = y1 - y0, left = x0 - px, top = y0 - py,
      whole_w = pw, whole_h = ph, draw = opts.draw }
    return true
  end
  if not M.can_picture(opts.under) then return false end
  local caps = api.ui_caps()
  local name = opts.view or M.drawing
  local win = M.drawing_win
  local key = opts.key or (tostring(name) .. "#" .. tostring(win and win.id or "float"))
  local sx, sy, sw, sh = math.floor(buf.x + x), math.floor(buf.y + y), math.floor(w), math.floor(h)
  if opts.paint then
    -- A view's paint lays out what shows of it.
    local x0, y0 = math.max(sx, buf.cx), math.max(sy, buf.cy)
    sx, sy, sw, sh = x0, y0, math.min(sx + sw, buf.cx + buf.cw) - x0, math.min(sy + sh, buf.cy + buf.ch) - y0
  end
  local index = api.grid_surface(key, sx, sy, sw, sh, buf.cx, buf.cy, buf.cw, buf.ch, opts.under == true)
  if not index then return false end
  -- What shows of it inside the buffer.
  local x0, y0 = math.max(sx, buf.cx), math.max(sy, buf.cy)
  local x1, y1 = math.min(sx + sw, buf.cx + buf.cw), math.min(sy + sh, buf.cy + buf.ch)
  M.rects.surfaces = M.rects.surfaces or {}
  table.insert(M.rects.surfaces, {
    key = key, name = name, win = win and win.id, index = index, x = x0, y = y0, w = x1 - x0, h = y1 - y0,
    left = x0 - sx, top = y0 - sy, whole_w = sw, whole_h = sh,
    cell = caps.cell, under = opts.under == true, draw = opts.draw, paint = opts.paint,
  })
  return true
end

--- Keep an area of a buffer for a view's pixels: see `Buf:surface`. A
--- strip, kept for the view's window, whose drawing is the view's `paint`.
function M.surface(buf: Buf, x: number, y: number, w: number, h: number, name?: string): boolean
  name = name or M.drawing
  local view = M.views:get(name)
  if not (view and view.paint) then return false end
  return M.strip(buf, x, y, w, h, { view = name, paint = true })
end

--- Paint what the views kept strips for, once the screen is drawn.
local function paint_surfaces()
  local caps = api.ui_caps()
  for _, s in ipairs(M.rects.surfaces or {}) do
    local cw, ch = s.cell.w, s.cell.h
    local w, h = s.w * cw, s.h * ch
    local ops: {types.CanvasOp}
    if s.draw then
      -- The whole strip, of which `view` shows: a strip partly off its
      -- window draws what shows and a piece's width either side of it.
      ops = paw.canvas.draw(s.draw, {
        w = s.whole_w * cw, h = s.whole_h * ch, cell = s.cell as contracts.StripPixels.Cell, fg = caps.fg, bg = caps.bg,
        view = { x = s.left * cw, y = s.top * ch, w = w, h = h },
      })
    else
      local drawing = paw.canvas.paint(s.name, w, h, {
        surface = true, glyphs = true, cell = s.cell, colors = { fg = caps.fg, bg = caps.bg },
      })
      ops = drawing and drawing.ops
    end
    api.grid_surface_ops(s.index, ops or {})
  end
end

-- Live parts: what moves on its own as the song plays (the playhead, the
-- meters, the status line's clock), on the terminal's screen. The kernel
-- keeps the frame drawn last and what was under each live part. Between
-- whole frames, `render_live` draws only these parts again, with the
-- values of now, and the kernel sends the cells that changed. A view says
-- that it draws all that moves in it as live parts with `view.live_roles`
-- (the roles of its marks bound to live values, as for a window), or that
-- nothing in it moves on its own with `view.still`.
local live: Live           -- the live parts of the seat's screen: `{ buf, draw }` each
local refreshing: Refreshing     -- the live values of now, while the parts are drawn again
-- The one table of live values, and the meters read, a table each for as
-- long as paw runs: a live frame makes no new ones.
local now_values: Refreshing = { frame = 0 }
local meters: {integer:Meter} = {}
-- The transport of the frame being drawn (`M.transport`).
local frame_transport: types.Transport
--- What moves, as `paw.api.live_frame` gave it for the frame being drawn.
local frame_live: types.LiveFrame

--- The live parts that a window drew, and the stamp of the values that
--- each drew, for when the kernel puts the window back. A view with
--- `stamp(self, ctx)` gives a text of all that its drawing reads, and the
--- kernel keeps the cells of each window of the view under that text
--- (`paw.api.ui_compose`). On a later whole frame, a window with the same
--- text gets its cells back, and the view does not draw it. The kernel
--- forgets kept cells when a highlight group changes. The live parts that
--- the window drew (the playhead, the meters) come back too: the kernel
--- puts them back on the grid, and the screen lists them again from here.
local record WindowParts
  parts: Live
  lasts: {string}
end

--- The live parts of each window, by its key (`window_key`).
local window_parts: {string:WindowParts} = {}

--- A window of the frame that the kernel composes: what its view draws
--- with, and whether it drew in this frame.
local record FrameDraw
  key: string
  --- The window is a row that the kernel draws.
  bar: boolean
  --- What draws a box over the windows, in place of a view.
  paint: function(inside: Buf)
  view: View
  area: Buf
  ctx: RenderContext
  background: string
  lead: Node
  frame: string
  followed: boolean
  drawn: boolean
end

--- The windows of the frame that the kernel composes now, in order.
local frame_windows: {FrameDraw} = {}

--- What the whole frame drawn last gives a move of the cursor alone
--- (`M.moved`): the one window, with the keyboard, whose view draws the
--- move, and the rows along the bottom that the kernel draws.
local record MoveBar
  view: View
  width: integer
end
local record Move
  view: View
  area: Buf
  ctx: RenderContext
  bars: {MoveBar}
  seat: integer
end
local move: Move
seats.keep("ui.live", function(): Live return live end, function(l: Live) live = l end, function(): Live return nil end)

--- True if a live part drawn now is one of the terminal's screen.
function M.live_drawing(): boolean
  return recording ~= nil
end

--- The transport as `paw.api.transport_get` gives it. While a frame is
--- drawn, the one read first in that frame: the status line, the ruler
--- and the views read it once between them.
function M.transport(): types.Transport
  if not M.screen then return api.transport_get() end
  if not frame_transport then frame_transport = api.transport_get() end
  return frame_transport
end

--- What moves by itself (`paw.api.live_frame`): the transport and the
--- engine. While a frame is drawn it is read once for all that draws in
--- it, and it is the same table until the frame ends.
function M.live_values(): types.LiveFrame
  if not M.screen then return api.live_frame() end
  if not frame_live then frame_live = api.live_frame() end
  return frame_live
end

-- Draw a live part: `part`, kept from the frame before, or a new one
-- with its `stamp` and the text `last` that it gave.
local function live_part(part: LivePart, buf: Buf, draw_part: function(b: Buf), stamp?: Stamp, last?: string)
  local index = api.grid_live_begin(buf.x, buf.y, buf.width, buf.height, buf.cx, buf.cy, buf.cw, buf.ch)
  local was = recording
  recording = nil  -- what it draws inside is part of it, and moves
  local ok, result = pcall(draw_part, buf) as (boolean, string)
  recording = was
  if index then
    api.grid_live_end(index)
    recording[#recording + 1] = part or { buf = buf, draw = draw_part, stamp = stamp, last = last }
  end
  if not ok then error(result, 0) end
end

--- List `count` live parts that the kernel added to the screen as it drew
--- a window (`paw.api.arrange_paint`), in the order that it added them.
--- The kernel draws them again by itself.
function M.kernel_live(count: integer)
  if not recording then return end
  for _ = 1, count do
    recording[#recording + 1] = { kernel = true }
  end
end

--- Draw a live part on `buf`: `draw(buf)` draws it, now and each time it
--- is drawn again by itself. With `stamp`, a function that gives a text of
--- the values the part is drawn from (nil: unknown), the part is drawn
--- again only when that text changes; its cells stay as they were drawn.
function M.live(buf: Buf, draw_part: function(b: Buf), stamp?: Stamp)
  if not recording then return draw_part(buf) end
  local last: string = nil
  if stamp then
    -- What it is drawn from, read before it is drawn, so that a value that
    -- moves on while it is drawn shows on the next frame.
    local fine, got = pcall(stamp) as (boolean, string)
    last = fine and got or nil
  end
  live_part(nil, buf, draw_part, stamp, last)
end

-- Kept windows: the stamps -------------------------------------------------

--- What every window's drawing can read, read once for a whole frame: the
--- project and the events sent so far (`paw.events.stamp()`: an edit, an
--- option, the mode, a chord read again), the moves of the cursors, which
--- send no event (`paw.api.cursor_revision`), and the transport.
local function frame_stamp(): string
  local t = M.transport()
  return table.concat({
    events.stamp(),
    api.cursor_revision(),
    tostring(t.playing),
    tostring(t.recording),
    t.take or "",
    t.position,
    tostring(t.loop_enabled),
    t.loop_start,
    t.loop_end,
    tostring(t.punch_enabled),
    t.punch_start,
    t.punch_end,
  }, " ")
end

--- True when the window of `ctx` gets the keys: it has the keyboard, and
--- no menu takes the keys from it.
local function gets_keys(ctx: RenderContext): boolean
  return ctx.focused and not (M.menu_open and M.menu_open())
end

--- The stamp of a window: the view's own `stamp`, with what the screen
--- gives it (its place, its background, its winbar, whether it has the
--- keyboard) and `frame` (the
--- `frame_stamp`). Nil when the window is drawn whatever it shows: its view
--- has no stamp, the window has the keyboard and no menu takes the keys
--- from it, or the screen is not the terminal's.
local function window_stamp(view: View, area: Buf, ctx: RenderContext, background: string, frame: string): string
  if not (view.stamp and recording) or gets_keys(ctx) then return nil end
  if ctx.win then L.bind(ctx.win as Node) end
  -- A view with instances gives the stamp of the window's instance.
  local mine = ctx.win and L.instance_of(ctx.win as Node)
  local ok, own = pcall(view.stamp, mine and mine as View or view, ctx) as (boolean, string)
  if not ok or own == nil then return nil end
  local winbar = paw.statusline and paw.statusline.winbar(view.name, ctx.focused == true)
  return table.concat({own, frame, area.x, area.y, area.width, area.height, background or "", winbar or "", tostring(ctx.focused == true)}, "\n")
end

--- The key that the screen keeps a window under: by its seat and its
--- window, or by its view for a bar (the status line).
local function window_key(win: Node, name: string): string
  return "window:" .. seats.current .. ":" .. (win and tostring(win.id) or name)
end

-- Kept windows: the drawing -------------------------------------------------

--- Draw the window `index` of the frame that the kernel composes
--- (`paw._kernel.render_view`). Its live parts are its own list, which
--- the screen lists again after the kernel puts the window back.
function M.render_window(index: integer)
  local w = frame_windows[index]
  local view, ctx, background = w.view, w.ctx, w.background
  local parts: Live = {}
  local was = recording
  recording = parts
  local ok, err = pcall(function()
    if w.paint then return w.paint(w.area) end
    if w.lead and not w.followed then L.time_follow(w.lead, ctx.win as Node) end
    if view.live_part then
      -- All of it moves (the status line's clock): a live part.
      M.live(w.area, function(b: Buf)
        if background then b:fill(0, 0, b.width, b.height, " ", background) end
        draw(view, b, ctx)
      end, view.live_stamp and function(): string return view:live_stamp(w.area.width) end)
    else
      draw(view, w.area, ctx)
    end
  end) as (boolean, string)
  recording = was
  w.drawn = true
  local lasts: {string} = {}
  for i, part in ipairs(parts) do lasts[i] = part.last end
  window_parts[w.key] = { parts = parts, lasts = lasts }
  if not ok then error(err, 0) end
end

--- The stamp of the window `index` of the frame that takes its time from
--- the window with the keyboard: the kernel asks it after that window is
--- drawn, so the window takes the time first.
local function late_stamp(index: integer): string
  local w = frame_windows[index]
  L.time_follow(w.lead, w.ctx.win as Node)
  w.followed = true
  return window_stamp(w.view, w.area, w.ctx, w.background, w.frame)
end

--- List the live parts of each window of the frame, in order: the parts
--- that a window drew now, or the parts of a window that the kernel put
--- back, with the values that they drew then.
local function list_window_parts(kept: {boolean})
  for i, w in ipairs(frame_windows) do
    if w.bar then recording[#recording + 1] = bar_part(w.area, w.view, w.area.width) end
    local mine = (kept[i] or w.drawn) and window_parts[w.key]
    for j, part in ipairs(mine and mine.parts or {}) do
      if kept[i] then part.last = mine.lasts[j] end
      recording[#recording + 1] = part
    end
  end
end

--- The characters of the edges of windows, for the kernel.
local function frame_glyphs(): types.FrameGlyphs
  local g = paw.draw.g
  return { rule = g.rule, tl = g.tl, tr = g.tr, bl = g.bl, br = g.br, h = g.h, v = g.v }
end

local function meter_of(values: Refreshing, id: integer): Meter
  local m = meters[id]
  if not m then
    m = { levels = { 0, 0 } }
    meters[id] = m
  end
  if m.frame ~= values.frame then
    local l, r, hold, clipped = paw.draw.part_peak(id)
    m.levels[1], m.levels[2], m.hold, m.clipped, m.frame = l, r, hold, clipped, values.frame
  end
  return m
end

-- The position of the playhead in a live frame: read once, without the
-- transport's table.
local function live_position(values: Refreshing): number
  if not values.position then
    values.position = M.live_values().position
  end
  return values.position
end

--- A text of the live value `bind` now (`position` or `meter:<id>`), to
--- tell whether a part bound to it changed: nil for any other value.
function M.live_stamp(bind: string): string
  if bind == "position" then
    return tostring(refreshing and live_position(refreshing) or M.transport().position)
  elseif bind:sub(1, 6) == "meter:" then
    local id = (tonumber(bind:sub(7)) or 0) as integer
    local l, r, hold, clipped: number, number, number, boolean
    if refreshing then
      local m = meter_of(refreshing, id)
      l, r, hold, clipped = m.levels[1], m.levels[2], m.hold, m.clipped
    else
      l, r, hold, clipped = paw.draw.part_peak(id)
    end
    return tostring(l) .. " " .. tostring(r) .. " " .. tostring(hold) .. (clipped and "!" or "")
  end
  return nil
end

--- While a live part is drawn again: set the props of a mark bound to
--- `bind` (`position`, `meter:<id>`, or a value that a view's
--- `live_values()` gives) to the values of now.
function M.live_value(bind: string, props: contracts.MarkProps)
  local values = refreshing
  if not values then return end
  local set = props as Bound
  if bind == "position" then
    set.at = live_position(values)
  elseif bind:sub(1, 6) == "meter:" then
    local m = meter_of(values, (tonumber(bind:sub(7)) or 0) as integer)
    local p = props as {string:{number} | number | boolean}
    p.levels, p.hold, p.clipped = m.levels, m.hold, m.clipped
  else
    if not values.views then
      values.views = {}
      for _, view in pairs(M.views:entries()) do
        if type(view.live_values) == "function" then
          local ok, got = pcall(view.live_values) as (boolean, contracts.LiveValues)
          if ok and type(got) == "table" then values.views[#values.views + 1] = got end
        end
      end
    end
    for _, got in ipairs(values.views) do
      for _, group in pairs(got) do
        local v = type(group) == "table" and group[bind] or nil
        if type(v) == "table" then
          for k, x in pairs(v) do set[k] = x end
          return
        end
      end
    end
  end
end

--- Whether the screen can be drawn by its live parts only: each view on
--- it says what moves in it (`view.live_roles`) or that nothing does
--- (`view.still`), and none must be drawn whole now (`view:moving()`).
-- Asked on each frame of what moves: the windows bound to another
-- window's state by `fits`, to put back when there are any.
local rebound = false

--- True when the view `name` draws nothing that moves outside its live
--- parts: it says so, or the kernel draws its surface.
local function draws_still(view: View, name: string): boolean
  return (view.live_roles or view.still or view.live_part or (paw.surface and paw.surface.shows(name))) as boolean
end

local function fits(name: string, win?: Node): boolean
  local view = M.views:get(name)
  if not view then return true end
  if not draws_still(view, name) then return false end
  if view.moving then
    if win and L.bound(name) ~= win then
      L.bind(win)
      rebound = true
    end
    local moving = view:moving()
    if moving then return false end
  end
  return true
end

--- True if no view on the screen draws what moves outside its live parts,
--- and none must be asked whether it moves: a frame of the live parts can
--- then run with no Lua when the kernel draws each live part.
local function views_still(): boolean
  local function still(name: string): boolean
    local view = M.views:get(name)
    if not view then return true end
    local asked = view.moving and not (view.kernel_moving and view:kernel_moving())
    return draws_still(view, name) and not asked
  end
  for _, r in ipairs(M.rects) do
    if not still(r.name) then return false end
  end
  return not (M.float and not still(M.float.name))
end

local function only_live(): boolean
  rebound = false
  local result = true
  for _, r in ipairs(M.rects) do
    local view = M.views:get(r.name)
    -- The window is looked for only when its view asks `moving`.
    local win = r.win and view and view.moving and L.find_id(M.layout, r.win) or nil
    if not fits(r.name, win) then
      result = false
      break
    end
  end
  result = result and not (M.float and not fits(M.float.name))
  if rebound then L.settle() end
  return result
end

-- What `M.live` lists while the live parts are drawn again: the screen
-- keeps its list of them, so this one is emptied and used each time.
local spare_live: Live = {}

-- What each live part is drawn from now, by its place, while the live
-- parts are drawn again: one table for all frames.
local live_stamps: {string} = {}

-- Draw the parts of `parts` again, listed in `into`. A part whose stamp
-- did not change keeps its cells, unless a part before it changed what is
-- under it (then the kernel says no).
local function redraw_live(parts: Live, into: Live)
  api.grid_live_restore()
  for i = #into, 1, -1 do into[i] = nil end
  recording = into
  for i, part in ipairs(parts) do
    local now = live_stamps[i]
    if part.kernel then
      api.grid_live_kernel(i)
      into[#into + 1] = part
    elseif part.bar then
      -- The kernel draws a bar on each frame, as the values it binds move.
      -- It is described again only when what Lua gives it changes.
      if now == nil or now ~= part.last then
        part.last = now
        part.bar:bar(part.width)
      end
      api.grid_live_kernel(i)
      into[#into + 1] = part
    elseif now ~= nil and now == part.last and api.grid_live_keep(i) then
      into[#into + 1] = part
    else
      -- The list of parts stays the one of the whole frame: it keeps what
      -- each was drawn from last.
      part.last = now
      live_part(part, part.buf, part.draw)
    end
  end
end

--- Draw the live parts of the screen again, on the frame drawn last.
--- Called by the kernel (`paw.api.ui_redraw_live`). False when the screen
--- must be drawn whole instead.
function M.render_live(buf: Buf): boolean
  if not (live and live.width == buf.width and live.height == buf.height) then return false end
  -- The views say whether they move with the transport of this frame.
  M.screen, frame_transport, frame_live = true, nil, nil
  if not only_live() then
    M.screen, frame_transport, frame_live = false, nil, nil
    return false
  end
  now_values.frame, now_values.position, now_values.views = now_values.frame + 1, nil, nil
  refreshing = now_values
  view_state.frame_start()
  local parts, into = live, spare_live
  -- What each part is drawn from now: when none changed, the frame stays.
  local changed = false
  for i, part in ipairs(parts) do
    local now: string = nil
    if part.stamp then
      local fine, got = pcall(part.stamp) as (boolean, string)
      now = fine and got or nil
    end
    live_stamps[i] = now
    changed = changed or part.bar ~= nil or part.kernel or now == nil or now ~= part.last
  end
  if not changed then
    view_state.frame_end()
    refreshing, M.screen, frame_transport, frame_live = nil, false, nil, nil
    api.grid_live_still()
    return true
  end
  local ok, err = pcall(redraw_live, parts, into) as (boolean, string)
  view_state.frame_end()
  -- A part of a view with a state for each window bound that window's.
  L.settle()
  recording, refreshing, M.screen, frame_transport, frame_live = nil, nil, false, nil, nil
  api.grid_live_seal()
  if not ok then
    live = nil
    error(err, 0)
  end
  return true
end

--- A move of the cursor alone since the whole frame drawn last
--- (`paw._kernel.moved`): the window with the keyboard draws again what
--- shows the cursor (`View.moved`), and the rows that the kernel draws are
--- described again. False, with nothing drawn, when the frame must be
--- whole: the screen shows another window or a float, or the view cannot.
function M.moved(): boolean
  local w = move
  if not (w and w.view and live and w.seat == seats.current) then return false end
  M.screen = true
  M.drawing_win = w.ctx.win as Node
  M.draws = M.draws + 1
  L.bind(w.ctx.win as Node)
  local own = L.instance_of(w.ctx.win as Node)
  view_state.frame_start()
  local ok, done = pcall(w.view.moved, own and own as View or w.view, w.area, w.ctx) as (boolean, boolean | string)
  view_state.frame_end()
  M.drawing_win, M.screen = nil, false
  if not ok then error(done, 0) end
  if done ~= true then return false end
  for _, row in ipairs(w.bars) do row.view:bar(row.width) end
  return true
end

--- Draw the whole screen. Called by the kernel.
function M.render(buf: Buf)
  L.current()
  move = nil
  M.screen, frame_transport, frame_live = true, nil, nil
  recording = {}
  derived.frame_start()
  view_state.frame_start()
  local ok, err = pcall(M.render_screen, buf) as (boolean, string)
  view_state.frame_end()
  derived.frame_end()
  live, recording = recording, nil
  live.width, live.height = buf.width, buf.height
  api.grid_live_seal()
  M.screen, frame_transport, frame_live = false, nil, nil
  if not ok then
    live = nil
    api.ui_live_lua(true)
    error(err, 0)
  end
  api.ui_moves(move ~= nil and move.view ~= nil)
  api.ui_live_lua(not views_still())
end

--- The box of `K` over the windows (with the hover, below).
local hover_overlay: function(buf: Buf): Overlay

--- The tab line, a row that the kernel draws (`paw.api.tabrow_set`). The
--- labels of the tabs are where a click finds them.
local tabline_view: View = {
  name = "tabline",
  bar = function(_: View, width: integer): types.Bar
    local mark = paw.draw.g.mark
    local titles: {string} = {}
    local spans: {L.Span} = {}
    local x = 0
    for i, t in ipairs(M.tabs) do
      titles[i] = L.tab_title(t)
      local used = math.min(api.str_width((i == M.tab and mark or " ") .. i .. " " .. titles[i] .. " "), math.max(0, width - x))
      spans[i] = { x = x, w = used }
      x = x + used + 1
    end
    if M.rects.tabline then M.rects.tabline.spans = spans end
    api.tabrow_set({ tabs = titles, current = M.tab, mark = mark, right = paw.statusline.tabline_row(width) })
    return "tabs"
  end,
  live_stamp = function(_: View, width: integer): string
    local out: {string} = { tostring(M.tab), paw.statusline.stamp(width, "tabline") }
    for _, t in ipairs(M.tabs) do out[#out + 1] = L.tab_title(t) end
    return table.concat(out, "\0")
  end,
}

--- Compose the windows of `plan` (`paw.api.ui_compose`), whose drawing
--- is in `frame_windows`, and list their live parts.
local function compose(plan: {types.FrameWindow})
  local composed = api.ui_compose(plan, frame_glyphs(), opt.check_stamps == true, late_stamp)
  list_window_parts(composed.kept)
  frame_windows = {}
  for _, miss in ipairs(composed.misses) do
    M.stamp_misses[#M.stamp_misses + 1] = miss
    api.log(miss)
  end
end

--- The float that has the keys: its view inside a box, and its keys
--- along the bottom line of the box, as on the key line.
local function float_overlay(buf: Buf): Overlay
  local r = float_rect(buf.width, buf.height)
  if r.w <= 2 or r.h <= 2 then return nil end
  local inside: ScreenRect = { name = r.name, x = r.x + 1, y = r.y + 1, w = r.w - 2, h = r.h - 2 }
  M.rects[#M.rects + 1] = inside
  local view = M.views:get(r.name)
  return {
    key = "float", x = inside.x, y = inside.y, w = inside.w, h = inside.h, box = true, border = "BorderFocus", title = M.float.title,
    paint = function(b: Buf)
      draw(view, b, { focused = true, x = inside.x, y = inside.y })
      local entries: {KeyHint} = {}
      if M.keybar and M.keybar.lines[r.name] then entries = M.keybar.entries() end
      if #entries > 0 and inside.w > 12 then
        local footer = buf:sub(r.x + 2, r.y + r.h - 1, inside.w - 2, 1)
        local used = paw.draw.keys(footer, 1, 0, entries, inside.w - 4, "FloatFooter")
        if used > 0 then
          footer:text(0, 0, " ", "FloatFooter")
          footer:text(used + 1, 0, " ", "FloatFooter")
        end
      end
    end,
  }
end

--- The keys that can follow a half-typed command, in a box along the
--- bottom of the screen.
local function hints_overlay(buf: Buf): Overlay
  if not opt.hints then return nil end
  local hints, title = keymap().hints()
  if not hints then return nil end
  local width = 0
  for _, hint in ipairs(hints) do width = math.max(width, api.str_width(hint.key) + api.str_width(hint.desc) + 4) end
  width = math.min(width, buf.width - 2)
  local columns = math.max(1, math.floor((buf.width - 2) / width))
  local rows = math.min(math.ceil(#hints / columns), buf.height - 6)
  if rows < 1 then return nil end
  local stamp: {string} = { title or "", tostring(width), paw.draw.g.ellipsis }
  for i, hint in ipairs(hints) do stamp[i + 3] = hint.key .. "\t" .. hint.desc end
  return {
    key = "hints", x = 1, y = buf.height - 3 - rows, w = buf.width - 2, h = rows, box = true, border = "BorderFocus", title = title,
    stamp = table.concat(stamp, "\n"),
    paint = function(inner: Buf)
      for i, hint in ipairs(hints) do
        local col, row = math.floor((i - 1) / rows), (i - 1) % rows
        if col < columns then
          local x = col * width
          local used = inner:text(x + 1, row, hint.key, "HintKey")
          inner:text(x + 2 + used, row, util.fit(hint.desc, math.max(1, width - used - 3)), "Normal")
        end
      end
    end,
  }
end

--- The boxes over the windows of the screen `buf`, from the bottom one.
local function overlays(buf: Buf): {Overlay}
  local list: {Overlay} = {}
  local function add(o: Overlay)
    if o and o.w > 0 and o.h > 0 then list[#list + 1] = o end
  end
  if M.hovered then add(hover_overlay(buf)) end
  if M.float and M.views:get(M.float.name) then add(float_overlay(buf)) end
  add(hints_overlay(buf))
  for _, o in ipairs(M.popup_overlays and M.popup_overlays(buf.width, buf.height) or {}) do add(o) end
  for _, o in ipairs(M.menu_overlays and M.menu_overlays(buf.width, buf.height) or {}) do add(o) end
  return list
end

--- Compose the boxes over the windows of the screen `buf`: the kernel
--- draws the edge of each and puts back the inside of each one whose
--- stamp stays. Call it after the windows are composed: a box next to
--- the cursor reads where the view drew its cursor in this frame.
local function compose_overlays(buf: Buf)
  local plan: {types.FrameWindow} = {}
  frame_windows = {}
  for i, o in ipairs(overlays(buf)) do
    plan[i] = {
      key = "overlay:" .. seats.current .. ":" .. o.key, view = o.key, x = o.x, y = o.y, w = o.w, h = o.h,
      edge = o.box and "box" or nil, border = o.box and (o.border or "Border") or nil, title = o.box and o.title or nil,
      stamp = o.stamp, overlay = true,
    }
    frame_windows[i] = { key = plan[i].key, area = buf:sub(o.x, o.y, o.w, o.h), paint = o.paint, bar = false }
  end
  if #plan > 0 then
    move.view = nil
    compose(plan)
  end
end

--- Draw the whole screen into `buf`: the tab's windows, floats, the status
--- and command lines.
function M.render_screen(buf: Buf)
  buf:fill(0, 0, buf.width, buf.height, " ", "Normal")
  api.ui_mouse(opt.mouse ~= false)
  if buf.width < M.min_width or buf.height < M.min_height then return too_small(buf) end
  local sizes_before = M.rects.sizes or {}
  M.rects = M.arrange(buf.width, buf.height)
  local current = L.current()
  -- A time bound window with the keyboard is drawn first, and the other
  -- time bound windows take its time before they are drawn.
  local lead, followers = L.time_lead()
  local order: {ScreenRect} = {}
  for i, r in ipairs(M.rects) do order[i] = r end
  for i, r in ipairs(order) do
    if lead and r.win == lead.id and r.after ~= "box" then
      table.insert(order, 1, table.remove(order, i))
      break
    end
  end
  local sizes: {integer:string} = {}
  local resized: {integer} = {}
  local frame = frame_stamp()
  local windows = 0
  move = { bars = {}, seat = seats.current }
  local plan: {types.FrameWindow} = {}
  frame_windows = {}
  for _, r in ipairs(order) do
    local view = M.views:get(r.name)
    if view and r.w > 0 and r.h > 0 then
      local win = r.win and L.find_id(M.layout, r.win)
      local focused = M.focused == r.name and (not win or win == current)
      local edge: types.WindowEdge = nil
      if r.after == "rule" and r.w > 1 then
        -- A rule between this view and the one on its left.
        edge, r.x, r.w = "rule", r.x + 1, r.w - 1
      elseif r.after == "box" and r.w > 2 and r.h > 2 then
        edge, r.x, r.y, r.w, r.h = "box", r.x + 1, r.y + 1, r.w - 2, r.h - 2
      end
      local area = buf:sub(r.x, r.y, r.w, r.h)
      local follower = win and followers and followers[win.id]
      local ctx: RenderContext = { focused = focused, x = r.x, y = r.y, win = win, follower = follower or nil }
      local background = backgrounds[r.name]
      local window: types.FrameWindow = {
        key = window_key(win, r.name), view = r.name, window = win and win.id, x = r.x, y = r.y, w = r.w, h = r.h,
        edge = edge, border = edge == "box" and (focused and "BorderFocus" or "Border") or nil, background = background,
      }
      local kind = not win and view.bar and view:bar(r.w) or nil
      if not kind then windows = windows + 1 end
      if kind then
        window.bar = kind
        move.bars[#move.bars + 1] = { view = view, width = r.w }
      elseif win and (r.w < L.min_width or r.h < (focusable(r.name) and 2 or 1)) then
        local size = L.min_width .. (paw.draw.g.ellipsis == "…" and "×" or "x") .. (focusable(r.name) and 2 or 1)
        local needs = "needs " .. size
        window.small = util.fit(api.str_width(needs) <= r.w and needs or size, r.w)
        if view.placeholder then view:render() end
      elseif win and paw.surface and paw.surface.shows(r.name) then
        window.surface = win.id
        window.focused = focused or nil
        window.mouse = view.on_mouse and "view" or view.on_box and "box" or nil
      elseif follower and not view.live_part then
        window.late_stamp = true
      elseif not view.live_part then
        window.stamp = window_stamp(view, area, ctx, background, frame)
      end
      if focused and win and view.moved and not window.small and not follower then
        move.view, move.area, move.ctx = view, area, ctx
      end
      plan[#plan + 1] = window
      frame_windows[#plan] = {
        key = window.key, view = view, area = area, ctx = ctx, background = background, lead = follower and lead or nil,
        frame = frame, bar = kind ~= nil,
      }
      if win then
        sizes[win.id] = r.w .. "x" .. r.h
        if sizes_before[win.id] and sizes_before[win.id] ~= sizes[win.id] then resized[#resized + 1] = win.id end
      end
    end
  end
  if windows ~= 1 then move.view = nil end
  if M.rects.tabline then
    plan[#plan + 1] = { key = window_key(nil, "tabline"), view = "tabline", x = 0, y = 0, w = buf.width, h = 1, bar = tabline_view:bar(buf.width) }
    frame_windows[#plan] = { key = plan[#plan].key, view = tabline_view, area = buf:sub(0, 0, buf.width, 1), bar = true }
  end
  compose(plan)
  M.rects.sizes = sizes
  L.settle()
  if #resized > 0 then
    paw.after_turn(function()
      for _, id in ipairs(resized) do events.emit(win_resized, { win = id }) end
    end)
  end
  compose_overlays(buf)
  paint_surfaces()
end

--- Draw one view alone on a buffer of its own. A window of a graphical
--- frontend shows the result (see `paw.canvas.open_view`). A pane of its
--- main area also shows a window of the layout this way (`M.view_win`,
--- while paw draws it). Braille shows there as dots (`paw.canvas`),
--- because the font has no braille.
function M.render_view(name: string, buf: Buf)
  M.screen = false
  local view = M.views:get(name)
  buf:fill(0, 0, buf.width, buf.height, " ", backgrounds[name] or "Normal")
  if not view then return end
  local win = M.view_win
  local focused = M.focused == name
  local own = paw.canvas.open_views[name]
  if win and own and own.win == win then
    -- The view in a window of its own.
    focused = focused and paw.canvas.inside == name
  elseif win then
    focused = focused and win == L.current() and not (own and paw.canvas.inside == name)
  end
  draw(view, buf, { focused = focused, x = 0, y = 0, win = win })
end

--- Draw one view alone as a scene for a graphical frontend (see
--- crates/paw-scene). The scene is `w` by `h` units (fractions are
--- permitted). `cell` is the cell `{ w, h }` of the frontend in pixels, and
--- `win` is the window of the layout that it shows in, if any.
---
--- The text that `render_view` writes in whole cells becomes the runs and
--- fills of the scene. The strips that the view keeps under them become its
--- pictures. A view that paints is one picture of the whole area. The kernel
--- keeps the scene, and `paw.api.scene_end` tells what changed in it.
function M.render_scene(name: string, w: number, h: number, cell: types.Size, win?: Node)
  local view = M.views:get(name)
  api.scene_begin(w, h)
  if view and view.paint then
    local px = { w * cell.w, h * cell.h }
    if win then L.bind(win) end
    -- What the view marks over its picture (`ctx.marks`): roles that the
    -- frontend paints, such as a playhead that the live values move.
    local marks: {contracts.PaintMark} = {}
    local ok, drawing = pcall(paw.canvas.paint, name, px[1], px[2], { cell = cell, glyphs = true, marks = marks }) as (boolean, Drawing)
    L.settle()
    if not ok then error(drawing, 0) end
    api.scene_picture({ x = 0, y = 0, w = w, h = h }, { ops = drawing and drawing.ops or {}, px = px })
    for i, m in ipairs(marks) do
      local r: types.Rect = { x = m.x / cell.w, y = m.y / cell.h, w = m.w / cell.w, h = m.h / cell.h }
      local props: {string:Bound} = {}
      for k, v in pairs((m.props or {}) as {string:Bound}) do
        if k ~= "bind" then props[k] = v end
      end
      if api.scene_open(r, { role = m.role, props = props as role_props.Props, bind = m.props and m.props.bind, key = "mark:" .. i }) then api.scene_close() end
    end
    return
  end
  -- The roles it marks are nodes of the scene (paw/roles.tl).
  M.view_win, M.pictures, M.scene_drawing = win, {}, true
  local ok, err = pcall(api.scene_draw, name, math.floor(w), math.floor(h)) as (boolean, string)
  local pictures = M.pictures
  M.view_win, M.pictures, M.scene_drawing = nil, nil, nil
  L.settle()
  if not ok then error(err, 0) end
  for _, p in ipairs(pictures) do
    -- The whole strip, cut to the part that shows.
    local px: contracts.StripPixels = { w = p.whole_w * cell.w, h = p.whole_h * cell.h, cell = { w = cell.w, h = cell.h },
      view = { x = p.left * cell.w, y = p.top * cell.h, w = p.w * cell.w, h = p.h * cell.h } }
    api.scene_picture({ x = p.x - p.left, y = p.y - p.top, w = p.whole_w, h = p.whole_h }, {
      ops = paw.canvas.draw(p.draw, px), px = { px.w, px.h }, under = true,
      clip = { x = p.x, y = p.y, w = p.w, h = p.h },
    })
  end
end

--- Open a view in a float over the other views. It takes the keyboard
--- until `paw.ui.close()`. A float that an event handler or a timer opens
--- while keys that you typed wait opens after those keys ran, as a prompt
--- does (`paw.ui.after_typed_ahead`).
---   paw.ui.open("help", { title = "Keys", width = 80, height = 30 })
function M.open(name: string, opts?: FloatOptions)
  if not M.views:get(name) then error("no view `" .. tostring(name) .. "`", 2) end
  opts = opts or {}
  M.after_typed_ahead(function()
    M.float = {
      name = name, title = opts.title, width = opts.width, height = opts.height, top = opts.top,
      near_cursor = opts.near_cursor, back = M.float and M.float.back or M.focused,
      opened = api.frames_shown(),
    }
    M.focused = name
    api.ui_redraw()
  end)
end

float_squeezed = function(name: string)
  local width, height = M.size()
  M.open(name, { width = width - 4, height = height - 4 })
end

--- Close the float that has the keys, or the window of a view. With
--- no float, close the hover (`paw.ui.hover`).
function M.close()
  if M.hovered and not M.float then return M.hover_close() end
  if not M.float then
    -- A view drawn in a window of its own (`paw.canvas.open_view`) closes
    -- with it, as it would have closed floating.
    if paw.canvas.open_views[M.focused] then paw.canvas.close(M.focused) end
    return
  end
  M.focused = M.float.back
  M.float = nil
  api.ui_redraw()
end

--- A copy of an event with other fields laid over it.
local function merged(event: MouseEvent, extra: MouseEvent): MouseEvent
  local out: MouseEvent = {}
  for k, v in pairs(event as {string:Bound}) do (out as {string:Bound})[k] = v end
  for k, v in pairs(extra as {string:Bound}) do (out as {string:Bound})[k] = v end
  return out
end

--- A border between two windows held from a press: it follows the pointer.
local function hold_border(event: MouseEvent, border: L.Border, only_moved?: boolean)
  paw.mouse.grab(merged(event, { view_x = 0, view_y = 0 }), {
    drag = function(d: MouseEvent) L.drag_border(border, M.rects, d.x, d.y) end,
    up = function(u: MouseEvent)
      if u.moved or not only_moved then L.drag_border(border, M.rects, u.x, u.y) end
    end,
  })
end

local function route(event: MouseEvent)
  local tabline = M.rects.tabline
  if tabline and event.y == tabline.y and not M.float then
    -- A click on a tab goes to it.
    for i, span in ipairs(tabline.spans or {}) do
      if event.kind == "down" and event.x >= span.x and event.x < span.x + span.w then L.tab_go(i) end
    end
    return
  end
  local target: ScreenRect
  for _, r in ipairs(M.rects) do
    if event.x >= r.x and event.x < r.x + r.w and event.y >= r.y and event.y < r.y + r.h then target = r end
  end
  -- The rule between two windows side by side is a border to drag; so is
  -- the top row of a window below another, which the window hears first.
  local border = event.kind == "down" and not M.float and L.border_at(M.rects, event.x, event.y)
  if border and (border.dir == "h" or not target) then return hold_border(event, border) end
  -- A drag and its release belong to the view the button went down in,
  -- wherever the pointer has gone since.
  if event.kind == "down" then
    M.pressed = target and target.name
  elseif (event.kind == "drag" or event.kind == "up") and M.pressed then
    for _, r in ipairs(M.rects) do
      if r.name == M.pressed then target = r end
    end
    if event.kind == "up" then M.pressed = nil end
  end
  if M.float and (not target or target.name ~= M.float.name) then
    if event.kind == "down" then M.close() end
    return
  end
  if not target then return end
  local view = M.views:get(target.name)
  if not view then return end
  if event.kind == "down" and focusable(target.name) and not M.float then
    local win = target.win and L.find_id(M.layout, target.win)
    if win then L.enter(win) else M.focus(target.name) end
  end
  -- The view takes the pointer with the state of the window under it.
  local under = target.win and L.find_id(M.layout, target.win)
  if under then L.bind(under) end
  if paw.mouse.to_surface(target, event) then return end
  local e = merged(event, {
    x = event.x - target.x, y = event.y - target.y, view_x = target.x, view_y = target.y, w = target.w, h = target.h,
    win = target.win,
  })
  -- A hit region the view marked has it first (paw/roles.tl).
  if paw.roles.pointer(view, target.name, e) then return end
  if view.on_mouse then view:on_mouse(e) end
  -- A press on a window's top row that the window did not hold drags the
  -- border above it.
  if border and not paw.mouse.gesture() then hold_border(event, border, true) end
end

--- @internal
--- A press on the box `id` of the window `win` of a surface, which the
--- kernel took, or a move of a drag after it (`paw._kernel.box_press`): the
--- window gets the keyboard, and the view hears the box in `on_box`. A
--- drag off the boxes gives no `id`.
function M.box_pressed(win: integer, id: integer, event: MouseEvent)
  local w = L.find_id(M.layout, win)
  if not w then return end
  if event.kind == "down" and focusable(w.view) and not M.float then L.enter(w) end
  local view = M.views:get(w.view)
  if view and view.on_box then
    L.bind(w)
    view:on_box(id, event)
  end
  L.settle()
end

--- Send a mouse event to the view under the pointer, with coordinates
--- relative to that view (and `view_x`, `view_y`, `w`, `h`, the position of
--- the view). First, the floats over the views and a gesture in progress
--- get it (`paw.mouse`).
function M.mouse(event: MouseEvent)
  -- A click closes the hover, as a key does.
  if M.hovered and event.kind == "down" then M.hover_close() end
  if paw.mouse.take(event) then return end
  route(event)
  paw.mouse.done(event)
  L.settle()
end

--- @internal
--- A message that came (paw/messages.tl): in the piano roll, the next key
--- takes it off the command row, when it is still the one shown. The
--- kernel does it, so that the next key can run with no Lua. In the other
--- views the message stays until its time ends.
messages.show = function(message: Message)
  if M.focused == "pianoroll" then
    api.message_clear_at_key(message.serial)
  end
end

M.messages = api.messages

--- `paw.ui.message` reads the message that the kernel shows now. Set to
--- nil, the message goes from the command row. Any other value is an
--- error: `paw.notify` gives a message.
local meta: metatable<M> = {
  __index = function(_: M, key: string): Message
    if key == "message" then return api.message_shown() end
    return nil
  end,
  __newindex = function(self: M, key: string, value: Message)
    if key == "message" then
      if value ~= nil then
        error("paw.ui.message can only be set to nil, to take the message off the command row: paw.notify gives a message", 2)
      end
      api.message_clear()
      return
    end
    rawset(self as {string: Message}, key, value)
  end,
}
setmetatable(M, meta)
M.notify = messages.notify

-- Every group as it was defined, so that the colours can be made again for
-- a terminal that shows fewer of them (`paw.opt.termcolors`).
local defined: {string:Style} = {}
local set_raw = api.hl_set
local depth_sent = false

--- Tell the kernel how many colors the terminal shows: it makes the colors
--- of each group for it.
local function send_depth()
  depth_sent = true
  api.hl_depth(paw.draw.depth(), paw.draw.bright_backgrounds())
end

local function set(name: string, def: Style)
  if not depth_sent then send_depth() end
  -- A window draws the group as defined, whatever the terminal shows.
  local own = def is types.CellStyle and theme.terminal_form(def) or def
  set_raw(name, own, own ~= def and def or nil)
  -- Kept only once the kernel took it: a group that it refused would fail
  -- again at each change of `paw.opt.termcolors`.
  defined[name] = def
end
-- Groups set straight through the kernel's call get the same treatment.
api.hl_set = set

--- Define a highlight group: a table of `fg`, `bg`, `bold`, `dim`, `italic`,
--- `underline`, `reverse`, `strike` and `cue`, or the name of a group to
--- follow. Colors are `#rrggbb`, or a number for one of the 256 colors of
--- the terminal. On a terminal with fewer colors (`paw.opt.termcolors`),
--- each `#rrggbb` shows as the nearest color that it has. `cue` is a table
--- of the same keys: how the group looks on a terminal of 16 colors, and
--- its attributes alone with no color, so that it stays apart from the
--- text around it.
---   paw.ui.hl("Visual", { bg = "#3a3352", cue = { reverse = true } })
function M.hl(name: string, def: string | types.CellStyle)
  set(name, def)
end

--- Define many highlight groups at once.
function M.theme(groups: {string:string | types.CellStyle})
  for name, def in pairs(groups) do set(name, def) end
end

--- Set each group again, with the depth of the terminal of now. Call it
--- after the palette changes.
function M.recolour()
  send_depth()
  for name, def in pairs(defined) do set(name, def) end
  paw.draw.send_palette()
  api.ui_redraw()
end

--- Use the terminal's colours or paw's own (`paw.opt.termpalette`): the
--- groups that the theme gave and nothing changed since take the new
--- palette's, and the others are shown again with it.
local function use_palette()
  local before = theme.groups
  theme.use(opt.termpalette ~= false, api.ui_caps())
  for name, def in pairs(theme.groups) do
    if defined[name] == nil or defined[name] == before[name] then defined[name] = def end
  end
  paw.draw.reset()
  M.recolour()
end

events.on(options.changed, function(event: options.Changed)
  if event.name == "termcolors" then
    send_depth()
    api.ui_redraw()
  end
  if event.name == "termpalette" then use_palette() end
  if event.name == "ascii" then paw.draw.use_glyphs() end
end, {names = {"termcolors", "termpalette", "ascii"}})

--- A question that waits for the input that the user typed before it was
--- asked: `open` asks it in `seat`.
local record Question
  seat: integer
  open: function()
end

--- The questions that wait, in the order they were asked. A seat opens
--- the first of its questions when no input of its user waits, no grab
--- has its keys and no keys of a mapping wait: the input typed before a
--- question showed is not its answer.
local questions: {Question} = {}

--- True when the current seat can show a question now that no key asked.
local function free_for_question(): boolean
  return not api.typed_ahead() and not grab.top() and keymap().pending() == ""
end

local ask_waiting: function()

--- Ask the questions that wait in the next turn, after its input. A key
--- of the user makes it ask again.
local check_due = false
local function check_questions()
  if check_due then
    return
  end
  check_due = true
  timers.defer(function()
    check_due = false
    ask_waiting()
  end)
end

ask_waiting = function()
  local waiting = questions
  questions = {}
  local asked: {integer: boolean} = {}
  local left: {Question} = {}
  for _, question in ipairs(waiting) do
    local open = question.seat == 0 or seats.has(question.seat)
    if open and (asked[question.seat] or not seats.within(question.seat, free_for_question)) then
      left[#left + 1] = question
    elseif open then
      asked[question.seat] = true
      seats.within(question.seat, function() messages.try(question.open) end)
    end
  end
  for _, question in ipairs(questions) do
    left[#left + 1] = question
  end
  questions = left
end

turn.on_input(function()
  if #questions > 0 then
    check_questions()
  end
end)

--- Ask with `open` after the key that runs and the input that waits, when
--- no prompt or menu is open, in the current seat.
function M.ask_later(open: function())
  questions[#questions + 1] = {seat = seats.current, open = open}
  check_questions()
end

--- Whether what is asked now shows now: a key or a request asks it, or no
--- key that you typed waits and no prompt or menu is open.
function M.asks_now(): boolean
  return api.asked_by_input() or free_for_question()
end

--- Call `open` now when a key or a request asks for it. For an event
--- handler or a timer, call it when the keys that you typed ran and no
--- prompt or menu is open, so that a question which no key asked never
--- takes a key that you typed for something else. `paw.ui.input`,
--- `paw.ui.menu`, `paw.pick` and `paw.ui.open` use it.
function M.after_typed_ahead(open: function())
  if M.asks_now() then
    return open()
  end
  M.ask_later(open)
end

--- Whether the key that runs now was typed before the float that is open
--- showed. Such a key confirms nothing there.
function M.float_unseen(): boolean
  return M.float ~= nil and api.typed_unseen(M.float.opened)
end

--- Say that `key` confirmed nothing, as it was typed before the window
--- that it reached showed.
function M.say_unseen(key: string)
  paw.notify(keymap().human({key}) .. " came before this showed, and did nothing: type it again")
end

--- Give a key to the modal view that has the keyboard, and what its
--- `on_key` gives. A `<CR>` that was typed before the float showed is
--- dropped, unless the user named what it chooses with text (`view.named`).
function M.modal_key(view: View, key: string): boolean
  local float = M.float
  if float and float.name == view.name and M.float_unseen() then
    local named = float.named
    if view.named then
      named = view:named()
    end
    if key == "<CR>" and not named then
      M.say_unseen(key)
      return true
    end
    float.named = float.named or key == "<Space>" or not key:match("^<.+>$")
  end
  return view:on_key(key)
end

--- Ask for a line of text on the command line.
---   paw.ui.input({ prompt = "Name: ", text = "Bass" }, function(text) ... end)
--- paw does not call the callback when the user cancels the prompt. The
--- options are those of the command line (`paw.views.cmdline.open`):
--- `complete`, `history`, `on_change` (live preview), `anchor` (draw it
--- next to its subject), `on_key`, `still` (the preview asks for a whole
--- frame itself when it changes another view).
---
--- A prompt that an event handler or a timer opens while keys that you
--- typed wait (paw was busy) opens after those keys ran, when no other
--- prompt is open: keys typed before the question showed are no answer.
function M.input(opts: InputOptions, on_submit: function(text: string))
  local record Cmdline
    open: function(opts: InputOptions, on_submit: function(text: string))
  end
  local function open()
    (require as function(string): Cmdline)("paw.views.cmdline").open(opts, on_submit)
  end
  M.after_typed_ahead(open)
end

--- The prompt that is open (`paw.ui.input`, or the command line), for a
--- view that draws its own: what it asks, the text before and after the
--- caret, its candidates and its preview. Nil when no prompt is open.
function M.prompt(): PromptState
  local record Cmdline
    state: function(): PromptState
  end
  return (require as function(string): Cmdline)("paw.views.cmdline").state()
end

M.redraw = api.ui_redraw

-- Layers and locators ----------------------------------------------------------
--
-- What modules draw over a view (diagnostics, annotations, a suggestion),
-- each a layer of a part of it, drawn in order; and how a view says where
-- things with an address are (paw/address.tl). The note editors have
-- layers of their own (`paw.editor.layer`).

M.layers = {}

-- Make the list of the layers of a part of a view again, in their order,
-- after a layer of it changed.
local function list_layers(view: string, part: string)
  local list: {Layer} = {}
  for _, layer in pairs(M.layer_registry:entries()) do
    if layer.view == view and layer.part == part then list[#list + 1] = layer end
  end
  table.sort(list, function(a: Layer, b: Layer): boolean
    if a.order ~= b.order then return a.order < b.order end
    return a.name < b.name
  end)
  M.layers[view] = M.layers[view] or {}
  M.layers[view][part] = list
  api.ui_redraw()
end

M.layer_registry = registry.new("layers", "layers", {
  changed = function(_: string, layer: Layer, old: Layer)
    local which = layer or old
    list_layers(which.view, which.part)
  end,
})

--- Draw `paint(ctx)` as a layer of a part of a view (`"arrange", "header"`).
--- It replaces a layer with the same name (nil removes it). The view tells
--- what `ctx` contains where it calls `paw.ui.paint`: the `clip` part of
--- the arrange view gives `buf`, `width`, `height` and `clip`, which holds
--- only the clip's `id` on each row. Give `active` when
--- the layer often has nothing to draw: while it returns false, the layer
--- draws nothing, and a view can skip the work of a call for each item.
function M.layer<C>(view: string, part: string, name: string, order: number, paint?: Paint<C>, active?: function(): boolean)
  local key = view .. " " .. part .. " " .. name
  if paint then
    M.layer_registry:put(
      key,
      { view = view, part = part, name = name, order = order, paint = paint as function(ctx: Bound), active = active }
    )
  else
    M.layer_registry:remove(key)
  end
end

--- Draw the layers of a part of a view: views call this where the part is drawn.
function M.paint<C>(view: string, part: string, ctx: C)
  local list = M.layers[view] and M.layers[view][part]
  if not list then return end
  for _, layer in ipairs(list) do
    if not layer.active or layer.active() then layer.paint(ctx as Bound) end
  end
end

--- True when a layer of a part of a view may draw now: one without
--- `active`, or one whose `active` returns true.
function M.painting(view: string, part: string): boolean
  for _, layer in ipairs(M.layers[view] and M.layers[view][part] or {}) do
    if not layer.active or layer.active() then return true end
  end
  return false
end

M.locators = {}

--- Say how a view places locations (`{ uri, selector }`):
---   at()            the location under its cursor, or nil
---   position()      where its cursor is, as a list of numbers to sort by
---   place(location) where a location is in it, the same way, or nil when it does not show it
---   go(location)    put its cursor there
function M.locator(view: string, spec: contracts.Locator) M.locators[view] = spec end

--- The state of a view for one window (a view with `window_state`): a
--- table with the fields of `window_state` that takes the rest from the
--- view. Nil for another view.
function M.instance_of(win: contracts.Window): View
  return L.instance_of(win as Node) as View
end

--- The state of a view in its window with the keyboard, else in the
--- window that had it last, else in any window of the view. With no window,
--- the view itself. Nil for a view without `window_state`.
function M.instance(name: string): View
  local view = M.views:get(name)
  if not (view and view.window_state) then return nil end
  local win = L.find(M.layout, name)
  return win and M.instance_of(win) or view
end

-- The hover --------------------------------------------------------------------------
-- `K` says what is under the cursor in a small float next to it, as the
-- hover of Neovim does, and the song stays in view. The hover does not
-- take the keys: paw/keymap.tl closes it after the next key, and `K`
-- again puts the keys in it (`hover_enter`).

--- The widest a hover is, in columns, borders included.
local HOVER_WIDTH = 72

--- The rows of a hover's lines inside `width` columns: a line too long
--- goes on over the next rows, under its own indent.
local function hover_rows(lines: {contracts.PageLine}, width: integer): {contracts.PageLine}
  local out: {contracts.PageLine} = {}
  for _, line in ipairs(lines) do
    if api.str_width(line.text) <= width then
      out[#out + 1] = line
    else
      local indent = line.text:match("^ *")
      for _, part in ipairs(util.wrap(line.text, math.max(8, width - #indent))) do
        out[#out + 1] = { text = indent .. part, style = line.style }
      end
    end
  end
  return out
end

--- The size of the hover: as wide as its longest line and 4 columns,
--- at most `HOVER_WIDTH` and `width`; and its rows.
local function hover_size(hover: Hover, width: integer): integer, {contracts.PageLine}
  local longest = api.str_width(hover.title or "") + 4
  for _, line in ipairs(hover.lines) do
    longest = math.max(longest, api.str_width(line.text))
  end
  local w = math.min(longest + 4, HOVER_WIDTH, width)
  return w, hover_rows(hover.lines, w - 4)
end

--- The hover next to the cursor, as high as its rows and at most half the
--- window. With more rows than fit, the last row says how to see all of
--- them.
hover_overlay = function(buf: Buf): Overlay
  local hover = M.hovered
  local w, rows = hover_size(hover, buf.width)
  local area = cursor_anchor(M.focused)
  local h = math.min(#rows + 2, math.max(3, area.h // 2), buf.height)
  local x, y = near_cursor(M.focused, w, h, buf.width, buf.height)
  local inside = h - 2
  local more = #rows > inside
  local shown = more and inside - 1 or inside
  local stamp: {string} = { hover.title or "", tostring(more) }
  for row = 1, shown do
    local line = rows[row]
    if line then stamp[#stamp + 1] = (line.style or "") .. "\t" .. line.text end
  end
  return {
    key = "hover", x = x + 1, y = y + 1, w = w - 2, h = inside, box = true, border = "Border", title = hover.title,
    stamp = table.concat(stamp, "\n"),
    paint = function(inner: Buf)
      for row = 1, shown do
        local line = rows[row]
        if line then inner:text(1, row - 1, line.text, line.style or "Normal") end
      end
      if more then inner:text(1, inner.height - 1, "K again: all of it", "Dim") end
    end,
  }
end

--- Show lines next to the cursor of the focused window, in a small float
--- that leaves the keys where they are: the next key closes it and does
--- what it does. Each line is a string or `{ text = ..., style = ... }`.
---   paw.ui.hover("Piano", { "24 notes", { text = "muted", style = "Warn" } })
function M.hover(title: string, lines: {string | contracts.PageLine})
  local out: {contracts.PageLine} = {}
  for _, line in ipairs(lines) do
    local l: contracts.PageLine = line is string and { text = line } or line as contracts.PageLine
    for part in (tostring(l.text) .. "\n"):gmatch("([^\n]*)\n") do
      out[#out + 1] = { text = (part:gsub("\t", "  ")), style = l.style }
    end
  end
  M.hovered = { title = title, lines = out }
  api.ui_redraw()
end

--- Close the hover, if one is open.
function M.hover_close()
  if not M.hovered then return end
  M.hovered = nil
  api.ui_redraw()
end

--- Put the keys in the hover. It becomes a page in the same place, as
--- high as its lines while the screen has room, where `j` and `k` scroll
--- and `q` or `Esc` close it.
function M.hover_enter()
  local hover = M.hovered
  if not hover then return end
  M.hovered = nil
  local w, rows = hover_size(hover, HOVER_WIDTH)
  M.page(hover.title, hover.lines as {string | contracts.PageLine}, { near_cursor = true, width = w, height = #rows + 2 })
end

--- The location under the cursor of the focused view (or `view`). With
--- `win`, the cursor of that window: each window of a view has its own.
function M.location(view?: string, win?: Node): contracts.Location
  local loc = M.locators[view or M.focused]
  if not loc then return nil end
  if win then return L.within(win, loc.at) end
  return loc.at()
end

--- Go to a location in the view that shows it best, and focus that view.
--- The piano roll shows notes, the inspector shows devices and
--- parameters, and the arrange view shows parts and time.
function M.go(location: contracts.Location)
  for _, name in ipairs({ "pianoroll", "inspector", "arrange", "mixer" }) do
    local loc = M.locators[name]
    -- A window of the view that shows the place already has it first.
    for _, win in ipairs(loc and L.windows(M.layout) or {}) do
      if win.view == name and L.within(win, function(): {number} return loc.place(location) end) then
        L.enter(win)
        return loc.go(location)
      end
    end
    if loc and loc.place(location, true) then
      if not M.visible(name) then M.show(name) end
      M.focus(name)
      return loc.go(location)
    end
  end
end

-- Meters and the playhead move without anything changing in the project.
-- While the song plays, and for a moment after any activity, the kernel
-- draws the live parts of the screen again at most `paw.opt.fps` times a
-- second, and sends only the cells that changed (the ticker of the
-- kernel). No timer runs while nothing moves.

--- How many milliseconds at least go between two frames while something
--- moves: 1000 / `paw.opt.fps`.
function M.frame_ms(): number
  return api.ui_frame_ms()
end

-- `part_get` with a key reads one field, without the clips of the part.
local field = api.part_get as function(integer, string): string | boolean

--- True while a part listens to its audio input (armed or monitored): its
--- meters, the master's and a tuner on it move with the input, also while
--- the song is stopped.
local function listening(): boolean
  for _, id in ipairs(api.part_list({all = true})) do
    local input = field(id, "input")
    if input and input ~= "" and (field(id, "armed") or field(id, "monitor")) then
      return true
    end
  end
  return false
end

--- True if something moves on its own now: the song plays, a part listens
--- to its input, or a moment after activity (`poke`), while meters fall.
function M.active(): boolean
  return api.ui_active()
end

local poke_listeners: {function()} = {}

--- Call `fn` each time something starts to move (`poke`).
function M.on_poke(fn: function())
  poke_listeners[#poke_listeners + 1] = fn
end

--- Keep the screen animated for some time, for example after paw plays a note.
function M.poke(ms?: number)
  api.ui_poke(ms)
  for _, fn in ipairs(poke_listeners) do
    fn()
  end
end

--- Tell the kernel what moves: the frame rate, the time a message shows,
--- and whether a part listens to its input, counted again when a part
--- changes.
function M.start_ticker()
  local function recount() api.ui_listening(listening()) end
  local counts: {string: boolean} = {
    [kernel.part_changed.name] = true,
    [kernel.part_added.name] = true,
    [kernel.part_removed.name] = true,
  }
  events.on(
    kernel.changes,
    function(list: kernel.Changes)
      for i = 1, #list.name do
        if counts[list.name[i]] then
          return recount()
        end
      end
    end
  )
  events.on(kernel.project_loaded, recount)
  events.on(options.changed, function(event: options.Changed)
    if event.name == "fps" then api.ui_fps(opt.fps) end
    if event.name == "message_time" then api.message_time(opt.message_time) end
  end, {names = {"fps", "message_time"}})
  api.ui_fps(opt.fps)
  api.message_time(opt.message_time)
  recount()
end

return M
