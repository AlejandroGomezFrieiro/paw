-- The pointer in the arrange view, in both frontends. The view marks all
-- of itself as one hit region (`arrange`) and its timeline as a plane: a
-- press comes here from the terminal in whole cells and from a window in
-- fractions of them (`e.fine`), and finds what is under it (a clip and
-- which part, a header's control, the ruler's flags and edges, a lane's
-- point). The gesture calls `paw.frontend.act` with beats, rows and values.
-- A gesture that changes the project does so once, when the button is let
-- go, and is drawn over the view until then; one that moves a control or a
-- selection does so as it goes. Parts smaller than a cell (an audio clip's
-- fade handles, its gain line) only a window's pointer finds.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local gestures = require("paw.gestures")
local api = require("paw.api")
local axis = require("paw.axis")
local menus = require("paw.mouse_menus")
local timegrid = require("paw.timegrid")
local motion = require("paw.motion")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local selections = require("paw.selection")
local type Arrange = require("paw.views.arrange")
local heads = require("paw.heads")
local type roles = require("paw.roles.arrange")
local type FrontendModule = require("paw.frontend")
local type MouseModule = require("paw.mouse")
local type TempoModule = require("paw.tempo")
local type RulerModule = require("paw.ruler")
local type GroupsModule = require("paw.groups")
local type Buf = contracts.Buf
local type MouseEvent = contracts.MouseEvent
local type Row = Arrange.Row
local type Axis = axis.Axis

local util = paw.util
local mouse = paw.mouse
local view = paw.ui.views:get("arrange") as Arrange
local A = gestures.act

--- What is under the pointer (`hit`): where it is in the view (`x`, `y`)
--- and on the timeline (`tx`, `beat`), whether over the headers or the
--- timeline, and the area: "ruler" (the bars), "marks" (the regions'
--- row), "row" (another row of the ruler, `row_name`), "band" (`band`
--- the entry), "tempo" (`y0` its first line),
--- "part", "take", "lane" (`row` the row), "master" or "below". On a
--- part's timeline, the clip under it, which piece of it (`part`) and the warp
--- marker (`warp`).
local record Hit
  x: number
  y: number
  tx: number
  beat: number
  header: boolean
  timeline: boolean
  fine: boolean
  area: string
  row_name: string
  band: FrontendModule.BandState
  y0: integer
  row: Row
  clip: types.Clip
  part: string
  warp: integer
end

--- A gesture of this view: what it draws over the view while it holds
--- the pointer (`arrange`), the clip a window may let go over another
--- view (`clip`), and the last drag (`d`) or the columns of it (`dx`).
local record Grab is MouseModule.Handlers
  arrange: function(v: Arrange, buf: Buf)
  clip: integer
  d: MouseEvent
  dx: number
end

--- Hold the pointer from a press with this view's gesture.
local function hold(e: MouseEvent, grab: Grab)
  mouse.grab(e, grab)
end

--- The gesture under way, as this view made it.
local function held(): Grab
  return mouse.gesture() as Grab
end

-- Columns and beats through the view's time axis, which has its time
-- folds (paw/axis.tl, `view:current_axis`): the step of the grid drawn in
-- a column, and a move of the pointer in beats.
-- A press on a cell goes to the grid line drawn in it (paw/motion.tl, rule
-- 11); with `snap` off, to the beat at the left edge of the cell.
local function grid_at(self: Arrange, tx: number): number
  local from, to = self:current_axis():cell_span(math.floor(tx))
  if not paw.opt.snap then
    return from
  end
  return timegrid.beat(motion.press(from, to))
end
local function cells(self: Arrange, d: number): number
  return self:current_axis():beats(d)
end

--- Where the pointer of `e` is on the screen, for a menu there; `down`
--- lines lower.
local function screen_at(e: MouseEvent, down?: integer): contracts.MenuOptions
  return {x = e.x + (e.view_x or 0), y = e.y + (e.view_y or 0) + (down or 0)}
end

--- The beats from a press at column `x0` to the pointer at `x1` of the
--- timeline: a terminal's cells taken in whole, a window's pointer where
--- it is.
local function stretch(self: Arrange, x0: number, x1: number, fine: boolean): number, number
  if not fine then
    if x1 >= x0 then
      x1 = x1 + 1
    else
      x0 = x0 + 1
    end
  end
  return self:current_axis():beat_of(x0), self:current_axis():beat_of(x1)
end

--- Which part of clip `c` a press `into` columns from its start is on,
--- `cw` columns wide, `dy` lines under the row's top: "warp" with the
--- marker's place, an audio clip's "fade_in", "fade_out" or "gain" (a
--- window's handles at its top), "start" or "end" (a cell's worth at
--- either end, when it is three cells or more), or "body".
local function clip_part(ax: Axis, c: types.Clip, into: number, cw: number, dy: number, fine: boolean): string, integer
  local part, index = "body", nil as integer
  -- Where the clip's beats are in its cells, as the `clip` role draws them.
  local phase = ax:phase_at(ax:view(c.start))
  for i, m in ipairs(c.warp or {}) do
    local nx = ax:cells(m.beat - c.start)
    if fine then
      if nx > 0 and nx < cw and math.abs(into - nx) <= 0.6 and dy < 1 then
        part, index = "warp", i
      end
    else
      local cell = axis.cell(phase + nx)
      if cell > 0 and cell < cw and into == cell then
        part, index = "warp", i
      end
    end
  end
  if part == "body" and fine and c.kind == "audio" and dy < 0.55 then
    -- The handles at the top corners, where the fades end; the gain
    -- line along the top between them.
    local fade_in, fade_out = ax:cells(c.fade_in or 0), cw - ax:cells(c.fade_out or 0)
    if math.abs(into - fade_in) <= 0.6 then
      part = "fade_in"
    elseif math.abs(into - fade_out) <= 0.6 then
      part = "fade_out"
    elseif dy < 0.3 and into >= 1.3 and into <= cw - 1.3 then
      part = "gain"
    end
  end
  if part == "body" then
    local edge = fine and 0.9 or 1
    if cw >= 3 and into < edge then
      part = "start"
    elseif cw >= 2 and cw - into <= edge then
      part = "end"
    end
  end
  return part, index
end

