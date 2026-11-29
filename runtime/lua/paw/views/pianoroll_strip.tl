local api = require("paw.api")
local util = require("paw.util")
local theme = require("paw.theme")
local mouse = require("paw.mouse")
local axis = require("paw.axis")
local menus = require("paw.mouse_menus")
local lanes = require("paw.editor.lanes")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type contracts = require("paw.contracts")
local type CurvesModule = require("paw.curves")
local type Roll = require("paw.views.pianoroll")

local type Buf = contracts.Buf
local type MouseEvent = contracts.MouseEvent
local type Lane = contracts.EditorLane
local type Context = lanes.Context
local type PianoRoll = Roll.PianoRoll
local type Grab = Roll.Grab

local view = paw.ui.views:get("pianoroll") as PianoRoll
local A = paw.frontend.act

--- A controller move shown in a lane, and its place among the clip's.
local record Shown
  c: types.Control
  place: integer
end

--- What `M.picture` draws: the moves shown, the places chosen, the kind of
--- controller, the roll's scroll and zoom, the clip's length and the
--- part's colour.
local record Picture
  list: {Shown}
  chosen: {integer: boolean}
  kind: string
  scroll: number
  zoom: number
  length: number
  color: string
end

--- The lanes under the piano roll: the kinds of lane that it shows (how
--- hard each note plays, each controller, the program, the takes), what
--- each draws, and what the pointer does on them. A click on a lane's
--- name opens the menu of what it shows.
---
--- Over a controller: the left button held draws it, a press on a move's
--- head (the top of its bar) chooses it (Ctrl or Shift adds it or takes it
--- out) and a drag moves the chosen, Ctrl and a drag chooses the moves in a
--- box, the right button dragged draws a straight line and clicked opens
--- the menu. Each through `paw.frontend.act`.
local record M
  type Picture = Picture
  type Shown = Shown
  --- The lanes that the menu of a lane's name lists, in order.
  menu_lanes: {Lane}
  --- The short names of the controllers that have one.
  short_names: {integer: string}
  picture: function(g: contracts.Painter, px: contracts.StripPixels, o: Picture)
  press: function(self: PianoRoll, e: MouseEvent, clip: objects.Clip, placed: lanes.Placed): boolean
  controls: function(clip: objects.Clip, lane: Lane, info?: types.Clip): {Shown}
  all_controls: function(clip: objects.Clip, info?: types.Clip): {types.Control}
  is_control: function(lane: Lane): boolean
  curve_of: function(lane: Lane, clip: objects.Clip): string
end

M.short_names = {[1] = "mod", [2] = "brth", [7] = "vol", [10] = "pan", [11] = "expr", [64] = "ped"}

--- The moves of one clip as the lanes read them, kept while the clip's
--- `control_stamp` stays the same: every move, and the moves of each lane
--- by the lane's short name.
local record Kept
  id: integer
  stamp: integer
  all: {types.Control}
  lanes: {string: {Shown}}
end

local kept: Kept = {lanes = {}}

--- Every move of the clip, read from the kernel once for each change.
function M.all_controls(clip: objects.Clip, info?: types.Clip): {types.Control}
  local stamp = (info or api.clip_get(clip.id)).control_stamp
  if kept.id ~= clip.id or kept.stamp ~= stamp then
    kept = {id = clip.id, stamp = stamp, all = clip:controls(), lanes = {}}
  end
  return kept.all
end

