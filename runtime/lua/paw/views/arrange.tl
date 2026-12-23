-- The arrange view: part headers on the left, clips on a timeline on the right.
--
-- The view places everything (`view:layout`), maps beats to columns through
-- the window's time axis with its time folds (`view.axis`, paw/axis.tl) and draws
-- each part of a frame in its own function: the ruler, the rows of lanes
-- and takes, the parts, the selection, the time folds, the master, the
-- layers of extensions and the playhead. What one part's header and
-- clips show is in paw/views/arrange_part.tl, the roles it marks in
-- paw/roles/arrange.tl, and the pointer in paw/views/arrange_mouse.tl.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local songmaster = require("paw.songmaster")
local kernel = require("paw.events.kernel")
local left_out = require("paw.left_out")
local derived = require("paw.derived")
local axis = require("paw.axis")
local cursor_focus = require("paw.cursor_focus")
local part_draw = require("paw.views.arrange_part")
local clip_looks = require("paw.views.clip_looks")
local take_lanes = require("paw.views.arrange_takes")
local heads = require("paw.heads")
local lane_derive = require("paw.lane_derive")
local head_pieces = require("paw.heads.pieces")
require("paw.heads.default")
local timegrid = require("paw.timegrid")
local motion = require("paw.motion")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local selections = require("paw.selection")
local type util_t = require("paw.util")
local type roles = require("paw.roles.arrange")
local type DrawModule = require("paw.draw")
local type FoldsModule = require("paw.folds")
local type RolesModule = require("paw.roles")
local type FrontendModule = require("paw.frontend")
local type PartcolumnModule = require("paw.partcolumn")
local type AutosaveModule = require("paw.autosave")
local type NestModule = require("paw.nest")
local type RulerModule = require("paw.ruler")
local type Buf = contracts.Buf
local type Hue = DrawModule.Hue
local type Data = util_t.Data
local type TimeSpan = FoldsModule.TimeSpan
local type Axis = axis.Axis
local type BeatLine = roles.BeatLine

local ruler_marks = require("paw.extmarks")
local mark_keys = require("paw.marks.keys")
local draw = paw.draw
local util = paw.util

-- One field of a part: a whole part's table for each part on each
-- frame costs more than the field.
local part_number = api.part_get as function(id: integer, key: string): number
local part_name = api.part_get as function(id: integer, key: string): string

--- A row of the timeline: a part's (`kind` "part"), one of its take
--- lanes ("take", `take` its number), one of its automation lanes shown
--- as a row ("lane", `lane`), the line that closes the parts of a
--- subproject shown under its return row ("end", `id` the return row), or
--- the master's ("master"). `index` is the part's place among the parts
--- drawn (for "end", the last part it closes); `y` and `h` its lines.
local record Row
  kind: string
  id: integer
  index: integer
  y: integer
  h: integer
  take: integer
  lane: types.Lane
  source: types.ClipLane
end

--- Where everything goes on the view (`view:layout`): the headers'
--- columns with the rule (`hw`), the timeline's (`tw`), the part
--- column, rows a part (`th`), the ruler's lines (`ruler_rows`: the
--- lines of its rows, each in its place (`places`, paw/ruler.tl), then
--- the bands' from `band_y`), the time the ruler was placed in (`time`),
--- the rows of the timeline from the first part shown, the parts, the
--- line after the last row (`used`), the master's row, and the words of
--- the last line (`notice`) while a part is left out.
local record Layout
  hw: integer
  tw: integer
  column: PartcolumnModule.Layout
  th: integer
  ruler_rows: integer
  places: {RulerModule.Place}
  time: contracts.RulerContext
  rows: {Row}
  --- The parts are placed one after the other, each `th` lines high,
  --- from the part `top` on.
  simple: boolean
  parts: {integer}
  used: integer
  master: Row
  bands: FrontendModule.Bands
  band_y: integer
  notice: string
end

--- What the last draw gave the pointer and the keys: its layout, and
--- where the ruler placed each of its marks (paw/ruler.tl).
local record Geometry is contracts.ArrangeGeometry
  layout: Layout
  ruler: RulerModule.Composition
end

--- A take lane dragged across with the pointer (paw/views/arrange_takes.tl).
local type Comp = take_lanes.Dragged

--- The take being made on the armed parts: from `start` to the
--- playhead `at`, no further than `to` when it is punched in.
local record Recording
  start: number
  at: number
  to: number
end

--- A bar or beat line of the timeline (`paw.draw.grid_lines`).
local type GridLine = DrawModule.GridLine

--- The stretch `{ from, to }` of columns that a thing takes.
local type Span = take_lanes.Span

local type Layer = function(view: contracts.ArrangeView, layer: contracts.ArrangeLayer)

--- The arrange view. Each window of it scrolls on its own: the fields
--- of `window_state` are the window's (paw/ui.tl), and the kernel keeps
--- its scroll (`scroll` and `top`, `window_scroll`). The edit cursor
--- (paw/cursor.tl) is one for all of them.
local record Arrange is contracts.ArrangeView
  type Row = Row
  type Layout = Layout
  type Geometry = Geometry
  type Comp = Comp
  --- The first part shown.
  top: integer
  --- What a press on the heads does, where the heads asked for it
  --- (paw/heads.tl), in the view's columns and lines: last drawn.
  head_hits: {heads.Hit}
  --- What the window drew last, and its time axis with its time folds:
  --- where every row, the ruler and the pointer place each beat.
  geometry: Geometry
  axis: Axis
  --- The folds as plain data, for the rows that the terminal keeps.
  fold_ground: {{number}}
  --- The timeline's plane, last drawn: what a gesture marks on.
  plane: RolesModule.Plane
  --- The take lane being dragged across.
  comp: Comp
  --- The take being made, and where it began.
  rec: Recording
  rec_start: number
  --- Whether the painter of the kernel draws the rows of a window that it
  --- can draw (`paw.api.arrange_paint`). Only the parity tests turn it
  --- off, to compare the cells with those that the view draws, and a
  --- fallback by hand. It goes when the view no longer draws rows.
  kernel_paints: boolean
  --- Why the painter of the kernel did not draw the rows of the window
  --- last drawn, nil when it drew them.
  kernel_declined: string
  --- The window drawn last has the keys: its cursor is filled. The cursor
  --- of a window without the keys is hollow.
  focused: boolean
  --- The frame of the window drawn last, when a move of the cursor alone
  --- can draw on it (`view:moved`).
  moves: Frame
  --- Whether the kernel drew the playhead of the window last drawn, and
  --- follows it (`kernel_moving`).
  kernel_follows: boolean
  --- What the window saw last, to scroll only when it changes: the
  --- cursor's row and lane, the parts that fit, the cursor's beat and
  --- the serial of the last jump.
  seen_index: integer
  seen_fit: integer
  seen_lane: integer
  seen_take: integer
  seen_beat: number
  seen_jump: integer
  meter: function(buf: Buf, x: integer, y: integer, width: integer, peak: number, hold?: number)
  header_width: function(w: integer): integer
  part_height: function(count: integer, room: integer): integer
  row_height: function(id: integer, th: number, map?: types.RowMap): integer
  level_glyph: function(level: number): string
  clip_props: function(
    clip: types.Clip,
    colour: string,
    hue: Hue,
    kind: string,
    ax: Axis,
    at: number,
    member?: string,
    from?: number,
    to?: number
  ): roles.ClipProps
  layout: function(self: Arrange, w: integer, h: integer, ctx?: contracts.RenderContext): Layout
  rows_with_lanes: function(
    self: Arrange, parts: {integer}, th: integer, ruler_rows: integer, room: integer, cursor_index: integer
  ): {Row}, integer
  draw_lane_row: function(self: Arrange, headers: Buf, timeline: Buf, row: Row, lines: {GridLine}, cursor_lane: integer)
  draw_source_row: function(
    self: Arrange,
    headers: Buf,
    timeline: Buf,
    row: Row,
    lines: {GridLine},
    cursor_part: integer,
    cursor_source: integer
  ): {Span}
  draw_column: function(
    self: Arrange, column: Buf, L: Layout, cursor_part: integer, cursor_lane: integer, cursor_take: integer
  )
  draw_tempo_row: function(self: Arrange, headers: Buf, timeline: Buf, y: integer, lines: {GridLine})
  current_axis: function(self: Arrange): Axis
end

-- The view is the module.
local view = Arrange
view.scroll, view.top, view.head_hits = 0, 1, {}
view.kernel_paints = true
-- What extensions draw on the timeline, by name, in name order, once the
-- ruler and the parts are drawn and before the playhead:
--   paw.ui.views:get("arrange").layers.marks = function(view, layer) ... end
-- See `contracts.ArrangeLayer` for what `layer` holds.
view.layers = {}
-- Parts need rows: two fifths of a column's height, and a third of the
-- room where three or more windows share it (paw/ui.tl).
view.share = {column = 2 / 5, least = 1 / 3}
view.window_state = {
  "scroll",
  "top",
  "head_hits",
  "seen_index",
  "seen_fit",
  "seen_lane",
  "seen_take",
  "seen_beat",
  "seen_jump",
  "geometry",
  "comp",
  "axis",
  "fold_ground",
  "kernel_declined",
}
view.window_fresh = {"geometry", "head_hits"}
view.window_scroll = {scroll = "left", top = "top"}

-- An empty list, to walk where there is none.
local NONE: {Span} = {}

-- Another project is shown from its start, as the cursor is (paw/cursor.tl).
paw.on(kernel.project_loaded, function() view.scroll, view.top, view.seen_beat = 0, 1, nil end)

view.meter = draw.meter
view.level_glyph = head_pieces.level_glyph
view.clip_props = part_draw.clip_props

-- The headers' width with "auto" on the narrowest screens.
local NARROW_HEADER = 12

--- Columns for the part headers on a screen `w` wide, the rule on their
--- right included: `paw.opt.header_width`, or by the width with "auto".
function view.header_width(w: integer): integer
  local want = math.tointeger(tonumber(paw.opt.header_width))
  if not want then
    want = w >= 120 and 26 or w >= 100 and 22 or w >= 80 and 18 or NARROW_HEADER
  end
  return math.max(4, math.min(want, w - 4))
end

--- Rows a part takes when `count` parts share `room` rows: the
--- window's vertical zoom (paw/vzoom.tl), else `paw.opt.part_height`,
--- or with "auto" the most that let every part fit, from 1 to 3. A song
--- with more parts than fit at 1 row scrolls.
function view.part_height(count: integer, room: integer): integer
  local want = paw.vzoom.part_rows() or tonumber(paw.opt.part_height)
  if want then
    return math.max(1, math.floor(want))
  end
  if count < 1 then
    return 3
  end
  return math.floor(util.clamp(math.floor(room / count), 1, 3))
end

--- Whether the user set the height of the parts: the window's vertical
--- zoom, or `paw.opt.part_height`.
local function user_height(): boolean
  return (paw.vzoom.part_rows() or tonumber(paw.opt.part_height)) ~= nil
end

