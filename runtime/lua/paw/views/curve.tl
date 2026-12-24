-- The curve editor: a buffer for each curve (an automation lane, a
-- parameter, a clip's controller, one note's expression, the tempo map),
-- named by its address, shown in any number of windows. docs/reference/curve-editor.md
-- says how it is used; `paw.curves` reads and writes the curves.
--
--   :vs paw://lane/9          :e paw://tempo          :curve.open
local api = require("paw.api")
local gestures = require("paw.gestures")
local messages = require("paw.messages")
local util = require("paw.util")
local timegrid = require("paw.timegrid")
local motion = require("paw.motion")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type axis = require("paw.axis")
local type CurvesModule = require("paw.curves")
local type KeymapModule = require("paw.keymap")
local type LayoutModule = require("paw.layout")
local type MouseModule = require("paw.mouse")
local type MouseMenus = require("paw.mouse_menus")
local type Inspector = require("paw.views.inspector")

local type Target = CurvesModule.Target
local type Point = CurvesModule.Point
local type Shape = CurvesModule.Shape
local type State = contracts.CurveState
local type Window = contracts.CurveWindow
local type Node = LayoutModule.Node
local type Region = contracts.Region
local type KeyContext = contracts.KeyContext
local type Grid = timegrid.Grid

local curves = paw.curves
local layout = paw.layout
local mouse = paw.mouse

--- The columns of the value axis at the left.
local AXIS = 10

--- The columns that a wave over "what shows" covers before the plot was
--- drawn once (`s.geo` gives the width after that).
local PLOT_COLUMNS = 40

--- The points that insert mode has drawn in the window `win`, not written
--- yet, from beat `from` to beat `to`.
local record Insert
  win: integer | string
  from: number
  to: number
  points: {Point}
end

--- A wave made with `g~` whose choices can still be stepped through: the
--- places of its choices in their lists, the stretch, and the points
--- before it.
local record Wave
  win: integer | string
  wave: integer
  rate: integer
  depth: integer
  choice: integer
  from: number
  to: number
  before: {Point}
  seed: number
  centre: number
  undo_before: integer
end

--- What the pointer drags in the window `win`, and the points it shows.
local record Drag
  win: integer | string
  points: {Point}
end

--- The points of a register that `y` filled in the curve editor.
local record Yanked is KeymapModule.Register
  points: {Point}
end

--- A menu that opens at a cell of the screen.
local type Where = contracts.MenuOptions

--- An operator on the region of one member of a selection.
local type Op = function(region: Region, ctx?: KeyContext)

--- The operators of the editor, each on a region of the focused window.
local record Ops
  delete: Op
  yank: Op
  raise: function(n: integer): Op
  --- A move of whole points: each goes `n` lines of the grid and keeps
  --- how far it is after its line (paw/motion.tl).
  shift: function(n: integer): Op
  shape: Op
  thin: Op
  smooth: Op
  --- Points to the nearest line of the grid as it is set, as `=` puts notes.
  quantize: Op
  wave: Op
end

--- What `open` takes.
local record OpenOptions
  window: boolean
  here: boolean
  vertical: boolean
  --- The beat of the song where the cursor goes.
  beat: number
end

--- What `generate` takes: the rate and the depth, numbers or places in
--- their lists.
local record WaveChoice
  rate: number | string
  depth: number | string
end

--- What `picture` takes: the left edge and the zoom of the plot, and the
--- dots of a cell.
local record PictureState
  left: number
  zoom: number
  sub: integer
end

--- The curve editor. The cursor of a window is the time cursor of the song
--- (`state.tick` reads and moves `paw.cursor.tick`) and a value of its
--- own. `h` and `l` move on the grid of time
--- (paw/timegrid.tl) by the rules of paw/motion.tl, as in the other views.
--- A window of the curve has its own grid (`state.grid`, `state.density`).
--- A lane of another view (the controller lanes of the piano roll) gives
--- its time and its grid (`host`).
local record M
  type Window = Window
  type OpenOptions = OpenOptions
  ops: Ops
  shown_points: function(win: Window, t: Target): {Point}
  wave_menu: function(from: number, to: number, where?: Where)
  gen_text: function(): string
end

-- What is under way in some window, each seat its own: the points insert
-- mode has drawn, a wave whose choices can still be stepped through, and
-- what the pointer drags.
local insert: Insert
local gen: Wave
local drag: Drag

--- What each seat keeps of the curve editor.
local record Underway
  insert: Insert
  gen: Wave
  drag: Drag
end
paw.seats.keep(
  "curve",
  function(): Underway return {insert = insert, gen = gen, drag = drag} end,
  function(u: Underway) insert, gen, drag = u.insert, u.gen, u.drag end,
  function(): Underway return {} end
)

-- The window a graphical frontend draws the editor in, when it shows it in
-- a window of its own (`:curve.window`).
local loose: Node

-- Windows and targets ------------------------------------------------------------

--- A window of the layout as a curve window: its state is the editor's.
local function of_node(node: Node): Window
  return node as Window
end

