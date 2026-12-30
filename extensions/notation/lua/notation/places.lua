--- Where the notes that notation or a file wrote stand on the page. Such a
--- note keeps its place in `meta.notation.at`, in beats of the clip of that
--- time. What happens to the notes later tells how they are read:
---
--- - Notes that go on together (the clip is split or trimmed, or a stretch is
---   moved, pasted or made longer) share one shift. They keep their rhythm,
---   from the nearest place that a written note can have.
--- - A shift that is on no grid, less than an eighth of a beat from where the
---   notes were (in the clip or in the song) or from a move by half beats, is
---   how they are played: a nudge by hand, a groove. It does not show.
--- - A note that goes alone to the grid of 32nds is written there, and one
---   that goes less than an eighth of a beat off it stays where it was.
--- - Any other note was played, and has no place.
---
---   local r = places.read(notes, tuplets, bars)
---   r.notes[i]    -- { place, place_end, written, tuplet } of note i
---   r.tuplets     -- the tuplets that the notes are in now
---   r.settled     -- by note, what its `meta.notation` keeps from now on
---                 -- (`at`, and with it `len` and `sounding`); nil when no
---                 -- note went anywhere
local M = {}

local floor, abs = math.floor, math.abs

--- The parts of a beat that a written place is on: 128th notes; and those
--- that one note can be moved by.
local WRITTEN, MOVED = 32, 8
--- How far from its place a written note may be played, in beats.
local NUDGE = 1 / 8
--- How far from its place a written note may start, in beats: a saved clip
--- keeps whole ticks, and a tuplet of 11 or 13 has none of them.
local SLACK = 1e-3
--- How far apart two shifts may be that are one, for the same reason.
local SAME = 1e-4

--- How far `x` is from the grid of `1 / parts` of a beat.
local function off_grid(x, parts) return x - floor(x * parts + 0.5) / parts end

--- The tuplets by the beats that they reach into.
local function by_beat(tuplets)
  local out = {}
  for _, tp in ipairs(tuplets or {}) do
    for beat = floor(tp.start - SLACK), floor(tp.start + tp.length + SLACK) do
      out[beat] = out[beat] or {}
      table.insert(out[beat], tp)
    end
  end
  return out
end

--- Whether a tuplet is one that a note at `t` can be in (`own`, the note's
--- `meta.notation`).
local function holds(tp, t, own)
  return t >= tp.start - SLACK
    and t <= tp.start + tp.length + SLACK
    and (not tp.staff or not own.staff or tp.staff == own.staff)
    and (not tp.voice or tp.voice == (own.voice or 1))
end

--- The written place at `t`: in a tuplet of the note's voice (then the tuplet
--- is the second value), or on the grid of the bars, which starts at `phase`
--- (or on that of `sixths` parts of a beat, if given). Nil when `t` is on
--- neither.
local function place_at(t, own, tuplets, phase, sixths)
  for _, tp in ipairs(tuplets[floor(t)] or {}) do
    if not tp.plain and holds(tp, t, own) then
      local ratio = tp.normal and tp.n / tp.normal or 1
      local inside = (t - tp.start) * ratio
      local off = off_grid(inside, WRITTEN)
      if abs(off) < SLACK then return tp.start + (inside - off) / ratio, tp end
    end
  end
  local off = off_grid(t - phase, WRITTEN)
  if abs(off) >= SLACK and sixths then off = off_grid(t - phase, sixths) end
  return abs(off) < SLACK and t - off or nil
end

local function by_start(a, b)
  if a.s ~= b.s then return a.s < b.s end
  return a.at < b.at
end

