--- The rows of the staff in cells: what each staff of a system gets, and
--- which rows of a system a low panel shows. A position is a staff step
--- from the bottom line of its staff; a row is one row of the panel.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.

local sign_cells = require("notation.sign_cells")

local type Event = sign_cells.Event
local type Mark = sign_cells.Mark

local record Measure
  start: number
  staves: {{Event}}
  marks: {Mark}
end

local record Label
  first: integer
  last: integer
end

local record Layout
  staves: {string}
  measures: {Measure}
  names: {string}
  labels: {Label}
end

local record Syllable
  text: string
end

--- A note that a link starts or ends at.
local record End
  measure: integer
end

--- What joins a syllable to a later note (`notation.lyrics`).
local record Link
  a: End
  b: End
  staff: integer
  verse: integer
end

--- What one staff needs beside its five lines.
local record Staff
  --- Rows of heads and signs above the top line, and below the bottom one.
  high: integer
  low: integer
  --- Rows of text above the highest of them: bar numbers, marks, a name.
  text: integer
  --- Whether its name is over it.
  named: boolean
  --- Lines of lyrics.
  words: integer
  --- Whether dynamics or hairpins go under it.
  dynamics: boolean
  --- The lanes of the lines over it and under it (`sign_cells.lane`), the
  --- nearest to the staff first.
  over: {string}
  under: {string}
  --- Rows under the last staff that the stems which go down take.
  stems: integer
end

--- The rows of one staff in its system: `top` from the system's first
--- row, `above` the top line, `under` the bottom one.
local record Band
  top: integer
  height: integer
  above: integer
  under: integer
  --- The row of the text marks, over the highest note, from `top`.
  text: integer
  --- The rows of the first verse and of the dynamics, from `top`, and
  --- whether there are dynamics.
  words: integer
  dynamics: integer
  verses: integer
  loud: boolean
  --- The row of the lines of each lane, from `top`.
  lanes: {string: integer}
end

local enum SignKind
  "number"
  "meter"
  "rehearsal"
  "ending"
  "tempo"
end

--- A sign on the row of bar numbers: `text` is the whole of it (of a
--- rehearsal mark, its name), and `at` the column that it wants, or 0.
local record Sign
  kind: SignKind
  text: string
  at: integer
end

--- The number of a bar and its signs, and the columns that they have.
local record Header
  --- The bar's first column, the barline after it, and the column that its
  --- signs end before.
  mx: integer
  bx: integer
  limit: integer
  --- The first column that the bars before left free.
  free: integer
  number: string
  --- Columns after the number that a sign of the bar itself takes.
  gap: integer
  signs: {Sign}
  --- What stands where text is cut away.
  cut: string
end

--- What is drawn where: a number or a sign.
local record Placed
  x: integer
  text: string
  kind: SignKind
end

local record M
  type Sign = Sign
  type Header = Header
  type Placed = Placed
  type SignKind = SignKind
  type Layout = Layout
  type Staff = Staff
  type Band = Band
  type Syllable = Syllable
  type Link = Link
  type Event = Event
end

