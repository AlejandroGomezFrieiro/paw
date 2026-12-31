--- The signs of a score on the engraved page. The rows of `notation.signs`
--- name the glyphs, the lines and the words; this module draws them, and
--- `notation.engrave` and `notation.skyline` give the place.
---
--- Lengths are in pixels, but for those of a glyph, which are in staff
--- spaces. An ink (`notation.engrave`) keeps what is drawn.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.signs")
local values = require("notation.sign_value")

local type Sign = signs.Sign
local type Shown = signs.Shown

local record Note
  pos: integer
end

local record Source
  id: string
end

local record Link
  shown: Shown
end

local record Event
  kind: string
  --- The rest of a whole bar, which is in the middle of it.
  whole: boolean
  --- The chord is of a lower voice, whose signs go under the staff.
  under: boolean
  rest_marks: {string: string}
  start: number
  length: number
  base: number
  notes: {Note}
  source: Source
  arpeggio: string
  detached: boolean
  art: {string: signs.Kept}
  late: {string: signs.Kept}
  late_of: string
  --- The slurs and the slides that start here.
  links: {Link}
end

local record Glyph
  --- Its box in staff spaces, up from its origin: left, bottom, right, top.
  bbox: {number}
end

local record Font
  glyphs: {string: Glyph}
end

--- The letters of a kind of text (`notation.engrave`).
local record Letters
  face: string
end

--- The sizes of the style of the score (`notation.look`).
local record Look
  finger_size: number
  glissando_size: number
end

local record Style
  look: Look
  letters: {string: Letters}
  --- The staff space, and the widths of a line and of a hairpin.
  sp: number
  line: number
  hairpin: number
  font: Font
  ink: string
  accent: string
end

local type Step = number | string

local record Ink
  glyph: function(Ink, Style, number, number, string, string, scale?: number)
  path: function(Ink, {Step}, string, number)
  text: function(Ink, number, number, string, string, number, Letters)
end

--- A glyph beside a head, and how far it is moved.
local record Near
  sign: Sign
  glyph: string
  away: integer
  outside: boolean
end

--- A sign that `notation.skyline` places: over a chord, or a line of a staff.
local record Item
  sign: Sign
  shown: Shown
  --- Whether what stands over a staff goes under it: of the lower voice.
  below: boolean
  ghost: boolean
  x: number
  x1: number
  --- Whether a line starts and ends on this system.
  starts: boolean
  ends: boolean
  words: number
end

--- What `add` of `notation.skyline` takes.
local record Found
  at: number
  staff: integer
  sign: Sign
  shown: Shown
  event: string
  id: string
  below: boolean
  order: number
  lift: number
  ghost: boolean
end

local record Measure
  staves: {{Event}}
  ghost: boolean
end

--- The page around a chord: the first free pixel on each side of its heads, the
--- pixel of the next note, the heights of its lowest and its highest head, and
--- the height of the top line of the staff.
local record Beside
  left: number
  right: number
  next: number
  low: number
  high: number
  top: number
  --- The upper edge of the highest beam that goes through a box
  --- (`x0, y0, x1, y1`), or nil.
  beam: function(number, number, number, number): number
end

local record M
  type Item = Item
end

local min, max = math.min, math.max

--- The size of the numbers of the fingers that the glyphs of the font have
--- at their full size, in staff spaces.
local FINGERS = 1.4

--- The least length of a slide between two heads, in staff spaces.
local SLIDE = 1.6

local function round(v: number): number
  return math.floor(v + 0.5)
end

local function box(st: Style, name: string): {number}
  local found = st.font.glyphs[name]
  return found and found.bbox or {0, 0, 0, 0}
end

local function width(st: Style, name: string): number
  local bb = box(st, name)
  return (bb[3] - bb[1]) * st.sp
end

local function shown(ev: Event): {Shown}
  return signs.shown(ev as signs.Event)
end

--- What the page draws of the signs of a chord, as text.
function M.signature(ev: Event): string
  local list = shown(ev)
  if #list == 0 then
    return ""
  end
  local out: {string} = {}
  for i, one in ipairs(list) do
    out[i] = table.concat({one.sign.name, one.value or "", one.second or "", one.away}, "=")
  end
  return table.concat(out, "+")
