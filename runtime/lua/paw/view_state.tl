--- @internal
--- The copy in Lua of the view state that the kernel keeps: the cursor of
--- the seat, the scroll of each window of a view, the vertical zoom and
--- the folds of each window, the columns of each beat of the arrange view
--- (the horizontal zoom of the seat, `paw.opt.zoom`), the mode of the
--- keymap of the seat (`paw.keymap.mode`), and the rows of the arrange
--- view that the instance opens, the row map of each window, and the
--- view state of each window of the piano roll. One key reads the cursor
--- and the scroll many times, so a read asks the kernel only when
--- `paw.api.view_revision` changed since the copy was made, and a frame
--- asks for the revision once. The kernel makes the revision go up at each change
--- of a cursor, a scroll, a zoom, a mode, the folds or the open rows, at a
--- change of the seat of the turn,
--- when another project opens and when a new Lua state starts.
---
--- Each write goes through this module. The kernel gives the revision
--- before and after the write: when the copy was current before it, it
--- stays current after it, with the value written.
---
--- No reader gets a table of the copy: the cursor and the scroll are
--- values, and a zoom is read by its fields or as a new copy. The folds
--- and the open rows are the exception: only `paw.folds`, `paw.lanes`,
--- `paw.takes` and `paw.nest` read them, and they never change a table
--- that they read.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local events = require("paw.events")
local reads = require("paw.reads")
local type types = require("paw.types")

--- A field of a vertical zoom with a number of rows.
local enum ZoomRows
  "part_rows"
  "lane_rows"
  "key_rows"
end

--- The rows of the arrange view that the instance opens, by part: the
--- parts with their lanes open, the parts with their take lanes open, and
--- the subproject that each return row shows in place.
local record OpenRows
  lanes: {integer: boolean}
  takes: {integer: boolean}
  in_place: {integer: integer}
end

local record M
  type ZoomRows = ZoomRows
  type OpenRows = OpenRows
end

--- The cursor of the seat, as `paw.api.cursor_get` gives it.
local record Cursor
  part: integer
  tick: integer
  want: integer
  lane: integer
  take: integer
  source: integer
end

--- The revision of the kernel that the copy is of: -1 before the first
--- read.
local revision = -1
--- The cursor, or nil when it was not read at `revision`.
local cursor: Cursor = nil
--- The scroll of each view and window that was read at `revision`.
local lefts: {integer: {integer: number}} = {}
local tops: {integer: {integer: integer}} = {}
--- The zoom of each window that was read at `revision`: false for none.
local zooms: {integer: types.VZoom | boolean} = {}
--- The columns of each beat, or nil when they were not read at `revision`.
local columns: number = nil
--- The folds of each window that were read at `revision`: false for none.
local folds: {integer: types.WindowFolds | boolean} = {}
--- The open rows, or nil when they were not read at `revision`.
local open_rows: OpenRows = nil
--- The mode of the keymap, or nil when it was not read at `revision`.
local mode: types.Mode = nil
--- The view state of each window of the piano roll that was read at
--- `revision`.
local rolls: {integer: types.RollWindow} = {}

local function drop()
  cursor, lefts, tops, zooms, columns, folds, open_rows, mode, rolls = nil, {}, {}, {}, nil, {}, nil, nil, {}
end

--- True while a frame draws: then the copy asks the kernel for the
--- revision once, at the start of the frame. A frame changes the view
--- state only through the writes of this module, and a write keeps the
--- copy current.
local framed = false

--- Drop the copy when the kernel changed since it was made.
local function check()
  if framed then
    return
  end
  local now = api.view_revision()
  if now ~= revision then
    revision = now
    drop()
  end
end

--- A frame starts to draw (paw/ui.tl): the copy is checked now and then
--- kept until `frame_end`.
function M.frame_start()
  framed = false
  check()
  framed = true
end

--- The frame ends: each read checks the copy again.
function M.frame_end()
  framed = false
end

--- After a write: the copy stays only when it was current before.
local function wrote(before: integer, after: integer)
  if before ~= revision then
    drop()
  end
  revision = after
end

--- The cursor of the seat: its part, its tick, the tick that the last
--- move of time asked for, and the automation lane, the take lane and the
--- clip lane rows it is on.
function M.cursor(): integer, integer, integer, integer, integer, integer
  reads.note("cursor")
  check()
  local c = cursor
  if not c then
    local part, tick, want, lane, take, source = api.cursor_get()
    c = {part = part, tick = tick, want = want, lane = lane, take = take, source = source}
    cursor = c
  end
  return c.part, c.tick, c.want, c.lane, c.take, c.source
end

