--- Where the signs of a score stand in cells, and how they are drawn. The rows
--- of `notation.signs` say what a sign looks like; this module gives its
--- place. A position is a staff step from the bottom line of the staff, and a
--- row of the panel is `step` of them.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.signs")

local type Sign = signs.Sign
local type Shown = signs.Shown

local record Note
  pos: integer
end

local record Event
  kind: string
  notes: {Note}
  --- With two voices in the bar, whether the chord is of the lower one: its signs
  --- go under the staff, and those of the upper one over it.
  under: boolean
  --- How far a rest is moved from the middle line.
  shift: integer
  stem: integer
  base: number
  arpeggio: string
  detached: boolean
  art: {string: signs.Kept}
  late: {string: signs.Kept}
end

--- A sign of a chord and its position. `under` draws a position between two rows
--- on the lower one.
local record Place
  shown: Shown
  pos: integer
  under: boolean
end

--- A line or a mark of a staff, as the layout draws it.
local record Mark
  kind: string
  value: string
  staff: integer
  at: number
  to: number
  sign: Sign
  shown: Shown
  --- Of two players on one staff: a loudness of the first that goes over it, and
  --- a line or a technique of the second that goes under it.
  over: boolean
  below: boolean
end

local record Look
  fg: string
  bold: boolean
  italic: boolean
end
local type Style = string | Look

--- What draws text on the panel.
local record Canvas
  text: function(self: Canvas, x: integer, y: integer, text: string, style: Style): integer
end

--- Where a chord is on the panel.
local record Spot
  --- The column of its heads, the first one free on their right, and the last one
  --- free on their left.
  x: integer
  right: integer
  left: integer
  --- The column of the next note.
  next: integer
  step: integer
  above: function(pos: integer): integer
  below: function(pos: integer): integer
  style: function(shown: Shown): Style
end

local record M
  type Place = Place
  type Event = Event
  type Mark = Mark
end

local function cell(shown: Shown, hollow?: boolean): string
  return signs.cell(shown, paw.opt.ascii as boolean, hollow)
end

--- Whether an event draws a sign.
function M.drawn(ev: Event): boolean
  return signs.drawn(ev as signs.Event)
end