end

--- The glyph of the heads of a chord that has a sign for them, or nil.
function M.head(ev: Event): string
  for _, one in ipairs(shown(ev)) do
    local heads = one.sign.page.heads
    if heads then
      local base = ev.base or 1
      return heads[base >= 4 and 3 or base >= 2 and 2 or 1]
    end
  end
  return nil
end

--- The glyph on the stem of a chord, or nil.
function M.on_stem(ev: Event): string
  for _, one in ipairs(shown(ev)) do
    if one.sign.page.at == "stem" then
      return one.sign.page.values[tonumber(one.value) as integer]
    end
  end
  return nil
end

--- The glyphs beside the heads of a chord, the nearest first, without `Above` or
--- `Below`, or nil for none.
function M.near(ev: Event): {Near}
  local out: {Near}
  for _, one in ipairs(shown(ev)) do
    local page = one.sign.page
    if page.at == "near" then
      out = out or {}
      out[#out + 1] = {sign = one.sign, glyph = page.glyph, away = one.away, outside = page.outside}
    end
  end
  return out
end

--- How much room the signs of a chord take left and right of its heads.
function M.room(st: Style, ev: Event): number, number
  local left, right = 0.0, 0.0
  if ev.arpeggio then
    left = 1.1 * st.sp
  end
  for _, one in ipairs(shown(ev)) do
    local page = one.sign.page
    if page.at == "before" then
      left = left + width(st, page.glyph) + 0.2 * st.sp
    elseif page.at == "after" or page.at == "gap" then
      right = right + width(st, page.glyph) + 0.4 * st.sp
    end
  end
  for _, link in ipairs(ev.links or {}) do
    if link.shown.sign.page.at == "slope" then
      right = right + SLIDE * st.sp
      break
    end
  end
  return left, right
end

--- A wave or a zigzag from one point to another, `high` pixels each side of the
--- straight line.
local function wave(x0: number, y0: number, x1: number, y1: number, half: number, high: number): {Step}
  local out: {Step} = {"M", x0, y0}
  local length = math.sqrt((x1 - x0) ^ 2 + (y1 - y0) ^ 2)
  local steps = max(2, math.floor(length / half + 0.5))
  local nx, ny = -(y1 - y0) / length, (x1 - x0) / length
  for i = 1, steps do
    local t = i / steps
    local side = i == steps and 0 or (i % 2 == 1 and high or -high)
    out[#out + 1] = "L"
    out[#out + 1] = x0 + (x1 - x0) * t + nx * side
    out[#out + 1] = y0 + (y1 - y0) * t + ny * side
  end
  return out
end

--- Draw the arpeggio of a chord left of `x`, from its lowest head at `low` to
--- its highest at `high`. Returns how much room it takes.
function M.roll(out: Ink, st: Style, ev: Event, x: number, low: number, high: number, colour: string): number
  local sign = signs.arpeggio(ev.arpeggio)
  if not sign then
    return 0
  end
  local s = st.sp
  local y0, y1 = high - 0.6 * s, low + 0.6 * s
  local ax = x - 0.3 * s
  local pen = max(1, 0.13 * s)
  if sign.page.bracket then
    local hook = ax + 0.35 * s
    out:path({"M", hook, y0, "L", ax - 0.2 * s, y0, "L", ax - 0.2 * s, y1, "L", hook, y1}, colour, pen)
    return 1.1 * s
  end
  local points: {Step} = {"M", ax, y1}
  local k, y = 0, y1
  while y > y0 do
    y = y - 0.5 * s
    k = k + 1
    points[#points + 1] = "L"
    points[#points + 1] = ax + (k % 2 == 1 and 0.3 or -0.3) * s
    points[#points + 1] = y
  end
  out:path(points, colour, pen)
  local arrow = sign.page.arrow
  if arrow then
    local tip = arrow > 0 and y or y1
    local back = tip + arrow * 0.6 * s
    out:path({"M", ax - 0.45 * s, back, "L", ax, tip, "L", ax + 0.45 * s, back}, colour, pen)
  end
  return 1.1 * s
end

--- Draw the signs left and right of the heads of a chord and in the gap after
--- it, and tell `drawn` of each. Returns how much room those on the left take.
function M.beside(out: Ink, st: Style, ev: Event, at: Beside, colour: string, drawn: function(Sign)): number
  local s = st.sp
  local left, right = at.left, at.right
  local waits = 0.0
  for _, one in ipairs(shown(ev)) do
    if one.sign.page.at == "gap" then
      waits = waits + width(st, one.sign.page.glyph) + 0.4 * s
    end
  end
  for _, one in ipairs(shown(ev)) do
    local page = one.sign.page
    local bb = page.glyph and box(st, page.glyph)
    local lift = one.away * s / 2
    if page.at == "before" then
      left = left - (bb[3] - bb[1]) * s - 0.2 * s
      out:glyph(st, round(left - bb[1] * s), round(at.low - lift), page.glyph, colour)
      drawn(one.sign)
    elseif page.at == "after" then
      out:glyph(st, round(right + (0.2 - bb[1]) * s), round(at.high - lift), page.glyph, colour)
      right = right + (bb[3] - bb[1] + 0.2) * s
      drawn(one.sign)
    elseif page.at == "gap" then
      local x = max(right + 0.2 * s, at.next - waits)
      local middle, half = (bb[2] + bb[4]) / 2 * s, (bb[4] - bb[2]) / 2 * s
      local beam = at.beam(x - 0.2 * s, at.top - half, x + (bb[3] - bb[1] + 0.2) * s, at.top + half)
      local y = beam and beam - half - 0.3 * s or at.top
      out:glyph(st, round(x - bb[1] * s), round(y + middle - lift), page.glyph, colour)
      right, waits = x + (bb[3] - bb[1]) * s, waits - (bb[3] - bb[1] + 0.4) * s
      drawn(one.sign)
    end
  end
  return at.left - left
end

--- The signs over the chords of a measure, for `notation.skyline`.
function M.collect(m: Measure, sp: number, add: function(Found))
  for staff, evs in ipairs(m.staves) do
    for _, ev in ipairs(evs) do
      for _, one in ipairs(shown(ev)) do
        local mark = ev.rest_marks and ev.rest_marks[one.sign.name]
        if one.sign.page.at == "over" then
          add(
            {
              at = ev.start + (ev.whole and ev.length / 2 or 0),
              staff = staff,
              sign = one.sign,
              shown = one,
              event = not mark and (ev.late_of or ev.source and ev.source.id) or nil,
              id = mark,
              below = ev.under,
              order = 11 + (one.sign.page.order or 50) / 20,
              lift = one.away * sp / 2,
              ghost = m.ghost,
            }
          )
        end
      end
    end
  end
end

local function colour_of(st: Style, item: Item): string
  return item.ghost and st.accent or st.ink
end

--- Draw a sign over a chord: its glyph, the digits of its value from the lowest
--- up, or the name of a sign whose row is gone.
function M.over(out: Ink, st: Style, item: Item)
  local page, colour = item.sign.page, colour_of(st, item)
  local second = values.glyph(item.sign.second, item.shown.second)
  local name = page.glyph
  if item.below and name and st.font.glyphs[(name:gsub("Above$", "Below"))] then
    name = name:gsub("Above$", "Below")
  end
  if page.digits then
    local size = st.look.finger_size / FINGERS
    local unit = st.sp * size
    local y = 0.0
    for digit in (item.shown.value or ""):gmatch("%d") do
      local number = page.digits .. digit
      local bb = box(st, number)
      out:glyph(st, round(item.x - (bb[1] + bb[3]) / 2 * unit), round(y + bb[2] * unit), number, colour, size)
      y = y - (bb[4] - bb[2] + 0.25) * unit
    end
  elseif name then
    local bb = box(st, name)
    out:glyph(st, round(item.x - (bb[1] + bb[3]) / 2 * st.sp), 0, name, colour)
    if second then
      local small = box(st, second)
      local size = 0.7
      local x = item.x - (small[1] + small[3]) / 2 * size * st.sp
      out:glyph(st, round(x), round(-(bb[4] + 0.2 - small[2] * size) * st.sp), second, colour, size)
    end
  else
    out:text(round(item.x), -item.words, item.sign.name, colour, item.words, st.letters.technique)
  end
end

--- The room that a line needs from the head at its start to the one at its end: its
--- glyph, a stroke, and what ends it.
function M.least(st: Style, one: Shown): number
  local page = one.sign.page
  return width(st, page.glyph) + width(st, page.stop) + 1.2 * st.sp
end

--- Draw a line of a staff from `item.x` to `item.x1`: its glyph (in brackets
--- where it goes on in a new system), its stroke and its end.
function M.line(out: Ink, st: Style, item: Item)
  local page, colour, s = item.sign.page, colour_of(st, item), st.sp
  local x, x1 = item.x, item.x1
  local above = not item.below and page.side ~= "below"
  local y = 0.0
  local pen = max(1, st.hairpin)
  if page.glyph then
    local bb = box(st, page.glyph)
    local size = item.starts and 1 or 0.75
    out:glyph(st, round(x - bb[1] * s * size), 0, page.glyph, colour, size)
    if item.sign.octaves then
      y = above and -(bb[4] * size) * s + pen or 0
    elseif page.stroke == "wiggle" then
      y = -(bb[2] + bb[4]) / 2 * s * size
    end
    x = x + ((bb[3] - bb[1]) * size + 0.3) * s
    local second = item.starts and values.glyph(item.sign.second, item.shown.second)
    if second then
      local small = box(st, second)
      out:glyph(st, round(x - small[1] * 0.7 * s), 0, second, colour, 0.7)
      x = x + ((small[3] - small[1]) * 0.7 + 0.3) * s
    end
  end
  if page.hook and not page.glyph and item.starts then
    out:path({"M", x, y, "L", x, y + (above and 1 or -1) * 0.9 * s}, colour, pen)
  end
  local stop = item.ends and page.stop
  if stop then
    x1 = max(x + 0.2 * s, x1 - width(st, stop))
    out:glyph(st, round(x1 - box(st, stop)[1] * s), 0, stop, colour)
  end
  if x1 - x < 0.5 * s or page.stroke == "none" or not page.stroke then
    return
  end
  if page.stroke == "wiggle" then
    out:path(wave(x, y, x1, y, 0.45 * s, 0.22 * s), colour, max(1, 0.15 * s))
  elseif page.stroke == "dashed" then
    local dash, gap = 0.7 * s, 0.5 * s
    local at = x
    while at < x1 - 0.2 * s do
      out:path({"M", at, y, "L", min(x1, at + dash), y}, colour, pen)
      at = at + dash + gap
    end
  else
    out:path({"M", x, y, "L", x1, y}, colour, pen)
  end
  if page.hook and item.ends then
    out:path({"M", x1, y, "L", x1, y + (above and 1 or -1) * 0.9 * s}, colour, pen)
  end
end

--- Draw a line from the head at `x0`, `y0` to the one at `x1`, `y1`, with its
--- words over it where there is room for them.
function M.slope(
  out: Ink,
  st: Style,
  one: Shown,
  from: {number},
  to: {number},
  text_width: function(string, number, Letters): number,
  colour: string
)
  local s, sign = st.sp, one.sign
  local x0, y0, x1, y1 = from[1], from[2], to[1], to[2]
  if sign.page.stroke == "wiggle" then
    out:path(wave(x0, y0, x1, y1, 0.4 * s, 0.2 * s), colour, max(1, 0.13 * s))
  else
    out:path({"M", x0, y0, "L", x1, y1}, colour, max(1, 0.13 * s))
  end
  local text = sign.page.text and signs.words(one)
  local words, how = round(st.look.glissando_size * s), st.letters.glissando
  local wide = text and text_width(text, words, how) or 0
  if text and x1 - x0 > wide + s then
    local x = (x0 + x1 - wide) / 2
    out:text(round(x), round(min(y0, y1) - 1.3 * words - 0.2 * s), text, colour, words, how)
  end
end

return M