--- The clip of a part row under timeline column `tx`, `dy` lines under
--- the row's top, and which part of it (`clip_part`).
local function clip_at(self: Arrange, row: Row, tx: number, dy: number, fine: boolean): types.Clip, string, integer
  local found: types.Clip
  local part: string
  local index: integer
  local ax = self:current_axis()
  -- A time fold's column holds no clip.
  if ax:fold_at(tx) then
    return nil
  end
  for _, c in ipairs(api.clip_list(row.id)) do
    local x0, cw: number, number
    if fine then
      x0 = ax:exact(c.start)
      cw = math.max(1, ax:exact(c.start + c.length) - x0)
    else
      local first, after = ax:range(c.start, c.start + c.length)
      x0, cw = first, after - first
    end
    if tx >= x0 and tx < x0 + cw then
      found = c
      part, index = clip_part(ax, c, tx - x0, cw, dy, fine)
    end
  end
  return found, part, index
end

--- The mark of the ruler under column `tx` of the view's line `y`, as
--- the ruler placed it last (paw/ruler.tl).
local function mark_at(self: Arrange, y: number, tx: number): contracts.RulerMark
  local placed = paw.ruler.at(self.geometry.ruler, math.floor(y), tx)
  return placed and placed.mark
end

--- A mark or a region on the ruler: `what` says which, `beat` is in the
--- time of the window, `length` is nil for a mark.
local record Pinned
  what: string
  id: integer
  beat: number
  length: number
  label: string
end

--- The mark or region under column `tx` of the view's line `y` of the
--- regions' row: its sign or its name, else its band.
local function pinned_at(self: Arrange, y: number, tx: number): Pinned
  local m = mark_at(self, y, tx)
  if m and m.kind == "region" then
    local r = paw.regions.find({id = m.ref})
    if not r then
      return nil
    end
    local from, to = paw.time.local_beat(r.beat), paw.time.local_beat(r.beat + r.length)
    return {what = "region", id = r.id, beat = from, length = to - from, label = paw.regions.label(r)}
  elseif m and m.kind == "mark" then
    local k = paw.marks.get(m.ref)
    return k and {what = "mark", id = k.id, beat = k.beat, label = paw.marks.label(k)}
  end
end

--- The tempo or signature change whose sign or value is under column `tx`
--- of the view's line `y`.
local function flag_at(self: Arrange, y: number, tx: number): TempoModule.Mark
  local m = mark_at(self, y, tx)
  if m and not m.to and (m.kind == "tempo" or m.kind == "signature") then
    return {beat = m.beat, kind = m.kind, text = m.label}
  end
end

--- The entry of an extension's band on band row `row` under column `tx`
--- of the timeline, as the view draws it.
local function band_at(self: Arrange, bands: FrontendModule.Bands, row: integer, tx: number): FrontendModule.BandState
  local found: FrontendModule.BandState
  for _, e in ipairs(bands.entries) do
    if e.row == row then
      local x0, x1 = self:current_axis():range(e.beat, e.beat + e.length)
      local span = e.length > 0 and x1 - x0 or api.str_width(e.name) + 2
      if tx >= x0 and tx < x0 + span then
        found = e
      end
    end
  end
  return found
end

--- What is under the pointer at `x`, `y` of the view (fractions of cells
--- from a window, `fine`).
local function hit(self: Arrange, x: number, y: number, fine: boolean): Hit
  local g = self.geometry
  local L = g.layout
  local out: Hit = {x = x, y = y, tx = x - g.hw, header = x < g.hw - 1, timeline = x >= g.hw, fine = fine}
  out.beat = self:current_axis():beat_of(out.tx)
  -- The ruler's rows, each in its place, then the bands under them.
  local place: RulerModule.Place
  for _, p in ipairs(L.places) do
    if y >= p.y and y < p.y + p.h then
      place = p
    end
  end
  local band_y = L.ruler_rows - L.bands.rows
  if place then
    local name = place.row.name
    if name == "bars" then
      out.area = "ruler"
    elseif name == "regions" then
      out.area = "marks"
    elseif name == "tempo" then
      out.area, out.y0 = "tempo", place.y
    else
      out.area, out.row_name = "row", name
    end
  elseif y >= band_y and y < L.ruler_rows then
    out.area = "band"
    out.band = band_at(self, L.bands, math.floor(y - band_y), out.tx)
  elseif y >= L.master.y and y < L.master.y + L.master.h then
    out.area = "master"
  else
    for _, row in ipairs(L.rows) do
      if y >= row.y and y < row.y + row.h then
        out.area, out.row = row.kind, row
      end
    end
    out.area = out.area or "below"
  end
  if out.area == "part" and out.timeline then
    out.clip, out.part, out.warp = clip_at(self, out.row, fine and out.tx or math.floor(out.tx), y - out.row.y, fine)
  end
  return out
end

--- The row of a drawn part (its place in `paw.groups.rows()`) at line `y`
--- of the view, the nearest one above or below when it is off the parts.
local function row_index(self: Arrange, y: number): integer
  local rows = self.geometry.layout.rows
  local best: integer
  for _, row in ipairs(rows) do
    if y >= row.y and y < row.y + row.h then
      return row.index
    end
    if row.y <= y then
      best = row.index
    end
  end
  return best or (rows[1] and rows[1].index) or 1
end

--- The line of the view where a drawn part's row is, if it is shown.
local function row_of(self: Arrange, index: integer): Row
  for _, row in ipairs(self.geometry.layout.rows) do
    if row.kind == "part" and row.index == index then
      return row
    end
  end
end

--- Where a gesture over the timeline is drawn: the view without its headers.
local function timeline(self: Arrange, buf: Buf): Buf
  local g = self.geometry
  return buf:sub(g.hw, 0, g.layout.tw, g.layout.master.y)
end

--- A clip where a drag will put it: on the timeline's plane, which a
--- window paints where the pointer is, between cells.
local function ghost(self: Arrange, row: Row, start: number, length: number, text: string)
  if not self.plane then
    return
  end
  local props: roles.ClipProps = {
    ghost = true,
    name = text,
    color = paw.draw.part_colour(api.part_get(row.id)),
  }
  self.plane:mark("clip", self:current_axis():view(start), row.y, length, row.h, props)
end

local function box(buf: Buf, x0: integer, y0: integer, x1: integer, y1: integer)
  local g = paw.draw.g
  local l, r, t, b = math.min(x0, x1), math.max(x0, x1), math.min(y0, y1), math.max(y0, y1)
  buf:fill(l, t, r - l + 1, 1, g.h, "MouseBox")
  buf:fill(l, b, r - l + 1, 1, g.h, "MouseBox")
  buf:fill(l, t, 1, b - t + 1, g.v, "MouseBox")
  buf:fill(r, t, 1, b - t + 1, g.v, "MouseBox")
end

-- The menu at the pointer -------------------------------------------------------------