--- The lowest and the highest position of a chord or a rest.
function M.extent(ev: Event): integer, integer
  if ev.notes and #ev.notes > 0 then
    return ev.notes[1].pos, ev.notes[#ev.notes].pos
  end
  local middle = 4 + (ev.shift or 0)
  return middle - 2, middle + 2
end

--- Where the signs of a chord start: whether those beside its heads are under them,
--- the first position beside the heads, and the first over or under the staff.
local function sides(ev: Event, step: integer): boolean, integer, integer
  local low, high = M.extent(ev)
  local stem = ev.stem or 0
  local out_there = ev.under and math.min(low - 2 * step, stem < 0 and low - 6 * step or -2)
    or math.max(high + 2 * step, stem > 0 and high + 6 * step or 10)
  if ev.under ~= nil then
    return ev.under, out_there, out_there
  end
  local below = (ev.stem or 1) > 0
  return below, below and low - 2 or high + 2, out_there
end

--- The signs of a chord that stand over it or under it, with their positions: those
--- of the free side of its heads from the heads out, then those over the staff, or
--- under it for a lower voice. With two voices all signs of a chord are past its
--- stem, on the side of its voice.
function M.places(ev: Event, step: integer): {Place}
  local out: {Place} = {}
  local below, near, out_there = sides(ev, step)
  for _, shown in ipairs(signs.shown(ev as signs.Event)) do
    local at = shown.sign.page.at
    if at == "near" then
      out[#out + 1] = {shown = shown, pos = near + (below and -shown.away or shown.away), under = below}
      near = near + (below and -step or step)
      if below and ev.under then
        out_there = math.min(out_there, near)
      elseif not below and not ev.under then
        out_there = math.max(out_there, near)
      end
    elseif at == "over" or at == "stem" then
      out[#out + 1] = {shown = shown, pos = out_there + shown.away, under = ev.under}
      out_there = out_there + (ev.under and -2 or 2)
    elseif at == "gap" then
      out[#out + 1] = {shown = shown, pos = 10 + shown.away}
    end
  end
  return out
end

--- The first position past the signs beside the heads of a chord, and whether it is
--- under the chord.
function M.beside(ev: Event, step: integer): integer, boolean
  local below, pos = sides(ev, step)
  for _, place in ipairs(M.places(ev, step)) do
    if place.shown.sign.page.at ~= "gap" and math.abs(place.pos - pos) < step then
      pos = place.pos + (below and -step or step)
    end
  end
  return pos, below
end

--- The head that a sign gives to a chord in place of the usual one, or nil:
--- the text of a head on a row, and those of a head between two rows.
function M.head(ev: Event, hollow: boolean): string, {string}
  for _, shown in ipairs(signs.shown(ev as signs.Event)) do
    if shown.sign.page.at == "head" then
      return cell(shown, hollow), shown.sign.cell.space
    end
  end
  return nil, nil
end

--- Draw the signs of a chord, but for its heads. Returns the last column that is
--- free on its left.
function M.draw(canvas: Canvas, ev: Event, spot: Spot): integer
  local low, high = M.extent(ev)
  local left = spot.left
  local rolled = signs.arpeggio(ev.arpeggio)
  if rolled then
    local shown = signs.with(rolled)
    local style = spot.style(shown)
    for pos = low, high do
      canvas:text(left, spot.above(pos), cell(shown), style)
    end
    local arrow = rolled.page.arrow
    if arrow then
      canvas:text(left, spot.above(arrow > 0 and high + spot.step or low - spot.step), rolled.cell.stop, style)
    end
    left = left - 1
  end
  local right = spot.right
  for _, shown in ipairs(signs.shown(ev as signs.Event)) do
    local at = shown.sign.page.at
    if at == "before" then
      canvas:text(left, spot.above(low + shown.away), cell(shown), spot.style(shown))
      left = left - 1
    elseif at == "after" then
      canvas:text(right, spot.above(high + shown.away), cell(shown), spot.style(shown))
      right = right + 1
    end
  end
  local places = M.places(ev, spot.step)
  local waits = 0
  for _, place in ipairs(places) do
    if place.shown.sign.page.at == "gap" then
      waits = waits + paw.api.str_width(cell(place.shown))
    end
  end
  local gap = math.max(spot.right, spot.next - waits)
  for _, place in ipairs(places) do
    local text = cell(place.shown)
    local x = spot.x
    if place.shown.sign.page.at == "gap" then
      x, gap = gap, gap + paw.api.str_width(text)
    end
    canvas:text(x, (place.under and spot.below or spot.above)(place.pos), text, spot.style(place.shown))
  end
  return left
end

--- What the signs of chords take, by the list that `signs.shown` keeps.
local rooms: {{Shown}: {integer}} = setmetatable({}, {__mode = "k"})

--- The columns that the signs of a chord take left of its heads, beside an
--- arpeggio, and right of them.
function M.room(ev: Event): integer, integer
  local list = signs.shown(ev as signs.Event)
  local known = rooms[list]
  local form = paw.opt.ascii and 1 or 0
  if known and known[3] == form then
    return known[1], known[2]
  end
  local left, right = 0, 0
  for _, shown in ipairs(list) do
    local at = shown.sign.page.at
    if at == "before" then
      left = left + 1
    elseif at == "after" or at == "gap" then
      right = right + paw.api.str_width(cell(shown))
    else
      right = math.max(right, paw.api.str_width(cell(shown)) - 2)
    end
  end
  rooms[list] = {left, right, form}
  return left, right
end

--- What a line draws in `room` columns: its sign where it `starts`, the sign in
--- brackets where it goes on in a new system (`again`), and its end where it
--- `ends`.
function M.line(shown: Shown, room: integer, starts: boolean, again: boolean, ends: boolean): string
  local ascii = paw.opt.ascii as boolean
  local form = shown.sign.cell
  local name = signs.cell(shown, ascii)
  local head = starts and name or again and name ~= "" and "(" .. name .. ")" or ""
  local stop = ends and (ascii and form.ascii_stop or form.stop) or ""
  local width = paw.api.str_width as (function(string): integer)
  if width(head) + width(stop) > room then
    head = starts and name or ""
  end
  local fill = ascii and form.ascii_fill or form.fill or "-"
  return head .. fill:rep(math.max(0, room - width(head) - width(stop))) .. stop
end

--- The columns that a line needs from its start to its end: its sign, a stroke and
--- what ends it.
function M.least(shown: Shown): integer
  local ascii = paw.opt.ascii as boolean
  local form = shown.sign.cell
  local width = paw.api.str_width as (function(string): integer)
  return width(signs.cell(shown, ascii)) + width(ascii and form.ascii_stop or form.stop or "") + 1
end

--- The strokes that lean the other way in a line that goes down.
local LEAN: {string: string} = {["╱"] = "╲", ["/"] = "\\"}

--- Draw a line from the note at column `x0` and row `y0` to the one at `x1` and
--- `y1`, one character of its text in each column between the two heads. With no
--- sign it is the line of a slur between two staves.
function M.slope(canvas: Canvas, shown: Shown, x0: integer, y0: integer, x1: integer, y1: integer, style: Style)
  local from, to = x0 + 2, x1 - 1
  local ascii = paw.opt.ascii as boolean
  local stroke = ascii and "." or "·"
  if shown then
    stroke = ascii and shown.sign.cell.ascii_fill or shown.sign.cell.fill
  end
  if y1 > y0 then
    stroke = LEAN[stroke] or stroke
  end
  for x = from, to do
    canvas:text(x, math.floor(y0 + (y1 - y0) * (x - from + 1) / (to - from + 2) + 0.5), stroke, style)
  end
end

--- The row that the lines of a family share: its side of the staff and its name.
function M.lane(mk: Mark): string
  local side = mk.over and "above" or mk.below and "below" or mk.sign.page.side or "above"
  return side .. " " .. (mk.over and "dynamics" or mk.sign.family)
end

--- The lanes that the lines of a system need over and under each staff, the
--- nearest to the staff first. `staff_of` gives the staff of a mark in the
--- system, or nil.
function M.lanes(marks: {Mark}, staff_of: (function(Mark): integer)): {integer: {string}}, {integer: {string}}
  local over: {integer: {string}} = {}
  local under: {integer: {string}} = {}
  local known: {string: boolean} = {}
  for _, mk in ipairs(marks) do
    local staff = staff_of(mk)
    local lane = M.lane(mk)
    if staff and not known[staff .. lane] then
      known[staff .. lane] = true
      local side = lane:sub(1, 5) == "below" and under or over
      side[staff] = side[staff] or {}
      table.insert(side[staff], lane)
    end
  end
  for _, lanes in pairs(over) do
    table.sort(lanes, function(a: string, b: string): boolean return a > b end)
  end
  for _, lanes in pairs(under) do
    table.sort(lanes)
  end
  return over, under
end

return M