--- The moves of the clip that a controller lane shows, each with its place.
function M.controls(clip: objects.Clip, lane: Lane, info?: types.Clip): {Shown}
  local all = M.all_controls(clip, info)
  local key = lane.kind .. (lane.number and tostring(lane.number) or "")
  local list = kept.lanes[key]
  if list then
    return list
  end
  list = {}
  for place, c in ipairs(all) do
    if paw.controls.is(c, lane.kind, lane.number) then
      list[#list + 1] = {c = c, place = place}
    end
  end
  kept.lanes[key] = list
  return list
end

--- True if the lane shows a controller that the curve editor edits.
function M.is_control(lane: Lane): boolean
  return lane.kind == "cc" or lane.kind == "bend" or lane.kind == "pressure"
end

--- The address of the curve of a controller lane (`paw.curves`).
function M.curve_of(lane: Lane, clip: objects.Clip): string
  return paw.address.clip(clip.id) .. "/control/" .. lane.kind .. (lane.kind == "cc" and "/" .. lane.number or "")
end

-- Drawing ----------------------------------------------------------------------------------

--- A lane's picture in pixels: `o.list` the moves shown (`{ c, place }`
--- each), `o.chosen` the places chosen, `o.kind` "bend" or "cc",
--- `o.scroll` and `o.zoom` the roll's, `o.length` the clip's, `o.color`
--- the part's.
function M.picture(g: contracts.Painter, px: contracts.StripPixels, o: Picture)
  local P = theme.palette
  local ppb = o.zoom * px.cell.w
  local function X(beat: number): number
    return (beat - o.scroll) * ppb
  end
  local first = o.list[1]
  local x0 = o.kind == "bend" and 0 or (first and math.max(0, math.floor(X(first.c.start))) or px.w)
  local x1 = math.min(px.w, math.floor(X(o.length) + 0.5))
  if x1 <= x0 then
    return
  end
  local points: {CurvesModule.Point} = {}
  if o.kind == "bend" then
    points[1] = {beat = o.scroll - 1, value = 0.5, shape = "hold"}
  end
  for _, item in ipairs(o.list) do
    points[#points + 1] = {beat = item.c.start, value = paw.controls.fraction(o.kind, item.c.value), shape = "hold"}
  end
  local part: contracts.StripPixels = {w = x1 - x0, h = px.h, cell = px.cell}
  local _, Y = paw.plot.curve(
    g:sub(x0, 0, x1 - x0, px.h),
    part,
    {
      points = points,
      from = o.scroll + x0 / ppb,
      pixels_per_beat = ppb,
      color = o.color,
      guides = false,
      markers = false,
      grid = false,
      fill = 0.3,
    }
  )
  for _, item in ipairs(o.list) do
    local x = X(item.c.start)
    if x >= x0 - 3 and x <= x1 + 3 then
      local y = Y(paw.controls.fraction(o.kind, item.c.value))
      g:rect(x - 2, y - 2, 4, 4, {fill = o.chosen[item.place] and P.bright or o.color})
    end
  end
end

--- A bar from the bottom of `rows` rows of `buf` in column `x`, `level`
--- eighths of a row high.
local function bar(buf: Buf, x: integer, rows: integer, level: number, style: string)
  local eighths = paw.draw.g.eighths
  for row = 0, rows - 1 do
    local amount = level - (rows - 1 - row) * 8
    if amount >= 1 then
      buf:text(x, row, eighths[math.min(8, math.floor(amount))], style)
    end
  end
end

--- The tallest bar of a column of the velocity lane, and its color.
local record Tallest
  level: number
  style: string
end

--- In visual mode in the roll, the velocities of the chosen notes as
--- "v75-85" (one value when they agree), or nil.
local function chosen_range(ctx: Context): string
  local region = paw.ui.focused == "pianoroll" and paw.keymap.selection()
  if not (region and region.view == "pianoroll") then
    return nil
  end
  local low, high: integer, integer = nil, nil
  for _, note in ipairs((paw.edit.roll.notes(ctx.clip, region))) do
    low = math.min(low or note.velocity, note.velocity)
    high = math.max(high or note.velocity, note.velocity)
  end
  if not low then
    return nil
  end
  return low == high and "v" .. low or string.format("v%d-%d", low, high)
end

--- The notes of the velocity lane: one bar for each note at the column of
--- its start. Where several notes start in one column (a chord), the
--- tallest bar shows, and the bar of the note under the cursor is drawn in
--- front of it, brighter.
local function draw_velocity(ctx: Context): string
  local rows = ctx.rows
  local tallest: {integer: Tallest} = {}
  local front_x: integer
  local under: types.Note
  for i, portion in ipairs(ctx.portions) do
    local fg = i == 1 and ctx.hue.fg or paw.draw.part_hue(api.part_get(portion.part)).fg
    local all, places = portion.clip:notes({from = ctx.from - portion.offset, to = ctx.to - portion.offset})
    for k, note in ipairs(all) do
      local x = ctx.axis:x_of(note.start + portion.offset)
      local level = note.velocity / 127 * rows * 8
      if not tallest[x] or tallest[x].level < level then
        tallest[x] = {level = level, style = fg}
      end
      if ctx.under_portion and ctx.under_portion.id == portion.id and places[k] == ctx.under_place then
        front_x, under = x, note
      end
    end
  end
  for x, t in pairs(tallest) do
    bar(ctx.buf, x, rows, t.level, t.style)
  end
  if under then
    bar(ctx.buf, front_x, rows, under.velocity / 127 * rows * 8, "Bright")
  end
  local range = chosen_range(ctx)
  if range then
    return range
  end
  return under and "v" .. under.velocity or nil
end

--- The value of a controller at a beat of the clip, or nil before its
--- first move (the wheel rests at 0).
local function value_at(list: {Shown}, beat: number, kind: string): number
  local value: number = kind == "bend" and 0 or nil
  for _, item in ipairs(list) do
    if item.c.start > beat + 1e-9 then
      break
    end
    value = item.c.value
  end
  return value
end

--- What a lane reads of the curve editor (paw/views/curve.lua): whether
--- insert mode or a drag holds points of a window that are not written,
--- and the points of a curve as the window shows them.
local record CurveEditor
  shown_points: function(win: contracts.CurveWindow, t: CurvesModule.Target): {CurvesModule.Point}
  drawing: function(win: contracts.CurveWindow): boolean
end

--- The moves of a controller lane as the curve editor shows them while
--- the lane has the keys: with what insert mode drew and did not write.
local function shown_moves(ctx: Context, win: contracts.CurveWindow): {Shown}
  local list = M.controls(ctx.clip, ctx.lane, ctx.info)
  local editor = (paw.curves as {string: CurveEditor}).editor
  local t = win and editor.drawing(win) and paw.curves.target(win.uri)
  if not t then
    return list
  end
  local drawn: {Shown} = {}
  for i, q in ipairs(editor.shown_points(win, t)) do
    drawn[i] = {
      c = {start = q.beat - ctx.info.start, value = q.value, type = ctx.lane.kind as types.ControlType},
      place = 0,
    }
  end
  return drawn
end

--- The text at the right of a controller lane: its value at the cursor.
local function control_text(lane: Lane, value: number): string
  if lane.kind == "bend" then
    return string.format("%+d%%", math.floor(value * 100 + (value < 0 and -0.5 or 0.5)))
  end
  local amount = math.floor(value * 127 + 0.5)
  return lane.kind == "cc" and string.format("cc%d %d", lane.number, amount) or tostring(amount)
end

--- A controller lane: each column as high as the value that holds there,
--- the columns where a move is lit, the chosen brighter. In pixels under
--- the cells where the terminal shows them. With the keys, the cursor at
--- its beat and value.
local function draw_control(ctx: Context): string
  local lane, clip, rows, buf = ctx.lane, ctx.clip, ctx.rows, ctx.buf
  local kind = lane.kind
  local info = ctx.info
  local part = api.part_get(info.part)
  local hue = paw.draw.part_hue(part)
  local win = ctx.focused and view:curve_window()
  local list = shown_moves(ctx, win)
  local chosen: {integer: boolean} = {}
  for _, place in ipairs(paw.controls.chosen(clip.id)) do
    chosen[place] = true
  end
  local length = info.length
  local scroll, zoom = ctx.from, ctx.axis.zoom
  local pictured = buf:strip(
    0,
    0,
    ctx.width,
    rows,
    {
      key = "pianoroll:strip:" .. kind .. (lane.number and tostring(lane.number) or ""),
      under = true,
      draw = function(gp: contracts.Painter, px: contracts.StripPixels)
        M.picture(
          gp,
          px,
          {
            list = list,
            chosen = chosen,
            kind = kind,
            scroll = scroll,
            zoom = zoom,
            length = length,
            color = paw.draw.part_colour(part),
          }
        )
      end,
    }
  )
  if not pictured then
    local at = 1
    local value: number = kind == "bend" and 0 or nil
    for x = 0, ctx.width - 1 do
      local from, to = ctx.axis:cell_span(x)
      if from >= length then
        break
      end
      local here: Shown
      while list[at] and list[at].c.start < to - 1e-9 do
        value = list[at].c.value
        if list[at].c.start >= from - 1e-9 then
          here = list[at]
        end
        at = at + 1
      end
      if value then
        local style = here and (chosen[here.place] and "Bright" or hue.fg) or "Faint"
        bar(buf, x, rows, paw.controls.fraction(kind, value) * rows * 8, style)
      end
    end
  end
  if win then
    local s = win.state
    local x = ctx.axis:x_of(ctx.cursor)
    local f = paw.controls.fraction(kind, s.value or 0)
    local row = math.floor(util.clamp(rows - 1 - math.floor(f * rows - 1e-9), 0, rows - 1))
    if x >= 0 and x < ctx.width then
      buf:fill(x, row, 1, 1, nil, paw.keymap.mode == "i" and "InsertCursor" or "RollCursor")
    end
  end
  local now = value_at(list, ctx.cursor, kind)
  return now and control_text(lane, now) or nil
end

--- The program lane: the number of each program change at its column.
local function draw_program(ctx: Context): string
  local now: integer
  for _, c in ipairs(M.all_controls(ctx.clip, ctx.info)) do
    if c.type == "program" and c.key == nil then
      local x = ctx.axis:x_of(c.start)
      if x >= 0 and x < ctx.width then
        ctx.buf:text(x, ctx.rows - 1, tostring(c.program or 0), ctx.hue.fg)
      end
      if c.start <= ctx.cursor + 1e-9 then
        now = c.program or 0
      end
    end
  end
  return now and "p" .. now or nil
end

--- The takes lane: over the clip, the take that plays and how many takes it has.
local function draw_takes(ctx: Context): string
  local takes = paw.takes.of(ctx.clip.id)
  local x0 = math.max(0, ctx.axis:x_of(0))
  local room = math.max(1, ctx.width - x0)
  if not takes then
    ctx.buf:text(x0, 0, util.fit("one take", room), "Faint")
    return nil
  end
  local take = takes.list[takes.active]
  local text = string.format("take %d of %d · %s", takes.active, #takes.list, take and take.name or "")
  ctx.buf:text(x0, 0, util.fit(text, room), ctx.hue.fg)
  return string.format("%d/%d", takes.active, #takes.list)
end

--- The lanes of the controllers of `kind` that a clip has moves of.
local function used_controls(clip: objects.Clip, kind: string): {Lane}
  local seen: {integer: boolean} = {}
  local out: {Lane} = {}
  for _, c in ipairs(M.all_controls(clip)) do
    if c.type as string == kind and c.key == nil then
      local number = kind == "cc" and c.number or 0
      if not seen[number] then
        seen[number] = true
        out[#out + 1] = {kind = kind, number = kind == "cc" and c.number or nil}
      end
    end
  end
  table.sort(out, function(a: Lane, b: Lane): boolean return (a.number or 0) < (b.number or 0) end)
  return out
end

lanes.define(
  {
    name = "velocity",
    label = function(): string return "Velocity" end,
    short = function(): string return "vel" end,
    used = function(): {Lane} return {{kind = "velocity"}} end,
    draw = draw_velocity,
    scope = "pianoroll.lane.velocity",
  }
)
lanes.define(
  {
    name = "cc",
    label = function(lane: Lane): string
      local name = paw.music.cc_name(lane.number)
      return "CC " .. lane.number .. (name and " " .. name or "")
    end,
    short = function(lane: Lane): string return M.short_names[lane.number] or "cc" .. lane.number end,
    choices = function(): {Lane}
      local out: {Lane} = {}
      for n = 0, 127 do
        out[#out + 1] = {kind = "cc", number = n}
      end
      return out
    end,
    used = function(clip: objects.Clip): {Lane} return used_controls(clip, "cc") end,
    draw = draw_control,
    curve = M.curve_of,
    scope = "curve",
  }
)
lanes.define(
  {
    name = "bend",
    label = function(): string return "Pitch bend" end,
    short = function(): string return "bend" end,
    used = function(clip: objects.Clip): {Lane} return used_controls(clip, "bend") end,
    draw = draw_control,
    curve = M.curve_of,
    scope = "curve",
  }
)
lanes.define(
  {
    name = "pressure",
    label = function(): string return "Channel pressure" end,
    short = function(): string return "pres" end,
    used = function(clip: objects.Clip): {Lane} return used_controls(clip, "pressure") end,
    draw = draw_control,
    curve = M.curve_of,
    scope = "curve",
  }
)
lanes.define(
  {
    name = "program",
    label = function(): string return "Program" end,
    short = function(): string return "prog" end,
    used = function(clip: objects.Clip): {Lane} return used_controls(clip, "program") end,
    draw = draw_program,
  }
)
lanes.define(
  {
    name = "takes",
    label = function(): string return "Takes" end,
    short = function(): string return "takes" end,
    draw = draw_takes,
  }
)

M.menu_lanes = {
  {kind = "velocity"},
  {kind = "cc", number = 1},
  {kind = "cc", number = 11},
  {kind = "cc", number = 64},
  {kind = "bend"},
  {kind = "pressure"},
  {kind = "program"},
  {kind = "takes"},
}

-- The pointer ------------------------------------------------------------------------------

--- The menu of a lane's name, at `where` on the screen: what the lane
--- shows, more lanes, and to remove it.
local function lane_menu(self: PianoRoll, clip: objects.Clip, index: integer, where: contracts.MenuOptions)
  local state = self:lanes(clip)
  local now = state.list[index]
  local items: {contracts.MenuEntry} = {}
  for _, lane in ipairs(M.menu_lanes) do
    items[#items + 1] = {
      label = lanes.label(lane),
      checked = now.kind == lane.kind and now.number == lane.number,
      run = function() lanes.replace(state, index, lane) end,
    }
  end
  items[#items + 1] = {label = "More lanes…", run = function() paw.commands.run("roll.lanes") end}
  items[#items + 1] = {label = "Remove the lane", run = function() lanes.remove(state, index) end}
  paw.ui.menu(items, where)
end

--- What a press on a controller lane works with: the roll, the clip, the
--- controller, where the lane is, and the beat of a column and the value
--- (a fraction) of a row.
local record Press
  view: PianoRoll
  clip: objects.Clip
  kind: string
  number: integer
  top: integer
  rows: integer
  beat: function(x: number): number
  fraction: function(y: number): number
end

--- The right button: dragged, a straight line of moves from the press to
--- where it is let go; clicked, the menu of the lane.
local function press_line(p: Press, e: MouseEvent, where: contracts.MenuOptions)
  local x0, y0 = math.floor(e.x), math.floor(e.y)
  local id = p.clip.id
  local line: Grab = {
    strip = function(_: PianoRoll, buf: Buf)
      local d = (mouse.gesture() as Grab).d
      if d and d.moved then
        buf:text(x0, y0, paw.draw.g.point, "MouseBox")
        buf:text(math.floor(d.x), util.clamp(math.floor(d.y), p.top, p.top + p.rows - 1), paw.draw.g.point, "MouseBox")
      end
    end,
    drag = function(d: MouseEvent) (mouse.gesture() as Grab).d = d end,
    up = function(u: MouseEvent)
      if not u.moved then
        return paw.ui.menu(menus.strip(id, p.kind, p.number), where)
      end
      A.line_controls(id, p.kind, p.number, p.beat(x0), p.fraction(y0), p.beat(u.x), p.fraction(u.y), mouse.has(u, "S"))
    end,
  }
  mouse.grab(e, line)
end

--- The place of the move whose head is under the pointer, or nil: the top
--- of its bar, in the cell a terminal draws it in; within half a cell of
--- it in a window.
local function head_at(p: Press, e: MouseEvent): integer
  local g = p.view.geometry
  local ax = axis.new(p.view.scroll, g.zoom)
  local tx = e.x - g.keys
  local function on_head(c: types.Control): boolean
    local x = ax:exact(c.start)
    local f = paw.controls.fraction(p.kind, c.value)
    if e.fine then
      return math.abs(tx - x) <= 0.5 and math.abs(e.y - (p.top + p.rows * (1 - f))) <= 0.5
    end
    local level = f * p.rows * 8
    return ax:x_of(c.start) == tx and e.y == p.top + p.rows - 1 - math.max(0, math.floor((level - 1) / 8))
  end
  for place, c in ipairs(p.clip:controls()) do
    if paw.controls.is(c, p.kind, p.number) and on_head(c) then
      return place
    end
  end
  return nil
end

--- A press on the head of a move: chooses it (Ctrl turns it over, Shift
--- adds it), and a drag without either moves the chosen.
local function press_head(p: Press, e: MouseEvent, place: integer)
  local id, ax = p.clip.id, axis.new(p.view.scroll, p.view.geometry.zoom)
  local toggling = mouse.has(e, "C") or mouse.has(e, "S")
  if toggling then
    A.select_control(id, place, mouse.has(e, "C") and "toggle" or "add")
  else
    local among = false
    for _, chosen in ipairs(paw.controls.chosen(id)) do
      among = among or chosen == place
    end
    if not among then
      A.select_control(id, place, "only")
    end
  end
  mouse.grab(
    e,
    {
      drag = function(d: MouseEvent)
        mouse.hint(string.format("moving the chosen moves by %g beats", math.floor(ax:beats(d.dx) * 100 + 0.5) / 100))
      end,
      up = function(u: MouseEvent)
        if u.moved and not toggling then
          A.move_controls(id, ax:beats(u.dx), -u.dy / p.rows, mouse.has(u, "S"))
        end
      end,
    }
  )
end

--- Ctrl and a drag: a box that chooses the moves in it (Shift adds them).
local function press_box(p: Press, e: MouseEvent)
  local x0, y0 = e.x, e.y
  -- The last column a box takes in: a terminal's whole column, a
  -- window's pointer where it is.
  local reach = e.fine and 0 or 1
  mouse.grab(
    e,
    {
      up = function(u: MouseEvent)
        local a, b = math.min(x0, u.x), math.max(x0, u.x)
        A.select_controls(
          p.clip.id,
          p.kind,
          p.number,
          p.beat(a),
          p.fraction(math.max(y0, u.y)),
          p.beat(b + reach),
          p.fraction(math.min(y0, u.y)),
          mouse.has(u, "S") and "add" or "only"
        )
      end,
    }
  )
end

--- A drag of the left button: the moves under the stroke get its values.
local function press_draw(p: Press, e: MouseEvent)
  local stroke: {{number, number}} = {{p.beat(e.x), p.fraction(e.y)}}
  mouse.grab(
    e,
    {
      drag = function(d: MouseEvent)
        stroke[#stroke + 1] = {p.beat(d.x), p.fraction(d.y)}
        local f = stroke[#stroke][2]
        mouse.hint(
          p.kind == "bend" and string.format("bend %d", math.floor(8192 * (f * 2 - 1) + 0.5))
            or string.format("value %d", math.floor(127 * f + 0.5))
        )
      end,
      up = function() A.draw_controls(p.clip.id, p.kind as types.ControlType, p.number, stroke) end,
    }
  )
end

--- A press on the lane `placed`, `e` in the view's cells (fractions of
--- them from a window, `e.fine`): the lane's name opens its menu; a
--- controller lane is drawn on; the velocity lane is the roll's
--- (paw/views/pianoroll_mouse.tl). Returns whether the press was taken here.
function M.press(self: PianoRoll, e: MouseEvent, clip: objects.Clip, placed: lanes.Placed): boolean
  local g = self.geometry
  local where: contracts.MenuOptions = {x = math.floor(e.x + (e.view_x or 0)), y = math.floor(e.y + (e.view_y or 0))}
  if e.x < g.keys then
    if e.button == "left" or e.button == "right" then
      mouse.grab(
        e,
        {
          up = function(u: MouseEvent)
            if not u.moved then
              lane_menu(self, clip, placed.index, where)
            end
          end,
        }
      )
    end
    return true
  end
  local lane = placed.lane
  if lane.kind == "velocity" then
    return false
  end
  if not M.is_control(lane) then
    return true
  end
  local top, rows = g.head + g.lines + placed.top, placed.rows
  -- A terminal's cell at its middle, a window's pointer where it is.
  local half = e.fine and 0 or 0.5
  local p: Press = {
    view = self,
    clip = clip,
    kind = lane.kind,
    number = lane.number,
    top = top,
    rows = rows,
    beat = function(x: number): number return axis.new(self.scroll, g.zoom):beat_of(x - g.keys) end,
    fraction = function(y: number): number return util.clamp(1 - (y - top + half) / rows, 0, 1) end,
  }
  if e.button == "right" then
    press_line(p, e, where)
    return true
  end
  if e.button ~= "left" then
    return true
  end
  local place = head_at(p, e)
  if place then
    press_head(p, e, place)
  elseif mouse.has(e, "C") then
    press_box(p, e)
  else
    press_draw(p, e)
  end
  return true
end

return M