--- The menu for what a right click was on, at `where` on the screen.
local function menu_at(self: Arrange, h: Hit, where: contracts.MenuOptions)
  local items: {contracts.MenuEntry}
  if h.area == "part" and h.timeline then
    if h.clip and h.part == "warp" then
      items = menus.warp(h.clip.id, h.warp)
    elseif h.clip then
      A.menu_target(h.clip.id, grid_at(self, h.tx))
      items = menus.clip(h.clip.id, grid_at(self, h.tx))
    else
      local set = paw.keymap.mode == "x" and selections.get()
      local sel = set and set.family == "ranges" and selections.span(set)
      local in_selection = sel
        and sel.c0
        and h.beat >= sel.c0
        and h.beat < sel.c1
        and h.row.index >= sel.r0
        and h.row.index <= sel.r1
      if in_selection then
        items = menus.selection()
      else
        A.select(h.row.id, grid_at(self, h.tx))
        items = menus.timeline(h.row.id, grid_at(self, h.tx))
      end
    end
  elseif h.area == "part" then
    A.select(h.row.id)
    items = menus.part(h.row.id)
  elseif h.area == "take" then
    items = menus.takes(h.row.id)
  elseif h.area == "lane" then
    items = menus.lane(h.row.lane.id)
  elseif h.area == "tempo" then
    items = menus.tempo_lane()
  end
  if items then
    paw.ui.menu(items, where)
  end
end

--- The menu of what a press was on, when its button is let go.
local function menu_on_release(self: Arrange, e: MouseEvent, h: Hit)
  hold(e, {up = function() menu_at(self, h, screen_at(e)) end})
end

-- Clips ---------------------------------------------------------------------------

--- The ids of the clips of the set of visual mode, in order.
local function chosen_clips(): {integer}
  return selections.chosen("clip")
end

--- The clips a gesture on clip `id` moves: the chosen ones, if it is one.
local function grabbed(id: integer): {integer}
  local ids = chosen_clips()
  for _, other in ipairs(ids) do
    if other == id then
      return ids
    end
  end
  return {id}
end

local function among_chosen(id: integer): boolean
  local ids = chosen_clips()
  for _, other in ipairs(ids) do
    if other == id then
      return #ids > 1
    end
  end
  return false
end

--- The clip `c` on its row as it would be with `change` made to its props:
--- drawn over itself while a fade or its gain is dragged.
local function redrawn(self: Arrange, row: Row, c: types.Clip, change: function(props: roles.ClipProps))
  if not self.plane then
    return
  end
  local part = api.part_get(row.id)
  local hue = paw.draw.part_hue(part)
  local ax = self:current_axis()
  local props = view.clip_props(c, paw.draw.part_colour(part), hue, "", ax, ax:view(c.start))
  props.key = "drag:clip"
  change(props)
  self.plane:mark("clip", self:current_axis():view(c.start), row.y, c.length, row.h, props)
end

--- An audio clip's fade handle dragged: the fade ends where it is let go.
local function press_fade(self: Arrange, e: MouseEvent, h: Hit, c: types.Clip)
  local out = h.part == "fade_out"
  local function beats(dx: number): number
    local d = cells(self, dx)
    return util.clamp(out and (c.fade_out or 0) - d or (c.fade_in or 0) + d, 0, c.length)
  end
  hold(
    e,
    {
      arrange = function(v: Arrange)
        local d = held().d
        if d then
          redrawn(
            v,
            h.row,
            c,
            function(props: roles.ClipProps)
              if out then
                props.fade_out = beats(d.dx)
              else
                props.fade_in = beats(d.dx)
              end
            end
          )
        end
      end,
      drag = function(d: MouseEvent)
        held().d = d
        mouse.hint(string.format("fade %s: %s beats", out and "out" or "in", util.round(beats(d.dx), 0.01)))
      end,
      up = function(u: MouseEvent)
        if u.moved then
          A.set_fade(c.id, out and "out" or "in", beats(u.dx))
        end
      end,
    }
  )
end

--- An audio clip's gain dragged up or down: four dB a line, a fifth of
--- one with Shift.
local function press_gain(e: MouseEvent, h: Hit, c: types.Clip)
  local function gain(d: MouseEvent): number
    return util.clamp((c.gain or 0) - d.dy * (mouse.has(d, "S") and 0.8 or 4), -60, 24)
  end
  hold(
    e,
    {
      arrange = function(v: Arrange)
        local d = held().d
        if d then
          redrawn(v, h.row, c, function(props: roles.ClipProps) props.gain, props.gain_line = gain(d), true end)
        end
      end,
      drag = function(d: MouseEvent)
        held().d = d
        mouse.hint(string.format("clip gain: %s dB", util.round(gain(d), 0.1)))
      end,
      up = function(u: MouseEvent)
        if u.moved then
          A.set_clip_gain(c.id, gain(u))
        end
      end,
    }
  )
end

--- A warp marker dragged: it moves where it is let go (Shift off the
--- grid); a click without a drag does what `click` does.
local function press_warp(self: Arrange, e: MouseEvent, h: Hit, c: types.Clip, free: boolean, click: function())
  local m = c.warp[h.warp]
  hold(
    e,
    {
      arrange = function(v: Arrange, buf: Buf)
        local dx = held().dx
        if dx then
          timeline(v, buf):fill(
            v:current_axis():x_of(m.beat + cells(v, dx)), h.row.y, 1, h.row.h, paw.draw.g.tick, "MouseGhost"
          )
        end
      end,
      drag = function(d: MouseEvent) held().dx = d.dx end,
      up = function(u: MouseEvent)
        if not u.moved then
          return click()
        end
        A.warp_move(c.id, h.warp, m.beat + cells(self, u.dx), free)
      end,
    }
  )
end

--- Where the clips a drag moves would go, `drows` parts down and as
--- `drag_clips` moves them for `dbeat` beats of the pointer: ghosts of
--- them on their rows.
local function ghosts_moved(v: Arrange, c: types.Clip, dbeat: number, free: boolean, drows: integer)
  local rows: {integer: integer} = {}
  for i, part in ipairs(paw.groups.rows()) do
    rows[part] = i
  end
  local first = c.start
  for _, id in ipairs(grabbed(c.id)) do
    first = math.min(first, api.clip_get(id).start)
  end
  local by = motion.pointer_by(first, dbeat, free)
  for _, id in ipairs(grabbed(c.id)) do
    local other = api.clip_get(id)
    local row = rows[other.part] and row_of(v, rows[other.part] + drows)
    if row then
      ghost(v, row, math.max(0, other.start + by), other.length, other.name)
    end
  end
end

