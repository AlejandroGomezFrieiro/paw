local api = require("paw.api")
local options = require("paw.options")
local roll_rows = require("paw.roll_rows")
local timegrid = require("paw.timegrid")
local util = require("paw.util")
local view_state = require("paw.view_state")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type partial = require("paw.partial")
local type VzoomModule = require("paw.vzoom")
local type UiModule = require("paw.ui")

local record Paw is partial.Paw
  vzoom: VzoomModule
  ui: UiModule
end
local paw = (_G as {string: Paw}).paw

local type Window = contracts.Window
local opt = options.opt

local VIEW = "pianoroll"
--- The least and the most columns a beat of the roll.
local ZOOM_MIN, ZOOM_MAX = 0.125, 64

--- The rows of pitch of a window as it shows them: the rows with its
--- folds (`rows`, paw/roll_rows.tl), the place in `rows.list` of the top
--- row on screen (`first`), how many rows of pitch show (`shown`) and the
--- lines of a row (`per`, the vertical zoom). A line counts from the top
--- of the grid, `per` lines to a row. A rank counts the rows from the
--- bottom one, which is 0: the axis of pitch of the roll's plane.
local record Map
  rows: roll_rows.Rows
  first: integer
  shown: integer
  per: integer
end

local MapMeta = Map as metatable<Map>
MapMeta.__index = Map

--- The place in the list of the row that shows `pitch`: its own row, the
--- gap row that holds it, else the row of the nearest pitch that shows.
function Map:near(pitch: integer): integer
  local index = self.rows.index
  for d = 0, 127 do
    local i = index[pitch - d] or index[pitch + d]
    if i then
      return i
    end
  end
  return 1
end

--- True when the folds hide a row: fewer rows than pitches.
function Map:folded(): boolean
  return #self.rows.list < 128
end

--- The row `i` rows under the top one on screen, or nil past the last.
function Map:row(i: integer): roll_rows.Row
  return self.rows.list[self.first + i]
end

--- The pitch of the top row on screen.
function Map:top(): integer
  return self.rows.list[self.first].pitch
end

