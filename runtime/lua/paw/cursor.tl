-- The edit cursor: a part and a position. Commands act on it and views
-- draw it. The kernel keeps it, one for each seat (`paw.api.cursor_get`
-- and `cursor_set`): this module reads and writes it there, through the
-- copy of paw/view_state.tl, and keeps nothing of its own. So it survives
-- a reload, and a move is no undo step. The kernel tells a move to the listeners of `cursor.moved` at the
-- end of the turn, and calls no Lua when there is no listener.
--
-- The position is a whole number of ticks (paw/timegrid.tl): `tick`, and
-- `want`, the tick that the last move of time asked for, which a move by
-- rows keeps when the scope took the cursor off it. A hop over a closed
-- block sets `want` to where the cursor lands. `beat` is the tick in
-- beats, for the API: a beat set from outside becomes a tick once, here.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local util = require("paw.util")
local songmaster = require("paw.songmaster")
local timegrid = require("paw.timegrid")
local view_state = require("paw.view_state")
local type objects = require("paw.objects")
local type partial = require("paw.partial")
local type KeymapModule = require("paw.keymap")
local type SeatsModule = require("paw.seats")
local type types = require("paw.types")

--- A row of the arrange view (`paw.groups.rows({ lanes = true })`): a
--- part, one of its clip lanes, one of its take lanes, or an automation
--- lane shown under it.
local record Row
  part: integer
  source: integer
  take: integer
  lane: integer
end

--- What `paw.groups.rows` takes.
local record RowsOptions
  lanes: boolean
end

-- What this module reads of `paw`, which paw/init.lua makes: the parts of
-- the modules in Lua that their doc comments type, and the rest here.
local record Groups
  rows: function(): {integer}
  rows: function(opts: RowsOptions): {Row}
  row_map: function(): types.RowMap
end
local record Lanes
  any_open: function(): boolean
  shown: function(part: integer): {types.Lane}
  sources: function(part: integer): {types.ClipLane}
end
--- paw/takes.tl, as far as this module calls it.
local record Takes
  lane_count: function(part: integer): integer
end
-- paw/ui.tl names this module's types (through paw/layout.tl and
-- paw/commands.tl), so this one declares only the part of it that it reads.
local record Ui
  focused: string
end
local record Paw is partial.Paw
  keymap: KeymapModule
  ui: Ui
  seats: SeatsModule
  groups: Groups
  lanes: Lanes
  takes: Takes
  part: function(which: number | string): objects.Part
end
local paw = (_G as {string: Paw}).paw

local record M
  --- The beat of the cursor: its tick in beats. A beat set here becomes
  --- the nearest tick.
  beat: number
  --- The position of the cursor in ticks (read only: `set_tick` sets it).
  tick: integer
  --- The tick that the last move of time asked for: a move by rows keeps
  --- it when the scope took the cursor off it. A hop over a closed block
  --- sets it to where the cursor lands.
  want: integer
  set_tick: function(at: integer)
  --- `set_tick` for a motion that only moves the cursor: the frame draws
  --- the move alone, not the whole screen.
  move_tick: function(at: integer)
  lens: function(): integer
  over: function(old: number, new: number): number
  stop: function(part: integer, beat: number): integer
  master_reachable: function(): boolean
end

--- The cursor of the seat as the kernel keeps it: its part, its tick, the
--- tick that the last move of time asked for, and the automation lane, the
--- take lane and the clip lane rows it is on.
local read = view_state.cursor

--- `part_get(id, "id")`: one field, which fails when the part is gone,
--- without the list of clips that the whole part has. `part_id` runs
--- many times in each frame.
local part_id_of = api.part_get as function(integer, string): integer

--- `part`, or the first part when `part` does not exist now.
local function existing(part: integer): integer
  if songmaster.is(part) or part and pcall(part_id_of, part, "id") then
    return part
  end
  return api.part_list()[1]
end

--- Put the cursor of the seat where the arguments say, and draw again. A
--- cursor on no part goes to the first part, as `part_id` reads it.
local function write(
  part: integer, tick: integer, want: integer, lane: integer, take: integer, source: integer, quiet?: boolean
)
  view_state.set_cursor({part = existing(part), lane = lane, take = take, source = source, tick = tick, want = want})
  if quiet then
    api.ui_moved()
  else
    api.ui_redraw()
  end