local function rows_of(steps: integer, step: integer): integer
  return math.max(0, (steps + step - 1) // step)
end

--- The highest and the lowest position that the signs of a chord take.
local function reach(ev: Event, step: integer): integer, integer
  local low, high = sign_cells.extent(ev)
  if not sign_cells.drawn(ev) then
    return low, high
  end
  for _, place in ipairs(sign_cells.places(ev, step)) do
    low, high = math.min(low, place.pos), math.max(high, place.pos)
  end
  return low, high
end

--- The measures of a system, and how its layout is read.
local record Span
  layout: Layout
  --- The first and the last measure.
  from: integer
  to: integer
  --- The lyrics by event and what links them (`notation.lyrics`).
  shown: {Event: {integer: Syllable}}
  links: {Link}
  --- The staves of the score before the first one of this layout.
  before: integer
  --- The staff steps of one row, and the length of a stem.
  step: integer
  stem: integer
  --- Whether a mark goes under the staff that it is on.
  by_staff: boolean
  --- The staff of the score that is alone in the layout, or nil.
  only: integer
end

--- The staff of a system of `count` staves that a line is on, or nil. `only` is
--- the staff of the score that is alone in the system.
function M.staff_of(mk: Mark, count: integer, only: integer): integer
  local staff = mk.staff or 1
  if only then
    return staff == only and 1 or nil
  end
  return staff <= count and staff or nil
end

--- Whether a mark is on a row of its family: a line, and what stands on the other
--- side of the staff than usual.
local function has_lane(mk: Mark): boolean
  return mk.kind == "line" or mk.over or mk.below
end

--- What each staff of a system needs.
function M.needs(o: Span): {Staff}
  local layout, step = o.layout, o.step
  local out: {Staff} = {}
  for s = 1, #layout.staves do
    out[s] = {
      high = 0,
      low = 0,
      text = s == 1 and 1 or 0,
      words = 0,
      dynamics = false,
      over = {},
      under = {},
      stems = 0,
      named = false,
    }
  end
  local function staff_of(mk: Mark): integer
    return o.by_staff and math.max(1, math.min(mk.staff or 1, #out)) or 1
  end
  local start = layout.measures[o.from].start
  local lines: {Mark} = {}
  for k = 1, o.to do
    for _, mk in ipairs(layout.measures[k].marks or {}) do
      if has_lane(mk) then
        if k >= o.from or mk.to and mk.to > start then
          lines[#lines + 1] = mk
        end
      elseif k < o.from and (mk.kind == "cresc" or mk.kind == "dim") and mk.to > start then
        out[staff_of(mk)].dynamics = true
      end
    end
  end
  local over, under = sign_cells.lanes(lines, function(mk: Mark): integer return M.staff_of(mk, #out, o.only) end)
  for s, staff in ipairs(out) do
    staff.over, staff.under = over[s] or {}, under[s] or {}
  end
  for _, link in ipairs(o.links) do
    local staff = out[link.staff - o.before]
    if staff and link.a.measure <= o.to and link.b.measure >= o.from then
      staff.words = math.max(staff.words, link.verse)
    end
  end
  for k = o.from, o.to do
    local m = layout.measures[k]
    for s, events in ipairs(m.staves) do
      local staff = out[s]
      for _, ev in ipairs(events) do
        local sounds = ev.kind == "note" and ev.notes and #ev.notes > 0
        if sounds or sign_cells.drawn(ev) then
          local low, high = reach(ev, step)
          staff.low = math.max(staff.low, rows_of(-low, step))
          staff.high = math.max(staff.high, rows_of(high - 8, step))
        end
        if sounds then
          if s == #out and (ev.stem or 0) < 0 and (ev.base or 1) < 4 then
            staff.stems = math.max(staff.stems, rows_of(math.min(o.stem - ev.notes[1].pos, -4), step))
          end
          for verse in pairs(o.shown[ev] or {}) do
            staff.words = math.max(staff.words, verse)
          end
        end
      end
    end
    for _, mk in ipairs(m.marks or {}) do
      local on = staff_of(mk)
      local lane = has_lane(mk)
      if not lane and (mk.kind == "dyn" or mk.kind == "cresc" or mk.kind == "dim") then
        out[on].dynamics = true
      elseif mk.kind == "chord" then
        out[1].text = 2
      elseif not lane and (mk.kind == "text" or mk.kind == "technique") then
        out[on].text = math.max(out[on].text, on == 1 and 2 or 1)
      end
    end
  end
  for s = 1, #out do
    if (layout.names and layout.names[s] and layout.names[s] ~= "") then
      out[s].text, out[s].named = math.max(out[s].text, 1), true
    end
  end
  for _, label in ipairs(layout.labels or {}) do
    for s = label.first, math.min(label.last, #out) do
      out[s].text, out[s].named = math.max(out[s].text, 1), true
    end
  end
  return out
end

--- The bands of the staves of a system, one under the other: `lines` rows
--- for the five lines, at least `margin` rows above and below them, and a
--- row for each thing that a staff has. `grand` is a system of two staves,
--- where the words and the dynamics of the first are between them. With room,
--- the name of the first staff is over the numbers of the bars and the words.
function M.bands(needs: {Staff}, margin: integer, lines: integer, grand: boolean): {Band}
  local out: {Band} = {}
  local top = 0
  for s, staff in ipairs(needs) do
    local under_the_words = staff.words + (staff.dynamics and 1 or 0)
    local text = math.max(staff.text, s == 1 and staff.named and math.min(margin, 3) or 0)
    local above = math.max(margin, staff.high + #staff.over + text)
    local under = math.max(margin, staff.low + under_the_words + #staff.under)
    local words = under - under_the_words - #staff.under
    if not staff.dynamics and not grand and margin >= 2 and words > staff.low then
      words = words - 1
    end
    local lanes: {string: integer} = {}
    for i, lane in ipairs(staff.over) do
      lanes[lane] = above - staff.high - i
    end
    for i, lane in ipairs(staff.under) do
      lanes[lane] = above + lines + under - #staff.under + i - 1
    end
    out[s] = {
      top = top,
      height = above + lines + under,
      above = above,
      under = under,
      text = math.max(0, above - staff.high - #staff.over - 1),
      words = above + lines + words,
      dynamics = above + lines + under - #staff.under - 1,
      verses = staff.words,
      loud = staff.dynamics,
      lanes = lanes,
    }
    top = top + above + lines + under
  end
  return out
end

--- The rows at the end of the last staff that hold nothing, so that the
--- panel can cut them: less than a margin.
function M.spare(needs: {Staff}, bands: {Band}, margin: integer): integer
  local last, band = needs[#needs], bands[#bands]
  local used = last.low + last.words + (last.dynamics and 1 or 0) + #last.under
  return math.max(0, math.min(margin - 1, band.under - used))
end

--- What the vertical scroll of a system is made from. Rows count from the
--- system's first one.
local record Scroll
  bands: {Band}
  lines: integer
  --- The rows of the system, and of the panel.
  total: integer
  height: integer
  --- The staves of the cursor's instrument, the cursor's staff, and the
  --- first and the last row of the cursor.
  first: integer
  last: integer
  staff: integer
  cursor: integer
  foot: integer
  --- The row that the panel started at.
  from: integer
  --- Whether the staves beside the cursor's are wanted on the screen too.
  context: boolean
end

--- The first row of a system that the panel shows. As in Vim, it moves
--- only as far as it must, and the panel starts at the top of a staff. It
--- keeps the cursor's instrument on the screen, else the cursor's staff,
--- else its five lines, then one staff above and below where they fit, and
--- always the row of the cursor.
function M.scroll(o: Scroll): integer
  local bands, height = o.bands, o.height
  local function low(s: integer): integer
    return bands[s].top
  end
  local function high(s: integer): integer
    return bands[s].top + bands[s].height
  end
  local first, last = o.first, o.last
  if high(last) - low(first) > height then
    first, last = o.staff, o.staff
  end
  local lo, hi = low(first), high(last)
  if hi - lo > height then
    lo = lo + bands[o.staff].above
    hi = lo + o.lines
  end
  local from = 0
  if o.total > height then
    if o.context and lo == low(first) then
      local a, b = math.max(1, first - 1), math.min(#bands, last + 1)
      if high(b) - low(a) <= height then
        lo, hi = low(a), high(b)
      elseif high(b) - low(first) <= height then
        hi = high(b)
      elseif high(last) - low(a) <= height then
        lo = low(a)
      end
    end
    from = math.max(math.min(o.from, lo), hi - height)
    for _, band in ipairs(bands) do
      if band.top >= from and band.top <= lo then
        from = band.top
        break
      end
    end
    from = math.max(0, math.min(from, lo))
  end
  return math.max(math.min(from, o.cursor), o.foot - height + 1)
end

--- `scroll` for a panel that pins a row at its top when the scroll takes
--- the row `header` of the system away. Returns the first row of the system
--- under that row, and whether the row is pinned. The staff of the cursor
--- comes first: a panel that cannot hold it and one more row pins nothing.
function M.pinned(o: Scroll, header: integer): integer, boolean
  local from = M.scroll(o)
  if from <= header or o.bands[o.staff].height >= o.height then
    return from, false
  end
  o.height = o.height - 1
  local under = M.scroll(o)
  o.height = o.height + 1
  if under <= header then
    return from, false
  end
  return under, true
end

local function width(text: string): integer
  return paw.api.str_width(text)
end

--- A text in at most `room` columns, with `sign` where the rest is cut away.
function M.cut(text: string, room: integer, sign: string): string
  if width(text) <= room then
    return text
  end
  return paw.util.cut(text, math.max(0, room - width(sign))) .. sign
end

--- The words and the metronome mark of a tempo, or nil for one with no mark.
local function metronome(label: string): string, string
  local words, mark = label:match("^(.-)%s*(%S*=%s*[%d%.]+)%s*$")
  return words, mark
end

--- A sign in `room` columns. A rehearsal mark keeps its brackets and a
--- tempo its metronome mark, and `sign` stands where something is cut.
local function fit(s: Sign, room: integer, sign: string): string
  if s.kind == "rehearsal" then
    local whole = "[" .. s.text .. "]"
    if width(whole) <= room then
      return whole
    end
    return room >= 2 + width(sign) and "[" .. M.cut(s.text, room - 2, sign) .. "]" or sign
  end
  if width(s.text) <= room or s.kind == "meter" then
    return s.text
  end
  if s.kind == "tempo" then
    local words, mark = metronome(s.text)
    if mark then
      local left = room - width(mark) - 1
      return left >= width(sign) and M.cut(words, left, sign) .. " " .. mark or sign .. mark
    end
  end
  return M.cut(s.text, room, sign)
end

--- The shortest form of a sign.
local function least(s: Sign, sign: string): string
  if s.kind == "meter" then
    return s.text
  end
  if s.kind == "tempo" then
    local words, mark = metronome(s.text)
    if mark then
      return words == "" and mark or sign .. mark
    end
  end
  if s.kind == "rehearsal" or width(s.text) > width(sign) then
    return sign
  end
  return s.text
end

--- The columns that a bar needs for its number and the shortest form of
--- each of its signs.
function M.header_width(o: Header): integer
  local need = width(o.number) + o.gap
  for _, s in ipairs(o.signs) do
    need = need + 1 + width(least(s, o.cut))
  end
  return need
end

--- Where the number of a bar and its signs go, each after the one before,
--- and the first column that they leave free. The number stands in its own
--- bar or not at all. A sign is cut to what the shortest forms of the
--- signs after it leave, and is never left out.
function M.header(o: Header): {Placed}, integer
  local out: {Placed} = {}
  local used = math.max(o.mx, o.free)
  if used + width(o.number) <= o.bx then
    out[1] = {x = used, text = o.number, kind = "number"}
    used = used + width(o.number) + 1
  end
  used = math.max(used, o.mx + width(o.number) + 1 + o.gap)
  local after = 0
  for _, s in ipairs(o.signs) do
    after = after + width(least(s, o.cut)) + 1
  end
  for _, s in ipairs(o.signs) do
    local short = width(least(s, o.cut))
    after = after - short - 1
    local last = o.limit - after
    local at = math.max(used, math.min(s.at, last - short))
    local text = fit(s, math.max(last - at, short), o.cut)
    table.insert(out, {x = at, text = text, kind = s.kind})
    used = at + width(text) + 1
  end
  return out, used
end

return M