--- Put the cursor of the seat at `c` (`paw.api.cursor_set`).
function M.set_cursor(c: types.Cursor)
  wrote(api.cursor_set(c))
  cursor = {part = c.part, tick = c.tick, want = c.want, lane = c.lane, take = c.take, source = c.source}
end

--- Keep the scroll of the window `window` of the view `view`.
local function keep_scroll(window: integer, view: integer, left: number, top: integer)
  lefts[view] = lefts[view] or {}
  tops[view] = tops[view] or {}
  lefts[view][window], tops[view][window] = left, top
end

--- The scroll of the window `window` of the view `view` (`paw.api.view_scroll`):
--- its `left` and its `top`.
function M.scroll(window: integer, view: integer): number, integer
  check()
  local left = lefts[view] and lefts[view][window]
  if left then
    return left, tops[view][window]
  end
  local top: integer
  left, top = api.view_scroll(window, view)
  keep_scroll(window, view, left, top)
  return left, top
end

--- Scroll the window `window` of the view `view` (`paw.api.view_scroll_set`).
--- A side that is nil keeps its value.
function M.set_scroll(window: integer, view: integer, left: number, top: integer)
  local now_left, now_top, before, after = api.view_scroll_set(window, view, left, top)
  wrote(before, after)
  keep_scroll(window, view, now_left, now_top)
end

--- The zoom of the window `window` as the copy keeps it, or nil.
local function zoom_of(window: integer): types.VZoom
  check()
  local kept = zooms[window]
  if kept == nil then
    kept = api.view_zoom(window) or false
    zooms[window] = kept
  end
  return kept is types.VZoom and kept or nil
end

--- A copy of a zoom: no table of it is shared.
local function copied(z: types.VZoom): types.VZoom
  if not z then
    return nil
  end
  local parts: {types.PartRows}
  for i, own in ipairs(z.parts or {}) do
    parts = parts or {}
    parts[i] = {part = own.part, rows = own.rows}
  end
  return {part_rows = z.part_rows, lane_rows = z.lane_rows, key_rows = z.key_rows, parts = parts}
end

--- The rows that the field `field` of the zoom of the window `window`
--- gives, or nil when the rows are as the options say.
function M.zoom_rows(window: integer, field: ZoomRows): integer
  local z = zoom_of(window)
  return z and (z as {string: integer})[field]
end

--- The rows of the part `part` of its own in the zoom of the window
--- `window`, or nil.
function M.zoom_part(window: integer, part: integer): integer
  local z = zoom_of(window)
  for _, own in ipairs(z and z.parts or {}) do
    if own.part == part then
      return own.rows
    end
  end
end

--- True if some parts have rows of their own in the zoom of the window
--- `window`.
function M.zoom_has_parts(window: integer): boolean
  local z = zoom_of(window)
  return z ~= nil and z.parts ~= nil and #z.parts > 0
end

--- A copy of the zoom of the window `window`, or nil when its rows are as
--- the options say.
function M.zoom(window: integer): types.VZoom
  return copied(zoom_of(window))
end