end

-- `beat`, `tick` and `want` are read through the module's metatable, so
-- that the tick of the kernel is the one truth. A write of `beat` (a
-- test, an old caller) puts the cursor at the nearest tick, as `set_beat`
-- does, but with no bound.
setmetatable(
  M,
  {
    __index = function(_: M, key: string): number
      if key == "beat" then
        local _, tick = read()
        return timegrid.beat(tick)
      elseif key == "tick" then
        local _, tick = read()
        return tick
      elseif key == "want" then
        local _, _, want = read()
        return want
      end
    end,
    __newindex = function(self: M, key: string, value: number)
      if key == "beat" then
        local part, _, _, lane, take, source = read()
        local tick = timegrid.tick(value)
        write(part, tick, tick, lane, take, source)
      else
        rawset(self as {string: number}, key, value)
      end
    end,
  } as metatable<M>
)

--- A function that gives the part that keys and commands act on in
--- place of the cursor's, or nil: a devices view pinned to a part
--- (paw/views/devices.lua) sets it, for while its window has the keyboard.
M.lens = nil

--- The id of the part of the cursor, or of the first part when that part
--- does not exist now. Nil when the project has no parts. The id of
--- the master when the cursor is on the master part (`on_master`).
function M.part_id(): integer
  local lens = M.lens and M.lens()
  if lens then
    return lens
  end
  return existing((read()))
end

--- True if the cursor is on the master part: the row after the last
--- part in the arrange view, the strip after the last in the mixer.
function M.on_master(): boolean
  return songmaster.is((read()))
end

--- True if a move of the cursor can go on from the last part to the
--- master: a move of its own in normal mode, in the views that draw the
--- master after the parts. After an operator or in a selection, only
--- parts count. A window of the arrange view too short for the master
--- gives it no row (the `master` of its row map is nil).
local function master_reachable(): boolean
  local keymap = paw.keymap
  if keymap.mode ~= "n" or keymap.motion_for then
    return false
  end
  local focused = paw.ui.focused
  return (focused == "arrange" and paw.groups.row_map().master ~= nil) or focused == "mixer"
end
M.master_reachable = master_reachable

--- The part the cursor is on, as a `paw.Part`, or nil.
function M.part(): objects.Part
  local id = M.part_id()
  return id and paw.part(id) or nil
end

local nest_field = api.part_get as function(id: integer, key: string): integer

--- 1-based position of the cursor part among the parts of its place:
--- the song's, or its subproject's (as `paw.api.part_move` counts).
function M.index(): integer
  local id = M.part_id()
  local ok, nest = pcall(nest_field, id, "nest") as (boolean, integer)
  for i, other in ipairs(api.part_list({nest = ok and nest or nil})) do
    if other == id then
      return i
    end
  end
end

--- 1-based row of the cursor part among the parts that are drawn: the
--- same as `index` until a group is folded. On the master, the row after
--- the last part.
function M.row(): integer
  local id = M.part_id()
  if songmaster.is(id) then
    return #paw.groups.rows() + 1
  end
  for i, other in ipairs(paw.groups.rows()) do
    if other == id then
      return i
    end
  end
end

--- The automation lane row of the cursor: a lane of the cursor part that
--- shows as a row (see `paw.lanes`). Nil when the cursor is on the part.
function M.lane_id(): integer
  local _, _, _, lane_id = read()
  if not lane_id then
    return nil
  end
  local id = M.part_id()
  for _, lane in ipairs(id and paw.lanes.shown(id) or {}) do
    if lane.id == lane_id then
      return lane_id
    end
  end
end

--- The take lane row of the cursor: the number of the take of a take lane
--- of the cursor part that shows (see `paw.takes.lane_count`). Nil when
--- the cursor is on the part or on an automation lane.
function M.take(): integer
  local _, _, _, lane_id, take_row, source_row = read()
  if not take_row or lane_id or source_row then
    return nil
  end
  local id = M.part_id()
  if id and paw.takes and take_row <= paw.takes.lane_count(id) then
    return take_row
  end