--- Where a trim of edge `edge` of `c` by `dbeat` would put it: a ghost.
local function ghost_trimmed(v: Arrange, row: Row, c: types.Clip, edge: string, dbeat: number, free: boolean)
  local at = edge == "start" and c.start or c.start + c.length
  local to = motion.pointer_edge(at + dbeat, free)
  local a, b = c.start, c.start + c.length
  if edge == "start" then
    a = math.min(to, b - timegrid.step())
  else
    b = math.max(to, a + timegrid.step())
  end
  ghost(v, row, a, b - a, c.name)
end

--- A press on a clip: a click chooses it (Ctrl and Shift as the window),
--- a drag moves it and the chosen with it (Ctrl copies, Shift off the
--- grid), a drag of its first or last cell trims that edge (Alt slips what
--- plays inside, Alt and Shift on the end stretches it), a drag of a warp
--- marker moves it, a double click opens it (on an audio clip's top row in
--- a window, puts a warp marker there).
local function press_clip(self: Arrange, e: MouseEvent, h: Hit)
  local c = h.clip
  if e.double then
    if h.fine and c.kind == "audio" and h.y - h.row.y < 1 then
      return A.warp_add(c.id, h.beat)
    end
    return A.open_clip(c.id)
  end
  if h.part == "fade_in" or h.part == "fade_out" then
    return press_fade(self, e, h, c)
  end
  if h.part == "gain" then
    return press_gain(e, h, c)
  end
  local mode = mouse.mode(e)
  -- A plain press chooses at once, unless the clip is among the chosen:
  -- then a drag moves them all, and a click without one chooses it alone.
  local deferred = mode ~= "only" or among_chosen(c.id)
  if not deferred then
    A.select_clip(c.id, grid_at(self, h.tx), "only")
  end
  -- Shift, or the option `snap` off: exact (paw/motion.tl, rule 11).
  local free = mouse.has(e, "S")
  local function click()
    if deferred then
      A.select_clip(c.id, grid_at(self, h.tx), mode)
    end
  end
  if h.part == "warp" then
    return press_warp(self, e, h, c, free, click)
  end
  local edge = (h.part == "start" or h.part == "end") and h.part or nil
  local copy, slip = mouse.has(e, "C"), mouse.has(e, "A")
  hold(
    e,
    {
      -- The clip moved: a window lets it go onto another view, which may take it (`on_drop`).
      clip = not edge and c.id or nil,
      arrange = function(v: Arrange)
        local d = held().d
        if not (d and d.moved) then
          return
        end
        local dbeat = cells(v, d.dx)
        if edge then
          return ghost_trimmed(v, h.row, c, edge, dbeat, free)
        end
        ghosts_moved(v, c, dbeat, free, row_index(v, d.y) - h.row.index)
      end,
      drag = function(d: MouseEvent)
        held().d = d
        local dbeat = cells(self, d.dx)
        local at = edge and (edge == "start" and c.start or c.start + c.length) or c.start
        local does = edge and "  trims the " .. edge or copy and "  copies" or "  moves"
        mouse.hint(paw.time.format(math.max(0, at + dbeat)) .. does)
      end,
      up = function(u: MouseEvent)
        if not u.moved then
          return click()
        end
        if edge then
          A.trim_clips(c.id, edge, cells(self, u.dx), free, slip)
        else
          A.drag_clips(c.id, cells(self, u.dx), row_index(self, u.y) - h.row.index, copy, free)
        end
      end,
    }
  )
end

-- The empty timeline ------------------------------------------------------------------

--- A press where there is no clip: a click puts the cursor there and lets go
--- of the chosen clips, a drag selects that stretch of time on the parts
--- it crosses, a double click makes a clip of a bar.
local function press_empty(self: Arrange, e: MouseEvent, h: Hit)
  local part = h.row.id
  if e.double then
    A.add_clip(part, h.beat)
    return
  end
  A.select(part, grid_at(self, h.tx))
  local row0, x0 = h.row.index, h.fine and h.tx or math.floor(h.tx)
  hold(
    e,
    {
      drag = function(d: MouseEvent)
        if not d.moved then
          return
        end
        local from, to = stretch(self, x0, d.x - self.geometry.hw, d.fine)
        A.select_range(row0, from, row_index(self, d.y), to)
      end,
    }
  )
end

--- A drag with the right button: a box that chooses the clips it touches
--- (Shift adds, Ctrl turns over). Without moving it is a right click: the
--- menu of what is under it.
local function press_right(self: Arrange, e: MouseEvent, h: Hit)
  local row0, x0, y0 = h.row and h.row.index, h.fine and h.tx or math.floor(h.tx), e.y
  local where = screen_at(e)
  hold(
    e,
    {
      arrange = function(v: Arrange, buf: Buf)
        local d = held().d
        if d and d.moved and row0 then
          local hw = v.geometry.hw
          box(buf, math.max(hw, math.floor(x0 + hw)), math.floor(y0), math.max(hw, math.floor(d.x)), math.floor(d.y))
        end
      end,
      drag = function(d: MouseEvent) held().d = d end,
      up = function(u: MouseEvent)
        if u.moved and row0 then
          local from, to = stretch(self, x0, u.x - self.geometry.hw, u.fine)
          local mode = mouse.has(u, "S") and "add" or mouse.has(u, "C") and "toggle" or nil
          A.select_clips_box(row0, from, row_index(self, u.y), to, mode)
          return
        end
        menu_at(self, h, where)
      end,
    }
  )
end

-- Headers ------------------------------------------------------------------------------

--- Whether a press or the pointer at line `y` is on the bottom edge of a
--- header's `row`: a window's pointer within a third of a line of it. A
--- terminal's cell is too big for an edge: Alt and a press on the header
--- stands for it.
local function on_edge(row: Row, y: number, fine: boolean, e?: MouseEvent): boolean
  if fine then
    return y >= row.y + row.h - 0.3
  end
  return e ~= nil and mouse.has(e, "A")
end

--- The bottom edge of a header dragged: the part taller or shorter, in
--- whole lines; a double click gives it the height of the others.
local function press_height(self: Arrange, e: MouseEvent, row: Row)
  local id, th = row.id, self.geometry.th
  if e.double then
    A.set_part_height(id, 1)
    return
  end
  local function lines(d: MouseEvent): integer
    return math.floor(util.clamp(math.floor(row.h + d.dy + 0.5), 1, 24))
  end
  hold(
    e,
    {
      arrange = function(_: Arrange, buf: Buf)
        local d = held().d
        if d then
          buf:fill(0, row.y + lines(d) - 1, buf.width, 1, nil, "MouseGhost")
        end
      end,
      drag = function(d: MouseEvent) held().d = d; mouse.hint(string.format("%d lines", lines(d)), "resize_v") end,
      up = function(u: MouseEvent)
        if u.moved then
          A.set_part_height(id, lines(u) / th)
        end
      end,
    }
  )
