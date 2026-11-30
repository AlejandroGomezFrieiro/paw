--- The cells of the drum grid: the cells of the song's grid over the span
--- of a clip. The grid is `paw.timegrid` with the step of the drum grid as
--- its setting, and the meter and the swing of the song. So its lines start
--- again at each bar of the song, also in a clip that starts between two
--- lines. The start and the end of the clip are lines: a clip that starts
--- or ends between two lines of the song has a short first or last cell.
---
--- A cell view keeps its cursor on a line, so the cursor is a cell. A hit
--- is in the cell that holds its start. A hit after the start of its cell
--- is off the grid, and the grid marks it in its cell.
local type timegrid = require("paw.timegrid")

local TPQ = paw.timegrid.TPQ

--- The cells of a clip. Ticks are ticks of the song. A place is the
--- number of a cell from 0. The place after the last cell is the end of
--- the clip, so that a selection can reach the end.
local record Cells
  --- The start of each cell, in order: the first is the start of the clip.
  lines: {integer}
  --- The start and the end of the clip.
  lo: integer
  hi: integer
  grid: timegrid.Grid
end

local CellsMeta = Cells as metatable<Cells>
CellsMeta.__index = Cells

local record M
  type Cells = Cells
end

--- The cells of a clip from beat `start` of the song, `length` beats
--- long, on a grid of `step` beats.
function M.of(start: number, length: number, step: number): Cells
  local lo = paw.timegrid.tick(start)
  local hi = math.max(lo + 1, paw.timegrid.tick(start + length))
  local grid = paw.timegrid.window({note = true, setting = step, scope = {from = lo, to = hi}})
  local cells: Cells = {lines = grid:lines(lo, hi, math.huge as integer), lo = lo, hi = hi, grid = grid}
  return setmetatable(cells, CellsMeta)
end

--- How many cells there are.
function Cells:count(): integer
  return #self.lines
end

--- The place of the cell that holds tick `t`. A tick at or after the end
--- of the clip is the place after the last cell, and one before the start
--- is the first cell.
function Cells:place(t: integer): integer
  local lines = self.lines
  if t >= self.hi then
    return #lines
  end
  local lo, hi = 1, #lines
  while lo < hi do
    local mid = (lo + hi + 1) // 2
    if lines[mid] <= t then
      lo = mid
    else
      hi = mid - 1
    end
  end
  return lo - 1
end

--- The tick where the cell at `place` starts: the end of the clip after
--- the last cell.
function Cells:start(place: integer): integer
  return self.lines[place + 1] or self.hi
end

--- The tick where the cell at `place` ends.
function Cells:finish(place: integer): integer
  return self.lines[place + 2] or self.hi
end

--- A tick of the song as a beat of the clip.
function Cells:beat(t: integer): number
  return (t - self.lo) / TPQ
end

--- A beat of the clip as a tick of the song.
function Cells:tick(beat: number): integer
  return self.lo + paw.timegrid.tick(beat)
end

--- The place of the cell that holds a beat of the clip.
function Cells:at(beat: number): integer
  return self:place(self:tick(beat))
end

--- Where the cell at `place` starts, and how long it is, in beats of the
--- clip.
function Cells:span(place: integer): number, number
  local from = self:start(place)
  return self:beat(from), (self:finish(place) - from) / TPQ
end

--- True when a beat of the clip is after the start of its cell.
function Cells:off(beat: number): boolean
  local t = self:tick(beat)
  return t ~= self:start(self:place(t))
end

--- What the cell at `place` starts on: "bar" on a bar line of the song,
--- "beat" on a beat, else nil.
function Cells:line(place: integer): string
  local t = self:start(place)
  if self.grid:bar(t) == t then
    return "bar"
  elseif t % TPQ == 0 then
    return "beat"
  end
end

return M