--- Give the window `window` the zoom `z` (`paw.api.view_zoom_set`): nil
--- gives it the rows that the options say. The copy keeps its own table.
function M.set_zoom(window: integer, z: types.VZoom)
  local kept = copied(z) or {}
  wrote(api.view_zoom_set(window, kept))
  local zoomed = kept.part_rows or kept.lane_rows or kept.key_rows or (kept.parts and #kept.parts > 0)
  zooms[window] = zoomed and kept or false
end

--- The columns of each beat of the arrange view in the seat
--- (`paw.api.beat_columns`).
function M.columns(): number
  check()
  if not columns then
    columns = api.beat_columns()
  end
  return columns
end

--- Give the arrange view of the seat `per_beat` columns of each beat
--- (`paw.api.beat_columns_set`).
function M.set_columns(per_beat: number)
  local now, before, after = api.beat_columns_set(per_beat)
  wrote(before, after)
  columns = now
end

--- The folds of the window `window` (`paw.api.folds_get`), or nil when
--- it has none. The table is the copy's: the reader does not change it.
function M.folds(window: integer): types.WindowFolds
  check()
  local kept = folds[window]
  if kept == nil then
    kept = api.folds_get(window) or false
    folds[window] = kept
  end
  return kept is types.WindowFolds and kept or nil
end

--- Give the window `window` the folds `f` (`paw.api.folds_set`): nil, or
--- no fold and no level, forgets them. The copy keeps the table `f`: the
--- caller does not change it after.
function M.set_folds(window: integer, f: types.WindowFolds)
  local kept: types.WindowFolds = f or {folds = {}}
  kept.folds = kept.folds or {}
  wrote(api.folds_set(window, kept))
  folds[window] = (#kept.folds > 0 or kept.level ~= nil) and kept or false
end

--- The rows of the arrange view that the instance opens
--- (`paw.api.open_rows`). The table is the copy's: the reader does not
--- change it.
function M.open_rows(): OpenRows
  check()
  if not open_rows then
    local read = api.open_rows()
    open_rows = {lanes = {}, takes = {}, in_place = {}}
    for _, id in ipairs(read.lanes) do
      open_rows.lanes[id] = true
    end
    for _, id in ipairs(read.takes) do
      open_rows.takes[id] = true
    end
    for _, shown in ipairs(read.in_place) do
      open_rows.in_place[shown.row] = shown.nest
    end
  end
  return open_rows
end

--- Open the rows of `kind` under the part `part`, or close them
--- (`paw.api.open_rows_set`).
function M.set_open(kind: types.OpenKind, part: integer, on: boolean)
  wrote(api.open_rows_set(kind, part, on))
  open_rows = nil
end

--- The row map of each window that a read gave, and its serial.
local maps: {integer: types.RowMap} = {}
local serials: {integer: integer} = {}

--- The row map of the window `window` (`paw.api.row_map`). The kernel
--- gives it again only when its serial changed since the last read, so a
--- read of a map that did not change makes no table. The table is the
--- copy's: the reader does not change it.
function M.row_map(window: integer): types.RowMap
  local read = api.row_map(window, serials[window])
  if read then
    maps[window], serials[window] = read.map, read.serial
  end
  return maps[window]
end

--- The serial of the row map of `window` that the last read gave: another
--- serial means another map. nil before a read.
function M.row_serial(window: integer): integer
  return serials[window]
end

--- Show the subproject `nest` in place under the return row `row`, or
--- close the row (`nest` nil; `paw.api.in_place_set`).
function M.set_in_place(row: integer, nest: integer)
  wrote(api.in_place_set(row, nest))
  open_rows = nil
end

--- The view state of the window `window` of the piano roll
--- (`paw.api.roll_window`). The table is the copy's: the reader does not
--- change it, nor its lists.
function M.roll(window: integer): types.RollWindow
  check()
  local kept = rolls[window]
  if not kept then
    kept = api.roll_window(window)
    rolls[window] = kept
  end
  return kept
end

--- Give the window `window` of the piano roll the view state `state`
--- (`paw.api.roll_window_set`). The copy keeps the table `state`: the
--- caller does not change it after.
function M.set_roll(window: integer, state: types.RollWindow)
  wrote(api.roll_window_set(window, state))
  rolls[window] = state
end

--- The folds of the rows of pitch of the window `window` of the piano
--- roll, or nil with each row open. The table is the copy's.
function M.roll_folds(window: integer): types.RollFolds
  return M.roll(window).folds
end

--- Give the window `window` of the piano roll the folds `hidden` of its
--- rows of pitch (nil: each row open). The copy keeps the table `hidden`.
function M.set_roll_folds(window: integer, hidden: types.RollFolds)
  local now = M.roll(window)
  if now.folds == hidden then
    return
  end
  local state: types.RollWindow = {}
  for k, v in pairs(now as {string: types.RollFolds}) do
    (state as {string: types.RollFolds})[k] = v
  end
  state.folds = hidden
  M.set_roll(window, state)
end

--- Give the window `to` of the piano roll the view state of the window
--- `from` (`paw.api.roll_window_copy`).
function M.copy_roll(from: integer, to: integer)
  api.roll_window_copy(from, to)
  rolls[to] = nil
end

--- Forget the view state of the window `window` of the piano roll
--- (`paw.api.roll_window_forget`).
function M.forget_roll(window: integer)
  api.roll_window_forget(window)
  rolls[window] = nil
end

--- The mode of the keymap of the seat (`paw.api.mode_get`).
function M.mode(): types.Mode
  check()
  if not mode then
    mode = api.mode_get()
  end
  return mode
end

--- Put the seat in the mode `now` of the keymap (`paw.api.mode_set`).
--- The caller sends `mode.changed`.
function M.set_mode(now: types.Mode)
  wrote(api.mode_set(now))
  mode = now
end

local record WinEvent
  win: integer
end
local win_closed: events.Event<WinEvent> = events.event("win.closed")
--- A window closed for good: the kernel forgets each state that it kept of
--- the window (`paw.api.window_closed`), and the copy forgets its row maps
--- and its state of the piano roll.
events.on(
  win_closed,
  function(e: WinEvent) api.window_closed(e.win); maps[e.win], serials[e.win], rolls[e.win] = nil, nil, nil end
)

return M