end

--- A value of a part dragged sideways from where it was (`get()`): `per`
--- a column, `fine` a column with Shift; the part holds `target`
--- (paw.frontend.act.hold) until the button is let go.
local function drag_value(
  e: MouseEvent,
  part: integer,
  target: string,
  get: function(): number,
  set: function(v: number),
  per: number,
  fine: number
)
  local start = get()
  A.hold(part, target, 0, "", true)
  local function release()
    A.hold(part, target, 0, "", false)
  end
  hold(
    e,
    {
      drag = function(d: MouseEvent) local step = mouse.has(d, "S") and fine or per; set(start + d.dx * step) end,
      up = release,
      cancel = release,
    }
  )
end

--- The row of the arrange view where the part `id` is drawn, if it is.
local function part_row(self: Arrange, id: integer): Row
  for _, row in ipairs(self.geometry.layout.rows) do
    if row.kind == "part" and row.id == id then
      return row
    end
  end
end

--- A press on a chip of a head: it switches its flag, and a press on M, S
--- or R swept across other rows sets them all alike.
local function press_chip(s: contracts.HeadSubject, e: MouseEvent, flag: string)
  local id = s.part
  if flag == "monitor" then
    A.toggle(id, flag)
    return
  end
  local on = not (api.part_get(id) as {string: boolean})[flag]
  if paw.groups.is_folder(id) then
    on = paw.groups.share(id, flag as GroupsModule.Switch) ~= "all"
  end
  A.set_flag(id, flag, on)
  local row = part_row(view, id)
  if row then
    hold(e, {drag = function(d: MouseEvent) A.sweep_flag(row.index, row_index(view, d.y), flag, on) end})
  end
end

--- A press on the meter of a head: a drag moves the volume along it, and
--- a double click puts it back at 0 dB.
local function press_volume(s: contracts.HeadSubject, e: MouseEvent)
  local id = s.part
  if e.double then
    A.set_volume(id, 0)
    return
  end
  A.select(id)
  drag_value(
    e,
    id,
    "volume",
    function(): number return api.part_get(id).volume end,
    function(v: number) A.set_volume(id, v) end,
    1,
    0.1
  )
end

--- A press on the pan of a head: dragged sideways, a double click puts it
--- back.
local function press_pan(s: contracts.HeadSubject, e: MouseEvent)
  local id = s.part
  if e.double then
    A.set_pan(id, 0)
    return
  end
  A.select(id)
  drag_value(
    e,
    id,
    "pan",
    function(): number return api.part_get(id).pan or 0 end,
    function(v: number) A.set_pan(id, v) end,
    0.05,
    0.01
  )
end

-- What the pieces of the heads of the core start (paw/heads/pieces.tl).
heads.gestures.flag = press_chip
heads.gestures.volume = press_volume
heads.gestures.pan = press_pan
heads.gestures.peak = function(s: contracts.HeadSubject) paw.draw.clear_peak(s.part) end
heads.gestures.input = function(s: contracts.HeadSubject, e: MouseEvent)
  paw.ui.menu(require("paw.window_menus").input(s.part), screen_at(e, 1))
end
heads.gestures.fold = function(s: contracts.HeadSubject) A.fold(s.part) end

--- The hit of a head under the view's cell `x`, `y`, if any.
local function head_hit(self: Arrange, x: integer, y: integer): heads.Hit
  for _, found in ipairs(self.head_hits or {}) do
    if x >= found.x and x < found.x + found.w and y >= found.y and y < found.y + found.h then
      return found
    end
  end
end

--- A press on a header elsewhere: it selects the part, renames it on a
--- double click, and drags it to another place.
local function press_part(self: Arrange, e: MouseEvent, row: Row)
  local id = row.id
  if e.double then
    A.part_command(id, "part.rename")
    return
  end
  A.select(id)
  hold(
    e,
    {
      arrange = function(v: Arrange, buf: Buf)
        local d = held().d
        if not (d and math.abs(d.dy) >= 0.5) then
          return
        end
        local target = row_of(v, row_index(v, d.y))
        if target then
          buf:fill(0, target.y, v.geometry.hw - 1, 1, nil, "MouseGhost")
        end
      end,
      drag = function(d: MouseEvent) held().d = d end,
      up = function(u: MouseEvent)
        local to = row_index(self, u.y)
        if u.moved and to ~= row.index then
          A.move_part(id, to)
        end
      end,
    }
  )
end

--- A press on a part's header: the part column at its left, its bottom
--- edge, what its head asked for (paw/heads.tl), or the rest of it.
local function press_header(self: Arrange, e: MouseEvent, h: Hit)
  local row, id = h.row, h.row.id
  local column = self.geometry.layout.column
  local cx, cy = math.floor(e.x), math.floor(e.y)
  if cx < column.width and row.kind == "part" then
    A.select(id)
    paw.partcolumn.click(column, cx, id, {row = row.index, line = cy - row.y, kind = row.kind})
    return
  end
  if on_edge(row, e.y, h.fine, e) then
    return press_height(self, e, row)
  end
  local found = head_hit(self, cx, cy)
  if found then
    local action = found.action
    if action is string then
      paw.cmd(action)
    else
      action(found.subject, e)
    end
    return
  end
  press_part(self, e, row)
end

-- Lanes under the ruler and under the parts -----------------------------------------------

--- A height in a row of `h` lines from line `top`, as a fraction (0 at the
--- bottom), for line `y`: a terminal's at the middle of the line, a
--- window's where it is, and past the row its ends.
local function fraction(y: number, top: number, h: number, fine: boolean): number
  return util.clamp(1 - (y - top + (fine and 0 or 0.5)) / h, 0, 1)
end

--- A point of a lane as the pencil sees it: `{ beat, fraction }`.
local type LanePoint = FrontendModule.Point

--- What the pencil edits over a lane: `points()`, and `add(beat,
--- fraction)`, `draw(points)`, `move(index, beat, fraction)`,
--- `remove(index)`, `ramp(index)` (when the lane has ramps), and
--- `say(beat, fraction)`, what a point there is.
local record LaneEdit
  points: function(): {LanePoint}
  add: function(beat: number, f: number)
  draw: function(stroke: {LanePoint})
  move: function(i: integer, beat: number, f: number)
  remove: function(i: integer)
  ramp: function(i: integer)
  say: function(beat: number, f: number): string
