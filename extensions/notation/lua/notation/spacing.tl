--- How far apart the notes of a bar are, as an engraver spaces them.
---
--- The bar has a column for each time at which something starts, and one
--- for its end. Between two columns is a spring: as long as the value of
--- the notes asks for (`M.units`: twice the value takes `note-spacing-ratio`
--- times the room), more or less as its line is stretched or squeezed.
--- Between two signs on one staff is a rod that nothing makes shorter: what
--- the first reaches to the right, what the next reaches to the left, and
--- room between them. So a bar with many signs takes its room from the calm
--- bars of its line, and signs on two staves never push each other apart.
---
---   spacing.measure(m, o)          the springs and the rods of a bar
---   spacing.place(springs, force)  its columns with its springs drawn out
---   spacing.fit(list, width)       the force that makes a line so wide

--- What stands at a time on one staff.
local record Event
  start: number
  length: number
end

--- A bar with the events of each staff.
local record Measure
  start: number
  length: number
  staves: {{Event}}
end

--- How far an event reaches from the middle of its heads, in px: its notes
--- with their signs, and its lyrics.
local type Reach = function(ev: Event): number, number, number, number

--- A sign over or under a staff that shares its line with others, such as
--- a dynamic or a chord symbol.
local record Sign
  start: number
  left: number
  right: number
end

--- A sign along a staff from one time to another in the bar, such as an
--- octave line, and the least length that it has.
local record Span
  start: number
  stop: number
  length: number
end

local record Options
  --- The least room from the barline to the first column.
  lead: number
  --- Where the signs at the start of the bar end.
  from: number
  --- The room of a repeat sign or a barline at its end.
  stop: number
  --- The least room between two signs.
  gap: number
  --- The room after the last spring.
  tail: number
  --- The least length of the springs together.
  least: number
  --- The length of the spring for a number of beats.
  unit: function(beats: number): number
  reach: Reach
  --- The signs that share a line, for each line.
  lines: {{Sign}}
  spans: {Span}
end

--- The columns of a bar. `rods[i]` holds the rods that end at column `i`,
--- in pairs: the column where it starts (0 is the left edge of the bar),
--- and its length.
local record Springs
  times: {number}
  lead: number
  tail: number
  units: {number}
  rods: {{number}}
end

local record M
  type Springs = Springs
  type Options = Options
  type Span = Span
  type Measure = Measure
end

local max, floor = math.max, math.floor

--- The least time between two columns, in parts of a beat.
local GRAIN = 4096