end

--- The clip lane row of the cursor: the id of a clip lane of the cursor
--- part that shows as a row (see `paw.lanes.sources`). Nil when the cursor
--- is on the part or on another row.
function M.source(): integer
  local _, _, _, lane_id, _, source_row = read()
  if not source_row or lane_id then
    return nil
  end
  local id = M.part_id()
  for _, lane in ipairs(id and paw.lanes.sources(id) or {}) do
    if lane.id == source_row then
      return source_row
    end
  end
end

--- 1-based row of the cursor among every row drawn, lanes included.
function M.line(): integer
  local id, lane, take, source = M.part_id(), M.lane_id(), M.take(), M.source()
  for i, line in ipairs(paw.groups.rows({lanes = true})) do
    if line.part == id and line.lane == lane and line.take == take and line.source == source then
      return i
    end
  end
end

--- Put the cursor on a part or one of its rows, at its tick. With `quiet`,
--- ask for the frame of the move alone.
local function to_part(id: integer, lane: integer, take: integer, source: integer, quiet?: boolean)
  local _, tick, want = read()
  write(id, tick, want, lane, not lane and take or nil, not lane and not take and source or nil, quiet)
end

--- Put the cursor on a part, or with `lane` on one of its automation lane
--- rows, with `take` on one of its take lane rows, or with `source` on one
--- of its clip lane rows.
function M.set_part(part: integer | objects.Part, lane?: integer, take?: integer, source?: integer)
  to_part(part is objects.Part and part.id or part as integer, lane, take, source)
end

--- A function that gives the row that stands for a part at a beat for a
--- move by rows, or nil when the part is its own row: paw/folds.tl sets
--- it, so that a closed block fold is one row for `j` and `k`.
M.stop = nil

--- The row that stands for a part in a move by rows (`M.stop`), or nil
--- when the part and its lane rows are rows of their own. After an
--- operator, every part is its own row, as an operator acts on parts.
local function stop_of(part: integer): integer
  if not M.stop or paw.keymap.motion_for then
    return nil
  end
  return M.stop(part, M.beat)
end

