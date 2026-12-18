local api = require("paw.api")
local util = require("paw.util")
local options = require("paw.options")
local type axis = require("paw.axis")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type types = require("paw.types")
local draw = require("paw.draw")

local type Buf = contracts.Buf
local type Window = contracts.Window
local type Lane = contracts.EditorLane
local type Lanes = contracts.EditorLanes
local type Portion = contracts.NotePortion

--- What a kind of lane draws with: the lane's cells (`buf`, right of the
--- column of names), the lane and its place in the window (`index`),
--- whether it has the keys (`focused`), the clip and every clip edited
--- with it (`portions`), the clip as plain data, read once for each frame
--- (`info`: a read of it costs a scan of its moves), the time axis of the
--- editor in the clip's beats (`axis`, `from` and `to` the beats that
--- show), `x(beat)` the column of a beat of the clip, the size, the
--- cursor's beat, the note under the cursor (`under_note`, its place
--- `under_place` in `under_portion`), the colors of the part and the lines
--- of the ruler.
--- `chosen` holds the notes chosen in the editor (nil when none), and
--- `pitch` keeps the lanes of notes to the notes of one pitch (nil: all).
--- `played(portion)` gives the changes that the modifier stack makes in
--- what a portion plays (`paw.api.clip_plays`), in the beats of the clip;
--- nil when the editor shows no result of the stack.
local record Context
  buf: Buf
  lane: Lane
  index: integer
  focused: boolean
  clip: objects.Clip
  info: types.Clip
  portions: {Portion}
  axis: axis.Axis
  x: function(beat: number): integer
  from: number
  to: number
  width: integer
  rows: integer
  cursor: number
  under_note: types.Note
  under_place: integer
  under_portion: Portion
  hue: draw.Hue
  lines: {draw.RulerLine}
  chosen: {types.Note}
  pitch: integer
  played: function(portion: Portion): {types.RollChange}
end

--- A kind of lane. `label` names a lane in full and `short` in its column
--- of names. `choices` gives the lanes of the kind that the picker lists
--- (one lane with no number when nil), and `used` the lanes of the kind
--- that a clip has data for. `choices` takes the clip of the editor: the
--- lanes of a parameter are the parameters of the devices of its part.
--- `draw` draws a lane and gives the text at the right of its first row.
--- A kind can describe its lane in place of `draw`, and the painter of the
--- kernel then draws it: `along` gives what the lane shows along its time
--- (its marks and a level in each column), and `here` gives what it shows
--- of the cursor (the text at the right, a line of texts, the mark that is
--- lit, a cell). A move of the cursor asks only `here` again.
--- `describe` gives what `K` says in the lane.
--- `curve` gives the address of the curve that the lane shows
--- (`paw.curves`), for the keys of the curve editor, or nil when it shows
--- none now. `scope` names the keys of the lane while it has the focus;
--- a lane with a curve has the keys of the curve editor after them.
--- `picture` keeps the pixels of a lane whose cells the kernel draws, and
--- gives false where the screen shows none (nil for a lane of cells only).
--- `over` is "note" for a lane that shows the data of one note, the note
--- at the cursor (a note lane), and nil for a lane of the clip.
--- `before` names a kind that the lanes of this kind go before among the
--- lanes that a clip shows first (`defaults`); they go after the kinds
--- defined before them when nil.
local record Kind
  name: string
  label: function(lane: Lane): string
  short: function(lane: Lane): string
  choices: function(clip: objects.Clip): {Lane}
  used: function(clip: objects.Clip): {Lane}
  draw: function(ctx: Context): string
  along: function(ctx: Context): types.RollLaneAlong
  here: function(ctx: Context): types.RollLaneHere
  picture: function(ctx: Context): boolean
  describe: function(lane: Lane, clip: objects.Clip): contracts.Description
  curve: function(lane: Lane, clip: objects.Clip): string
  scope: string
  over: string
  before: string
end

--- What a press on a lane finds (`buf:hit`): the lane's place among the
--- lanes that show.
local record Hit is contracts.HitAction
  lane: integer
end