--- The rod from column `from` to the column whose rods these are, if it is
--- longer than the one that is there.
local function add_rod(rods: {number}, from: integer, length: number)
  for i = 1, #rods, 2 do
    if rods[i] == from then
      rods[i + 1] = max(rods[i + 1], length)
      return
    end
  end
  rods[#rods + 1], rods[#rods + 2] = from, length
end

--- The times at which something starts in a bar, and the column of each.
local function columns_of(m: Measure, lines: {{Sign}}, spans: {Span}): {number}, {integer: integer}
  local times, seen: {number}, {integer: boolean} = {}, {}
  local function add(start: number)
    local key = floor(start * GRAIN + 0.5)
    if not seen[key] then
      seen[key], times[#times + 1] = true, start
    end
  end
  for _, evs in ipairs(m.staves) do
    for _, ev in ipairs(evs) do
      add(ev.start)
    end
  end
  for _, line in ipairs(lines) do
    for _, sign in ipairs(line) do
      add(sign.start)
    end
  end
  local stop = m.start + m.length
  for _, span in ipairs(spans) do
    add(span.start)
    if span.stop < stop - 1 / GRAIN then
      add(span.stop)
    end
  end
  table.sort(times)
  local column: {integer: integer} = {}
  for i, t in ipairs(times) do
    column[floor(t * GRAIN + 0.5)] = i
  end
  times[#times + 1] = stop
  return times, column
end

--- The length of the spring after each column. Where values of two staves
--- cross, a spring is the share of the shortest value that sounds there: a
--- quarter under three triplets is as wide as the triplets.
local function units_of(m: Measure, o: Options, times: {number}, column: {integer: integer}): {number}
  local shortest: {number} = {}
  for _, evs in ipairs(m.staves) do
    for _, ev in ipairs(evs) do
      local i, stop = column[floor(ev.start * GRAIN + 0.5)], ev.start + ev.length - 1 / GRAIN
      while times[i + 1] and times[i] < stop do
        shortest[i] = math.min(shortest[i] or math.huge, ev.length)
        i = i + 1
      end
    end
  end
  local units, total: {number}, number = {}, 0
  for i = 1, #times - 1 do
    local beats = times[i + 1] - times[i]
    local value = max(beats, shortest[i] or 0)
    units[i] = o.unit(value) * beats / max(value, 1 / GRAIN)
    total = total + units[i]
  end
  if #units > 0 and total < o.least then
    units[#units] = units[#units] + o.least - total
  end
  return units
end

--- What stands in one line, by its column: how far it reaches left and
--- right.
local record Line
  left: {integer: number}
  right: {integer: number}
end

local function line_of(): Line
  return {left = {}, right = {}}
end

local function put(line: Line, column: integer, left: number, right: number)
  line.left[column] = max(line.left[column] or left, left)
  line.right[column] = max(line.right[column] or right, right)
end

--- The rods between what stands in one line, from `from` at the left edge
--- of the bar to `stop` before its end, with `gap` between two.
local function add_line(rods: {{number}}, line: Line, from: number, gap: number, stop: number)
  local before, reach = 0, from
  local last = #rods
  for i = 1, last - 1 do
    if line.left[i] then
      add_rod(rods[i], before, reach + gap + line.left[i])
      before, reach = i, line.right[i]
    end
  end
  if before > 0 then
    add_rod(rods[last], before, reach + gap + stop)
  end
end

--- The springs and the rods of a bar.
function M.measure(m: Measure, o: Options): Springs
  local lines = o.lines or {}
  local spans = o.spans or {}
  local times, column = columns_of(m, lines, spans)
  local units = units_of(m, o, times, column)
  local rods: {{number}} = {}
  for i = 1, #times do
    rods[i] = {}
  end
  for _, evs in ipairs(m.staves) do
    local notes, sung: Line, Line = line_of(), nil
    for _, ev in ipairs(evs) do
      local i = column[floor(ev.start * GRAIN + 0.5)]
      local left, right, sung_left, sung_right = o.reach(ev)
      put(notes, i, left, right)
      if sung_left then
        sung = sung or line_of()
        put(sung, i, sung_left, sung_right)
      end
    end
    add_line(rods, notes, o.from, o.gap, o.stop)
    if sung then
      add_line(rods, sung, o.from, 0, 0)
    end
  end
  for _, signs in ipairs(lines) do
    local line = line_of()
    for _, sign in ipairs(signs) do
      put(line, column[floor(sign.start * GRAIN + 0.5)], sign.left, sign.right)
    end
    add_line(rods, line, 0, 0, 0)
  end
  for _, span in ipairs(spans) do
    local first, last = column[floor(span.start * GRAIN + 0.5)], column[floor(span.stop * GRAIN + 0.5)]
    add_rod(rods[last or #times], first, span.length)
  end
  return {times = times, lead = o.lead, tail = o.tail, units = units, rods = rods}
end

--- The place of each column of a bar with `force` times the length of each
--- spring, in `into`: its last one is the width of the bar. Returns the
--- width, and how much of it the springs hold.
function M.place(springs: Springs, force: number, into?: {number}): number, number
  local xs, held: {number}, {number} = into or {}, {}
  local units, rods, last = springs.units, springs.rods, #springs.times
  for i = 1, last do
    local x, spring: number, number
    if i == 1 then
      x, spring = springs.lead, 0
    else
      x, spring = xs[i - 1] + force * units[i - 1], held[i - 1] + units[i - 1]
    end
    if i == last then
      x = x + springs.tail
    end
    local list = rods[i]
    for k = 1, #list, 2 do
      local from = list[k] as integer
      local at = (from > 0 and xs[from] or 0) + list[k + 1]
      if at > x then
        x, spring = at, from > 0 and held[from] or 0
      end
    end
    xs[i], held[i] = x, spring
  end
  return xs[last], held[last]
end

--- The force that makes bars side by side `width` px wide together, or 0
--- when their rods alone are wider. The width grows with the force in
--- straight pieces that only get steeper, so each step lands on the far
--- side of the answer or on it, and a few steps reach it.
function M.fit(list: {Springs}, width: number, from?: number): number
  local force = from or 1
  for _ = 1, 30 do
    local total, spring = 0.0, 0.0
    for _, springs in ipairs(list) do
      local w, s = M.place(springs, force)
      total, spring = total + w, spring + s
    end
    local over = total - width
    if math.abs(over) < 0.01 or force <= 0 and over > 0 then
      break
    end
    if spring > 0 then
      force = max(0, force - over / spring)
    elseif over > 0 then
      return 0
    else
      force = 2 * force + 1
    end
  end
  return force
end

return M