--- The lines a part's row takes, `th` the parts' height. The height that
--- the user set comes first: its own rows in the window's vertical zoom
--- (paw/vzoom.tl), its own share of `th` (`height`, which a drag of its
--- header's bottom edge sets), or the height of all parts. Else one line
--- on a crowded screen (`th` 1), else the larger of `th` and the rows
--- that its head wishes for (paw/heads.tl), at most 6. `map` is the row
--- map of the window, which a layout reads once.
function view.row_height(id: integer, th: number, map?: types.RowMap): integer
  local own = paw.vzoom.rows_of(id)
  if own then
    return own
  end
  local share = part_number(id, "height") or 1
  if share ~= 1 or th <= 1 or user_height() then
    return math.max(1, math.floor(th * share + 0.5))
  end
  local wish = heads.wish(id, map)
  return math.floor(math.max(th, math.min(6, wish or 0)))
end

--- The parts of `parts` that end the parts of a subproject shown
--- under its return row (paw/nest.tl), each with that return row: a
--- closing line goes under each.
local function closing_lines(parts: {integer}, map: types.RowMap): {integer: integer}
  local out: {integer: integer} = {}
  for i, id in ipairs(parts) do
    local under = paw.nest.shown_under(id, map)
    local next_id = parts[i + 1]
    if under and not (next_id and paw.nest.shown_under(next_id, map) == under) then
      out[id] = under
    end
  end
  return out
end

--- The lines of a clip lane row: one fewer than a take lane or an
--- automation lane, one at least. A clip lane row shows the clips of its
--- lane, which the row of its part shows too.
local function clip_lane_rows(): integer
  return math.max(1, paw.vzoom.lane_rows() - 1)
end

--- The rows from `self.top` when some parts show their take lanes or their
--- automation lanes, or the parts of a subproject under its return row:
--- each part, then a row `{ kind = "take", id, take, index, y, h }` for
--- each of its take lanes, then a row `{ kind = "lane", id, lane, index,
--- y, h }` for each of its automation lanes (`h` 2 for each lane, or as
--- the window's vertical zoom says), then the closing line `{ kind =
--- "end", id, index, y, h = 1 }` under the last part of a subproject.
--- Scrolls so that the cursor's row is in view. Returns the rows and the
--- line after the last.
function view:rows_with_lanes(
  parts: {integer}, th: integer, ruler_rows: integer, room: integer, cursor_index: integer
): {Row}, integer
  local bottom = ruler_rows + room
  local lane_rows = paw.vzoom.lane_rows()
  local source_rows = clip_lane_rows()
  local map = paw.groups.row_map()
  local closing = closing_lines(parts, map)
  -- The rows from part `top` down, the line after them, and whether
  -- every row of the parts placed fits.
  local function place(top: integer): {Row}, integer, boolean
    local out: {Row} = {}
    local y = ruler_rows
    for index = top, #parts do
      local id = parts[index]
      local h = view.row_height(id, th, map)
      if #out > 0 and y + h > bottom then
        break
      end
      out[#out + 1] = {kind = "part", id = id, index = index, y = y, h = h}
      y = y + h
      for _, l in ipairs(paw.lanes.sources(id)) do
        if y + source_rows > bottom then
          return out, y, false
        end
        out[#out + 1] = {kind = "source", id = id, source = l, index = index, y = y, h = source_rows}
        y = y + source_rows
      end
      for k = 1, paw.takes.lane_count(id) do
        if y + lane_rows > bottom then
          return out, y, false
        end
        out[#out + 1] = {kind = "take", id = id, take = k, index = index, y = y, h = lane_rows}
        y = y + lane_rows
      end
      for _, l in ipairs(paw.lanes.shown(id)) do
        if y + lane_rows > bottom then
          return out, y, false
        end
        out[#out + 1] = {kind = "lane", id = id, lane = l, index = index, y = y, h = lane_rows}
        y = y + lane_rows
      end
      if closing[id] then
        if y + 1 > bottom then
          return out, y, false
        end
        out[#out + 1] = {kind = "end", id = closing[id], index = index, y = y, h = 1}
        y = y + 1
      end
    end
    return out, y, true
  end
  local lane, take, source = paw.cursor.lane_id(), paw.cursor.take(), paw.cursor.source()
  local function shows_cursor(rows: {Row}): boolean
    for _, row in ipairs(rows) do
      local here = (row.kind == "part" and not lane and not take and not source)
        or (row.lane and row.lane.id == lane)
        or (row.source and row.source.id == source)
        or (row.kind == "take" and row.take == take)
      if row.index == cursor_index and here then
        return true
      end
    end
    return false
  end
  if cursor_index ~= self.seen_index or (lane or source) ~= self.seen_lane or take ~= self.seen_take then
    if cursor_index < self.top then
      self.top = cursor_index
    end
    while self.top < cursor_index and not shows_cursor((place(self.top))) do
      self.top = self.top + 1
    end
  end
  self.seen_index, self.seen_lane, self.seen_take, self.seen_fit = cursor_index, lane or source, take, nil
  self.top = math.floor(util.clamp(self.top, 1, math.max(1, #parts)))
  -- No room left empty below while parts above are scrolled away.
  while self.top > 1 do
    local rows, _, whole = place(self.top - 1)
    if not whole or rows[#rows].index < #parts or not shows_cursor(rows) then
      break
    end
    self.top = self.top - 1
  end
  local rows, y = place(self.top)
  return rows, y
end

--- The rows of the master at the bottom. A window that is too short gives
--- the master what is left after the ruler and one row of parts, down to
--- none: the master goes away first, and covers no other row.
local MASTER_ROWS = 2

--- Where everything goes on a `w` by `h` view: the header width, the ruler's
--- rows, and the rows of the timeline, each `{ kind = "part", id, index, y,
--- h }` from the first part shown, then the master's. All placement is
--- here, so that rows of other kinds can be added in one place. With the
--- window of a frame (`ctx`), the kernel learns whether the master has a
--- row there (`paw.api.row_map_master`), before the cursor's row is read.
function view:layout(w: integer, h: integer, ctx?: contracts.RenderContext): Layout
  local parts = paw.groups.rows()
  local map = paw.groups.row_map()
  local header = view.header_width(w)
  -- The part column (paw/partcolumn.tl) at the left of the headers takes
  -- the columns of the parts that the options set (the numbers) from the
  -- timeline, as Neovim's number column takes them from the text. The
  -- parts that come and go with the project (signs, the tree of groups)
  -- take theirs from the headers, so that the timeline starts in the same
  -- column with and without groups or a scope. The headers give the
  -- columns that they have beyond the narrowest width (`NARROW_HEADER`),
  -- so a name stays readable in a narrow window; there the rest comes from
  -- the timeline. `count` is how far the counts of `j` and `k` go: over
  -- lane rows too, in normal mode, when lanes are open.
  local count = #parts
  if paw.lanes.any_open() and paw.keymap.mode == "n" then
    count = #paw.lanes.lines()
  end
  local column = paw.partcolumn.layout(
    {rows = parts, count = count}, math.max(0, w - header - 8), math.max(0, header - NARROW_HEADER)
  )
  local hw = header + column.width - column.from_header
  -- The heads' width class, which the heads' wishes depend on: the
  -- headers less the part column, the stripe and the rule.
  heads.begin_layout(hw - column.width - 2)
  -- The ruler: the lines of its rows (paw/ruler.tl), then a line for each
  -- band of an extension (`paw.frontend.bands`) that has entries.
  local bands = paw.frontend.band_state()
  -- The time in sight, which the rows need lines for: at the zoom and
  -- the folds of the last frame.
  local time = paw.ruler.time()
  local seen = axis.new(self.scroll, paw.opt.zoom, self.axis and self.axis.spans)
  time.left, time.right = self.scroll, seen:beat_of(math.max(1, w - hw))
  local places, band_y = paw.ruler.places(time)
  local ruler_rows = band_y + bands.rows
  -- The last line tells which parts are left out, while one is.
  local notice = h > ruler_rows + MASTER_ROWS + 1 and left_out.notice() or nil
  if notice then
    h = h - 1
  end
  local master_rows = math.min(MASTER_ROWS, math.max(0, h - ruler_rows - 1))
  if ctx and ctx.win then
    api.row_map_master(ctx.win.id, master_rows > 0, ctx.focused)
  end
  local room = math.max(1, h - ruler_rows - master_rows)
  -- Take lanes and automation lanes shown as rows (two lines each, or as
  -- the window's vertical zoom says) take their lines first.
  local lane_lines, own = 0, paw.vzoom.any_own()
  local lane_rows = paw.vzoom.lane_rows()
  for _, id in ipairs(parts) do
    lane_lines = lane_lines + clip_lane_rows() * #paw.lanes.sources(id) + lane_rows * (
      paw.takes.lane_count(id) + #paw.lanes.shown(id)
    )
    own = own or (part_number(id, "height") or 1) ~= 1
  end
  local th = view.part_height(#parts, math.max(1, room - lane_lines))
  -- Squeezed by panels below, a part takes what there is rather than vanish.
  if not user_height() and room < th then
    th = math.max(1, room)
  end
  -- A head that wishes for more rows than the parts' height gives its
  -- row a height of its own.
  if th > 1 and not user_height() then
    for _, id in ipairs(parts) do
      own = own or (heads.wish(id, map) or 0) > th
    end
  end
  local L: Layout = {
    hw = hw,
    tw = w - hw,
    column = column,
    th = th,
    ruler_rows = ruler_rows,
    places = places,
    time = time,
    parts = parts,
    master = {kind = "master", id = songmaster.id(), y = h - master_rows, h = master_rows},
    bands = bands,
    band_y = band_y,
    notice = notice,
  }
  local cursor_index = paw.cursor.row() or 1
  -- Parts of heights of their own are placed one by one, as lanes and
  -- the closing lines of subprojects shown in place are.
  if lane_lines > 0 or own or next(closing_lines(parts, map)) then
    L.rows, L.used = self:rows_with_lanes(parts, th, ruler_rows, room, cursor_index)
    return L
  end
  local fit = math.max(1, room // th)
  if cursor_index ~= self.seen_index or fit ~= self.seen_fit then
    if cursor_index < self.top then
      self.top = cursor_index
    end
    if cursor_index >= self.top + fit then
      self.top = cursor_index - fit + 1
    end
  end
  self.seen_index, self.seen_fit = cursor_index, fit
  self.top = math.floor(util.clamp(self.top, 1, math.max(1, #parts - fit + 1)))
  local rows: {Row} = {}
  local y = ruler_rows
  for index = self.top, #parts do
    if y + th > ruler_rows + room then
      break
    end
    rows[#rows + 1] = {kind = "part", id = parts[index], index = index, y = y, h = th}
    y = y + th
  end
  L.rows, L.used, L.simple = rows, y, true
  return L
end

-- The time axis -------------------------------------------------------------------

-- Time folds (paw/folds.tl). A closed region or range of bars is drawn
-- as one narrow column, so the beats of the timeline are not even: each
-- render makes the window's axis (`self.axis`, paw/axis.tl) with its folds,
-- and every place that turns a beat into a column, or a column into a
-- beat, goes through it. The timeline's plane counts in the beats of that
-- axis (`axis:view`), so a window places the clips on it as the terminal does.

--- The window's axis at its scroll and zoom now: the one its last render
--- made, or, when a key, the pointer or a frame of the kernel has scrolled
--- or zoomed since, one with the same time folds at the new scroll and
--- zoom. The pointer reads beats and columns on it.
local function axis_of(self: Arrange): Axis
  local ax = self.axis
  local zoom = paw.opt.zoom
  if not ax then
    return axis.new(self.scroll, zoom)
  end
  if ax.scroll ~= self.scroll or ax.zoom ~= zoom then
    return axis.new(self.scroll, zoom, ax.spans)
  end
  return ax
end

--- The beats that the timeline of the window shows at its zoom now.
local function span_of(self: Arrange): number
  local g = self.geometry
  return g and axis_of(self):beats(g.layout.tw)
end

--- The window's axis at its scroll and zoom now (`axis_of`).
function view:current_axis(): Axis
  return axis_of(self)
end

--- The bar and beat lines (`grid_lines`) as the `beats` role takes them:
--- the same on each row, so that the lines run down the timeline.
local function grid_marks(lines: {GridLine}): {BeatLine}
  local out: {BeatLine} = {}
  for i, line in ipairs(lines) do
    out[i] = {line.v, line.bar and true or false}
  end
  return out
end

--- Whether the rows draw the lines of the beats too, not only the bars':
--- from 4 columns a beat.
local function shows_beats(ax: Axis): boolean
  return ax:cells(1) >= 4
end

--- The style of the cursor of the window drawn now: in the color of the
--- mode where the window has the keys, else hollow.
local function cursor_style(): string
  local mode = paw.keymap.mode
  return cursor_focus.style(view.focused, mode == "x" and "CursorVisual" or mode == "i" and "InsertCursor" or "Cursor")
end

--- The style of the cursor on a fold: visual or hollow as the cursor,
--- else `Cursor` in each mode.
local function fold_cursor_style(): string
  local style = cursor_style()
  return (style == "CursorVisual" or style == "CursorHollow") and style or "Cursor"
end

--- The cursor's cells at `beat`: its first column, how many, its style
--- and the beat of its end. The block goes from the point up to the next
--- line of the grid: on the grid, its cell; off the grid, the rest of the
--- cell, in `CursorOff`. The painter draws its left edge, the point, in
--- `CursorEdge`.
local function cursor_cells(ax: Axis, beat: number): integer, integer, string, number
  local style = cursor_style()
  local t = timegrid.tick(beat)
  local _, to = motion.cell(t)
  local x0, x1 = ax:range(beat, timegrid.beat(to))
  if motion.off(t) and style == "Cursor" then
    style = "CursorOff"
  end
  return x0, x1 - x0, style, timegrid.beat(to)
end

local POINTED: {string: boolean} = {Cursor = true, CursorOff = true, InsertCursor = true}

--- Fill the block of the cursor on the row `y` of `buf`, with its point,
--- its left edge, in `CursorEdge` when the block is wider than one
--- column, as the painter of the kernel draws it.
local function fill_cursor(buf: contracts.Buf, x: integer, y: integer, w: integer, style: string)
  buf:fill(x, y, w, 1, nil, style)
  if w > 1 and POINTED[style] then
    buf:fill(x, y, 1, 1, nil, "CursorEdge")
  end
end

--- The cell of the cursor at `beat` for the painter of the kernel, with
--- its beats, so that a scroll or a zoom in the kernel places it again.
local function cursor_cell_of(ax: Axis, beat: number): types.CursorCell
  if not beat then
    return nil
  end
  local x, w, style, to = cursor_cells(ax, beat)
  return {x = x, w = w, style = style, from = beat, to = to}
end

-- Curves ----------------------------------------------------------------------------

--- The height of a curve at half column `i`, from 0 to 1; nil for none.
local type Height = function(i: integer): number

-- What `lane_sample` reads: the lane `lane` on the window's axis `axis`,
-- in half columns, nothing over the columns of `skip` (spans), and the
-- level of a value by `lo` and `hi` (a volume in dB when they are nil).
-- Set before each curve that it samples: a frame draws a curve for each
-- lane with no new function for it.
local record Sampled
  lane: integer
  axis: Axis
  skip: {Span}
  lo: number
  hi: number
end
local sampled: Sampled = {lane = 0}

local function lane_sample(i: integer): number
  local skip = sampled.skip
  if skip then
    local col = i // 2
    for _, span in ipairs(skip) do
      if col >= span[1] and col < span[2] then
        return nil
      end
    end
  end
  local v = api.lane_value_at(sampled.lane, sampled.axis:half_beat(i))
  local lo, hi = sampled.lo, sampled.hi
  if lo == nil then
    return (v + 60) / 66
  end
  return hi ~= lo and util.clamp((v - lo) / (hi - lo), 0, 1) or 0.5
end

-- Set what `lane_sample` reads, and give it.
local function lane_sampler(lane: integer, ax: Axis, skip: {Span}, lo: number, hi: number): Height
  sampled.lane, sampled.axis, sampled.skip, sampled.lo, sampled.hi = lane, ax, skip, lo, hi
  return lane_sample
end

--- A point marked on a curve: its beat, its height, and its glyph (a
--- diamond when nil).
local type CurvePoint = {number, number, string}

--- How a curve is drawn (`curve`): the points marked on it, the style of
--- its cells, the window's axis, which places its beats, and how a window
--- draws it (`color`, `enabled`).
local record CurveStyle
  points: {CurvePoint}
  style: string
  axis: Axis
  color: string
  enabled: boolean
end

--- A curve over `w` columns and `h` rows of `buf` from `x`, `y`, as the
--- `curve` role: `value(i)` is its height at half column `i` (nil for
--- none); the points of `o` are marked on its top row or its bottom by
--- their height.
local function curve(buf: Buf, x: integer, y: integer, w: integer, h: integer, value: Height, o: CurveStyle)
  local values: {number | boolean} = {}
  local marks: {{number, number}} = {}
  for i = 0, 2 * w - 1 do
    values[i + 1] = value and value(i) or false
  end
  local ax = o.axis
  for i, p in ipairs(o.points or {}) do
    marks[i] = {ax:view(p[1]), p[2]}
  end
  local function height(i: integer): number
    local v = values[i + 1]
    return v is number and v or nil
  end
  local props: roles.CurveProps = {
    values = values,
    points = marks,
    from = ax.left,
    per = ax.zoom,
    color = o.color,
    enabled = o.enabled ~= false,
    draw = function(b: Buf)
      if value then
        draw.curve(b, 0, h, height, o.style)
      end
      for _, p in ipairs(o.points or {}) do
        local px = ax:x_of(p[1])
        if px >= 0 and px < w then
          b:text(px, p[2] >= 0.5 and 0 or h - 1, p[3] or "◆", o.style)
        end
      end
    end,
  }
  buf:mark("curve", x, y, w, h, props)
end

-- A part's row of the timeline -------------------------------------------------------

--- Whether two values of plain data (numbers, text, flags, tables of
--- them) are the same.
local function same(a: Data, b: Data): boolean
  if a == b then
    return true
  end
  if not (a is {Data: Data} and b is {Data: Data}) then
    return false
  end
  for k, v in pairs(a) do
    if not same(v, b[k]) then
      return false
    end
  end
  for k in pairs(b) do
    if a[k] == nil then
      return false
    end
  end
  return true
end

--- What a row of the timeline is drawn from, besides its clips: plain
--- values, the glyphs and the roles it draws with, the bar lines, and
--- the time folds (where each is, and how wide).
local record RowGround
  values: {number | string | boolean}
  glyphs: contracts.Glyphs
  clip_role: contracts.Role<contracts.MarkProps>
  beats_role: contracts.Role<contracts.MarkProps>
  marks: {BeatLine}
  folds: {{number}}
end

local function same_ground(a: RowGround, b: RowGround): boolean
  return a.glyphs == b.glyphs
    and a.clip_role == b.clip_role
    and a.beats_role == b.beats_role
    and same(a.values as Data, b.values as Data)
    and same(a.marks as Data, b.marks as Data)
    and same(a.folds as Data, b.folds as Data)
end

--- The clip that a layer of the `clip` part of the view gets, on each row:
--- its id. A layer reads the rest with `paw.api.clip_get`.
local record LayerClip
  id: integer
end

--- A clip in view on a kept row: what its layers get, the cells of the
--- plane that it takes (`x`, `y`, `w`, `h`) and its width in the view
--- (`cw`), where the layers mark on it.
local record KeptPiece
  clip: LayerClip
  x: integer
  y: integer
  w: integer
  h: integer
  cw: integer
end

-- The rows of the timeline that the terminal drew last, by their part and
-- place: what each was drawn from (the ground and the stamp of its clips
-- in `arrange_rows`), the columns its clips take, and their cells. A row
-- drawn from the same things again puts back the cells it drew
-- (`buf:put_kept`) instead of drawing its clips again. Only the rows that
-- are all MIDI clips, not the cursor's, with nothing live, are kept.
local record KeptRow
  ground: RowGround
  stamp: integer
  silent: boolean
  spans: {Span}
  pieces: {KeptPiece}
end
local kept_rows: {string: KeptRow} = {}

--- The bar lines of the last frame. A frame with the same lines gives its
--- rows this table, so that a kept row finds them the same at once.
local last_marks: {BeatLine} = {}

--- The marks of the layers of the view (`paw.view.set_marks`) for a frame
--- that Lua draws, by what each is on.
local record MarkIndex
  clips: {integer: {types.ViewMark}}
  parts: {integer: {types.ViewMark}}
  times: {types.ViewMark}
end

local frame_marks: MarkIndex = {clips = {}, parts = {}, times = {}}

--- Read the marks of the layers of the view, in the order that they draw.
local function index_marks(): MarkIndex
  local out: MarkIndex = {clips = {}, parts = {}, times = {}}
  for _, layer in ipairs(api.view_mark_layers("arrange")) do
    for _, m in ipairs(layer.marks) do
      local list: {types.ViewMark}
      if m.clip then
        list = out.clips[m.clip] or {}
        out.clips[m.clip] = list
      elseif m.part then
        list = out.parts[m.part] or {}
        out.parts[m.part] = list
      else
        list = out.times
      end
      list[#list + 1] = m
    end
  end
  return out
end

--- Draw the mark `m` on the cells of `box`, `lines` lines tall, where what
--- it is on takes the columns from `from` up to `to` (they can be out of
--- the box): `over` gives each cell its style, and the text goes at the
--- first column, or ends at the last for `end`. The text shows only when
--- those columns hold it and `margin` more columns. The painter of the kernel
--- draws the same (crates/paw-core/src/painter/marks.rs).
local function draw_mark(box: Buf, from: integer, to: integer, lines: integer, m: types.ViewMark, margin: integer)
  local text = m.text or ""
  if api.str_width(text) + margin > to - from then
    text = ""
  end
  local at = from
  if m.place == "over" then
    box:fill(0, 0, box.width, lines, nil, m.style)
  elseif m.place == "end" then
    at = to - api.str_width(text)
  end
  if text ~= "" then
    box:sub(0, 0, box.width, 1):text(at, 0, text, m.style)
  end
end

--- The columns that a clip keeps free beside the text of a mark on it
--- (`CLIP_MARGIN` of the painter of the kernel).
local CLIP_MARGIN = 2

--- The marks on the clip `id`, on the cells `box` of a piece of it `width`
--- columns wide.
local function clip_marks(box: Buf, width: integer, id: integer)
  for _, m in ipairs(frame_marks.clips[id] or {}) do
    draw_mark(box, 0, width, 1, m, CLIP_MARGIN)
  end
end

--- The marks on stretches of time, down the timeline `lanes` from the line
--- `top` to the line `bottom`.
local function time_marks(lanes: Buf, ax: Axis, top: integer, bottom: integer)
  for _, m in ipairs(frame_marks.times) do
    local first = ax:x_of(m.from)
    local after = math.max(first + 1, ax:x_of(m.to or m.from))
    local x = math.max(0, first)
    local w = math.min(after, lanes.width) - x
    if w > 0 and bottom > top then
      draw_mark(lanes:sub(x, top, w, bottom - top), first - x, after - x, bottom - top, m, 0)
    end
  end
end

--- The part of the screen a buffer draws on (paw/buf.tl).
local record Clipped
  x: integer
  y: integer
  width: integer
  cx: integer
  cy: integer
  cw: integer
  ch: integer
end

local function row_ground(
  self: Arrange,
  buf: Buf,
  row: Row,
  hue: Hue,
  marks: {BeatLine},
  loop: {number, number},
  colour: string,
  scope_from: number,
  scope_to: number
): RowGround
  local b = buf as Clipped
  return {
    values = {
      b.x,
      b.y,
      b.width,
      b.cx,
      b.cy,
      b.cw,
      b.ch,
      row.y,
      row.h,
      self.scroll,
      self.geometry.zoom,
      colour,
      hue.title,
      hue.body,
      hue.title_off,
      hue.body_off,
      paw.opt.ascii,
      loop and loop[1] or false,
      loop and loop[2] or false,
      scope_from or false,
      scope_to or false,
    },
    glyphs = draw.g,
    clip_role = paw.roles.registry:get("clip"),
    beats_role = paw.roles.registry:get("beats"),
    marks = marks,
    folds = self.fold_ground,
  }
end

--- A clip in view on a part's row, or a piece of one cut by a time fold:
--- its columns (`cw`), which piece it is (`k`), where the clip would start
--- were its piece's stretch of the view even (`v`, a place on the plane),
--- and the beats where it is cut (`from`, `to`).
local record Shown
  clip: types.Clip
  cw: integer
  k: integer
  v: number
  from: number
  to: number
end

--- Where a clip of a part shown under its return row is drawn: the
--- block of the return row it plays in (`from` up to `to`, beats of the
--- window), and which block it is (`k`).
local record InBlock
  from: number
  to: number
  k: integer
end

--- The clips of a part's row that its timeline shows, and a column more
--- each side. The parts of a subproject shown in place under its return
--- row (`windows`, paw/nest.tl) draw their clips in each block of the
--- row, where the subproject plays them there, and nowhere else: a copy
--- of each clip moved to its place, with the block it is cut at.
local function row_clips(
  ax: Axis, part: integer, last: number, windows: {NestModule.Window}
): {types.Clip}, {types.Clip: InBlock}
  local first, cell = ax.scroll, ax:beats(1)
  if not windows then
    return api.clip_list(part, first - cell, last + cell), nil
  end
  local clips: {types.Clip} = {}
  local blocks: {types.Clip: InBlock} = {}
  for k, win in ipairs(windows) do
    local from, to = math.max(first - cell, win.from), math.min(last + cell, win.to)
    if to > from then
      for _, clip in ipairs(api.clip_list(part, from - win.shift, to - win.shift)) do
        local moved: {string: Data} = {}
        for key, v in pairs(clip as {string: Data}) do
          moved[key] = v
        end
        moved.start = clip.start + win.shift
        local copy = moved as types.Clip
        clips[#clips + 1] = copy
        blocks[copy] = {from = win.from, to = win.to, k = k}
      end
    end
  end
  return clips, blocks
end

--- The clips in view, and the columns each takes: a piece each, cut at the
--- time folds, at the edges of the scope, and at the edges of the block a
--- clip of a subproject shown in place is drawn in (`blocks`). Gives the
--- pieces and their spans of columns.
local function shown_pieces(
  ax: Axis, clips: {types.Clip}, w: integer, folds: boolean, from: number, to: number, blocks: {types.Clip: InBlock}
): {Shown}, {Span}
  local spans: {Span} = {}
  local shown: {Shown} = {}
  for _, clip in ipairs(clips) do
    local scope_from, scope_to = from, to
    local block = blocks and blocks[clip]
    if block then
      scope_from = math.max(scope_from or block.from, block.from)
      scope_to = math.min(scope_to or block.to, block.to)
    end
    local finish = clip.start + clip.length
    local pieces = folds and ax:unfolded(clip.start, finish) or {{clip.start, finish}}
    for k, piece in ipairs(pieces) do
      local x0, x1 = ax:range(piece[1], piece[2])
      local cw = x1 - x0
      if x0 < w and x1 > 0 then
        spans[#spans + 1] = {x0, x0 + cw}
        local cut_from, cut_to = scope_from, scope_to
        if #pieces > 1 then
          cut_from = piece[1] > clip.start and math.max(piece[1], scope_from or piece[1]) or scope_from or -math.huge
          cut_to = piece[2] < finish and math.min(piece[2], scope_to or piece[2]) or scope_to or math.huge
        end
        shown[#shown + 1] = {
          clip = clip,
          cw = cw,
          k = k,
          v = ax:view(piece[1]) - (piece[1] - clip.start),
          from = cut_from,
          to = cut_to,
        }
      end
    end
  end
  return shown, spans
end

--- What the take lanes cut their clips with: the pieces that the part's
--- row shows, with the columns each takes, in `width` columns.
local function take_pieces(ax: Axis, width: integer): function(clips: {types.Clip}): {take_lanes.Piece}
  return function(clips: {types.Clip}): {take_lanes.Piece}
    local scope_from, scope_to = paw.scope.span()
    local shown, spans = shown_pieces(ax, clips, width, #ax.spans > 0, scope_from, scope_to, nil)
    local out: {take_lanes.Piece} = {}
    for i, s in ipairs(shown) do
      out[i] = {clip = s.clip, k = s.k, v = s.v, from = s.from, to = s.to, x0 = spans[i][1], x1 = spans[i][2]}
    end
    return out
  end
end

--- Whether a part's row with `clips` in the columns `spans` may be kept:
--- not with a clip of a kind that does not keep its look (`keep_look`),
--- the cursor's clip, or clips that share a column (the layers are
--- painted after the row is kept, each in its clip's cells).
local function keeps(clips: {types.Clip}, spans: {Span}, cursor_clip: integer): boolean
  for _, clip in ipairs(clips) do
    if not part_draw.keeps_look(clip.kind) or clip.id == cursor_clip then
      return false
    end
  end
  local right = -math.huge
  for _, span in ipairs(spans) do
    if span[1] < right then
      return false
    end
    right = math.max(right, span[2])
  end
  return true
end

--- The ground of the row of a part shown under its return row: the
--- bars only in the blocks of the row, blank outside them, as no clip of
--- the subproject can be there.
local function nest_ground(
  self: Arrange, buf: Buf, row: Row, windows: {NestModule.Window}, beats: roles.BeatsProps, last: number
)
  buf:fill(0, row.y, buf.width, row.h, " ", "Lane")
  for _, win in ipairs(windows) do
    local from, to = math.max(self.scroll, win.from), math.min(last, win.to)
    if to > from then
      local ground: roles.BeatsProps = {}
      for k, v in pairs(beats as {string: Data}) do
        (ground as {string: Data})[k] = v
      end
      local ax = self.axis
      local v = ax:view(from)
      -- The ground's lines count from the left edge of its first cell.
      ground.from = v - ax:beats(ax:phase_at(v))
      self.plane:mark("beats", v, row.y, ax:view(to) - v, row.h, ground)
    end
  end
end

--- The dotted edges of each block of a return row (`windows`) down a row
--- of the parts its subproject shows in place: in the first and the last
--- column of the block, as the block's frame on the return row.
local function nest_edges(self: Arrange, buf: Buf, row: Row, windows: {NestModule.Window}, style: string, glyph: string)
  for _, win in ipairs(windows) do
    local x0, x1 = self.axis:range(win.from, win.to)
    for _, x in ipairs({x0, x1 - 1}) do
      if x >= 0 and x < buf.width then
        buf:fill(x, row.y, 1, row.h, glyph, style)
      end
    end
  end
end

--- What the timeline of a part's row draws, besides the row itself: is
--- it the cursor's part, the cursor's clip, the lanes of its automation
--- whose curve it draws, its color and hue, the bar lines, the loop, and
--- the clips of the set of visual mode ("member" or "primary", by id).
local record RowDraw
  selected: boolean
  colour: string
  cursor_clip: integer
  --- The row map of the window, read once for the frame.
  map: types.RowMap
  lanes: {types.Lane}
  hue: Hue
  marks: {BeatLine}
  loop: {number, number}
  chosen: {integer: string}
end

--- A part's row of the timeline (`r`, of `arrange_rows`): its ground with
--- the bars and the loop, its clips, the take being made, and the volume
--- curve. A row with the same ground and the same stamp of its clips as
--- before puts back its kept cells and reads no clip. Gives the spans of
--- columns its clips take, for the playhead.
local function part_lane(self: Arrange, buf: Buf, row: Row, r: types.ArrangeRow, o: RowDraw): {Span}
  local y, height = row.y, row.h
  local ax = self.axis
  local zoom = ax.zoom
  local plane = self.plane
  local w = buf.width
  local vscroll = ax.left
  local colour = o.colour
  local scope_from, scope_to = paw.scope.span()
  local layers = paw.ui.layers.arrange
  local painted = layers and layers.clip or next(frame_marks.clips) ~= nil
  -- Time folds (paw/folds.tl): the time in view runs further, and a clip
  -- across a fold is drawn in pieces, each cut at the fold.
  local folds = #ax.spans > 0
  local last = ax:beat_of(w)
  local windows = paw.nest.windows(r.part, o.map)
  --- What other modules mark on each clip of a kept row
  --- (`paw.ui.layer("arrange", "clip", ...)`), in its cells.
  local function paint_layers(pieces: {KeptPiece})
    local layered = paw.ui.painting("arrange", "clip")
    for _, p in ipairs(pieces) do
      local box = plane.buf:sub(p.x, p.y, p.w, p.h)
      clip_marks(box, p.cw, p.clip.id)
      if layered then
        paw.ui.paint("arrange", "clip", {buf = box, width = p.cw, height = height, clip = p.clip})
      end
    end
  end
  local keep_key: string
  local ground: RowGround
  if not (paw.ui.scene_drawing or o.selected or (self.rec and r.armed) or windows) then
    keep_key = "arrange:row:" .. r.part .. ":" .. buf.x .. ":" .. buf.y
    ground = row_ground(self, buf, row, o.hue, o.marks, o.loop, colour, scope_from, scope_to)
    local was = kept_rows[keep_key]
    if
      was
      and was.stamp == r.stamp
      and was.silent == r.silent
      and same_ground(was.ground, ground)
      and buf:put_kept(keep_key, 0, y, w, height)
    then
      if painted then
        paint_layers(was.pieces)
      end
      return was.spans
    end
  end
  local clips, blocks = row_clips(ax, r.part, last, windows)
  local shown, spans = shown_pieces(ax, clips, w, folds, scope_from, scope_to, blocks)
  if keep_key and not keeps(clips, spans, o.cursor_clip) then
    kept_rows[keep_key] = nil
    keep_key = nil
  end
  local pieces: {KeptPiece} = keep_key and {} or nil
  local beats: roles.BeatsProps = {
    from = vscroll,
    per = zoom,
    style = o.selected and o.hue.lane_sel or "Lane",
    tone = "lane",
    selected = o.selected or nil,
    color = colour,
    index = row.index,
    loop = o.loop,
    lines = o.marks,
    beats = zoom >= 4 or nil,
  }
  if windows then
    nest_ground(self, buf, row, windows, beats, last)
  else
    plane:mark("beats", vscroll, y, ax:beats(w), height, beats)
  end
  for _, s in ipairs(shown) do
    local clip = s.clip
    local kind = clip.muted and "_off" or clip.id == o.cursor_clip and "_cur" or r.silent and "_off" or ""
    local props = view.clip_props(clip, colour, o.hue, kind, ax, s.v, o.chosen[clip.id], s.from, s.to)
    if s.k > 1 then
      props.key = props.key .. ":" .. s.k
    end
    if blocks then
      props.key = props.key .. ":block" .. blocks[clip].k
    end
    local box = plane:mark("clip", s.v, y, clip.length, height, props)
    if pieces then
      local cx, cy, cw, ch = plane:cells(s.v, y, clip.length, height)
      pieces[#pieces + 1] = {clip = {id = clip.id}, x = cx, y = cy, w = cw, h = ch, cw = s.cw}
    elseif painted then
      clip_marks(box, s.cw, clip.id)
      if paw.ui.painting("arrange", "clip") then
        paw.ui.paint("arrange", "clip", {buf = box, width = s.cw, height = height, clip = {id = clip.id} as LayerClip})
      end
    end
  end
  -- The take being made on an armed part, which a window makes grow with
  -- the playhead.
  local rec = self.rec
  if rec and r.armed then
    -- The take's beats are the song's, as the playhead's is; it is drawn
    -- in the window's time.
    local here = paw.time.local_beat
    local v0 = ax:view(here(rec.start))
    local recording: roles.RecordingProps = {
      start = rec.start,
      at = rec.at,
      to = rec.to,
      per = zoom,
      phase = ax:phase_at(v0),
      color = colour,
      bind = "position",
    }
    local finish = rec.to and ax:view(here(rec.to)) or ax:view(ax:beat_of(w))
    plane:mark("recording", v0, y, math.max(finish - v0, ax:beats(1)), height, recording)
  end
  if windows then
    nest_edges(self, buf, row, windows, "NestGuide", draw.g.nest_guide)
  end
  -- The volume curve runs over the empty lane, never over clips, and only
  -- on the part the cursor is on: drawn on every part it ran along the
  -- clips' edges and made the notes harder to read, and the curve of a
  -- part is a thing to look at while working on that part (the others
  -- show an `A` in their header; `<leader>a` opens their lanes as rows).
  for _, l in ipairs(o.lanes) do
    if o.selected and height >= 2 and l.target == "volume" and l.point_count > 0 then
      curve(
        buf,
        0,
        y + 1,
        w,
        height - 1,
        lane_sampler(l.id, ax, spans, nil, nil),
        {style = l.enabled and "Automation" or "Faint", color = colour, enabled = l.enabled, axis = ax}
      )
    end
  end
  if keep_key then
    buf:keep(keep_key, 0, y, w, height)
    kept_rows[keep_key] = {ground = ground, stamp = r.stamp, silent = r.silent, spans = spans, pieces = pieces}
    if painted then
      paint_layers(pieces)
    end
  end
  return spans
end

-- Rows of lanes, takes and the tempo ------------------------------------------------

--- The points of the lane `lane` that the set of visual mode holds: a
--- cell each, at its time.
local function draw_points(timeline: Buf, ax: Axis, lane: integer, y: integer, lh: integer)
  local sel = selections.get()
  if not (sel and sel.kind == "point") then
    return
  end
  for i, member in ipairs(sel.members) do
    if member.ref.owner == lane then
      local x = ax:x_of(member.region.c0)
      if x >= 0 and x < timeline.width then
        local props: contracts.SelectionProps = {
          member = #sel.members > 1 and i == sel.primary and "primary" or "member"
        }
        timeline:mark("selection", x, y, 1, lh, props)
      end
    end
  end
end

--- One automation lane row: its head (`curve`, paw/heads.tl) in the
--- header; the timeline has its curve and points. `cursor_lane` is the lane
--- row of the cursor, read once for the frame. The cursor cell is not drawn
--- here: `cursor_cell` draws it, as it does on the other rows.
function view:draw_lane_row(headers: Buf, timeline: Buf, row: Row, lines: {GridLine}, cursor_lane: integer)
  local l, y, lh = row.lane, row.y, row.h
  local ax = self.axis
  local tw = timeline.width
  local on = cursor_lane == l.id
  local part = api.part_get(row.id)
  local hue = draw.part_hue(part)
  heads.draw_lane_row(
    {
      buf = headers,
      y = y,
      h = lh,
      subject = {row = "lane", part = row.id, lane = l.id, kind = "curve"},
      part = part,
      lane = l,
      selected = on,
      stripe = hue.fg,
    }
  )
  local ground: roles.BeatsProps = {
    from = ax.left,
    per = ax.zoom,
    style = on and hue.lane_sel or "Lane",
    tone = "auto",
    lines = grid_marks(lines),
    beats = shows_beats(ax) or nil,
  }
  self.plane:mark("beats", ax.left, y, ax:beats(tw), lh, ground)
  local o: CurveStyle = {
    points = {},
    style = l.enabled and "Automation" or "Faint",
    axis = ax,
    color = draw.part_colour(part),
    enabled = l.enabled,
  }
  if l.target == "state" then
    -- No curve: each point's state, by name, up to the next point.
    local list = api.lane_points(l.id)
    for i, p in ipairs(list) do
      o.points[i] = {p[1], 1}
    end
    curve(timeline, 0, y, tw, lh, nil, o)
    for i, p in ipairs(list) do
      local x0 = math.max(0, ax:x_of(p[1]))
      local x1 = math.min(tw, list[i + 1] and ax:x_of(list[i + 1][1]) or tw)
      if x1 - x0 >= 2 then
        timeline:text(x0, y + 1, util.fit(paw.lanes.format(l, p[2]), x1 - x0 - 1), o.style)
      end
    end
  else
    -- Volume on the fader's useful stretch, -60 to +6 dB; the rest across their range.
    local lo, hi = l.min or 0, l.max or 1
    if l.target == "volume" then
      lo, hi = -60, 6
    end
    for i, p in ipairs(api.lane_points(l.id)) do
      o.points[i] = {p[1], hi ~= lo and util.clamp((p[2] - lo) / (hi - lo), 0, 1) or 0.5}
    end
    curve(timeline, 0, y, tw, lh, l.point_count > 0 and lane_sampler(l.id, ax, nil, lo, hi) or nil, o)
  end
  draw_points(timeline, ax, l.id, y, lh)
  if not on then
    return
  end
  -- A selection on this lane: the stretch of time chosen.
  local sel = selections.get()
  local selection = sel and sel.family == "ranges" and selections.span(sel)
  if selection then
    local x0 = math.max(0, ax:x_of(selection.c0))
    local x1 = math.min(tw, ax:x_of(selection.c1))
    if x1 > x0 then
      timeline:fill(x0, y, x1 - x0, lh, nil, "Visual")
    end
  end
end

--- The key of a row among the lines that `j` and `k` count: its part,
--- and its automation lane or its take.
local function line_key(part: integer, lane: integer, take: integer): string
  return part .. ":" .. (lane and tostring(lane) or "") .. ":" .. (take and tostring(take) or "")
end

--- The lane of a row for `line_key`: the automation lane, or the clip lane.
local function row_lane(row: Row): integer
  return row.lane and row.lane.id or row.source and row.source.id or nil
end

--- Where each row is among the lines that the counts of `j` and `k` go
--- over, and the cursor's: rows of parts, and the take and automation lane
--- rows too in normal mode while they show (paw/cursor.tl `move_part`). In
--- other modes, a lane row is on no line.
local function counted_lines(
  L: Layout, cursor_part: integer, cursor_lane: integer, cursor_take: integer
): {Row: integer}, integer
  local line_of: {Row: integer} = {}
  local at: integer
  if paw.lanes.any_open() and paw.keymap.mode == "n" then
    local lines = paw.lanes.lines()
    local index: {string: integer} = {}
    for i, l in ipairs(lines) do
      index[line_key(l.part, l.lane or l.source, l.take)] = i
    end
    for _, row in ipairs(L.rows) do
      if row.kind == "part" or row.kind == "lane" or row.kind == "take" or row.kind == "source" then
        line_of[row] = index[line_key(row.id, row_lane(row), row.kind == "take" and row.take or nil)]
      end
    end
    local cursor_row_lane = cursor_lane or paw.cursor.source()
    at = songmaster.is(cursor_part) and #lines + 1 or index[line_key(cursor_part, cursor_row_lane, cursor_take)]
  else
    for _, row in ipairs(L.rows) do
      if row.kind == "part" then
        line_of[row] = row.index
      end
    end
    at = paw.cursor.row()
  end
  return line_of, at
end

--- The part column (paw/partcolumn.tl) on each line of each row shown.
function view:draw_column(column: Buf, L: Layout, cursor_part: integer, cursor_lane: integer, cursor_take: integer)
  local line_of, at = counted_lines(L, cursor_part, cursor_lane, cursor_take)
  local cursor_source = paw.cursor.source()
  for _, row in ipairs(L.rows) do
    local line = line_of[row]
    local on = row.id == cursor_part
      and (
        row.kind == "part" and not cursor_lane and not cursor_take and not cursor_source
        or row.kind == "lane" and row.lane.id == cursor_lane
        or row.kind == "source" and row.source.id == cursor_source
        or row.kind == "take" and row.take == cursor_take
      )
    for k = 0, row.h - 1 do
      paw.partcolumn.draw(
        column,
        L.column,
        row.y + k,
        row.id,
        {
          row = row.index,
          line = k,
          height = row.h,
          kind = row.kind,
          lane = row_lane(row),
          relative = line and at and math.abs(line - at) or nil,
          cursor = on or nil,
        }
      )
    end
  end
end

--- The tempo lane: its head (`tempo`, paw/heads.tl) says what the tempo
--- is at the cursor, the timeline draws the map as a curve, a step where a change holds and a slope
--- where it ramps, a mark on each change. `:tempo.lane` or `zT` hides it.
--- It shows the window's time: inside a subproject with its own tempo, its
--- own map.
function view:draw_tempo_row(headers: Buf, timeline: Buf, y: integer, lines: {GridLine})
  local ax = self.axis
  local tw = timeline.width
  local beat = paw.cursor.beat
  heads.draw_lane_row({buf = headers, y = y, h = 2, subject = {row = "tempo", kind = "tempo"}, selected = false})
  timeline:fill(0, y, tw, 2, " ", "Lane")
  local beats = shows_beats(ax)
  for _, line in ipairs(lines) do
    if line.bar then
      timeline:fill(line.x, y, 1, 2, draw.g.bar, "LaneBar")
    elseif beats then
      timeline:fill(line.x, y, 1, 2, draw.g.beat, "LaneBeat")
    end
  end
  local lo, hi = paw.tempolane.range()
  local function level(bpm: number): number
    return util.clamp((bpm - lo) / (hi - lo), 0, 1)
  end
  local points: {CurvePoint} = {}
  for i, p in ipairs(paw.time.tempo_points()) do
    points[i] = {p.beat, level(p.bpm), paw.opt.ascii and (p.ramp and ">" or "*") or (p.ramp and "↗" or "◆")}
  end
  local function tempo_height(i: integer): number
    return level(paw.time.tempo_at(ax:half_beat(i)))
  end
  curve(
    timeline,
    0,
    y,
    tw,
    2,
    tempo_height,
    {
      points = points,
      style = "Automation",
      axis = ax,
      color = require("paw.theme").palette.accent,
    }
  )
  local x, cw, style = cursor_cells(ax, beat)
  fill_cursor(timeline, x, y, cw, style)
end

-- The tempo lane is the ruler's row `tempo`: two lines while it is shown,
-- which the view draws itself.
paw.ruler.row(
  "tempo",
  {
    height = function(_: contracts.RulerContext): integer return paw.tempolane.shown() and 2 or 0 end,
    draw = function(ctx: contracts.RulerContext)
      view:draw_tempo_row(ctx.header, ctx.buf, 0, draw.grid_lines(ctx.axis, ctx.right))
    end,
  }
)

-- The text that the time selection covers on the ruler, by its own style.
local IN_SELECTION: {string: string} = {
  RulerBar = "Visual",
  RulerBarRelative = "Visual",
  RulerBarCursor = "Visual",
  RulerTick = "Visual",
}

-- The time selection of visual mode, over the bars as on the parts it
-- covers. Styles: `selection`.
ruler_marks.namespace(
  "paw.selection",
  {
    sight = false,
    route = "over:bars",
    priority = 20,
    styles = {selection = "Visual"},
    source = function(ctx: contracts.RulerContext): {contracts.RulerMark}
      local selection = selections.extent()
      if not selection or selection.kind == "line" or paw.cursor.lane_id() or paw.cursor.take() then
        return {}
      end
      return {
        {
          beat = selection.c0,
          to = selection.c1,
          style = ctx.styles.selection,
          restyle = IN_SELECTION,
          priority = 4,
          kind = "selection",
          text = "the time selection",
        },
      }
    end,
  }
)

--- What `K` says first in the arrange view: the closed fold or the scope
--- under the cursor (paw/scope.tl), then, off a clip, the mark of the
--- song in the cursor's column (paw/marks/keys.tl) and the marks of the
--- ruler there when there is more than the bar's number.
function view:describe(): contracts.Description
  local lines: contracts.Description = {}
  local function add(more: contracts.Description)
    for _, line in ipairs(more or {}) do
      lines[#lines + 1] = line
    end
  end
  add(paw.scope.under_cursor())
  -- On a clip lane row: the lane, and whether it is heard.
  local source = paw.cursor.source()
  if source then
    for _, lane in ipairs(paw.lanes.clip_lanes(paw.cursor.part_id())) do
      if lane.id == source then
        lines[#lines + 1] = {text = "Lane  " .. lane.name, style = "Title"}
        for _, line in ipairs(paw.lanes.describe(paw.cursor.part_id(), lane)) do
          lines[#lines + 1] = line
        end
        lines[#lines + 1] = ""
      end
    end
  end
  -- On a clip, `K` tells of the clip: the ruler only between clips.
  if paw.cursor.beat and not paw.cursor.clip() then
    add(mark_keys.describe_at(paw.cursor.beat))
    local g = self.geometry
    if g and g.ruler then
      add(paw.ruler.describe(g.ruler, axis_of(self):x_of(paw.cursor.beat)))
    end
  end
  return #lines > 0 and lines or nil
end

--- The header's ground and stripe of a clip lane's row, `lh` lines from
--- `y`.
local function lane_header(headers: Buf, y: integer, lh: integer, hue: Hue, style: string)
  headers:fill(0, y, headers.width, lh, " ", style)
  for r = 0, lh - 1 do
    headers:text(0, y + r, "▏", hue.fg)
  end
end

--- The switches of a clip lane row, from the left: `M` for its mute,
--- or `∅` when the lane feeds no strip, then `R` for its arm when its
--- kind records.
local function source_chips(part: integer, lane: types.ClipLane): {contracts.SwitchMark}
  local chips: {contracts.SwitchMark} = {}
  if paw.lanes.feeds(part) then
    chips[1] = {letter = "M", on = lane.mute, style = "Mute", tone = "mute", label = "mute"}
  else
    chips[1] = {letter = draw.g.silent, on = true, style = "Warn", tone = "mute", label = "silent"}
  end
  if paw.lanes.records(lane) then
    local armed = lane.arm and lane.arm.armed or false
    chips[#chips + 1] = {letter = "R", on = armed, style = "Armed", tone = "rec", label = "armed"}
  end
  return chips
end

--- The header of a clip lane row: `↳`, the mark of its kind and its name,
--- the label of its stack after `≡`, then its input when there is room, and its switches at the right. A
--- derived lane draws its head (`paw.heads.draw_lane`) in place of the
--- name and the input.
local function source_head(headers: Buf, y: integer, part: integer, lane: types.ClipLane, style: string)
  local g, hw = draw.g, headers.width
  local chips = source_chips(part, lane)
  local chips_x = hw - (hw < 20 and 0 or 1) - (#chips * 2 - 1)
  for i, chip in ipairs(chips) do
    headers:mark("switch", chips_x + (i - 1) * 2, y, 1, 1, chip)
  end
  if lane_derive.is_derived(part, lane.id) then
    heads.draw_lane(headers, 1, y, math.max(1, chips_x - 2), api.part_get(part), lane, style == "PartHeaderSel")
    return
  end
  local mark = lane.kind == "audio" and g.wave or lane.kind == "midi" and g.notes or " "
  local name = "↳ " .. mark .. " " .. lane.name
  local stack = paw.modifiers.label(lane.modifiers)
  if stack then
    name = name .. " ≡ " .. stack
  end
  local input = paw.lanes.input_text(lane)
  if input and lane.kind == "audio" then
    input = "in " .. input
  elseif lane.kind == "midi" and not input then
    input = "all"
  end
  local INPUT_W = 4
  local input_x = chips_x - 2 - INPUT_W
  if input and api.str_width(name) + 2 <= input_x - 2 then
    headers:text(input_x, y, util.fit(input, INPUT_W + 1), "PartInfo")
    headers:text(2, y, util.fit(name, input_x - 4), style)
  else
    headers:text(2, y, util.fit(name, math.max(1, chips_x - 4)), style)
  end
end

--- One clip lane of a part: its name, its input and the switches of its
--- mute and arm in the header, and the clips of the take that plays in the
--- timeline. Returns the columns its clips take, for the playhead.
--- `cursor_part` and `cursor_source` are the cursor's, read once for the
--- frame.
function view:draw_source_row(
  headers: Buf, timeline: Buf, row: Row, lines: {GridLine}, cursor_part: integer, cursor_source: integer
): {Span}
  local lane, y, h = row.source, row.y, row.h
  local ax = self.axis
  local tw = timeline.width
  local on = cursor_source == lane.id and cursor_part == row.id
  local part = api.part_get(row.id)
  local hue = draw.part_hue(part)
  local colour = draw.part_colour(part)
  local style = on and "PartHeaderSel" or "PartHeader"
  lane_header(headers, y, h, hue, style)
  source_head(headers, y, row.id, lane, style)
  local ground: roles.BeatsProps = {
    from = ax.left,
    per = ax.zoom,
    style = "TakeLane",
    tone = "take",
    lines = grid_marks(lines),
    beats = shows_beats(ax) or nil,
  }
  self.plane:mark("beats", ax.left, y, ax:beats(tw), h, ground)
  local clips: {types.Clip} = {}
  for _, clip in ipairs(api.clip_list(row.id, ax.scroll - ax:beats(1), ax:beat_of(tw) + ax:beats(1))) do
    if clip.take == lane.active then
      clips[#clips + 1] = clip
    end
  end
  local scope_from, scope_to = paw.scope.span()
  local shown, spans = shown_pieces(ax, clips, tw, #ax.spans > 0, scope_from, scope_to, nil)
  local covered: {Span} = {}
  for i, s in ipairs(shown) do
    local clip = s.clip
    local cut_in, cut_out = part_draw.cuts(clip, s.from, s.to)
    local props: roles.ClipProps = {
      key = "source:" .. clip.id .. (s.k > 1 and (":" .. s.k) or ""),
      id = clip.id,
      name = clip.name,
      label = clip.name,
      color = colour,
      midi = not part_draw.waves(clip),
      length = clip.length,
      per = ax.zoom,
      phase = ax:phase_at(s.v),
      cut_in = cut_in,
      cut_out = cut_out,
      title_style = lane.mute and "TakeLaneName" or hue.title,
      body_style = lane.mute and "TakeLane" or hue.body,
    }
    self.plane:mark("clip", s.v, y, clip.length, h, props)
    covered[#covered + 1] = {spans[i][1], spans[i][2]}
  end
  return covered
end

-- The fewest columns for the descriptions beside the keys of the welcome
-- page. With fewer, each description goes on the rows under its key.
local WELCOME_MIN_TEXT = 20

--- A row of the welcome page: a key, its text, or both.
local record WelcomeRow
  key: string
  text: string
end

--- A page in place of parts: a title, a text under it, and lines of a key
--- and what it does.
local function key_page(buf: Buf, title: string, title_style: string, intro: string, lines: {{string, string}})
  -- The key column is as wide as the widest key: a key comes from the
  -- user's mappings (the leader, for example), so it has no fixed width.
  local key_width, text_width = 0, 0
  for _, line in ipairs(lines) do
    key_width = math.max(key_width, api.str_width(line[1]))
    text_width = math.max(text_width, api.str_width(line[2]))
  end
  -- The block is in the middle when it fits, else at the left edge.
  local gap = 3
  local block = math.max(api.str_width(intro), api.str_width(title), 2 + key_width + gap + text_width)
  local x = math.max(1, (buf.width - block) // 2)
  local text_x = x + 2 + key_width + gap
  -- Too little room right of the keys: each description goes under its key.
  local beside = buf.width - 1 - text_x >= WELCOME_MIN_TEXT
  if not beside then
    text_x = x + 6
  end
  local room = math.max(1, buf.width - 1 - text_x)

  -- The rows: a key and a text for the first row of a line, a text alone
  -- for each row that a long description wraps to, a key alone when the
  -- description goes under it.
  local rows: {WelcomeRow} = {}
  for _, line in ipairs(lines) do
    if not beside then
      rows[#rows + 1] = {key = line[1]}
    end
    for i, part in ipairs(util.wrap(line[2], room)) do
      rows[#rows + 1] = {key = beside and i == 1 and line[1] or nil, text = part}
    end
  end
  local title_rows = util.wrap(title, math.max(1, buf.width - 1 - x))
  local intro_rows = util.wrap(intro, math.max(1, buf.width - 1 - x))

  -- One plain ground, so that the rule between the part headers and the
  -- lanes does not cut through the text.
  buf:fill(0, 0, buf.width, buf.height, " ", "Normal")
  local y = math.max(1, (buf.height - #rows - #title_rows - #intro_rows - 1) // 2)
  for i, part in ipairs(title_rows) do
    buf:text(x, y + i - 1, part, title_style)
  end
  y = y + #title_rows
  for i, part in ipairs(intro_rows) do
    buf:text(x, y + i - 1, part, "Dim")
  end
  y = y + #intro_rows + 1
  for i, row in ipairs(rows) do
    if row.key then
      buf:text(x + 2, y + i - 1, row.key, "HintKey")
    end
    if row.text then
      buf:text(text_x, y + i - 1, row.text, "Welcome")
    end
  end
end

--- What a new project shows in place of parts: how to begin.
local function welcome(buf: Buf)
  local lines: {{string, string}} = {
    {"o", "add a part"},
    {"a", "put an instrument on it"},
    {"i<CR>", "enter notes: a clip opens to draw them (i alone: insert mode)"},
    {"then I", "play them on a MIDI keyboard (step input)"},
    {paw.keymap.hint_key("<leader><Space>"), "play, and stop"},
    {paw.keymap.hint_key("<leader>f:"), "find any command"},
    {"?", "every key that works where you are"},
    {":", "run a command by name"},
    {":help", "the manual, inside the program"},
  }
  if paw.commands.get("tutor") then
    lines[#lines + 1] = {":tutor", "take the course, ten minutes a lesson"}
  end
  key_page(buf, "A new project", "WelcomeTitle", "Everything is driven from the keyboard. To begin:", lines)
end

--- What the empty project shows when the project that paw was asked to
--- open did not open (`paw.autosave.offered`): its name, why, and how to
--- open its backup or safety copy.
local function not_opened(buf: Buf, offered: AutosaveModule.Offered)
  local lines: {{string, string}} = {
    {":messages", "the error and what paw said at the start"},
    {"o", "or begin a new project here: add a part"},
  }
  if #offered.list > 0 then
    table.insert(lines, 1, {":recover", "choose what opens in its place, such as its " .. offered.list[1].kind})
  end
  for i = #offered.broken, 1, -1 do
    table.insert(lines, 1, {"", offered.broken[i].name .. " cannot be read: its folder stays as it is"})
  end
  if #offered.broken > 0 then
    table.insert(lines, 1, {"<CR>", "open the rest of the project, without the part that is broken"})
  end
  key_page(buf, offered.name .. " did not open", "Error", offered.error, lines)
end

-- What windows ask of the view --------------------------------------------------------

--- The time this view shows, for windows bound in time (`timebind`): the
--- beat at the left edge, columns per beat, and beats shown.
function view:time_axis(_?: contracts.RenderContext): number, number, number
  return self.scroll, paw.opt.zoom, span_of(self)
end

function view:set_time_axis(left: number, zoom: number, _?: contracts.RenderContext)
  self.scroll = math.max(0, left)
  if zoom and paw.opt.zoom ~= zoom then
    paw.opt.zoom = zoom
  end
end

--- On an automation lane row the lane's own keys come first, and on a
--- take lane row the take's. On a part's row the keys of its head come
--- first (paw/heads.tl).
function view:subscope(): string | {string}
  local win = paw.scope.window()
  local window = win and win.id or 0
  heads.tell_scopes(window)
  return api.keymap_row_scope(window, paw.cursor.part_id())
end

--- What a window of the arrange view shows besides what events announce
--- (the screen keeps the window while it is the same): its scroll, the
--- take being made, whether a jump or another window moves its time, and
--- the set of visual mode.
function view:stamp(ctx: contracts.RenderContext): string
  local selected = selections.stamp()
  return table.concat(
    {
      tostring(self.scroll),
      tostring(self.top),
      tostring(self.rec_start),
      tostring(self.seen_jump == paw.keymap.jump_serial()),
      tostring(ctx.follower),
      tostring(self.kernel_paints),
      selected,
    },
    " "
  )
end

-- A frame ---------------------------------------------------------------------------

--- What the parts of one frame share: the buffers of the whole view, the
--- headers, the timeline under the ruler (`lanes`) and the ruler's first
--- line; the layout, the window's axis (`ax`, its time folds in it), the
--- beats shown and the beat at the right edge; the transport and `here`,
--- which turns a beat of the song into the window's time; the bar and beat
--- lines; the cursor's part and lane.
local record Frame
  buf: Buf
  headers: Buf
  --- The first column of `headers` in the view.
  headers_x: integer
  lanes: Buf
  ruler: Buf
  L: Layout
  ax: Axis
  span: number
  last: number
  t: types.Transport
  here: function(beat: number): number
  spans: {TimeSpan}
  lines: {GridLine}
  cursor_part: integer
  cursor_lane: integer
  cursor_take: integer
  cursor_source: integer
  --- The cursor's beat in the song, read once for the frame.
  song_beat: number
  --- The cursor's beat in this window's time, or nil when the current
  --- window is elsewhere in the song (`paw.scope.cursor_beat`).
  cursor_beat: number
  --- The spans of the clips of each part's row, and of the names of
  --- each take lane's, for the playhead.
  covered: {Row: {Span}}
  names_of: {Row: {Span}}
  --- The row map of the window, read once for the frame.
  map: types.RowMap
  --- The window, as the kernel names it.
  window: integer
  --- The row of the master that the painter of the kernel drew, when it
  --- drew the rows of the window.
  master_painted: types.PaintedRow
  --- The first line of the rows that the painter of the kernel drew, and
  --- the line after them.
  kernel_band: {integer, integer}
  --- The hits of the heads that Lua drew for the painter, in `head_hits`.
  lua_hits: {heads.Hit}
  --- The window bar has two lines in the corner of the ruler.
  two_rows: boolean
  --- Another window leads the time of this one (`timebind`).
  timebound: boolean
end

--- Keep the playhead in view while playing, and the cursor whenever it
--- moves or playback stops (the cursor stays on screen, as in Vim);
--- unless another window leads this one's time (`timebind`). Each window
--- follows them in its own time, and only while they are inside the time
--- it shows: a window inside a subproject stays in its bars while the
--- cursor or the playhead is elsewhere in the song.
local function follow(self: Arrange, F: Frame, led: boolean)
  local t, span = F.t, F.span
  -- The axis at the scroll the window has before it follows.
  local ax = axis.new(self.scroll, paw.opt.zoom, F.spans)
  local function ahead(beat: number): number
    return ax:view(beat) - ax.left
  end
  local from, to = paw.scope.span()
  local function shown(beat: number): boolean
    return not from or (beat >= from - 1e-9 and beat <= to + 1e-9)
  end
  local beat = F.cursor_beat
  if t.playing and paw.opt.follow and not led then
    local position = F.here(t.position)
    if shown(position) and (position < self.scroll or ahead(position) >= span) then
      self.scroll = paw.time.bar_floor(position)
    end
    -- The playhead moved the view, so the cursor may be off screen. Forget
    -- the seen beat: the first frame after the stop scrolls to the cursor.
    beat = nil
  elseif beat and beat ~= self.seen_beat and not led then
    -- A jump aligns the cursor in the view's beats, through the folds.
    local jumped = paw.keymap.jump_serial() ~= self.seen_jump
    local target = draw.jump_scroll(ax, ax:view(beat), span, jumped)
    if target then
      self.scroll = math.max(0, ax:unview(target))
    elseif beat < self.scroll then
      self.scroll = paw.time.bar_floor(beat)
    elseif ahead(beat) >= span - ax:beats(1) then
      local back = ax:unview(ax:view(beat) - span)
      local bar = paw.time.bar()
      self.scroll = math.max(0, math.ceil(back / bar + 1) * bar)
    end
  end
  self.seen_beat, self.seen_jump = beat, paw.keymap.jump_serial()
end

--- A path of scopes cut at its left to `room` columns: the outer levels
--- go first (`…› Verse › Keys`), then the innermost name is cut.
local function fit_path(path: string, room: integer): string
  if api.str_width(path) <= room then
    return path
  end
  local levels: {string} = {}
  for level in (path .. " › "):gmatch("(.-) › ") do
    levels[#levels + 1] = level
  end
  for i = 2, #levels do
    local rest = "…› " .. table.concat(levels, " › ", i)
    if api.str_width(rest) <= room then
      return rest
    end
  end
  return util.fit(levels[#levels] or path, room)
end

--- The window bar, in the ruler's two left cells over the headers, each
--- window its own: where the window is (its scope's path, `Song` with
--- none) and where the cursor is in it, at `beat` of the window's time
--- (`cur 1.2 @9.2`, nothing when the cursor is outside that time). With
--- one row of ruler, both on it: `Verse 1.2 @9.2`, as the status line.
--- The place is amber while the window has the keys and shares the tab.
local function window_bar(buf: Buf, hw: integer, two_rows: boolean, beat: number)
  if hw < 12 then
    return
  end
  local where = view.focused and #paw.layout.windows(paw.ui.layout) > 1 and "RulerWhereFocus" or "RulerWhere"
  local room = hw - 2
  local path = paw.scope.where()
  -- Off the grid, the hundredths too: `Song 2.2.31`.
  local place = beat and (motion.off(timegrid.tick(beat)) and paw.scope.format(beat) or paw.scope.place(beat))
  if not two_rows then
    local after = place and (" " .. place) or ""
    local fitted = fit_path(path, math.max(1, room - api.str_width(after)))
    local x = 1 + buf:text(1, 0, fitted, where)
    if api.str_width(fitted .. after) <= room then
      buf:text(x, 0, after, "RulerCorner")
    end
    return
  end
  buf:text(1, 0, fit_path(path, room), where)
  if not place then
    return
  end
  if room >= api.str_width(place) + 4 then
    local label: contracts.LabelMark = {text = "cur", style = "RulerCornerLabel", font = "sans", tone = "text_3"}
    buf:mark("label", 1, 1, 3, 1, label)
    buf:text(5, 1, place, "RulerCorner")
  else
    buf:text(1, 1, util.fit(place, room), "RulerCorner")
  end
end

--- The bands of extensions under the ruler (`paw.frontend.bands`), a row
--- each: an entry with a length over its stretch, one without a flag where
--- it is, each in its colour with its name.
local function draw_bands(F: Frame)
  local bands, lanes, y, ax = F.L.bands, F.lanes, F.L.band_y, F.ax
  if bands.rows == 0 then
    return
  end
  for row = 0, bands.rows - 1 do
    lanes:fill(0, y + row, lanes.width, 1, " ", "Ruler")
  end
  for _, e in ipairs(bands.entries) do
    local x0, x1 = ax:range(e.beat, e.beat + e.length)
    local span = e.length > 0 and x1 - x0 or api.str_width(e.name) + 2
    if x0 < lanes.width and x0 + span > 0 then
      local box = lanes:sub(x0, y + e.row, span, 1)
      box:fill(0, 0, span, 1, " ", e.color ~= "" and draw.hue(e.color).pill or "RulerBar")
      box:text(0, 0, (e.length > 0 and draw.g.clip_start or "▾") .. e.name)
    end
  end
end

--- The ruler: the window bar in the corner; the rows of the ruler, with
--- their marks placed by the compositor (paw/ruler.tl), which the view
--- keeps for the pointer and `K`; the bands of extensions under them.
--- No attribute of a cell: what a cell of a new frame has.
local PLAIN: types.CellStyle = {
  bold = false, dim = false, italic = false, underline = false, reverse = false, strike = false
}

--- Fill an area of `buf` in `style` as on the cells of a new frame, as a
--- whole frame does it: a move draws on the cells of the frame before.
local function blank(buf: Buf, x: integer, y: integer, w: integer, h: integer, style: string)
  buf:fill(x, y, w, h, " ", "Normal")
  buf:fill(x, y, w, h, nil, PLAIN)
  buf:fill(x, y, w, h, " ", style)
end

--- The rows of the ruler of `comp` and the window bar in their corner, on
--- the cells of the frame `F`.
local function paint_ruler(F: Frame, comp: RulerModule.Composition)
  local buf, L = F.buf, F.L
  local hw, tw = L.hw, L.tw
  blank(buf, 0, 0, hw - 1, L.ruler_rows, "PartHeader")
  buf:fill(0, 0, hw - 1, L.ruler_rows, " ", "Ruler")
  local area = buf:sub(hw, 0, tw, math.max(1, L.ruler_rows - L.bands.rows))
  blank(area, 0, 0, tw, area.height, "Ruler")
  window_bar(buf, hw, F.two_rows, F.cursor_beat)
  paw.ruler.paint(area, F.headers:sub(0, 0, F.headers.width, area.height), comp)
end

local function draw_ruler(self: Arrange, F: Frame)
  local ax = F.ax
  local buf, L = F.buf, F.L
  local hw, tw = L.hw, L.tw
  F.ruler = buf:sub(hw, 0, tw, 1)
  F.lines = draw.grid_lines(ax, F.last)
  -- The window bar has two lines over the ruler's second line, unless a
  -- row that draws itself (the tempo lane) has its header there.
  local corner = 0
  for _, place in ipairs(L.places) do
    if place.row.draw then
      break
    end
    corner = place.y + place.h
  end
  F.two_rows = corner + L.bands.rows >= 2
  -- The time of the frame, with the window's axis and its folds.
  local ctx = L.time
  ctx.axis, ctx.left, ctx.right, ctx.cursor = ax, ax.scroll, F.last, F.cursor_beat
  ctx.folded = function(beat: number): boolean return ax:folded(beat) end
  ctx.closed = function(id: integer): boolean
    for _, s in ipairs(F.spans) do
      if s.fold.kind == "region" and s.fold.id == id then
        return true
      end
    end
    return false
  end
  self.geometry.ruler = paw.ruler.compose(L.places, ctx, tw, "arrange", F.window or 0)
  paint_ruler(F, self.geometry.ruler)
  draw_bands(F)
end

--- The take being made: from where the playhead was when it began, or
--- from the punch-in.
local function recording(self: Arrange, t: types.Transport)
  if t.take then
    self.rec_start = self.rec_start or t.position
  else
    self.rec_start = nil
  end
  if not self.rec_start then
    self.rec = nil
    return
  end
  self.rec = {
    start = t.punch_enabled and math.max(self.rec_start, t.punch_start) or self.rec_start,
    at = t.position,
    to = t.punch_enabled and t.punch_end or nil,
  }
end

--- The cursor's cell on a row, in the mode's colour where the clips'
--- names are, a shadow below. The window keeps where it is on the
--- screen (`caret`), for the float of `K`.
local function cursor_cell(self: Arrange, F: Frame, y: integer, h: integer)
  if not F.cursor_beat then
    return
  end
  local x, cw, style = cursor_cells(F.ax, F.cursor_beat)
  self.caret = {x = F.lanes.x + math.max(0, x), y = F.lanes.y + y, w = cw, h = 1}
  fill_cursor(F.lanes, x, y, cw, style)
  if h > 1 and style ~= "CursorHollow" then
    F.lanes:fill(x, y + 1, cw, h - 1, nil, "CursorTail")
  end
end

--- The cursor on the take lane row it is on: its header lit, the
--- stretch of time selected on it, and the cursor cell.
local function take_row_cursor(self: Arrange, F: Frame, row: Row)
  F.headers:fill(1, row.y, F.headers.width - 1, 1, nil, "PartHeaderSel")
  local selection = selections.extent()
  if selection and selection.kind ~= "line" and selection.c0 then
    local x0 = math.max(0, F.ax:x_of(selection.c0))
    local x1 = math.min(F.L.tw, F.ax:x_of(selection.c1))
    if x1 > x0 then
      F.lanes:fill(x0, row.y, x1 - x0, row.h, nil, "Visual")
    end
  end
  cursor_cell(self, F, row.y, row.h)
end

--- The line that closes the parts of a subproject shown under its
--- return row (`row.id`): `end of ⧉Bridge` in the headers, and under each
--- block of the row a dotted line between its edges; blank outside them.
local function draw_closing_line(F: Frame, row: Row)
  local g = draw.g
  local headers, lanes = F.headers, F.lanes
  headers:fill(0, row.y, headers.width, 1, g.nest_close, "NestGuide")
  local nest = paw.nest.get(paw.nest.returns(row.id, F.map))
  local words = " end of ⧉" .. (nest and nest.name or "?") .. " "
  if api.str_width(words) > headers.width - 2 then
    words = util.fit(words, math.max(1, headers.width - 2))
  end
  headers:text(1, row.y, words, "PartFold")
  lanes:fill(0, row.y, lanes.width, 1, " ", "Lane")
  for _, win in ipairs(paw.nest.windows(F.L.parts[row.index], F.map) or {}) do
    local x0, x1 = F.ax:x_of(win.from), F.ax:x_of(win.to) - 1
    if x1 > x0 then
      lanes:fill(x0, row.y, x1 - x0, 1, g.nest_close, "NestGuide")
      lanes:text(x0, row.y, g.bl, "NestGuide")
      lanes:text(x1, row.y, g.br, "NestGuide")
    end
  end
end

-- Overviews -------------------------------------------------------------------------

--- The columns where a part has clips in view, between the beats `from`
--- and `to` when they are given: one span for each piece of a clip that
--- the time folds leave.
local function clip_columns(ax: Axis, id: integer, w: integer, from?: number, to?: number): {Span}
  local first, last = ax.scroll, ax:beat_of(w)
  if from then
    first = math.max(first, from)
  end
  if to then
    last = math.min(last, to)
  end
  local out: {Span} = {}
  if last <= first then
    return out
  end
  for _, clip in ipairs(api.clip_list(id, first, last)) do
    local a, b = math.max(clip.start, first), math.min(clip.start + clip.length, last)
    for _, piece in ipairs(ax:unfolded(a, b)) do
      local x0, x1 = math.max(0, ax:x_of(piece[1])), math.min(w, ax:x_of(piece[2]))
      if x1 > x0 then
        out[#out + 1] = {x0, x1}
      end
    end
  end
  return out
end

--- Every part inside a group, at any depth.
local function inside(group: integer, out?: {integer}): {integer}
  out = out or {}
  for _, id in ipairs(paw.groups.members(group)) do
    out[#out + 1] = id
    if paw.groups.is_group(id) then
      inside(id, out)
    end
  end
  return out
end

--- The overview `━` on line `y` over spans of columns.
local function overview(buf: Buf, y: integer, spans: {Span}, style: string)
  local glyph = draw.g.overview
  for _, span in ipairs(spans) do
    buf:text(span[1], y, glyph:rep(span[2] - span[1]), style)
  end
end

--- The columns where any part inside a group has clips in view.
local function group_columns(ax: Axis, group: integer, w: integer): {Span}
  local spans: {Span} = {}
  for _, id in ipairs(inside(group)) do
    for _, span in ipairs(clip_columns(ax, id, w)) do
      spans[#spans + 1] = span
    end
  end
  return spans
end

--- A line of a folded group for one of its members: the member's name,
--- then its clips. A clip that is all in one stretch of the view shows
--- its notes in one line; a clip that a time fold cuts, and a group
--- inside the group, show the overview.
local function member_line(ax: Axis, buf: Buf, y: integer, id: integer)
  local w = buf.width
  local hue = draw.part_hue(api.part_get(id))
  if paw.groups.is_group(id) then
    overview(buf, y, group_columns(ax, id, w), hue.fg)
  else
    for _, clip in ipairs(api.clip_list(id, ax.scroll, ax:beat_of(w))) do
      local finish = clip.start + clip.length
      local x0, x1 = ax:range(clip.start, finish)
      local whole = #ax:unfolded(clip.start, finish) == 1
      local line = whole and part_draw.notes_line(clip, x1 - x0, ax, ax:view(clip.start))
      if line then
        buf:text(x0, y, line, hue.fg)
      else
        overview(buf, y, clip_columns(ax, id, w, clip.start, finish), hue.fg)
      end
    end
  end
  -- From the second column, as a clip's name: the first is where the
  -- playhead and a clip's start stand.
  buf:text(1, y, part_name(id, "name") .. " ", hue.title)
end

--- What a group's row shows of its parts: on its first line, the
--- overview where any of them has a clip. A folded group lists its
--- members on its other lines, one a line; when they do not fit, the
--- last line says how many more there are.
local function group_overview(F: Frame, row: Row, hue: Hue)
  local members = paw.groups.members(row.id)
  if #members == 0 then
    return
  end
  local buf = F.lanes
  overview(buf, row.y, group_columns(F.ax, row.id, buf.width), hue.fg)
  if not paw.groups.folded(row.id) then
    return
  end
  local lines = row.h - 1
  local shown = #members > lines and lines - 1 or #members
  for i = 1, shown do
    member_line(F.ax, buf, row.y + i, members[i])
  end
  if shown < #members and lines > 0 then
    buf:text(1, row.y + lines, "+" .. (#members - shown) .. " more", "Faint")
  end
end

--- Add the hits of a head to the window's (`self.head_hits`).
local function add_hits(self: Arrange, list: {heads.Hit})
  for _, hit in ipairs(list) do
    self.head_hits[#self.head_hits + 1] = hit
  end
end

--- The layers of the view that the core defines (paw/ex.tl,
--- paw/annotation.tl, paw/diagnostic.tl). They draw after the rows, over
--- the cells of the rows that either painter drew.
local CORE_LAYERS: {string: boolean} = {ex = true, annotations = true, diagnostics = true}

--- Whether an extension draws over the rows of the window: a layer of
--- the view (`view.layers`) that is not the core's, or a layer of the
--- clips or the heads that draws now.
local function layered(self: Arrange): boolean
  for name in pairs(self.layers) do
    if not CORE_LAYERS[name] then
      return true
    end
  end
  return paw.ui.painting("arrange", "clip") or paw.ui.painting("arrange", "header")
end

--- The ranges of the selection of visual mode, for the painter of the
--- kernel.
local function visual_ranges(): {types.Range}
  local sel = selections.get()
  local ranges: {types.Range} = {}
  if not sel or sel.family ~= "ranges" then
    return ranges
  end
  for i, member in ipairs(sel.members) do
    local r = member.region
    ranges[i] = {
      r0 = math.floor(r.r0),
      r1 = math.floor(r.r1),
      c0 = r.c0,
      c1 = r.c1,
      line = r.kind == "line",
      primary = #sel.members > 1 and i == sel.primary,
    }
  end
  return ranges
end

--- The letter of each kind of subproject that an extension defines, by
--- the name of the kind, which the blocks of its subprojects show.
local function nest_letters(): {string: string}
  local out: {string: string} = {}
  for name, kind in pairs(paw.nest.kinds:entries()) do
    out[name] = kind.letter
  end
  return out
end

--- The kind of each part of `rows` that has one, and each kind of part
--- that an extension defines, with its letter.
local function kinds_of(rows: {types.WindowRow}): {types.PartOfKind}, {string: types.KindLook}
  local of: {types.PartOfKind} = {}
  local seen: {integer: boolean} = {}
  for _, row in ipairs(rows) do
    if not seen[row.part] then
      seen[row.part] = true
      local kind = paw.part_kinds.of(row.part)
      if kind then
        of[#of + 1] = {part = row.part, kind = kind}
      end
    end
  end
  local kinds: {string: types.KindLook} = {}
  local defined = paw.part_kinds.kinds
  for name, spec in pairs(defined:entries()) do
    kinds[name] = {letter = spec.letter or ""}
  end
  return of, kinds
end

--- The cells of the screen that `buf` shows.
local function shown_cells(buf: Buf): types.PaintRect
  local b = buf as Clipped
  return {x = b.cx, y = b.cy, w = b.cw, h = b.ch}
end

--- The rows of the parts, of the curve lanes and of the master of the
--- frame `F`, as `paw.heads.kernel_heads` takes them.
local function head_rows(F: Frame): {heads.KernelRow}
  local L = F.L
  local on_part = not (F.cursor_lane or F.cursor_take or F.cursor_source)
  local out: {heads.KernelRow} = {}
  for _, row in ipairs(L.rows) do
    if row.kind == "part" then
      out[#out + 1] = {
        id = row.id, y = row.y, h = row.h, index = row.index, selected = on_part and row.id == F.cursor_part
      }
    elseif row.kind == "lane" then
      out[#out + 1] = {id = row.id, y = row.y, h = row.h, lane = row.lane, selected = row.lane.id == F.cursor_lane}
    end
  end
  if L.master.h > 0 then
    local master = songmaster.id()
    out[#out + 1] = {id = master, y = L.master.y, h = L.master.h, selected = F.cursor_part == master}
  end
  return out
end

--- Whether the kernel may draw a scroll or a zoom of the window of `F`
--- with no call into Lua: each window of the layout shows the arrange
--- view, no other window leads its time, its ruler reads no time in sight
--- and has no band of an extension, it shows the whole song with parts
--- and no time fold, no layer, mark of time or picture draws on it, and
--- no derived lane waits to be made: the window tells the time it shows
--- to the job of the derived lanes (`derived.visible`) in a frame of Lua.
local function kernel_scrolls(self: Arrange, F: Frame, scope_from: number): boolean
  if F.timebound or scope_from or #F.spans > 0 or F.L.bands.rows > 0 or #F.L.parts == 0 then
    return false
  end
  if layered(self) or paw.ui.can_picture(true) or #frame_marks.times > 0 or derived.busy() then
    return false
  end
  local ruler = self.geometry.ruler
  if not (ruler and ruler.range) then
    return false
  end
  for _, win in ipairs(paw.layout.windows(paw.ui.layout)) do
    if win.view ~= "arrange" then
      return false
    end
  end
  return true
end

--- Ask the painter of the kernel for the rows of the window, the heads
--- and the timelines of its parts and the head of the master, with the
--- meters, the cursor and the ranges of visual mode over them. True when
--- it drew them: then the view takes the hits of the heads. False when
--- the window shows a row that the painter does not draw, and the view
--- draws the whole window.
local function kernel_rows(self: Arrange, F: Frame, cursor_clip: integer, chosen: {integer: string}): boolean
  self.kernel_declined = nil
  if not (self.kernel_paints and F.window) or paw.ui.scene_drawing then
    return false
  end
  local ranges = visual_ranges()
  local chosen_set = selections.get()
  if (F.cursor_lane or F.cursor_take or F.cursor_source) and #ranges > 0 then
    self.kernel_declined = "a range of time with the cursor on a lane"
    return false
  end
  if chosen_set and chosen_set.kind == "point" then
    self.kernel_declined = "points of a lane chosen"
    return false
  end
  if F.cursor_take and chosen_set then
    self.kernel_declined = "a selection with the cursor on a take"
    return false
  end
  if self.comp then
    self.kernel_declined = "a take lane dragged across"
    return false
  end
  local L = F.L
  local rows: {types.WindowRow} = {}
  for i, row in ipairs(L.rows) do
    rows[i] = {
      part = row.id,
      index = row.index,
      y = row.y,
      h = row.h,
      lane = row.lane and row.lane.id,
      source = row.source and row.source.id,
      take = row.take,
      closing = row.kind == "end" or nil,
    }
  end
  local master_id = songmaster.id()
  local part_kinds, kinds = kinds_of(rows)
  local lua_hits = heads.kernel_heads(F.window, F.headers, F.headers_x, shown_cells(F.headers), head_rows(F), F.map)
  local set: {types.ChosenClip} = {}
  for id, member in pairs(chosen) do
    set[#set + 1] = {clip = id, primary = member == "primary"}
  end
  local scope_from, scope_to = paw.scope.span()
  local buf = F.buf
  local b = buf as Clipped
  local cursor = cursor_cell_of(F.ax, F.cursor_beat)
  local painted = api.arrange_paint(
    {
      window = F.window,
      buffer = {x = b.x, y = b.y, w = buf.width, h = buf.height},
      clip = {x = b.cx, y = b.cy, w = b.cw, h = b.ch},
      column = F.headers_x,
      heads = F.headers.width,
      timeline_x = L.hw,
      timeline_width = L.tw,
      ruler_rows = L.ruler_rows,
      scrolls = kernel_scrolls(self, F, scope_from),
      rows = rows,
      master = L.master.h > 0 and {part = master_id, y = L.master.y, h = L.master.h} or nil,
      cursor_part = F.cursor_part,
      cursor_clip = cursor_clip,
      chosen = set,
      scope = scope_from and {from = scope_from, to = scope_to} or nil,
      recording = self.rec ~= nil,
      layers = layered(self),
      bare_names = not paw.partcolumn.shows("fold"),
      master_colour = paw.theme.palette.dim,
      cursor = cursor,
      ranges = ranges,
      cursor_lane = F.cursor_lane,
      cursor_source = F.cursor_source,
      cursor_take = F.cursor_take,
      cursor_beat = F.song_beat,
      curve = draw.curve_glyphs() as types.CurveGlyphs,
      pixels = paw.ui.can_picture(true),
      nest_letters = nest_letters(),
      part_kinds = part_kinds,
      kinds = kinds,
    },
    paw.ui.live_drawing()
  )
  if painted.declined then
    self.kernel_declined = painted.declined
    return false
  end
  paw.ui.kernel_live(painted.live)
  F.lua_hits = lua_hits
  for _, hit in ipairs(lua_hits) do
    self.head_hits[#self.head_hits + 1] = hit
  end
  for i, row in ipairs(L.rows) do
    heads.kernel_hits(row.id, F.map, painted.rows[i].hits, self.head_hits)
    for _, picture in ipairs(painted.rows[i].pictures) do
      clip_looks.picture(F.lanes:sub(picture.x, row.y, picture.w, row.h), picture, F.ax)
    end
  end
  local caret = painted.caret
  self.caret = caret and {x = caret.x, y = caret.y, w = caret.w, h = caret.h}
  F.master_painted = painted.rows[#L.rows + 1]
  F.kernel_band = {L.rows[1] and L.rows[1].y or L.used, L.used}
  return true
end

--- The rows of the timeline: lanes and takes first, then each part's
--- header and clips, and the cursor on its part. The timeline under the
--- ruler is a plane, beats along and the view's lines down: a window
--- paints the clips and the lines on it where they are between cells.
--- Lines, not parts, go down, because rows of other kinds (take lanes,
--- automation lanes) have heights of their own, and a drag goes across
--- all of them in one domain.
local function draw_rows(self: Arrange, F: Frame)
  local L, ax, t = F.L, F.ax, F.t
  self.plane = F.buf:plane(
    L.hw,
    L.ruler_rows,
    L.tw,
    math.max(1, L.master.y - L.ruler_rows),
    {
      key = "timeline",
      x = {domain = "beat", from = ax.left, per = ax.zoom},
      y = {domain = "line", from = L.ruler_rows, per = 1},
    }
  ) as RolesModule.Plane
  local marks = grid_marks(F.lines)
  if same(marks as Data, last_marks as Data) then
    marks = last_marks
  else
    last_marks = marks
  end
  local loop: {number, number}
  if t.loop_enabled and t.loop_end > t.loop_start then
    loop = {ax:view(F.here(t.loop_start)), ax:view(F.here(t.loop_end))}
  end
  recording(self, t)
  self.caret = nil
  local cursor_clip = self.focused and paw.cursor.clip() or nil
  local set = paw.ui.focused == "arrange" and selections.get()
  local chosen: {integer: string} = {}
  if set and set.kind == "clip" then
    for i, m in ipairs(set.members) do
      chosen[m.ref.id] = #set.members > 1 and i == set.primary and "primary" or "member"
    end
  end
  F.covered, F.names_of = {}, {}
  if kernel_rows(self, F, cursor_clip and cursor_clip.id, chosen) then
    return
  end
  frame_marks = index_marks()
  heads.part_marks = frame_marks.parts
  for _, row in ipairs(L.rows) do
    if row.kind == "lane" then
      self:draw_lane_row(F.headers, F.lanes, row, F.lines, F.cursor_lane)
      if row.lane.id == F.cursor_lane then
        cursor_cell(self, F, row.y, row.h)
      end
    end
    if row.kind == "source" then
      F.covered[row] = self:draw_source_row(F.headers, F.lanes, row, F.lines, F.cursor_part, F.cursor_source)
    end
    if row.kind == "take" then
      F.names_of[row], F.covered[row] = take_lanes.draw(
        {
          headers = F.headers,
          timeline = F.lanes,
          plane = self.plane,
          axis = self.axis,
          id = row.id,
          index = row.index,
          take = row.take,
          y = row.y,
          h = row.h,
          lines = grid_marks(F.lines),
          beats = shows_beats(self.axis),
          pieces = take_pieces(self.axis, F.lanes.width),
          dragged = self.comp,
          cursor_beat = row.id == F.cursor_part and F.song_beat or nil,
        }
      )
      if row.id == F.cursor_part and row.take == F.cursor_take then
        take_row_cursor(self, F, row)
      end
    end
    if row.kind == "end" then
      draw_closing_line(F, row)
    end
  end
  local ids: {integer} = {}
  for _, row in ipairs(L.rows) do
    if row.kind == "part" then
      ids[#ids + 1] = row.id
    end
  end
  local cell = ax:beats(1)
  local data = #ids > 0 and api.arrange_rows(ids, ax.scroll - cell, ax:beat_of(F.lanes.width) + cell) or {}
  local at = 0
  for _, row in ipairs(L.rows) do
    if row.kind == "part" then
      at = at + 1
      local r = data[at]
      local selected = row.id == F.cursor_part
      local colour = draw.colour_of(r.part)
      local hue = draw.hue(colour)
      local on_part = selected and not F.cursor_lane and not F.cursor_take and not F.cursor_source
      add_hits(
        self,
        heads.draw(
          {
            buf = F.headers,
            y = row.y,
            h = row.h,
            id = row.id,
            input = r.input,
            colour = colour,
            index = row.index,
            selected = on_part,
            hue = hue,
            x = F.headers_x,
            map = F.map,
          }
        )
      )
      -- The volume curve is drawn only on the cursor's part, and with its
      -- lanes open as rows, a part's curve is drawn there, not here.
      F.covered[row] = part_lane(
        self,
        F.lanes,
        row,
        r,
        {
          selected = selected,
          colour = colour,
          cursor_clip = cursor_clip and cursor_clip.id,
          map = F.map,
          lanes = selected and not paw.lanes.is_open(row.id) and api.lane_list(row.id) or {},
          hue = hue,
          marks = marks,
          loop = loop,
          chosen = chosen,
        }
      )
      if paw.groups.is_group(row.id) then
        group_overview(F, row, hue)
      end
      if on_part then
        cursor_cell(self, F, row.y, row.h)
      end
    end
  end
end

--- One range of the selection of visual mode: whole parts, or a stretch
--- of time on some.
local function draw_range(F: Frame, selection: contracts.Region, member: string)
  local L = F.L
  local props: contracts.SelectionProps = {member = member}
  for _, row in ipairs(L.rows) do
    if row.kind == "part" and row.index >= selection.r0 and row.index <= selection.r1 then
      if selection.kind == "line" then
        F.buf:mark("selection", 0, row.y, L.hw - 1, row.h, props)
        F.lanes:mark("selection", 0, row.y, L.tw, row.h, props)
      else
        local x0 = math.max(0, F.ax:x_of(selection.c0))
        local x1 = math.min(L.tw, F.ax:x_of(selection.c1))
        if x1 > x0 then
          F.lanes:mark("selection", x0, row.y, x1 - x0, row.h, props)
        end
      end
    end
  end
end

--- The selection of visual mode: each of its ranges. A selection of clips
--- shows on the clips.
local function draw_selection(F: Frame)
  local sel = selections.get()
  if F.kernel_band or not sel or sel.family ~= "ranges" or F.cursor_lane or F.cursor_take or F.cursor_source then
    return
  end
  for i, member in ipairs(sel.members) do
    draw_range(F, member.region, #sel.members > 1 and i == sel.primary and "primary" or "member")
  end
end

--- The time outside a scope. Before it (the rest of the bar it starts
--- in), dimmed. At its end, a hard edge: `┃` on the ruler and down every
--- row, nothing after it, and on the ruler what is there and the key to
--- see it (`end of Verse · zw: the song`). The rows that the painter of
--- the kernel drew have their edges, also over the cursor and the ranges
--- of visual mode.
local function draw_scope_edges(F: Frame, scope_from: number, scope_to: number)
  if not scope_from then
    return
  end
  local L = F.L
  local tw, top = L.tw, L.ruler_rows
  local skip = F.kernel_band or {0, 0}
  local function fill(x: integer, y0: integer, w: integer, y1: integer, glyph: string, style: string)
    for _, band in ipairs({{y0, math.min(y1, skip[1])}, {math.max(y0, skip[2]), y1}}) do
      if band[2] > band[1] then
        F.lanes:fill(x, band[1], w, band[2] - band[1], glyph, style)
      end
    end
  end
  local a = math.max(0, F.ax:x_of(scope_from))
  if a > 0 then
    fill(0, top, a, L.master.y, nil, "ScopeOutside")
  end
  local b = F.ax:x_of(scope_to)
  if b >= tw then
    return
  end
  b = math.max(0, b)
  fill(b, 0, tw - b, L.master.y, " ", "ScopeOutside")
  fill(b, 0, 1, math.max(L.ruler_rows, L.used), draw.g.scope_end, "ScopeEnd")
  -- The level whose time ends here: the innermost one with time.
  local path = paw.scope.path()
  local name = "the scope"
  for i = #path, 1, -1 do
    local level = path[i]
    if level.kind == "region" or level.kind == "nest" or level.from then
      name = (level.kind == "nest" and "⧉" or "") .. level.name
      break
    end
  end
  local back = #path > 1 and "zW" or "zw"
  local words = string.format(" end of %s · %s: the song", name, back)
  local y = L.ruler_rows >= 2 and 1 or 0
  if tw - b - 1 > 1 then
    F.lanes:text(b + 1, y, util.fit(words, tw - b - 1), "ScopeEndText")
  end
end

--- The column of each time fold on the ruler, with its name and its bars.
local function time_folds_ruler(F: Frame)
  for _, s in ipairs(F.spans) do
    local x0 = F.ax:x_of(s.from)
    if x0 < F.L.tw and x0 + s.cells > 0 then
      F.ruler:fill(x0, 0, s.cells, 1, " ", "TimeFold")
      F.ruler:text(x0 + 1, 0, util.fit(s.label, math.max(1, s.cells - 1)), "TimeFold")
    end
  end
end

--- Each time fold: one narrow column with its name and its bars, on the
--- ruler and down the parts (paw/folds.tl), and the cursor on it. Over
--- the rows that the painter of the kernel drew, the kernel draws them.
local function draw_time_folds(F: Frame)
  local L, cursor = F.L, paw.cursor
  time_folds_ruler(F)
  for _, s in ipairs(F.spans) do
    local x0 = F.ax:x_of(s.from)
    if F.kernel_band and x0 < L.tw and x0 + s.cells > 0 then
      for _, band in ipairs({{L.ruler_rows, F.kernel_band[1]}, {F.kernel_band[2], L.master.y}}) do
        if band[2] > band[1] then
          F.lanes:fill(x0, band[1], s.cells, band[2] - band[1], " ", "TimeFoldBody")
        end
      end
    elseif x0 < L.tw and x0 + s.cells > 0 then
      local label = util.fit(s.label, math.max(1, s.cells - 1))
      F.lanes:fill(x0, L.ruler_rows, s.cells, L.master.y - L.ruler_rows, " ", "TimeFoldBody")
      for _, row in ipairs(L.rows) do
        if row.kind == "part" then
          F.lanes:text(x0 + 1, row.y, label, "TimeFold")
        end
      end
      if cursor.beat >= s.from - 1e-9 and cursor.beat < s.to - 1e-9 and not songmaster.is(F.cursor_part) then
        for _, row in ipairs(L.rows) do
          if row.kind == "part" and row.id == F.cursor_part then
            F.lanes:fill(x0, row.y, s.cells, 1, nil, fold_cursor_style())
          end
        end
      end
    end
  end
end

--- The top edge of a closed block fold, `width` cells wide: `╭▸`, its
--- name, its bars and its parts, then `─` to its end. Where it does not
--- fit, the parts go first (their names, then how many), then the bars;
--- the name stays. A name made of the parts (the default, `Piano, Pad
--- 9-24`) does not name them again.
local function block_top(f: FoldsModule.Fold, width: integer): string
  local g = draw.g
  local head = g.tl .. g.closed .. " "
  local sep = " " .. g.dot .. " "
  local name = paw.folds.name(f)
  local n = paw.folds.bars(f)
  local bars = n .. (n == 1 and " bar" or " bars")
  local names = paw.folds.part_names(f)
  local choices: {string} = {}
  if name:sub(1, #names) ~= names then
    local count = paw.folds.count(f)
    choices[#choices + 1] = name .. sep .. bars .. sep .. names
    choices[#choices + 1] = name .. sep .. bars .. sep .. count .. (count == 1 and " part" or " parts")
  end
  choices[#choices + 1] = name .. sep .. bars
  for _, text in ipairs(choices) do
    local line = head .. text .. " "
    local used = api.str_width(line)
    if used <= width then
      return line .. g.h:rep(width - used)
    end
  end
  return util.fit(head .. name, width)
end

--- Each closed block fold: a frame over the rows of its parts and its
--- time (paw/folds.tl). The top edge has its name, its bars and its
--- parts; each part has a line of overview `━` where it has clips; the
--- bottom edge has the keys, when the block is more than one part high.
--- The other parts show that time as usual. The cursor on the block
--- marks its top edge: the block is one row and one step for the cursor.
local function draw_block_folds(F: Frame)
  if F.kernel_band then
    return
  end
  local L, g, ax = F.L, draw.g, F.ax
  for _, f in ipairs(paw.folds.blocks()) do
    local x0 = math.max(0, ax:x_of(f.from))
    local x1 = math.min(L.tw, ax:x_of(f.to))
    if x1 > x0 then
      local member: {integer: boolean} = {}
      for _, id in ipairs(f.parts) do
        member[id] = true
      end
      -- Its rows, and the line of overview of each of its parts: the
      -- first line of the part's row, or the next one under the top edge.
      local top, bottom: integer, integer
      local lines: {integer: integer} = {}
      for _, row in ipairs(L.rows) do
        if member[row.id] then
          blank(F.lanes, x0, row.y, x1 - x0, row.h, "TimeFoldBody")
          top = top or row.y
          bottom = row.y + row.h - 1
          if row.kind == "part" then
            local y = row.y == top and row.y + 1 or row.y
            if y < row.y + row.h then
              lines[y] = row.id
            end
          end
        end
      end
      if top then
        local inner = x0 + 1
        for y, id in pairs(lines) do
          local spans = clip_columns(ax, id, x1, f.from, f.to)
          for _, span in ipairs(spans) do
            span[1] = math.max(span[1], inner)
          end
          overview(F.lanes, y, spans, "TimeFoldBody")
        end
        for y = top + 1, bottom do
          F.lanes:text(x0, y, g.v, "TimeFold")
        end
        F.lanes:text(x0, top, block_top(f, x1 - x0), "TimeFold")
        if bottom > top and not lines[bottom] then
          local hint = #f.parts > 1 and (" za opens " .. g.dot .. " znn enters ") or ""
          local edge = g.bl .. g.h .. hint
          if api.str_width(edge) > x1 - x0 then
            edge = g.bl .. g.h
          end
          F.lanes:text(x0, bottom, edge .. g.h:rep(math.max(0, x1 - x0 - api.str_width(edge))), "TimeFold")
        end
        local beat = F.cursor_beat
        local here = beat and beat >= f.from - 1e-9 and beat < f.to - 1e-9
        if here and member[F.cursor_part] then
          F.lanes:fill(x0, top, x1 - x0, 1, nil, fold_cursor_style())
        end
      end
    end
  end
end

--- Under the last part: the welcome of a new project, or, with room left,
--- how to add a part (a button in a window, which a click opens the kinds
--- of part from).
local function draw_below(F: Frame)
  local L = F.L
  local mst = L.master
  if #L.parts == 0 then
    local page = F.buf:sub(0, L.ruler_rows, F.buf.width, mst.y - L.ruler_rows)
    local offered = (require("paw.autosave") as AutosaveModule).offered
    if offered then
      not_opened(page, offered)
    else
      welcome(page)
    end
  elseif mst.y - L.used >= 2 then
    local wide = F.headers.width + 1 >= 16
    F.headers:text(wide and 4 or 2, L.used, "o", "EmptyKey")
    local at = wide and 6 or 4
    local button: contracts.ButtonMark = {
      text = "new part",
      words = "New part",
      icon = "plus",
      style = "Empty",
      quiet = true,
      label = "new part",
    }
    F.headers:mark("button", at, L.used, math.max(9, math.min(13, (F.headers.width + 1) - 1 - at)), 1, button)
  end
end

--- The line under the master that names the parts left out of the project.
--- It stays while a part is left out.
local function draw_notice(F: Frame)
  if F.L.notice then
    local y = F.buf.height - 1
    F.buf:fill(0, y, F.buf.width, 1, " ", "Warn")
    F.buf:text(1, y, "! " .. F.L.notice, "Warn")
  end
end

--- The master part, pinned to the bottom, with its level on both sides.
--- The cursor reaches it with `j` from the last part, and `/master`.
--- Beside it, its automation when it has some; else nothing.
local function draw_master(self: Arrange, F: Frame)
  local mst, ax = F.L.master, F.ax
  local master_id = songmaster.id()
  if mst.h == 0 then
    return
  end
  local on_master = F.cursor_part == master_id
  local painted = F.master_painted
  if painted then
    heads.kernel_hits(master_id, F.map, painted.hits, self.head_hits)
    return
  end
  local master = api.part_get(master_id)
  add_hits(
    self,
    heads.draw(
      {
        buf = F.headers,
        y = mst.y,
        h = mst.h,
        id = master_id,
        input = master.input ~= nil,
        colour = draw.part_colour(master),
        part = master,
        selected = on_master,
        hue = draw.part_hue(master),
        x = F.headers_x,
        map = F.map,
      }
    )
  )
  if on_master and F.cursor_beat then
    local x, cw, style = cursor_cells(ax, F.cursor_beat)
    F.lanes:fill(x, mst.y, cw, 1, nil, style)
  end
  for _, l in ipairs(api.lane_list(master_id)) do
    if l.target == "volume" and l.point_count > 0 then
      curve(
        F.lanes,
        0,
        mst.y,
        F.L.tw,
        mst.h,
        lane_sampler(l.id, ax, nil, nil, nil),
        {
          style = l.enabled and "Automation" or "Faint",
          color = draw.part_colour(master),
          enabled = l.enabled,
          axis = ax,
        }
      )
    end
  end
end

--- What extensions draw on the timeline (`view.layers`), in name order.
--- A layer that fails says so on the ruler.
local function draw_layers(self: Arrange, F: Frame)
  local names: {string} = {}
  for name in pairs(self.layers) do
    names[#names + 1] = name
  end
  if #names == 0 then
    return
  end
  table.sort(names)
  local L = F.L
  local layer: contracts.ArrangeLayer = {
    ruler = F.ruler,
    lanes = F.buf:sub(L.hw, L.ruler_rows, L.tw, L.master.y - L.ruler_rows),
    x = function(beat: number): integer return F.ax:x_of(beat) end,
    axis = F.ax,
    scroll = self.scroll,
    zoom = F.ax.zoom,
    span = F.span,
    top = self.top,
    rows = #L.rows,
    th = L.th,
  }
  for _, name in ipairs(names) do
    local ok, err = pcall(self.layers[name] as Layer, self, layer) as (boolean, string)
    if not ok then
      F.ruler:text(0, 0, util.fit(name .. ": " .. tostring(err), L.tw), "Error")
    end
  end
end

--- The playhead: a mark on the ruler and a thin line on the beat's left
--- edge. Over a clip's body or a lane's curve it shades its column and
--- keeps what the cells show, so that the notes, the sound or the points
--- under it stay in view: a clip shows all of its time, its first cell
--- too. Its cap keeps off a label of the ruler: where one of the label's
--- cells is its column, the label stays and takes the cap's style. A window
--- moves it as the song plays, and so does a terminal, which asks for the
--- spans at the column it moves it to.
local function draw_playhead(self: Arrange, F: Frame)
  local L, t = F.L, F.t
  local ruler = self.geometry.ruler
  -- The spans of the column the playhead was at last: a live frame asks
  -- again for the same column until the playhead moves on.
  local last_px: integer
  local last_spans: {contracts.PlayheadSpan}
  --- Whether a label of the ruler takes the column `px`. The sign of a mark
  --- takes the mark's own column, and its label the cells after it.
  local function label_takes(px: integer): boolean
    for _, span in ipairs(paw.ruler.label_spans(ruler, 0)) do
      if px >= span[1] and px < span[2] then
        return true
      end
    end
    return false
  end
  local function spans_at(px: integer): {contracts.PlayheadSpan}
    if px == last_px then
      return last_spans
    end
    local spans: {contracts.PlayheadSpan} = {}
    local cap, cap_style = draw.playhead_cap()
    if label_takes(px) then
      spans[#spans + 1] = {0, 1, cap_style, false}
    else
      spans[#spans + 1] = {0, 1, cap_style, cap}
    end
    for _, row in ipairs(L.rows) do
      local on_clip, on_name = false, false
      for _, s in ipairs(F.covered[row] or NONE) do
        if px >= s[1] and px < s[2] then
          on_clip = true
        end
      end
      for _, s in ipairs(F.names_of[row] or NONE) do
        if px >= s[1] and px < s[2] then
          on_name = true
        end
      end
      if on_name then
        -- A take's name keeps its letter, in the playhead's colour.
        spans[#spans + 1] = {row.y, 1, "PlayheadClip", false}
      elseif row.kind == "lane" then
        spans[#spans + 1] = {row.y, row.h, "PlayheadShade", false}
      elseif on_clip then
        -- Under the clip's name only, so the name row reads unbroken: a
        -- shade that keeps the notes or the waveform of the column.
        local skip = row.h > 1 and 1 or 0
        spans[#spans + 1] = {row.y + skip, row.h - skip, "PlayheadShade", false}
      else
        spans[#spans + 1] = {row.y, row.h, "Playhead"}
      end
    end
    last_px, last_spans = px, spans
    return spans
  end
  -- Over a folded span the playhead waits on its column, then goes on after it.
  local jumps: {{number, number, number}}
  local ax = F.ax
  if #F.spans > 0 then
    jumps = {}
    for i, s in ipairs(F.spans) do
      jumps[i] = {paw.time.song_beat(s.from), paw.time.song_beat(s.to), ax:beats(s.cells)}
    end
  end
  -- A beat of the window is this many of the song's: 1, or another
  -- number in a subproject with a tempo of its own.
  local rate = paw.time.song_beat(self.scroll + 1) - paw.time.song_beat(self.scroll)
  local playhead: contracts.PlayheadMark = {
    at = t.position,
    -- In the song's beats, as the playhead is.
    from = paw.time.song_beat(ax.left),
    jumps = jumps,
    per = ax.zoom / rate,
    lo = 0,
    hi = 1e12,
    spans = spans_at(ax:x_of(F.here(t.position))),
    spans_at = spans_at,
    cap = false,
    recording = t.recording or nil,
    bind = "position",
  }
  F.buf:mark("playhead", L.hw, 0, L.tw, L.master.y, playhead)
end

--- What goes last over a window whose rows the painter of the kernel
--- drew: the ranges of whole parts over the heads, and the playhead, which
--- the kernel moves as the song plays. Its cap keeps off the labels of
--- the ruler, as in `draw_playhead`.
local function kernel_over(self: Arrange, F: Frame)
  local labels = paw.ruler.label_spans(self.geometry.ruler, 0)
  self.kernel_follows = true
  paw.ui.kernel_live(api.arrange_over(F.window, labels, paw.opt.follow, paw.ui.live_drawing()))
end

--- With lanes open, the counts at the left count lane rows in normal mode
--- and parts after an operator (`counted_lines`).
function view:operator_shown(): boolean
  return paw.lanes.any_open()
end

--- Whether the window of `F` can draw a move of the cursor alone on its
--- cells: the kernel paints its rows and the folds over them, no layer
--- changes what a row shows, and the mode is normal.
local function moves_alone(self: Arrange, F: Frame): boolean
  return F.kernel_band and not layered(self) and paw.keymap.mode == "n"
end

--- Whether the rows of the window stay where the last whole frame put
--- them with the cursor where it is now: the row of the cursor is in view
--- and the window does not scroll down or up.
local function rows_stay(self: Arrange, F: Frame): boolean
  local L = F.L
  if L.simple then
    local index = paw.cursor.row() or 1
    local fit = math.max(1, math.max(1, L.master.y - L.ruler_rows) // L.th)
    if index < self.top or index >= self.top + fit then
      return false
    end
    self.seen_index = index
    return true
  end
  local top = self.top
  local rows = self:rows_with_lanes(L.parts, L.th, L.ruler_rows, L.master.y - L.ruler_rows, paw.cursor.row() or 1)
  return self.top == top and #rows == #L.rows
end

function view:render(buf: Buf, ctx: contracts.RenderContext)
  self.focused = ctx.focused ~= false
  local w, h = buf.width, buf.height
  local zoom = paw.opt.zoom
  local L = self:layout(w, h, ctx)
  local hw, tw = L.hw, L.tw
  -- The window's time folds: the map of its beats to its columns, and
  -- the folds as plain data, for the rows that the terminal keeps.
  local spans = paw.folds.time_spans()
  local fold_ground: {{number}} = {}
  for i, s in ipairs(spans) do
    fold_ground[i] = {s.from, s.to, s.cells}
  end
  self.fold_ground = fold_ground
  local F: Frame = {
    buf = buf,
    L = L,
    span = axis.new(self.scroll, zoom):beats(tw),
    t = paw.ui.transport(),
    -- In a subproject, a beat of the song (the playhead's) is `here(beat)`
    -- in the window's time (paw.time).
    here = paw.time.local_beat,
    spans = spans,
    cursor_part = paw.cursor.part_id(),
    cursor_lane = paw.cursor.lane_id(),
    cursor_take = paw.cursor.take(),
    cursor_source = paw.cursor.source(),
    song_beat = paw.cursor.beat,
    cursor_beat = paw.scope.cursor_beat(ctx.win),
    map = paw.groups.row_map(),
    window = ctx.win and ctx.win.id,
    timebound = ctx.win and ctx.win.opts and ctx.win.opts.timebind and true or false,
  }
  follow(self, F, ctx.follower)
  -- In a scope with time, the view starts no earlier than the bar it starts in.
  local scope_from, scope_to = paw.scope.span()
  self.scroll = math.max(scope_from and paw.time.bar_floor(scope_from) or 0, self.scroll)
  -- The window's axis, at the scroll it has now: every row draws on it.
  local ax = axis.new(self.scroll, zoom, spans)
  self.axis, F.ax = ax, ax
  self.geometry = {hw = hw, th = L.th, rows = #L.rows, zoom = zoom, span = F.span, layout = L, axis = ax}
  -- The beat at the right edge of the timeline.
  F.last = ax:beat_of(tw)
  -- What this window shows, in the song's beats, comes first: the chord
  -- reading there, and the bakes of the stretched clips there.
  local origin = paw.time.origin()
  local shown = {0}
  for _, row in ipairs(L.rows) do
    if row.kind == "part" then
      shown[#shown + 1] = row.id
    end
  end
  derived.visible(ctx.win and tostring(ctx.win.id) or "arrange", self.scroll + origin, F.last + origin, shown)

  -- All of it takes the pointer, in both frontends (paw/views/arrange_mouse.tl).
  buf:hit(0, 0, w, h, {kind = "arrange"})
  -- The rule between the headers and the timeline, from top to bottom.
  buf:fill(hw - 1, 0, 1, h, draw.g.rule, "Rule")
  -- The part column at the left, then the headers. The heads give their
  -- hits for the pointer in the view's columns.
  local cw = L.column.width
  self.head_hits = {}
  local column = cw > 0 and buf:sub(0, 0, cw, h) or nil
  F.headers, F.lanes = buf:sub(cw, 0, hw - 1 - cw, h), buf:sub(hw, 0, tw, h)
  F.headers_x = cw
  buf:fill(0, 0, hw - 1, h, " ", "PartHeader")
  draw_ruler(self, F)
  draw_rows(self, F)
  if column then
    self:draw_column(column, L, F.cursor_part, F.cursor_lane, F.cursor_take)
  end
  draw_selection(F)
  draw_scope_edges(F, scope_from, scope_to)
  draw_time_folds(F)
  draw_block_folds(F)
  draw_below(F)
  draw_master(self, F)
  draw_notice(F)
  if L.rows[1] then
    time_marks(F.lanes, F.ax, L.rows[1].y, L.master.y)
  end
  frame_marks = {clips = {}, parts = {}, times = {}}
  heads.part_marks = {}
  draw_layers(self, F)
  self.kernel_follows = false
  if F.kernel_band then
    kernel_over(self, F)
  else
    draw_playhead(self, F)
  end
  self.moves = moves_alone(self, F) and F or nil
end

--- Give the heads that Lua drew for the painter the hits of the state of
--- their rows after a move of the cursor alone.
local function moved_hits(self: Arrange, F: Frame)
  local old: {heads.Hit: boolean} = {}
  for _, hit in ipairs(F.lua_hits or {}) do
    old[hit] = true
  end
  local hits: {heads.Hit} = {}
  for _, hit in ipairs(self.head_hits) do
    if not old[hit] then
      hits[#hits + 1] = hit
    end
  end
  F.lua_hits = heads.kernel_moved_hits(F.window, F.headers_x, head_rows(F))
  for _, hit in ipairs(F.lua_hits) do
    hits[#hits + 1] = hit
  end
  self.head_hits = hits
end

--- Put the frame `F` of the last whole frame at the scroll and the zoom
--- of the window now, which a frame of the kernel changed with no call
--- into Lua (a scroll or a zoom with a key).
local function rescrolled(self: Arrange, F: Frame)
  local L = F.L
  local ax = axis_of(self)
  self.axis, F.ax = ax, ax
  F.last = ax:beat_of(L.tw)
  F.span = ax:beats(L.tw)
  self.geometry.axis, self.geometry.zoom, self.geometry.span = ax, ax.zoom, F.span
  L.time.axis, L.time.left, L.time.right = ax, ax.scroll, F.last
end

--- Draw a move of the cursor alone on the frame drawn last
--- (`contracts.View.moved`): the window bar and the ruler, the part
--- column, and the rows that the kernel paints, with the cursor where it
--- is now. False when the window must be drawn whole: the cursor left the
--- parts that the window shows, the window scrolls, or the window draws
--- something that a move alone cannot.
function view:moved(buf: Buf, ctx: contracts.RenderContext): boolean
  local F = self.moves
  self.moves = nil
  self.focused = ctx.focused ~= false
  local win = ctx.win and ctx.win.id
  if not F or F.buf ~= buf or F.window ~= win or self.comp or not moves_alone(self, F) then
    return false
  end
  local L = F.L
  if F.ax.scroll ~= self.scroll or F.ax.zoom ~= paw.opt.zoom then
    if #F.spans > 0 then
      return false
    end
    rescrolled(self, F)
  end
  if not rows_stay(self, F) then
    return false
  end
  F.t = paw.ui.transport()
  F.cursor_part, F.song_beat = paw.cursor.part_id(), paw.cursor.beat
  F.cursor_lane, F.cursor_take, F.cursor_source = paw.cursor.lane_id(), paw.cursor.take(), paw.cursor.source()
  if F.cursor_take and selections.get() then
    return false
  end
  F.cursor_beat = paw.scope.cursor_beat(ctx.win)
  local scroll = self.scroll
  follow(self, F, ctx.follower)
  if self.scroll ~= scroll then
    return false
  end
  L.time.cursor = F.cursor_beat
  self.geometry.ruler = paw.ruler.compose(L.places, L.time, L.tw, "arrange", F.window or 0)
  paint_ruler(F, self.geometry.ruler)
  draw_scope_edges(F, paw.scope.span())
  time_folds_ruler(F)
  local cw = L.column.width
  if cw > 0 then
    local column = buf:sub(0, 0, cw, buf.height)
    for _, row in ipairs(L.rows) do
      blank(column, 0, row.y, cw, row.h, "PartHeader")
    end
    self:draw_column(column, L, F.cursor_part, F.cursor_lane, F.cursor_take)
  end
  local cursor = cursor_cell_of(F.ax, F.cursor_beat)
  local clip = paw.cursor.clip()
  local painted = api.arrange_moved(
    F.window,
    {
      cursor = cursor,
      cursor_part = F.cursor_part,
      cursor_clip = clip and clip.id,
      cursor_lane = F.cursor_lane,
      cursor_take = F.cursor_take,
      cursor_source = F.cursor_source,
      cursor_beat = F.song_beat,
    }
  )
  if painted.declined then
    return false
  end
  local caret = painted.caret
  self.caret = caret and {x = caret.x, y = caret.y, w = caret.w, h = caret.h}
  moved_hits(self, F)
  self.moves = F
  return true
end

-- Scrolling ---------------------------------------------------------------------------

--- Scroll so that the cursor is in the middle of the timeline.
function view:center()
  local g = self.geometry
  if not g then
    return
  end
  local ax = axis_of(self)
  self.scroll = math.max(0, ax:unview(ax:view(paw.cursor.beat) - span_of(self) / 2))
  api.ui_redraw()
end

--- Scroll so that the cursor is at the left margin (`paw.opt.jumpmargin`)
--- or, with `right`, at the right edge of the timeline.
function view:place(right?: boolean)
  local g = self.geometry
  if not g then
    return
  end
  local ax = axis_of(self)
  local at = right and span_of(self) - ax:beats(1) or ax:beats(paw.opt.jumpmargin)
  self.scroll = math.max(0, ax:unview(ax:view(paw.cursor.beat) - at))
  api.ui_redraw()
end

--- Scroll by bars without moving the cursor.
function view:scroll_by(bars: number)
  self.scroll = math.max(0, self.scroll + bars * paw.time.bar(self.scroll))
  -- A time fold is one step: the scroll does not stop inside one.
  for _, s in ipairs(axis_of(self).spans) do
    if self.scroll > s.from and self.scroll < s.to then
      self.scroll = bars > 0 and s.to or s.from
    end
  end
  api.ui_redraw()
end

view.timed = true
-- What modal editing works on: rows are positions in the part list.
view.grid = {
  get = function(): number, number return paw.cursor.row() or 1, paw.cursor.beat end,
  set = function(row: number, col: number)
    local list = paw.groups.rows()
    local id = list[math.floor(util.clamp(row, 1, #list))]
    -- The row after the last part is the master's.
    if row > #list and paw.cursor.master_reachable() then
      id = songmaster.id()
    end
    -- Staying on the same part keeps the cursor on the lane row it is on.
    if #list > 0 and id ~= paw.cursor.part_id() then
      paw.cursor.set_part(id)
    end
    paw.cursor.set_beat(col)
  end,
  step = function(): number return timegrid.step() end,
  cell = function(col: number): number local _, to = motion.cell(timegrid.tick(col)); return timegrid.beat(to) end,
  offset = function(): integer return motion.offset() end,
  label = function(): string return timegrid.label(nil, paw.cursor.tick) end,
  -- A mark stays with its part when parts are moved around.
  mark = function(): contracts.GridMark return {part = paw.cursor.part_id(), beat = paw.cursor.beat} end,
  time = true,
  part = function(): integer return paw.cursor.part_id() end,
  jump = function(pos: contracts.GridMark)
    if pos.part and pcall(api.part_get, pos.part) then
      paw.cursor.set_part(pos.part)
    end
    paw.cursor.set_beat(pos.beat)
  end,
  -- Clips by name where they start, and parts by name at the cursor's beat.
  search = function(text: string): {contracts.GridHit}
    local wanted = text:lower()
    local hits: {contracts.GridHit} = {}
    local opened: {string} = {}
    for _, id in ipairs(api.part_list()) do
      if part_name(id, "name"):lower():find(wanted, 1, true) then
        local group = paw.groups.of(id)
        while group do
          if paw.groups.folded(group) then
            paw.groups.fold(group, false)
            opened[#opened + 1] = part_name(group, "name")
          end
          group = paw.groups.of(group)
        end
      end
    end
    if #opened > 0 then
      paw.notify("opened the fold of " .. table.concat(opened, ", ") .. " to show what matches")
    end
    local rows = paw.groups.rows()
    for _, hit in ipairs(api.name_find(rows, text)) do
      hits[#hits + 1] = {row = hit.row, col = hit.start or paw.cursor.beat}
    end
    if part_name(songmaster.id(), "name"):lower():find(wanted, 1, true) then
      hits[#hits + 1] = {row = #rows + 1, col = paw.cursor.beat}
    end
    return hits
  end,
}

-- Its ruler is its first row: a graphical frontend shows it with no title
-- of its own over it (paw/panes.tl).
view.titled = true
-- What moves on its own as the song plays: the playhead and the meters. A
-- frontend that paints them with the live values needs no new scene for
-- them, but for when the view must scroll to follow the playhead.
view.live_roles = {"playhead", "hmeter", "recording"}

--- Whether the view must be drawn again although its live roles move on
--- their own: the playhead it follows has left the time it shows.
function view:moving(): boolean
  local span = span_of(self)
  if not (span and paw.opt.follow) then
    return false
  end
  -- Asked on each frame of what moves: the playhead alone, not the transport's table.
  local now = paw.ui.live_values()
  local playing, at = now.playing, now.position
  local position = paw.time.local_beat(at)
  local ax = axis_of(self)
  return playing and (position < self.scroll or ax:view(position) - ax.left >= span)
end

--- Whether the kernel follows the playhead in each window of the view on
--- the screen: it drew the playhead of each, and draws the screen whole
--- when the playhead leaves the time of one.
function view:kernel_moving(): boolean
  for _, win in ipairs(paw.layout.windows(paw.ui.layout)) do
    if win.view == "arrange" and not (paw.ui.instance_of(win) as Arrange).kernel_follows then
      return false
    end
  end
  return true
end

paw.ui.view("arrange", view)
--- A clip as a member of a selection of clips, by its id.
local function clip_of(ref: contracts.ObjectRef): types.Clip
  local ok, c = pcall(api.clip_get, ref.id)
  return ok and c as types.Clip or nil
end

selections.kind(
  "clip",
  {
    view = "arrange",
    noun = "clip",
    plural = "clips",
    at = function(): contracts.ObjectRef
      if paw.cursor.lane_id() then
        return nil
      end
      local c = paw.cursor.clip()
      return c and {kind = "clip", id = c.id, owner = api.clip_get(c.id).part}
    end,
    regions = function(refs: {contracts.ObjectRef}): {contracts.Region}
      local rows: {integer: integer} = {}
      for i, id in ipairs(paw.groups.rows()) do
        rows[id] = i
      end
      local out: {contracts.Region} = {}
      for i, ref in ipairs(refs) do
        local c = clip_of(ref)
        local row = c and rows[c.part]
        if row then
          out[i] = {
            view = "arrange", kind = "char", r0 = row, r1 = row, c0 = c.start, c1 = c.start + c.length, made = "object"
          }
        end
      end
      return out
    end,
    inside = function(region: contracts.Region): {contracts.ObjectRef}
      local rows = paw.groups.rows()
      local any_time = region.kind == "line" or not region.c0
      local out: {contracts.ObjectRef} = {}
      for row = math.floor(math.min(region.r0, region.r1)), math.floor(math.max(region.r0, region.r1)) do
        local part = rows[row]
        for _, c in ipairs(part and api.clip_list(part) or {}) do
          if any_time or (c.start >= region.c0 - 1e-9 and c.start < region.c1 - 1e-9) then
            out[#out + 1] = {kind = "clip", id = c.id, owner = part}
          end
        end
      end
      return out
    end,
    holds = "note",
    name = function(ref: contracts.ObjectRef): string
      local c = clip_of(ref)
      return c and c.name ~= "" and c.name or "the clip"
    end,
    go = function(ref: contracts.ObjectRef)
      local c = clip_of(ref)
      if c then
        paw.cursor.set_part(c.part)
        paw.cursor.set_beat(c.start)
      end
    end,
  }
)

return Arrange