--- The rows a move by rows stops on: a row that stands for others once,
--- in place of them and of their lane rows.
local function stops(lines: {Row}): {Row}
  local out: {Row} = {}
  for _, line in ipairs(lines) do
    local stop = stop_of(line.part)
    local last = out[#out]
    if not stop then
      out[#out + 1] = line
    elseif not (last and last.part == stop and last.lane == nil and last.take == nil and last.source == nil) then
      out[#out + 1] = {part = stop}
    end
  end
  return out
end

-- Moves the cursor to a tick without touching `want` (set below).
local place: function(at: integer, quiet?: boolean): boolean

--- Move by rows. In normal mode, the rows of open automation lanes count.
--- After an operator or in a selection, only parts count, as for `dj`.
--- From the last part, a move down goes on to the master when the window
--- shows the master, and from the master a move up returns to the parts.
--- A closed block fold at the cursor's beat is one row (`paw.cursor.stop`).
function M.move_part(delta: integer)
  local reach = master_reachable()
  local lanes = paw.lanes.any_open() and paw.keymap.mode == "n"
  local lines: {Row}
  if lanes then
    lines = paw.groups.rows({lanes = true})
  else
    lines = {}
    for i, id in ipairs(paw.groups.rows()) do
      lines[i] = {part = id}
    end
  end
  lines = stops(lines)
  if #lines == 0 then
    return
  end
  -- Where the cursor is among the stops: on the master after the last,
  -- on the row that stands for its own.
  local id, lane, take = M.part_id(), lanes and M.lane_id() or nil, lanes and M.take() or nil
  local source = lanes and M.source() or nil
  local stop = stop_of(id)
  if stop then
    id, lane, take, source = stop, nil, nil, nil
  end
  local at: integer
  if M.on_master() then
    at = #lines + 1
  else
    for i, line in ipairs(lines) do
      if line.part == id and line.lane == lane and line.take == take and line.source == source then
        at = i
        break
      end
    end
  end
  at = at or 1
  if reach and at + delta > #lines then
    to_part(songmaster.id(), nil, nil, nil, true)
  else
    local to = lines[util.clamp(at + delta, 1, #lines) as integer]
    to_part(to.part, to.lane, to.take, to.source, true)
  end
  -- The time that the last move of time asked for, which a bound of the
  -- row before (a closed block fold of its part) can have kept the cursor
  -- from: as Vim's `curswant`.
  local _, tick, want = read()
  if want ~= tick then
    place(want, true)
  end
end

--- A function that gives where the cursor goes when it moves from one
--- beat to another: paw/folds.tl sets it, so that the cursor takes a
--- folded span as one step and stays on its column.
M.over = nil

--- Move the cursor to a tick: not before 0, in the scope's time
--- (`paw.timegrid.bounds`), and over a fold as one step (`over`). It does
--- not change `want`. Gives true when a fold moved the cursor to another
--- tick than the scope allowed.
place = function(at: integer, quiet?: boolean): boolean
  at = math.max(0, at)
  local from, to: number, number
  if timegrid.bounds then
    from, to = timegrid.bounds()
  end
  if from then
    at = math.min(math.max(at, timegrid.tick(from)), timegrid.tick(to))
  end
  local part, tick, want, lane, take, source = read()
  local hopped = false
  if M.over then
    local over = timegrid.tick(M.over(timegrid.beat(tick), timegrid.beat(at)))
    hopped = over ~= at
    at = over
  end
  write(part, at, want, lane, take, source, quiet)
  return hopped
end

--- Put the cursor at a tick, as `place` does. `want` becomes the tick asked
--- for, as Vim's `curswant`: a scope that stops the cursor does not change
--- it. A hop over a closed block is a move that the user sees, so `want`
--- becomes the tick where the cursor lands. A tick with a fraction is an
--- error in the tests, and is rounded else.
function M.set_tick(at: integer)
  at = timegrid.checked(at, "cursor.set_tick")
  local hopped = place(at)
  local part, tick, _, lane, take, source = read()
  write(part, tick, hopped and tick or at, lane, take, source)
end

--- `set_tick` by a motion that only moves the cursor: it asks for the
--- frame of the move alone (`paw.api.ui_moved`), not a whole frame.
function M.move_tick(at: integer)
  at = timegrid.checked(at, "cursor.move_tick")
  local hopped = place(at, true)
  local part, tick, _, lane, take, source = read()
  write(part, tick, hopped and tick or at, lane, take, source, true)
end

--- Put the cursor at a beat: the nearest tick, as `set_tick`.
function M.set_beat(beat: number)
  M.set_tick(timegrid.tick(beat))
end

--- A position at the nearest line of the arrange grid.
function M.snap(beat: number): number
  local g = timegrid.window({bare = true})
  return timegrid.beat(g:nearest(timegrid.tick(beat)))
end

--- How many beats later than its own beats the window shows the part
--- `part` at the beat of the cursor: the block under the cursor for a part
--- of a subproject open in place under its return row (the row map of the
--- window). The second value is false in a gap between its blocks, and true
--- when the part is not shown in place (no block).
local function block_at(part: integer): types.InPlace, boolean
  if next(view_state.open_rows().in_place) == nil then
    return nil, true
  end
  local shown = false
  for _, block in ipairs(paw.groups.row_map().places) do
    if block.part == part then
      shown = true
      if M.beat >= block.from and M.beat < block.to then
        return block, true
      end
    end
  end
  return nil, not shown
end

--- The clip under the cursor, if any. On a part open in place, only in a
--- block of its return row, and the clip shows the times of the window:
--- its `start` and `length` are in the beats of the window, cut to the
--- block, and setting `start` writes it back by the shift of the block.
function M.clip(): objects.Clip
  local part = M.part()
  if not part then
    return nil
  end
  local block, shown = block_at(part.id)
  if not shown then
    return nil
  end
  local clip = part:clip_at(M.beat - (block and block.shift or 0))
  return clip and block and clip:placed(block) or clip
end

return M