--- What `paint` draws the lanes of a window with: where each lane shows
--- (`placed`), the first row of the lanes in the editor's buffer (`top`),
--- the width of the column of names (`names`), the lane that has the keys
--- (`focus`, 0 for none), whether the editor has the keys (`focused`), and
--- the fields that each lane's `Context` shares (`shared`: the clip, the
--- axis, the cursor, the colors).
local record Frame
  placed: {Placed}
  top: integer
  names: integer
  focus: integer
  focused: boolean
  shared: Context
end

--- Where a lane shows in a window: its place in the set, its first row and its rows.
local record Placed
  index: integer
  lane: Lane
  top: integer
  rows: integer
end

--- `paw.editor.lanes`: the lanes of an editor of a clip, under its rows
--- and on its time axis. A lane shows one kind of data of the clip: how
--- hard each note plays, a controller, the pitch wheel, the takes. Each
--- kind is defined once (`define`). Each window of an editor keeps its own
--- set of lanes, their heights and the lane that has the keys
--- (`win.lanes`). The set is window state: `screen.json` keeps it, and a
--- change of it is never an undo step. A window with no set of its own
--- shows the lanes that its clip uses.
local record M
  type Context = Context
  type Kind = Kind
  type Placed = Placed
  type Hit = Hit
  type Frame = Frame
end

local kinds: {string: Kind} = {}
local order: {string} = {}

--- Define a kind of lane, or define it again.
function M.define(kind: Kind)
  if not kinds[kind.name] then
    local at = #order + 1
    for i, name in ipairs(order) do
      if name == kind.before then
        at = i
        break
      end
    end
    table.insert(order, at, kind.name)
  end
  kinds[kind.name] = kind
end

--- The kind `name`, or nil.
function M.kind(name: string): Kind
  return kinds[name]
end

--- The name of a lane in full: "Velocity", "CC 74 Cutoff".
function M.label(lane: Lane): string
  local kind = kinds[lane.kind]
  return kind and kind.label(lane) or lane.kind
end

--- The name of a lane in its column of names: "vel", "cc74".
function M.short(lane: Lane): string
  local kind = kinds[lane.kind]
  return kind and kind.short(lane) or lane.kind
end

local function same(a: Lane, b: Lane): boolean
  return a.kind == b.kind and a.number == b.number and a.param == b.param
end

--- A text that names a lane and no other: its kind, its number and its parameter.
function M.id(lane: Lane): string
  return lane.kind .. ":" .. tostring(lane.number) .. ":" .. (lane.param or "")
end

--- The lanes of the kind `name` that the picker lists for `clip`: one
--- lane with no number when the kind gives no choices.
local function choices_of(name: string, clip: objects.Clip): {Lane}
  local kind = kinds[name]
  return kind.choices and kind.choices(clip) or {{kind = name}}
end