--- The pitch of the lowest row on screen.
function Map:low(): integer
  local list = self.rows.list
  return list[math.min(#list, self.first + self.shown - 1)].pitch
end

--- How many rows under the top one on screen the row of `pitch` is: below
--- 0 above the screen, `shown` or more below it.
function Map:offset(pitch: integer): integer
  return self:near(pitch) - self.first
end

--- The first line of the row of `pitch`, as `offset` counts its row.
function Map:cursor_line(pitch: integer): integer
  return self:offset(pitch) * self.per
end

--- The first line of the open row of `pitch` on screen; nil when the
--- folds hide the pitch or its row is off the screen.
function Map:line(pitch: integer): integer
  local at = self.rows.index[pitch]
  if not (at and self.rows.list[at].count == 1) then
    return nil
  end
  local row = at - self.first
  if row < 0 or row >= self.shown then
    return nil
  end
  return row * self.per
end

--- True when the row that shows `pitch` is on screen.
function Map:visible(pitch: integer): boolean
  local row = self:offset(pitch)
  return row >= 0 and row < self.shown
end

--- The rank of the row that shows `pitch`: 0 for the lowest row.
function Map:rank(pitch: integer): number
  return #self.rows.list - self:near(pitch)
end

--- The pitch of a line of the grid, which may be a fraction of one, or
--- above or under the rows. A gap row gives the top pitch of its run.
function Map:pitch_at(line: number): integer
  local list = self.rows.list
  local down = math.floor(line / self.per)
  return list[math.floor(util.clamp(self.first + down, 1, #list))].pitch
end

--- The pitch at a place on the axis of pitch of the plane (a rank).
function Map:pitch_at_rank(rank: number): integer
  local list = self.rows.list
  return list[math.floor(util.clamp(#list - math.floor(rank), 1, #list))].pitch
end

--- The pitch `n` rows under `pitch` (over it when `n` is below 0): a gap
--- row of the folds is one row. It stops at the first and the last row.
function Map:moved(pitch: integer, n: integer): integer
  local list = self.rows.list
  return list[math.floor(util.clamp(self:near(pitch) + n, 1, #list))].pitch
end

--- The map with its top row `n` rows lower (higher when `n` is below 0).
--- The last rows fill the screen: the top row stops where they show.
function Map:scrolled(n: integer): Map
  local first = math.floor(util.clamp(self.first + n, 1, math.max(1, #self.rows.list - self.shown + 1)))
  return setmetatable({rows = self.rows, first = first, shown = self.shown, per = self.per}, MapMeta)
end

--- The pitch of the row nearest to the row of `pitch` that is on screen:
--- `pitch` itself when its row shows. Scrolling brings the cursor along.
function Map:keep(pitch: integer): integer
  local at = self:near(pitch)
  if self.rows.index[pitch] and self:visible(pitch) then
    return pitch
  end
  local last = math.min(#self.rows.list, self.first + self.shown - 1)
  return self.rows.list[math.floor(util.clamp(at, self.first, last))].pitch
end

--- The pitch of an open row, for the cursor: `pitch` when its row is
--- its own, else the pitch of the row that shows it.
function Map:open(pitch: integer): integer
  if self.rows.index[pitch] then
    return pitch
  end
  return self.rows.list[self:near(pitch)].pitch
end

--- What the scroll bar shows: the rows before the top one, the rows on
--- screen and all the rows.
function Map:bar(): integer, integer, integer
  return self.first - 1, self.shown, #self.rows.list
end

--- `paw.roll_window`: the window of the piano roll. Each window of the
--- roll keeps its own folds, rows of a key and zoom (fields of the
--- layout's window). Every path that turns a row into a pitch, or a pitch
--- into a row, asks a map of this module: the draw, the keys, the click,
--- the drag, the scroll bar and the ghost of a gesture. Every key, gesture
--- and draw of the roll takes the zoom and the note grid of its window here.
---   local map = paw.roll_window.map(win, shown, top, cursor)
---   map:line(pitch)            -- the first line of the open row of a pitch on screen, or nil
---   map:pitch_at(line)         -- the pitch of a line of the grid
---   map:moved(pitch, n)        -- the pitch n rows under a pitch (over it when n < 0)
---   paw.roll_window.grid(win)  -- the note grid of the window
local record M
  type Map = Map
  --- The fields of the state of a window of the roll that the kernel
  --- keeps (`window_kept` of the view).
  kept: contracts.WindowKept
end

--- The name in the kernel of each field of the roll's window that it
--- keeps.
local KEPT: {string: string} = {
  clip_id = "clip",
  edited = "edited",
  pitch = "pitch",
  tick = "tick",
  want = "want",
  top = "top",
  scroll = "scroll",
  look = "look",
}

local type Fields = {string: contracts.KeptValue}

local function kept_get(window: integer, field: string): contracts.KeptValue
  return (view_state.roll(window) as Fields)[KEPT[field]]
end

--- A write of a field: the kernel gets a new table, so a reader of the
--- old one sees no change.
local function kept_set(window: integer, field: string, value: contracts.KeptValue)
  local now = view_state.roll(window) as Fields
  local key = KEPT[field]
  if now[key] == value then
    return
  end
  local state: Fields = {}
  for k, v in pairs(now) do
    state[k] = v
  end
  state[key] = value
  view_state.set_roll(window, state as types.RollWindow)
end

M.kept = {
  fields = {"clip_id", "edited", "pitch", "tick", "want", "top", "scroll", "look"},
  get = kept_get,
  set = kept_set,
  copy = view_state.copy_roll,
  forget = view_state.forget_roll,
}

--- The window of the roll that a draw, a key or a gesture acts in: the
--- one that draws, else the one whose state the view's table holds
--- (paw/layout.tl): the window under the pointer during a gesture, else
--- the one that had the keys last (`paw.vzoom.window`).
function M.window(): Window
  return paw.vzoom.window(VIEW)
end

--- The lines of a row of pitch in `win` (its vertical zoom, paw/vzoom.tl),
--- the window that acts (`window`) when not given.
function M.per(win?: Window): integer
  return paw.vzoom.key_rows(win)
end

--- The folds of the rows of pitch of `win`, or nil with each row open.
function M.folds(win: Window): contracts.PitchFolds
  return win and view_state.roll_folds(win.id)
end

--- Give `win` the folds `folds` of its rows of pitch (nil: each row open).
function M.set_folds(win: Window, folds: contracts.PitchFolds)
  view_state.set_roll_folds(win.id, folds)
end

--- The pitch map of a window as the kernel last gave it: its serial,
--- its rows with the row of each pitch, and the pitches with a note.
local record Read
  serial: integer
  rows: roll_rows.Rows
  used: {integer: boolean}
end
local reads: {integer: Read} = {}

--- The pitch map of the window `id` (`paw.api.pitch_map`), read again only
--- when the kernel built another one.
local function read(id: integer): Read
  local known = reads[id]
  local fresh = api.pitch_map(id, known and known.serial)
  if not fresh then
    return known
  end
  local rows: roll_rows.Rows = {list = {}, index = {}, gaps = fresh.map.gaps}
  for i, row in ipairs(fresh.map.rows) do
    rows.list[i] = {pitch = row.pitch, count = row.count}
    for pitch = row.pitch - row.count + 1, row.pitch do
      rows.index[pitch] = i
    end
  end
  local used: {integer: boolean} = {}
  for _, pitch in ipairs(fresh.map.used) do
    used[pitch] = true
  end
  local out: Read = {serial = fresh.serial, rows = rows, used = used}
  reads[id] = out
  return out
end

--- The pitches with a note in the clips that `win` edits, and with a note
--- of what they play when its look shows it.
function M.used(win: Window): {integer: boolean}
  return read(win and win.id or 0).used
end

--- The rows of pitch of `win` with its folds (the kernel's pitch map),
--- `shown` rows of them on screen, the row of `top` at the top where it
--- can be, and the row of `cursor` (if given) on screen.
function M.map(win: Window, shown: integer, top?: integer, cursor?: integer): Map
  local rows = read(win and win.id or 0).rows
  local map: Map = setmetatable({rows = rows, first = 1, shown = math.max(1, shown), per = M.per(win)}, MapMeta)
  local at = cursor and map:near(cursor)
  local first = top and map:near(top) or (at and at - map.shown // 2) or 1
  if at and at < first then
    first = at
  elseif at and at > first + map.shown - 1 then
    first = at - map.shown + 1
  end
  map.first = math.floor(util.clamp(first, 1, math.max(1, #rows.list - map.shown + 1)))
  return map
end

--- The folds of `win` that fit the pitches of `used` in `shown` rows
--- (paw/roll_rows.tl), and the pitch of the top row: the row over the
--- highest note, or the highest note when its rows are hidden, with the
--- rows that are left shared over and under the notes. Nil for the top
--- when there are no notes.
function M.fit(used: {integer: boolean}, shown: integer): contracts.PitchFolds, integer
  local folds = roll_rows.fit(used, shown)
  local rows = roll_rows.rows(folds, used)
  local lo, hi: integer, integer
  for p in pairs(used) do
    lo, hi = math.min(lo or p, p), math.max(hi or p, p)
  end
  if not hi then
    return folds, nil
  end
  local function open_row(pitch: integer, near: integer): integer
    local at = rows.index[pitch]
    return at and rows.list[at].count == 1 and at or rows.index[near]
  end
  local top = open_row(math.min(127, hi + 1), hi)
  local bottom = open_row(math.max(0, lo - 1), lo)
  local spare = math.max(0, shown - (bottom - top + 1))
  return folds, rows.list[math.max(1, top - spare // 2)].pitch
end

--- The columns a beat of `win` (the window that acts when not given): its
--- own after a fit or a zoom, else `paw.opt.note_zoom`.
function M.zoom(win?: Window): number
  win = win or M.window()
  return win and win.note_zoom or opt.note_zoom
end

--- Set the columns a beat of `win` (the window that acts when nil), from
--- 0.125 to 64. Without a window, `paw.opt.note_zoom`.
function M.set_zoom(win: Window, zoom: number)
  win = win or M.window()
  zoom = util.clamp(zoom, ZOOM_MIN, ZOOM_MAX)
  if win then
    win.note_zoom = zoom
  else
    opt.note_zoom = zoom
  end
end

--- The grid that one draw made, for the draw it is of (`paw.ui.draws`),
--- the window drawn and the zoom it was made with: a draw reads the grid
--- many times, and the options and the meter that the grid reads do not
--- change during a draw.
local record KeptGrid
  draw: integer
  drawing: Window
  zoom: number
  grid: timegrid.Grid
end
local kept: KeptGrid

--- The note grid of `win` (the window that acts when not given): the setting of the note editors
--- (`paw.opt.note_grid`) at the zoom of the window, with the meter and
--- the swing of the song. Its lines start again at each bar of the song.
--- The folds and the scope of the arrange view are not the roll's.
function M.grid(win?: Window): timegrid.Grid
  local zoom = M.zoom(win)
  local u = paw.ui
  local drawing = u.drawing_win
  if not drawing then
    return timegrid.window({note = true, bare = true, zoom = zoom})
  end
  local k = kept
  if not (k and k.draw == u.draws and k.drawing == drawing and k.zoom == zoom) then
    k = {draw = u.draws, drawing = drawing, zoom = zoom}
    k.grid = timegrid.window({note = true, bare = true, zoom = zoom})
    kept = k
  end
  return k.grid
end

--- The step of the note grid of `win` in beats (the window that acts when
--- nil), at beat `at` of the song (paw/timegrid.tl, `step_of`).
function M.step(win: Window, at?: number): number
  return timegrid.step_of(M.grid(win), at)
end

return M