end

--- The point of a lane under a press, if any.
local function point_under(
  self: Arrange, e: MouseEvent, h: Hit, top: number, rows: number, points: {LanePoint}
): integer
  local index: integer
  for i, p in ipairs(points) do
    local near: boolean
    if h.fine then
      local x, y = self:current_axis():exact(p[1]), top + (1 - p[2]) * rows
      near = math.abs(x - h.tx) <= 0.7 and math.abs(y - e.y) <= 0.6
    else
      local line = p[2] >= 0.5 and top or top + rows - 1
      near = self:current_axis():x_of(p[1]) == h.tx and (not index or line == e.y)
    end
    if near then
      index = i
    end
  end
  return index
end

--- The pencil over a lane: a click puts a point, a drag draws, a press on a
--- point drags it (its height by an eighth a line, Shift finer) and a right
--- click takes it away. `o` names what the lane is.
local function press_lane(self: Arrange, e: MouseEvent, h: Hit, top: number, rows: number, o: LaneEdit)
  local tx, fine = h.tx, h.fine
  local points = o.points()
  local index = point_under(self, e, h, top, rows, points)
  if e.button == "right" then
    if index then
      return o.remove(index)
    end
    return menu_on_release(self, e, h)
  end
  if index then
    if e.double and o.ramp then
      return o.ramp(index)
    end
    local p = points[index]
    local function height(d: MouseEvent): number
      return util.clamp(p[2] - d.dy * (fine and 1 / rows or (mouse.has(d, "S") and 1 / 32 or 1 / 8)), 0, 1)
    end
    return hold(
      e,
      {
        drag = function(d: MouseEvent) mouse.hint(o.say(p[1] + cells(self, d.dx), height(d))) end,
        up = function(u: MouseEvent)
          if not u.moved then
            return
          end
          o.move(index, p[1] + cells(self, u.dx), height(u))
        end,
      }
    )
  end
  local stroke: {LanePoint} = {
    {fine and self:current_axis():beat_of(tx) or grid_at(self, tx), fraction(e.y, top, rows, fine)}
  }
  hold(
    e,
    {
      drag = function(d: MouseEvent)
        stroke[#stroke + 1] = {self:current_axis():beat_of(d.x - self.geometry.hw), fraction(d.y, top, rows, d.fine)}
        mouse.hint(o.say(stroke[#stroke][1], stroke[#stroke][2]))
      end,
      up = function(u: MouseEvent)
        if u.moved then
          return o.draw(stroke)
        end
        o.add(stroke[1][1], stroke[1][2])
      end,
    }
  )
end

--- An automation lane shown as a row, as the pencil edits it.
local function automation(row: Row): LaneEdit
  local lane = row.lane.id
  return {
    points = function(): {LanePoint}
      local lo, hi = paw.frontend.lane_span(api.lane_get(lane))
      local out: {LanePoint} = {}
      for i, p in ipairs(api.lane_points(lane)) do
        out[i] = {p[1], hi ~= lo and util.clamp((p[2] - lo) / (hi - lo), 0, 1) or 0.5}
      end
      return out
    end,
    add = function(beat: number, f: number) A.add_point(lane, beat, f) end,
    draw = function(stroke: {LanePoint}) A.draw_lane(lane, stroke) end,
    move = function(i: integer, beat: number, f: number) A.move_point(lane, i, beat, f) end,
    remove = function(i: integer) A.remove_point(lane, i) end,
    say = function(beat: number, f: number): string
      local l = api.lane_get(lane)
      local lo, hi = paw.frontend.lane_span(l)
      return paw.time.format(math.max(0, beat)) .. "  " .. paw.lanes.format(l, lo + f * (hi - lo))
    end,
  }
end

-- The lane's points are of the window's time, as it draws them: inside a
-- subproject, its own tempo or the song's from its start.
local function tempo_beat(i: integer): number
  return paw.tempolane.points()[i].beat
end
local tempo: LaneEdit = {
  points = function(): {LanePoint}
    local out: {LanePoint} = {}
    for i, p in ipairs(paw.tempolane.points()) do
      out[i] = {p.beat, paw.tempolane.fraction(p.bpm)}
    end
    return out
  end,
  add = function(beat: number, f: number) A.tempo_point_add(beat, f) end,
  draw = function(stroke: {LanePoint}) A.tempo_draw(stroke) end,
  move = function(i: integer, beat: number, f: number) A.tempo_point_move(tempo_beat(i), beat, f) end,
  remove = function(i: integer) A.tempo_point_remove(tempo_beat(i)) end,
  ramp = function(i: integer) A.tempo_point_ramp(tempo_beat(i)) end,
  say = function(beat: number, f: number): string
    return paw.time.format(math.max(0, beat)) .. "  " .. paw.tempolane.bpm(f) .. " bpm"
  end,
}

-- The ruler, its marks and regions ------------------------------------------------------

--- A press on a tempo or signature flag: drag it, double click to type a
--- value, right click for its menu.
local function press_flag(self: Arrange, e: MouseEvent, mark: TempoModule.Mark)
  if e.button == "right" then
    local where = screen_at(e)
    return hold(e, {up = function() paw.ui.menu(menus.tempo_mark(mark.kind, mark.beat), where) end})
  end
  if e.double then
    return A.tempo_mark("edit", mark.kind, mark.beat)
  end
  hold(
    e,
    {
      drag = function(d: MouseEvent) mouse.hint(paw.time.format(math.max(0, mark.beat + cells(self, d.dx)))) end,
      up = function(u: MouseEvent)
        if u.moved then
          A.tempo_mark("move", mark.kind, mark.beat, mark.beat + cells(self, u.dx))
        end
      end,
    }
  )
end

--- An edge of the loop or the punch range on the ruler: the column of the
--- mark in the cell before it, and what a drag of it sets.
local record Edge
  x: integer
  set: function(beat: number)
end

--- The edges of the loop and of the punch range that the ruler shows.
local function ruler_edges(self: Arrange, free: boolean): {Edge}
  local t = api.transport_get()
  local edges: {Edge} = {}
  -- Where the ruler draws them: in the window's time, on its axis.
  local ax, here = self:current_axis(), paw.time.local_beat
  local function x(beat: number): integer
    return ax:x_of(here(beat)) - 1
  end
  if t.loop_enabled and t.loop_end > t.loop_start then
    edges[#edges + 1] = {x = x(t.loop_start), set = function(b: number) A.set_loop_edge("start", b) end}
    edges[#edges + 1] = {x = x(t.loop_end), set = function(b: number) A.set_loop_edge("end", b) end}
  end
  if t.punch_enabled and t.punch_end > t.punch_start then
    edges[#edges + 1] = {x = x(t.punch_start), set = function(b: number) A.set_punch_edge("start", b, free) end}
    edges[#edges + 1] = {x = x(t.punch_end), set = function(b: number) A.set_punch_edge("end", b, free) end}
  end
  return edges
end

--- A press on the ruler: on a tempo or signature flag, `press_flag`; on an
--- edge of the loop or the punch range, drag it; elsewhere a click puts
--- the cursor and the playhead there, a drag loops what it crosses, a
--- double click turns the loop on or off.
local function press_ruler(self: Arrange, e: MouseEvent, h: Hit)
  local tx = h.tx
  local flag = flag_at(self, h.y, tx)
  if flag then
    return press_flag(self, e, flag)
  end
  if e.button ~= "left" then
    return
  end
  for _, edge in ipairs(ruler_edges(self, mouse.has(e, "S"))) do
    if math.floor(tx) == edge.x then
      -- The mark sits in the cell before the edge, which is its right
      -- side: a terminal's cell stands for that side, a window's pointer
      -- is where it is.
      return hold(
        e,
        {
          drag = function(d: MouseEvent)
            edge.set(self:current_axis():beat_of(d.x - self.geometry.hw + (d.fine and 0 or 1)))
          end,
        }
      )
    end
  end
  local double = e.double
  local x0 = h.fine and tx or math.floor(tx)
  hold(
    e,
    {
      drag = function(d: MouseEvent)
        if not d.moved then
          return
        end
        A.set_loop(stretch(self, x0, d.x - self.geometry.hw, d.fine))
      end,
      up = function(u: MouseEvent)
        if u.moved then
          return
        end
        if double then
          paw.transport.loop_enabled = not api.transport_get().loop_enabled
        else
          A.ruler_click(grid_at(self, x0))
        end
      end,
    }
  )
end

--- A press on a mark or a region of the ruler: a click goes to one, a drag
--- moves it, a double click renames it, a right click opens its menu.
local function press_marks(self: Arrange, e: MouseEvent, h: Hit)
  local m = pinned_at(self, h.y, h.tx)
  if not m then
    if e.button == "left" then
      A.ruler_click(grid_at(self, h.tx))
    end
    return
  end
  local where = screen_at(e)
  if e.button == "right" then
    local table_of: menus.MenuTable = {id = m.id, length = m.length, kind = m.what}
    return hold(e, {up = function() paw.ui.menu(menus.place(table_of), where) end})
  end
  local mark = m.what == "mark"
  if e.double then
    paw.commands.exec((mark and "mark.name id=" or "region.rename id=") .. m.id)
    return
  end
  -- A region keeps a beat of the song, and a mark a beat of the window's
  -- timeline; the mouse moves in the window's time.
  local start = m.beat
  local function moved_to(d: MouseEvent): number
    local to = start + cells(self, d.dx)
    return motion.pointer_edge(to, mouse.has(d, "S"))
  end
  hold(
    e,
    {
      drag = function(d: MouseEvent) mouse.hint(paw.time.format(moved_to(d))) end,
      up = function(u: MouseEvent)
        if not u.moved then
          paw.commands.exec((mark and "mark.goto id=" or "region.goto id=") .. m.id)
          return
        end
        if mark then
          paw.commands.exec(string.format("mark.move id=%d beat=%s", m.id, tostring(math.max(0, moved_to(u)))))
          return
        end
        local to = math.max(0, paw.time.song_beat(moved_to(u)))
        paw.commands.exec(string.format("region.set id=%d beat=%s", m.id, tostring(to)))
      end,
    }
  )
end

-- Take lanes ---------------------------------------------------------------------------

--- A drag across a take lane, as the window's: the cells from where the
--- button went down to where it is now are marked, and on release that
--- take plays over them (`paw.frontend.act.comp`; a cell shorter than a
--- grid step is a click, which chooses the take for the piece under it).
local function press_take(self: Arrange, e: MouseEvent, h: Hit)
  local row = h.row
  if e.button == "right" then
    return menu_on_release(self, e, h)
  end
  if not h.timeline then
    -- The label makes the take play wherever the part has it.
    local last = 0.0
    for _, clip in ipairs(api.clip_list(row.id)) do
      last = math.max(last, clip.start + clip.length)
    end
    paw.takes.comp(row.id, row.take, 0, last)
    return paw.cursor.set_part(row.id)
  end
  local x = h.fine and e.x or math.floor(e.x)
  self.comp = {id = row.id, take = row.take, x0 = x, x1 = x}
  hold(
    e,
    {
      drag = function(d: MouseEvent)
        if self.comp then
          self.comp.x1 = math.max(self.geometry.hw, d.x)
        end
      end,
      up = function(u: MouseEvent)
        local comp, g = self.comp, self.geometry
        self.comp = nil
        if not comp then
          return
        end
        comp.x1 = math.max(g.hw, u.x)
        local from, to = stretch(self, comp.x0 - g.hw, comp.x1 - g.hw, u.fine)
        A.comp(comp.id, comp.take, math.min(from, to), math.max(from, to), mouse.has(u, "S"))
      end,
      cancel = function() self.comp = nil end,
    }
  )
end

-- The wheel and the pointer going over -----------------------------------------------------

local function wheel(self: Arrange, e: MouseEvent, h: Hit)
  local step, sideways = mouse.wheel(e)
  if mouse.has(e, "C") and not sideways and h.timeline then
    -- Zoom in time, keeping the beat under the pointer where it is.
    local _, least, most = api.beat_columns_limits()
    local zoom = util.clamp(paw.opt.zoom * (step < 0 and math.sqrt(2) or 1 / math.sqrt(2)), least, most)
    local at = self:current_axis():beat_of(h.tx)
    paw.opt.zoom = zoom
    self.scroll = math.max(0, at - axis.new(0, zoom):beats(h.tx))
  elseif (mouse.has(e, "C") or mouse.has(e, "A")) and not sideways then
    -- The vertical zoom (paw/vzoom.tl): Alt anywhere, Ctrl over the headers.
    return paw.vzoom.step(-step, {view = "arrange"})
  elseif sideways or mouse.has(e, "S") then
    self.scroll = math.max(0, self.scroll + step * paw.time.bar(self.scroll))
  else
    self.top = math.max(1, self.top + step)
  end
end

local hints: {string: string} = {
  ruler = "ruler: click moves the playhead · drag loops · drag the loop's edges · double click turns the loop on or off",
  flag = "tempo flag: drag to move · double click to type a value · right click to remove",
  marks = "click goes there · drag to move · double click renames · right click for more",
  tempo = "tempo lane: click adds a change · hold and draw a curve · drag a change to move it · double click makes it ramp or hold · right click one removes it",
  lane = "lane: click adds a point · hold to draw · drag a point · right click removes it",
  take = "take lane: drag across to play this take there · click a piece to choose it · right click to hide",
  empty = "click puts the cursor · drag selects time · right drag chooses clips · double click makes a clip · right click for more",
  edge = "drag the edge to trim (Alt slips, Alt+Shift stretches)",
  clip = "click chooses (Ctrl adds, Shift takes in) · drag moves (Ctrl copies) · double click opens · right click for more",
  warp = "warp marker: drag to move · right click to remove",
  fade = "fade: drag to make it longer or shorter",
  gain = "clip gain: drag up or down, with Shift finely",
  header = "click selects · drag up or down to reorder · M S R I switch · drag the volume or pan sideways · right click for more",
}

--- What the status line says of a clip's part under the pointer.
local function clip_hint(h: Hit): string
  local part = h.part
  local said: string
  if part == "warp" then
    said = hints.warp
  elseif part == "start" or part == "end" then
    said = hints.edge
  elseif part == "fade_in" or part == "fade_out" then
    said = hints.fade
  elseif part == "gain" then
    said = hints.gain .. " · " .. util.round(h.clip.gain or 0, 0.1) .. " dB"
  else
    said = hints.clip
  end
  return paw.time.format(h.beat) .. "  " .. h.clip.name .. " · " .. said
end

local function hover(self: Arrange, h: Hit)
  local text: string
  if h.area == "ruler" and h.timeline then
    text = flag_at(self, h.y, h.tx) and hints.flag or hints.ruler
  elseif h.area == "marks" and h.timeline then
    local m = pinned_at(self, h.y, h.tx)
    text = m and (m.what .. " " .. m.label .. ": " .. hints.marks) or nil
  elseif h.area == "row" and h.timeline then
    local m = mark_at(self, h.y, h.tx)
    text = m and (m.text or m.label) or nil
  elseif h.area == "band" and h.timeline then
    text = h.band and h.band.hint or nil
  elseif h.area == "tempo" and h.timeline then
    text = paw.time.format(h.beat) .. "  " .. string.format("%g bpm", paw.tempo.at(h.beat)) .. " · " .. hints.tempo
  elseif h.area == "lane" and h.timeline then
    text = paw.time.format(h.beat) .. " · " .. hints.lane
  elseif h.area == "take" then
    text = hints.take
  elseif h.area == "part" and h.timeline then
    text = h.clip and clip_hint(h) or paw.time.format(h.beat) .. " · " .. hints.empty
  elseif h.area == "part" and h.header then
    if on_edge(h.row, h.y, h.fine) then
      return mouse.hint("part height: drag the bottom edge · double click for the others' height", "resize_v")
    end
    text = api.part_get(h.row.id).name .. " · " .. hints.header
  end
  local edge = h.area == "part" and h.clip and (h.part == "start" or h.part == "end")
  mouse.hint(text, edge and "resize_h" or nil)
end

--- A press on a lane's row: its header puts the cursor on it (a right
--- click opens its menu), its timeline is the pencil's.
local function press_lane_row(self: Arrange, e: MouseEvent, h: Hit)
  paw.cursor.set_part(h.row.id, h.row.lane.id)
  if h.timeline then
    return press_lane(self, e, h, h.row.y, h.row.h, automation(h.row))
  end
  if e.button == "right" then
    return menu_on_release(self, e, h)
  end
end

--- A press on a part's row: on its header or its timeline, with the left
--- button or the right.
local function press_part_row(self: Arrange, e: MouseEvent, h: Hit)
  if e.button == "right" then
    if h.header then
      return menu_on_release(self, e, h)
    end
    return press_right(self, e, h)
  end
  if e.button ~= "left" then
    return
  end
  if h.header then
    return press_header(self, e, h)
  end
  if not h.timeline then
    return
  end
  if h.clip then
    return press_clip(self, e, h)
  end
  press_empty(self, e, h)
end

function view:on_mouse(e: MouseEvent): boolean
  if not self.geometry then
    return
  end
  local h = hit(self, e.x, e.y, e.fine)
  if e.kind == "move" then
    hover(self, h)
    return
  end
  if mouse.wheel(e) then
    wheel(self, e, h)
    return
  end
  if e.kind ~= "down" then
    return
  end
  if e.button == "middle" then
    -- The middle button held pans.
    local scroll, top = self.scroll, self.top
    hold(
      e,
      {
        drag = function(d: MouseEvent)
          self.scroll = math.max(0, scroll - cells(self, d.dx))
          self.top = math.max(1, top - math.floor(d.dy + 0.5))
        end,
      }
    )
    return
  end
  local area = h.area
  if area == "ruler" and h.timeline then
    press_ruler(self, e, h)
  elseif area == "marks" and h.timeline then
    press_marks(self, e, h)
  elseif area == "row" and h.timeline and e.button == "left" then
    -- A mark of another row runs its command; elsewhere, the cursor goes there.
    local m = mark_at(self, h.y, h.tx)
    if m and m.cmd then
      paw.commands.exec(m.cmd)
    else
      A.ruler_click(grid_at(self, h.tx))
    end
  elseif area == "band" then
    -- An entry of an extension's band does what it stands for.
    if h.band and h.band.active and e.button == "left" then
      A.band(h.band.band, h.band.index)
    end
  elseif area == "tempo" and h.timeline then
    press_lane(self, e, h, h.y0, 2, tempo)
  elseif area == "take" then
    press_take(self, e, h)
  elseif area == "lane" and (h.header or h.timeline) then
    press_lane_row(self, e, h)
  elseif area == "tempo" and e.button == "right" then
    menu_on_release(self, e, h)
  elseif area == "below" and h.header and e.button == "left" then
    -- Under the last part: the kinds of part to make one of.
    paw.ui.menu(require("paw.window_menus").add_part(), screen_at(e, 1))
  elseif area == "part" then
    press_part_row(self, e, h)
  end
end

-- The view's one hit region: every press, move and wheel over it, from
-- either frontend, comes here.
view.gestures = {
  arrange = function(self: contracts.View, e: MouseEvent): boolean self:on_mouse(e) end,
}

-- What a gesture under way draws over the view.
local render = view.render
function view:render(buf: Buf, ctx: contracts.RenderContext)
  render(self, buf, ctx)
  local g = held()
  if g and g.arrange and self.geometry then
    g.arrange(self, buf)
  end
end