--- The notes that have a place, in time: `{ i, note, own, at, s }`.
local function written_notes(notes)
  local out = {}
  for i, n in ipairs(notes) do
    local own = n.meta and type(n.meta.notation) == "table" and n.meta.notation
    local at = own and not own.grace and tonumber(own.at)
    if at then out[#out + 1] = { i = i, note = n, own = own, at = at, s = n.start } end
  end
  table.sort(out, by_start)
  return out
end

--- How many times longer most of the notes are apart than they were written:
--- 1, or a ratio of small numbers that a stretch of them gave.
local function scale_of(list)
  local slopes = {}
  for i = 2, #list do
    local apart = list[i].at - list[i - 1].at
    if abs(apart) > SLACK then slopes[#slopes + 1] = (list[i].s - list[i - 1].s) / apart end
  end
  if #slopes < 2 then return 1 end
  table.sort(slopes)
  local middle = slopes[floor((#slopes + 1) / 2)]
  for den = 1, 8 do
    local scale = floor(middle * den + 0.5) / den
    if scale > 0 and abs(middle - scale) < 2e-3 * scale then
      local like = 0
      for _, slope in ipairs(slopes) do
        if abs(slope - scale) < 2e-3 * scale then like = like + 1 end
      end
      return 2 * like > #slopes and scale or 1
    end
  end
  return 1
end

--- Put the notes in groups by their shift, `{ shift, notes }`. A note that
--- no other beside it went with is `alone`, with the group nearest before
--- it (or after it) that did.
local function group(list, scale)
  local groups, by_key = {}, {}
  local function group_of(shift)
    local key = floor(shift / SAME + 0.5)
    local g = by_key[key] or by_key[key - 1] or by_key[key + 1]
    if not g then
      g = { shift = shift, notes = {} }
      by_key[key] = g
    end
    return g
  end
  for _, x in ipairs(list) do
    x.group = group_of(x.s - scale * x.at)
  end
  local last
  for i, x in ipairs(list) do
    x.alone = abs(x.group.shift) > SAME or scale ~= 1
    for _, step in ipairs({ -1, 1 }) do
      local k = i + step
      while list[k] and abs(list[k].at - x.at) < SLACK do
        k = k + step
      end
      if list[k] and list[k].group == x.group then x.alone = false end
    end
    if not x.alone then
      if #x.group.notes == 0 then groups[#groups + 1] = x.group end
      table.insert(x.group.notes, x)
      last = x.group
    else
      x.near = last
    end
  end
  for _, x in ipairs(list) do
    if x.alone then x.near = x.near or groups[1] end
  end
  return groups
end

--- Where the grid was when `notes` were written: how far most of them (or
--- the tuplets that `starts` puts them in) are from the 32nds of the clip,
--- and 0 when they do not agree.
local function line_of(notes, starts)
  local count = {}
  for _, x in ipairs(notes) do
    local off = off_grid(starts[x] or x.at, MOVED)
    local key = floor(off / SLACK + 0.5)
    count[key] = (count[key] or 0) + 1
    if 2 * count[key] > #notes then return off end
  end
  return 0
end

--- How far notes with the shift `shift` are played from their written place,
--- or nil when they went somewhere else. They were written on the 32nds at
--- `line`. In this order: they stayed in the clip, they stayed in the song
--- (its start was cut), or they went by half beats.
local function nudge_of(shift, line, bars_at)
  local here = off_grid(bars_at, MOVED) - line
  local moves = { shift - here, off_grid(shift + line - off_grid(bars_at, 2), 2), off_grid(shift - here, 2) }
  for _, by in ipairs(moves) do
    if abs(by) < NUDGE then return abs(off_grid(by, 2 * MOVED)) >= SLACK and by or nil end
  end
end

--- Where a group of notes goes so that each has a written place. Its `shift`
--- stays when the grid of 64ths or that of `sixths` has the notes. If not,
--- it is without its nudge, or goes to the nearest 32nd. A tuplet starts on
--- the grid of 32nds. The bars start at `bars_at` in the clip.
local function settle(g, scale, bars_at, starts)
  -- Notes made longer or shorter by thirds are on both grids.
  g.sixths = scale ~= 1 and 24 or nil
  local phase = off_grid(bars_at, MOVED)
  local nearest, on_sixths = 0, true
  for i, x in ipairs(g.notes) do
    local t = scale * (starts[x] or x.at) + g.shift - phase
    local off = off_grid(t, MOVED)
    if i == 1 or abs(off) < abs(nearest) then nearest = off end
    if abs(off_grid(t, starts[x] and MOVED or 2 * MOVED)) < SLACK then return end
    if starts[x] or abs(off_grid(t, 6)) >= SLACK then on_sixths = false end
  end
  if on_sixths then
    g.sixths = 6
  else
    g.shift = g.shift - (nudge_of(g.shift, scale * line_of(g.notes, starts), bars_at) or nearest)
  end
end

-- The tuplets of one beat that places alone can tell, and their normal notes.
local TOLD = { { 3, 2 }, { 5, 4 }, { 7, 4 }, { 9, 8 }, { 11, 8 }, { 13, 8 } }

--- The tuplets of notes that came without them (the right half of a clip, a
--- paste into another clip): of one beat, where the places of its notes in
--- one voice are on no other grid.
local function add_told(list, of, tuplets, lines)
  local beats, order = {}, {}
  for _, x in ipairs(list) do
    if not x.alone and not of[x] then
      local line = lines[x.group]
      local at = x.at - line
      if abs(off_grid(at, WRITTEN)) >= SLACK and abs(off_grid(at, 6)) >= SLACK then
        local beat = floor(at) + line
        local key = table.concat({ x.group.shift, beat, x.own.staff or 1, x.own.voice or 1 }, ":")
        if not beats[key] then
          beats[key] = { start = beat }
          order[#order + 1] = beats[key]
        end
        table.insert(beats[key], x)
      end
    end
  end
  local out = {}
  for _, beat in ipairs(order) do
    for _, told in ipairs(TOLD) do
      local fits = true
      for _, x in ipairs(beat) do
        fits = fits and abs(off_grid(x.at - beat.start, 4 * told[1])) < SLACK
      end
      if fits then
        local own = beat[1].own
        local tp =
          { start = beat.start, length = 1, n = told[1], normal = told[2], staff = own.staff, voice = own.voice }
        out[#out + 1] = tp
        for _, x in ipairs(beat) do
          of[x] = tp
        end
        break
      end
    end
  end
  if #out == 0 then return tuplets end
  for i, tp in ipairs(tuplets or {}) do
    table.insert(out, i, tp)
  end
  return out
end

--- The tuplet that a written note was in when it was written.
local function tuplet_of(x, tuplets)
  for _, tp in ipairs(tuplets[floor(x.at)] or {}) do
    if holds(tp, x.at, x.own) then return tp end
  end
end

--- The tuplets where their notes are now: one for each group that has notes
--- of it. One with no notes goes with them when they all went together.
local function moved_tuplets(tuplets, groups, scale, of)
  local places = {}
  for _, g in ipairs(groups) do
    for _, x in ipairs(g.notes) do
      local tp = of[x]
      if tp then
        places[tp] = places[tp] or {}
        if not places[tp][g] then
          places[tp][g] = true
          table.insert(places[tp], g.shift)
        end
      end
    end
  end
  local all = #groups == 1 and { groups[1].shift } or { 0 }
  local out, changed = {}, false
  for _, tp in ipairs(tuplets) do
    for _, shift in ipairs(places[tp] or all) do
      if abs(shift) < SAME and scale == 1 then
        out[#out + 1] = tp
      else
        local moved = {}
        for k, v in pairs(tp) do
          moved[k] = v
        end
        moved.start, moved.length = scale * tp.start + shift, scale * tp.length
        out[#out + 1], changed = moved, true
      end
    end
  end
  return changed and out or tuplets
end

--- What a note keeps for its length, `scale` times as long as it was: `len`,
--- `sounding`, and the written length while the note is as long as notation
--- made it (a staccato is shorter than it is written).
local function lengths_of(n, own, scale)
  local len, sounding = tonumber(own.len), tonumber(own.sounding)
  if not (len and sounding) then return end
  len, sounding = scale * len, scale * sounding
  return len, sounding, abs(n.length - sounding) < SAME and len or nil
end

--- The places of notes that are all where they were written, or nil.
local function unmoved(notes, tuplets, phase)
  if abs(phase) >= SAME then return nil end
  local out, now_in = {}, by_beat(tuplets)
  for i, n in ipairs(notes) do
    local own = n.meta and type(n.meta.notation) == "table" and n.meta.notation
    local at = own and not own.grace and tonumber(own.at)
    if at then
      if abs(n.start - at) >= SAME then return nil end
      local place, tuplet = place_at(at, own, now_in, 0)
      if not place then return nil end
      local _, _, written = lengths_of(n, own, 1)
      local finish = written and place + written or place_at(at + n.length, own, now_in, 0)
      out[i] = { place = place, place_end = finish, written = written, tuplet = tuplet }
    end
  end
  return out
end

--- Read where the notes of a clip are written, with the tuplets kept beside
--- them and the bars (`{ start, num, den }`, in beats of the clip).
function M.read(notes, tuplets, bars)
  local phase = off_grid(bars[1].start, MOVED)
  local out = { notes = unmoved(notes, tuplets, phase), tuplets = tuplets }
  if out.notes then return out end
  out.notes = {}
  local list = written_notes(notes)
  if #list == 0 then return out end
  local scale = scale_of(list)
  local groups = group(list, scale)
  local of, starts = {}, {}
  local then_in = by_beat(tuplets)
  for _, x in ipairs(list) do
    of[x] = tuplet_of(x, then_in)
  end
  local function begin()
    for x, tp in pairs(of) do
      starts[x] = not tp.plain and tp.start or nil
    end
  end
  begin()
  local lines = {}
  for _, g in ipairs(groups) do
    lines[g] = line_of(g.notes, starts)
  end
  local all = add_told(list, of, tuplets, lines)
  begin()
  -- Notes that all go their own way are beside the place where they were.
  local still = { shift = 0, notes = #groups == 0 and list or {} }
  settle(still, scale, bars[1].start, starts)
  for _, g in ipairs(groups) do
    settle(g, scale, bars[1].start, starts)
  end
  if all then out.tuplets = moved_tuplets(all, groups, scale, of) end
  local now_in = by_beat(out.tuplets)
  local settled, changed = {}, out.tuplets ~= tuplets or scale ~= 1
  for _, x in ipairs(list) do
    local place, tuplet, at
    local n, own, g = x.note, x.own, x.group
    local len, sounding, written = lengths_of(n, own, scale)
    local near = x.near or still
    local off = off_grid(x.s - phase, MOVED)
    if x.alone and abs(off) < SLACK then
      place = x.s - off
      at = place
    else
      g = x.alone and near or g
      at = scale * x.at + g.shift
      if not x.alone or abs(x.s - at) < NUDGE then
        place, tuplet = place_at(at, own, now_in, phase, g.sixths)
      end
    end
    settled[x.i] = { at = at, len = len, sounding = sounding }
    changed = changed or abs(at - x.at) > SAME
    if place then
      local finish = written and place + written or place_at(at + n.length, own, now_in, phase, g.sixths)
      out.notes[x.i] = { place = place, place_end = finish, written = written, tuplet = tuplet }
    end
  end
  if changed then out.settled = settled end
  return out
end

return M