--- The curve window the keyboard is in: the current window, the one a
--- graphical frontend shows, or the curve of a lane that another view
--- shows (`view:curve_window()`: the piano roll's controller lanes). Such
--- a window is `{ id, uri, state, host }`, its state the time of its view.
function M.current(): Window
  local win = layout.current()
  if win and win.view == "curve" then
    return of_node(win)
  end
  if paw.ui.focused == "curve" and loose then
    return of_node(loose)
  end
  local view = paw.ui.focused and paw.ui.views:get(paw.ui.focused)
  if view and view.curve_window then
    return view:curve_window()
  end
end

--- The window of the curve editor whose id is `id`: a window of the layout,
--- the graphical frontend's, or the lane that has the keys now.
local function window_of(id: integer | string): Window
  if id is integer then
    local win = layout.get(id)
    if win then
      return of_node(win)
    end
    if loose and loose.id == id then
      return of_node(loose)
    end
  end
  local hosted = M.current()
  return hosted and hosted.id == id and hosted or nil
end

local function uri_of(win: Window): string
  if win and win.uri then
    return win.uri
  end
  local buf = win and layout.buf_of(win as Node)
  return buf and buf.target
end

--- The curve a window shows, or nil and why not.
function M.target(win: Window): Target, string
  local uri = uri_of(win)
  if not uri then
    return nil, "no curve in this window"
  end
  return curves.target(uri)
end

--- The value of a curve at a beat, or of what it moves with no points.
local function value_at(t: Target, points: {Point}, beat: number): number
  return curves.value_at(points, beat) or (t.flat and t.flat()) or (t.lo + t.hi) / 2
end

--- What makes the time cursor of a window of the curve the cursor of the
--- song: `tick` reads and moves `paw.cursor`.
local song_cursor: metatable<State> = {
  __index = function(_: State, key: string): integer
    if key == "tick" then
      return paw.cursor.tick
    end
  end,
  __newindex = function(s: State, key: string, value: integer)
    if key == "tick" then
      paw.cursor.move_tick(value)
    else
      rawset(s as {string: integer}, key, value)
    end
  end,
}

--- The state of a window, with what it lacks filled in: the zoom of the
--- arrange view, and with `t` the value of the curve at the cursor. A
--- window of the curve has the time cursor of the song. A lane of another
--- view has that of the view (`host`).
local function state(win: Window, t?: Target): State
  local s = win.state
  if not win.host and getmetatable(s) == nil then
    setmetatable(s, song_cursor)
  end
  s.zoom = s.zoom or paw.opt.zoom
  s.left = s.left or math.max(0, timegrid.beat(s.tick) - 2)
  if not s.value and t then
    s.value = value_at(t, t.points(), timegrid.beat(s.tick))
  end
  return s
end

--- Put the cursor on a point: at its tick and its value. Where the cursor
--- cannot go (outside the time of a scope), the value stays.
local function to_place(s: State, tick: integer, value: number)
  s.tick = tick
  if s.tick == tick then
    s.value = value
  end
end

--- The beat of the cursor of a window's state.
local function beat_of(s: State): number
  return timegrid.beat(s.tick)
end

--- A view that has a grid of its own, as the piano roll.
local record Gridded
  time_grid: function(self: Gridded): Grid
end

--- The grid of `h` and `l` in a window: that of the view that shows the
--- lane, else the window's own setting and density at its zoom. With
--- `exact`, a fixed grid as it is set, where `gq` puts points.
local function grid_of(win: Window, exact?: boolean): Grid
  local host = win.host and paw.ui.views:get(win.host) as Gridded
  if host and host.time_grid then
    return host:time_grid()
  end
  local s = win.state
  return timegrid.window({setting = s.grid, zoom = s.zoom, density = s.density, bare = true, exact = exact})
end

--- The points a window shows: the curve's, with what insert mode or a drag
--- has not written yet in their place.
local function shown_points(win: Window, t: Target): {Point}
  local points = t.points()
  if insert and insert.win == win.id then
    return curves.splice(points, insert.from, insert.to, insert.points)
  end
  if drag and drag.win == win.id and drag.points then
    return drag.points
  end
  return points
end
M.shown_points = shown_points

--- True while insert mode or a drag holds points of the window `win` that
--- are not written yet.
function M.drawing(win: Window): boolean
  return (insert ~= nil and insert.win == win.id) or (drag ~= nil and drag.win == win.id and drag.points ~= nil)
end

--- The time axis of a window's state (paw/axis.tl): where each beat is
--- drawn, from its left edge `left` at its zoom.
local function axis_of(s: State): axis.Axis
  return paw.axis.new(s.left, s.zoom)
end

--- The ticks of points, in their order.
local function ticks_of(points: {Point}): {integer}
  local out: {integer} = {}
  for i, q in ipairs(points) do
    out[i] = timegrid.tick(q.beat)
  end
  return out
end

--- The point under the cursor: the first point in the cell of the cursor,
--- from its tick up to the next line of the grid (paw/motion.tl). Its
--- index and the point.
local function point_under(points: {Point}, s: State, g: Grid): integer, Point
  local at = motion.under(ticks_of(points), s.tick, g)
  return at, at and points[at]
end

--- The index of the point exactly at the tick `tick`, or nil.
local function point_at(points: {Point}, tick: integer): integer
  for i, q in ipairs(points) do
    if timegrid.tick(q.beat) == tick then
      return i
    end
  end
end

--- A value `n` key presses away: a hundredth of the slider for a
--- parameter, as the devices view moves it, else the curve's step.
local function nudge(t: Target, v: number, n: number): number
  if t.param then
    return paw.params.step(t.param, v, n)
  end
  return util.clamp(v + n * t.step, t.min, t.max)
end

--- Write a curve's points as one undo step, named `label`.
local function write(t: Target, points: {Point}, label?: string)
  if label then
    api.undo_label(label)
  end
  t.write(curves.fit(t, points))
end

--- A new point that starts a straight stretch.
local function new_point(beat: number, value: number): Point
  return {beat = beat, value = value, shape = "linear", tension = 0}
end

-- Drawing ----------------------------------------------------------------------------

--- The beat of the curve at column 0 of the keys: 0 in a window of the
--- curve, the start of the clip in a lane of another view, whose columns
--- are in that view's beats (`state.origin`).
local function column_origin(): number
  local win = M.current()
  return win and win.state.origin or 0
end

--- The ticks that a region covers, as points are chosen by it: from its
--- start up to its end, and the whole curve for whole rows. A point at the
--- start is in. A point at the end is out after a selection, which ends at
--- the line after its later end, and in after a motion (`last`).
local record Span
  from: integer
  to: integer
  last: boolean
end

local function span_of(region: Region): Span
  if region.kind == "line" then
    return {from = math.mininteger, to = math.maxinteger, last = true}
  end
  local o = column_origin()
  return {from = timegrid.tick(o + region.c0), to = timegrid.tick(o + region.c1), last = region.made ~= "selection"}
end

local function in_span(q: Point, span: Span): boolean
  local t = timegrid.tick(q.beat)
  return t >= span.from and (t < span.to or (span.last and t == span.to))
end

--- The plot in pixels (a strip below the cells, `buf:strip`): the grid, the
--- curve and the area below it, through `paw.plot`. A value is as high as
--- the middle of the dot where the cells would put it (`s.sub` dots for
--- each cell, as `paw.opt.curve_glyphs` sets them). So the points and the
--- cursor, which paw draws in cells over it, are on the line.
function M.picture(g: contracts.Painter, px: contracts.StripPixels, t: Target, points: {Point}, s: PictureState)
  local part = t.part and api.part_get(t.part) or {master = true} as types.Part
  local dot = px.cell.h / (s.sub or 4)
  paw.plot.curve(
    g,
    px,
    {
      points = points,
      from = s.left,
      pixels_per_beat = s.zoom * px.cell.w,
      frac = t.frac,
      flat = #points == 0 and t.flat and t.flat() or nil,
      color = paw.draw.part_colour(part),
      top = dot / 2,
      bottom = dot / 2,
      beats = s.zoom >= 4,
      markers = false,
    }
  )
end

local POINTED: {string: boolean} = {Cursor = true, CursorOff = true, InsertCursor = true}

--- The style of the cursor: dim without the keys, the color of insert
--- mode, of a cursor off the grid, or the plain one.
local function cursor_style(focused: boolean, off: boolean): string
  if not focused then
    return "Dim"
  elseif paw.keymap.mode == "i" then
    return "InsertCursor"
  end
  return off and "CursorOff" or "Cursor"
end

local SHAPE_GLYPHS: {string: string} = {hold = "■", smooth = "●"}

local function render(node: contracts.Window, canvas: contracts.Buf, ctx: contracts.RenderContext)
  local win = node as Window
  local t, why = M.target(win)
  local W, H = canvas.width, canvas.height
  if not t then
    paw.ui.titlebar(canvas, {name = uri_of(win) or "curve", focused = ctx.focused})
    canvas:text(2, 2, why or "nothing to show", "Empty")
    return
  end
  local s = state(win, t)
  local g = paw.draw.g
  local points = shown_points(win, t)
  local inserting = insert and insert.win == win.id
  paw.ui.titlebar(
    canvas,
    {
      name = t.name(),
      context = paw.time.format(beat_of(s)) .. "  " .. t.format(s.value),
      focused = ctx.focused,
      right = string.format("%d point%s", #points, #points == 1 and "" or "s"),
    }
  )
  if inserting and ctx.focused then
    local text = " INS draw "
    canvas:text(math.max(0, W - api.str_width(text) - 1), 0, text, "RulerInsert")
  end
  local pw, rows = W - AXIS, H - 3
  if pw < 4 or rows < 2 then
    return
  end
  local top = 2
  s.geo = {x = AXIS, y = top, w = pw, rows = rows}
  -- The cursor stays in sight, unless another window leads this one's time.
  if not ctx.follower then
    local col = axis_of(s):exact(beat_of(s))
    if col < 0 then
      s.left = beat_of(s)
    elseif col >= pw - 1 then
      s.left = beat_of(s) - axis_of(s):beats(pw - 2)
    end
    s.left = math.max(0, s.left)
  end
  -- The window's axis at its scroll now: each row of it draws on it.
  local ax = axis_of(s)
  local time = grid_of(win)

  -- The ruler and the grid: bars and beats in their cell.
  canvas:fill(0, 1, W, 1, " ", "Ruler")
  local lines = paw.draw.beats(canvas:sub(AXIS, 1, pw, 1), ax, ax:beats(pw), 0)
  local plot = canvas:sub(AXIS, top, pw, rows)
  plot:fill(0, 0, pw, rows, " ", "Lane")
  -- Where the terminal shows pictures, the grid and the curve are one under
  -- the cells, which keep the points, the cursor and the playhead.
  local pictured = plot:strip(
    0,
    0,
    pw,
    rows,
    {
      key = "curve:" .. tostring(win.id),
      under = true,
      draw = function(gp: contracts.Painter, px: contracts.StripPixels)
        local sub = paw.draw.curve_glyphs() == "braille" and 4 or 3
        M.picture(gp, px, t, points, {left = s.left, zoom = s.zoom, sub = sub})
      end,
    }
  )
  -- Beats only once they are far enough apart not to be noise, as in the arrange view.
  for _, line in ipairs(lines) do
    if not pictured and line.x >= 0 and line.x < pw and (line.bar or ax:cells(1) >= 4) then
      plot:fill(line.x, 0, 1, rows, line.bar and g.bar or g.beat, line.bar and "LaneBar" or "LaneBeat")
    end
  end

  -- A selection: its stretch of time, behind the curve.
  local set = ctx.focused and paw.selection.get()
  local members = set and set.view == "curve" and set.members or {}
  for _, member in ipairs(members) do
    local chosen = span_of(member.region)
    local x0 = math.max(0, ax:x_of(timegrid.beat(chosen.from)))
    local x1 = math.min(pw, ax:x_of(timegrid.beat(chosen.to)) + 1)
    if x1 > x0 then
      plot:fill(x0, 0, x1 - x0, rows, " ", "Visual")
    end
  end

  -- The value axis: the top, the middle and the bottom, in the curve's units.
  canvas:fill(0, top, AXIS, rows, " ", "Panel")
  for _, r in ipairs({0, (rows - 1) // 2, rows - 1}) do
    local f = 1 - r / math.max(1, rows - 1)
    canvas:text(0, top + r, util.fit(t.format(t.unfrac(f)), AXIS - 1), "Dim")
  end
  canvas:fill(AXIS - 1, top, 1, rows, g.v, "Rule")

  -- The curve, two samples a cell across, joined into a line.
  local hue = paw.draw.part_hue(t.part and api.part_get(t.part) or {master = true} as types.Part)
  local kind = paw.draw.curve_glyphs()
  local sub = kind == "braille" and 4 or 3
  local dots = rows * sub
  local function dot_y(v: number): integer
    return math.floor(util.clamp(math.floor((1 - t.frac(v)) * (dots - 1) + 0.5), 0, dots - 1))
  end
  local have = #points > 0 or t.flat ~= nil
  if have and not pictured then
    if kind == "line" then
      for cx = 0, pw - 1 do
        local y = dot_y(value_at(t, points, ax:beat_of(cx + 0.5)))
        plot:text(cx, y // sub, paw.opt.ascii and "*" or "─", hue.fg)
      end
    else
      local cells = paw.draw.trace(
        pw, pw * 2, function(sx: integer): integer return dot_y(value_at(t, points, ax:half_beat(sx))) end, sub, kind
      )
      local glyph = kind == "braille" and paw.draw.braille or paw.draw.sextant
      for key, bits in pairs(cells) do
        plot:text(key % pw, key // pw, glyph(bits), hue.fg)
      end
    end
  elseif not have then
    plot:text(1, 0, "No points yet: `o` adds one at the cursor, `i` draws.", "Empty")
  end

  -- The points, the chosen brighter.
  for _, q in ipairs(points) do
    local x = ax:x_of(q.beat)
    if x >= 0 and x < pw then
      local chosen = false
      for _, member in ipairs(members) do
        chosen = chosen or in_span(q, span_of(member.region))
      end
      local style = chosen and "CursorVisual" or hue.note
      if inserting and q.beat >= insert.from and q.beat <= insert.to then
        style = "InsertCursor"
      end
      plot:text(x, dot_y(q.value) // sub, SHAPE_GLYPHS[q.shape] or g.point, style)
    end
  end

  -- The playhead, then the cursor: a block on the row of its value, from
  -- the point up to the next line of the grid, with its left edge, the
  -- point, brighter. Off the grid, the rest of the cell, in `CursorOff`.
  local play = ax:x_of(paw.time.local_beat(paw.transport.position))
  if play >= 0 and play < pw then
    plot:fill(play, 0, 1, rows, g.playhead, "Playhead")
  end
  local at, q = point_under(points, s, time)
  local _, to = motion.cell(s.tick, time)
  local x0, x1 = ax:range(beat_of(s), timegrid.beat(to))
  if x0 >= 0 and x0 < pw then
    local cy = dot_y(s.value) // sub
    local style = cursor_style(ctx.focused, motion.off(s.tick, time))
    local w = math.max(1, math.min(x1, pw) - x0)
    plot:text(x0, cy, q and g.point or "┼", style)
    plot:fill(x0, cy, w, 1, nil, style)
    if w > 1 and POINTED[style] then
      plot:fill(x0, cy, 1, 1, nil, "CursorEdge")
    end
  end

  -- The line along the bottom: where the cursor is, the point under it, and
  -- what is under way.
  local bottom = top + rows
  canvas:fill(0, bottom, W, 1, " ", "Ruler")
  local text: string
  if gen and gen.win == win.id then
    text = M.gen_text()
  elseif q then
    text = string.format(
      "point %d: %s at %s · %s%s",
      at,
      t.format(q.value),
      paw.time.format(q.beat),
      q.shape,
      q.shape == "smooth" and string.format(" %+.2f", q.tension) or ""
    )
  else
    text = string.format(
      "curve %s at %s · grid %s",
      t.format(value_at(t, points, beat_of(s))),
      paw.time.format(beat_of(s)),
      timegrid.label_of(time, s.tick)
    )
  end
  canvas:text(1, bottom, util.fit(text, W - 2), "Dim")
end

-- The buffer type ----------------------------------------------------------------

local record Def is contracts.Buftype
end

local def: Def = layout.buftype(
  "curve",
  {
    claims = function(name: string): boolean return curves.is_curve(name) end,
    bufname = function(target: string): string return target end,
    title = function(buf: contracts.LayoutBuffer): string
      local t = curves.target(buf.target)
      return t and t.name() or buf.target
    end,
    create = function(target: string): {string: string | number | boolean}, string return {uri = target} end,
    -- The lane or parameter is in the project, or the window has nothing to show.
    alive = function(buf: contracts.LayoutBuffer): boolean return curves.target(buf.target) ~= nil end,
    render = render,
    window = function(): contracts.Window return loose end,
    time = {
      get = function(node: contracts.Window): number, number, number
        if not node then
          return nil
        end
        local s = state(node as Window)
        return s.left, s.zoom, s.geo and axis_of(s):beats(s.geo.w)
      end,
      set = function(node: contracts.Window, left: number, zoom: number)
        if not node then
          return
        end
        local s = state(node as Window)
        s.left, s.zoom = math.max(0, left), zoom or s.zoom
      end,
    },
  } as Def
)
local view = paw.ui.views:get("curve")
view.title = "Curve"

--- The window with the keys, its curve and its state, or nil.
local function keyed(): Window, Target, State
  local win = M.current()
  local t = win and M.target(win)
  if not t then
    return nil
  end
  return win, t, state(win, t)
end

--- The row of the value of the cursor: steps of the value, or hundredths
--- of the travel of a parameter.
local function row_of(t: Target, value: number): number
  return t.param and math.floor(t.frac(value) * 100 + 0.5) or math.floor((value - t.lo) / t.step + 0.5)
end

view.timed = true
-- What modal editing works on: rows are steps of the value, counting
-- upwards, and columns are beats from the origin of the window.
view.grid = {
  down = -1,
  get = function(): number, number
    local _, t, s = keyed()
    if not t then
      return 0, 0
    end
    return row_of(t, s.value), beat_of(s) - (s.origin or 0)
  end,
  set = function(row: number, col: number)
    local _, t, s = keyed()
    if not t then
      return
    end
    s.tick = timegrid.tick(math.max(0, col + (s.origin or 0)))
    if row ~= row_of(t, s.value) then
      s.value = t.param and t.unfrac(row / 100) or util.clamp(t.lo + row * t.step, t.min, t.max)
    end
    api.ui_redraw()
  end,
  step = function(): number
    local win = M.current()
    if not win then
      return timegrid.step()
    end
    return timegrid.step_of(grid_of(win), beat_of(state(win)))
  end,
  cell = function(col: number): number
    local win = M.current()
    if not win then
      return col
    end
    local origin = win.state.origin or 0
    local _, to = motion.cell(timegrid.tick(col + origin), grid_of(win))
    return timegrid.beat(to) - origin
  end,
  offset = function(): integer
    local win = M.current()
    return win and motion.offset(state(win).tick, grid_of(win)) or 0
  end,
  label = function(): string
    local win = M.current()
    return win and timegrid.label_of(grid_of(win), state(win).tick) or timegrid.label()
  end,
  time = true,
  origin = function(): number local win = M.current(); return win and win.state.origin or 0 end,
  part = function(): integer local _, t = keyed(); return t and t.part or nil end,
  --- Clips by name where they start: those of the part of the curve, or of
  --- each part when the curve is of the song (the tempo).
  search = function(text: string): {contracts.GridHit}
    local _, t, s = keyed()
    local hits: {contracts.GridHit} = {}
    if not t then
      return hits
    end
    local rows = t.part and {t.part} or paw.groups.rows()
    for _, hit in ipairs(api.name_find(rows, text)) do
      if hit.start then
        hits[#hits + 1] = {row = row_of(t, s.value), col = hit.start - (s.origin or 0)}
      end
    end
    return hits
  end,
}

-- While a wave's choices can be stepped through, keys of their own come first.
view.subscope = function(): string
  local win = M.current()
  if gen and win and gen.win == win.id then
    return "curve.gen"
  end
end

-- Opening -----------------------------------------------------------------------------

--- Show a curve. It shows in the window that shows it already. If not, it
--- shows in a new window split below the current window (to the side with
--- `opts.vertical`), or in this window with `opts.here`. With `opts.window`,
--- it shows in a separate window of a graphical frontend. `opts.beat` puts
--- the cursor there.
function M.open(uri: string, opts?: OpenOptions): Window, string
  opts = opts or {}
  local t, why = curves.target(uri)
  if not t then
    return nil, why
  end
  local buf = layout.buf_create("curve", uri)
  local node: Node
  if opts.window then
    loose = layout.leaf("curve", {buf = buf.id})
    node = loose
    paw.canvas.open_view("curve", {title = t.name()})
  else
    for _, w in ipairs(layout.windows()) do
      if w.view == "curve" and w.buf == buf.id then
        node = w
      end
    end
    if node then
      layout.enter(node)
    elseif opts.here then
      node = layout.show_in(layout.current(), "curve", buf.id)
    else
      node = layout.split({view = "curve", buf = buf.id, vertical = opts.vertical})
      if not node then
        node = layout.show_in(layout.current(), "curve", buf.id)
      end
    end
  end
  local win = of_node(node)
  local s = state(win)
  if opts.beat then
    s.tick, s.value = timegrid.tick(opts.beat), nil
    s.left = math.max(0, opts.beat - 2)
  end
  state(win, t)
  return win
end

--- The curve of the item under the cursor in the focused view. In the
--- arrange view, it is a lane row or the tempo lane. In the devices view,
--- it is a parameter. In the piano roll, it is the controller of the lane
--- that has the keys (with `note`, only that of the note under the
--- cursor). Nil and the reason when there is none.
function M.under_cursor(note?: boolean): string, string
  local focused = paw.ui.focused
  if focused == "curve" then
    local win = M.current()
    return win and uri_of(win) or nil, nil
  end
  if focused == "inspector" then
    local _, row = (paw.ui.views:get("inspector") as Inspector):selected()
    if not (row and row.param) then
      return nil, "no parameter under the cursor"
    end
    return paw.address.param(row.device.id, row.param.key)
  end
  if focused == "arrange" then
    local lane = paw.cursor.lane_id()
    if lane then
      return paw.address.lane(lane)
    end
    if paw.tempolane.shown() then
      return paw.address.tempo()
    end
    return nil,
      "not on a lane row: `"
        .. paw.keymap.hint_key("<leader>aa")
        .. "` shows the lanes, `"
        .. paw.keymap.hint_key("<leader>al")
        .. "` chooses one"
  end
  local shown = paw.ui.views:get(focused)
  if shown and shown.curve_uri then
    return shown:curve_uri(note)
  end
  return nil, "no curve under the cursor here"
end

-- Editing -----------------------------------------------------------------------------

--- The window, its curve, its state and the curve's points, for a key.
local function here(): Window, Target, State, {Point}
  local win = M.current()
  if not win then
    return nil
  end
  local t, why = M.target(win)
  if not t then
    paw.notify(why, "warn")
    return nil
  end
  return win, t, state(win, t), t.points()
end

local function say(t: Target, q: Point)
  paw.notify(string.format("%s: %s at %s", t.name(), t.format(q.value), paw.time.format(q.beat)))
end

--- The cursor of a window moved alone, as `paw.cursor.move_tick` moves
--- it. In normal mode this asks for the frame of the move
--- (`paw.api.ui_moved`): a lane of the piano roll draws its cursor in it
--- (`RollMoved.lanes`), and a window that cannot draw a move draws whole.
--- In insert mode the move draws points: the whole frame.
local function moved()
  if paw.keymap.mode == "n" then
    api.ui_moved()
  else
    api.ui_redraw()
  end
end

--- Move the cursor `n` lines of the grid, later when `n` is above 0. From
--- off the grid, the first step goes to the line next to it.
function M.move(n: integer)
  local win, _, s = here()
  if not win then
    return
  end
  s.tick = motion.grid(n > 0 and 1 or -1, math.abs(n), s.tick, grid_of(win))
  moved()
end

--- Move the cursor's value `n` steps up.
function M.climb(n: integer)
  local win, t, s = here()
  if not win then
    return
  end
  s.value = nudge(t, s.value, n)
  moved()
end

--- Go to the next point (`dir` 1) or the previous point, `n` times. The
--- cursor takes its value.
function M.to_point(dir: integer, n?: integer)
  local win, _, s, points = here()
  if not win then
    return
  end
  local ticks = ticks_of(points)
  local to = motion.object(ticks, dir, n or 1, s.tick)
  for i, tick in ipairs(ticks) do
    if tick == to then
      to_place(s, tick, points[i].value)
      break
    end
  end
  moved()
end

--- To the first (`dir` -1) or last point.
function M.to_end(dir: integer)
  local win, _, s, points = here()
  if not (win and #points > 0) then
    return
  end
  local q = dir < 0 and points[1] or points[#points]
  to_place(s, timegrid.tick(q.beat), q.value)
  moved()
end

--- Add a point at the cursor, the left edge of its block: at the cursor's
--- value, or with `on_curve` at the curve's value there.
function M.add(on_curve: boolean)
  local win, t, s, points = here()
  if not win then
    return
  end
  local beat = beat_of(s)
  local v = on_curve and value_at(t, points, beat) or s.value
  local at = point_at(points, s.tick)
  local q = new_point(beat, v)
  if at then
    points[at] = q
  else
    points[#points + 1] = q
  end
  write(t, points, "Add a point")
  s.value = v
  say(t, q)
end

--- Remove `n` points from the one under the cursor on.
function M.remove(n: integer)
  local win, t, s, points = here()
  if not win then
    return
  end
  local at = point_under(points, s, grid_of(win))
  if not at then
    return paw.notify("no point under the cursor", "warn")
  end
  for _ = 1, n do
    if points[at] then
      table.remove(points, at)
    end
  end
  write(t, points, "Remove a point")
end

--- Raise or lower the point under the cursor `n` steps.
function M.nudge_point(n: integer)
  local win, t, s, points = here()
  if not win then
    return
  end
  local _, q = point_under(points, s, grid_of(win))
  if not q then
    return paw.notify("no point under the cursor: `o` adds one", "warn")
  end
  q.value = nudge(t, q.value, n)
  s.value = q.value
  write(t, points, "Change a point")
  say(t, q)
end

--- Type the value of the point under the cursor, or of a new one there.
function M.type_value()
  local win, t, s, points = here()
  if not win then
    return
  end
  local at, q = point_under(points, s, grid_of(win))
  local now = q and q.value or s.value
  paw.ui.ask_value(
    {
      label = t.name(),
      now = now * t.scale,
      min = t.min * t.scale,
      max = t.max * t.scale,
      show = function(v: number): string return t.format(v / t.scale) end,
    },
    function(typed: number)
      local v = typed / t.scale
      local list = t.points()
      local beat = at and list[at].beat or beat_of(s)
      local was = at and (" (was " .. t.format(list[at].value) .. ")") or " (a new point)"
      if at then
        list[at].value = v
      else
        list[#list + 1] = new_point(beat, v)
      end
      write(t, list, "Set a point")
      s.value = v
      paw.notify(string.format("%s: the point at %s is %s now%s", t.name(), paw.time.format(beat), t.format(v), was))
    end
  )
end

local SHAPES: {Shape} = {"linear", "hold", "smooth"}

--- The shape after `shape` in turn.
local function next_shape(shape: Shape): Shape
  for i, name in ipairs(SHAPES) do
    if name == shape then
      return SHAPES[i % #SHAPES + 1]
    end
  end
  return SHAPES[1]
end

--- Give the stretches that leave the points `list` (indices) a shape: the
--- next one in turn after the first's that the curve has, when `shape` is
--- nil.
local function shape_points(t: Target, points: {Point}, list: {integer}, shape?: Shape)
  if #list == 0 then
    return paw.notify("no point there", "warn")
  end
  if not shape then
    shape = next_shape(points[list[1]].shape)
    for _ = 1, #SHAPES do
      if t.has(shape) then
        break
      end
      shape = next_shape(shape)
    end
  end
  if not t.has(shape) then
    local why = t.kind == "control" and ": a controller's moves hold until the next" or ""
    return paw.notify(t.name() .. " has no " .. shape .. " stretches" .. why, "warn")
  end
  for _, i in ipairs(list) do
    points[i].shape = shape
  end
  write(t, points, "Shape the curve")
  paw.notify(shape .. (shape == "smooth" and ": `}` `{` bend it" or ""))
end

--- The next shape for the stretch from the point under the cursor.
function M.cycle_shape()
  local win, t, s, points = here()
  if not win then
    return
  end
  local at = point_under(points, s, grid_of(win))
  if not at then
    return paw.notify("no point under the cursor", "warn")
  end
  shape_points(t, points, {at}, nil)
end

--- Bend the smooth stretch from the point under the cursor.
function M.tension(by: number)
  local win, t, s, points = here()
  if not win then
    return
  end
  local _, q = point_under(points, s, grid_of(win))
  if not (q and q.shape == "smooth") then
    return paw.notify("no smooth stretch from here: `~` makes one", "warn")
  end
  q.tension = util.clamp((q.tension or 0) + by, -1, 1)
  write(t, points, "Bend the curve")
  paw.notify(string.format("tension %+.2f", q.tension))
end

--- The indices of the points in a region.
local function chosen(points: {Point}, region: Region): {integer}
  local span = span_of(region)
  local out: {integer} = {}
  for i, q in ipairs(points) do
    if in_span(q, span) then
      out[#out + 1] = i
    end
  end
  return out
end

--- What an operator of the curve gets: the window, its curve and its
--- state, the curve's points, the indices of those in the region, the
--- region, the count and the register.
local record OpArgs
  win: Window
  t: Target
  s: State
  points: {Point}
  list: {integer}
  region: Region
  count: integer
  register: string
end

--- An operator on the points of a region, on the focused window's curve.
local function on_region(fn: function(a: OpArgs)): Op
  return function(region: Region, ctx?: KeyContext)
    local win, t, s, points = here()
    if not win then
      return
    end
    fn(
      {
        win = win,
        t = t,
        s = s,
        points = points,
        list = chosen(points, region),
        region = region,
        count = ctx and ctx.count or 1,
        register = ctx and ctx.register,
      }
    )
  end
end

local function without(points: {Point}, list: {integer}): {Point}
  local gone: {integer: boolean} = {}
  for _, i in ipairs(list) do
    gone[i] = true
  end
  local out: {Point} = {}
  for i, q in ipairs(points) do
    if not gone[i] then
      out[#out + 1] = q
    end
  end
  return out
end

local function yank(points: {Point}, list: {integer}, register: string): integer
  local first = list[1] and points[list[1]].beat or 0
  local out: {Point} = {}
  for _, i in ipairs(list) do
    local q = curves.copy(points[i])
    q.beat = q.beat - first
    out[#out + 1] = q
  end
  local value: Yanked = {kind = "curve", points = out}
  paw.keymap.setreg(value, register, true)
  return #out
end

--- The points of `keep` that no point of `over` lands on, and the points
--- of `over`: a point moved onto the tick of another takes its place.
local function over_others(keep: {Point}, over: {Point}): {Point}
  local landed: {integer: boolean} = {}
  for _, q in ipairs(over) do
    landed[timegrid.tick(q.beat)] = true
  end
  local out: {Point} = {}
  for _, q in ipairs(keep) do
    if not landed[timegrid.tick(q.beat)] then
      out[#out + 1] = q
    end
  end
  for _, q in ipairs(over) do
    out[#out + 1] = q
  end
  return curves.sorted(out)
end

--- The points from the first index of `list` to its last.
local function stretch(points: {Point}, list: {integer}): {Point}
  local out: {Point} = {}
  for i = list[1], list[#list] do
    out[#out + 1] = points[i]
  end
  return out
end

M.ops = {
  delete = on_region(
    function(a: OpArgs)
      if #a.list == 0 then
        return
      end
      yank(a.points, a.list, a.register)
      write(a.t, without(a.points, a.list))
    end
  ),
  yank = on_region(function(a: OpArgs) paw.notify(yank(a.points, a.list, a.register) .. " points yanked") end),
  raise = function(n: integer): Op
    return on_region(
      function(a: OpArgs)
        for _, i in ipairs(a.list) do
          a.points[i].value = nudge(a.t, a.points[i].value, n * a.count)
        end
        write(a.t, a.points)
      end
    )
  end,
  shift = function(n: integer): Op
    return on_region(
      function(a: OpArgs)
        local lines = n * a.count
        local g = grid_of(a.win)
        local moving: {Point} = {}
        for _, i in ipairs(a.list) do
          local q = a.points[i]
          q.beat = timegrid.beat(motion.relative(timegrid.tick(q.beat), lines, g))
          moving[#moving + 1] = q
        end
        write(a.t, over_others(without(a.points, a.list), moving))
        if paw.selection.get() then
          local to = motion.relative(a.s.tick, lines, g)
          paw.selection.shift(timegrid.beat(to - a.s.tick))
          a.s.tick = to
        end
      end
    )
  end,
  shape = on_region(function(a: OpArgs) shape_points(a.t, a.points, a.list, nil) end),
  thin = on_region(
    function(a: OpArgs)
      if #a.list < 3 and a.region.kind ~= "line" then
        return paw.notify("thinning needs three points or more", "warn")
      end
      if #a.list == 0 then
        return
      end
      local thinned = curves.thin(stretch(a.points, a.list), 0.01, a.t.frac)
      local out: {Point} = {}
      for i = 1, a.list[1] - 1 do
        out[#out + 1] = a.points[i]
      end
      for _, q in ipairs(thinned) do
        out[#out + 1] = q
      end
      for i = a.list[#a.list] + 1, #a.points do
        out[#out + 1] = a.points[i]
      end
      write(a.t, out)
      paw.notify(string.format("%d points, %d before", #out, #a.points))
    end
  ),
  smooth = on_region(
    function(a: OpArgs)
      if #a.list < 3 then
        return paw.notify("smoothing needs three points or more", "warn")
      end
      local soft = curves.smooth(stretch(a.points, a.list), a.count)
      for k = 1, #soft do
        a.points[a.list[1] + k - 1] = soft[k]
      end
      write(a.t, a.points)
      paw.notify(string.format("smoothed %d points", #a.list))
    end
  ),
  quantize = on_region(
    function(a: OpArgs)
      if #a.list == 0 then
        return
      end
      local g = grid_of(a.win, true)
      local part: {Point} = {}
      for _, i in ipairs(a.list) do
        part[#part + 1] = a.points[i]
      end
      local snapped = curves.quantize(
        part, function(beat: number): number return timegrid.beat(motion.nearest(timegrid.tick(beat), g)) end
      )
      write(a.t, over_others(without(a.points, a.list), snapped))
    end
  ),
}

--- Put the points of a register at the cursor, over what is there.
function M.paste(register: string, count?: integer)
  local win, t, s, points = here()
  if not win then
    return
  end
  local value = paw.keymap.getreg(register) as Yanked
  if not (value and value.kind == "curve") then
    return paw.notify("no points in the register: `y` some first", "warn")
  end
  local at = beat_of(s)
  local step = timegrid.step_of(grid_of(win), at)
  local length = 0.0
  for _, q in ipairs(value.points) do
    length = math.max(length, q.beat)
  end
  local period = length + step
  local times = count or 1
  local new: {Point} = {}
  for k = 0, times - 1 do
    for _, q in ipairs(value.points) do
      local c = curves.copy(q)
      c.beat = at + k * period + q.beat
      new[#new + 1] = c
    end
  end
  write(t, curves.splice(points, at, at + times * period - step, new), "Paste points")
end

-- Insert mode: drawing -----------------------------------------------------------------

--- Put the cursor's tick and value among the points drawn.
function M.insert_mark()
  local win = M.current()
  if not (insert and win and insert.win == win.id) then
    return
  end
  local s = state(win)
  local q = new_point(beat_of(s), s.value)
  local kept: {Point} = {}
  for _, p in ipairs(insert.points) do
    if timegrid.tick(p.beat) ~= s.tick then
      kept[#kept + 1] = p
    end
  end
  kept[#kept + 1] = q
  insert.points = curves.sorted(kept)
  insert.from, insert.to = math.min(insert.from, q.beat), math.max(insert.to, q.beat)
end

--- Start drawing at the cursor: from here, each move of the cursor puts a
--- point where it lands, at its value. Nothing is written until insert
--- mode is left.
function M.insert_start(on_curve: boolean)
  local win, t, s, points = here()
  if not win then
    return
  end
  if on_curve then
    s.value = value_at(t, points, beat_of(s))
  end
  insert = {win = win.id, from = beat_of(s), to = beat_of(s), points = {}}
  M.insert_mark()
  paw.keymap.set_mode("i")
end

--- Write what was drawn, as one undo step.
function M.insert_finish()
  local done = insert
  insert = nil
  if not (done and #done.points > 0) then
    return
  end
  local win = window_of(done.win)
  local t = win and M.target(win)
  if not t then
    return
  end
  write(t, curves.splice(t.points(), done.from, done.to, done.points), "Draw the curve")
end

paw.on(
  kernel.mode_changed,
  function(e: kernel.ModeChanged)
    if e.insert == "end" and insert then
      M.insert_finish()
    end
  end
)

-- Waves --------------------------------------------------------------------------------

local CHOICES = {"wave", "rate", "depth"}

--- What the wave under way reads as on the bottom line.
function M.gen_text(): string
  if not gen then
    return ""
  end
  local texts = {curves.waves[gen.wave], curves.rates[gen.rate][2], curves.depths[gen.depth][2]}
  local parts: {string} = {}
  for i, value in ipairs(texts) do
    parts[#parts + 1] = i == gen.choice and "[" .. value .. "]" or value
  end
  return table.concat(parts, " · ") .. "   <Tab> next choice · <C-n> <C-p> change it · <C-y> keep"
end

local function gen_write(first: boolean)
  local win = window_of(gen.win)
  local t = win and M.target(win)
  if not t then
    gen = nil
    return
  end
  -- Changed after the turn that wrote it: into the same undo step.
  if not first and api.undo_current() ~= gen.undo_before then
    api.undo_join(api.undo_current())
  end
  local wave = curves.generate(
    curves.waves[gen.wave],
    gen.from,
    gen.to,
    {
      rate = curves.rates[gen.rate][1],
      depth = curves.depths[gen.depth][1],
      centre = gen.centre,
      unfrac = t.unfrac,
      smooth = t.has("smooth"),
      seed = gen.seed,
    }
  )
  write(t, curves.splice(gen.before, gen.from, gen.to, wave), first and "Make a " .. curves.waves[gen.wave] or nil)
end

--- The place in `list` of the entry whose number is `v`, or `default`.
local function place(list: {{number, string}}, v: number | string, default: integer): integer
  local wanted = tonumber(v)
  for i, entry in ipairs(list) do
    if wanted and math.abs(entry[1] - wanted) < 1e-9 then
      return i
    end
  end
  return default
end

--- Make a wave over a range of the curve, from beat `from` to `to`. `wave`
--- is a name or a number in `paw.curves.waves`. `opts.rate` and
--- `opts.depth` are numbers or places in their lists. You can then step
--- through the choices until `<C-y>` or `<Esc>` keeps them.
function M.generate(wave: string | integer, from: number, to: number, opts?: WaveChoice)
  opts = opts or {}
  local win, t, _, points = here()
  if not win then
    return
  end
  if timegrid.tick(to) <= timegrid.tick(from) then
    return paw.notify("a wave needs a stretch of time: select one, or give a motion", "warn")
  end
  local index = math.tointeger(tonumber(wave))
  for i, name in ipairs(curves.waves) do
    if name == wave then
      index = i
    end
  end
  if not (index and curves.waves[index]) then
    return paw.notify("no wave `" .. tostring(wave) .. "`: " .. table.concat(curves.waves, ", "), "warn")
  end
  gen = {
    win = win.id,
    wave = index,
    from = from,
    to = to,
    before = points,
    choice = 1,
    seed = math.floor(from * 97 + to),
    rate = place(curves.rates, opts.rate, 3),
    depth = place(curves.depths, opts.depth, 2),
    centre = t.frac(value_at(t, points, from)),
    undo_before = api.undo_current(),
  }
  gen_write(true)
end

--- Step the current choice of the wave under way by `by` places.
function M.gen_step(by: integer)
  if not gen then
    return
  end
  local name = CHOICES[gen.choice]
  if name == "wave" then
    gen.wave = (gen.wave - 1 + by) % #curves.waves + 1
  elseif name == "rate" then
    gen.rate = (gen.rate - 1 + by) % #curves.rates + 1
  else
    gen.depth = (gen.depth - 1 + by) % #curves.depths + 1
  end
  gen_write(false)
end

--- Select the next choice (`by` 1) or the one before (-1) while you make a wave.
function M.gen_next(by: integer)
  if not gen then
    return
  end
  gen.choice = (gen.choice - 1 + by) % #CHOICES + 1
end

--- Keep the wave as it is.
function M.gen_finish()
  gen = nil
end

--- The wave menu, then the wave over a stretch.
local function wave_menu(from: number, to: number, where?: Where)
  local items: {contracts.MenuEntry} = {}
  for i, name in ipairs(curves.waves) do
    items[#items + 1] = {
      label = name:sub(1, 1):upper() .. name:sub(2),
      keys = tostring(i),
      run = function() M.generate(i, from, to) end,
    }
  end
  paw.ui.menu(items, where or {x = 4, y = 4})
end
M.wave_menu = wave_menu

--- The beats that a window shows: from its left edge over the plot.
local function shown_span(s: State): number, number
  return s.left, axis_of(s):beat_of(s.geo and s.geo.w or PLOT_COLUMNS)
end

-- Zoom and grid --------------------------------------------------------------------------

--- Zoom the editor's window in or out by `factor`.
function M.zoom(factor: number)
  local win, _, s = here()
  if not win then
    return
  end
  s.zoom = util.clamp(s.zoom * factor, 0.125, 64)
end

--- Make the editor's grid `by` times as coarse (`z]`, 2) or as fine (`z[`,
--- 0.5). On "auto" the density of the window changes, on a fixed grid its
--- setting. In a lane of another view, the grid of that view changes.
function M.grid(by: number)
  local win, _, s = here()
  if not win then
    return
  end
  if win.host then
    paw.commands.exec("grid by=" .. by)
    return
  end
  local g = grid_of(win)
  if g.setting.source == "auto" then
    local density, why = timegrid.scale_density(s.density or paw.opt.grid_density, by)
    if not density then
      return paw.notify(why, "warn")
    end
    s.density = density
  else
    s.grid = timegrid.scale_setting(g.setting.source, timegrid.step_of(g, beat_of(s)), by)
  end
  paw.notify("grid " .. timegrid.label_of(grid_of(win), s.tick))
end

-- The mouse ------------------------------------------------------------------------------

--- The beat and value under a cell of the drawing.
local function at_cell(win: Window, t: Target, x: number, y: number): number, number
  local s = state(win, t)
  local geo = s.geo
  local beat = axis_of(s):beat_of(x - geo.x)
  local f = 1 - (y - geo.y + 0.5) / geo.rows
  return math.max(0, beat), t.unfrac(util.clamp(f, 0, 1))
end

local function point_menu(win: Window, t: Target, at: integer): {contracts.MenuEntry}
  local q = t.points()[at]
  local items: {contracts.MenuEntry} = {}
  for _, shape in ipairs(SHAPES) do
    items[#items + 1] = {
      label = shape:sub(1, 1):upper() .. shape:sub(2),
      checked = q.shape == shape,
      enabled = t.has(shape),
      run = function() shape_points(t, t.points(), {at}, shape) end,
    }
  end
  items[#items + 1] = "-"
  items[#items + 1] = {
    label = "Set its value…",
    run = function() local s = state(win, t); s.tick, s.value = timegrid.tick(q.beat), q.value; M.type_value() end,
  }
  items[#items + 1] = {
    label = "Remove the point",
    run = function() local list = t.points(); table.remove(list, at); write(t, list, "Remove a point") end,
  }
  return items
end

local function curve_menu(win: Window, t: Target, where: Where): {contracts.MenuEntry}
  local s = state(win, t)
  local whole: Region = {kind = "line", c0 = 0, c1 = 0, r0 = 0, r1 = 0}
  local from, to = shown_span(s)
  local id = win.id
  local own = not (loose and id is integer and id == loose.id)
  local items: {contracts.MenuEntry} = {
    {label = "Add a point here", run = function() M.add(false) end},
    {label = "Draw a wave over what shows…", run = function() wave_menu(from, to, where) end},
    "-",
    {label = "Thin out the points", run = function() M.ops.thin(whole) end},
    {label = "Smooth the curve", run = function() M.ops.smooth(whole) end},
    {label = "Quantize to the grid", run = function() M.ops.quantize(whole) end},
    "-",
    {label = "Close the window", run = function() layout.close(win as Node) end, enabled = own},
  }
  return items
end

--- The handlers of a gesture of the pointer in the editor.
local record Grab is MouseModule.Handlers
end

--- The tick where a press of the pointer at `beat` puts the cursor or a
--- point: the line of the cell under it, or `beat` itself with `free`.
local function pressed(beat: number, free: boolean, g: Grid): integer
  return timegrid.tick(motion.pointer_press(beat, free, g))
end

--- Draw over empty space from the press at `first` with value `value`:
--- a point on each line of the grid that the pointer crosses. A click
--- alone adds a point.
local function draw_gesture(
  win: Window, t: Target, e: contracts.MouseEvent, first: integer, value: number, free: boolean
)
  local s = state(win, t)
  local time = grid_of(win)
  local points = t.points()
  local drawn: {integer: number} = {[first] = value}
  s.tick, s.value = first, value
  local function list(): {Point}, number, number
    local out: {Point} = {}
    local from, to = math.huge, -math.huge
    for tick, v in pairs(drawn) do
      local b = timegrid.beat(tick)
      out[#out + 1] = new_point(b, v)
      from, to = math.min(from, b), math.max(to, b)
    end
    return curves.sorted(out), from, to
  end
  drag = {win = win.id}
  local prev_tick, prev_value = first, value
  local drawing: Grab = {
    drag = function(d: contracts.MouseEvent)
      local b, v = at_cell(win, t, d.x, d.y)
      local now = pressed(b, free, time)
      if not free and now ~= prev_tick then
        local lo, hi = math.min(prev_tick, now), math.max(prev_tick, now)
        for _, line in ipairs(time:lines(lo + 1, hi)) do
          drawn[line] = prev_value + (v - prev_value) * (line - prev_tick) / (now - prev_tick)
        end
      end
      drawn[now] = v
      prev_tick, prev_value = now, v
      s.tick, s.value = now, v
      local new, from, to = list()
      drag.points = curves.splice(points, from, to, new)
    end,
    up = function()
      drag = nil
      local new, from, to = list()
      write(t, curves.splice(points, from, to, new), #new > 1 and "Draw the curve" or "Add a point")
    end,
    cancel = function() drag = nil end,
  }
  mouse.grab(e, drawing)
end

--- Choose the point `at` and drag it in time and value: its beat goes to
--- the nearest line of the grid, or where the pointer is with `free`.
local function point_gesture(win: Window, t: Target, e: contracts.MouseEvent, at: integer, free: boolean)
  local s = state(win, t)
  local time = grid_of(win)
  local points = t.points()
  local q = points[at]
  s.tick, s.value = timegrid.tick(q.beat), q.value
  drag = {win = win.id}
  local moving: Grab = {
    drag = function(d: contracts.MouseEvent)
      local b, v = at_cell(win, t, d.x, d.y)
      local copies: {Point} = {}
      for i, p in ipairs(points) do
        copies[i] = curves.copy(p)
      end
      local held = copies[at]
      held.beat, held.value = motion.pointer_edge(b, free, time), util.clamp(v, t.min, t.max)
      drag.points = curves.sorted(copies)
      s.tick, s.value = timegrid.tick(held.beat), held.value
    end,
    up = function()
      local done = drag
      drag = nil
      if done and done.points then
        write(t, done.points, "Move a point")
      end
    end,
    cancel = function() drag = nil end,
  }
  mouse.grab(e, moving)
end

--- The index of the point drawn at the cell `x`, `y` of the screen, or a
--- row of either side of it, or nil.
local function point_in_cell(win: Window, t: Target, x: number, y: number): integer
  local s = state(win, t)
  local geo, ax = s.geo, axis_of(s)
  local at: integer
  for i, q in ipairs(t.points()) do
    local px = geo.x + ax:x_of(q.beat)
    local py = geo.y + math.floor((1 - t.frac(q.value)) * (geo.rows - 0.01))
    if px == x and math.abs(py - y) <= 1 then
      at = i
    end
  end
  return at
end

def.on_mouse = function(node: contracts.Window, e: contracts.MouseEvent): boolean
  local win = node as Window
  local t = M.target(win)
  if not t then
    return
  end
  local s = state(win, t)
  local geo = s.geo
  if not geo then
    return
  end
  -- The wheel scrolls in time; with Ctrl it zooms.
  local step = mouse.wheel(e)
  if step then
    if mouse.has(e, "C") then
      s.zoom = util.clamp(s.zoom * (step < 0 and 2 or 0.5), 0.125, 64)
    else
      s.left = math.max(0, s.left + axis_of(s):beats(step * 4))
    end
    return
  end
  local inside = e.x >= geo.x and e.x < geo.x + geo.w and e.y >= geo.y and e.y < geo.y + geo.rows
  if e.kind == "move" then
    if inside then
      mouse.hint("curve: click a point to choose it, drag to move it · drag elsewhere to draw · right click for more")
    end
    return
  end
  if e.kind ~= "down" or not inside then
    return
  end
  local own = node as Node
  if layout.current() ~= own and own ~= loose then
    layout.enter(own)
  end
  local where: Where = {x = e.x + (e.view_x or 0), y = e.y + (e.view_y or 0)}
  local beat, value = at_cell(win, t, e.x, e.y)
  local at = point_in_cell(win, t, e.x, e.y)
  if e.button == "right" then
    local menu: Grab = {
      up = function(u: contracts.MouseEvent)
        if u.moved then
          return
        end
        if at then
          return paw.ui.menu(point_menu(win, t, at), where)
        end
        s.tick, s.value = pressed(beat, false, grid_of(win)), value
        paw.ui.menu(curve_menu(win, t, where), where)
      end,
    }
    mouse.grab(e, menu)
    return
  end
  if e.button ~= "left" then
    return
  end
  local free = mouse.has(e, "S")
  if at then
    point_gesture(win, t, e, at, free)
  else
    draw_gesture(win, t, e, pressed(beat, free, grid_of(win)), value, free)
  end
end

-- Automating a parameter ------------------------------------------------------------------

--- Automate a macro of the chain of the part `part`. paw makes its lane,
--- with a first point at the value of the macro at the beat of the arrange
--- cursor, as one undo step, and shows the lanes of the part.
function M.automate_macro(part: integer, macro: types.ChainMacro)
  for _, lane in ipairs(api.lane_list(part)) do
    if lane.target == "macro" and lane.node == macro.id then
      return paw.notify("the macro " .. macro.name .. " is automated already: `gc` edits its curve")
    end
  end
  local beat = paw.cursor.beat
  api.undo_label("Automate the macro " .. macro.name)
  local ok, err = pcall(api.lane_add, part, {target = "macro", node = macro.id, points = {{beat, macro.value}}})
    as (boolean, string)
  if not ok then
    return paw.notify(messages.reason(err), "warn")
  end
  paw.notify(
    string.format(
      "the macro %s automated: a point at %s, %d %%",
      macro.name,
      paw.time.format(beat),
      math.floor(macro.value * 100 + 0.5)
    )
  )
  paw.lanes.open(part)
end

--- Automate a parameter of a device. paw makes its lane, with a first point
--- at its current value at the beat of the arrange cursor. paw shows the
--- lanes of the part as rows, with the cursor on the new lane, and tells you.
function M.automate(device_id: integer, key: string): objects.Lane
  local d = api.device_get(device_id)
  local info: types.ParamInfo
  for _, p in ipairs(d.param_info) do
    if p.key == key then
      info = p
    end
  end
  if not info then
    paw.notify("no parameter `" .. tostring(key) .. "` on " .. d.name, "warn")
    return nil
  end
  local device = paw.device(device_id)
  local lane = device:lane(key)
  local beat = paw.cursor.beat
  if lane then
    paw.notify(paw.lanes.name(lane.id) .. " is automated already: `gc` edits its curve")
  else
    api.undo_label("Automate " .. info.name)
    lane = device:automate(key)
    lane:add(beat, d.params[key])
    paw.notify(
      string.format(
        "%s automated: a point at %s, %s · `gc` edits the curve",
        paw.lanes.name(lane.id),
        paw.time.format(beat),
        paw.params.format(info, d.params[key])
      )
    )
  end
  paw.lanes.open(d.part)
  paw.cursor.set_part(d.part, lane.id)
  return lane
end

-- Commands and keys ---------------------------------------------------------------------

local command, map = paw.command, paw.keymap.set
local type Result = contracts.CommandResult
local type Context = contracts.CommandContext

local OPEN_WORDS: {string: boolean} = {window = true, here = true, note = true, lane = true, split = true}

command(
  "curve.open",
  function(ctx: Context): Result
    local uri = ctx.args[1] and tostring(ctx.args[1])
    local opts: {string: boolean} = {}
    if uri and OPEN_WORDS[uri] then
      opts[uri], uri = true, nil
    end
    local focused = paw.ui.views:get(paw.ui.focused)
    if opts.lane and focused and focused.curve_lane then
      local ok, why = focused:curve_lane()
      if not ok then
        paw.notify(why, "warn")
      end
      return
    end
    for i = 2, #ctx.args do
      opts[tostring(ctx.args[i])] = true
    end
    if ctx.args.device and ctx.args.param then
      uri = paw.address.param(math.tointeger(tonumber(ctx.args.device)), tostring(ctx.args.param))
    end
    local why: string
    if not uri then
      uri, why = M.under_cursor(opts.note)
    end
    if not uri then
      paw.notify(why, "warn")
      return
    end
    local beat = paw.ui.focused ~= "curve" and paw.cursor.beat or nil
    local note = paw.editor.focused()
    if note then
      local clip = note:clip()
      beat = clip and clip.start + note:beat()
    end
    local win, err = M.open(uri, {window = opts.window, here = opts.here, vertical = opts.vertical, beat = beat})
    if not win then
      paw.notify(err, "warn")
    end
  end,
  {
    desc = "Edit a curve: `curve.open paw://lane/3`, `curve.open paw://tempo`; without one, what the cursor is on (a lane row, a parameter, the piano roll's lane; `note` the note's own); `window` in a window of its own; `lane` in a lane of the piano roll",
    complete = function(): {string} return {"window", "here", "note", "vertical", "lane", "split", "paw://tempo"} end,
  }
)
command(
  "curve.window",
  function(): Result
    local win = M.current()
    local uri = win and uri_of(win)
    if not uri then
      paw.notify("no curve here: `:curve.open` opens one", "warn")
      return
    end
    M.open(uri, {window = true})
  end,
  {desc = "Show this curve in a window of its own, in the graphical frontend"}
)
command(
  "param.automate",
  function(ctx: Context): Result
    local device, key = math.tointeger(tonumber(ctx.args[1])), ctx.args[2] and tostring(ctx.args[2])
    if not (device and key) then
      local panel = paw.ui.views:get("inspector") as Inspector
      local _, row = panel:selected()
      if row and row.macro then
        M.automate_macro(panel:part_id(), row.macro)
        return
      end
      if not (row and row.param) then
        paw.notify("no parameter or macro under the cursor", "warn")
        return
      end
      device, key = row.device.id, row.param.key
    end
    M.automate(device, key)
  end,
  {
    desc = "Automate a parameter or a macro (the devices view's under the cursor): its lane, a first point at its value at the cursor, shown as a row",
  }
)
command(
  "curve.generate",
  function(ctx: Context): Result
    local win, _, s = here()
    if not win then
      return
    end
    local sel = paw.selection.extent()
    local from, to = shown_span(s)
    if sel and sel.view == "curve" then
      from, to = column_origin() + sel.c0, column_origin() + sel.c1
    end
    paw.keymap.set_mode("n")
    M.generate(
      ctx.args[1] and tostring(ctx.args[1]) or "sine",
      from,
      to,
      {rate = ctx.args.rate as (number | string), depth = ctx.args.depth as (number | string)}
    )
  end,
  {
    desc = "Draw a wave over the selection, or what shows: `curve.generate sine rate=1 depth=0.5` (rate in beats a cycle, depth a fraction of the height)",
    complete = function(): {string} return curves.waves end,
  }
)

local nx: {KeymapModule.Mode} = {"n", "x"}

--- Map `lhs` in the curve editor.
local function cmap(lhs: string, rhs: KeymapModule.Rhs, desc: string, opts?: KeymapModule.MapOptions)
  local o: KeymapModule.MapOptions = opts or {}
  o.view, o.desc = "curve", desc
  map(lhs, rhs, o)
end

--- A key that runs `fn` with its count (1 when none is typed) times
--- `sign`.
local function counted(fn: function(n: integer), sign: integer): contracts.KeyFn
  return function(ctx?: KeyContext) fn(sign * (ctx and ctx.count or 1)) end
end

--- A key that bends the smooth stretch by a quarter for each of its count.
local function bend(sign: integer): contracts.KeyFn
  return function(ctx?: KeyContext) M.tension(sign * 0.25 * (ctx and ctx.count or 1)) end
end

local MOTIONS: {{string, contracts.KeyFn, string}} = {
  {"l", counted(M.move, 1), "Right one grid step"},
  {"h", counted(M.move, -1), "Left one grid step"},
  {"<Right>", counted(M.move, 1), "Right one grid step"},
  {"<Left>", counted(M.move, -1), "Left one grid step"},
  {"k", counted(M.climb, 1), "A step higher"},
  {"j", counted(M.climb, -1), "A step lower"},
  {"<Up>", counted(M.climb, 1), "A step higher"},
  {"<Down>", counted(M.climb, -1), "A step lower"},
  {"<C-u>", counted(M.climb, 10), "Ten steps higher"},
  {"<C-d>", counted(M.climb, -10), "Ten steps lower"},
  {"w", function(ctx?: KeyContext) M.to_point(1, ctx and ctx.count) end, "Next point"},
  {"b", function(ctx?: KeyContext) M.to_point(-1, ctx and ctx.count) end, "Previous point"},
  {"e", function(ctx?: KeyContext) M.to_point(1, ctx and ctx.count) end, "Next point"},
  {"0", function() M.to_end(-1) end, "First point"},
  {"$", function() M.to_end(1) end, "Last point"},
}
for _, m in ipairs(MOTIONS) do
  cmap(m[1] as string, m[2] as contracts.KeyFn, m[3] as string, {motion = true})
end
cmap("|", "cursor.bar", "Bar N", {motion = true, jump = true})
cmap("o", function() M.add(false) end, "Add a point at the cursor")
cmap("A", function() M.add(true) end, "Add a point on the curve at the cursor")
cmap("x", counted(M.remove, 1), "Remove the point under the cursor")
-- A point's main value is its height, its second the bend of the smooth
-- stretch from it.
cmap("+", counted(M.nudge_point, 1), "Raise the point under the cursor", {role = "main+"})
cmap("-", counted(M.nudge_point, -1), "Lower the point under the cursor", {role = "main-"})
cmap("<C-a>", counted(M.nudge_point, 1), "Raise the point under the cursor by the count", {role = "main+"})
cmap("<C-x>", counted(M.nudge_point, -1), "Lower the point under the cursor by the count", {role = "main-"})
cmap("}", bend(1), "Bend the smooth stretch: move early", {role = "second+"})
cmap("{", bend(-1), "Bend the smooth stretch: move late", {role = "second-"})
cmap("c", function() M.type_value() end, "Type the value of the point under the cursor")
cmap("~", function() M.cycle_shape() end, "The next shape of the stretch from the point: straight, held, smooth")
cmap("i", function() M.insert_start(false) end, "Draw: the cursor's moves put points, from its value")
cmap("a", function() M.insert_start(true) end, "Draw from the curve's value at the cursor")
cmap("p", function(ctx?: KeyContext) M.paste(ctx and ctx.register, ctx and ctx.count) end, "Paste points at the cursor")
cmap("zi", function() M.zoom(2) end, "Zoom in")
cmap("zo", function() M.zoom(0.5) end, "Zoom out")
cmap("z]", function() M.grid(2) end, "Coarser grid")
cmap("z[", function() M.grid(0.5) end, "Finer grid")
cmap("<C-w>f", "curve.window", "Show the curve in a window of its own")

local function op(lhs: string, fn: Op, desc: string, mode?: {KeymapModule.Mode})
  local modes: {KeymapModule.Mode} = mode or nx
  map(lhs, nil, {view = "curve", mode = modes, desc = desc, operator = fn as KeymapModule.Operator, each = true})
end
M.ops.wave = function(region: Region)
  if region.kind == "line" then
    local win, _, s = here()
    if win then
      wave_menu(shown_span(s))
    end
    return
  end
  local o = column_origin()
  wave_menu(o + region.c0, o + region.c1)
end
op("d", M.ops.delete, "Delete points")
op("y", M.ops.yank, "Yank points")
op("gS", M.ops.thin, "Thin out points")
op("gs", M.ops.smooth, "Smooth points")
op("gq", M.ops.quantize, "Quantize points to the grid")
op(">", M.ops.shift(1), "Move points later")
op("<lt>", M.ops.shift(-1), "Move points earlier")
-- `~` looks like a wave.
op("g~", M.ops.wave, "Draw a wave")
op("x", M.ops.delete, "Delete the points selected", {"x"})
op("+", M.ops.raise(1), "Raise the points selected", {"x"})
op("-", M.ops.raise(-1), "Lower the points selected", {"x"})
op("<C-a>", M.ops.raise(1), "Raise the points selected by the count", {"x"})
op("<C-x>", M.ops.raise(-1), "Lower the points selected by the count", {"x"})
op("L", M.ops.shift(1), "Move the points selected later", {"x"})
op("H", M.ops.shift(-1), "Move the points selected earlier", {"x"})
op("~", M.ops.shape, "The next shape for the points selected", {"x"})

-- Insert mode: each move of the cursor draws.
local DRAWS: {{string, function(), string}} = {
  {"l", function() M.move(1) end, "Draw a grid step right"},
  {"h", function() M.move(-1) end, "Back a grid step"},
  {"<Right>", function() M.move(1) end, "Draw a grid step right"},
  {"<Left>", function() M.move(-1) end, "Back a grid step"},
  {"k", function() M.climb(1) end, "Draw a step higher"},
  {"j", function() M.climb(-1) end, "Draw a step lower"},
  {"<Up>", function() M.climb(1) end, "Draw a step higher"},
  {"<Down>", function() M.climb(-1) end, "Draw a step lower"},
  {"K", function() M.climb(10) end, "Draw ten steps higher"},
  {"J", function() M.climb(-10) end, "Draw ten steps lower"},
  {"<C-u>", function() M.climb(10) end, "Draw ten steps higher"},
  {"<C-d>", function() M.climb(-10) end, "Draw ten steps lower"},
}
for _, d in ipairs(DRAWS) do
  local fn = d[2] as function()
  map(d[1] as string, function() fn(); M.insert_mark() end, {view = "curve", mode = "i", desc = d[3] as string})
end

-- A wave's choices.
local function gmap(lhs: string, fn: function(), desc: string)
  map(lhs, fn, {view = "curve.gen", desc = desc, repeatable = false})
end
gmap("<Tab>", function() M.gen_next(1) end, "The wave's next choice")
gmap("<S-Tab>", function() M.gen_next(-1) end, "The wave's choice before")
gmap("<C-n>", function() M.gen_step(1) end, "Change the choice")
gmap("<C-p>", function() M.gen_step(-1) end, "Change the choice back")
gmap("<C-y>", M.gen_finish, "Keep the wave")
gmap("<Esc>", M.gen_finish, "Keep the wave")

local record ViewFocused
  view: string
end
local view_focused: events.Event<ViewFocused> = events.event("view.focused")
paw.on(
  view_focused,
  function()
    if gen then
      M.gen_finish()
    end
  end
)

paw.ui.keybar.set(
  "curve",
  "n",
  {
    {"i", "draw"},
    {"o", "point"},
    {"x", "remove"},
    {"w", "next"},
    {"~", "shape"},
    {"g~", "wave"},
    {"?", "keys"},
    {"", "close", ":q"},
  }
)
paw.ui.keybar.set("curve", "i", {{"h", "back"}, {"l", "right"}, {"k", "up"}, {"j", "down"}, {"<Esc>", "write"}})
paw.ui.keybar.set(
  "curve", "x", {{"d", "delete"}, {"+", "raise"}, {"<lt>", "earlier"}, {">", "later"}, {"gs", "smooth"}, {"g~", "wave"}}
)
paw.ui.keybar.set("curve.gen", "n", {{"<Tab>", "next choice"}, {"<C-n>", "change"}, {"<C-y>", "keep"}})

-- Where it opens from: `gC` or Enter on a lane row, a parameter, the mixer's
-- fader or pan, the piano roll's lanes (`gX` the pitch bend lane of a note).
map("gC", "curve.open", {view = "arrange.lane", desc = "Edit this lane's curve"})
map("<CR>", "curve.open", {view = "arrange.lane", desc = "Edit this lane's curve"})
map("gC", "curve.open", {view = "inspector", desc = "Edit the parameter's curve"})
map(
  "A",
  "param.automate",
  {view = "inspector", desc = "Automate the parameter: its lane, with a point at its value at the cursor"}
)
map(
  "gC", "curve.open lane", {view = "pianoroll", desc = "Focus the lane of the controller under the cursor, or add it"}
)

-- The keys the curve editor had before the rule (`paw.opt.keys = "classic"`).
local function classic(lhs: string, rhs: KeymapModule.Rhs, desc: string, opts?: KeymapModule.MapOptions)
  local o: KeymapModule.MapOptions = opts or {}
  o.view, o.desc = "curve", desc
  paw.keymap.classic(lhs, rhs, o)
end
classic("K", counted(M.climb, 10), "Ten steps higher", {motion = true})
classic("J", counted(M.climb, -10), "Ten steps lower", {motion = true})
classic("s", function() M.cycle_shape() end, "The next shape of the stretch from the point: straight, held, smooth")
classic(">", bend(1), "Bend the smooth stretch: move early", {mode = "n"})
classic("<lt>", bend(-1), "Bend the smooth stretch: move late", {mode = "n"})
classic("gw", "curve.window", "Show the curve in a window of its own")
classic("gn", nil, "Draw a wave", {mode = nx, operator = M.ops.wave as KeymapModule.Operator, each = true})
paw.keymap.classic(
  "gc", "curve.open lane", {view = "pianoroll", desc = "Focus the lane of the controller under the cursor, or add it"}
)
paw.keymap.classic("gC", "curve.open note", {view = "pianoroll", desc = "Edit the note's own expression as a curve"})
paw.keymap.classic("gc", "curve.open", {view = "inspector", desc = "Edit the parameter's curve"})

-- The frontends' menus and gestures.
local acts = gestures.act as MouseMenus.MoreActs
acts.automate_param = function(device: integer, key: string) M.automate(device, key) end
acts.open_curve = function(uri: string) M.open(uri) end

return M