--- Every lane the picker lists for `clip`, kind by kind in the order they
--- were defined.
function M.choices(clip: objects.Clip): {Lane}
  local out: {Lane} = {}
  for _, name in ipairs(order) do
    for _, lane in ipairs(choices_of(name, clip)) do
      out[#out + 1] = lane
    end
  end
  return out
end

--- The lanes that a window shows for `clip` when it has no set of its own:
--- the lanes that each kind finds in the clip.
function M.defaults(clip: objects.Clip): {Lane}
  local out: {Lane} = {}
  for _, name in ipairs(order) do
    local kind = kinds[name]
    if kind.used and clip then
      for _, lane in ipairs(kind.used(clip)) do
        out[#out + 1] = {kind = lane.kind, number = lane.number, param = lane.param}
      end
    end
  end
  return out
end

--- The lanes of a window. A window that has none, or whose lanes came
--- from another clip and were not changed since, takes the defaults of
--- `clip`.
function M.of(win: Window, clip: objects.Clip): Lanes
  local state = win.lanes
  local id = clip and clip.id
  if not state or (not state.custom and state.clip ~= id) then
    state = {list = M.defaults(clip), focus = 0, clip = id}
    win.lanes = state
  end
  return state
end

--- The place of a lane in `state`, or nil.
function M.find(state: Lanes, lane: Lane): integer
  for i, l in ipairs(state.list) do
    if same(l, lane) then
      return i
    end
  end
  return nil
end

--- The lane of the kind of the lane at `index` that is `by` places after it
--- (before it when negative) among the choices of the kind for `clip`.
--- The lanes that the set shows are left out. Gives nil when the kind has
--- no other lane.
function M.next_of(state: Lanes, index: integer, clip: objects.Clip, by: integer): Lane
  local now = state.list[index]
  if not now or not kinds[now.kind] then
    return nil
  end
  local list: {Lane} = {}
  local at: integer
  for _, lane in ipairs(choices_of(now.kind, clip)) do
    if same(lane, now) then
      at = #list + 1
      list[at] = lane
    elseif not M.find(state, lane) then
      list[#list + 1] = lane
    end
  end
  if not at then
    return list[by > 0 and 1 or #list]
  end
  if #list < 2 then
    return nil
  end
  return list[(at - 1 + by) % #list + 1]
end

--- The lane that has the keys, and its place, or nil when the rows of the
--- editor have them.
function M.focused(state: Lanes): Lane, integer
  local i = state and state.focus or 0
  local lane = state and state.list[i]
  if lane then
    return lane, i
  end
  return nil
end

--- Give the keys to the lane at `index`, or to the rows of the editor with 0.
function M.focus(state: Lanes, index: integer)
  state.focus = state.list[index] and index or 0
  api.ui_redraw()
end

--- Move the focus `by` lanes down (up when negative). Gives false when no
--- lane is there: the focus stays.
function M.step(state: Lanes, by: integer): boolean
  local to = (state.focus or 0) + by
  if to < 0 or to > #state.list then
    return false
  end
  M.focus(state, to)
  return true
end

--- Add `lane` at the end of the set, or find it there. Gives its place
--- and whether it was new.
function M.add(state: Lanes, lane: Lane): integer, boolean
  local at = M.find(state, lane)
  if at then
    return at, false
  end
  state.list[#state.list + 1] = {kind = lane.kind, number = lane.number, param = lane.param, height = lane.height}
  state.custom = true
  api.ui_redraw()
  return #state.list, true
end

--- Remove the lane at `index`. The focus goes to the lane before, or to the rows.
function M.remove(state: Lanes, index: integer)
  if not state.list[index] then
    return
  end
  table.remove(state.list, index)
  state.custom = true
  if (state.focus or 0) >= index then
    state.focus = math.max(0, (state.focus or 0) - 1)
  end
  api.ui_redraw()
end

--- Put the lane of `kind` and `number` in place of the lane at `index`.
function M.replace(state: Lanes, index: integer, lane: Lane)
  local old = state.list[index]
  if not old then
    return
  end
  local there = M.find(state, lane)
  if there and there ~= index then
    M.remove(state, there)
    index = there < index and index - 1 or index
  end
  state.list[index] = {kind = lane.kind, number = lane.number, param = lane.param, height = old.height}
  state.custom = true
  api.ui_redraw()
end

--- Move the lane at `index` `by` places down the set (up when negative).
function M.move(state: Lanes, index: integer, by: integer): boolean
  local to = index + by
  if not (state.list[index] and state.list[to]) then
    return false
  end
  state.list[index], state.list[to] = state.list[to], state.list[index]
  if state.focus == index then
    state.focus = to
  end
  state.custom = true
  api.ui_redraw()
  return true
end

--- The rows of a lane with no height of its own, in a window `h` rows tall.
function M.auto_height(h: integer): integer
  return h >= 30 and 5 or 3
end

--- Make the lane at `index` `by` rows taller (shorter when negative), from
--- 1 to 12 rows. Gives its new height.
function M.resize(state: Lanes, index: integer, by: integer, h: integer): integer
  local lane = state.list[index]
  if not lane then
    return nil
  end
  lane.height = math.floor(util.clamp((lane.height or M.auto_height(h)) + by, 1, 12))
  state.custom = true
  api.ui_redraw()
  return lane.height
end

--- How many lanes a window `h` rows tall shows at most: none under 16
--- rows, one under 30 rows, else four.
function M.most(h: integer): integer
  return h < 16 and 0 or h < 30 and 1 or 4
end

--- Where the lanes of `state` show in a window `h` rows tall, with `room`
--- rows for them: each lane at its height, in order, until the room or
--- the most lanes of the window (`most`) end. The lane that has the keys
--- always shows: in the place of the last lane, if it is after it, or
--- alone if the others take its room. If it cannot show at all, the keys
--- go back to the rows of the editor.
function M.place(state: Lanes, h: integer, room: integer): {Placed}
  local out: {Placed} = {}
  local most = M.most(h)
  local focus = state.focus or 0
  local list: {integer} = {}
  for i = 1, #state.list do
    if #list < most then
      list[#list + 1] = i
    end
  end
  if focus > 0 and most > 0 and focus > (list[#list] or 0) then
    list[#list] = focus
  end
  local top = 0
  for _, i in ipairs(list) do
    local lane = state.list[i]
    local rows = lane.height or M.auto_height(h)
    if top + rows > room then
      break
    end
    out[#out + 1] = {index = i, lane = lane, top = top, rows = rows}
    top = top + rows
  end
  local placed = focus == 0
  for _, p in ipairs(out) do
    placed = placed or p.index == focus
  end
  if not placed then
    local lane = state.list[focus]
    local rows = lane and (lane.height or M.auto_height(h)) or 0
    if lane and most > 0 and rows <= room then
      return {{index = focus, lane = lane, top = 0, rows = rows}}
    end
    state.focus = 0
  end
  return out
end

--- A text that changes with each change of `state`: its lanes, their
--- heights and the lane that has the keys.
function M.key(state: Lanes): string
  local parts: {string} = {tostring(state.focus or 0)}
  for _, lane in ipairs(state.list) do
    parts[#parts + 1] = M.id(lane) .. ":" .. tostring(lane.height)
  end
  return table.concat(parts, " ")
end

--- The rows that the lanes of `placed` take.
function M.rows(placed: {Placed}): integer
  local last = placed[#placed]
  return last and last.top + last.rows or 0
end

--- The text of a lane's name in a column `width` wide: the short name, and
--- `▸` at the right edge on the lane that has the keys.
function M.name_text(lane: Lane, width: integer, focused: boolean): string
  local name = util.fit(M.short(lane), math.max(1, width - 1))
  local pad = string.rep(" ", math.max(0, width - 1 - api.str_width(name)))
  return name .. pad .. (focused and (options.opt.ascii and ">" or "▸") or " ")
end

--- The props of the button of a lane's name, which opens its menu.
local type ButtonMark = contracts.ButtonMark

--- The `i`th lane of `frame` as a hit region, and the hit.
local function press(buf: Buf, frame: Frame, i: integer, placed: Placed): Hit
  local hit: Hit = {kind = "lane", lane = i}
  buf:hit(0, frame.top + placed.top, buf.width, placed.rows, hit)
  return hit
end

--- The hit regions of the lanes of `frame` and of their names, for a
--- window whose lanes and names the kernel draws (`paw.api.roll_paint`).
--- A window of the scene is drawn whole, with the buttons of `paint`.
function M.hits(buf: Buf, frame: Frame)
  for i, placed in ipairs(frame.placed) do
    buf:hit(0, frame.top + placed.top, frame.names, 1, press(buf, frame, i, placed))
  end
end

--- What the kind of the lane `placed` of `frame` draws with, in `cells`.
local function context_of(frame: Frame, cells: Buf, placed: Placed, focused: boolean): Context
  return setmetatable(
    {buf = cells, lane = placed.lane, index = placed.index, focused = focused, rows = placed.rows} as Context,
    {__index = frame.shared} as metatable<Context>
  )
end

--- Keep the pixels of the lanes of a window whose cells the kernel draws
--- (`paw.api.roll_paint`): what the `picture` of the kind of each lane keeps.
function M.pictures(buf: Buf, frame: Frame)
  for _, placed in ipairs(frame.placed) do
    local kind = kinds[placed.lane.kind]
    if kind and kind.picture then
      local cells = buf:sub(frame.names, frame.top + placed.top, frame.shared.width, placed.rows)
      kind.picture(context_of(frame, cells, placed, frame.focused and frame.focus == placed.index))
    end
  end
end

--- A bar from the bottom of `rows` rows of `buf` in column `x`, `level`
--- eighths of a row high.
function M.bar(buf: Buf, x: integer, rows: integer, level: number, style: string)
  local eighths = draw.g.eighths
  for row = 0, rows - 1 do
    local amount = level - (rows - 1 - row) * 8
    if amount >= 1 then
      buf:text(x, row, eighths[math.min(8, math.floor(amount))], style)
    end
  end
end

--- Whether the painter of the kernel draws the lanes of `kind` from what
--- the kind describes (`along` and `here`).
function M.described(kind: Kind): boolean
  return kind ~= nil and (kind.along ~= nil or kind.here ~= nil)
end

--- Draw the marks and the levels of `along` into the cells of `ctx`, the
--- mark that `lit` names in its own group, as the painter of the kernel
--- draws them (crates/paw-core/src/painter/roll/lane.rs).
local function draw_along(ctx: Context, along: types.RollLaneAlong, lit: types.RollLaneLit)
  local levels = along.levels
  if levels then
    for x = 0, math.min(ctx.width, #levels.columns) - 1 do
      local level = levels.columns[x + 1]
      if level >= 0 then
        M.bar(ctx.buf, x, ctx.rows, util.clamp(level, 0, 1) * ctx.rows * 8, levels.style)
      end
    end
  end
  local last = -1
  for _, mark in ipairs(along.marks or {}) do
    local x = math.max(ctx.axis:x_of(mark.beat), last + 1)
    if x < ctx.width and x >= 0 then
      local is_lit = lit and mark.note == lit.note and mark.index == lit.index
      ctx.buf:text(x, 0, mark.text, is_lit and lit.style or mark.style)
      last = x + api.str_width(mark.text)
    end
  end
end

--- Draw a lane of a kind that describes it (`along` and `here`) into the
--- cells of `ctx`. Gives the text at the right of its first row.
local function draw_described(kind: Kind, ctx: Context): string
  local here = kind.here and kind.here(ctx) or {}
  if kind.along then
    draw_along(ctx, kind.along(ctx), here.lit)
  end
  for _, span in ipairs(here.line or {}) do
    ctx.buf:text(span.x, 0, span.text, span.style)
  end
  local cell = here.cell
  if cell and cell.x >= 0 and cell.x < ctx.width and cell.row >= 0 and cell.row < ctx.rows then
    ctx.buf:fill(cell.x, cell.row, 1, 1, nil, cell.style)
  end
  return here.text
end

--- Draw the `i`th lane of `frame` into `buf`: its rows in the lane's
--- color, its name in the column of names (a button that opens the lane's
--- menu), the lines of the bars, what its kind draws, and the kind's text
--- at the right of its first row.
local function paint_lane(buf: Buf, frame: Frame, i: integer, placed: Placed)
  local shared = frame.shared
  local width = shared.width
  local top, rows = frame.top + placed.top, placed.rows
  local focused = frame.focused and frame.focus == placed.index
  buf:fill(0, top, buf.width, rows, " ", "VelocityLane")
  local button: ButtonMark = {
    text = M.name_text(placed.lane, frame.names, focused),
    menu = true,
    style = focused and "RollKeyCursor" or "VelocityLane",
    label = M.label(placed.lane),
    hit = press(buf, frame, i, placed),
  }
  buf:mark("button", 0, top, frame.names, 1, button)
  local cells = buf:sub(frame.names, top, width, rows)
  for _, line in ipairs(shared.lines or {}) do
    if line.bar then
      cells:fill(line.x, 0, 1, rows, draw.g.bar, "RollBar")
    end
  end
  local kind = kinds[placed.lane.kind]
  if kind then
    local ctx = context_of(frame, cells, placed, focused)
    local text: string
    if M.described(kind) then
      text = draw_described(kind, ctx)
    else
      text = kind.draw(ctx)
    end
    if text then
      cells:text(math.max(0, width - api.str_width(text)), 0, text, focused and "Bright" or "VelocityLane")
    end
  end
end

--- Draw the lanes of a window into the buffer of its editor, each as
--- `paint_lane` draws it. A press on a lane finds a `Hit` with the lane's
--- place among those shown. With `only`, it draws only the lanes of those
--- places.
function M.paint(buf: Buf, frame: Frame, only?: {integer: boolean})
  for i, placed in ipairs(frame.placed) do
    if not only or only[i] then
      paint_lane(buf, frame, i, placed)
    end
  end
end

return M
