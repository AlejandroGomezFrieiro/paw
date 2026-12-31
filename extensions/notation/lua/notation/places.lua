--- Where the notes that notation or a file wrote stand on the page. Such a
--- note keeps its written place in `meta.notation.at`, in beats of the clip of
--- that time, and in `from` the start that it had there when that is another
--- one: how late it is played. What a command did with the note since then is
--- in `by` (it moved the note so far on the page) and in `from` and `held` (it
--- changed how the note plays). `paw.written` keeps these three. What is left,
--- the start less `from`, tells the rest:
---
--- - Notes that go on together (the clip is split or trimmed, or a stretch is
---   pasted or made longer) share one shift. They keep their rhythm, from the
---   nearest place that a written note can have.
--- - A shift that is on no grid, less than an eighth of a beat from where the
---   notes were (in the clip or in the song) or from a move by half beats, is
---   how they are played: a nudge by hand, a groove. It does not show.
--- - A note that goes alone by whole quarter beats, or to a 16th of the bar an
---   eighth of a beat away or more, was moved there.
--- - A note that goes alone by any other amount stays where it was written, up
---   to a beat or half of its written length away. A note that is played
---   farther away goes on by half beats.
---
--- It keeps its written length too, in `len` (and in `sounding`, how long
--- notation made it when that is not the same, and in `held`, how long it
--- plays at that length). A note that is played a little shorter or longer is
--- still that value. One that is made another written value is that one, and
--- any other length was played.
---
---   local r = places.read(notes, tuplets, bars)
---   r.notes[i]    -- { place, place_end, written, tuplet } of note i
---   r.tuplets     -- the tuplets that the notes are in now
---   r.kept        -- by note, what its `meta.notation` keeps from now on
---                 -- (`M.KEPT`)
---   r.moved       -- whether a note went somewhere or was made another value
---                 -- since then
---   r.far         -- how each note plays that is far from what is written:
---                 -- `{ late }` or `{ longer }`, in beats
local M = {}

local floor, abs = math.floor, math.abs

--- The fields of `meta.notation` that keep where and how long a note is
--- written.
M.KEPT = { "at", "from", "by", "len", "sounding", "held" }

--- The parts of a beat that a written place is on: 128th notes; and those
--- that one note can be moved by.
local WRITTEN, MOVED = 32, 8
--- How far from its place a written note may be played, in beats.
local NUDGE = 1 / 8
--- How far from its place a note may be played before it was moved, in beats.
local FAR = 1
--- How many times its written length a note may be played long, and still be
--- the same value: with a length of its own, and with one of a written value,
--- which is a value itself from there on. A note that starts where it is
--- written is also another value when it lasts whole half beats.
local PLAYED, HELD = { 2 / 3, 3 / 2 }, { 0.79, 1.13 }
--- How many times as long as asked a note may be played with no sign.
local LONG = { 0.5 - 1e-3, 1.5 + 1e-3 }
--- How far from its place a written note may start, in beats: a saved clip
--- keeps whole ticks, and a tuplet of 11 or 13 has none of them.
local SLACK = 1e-3
--- How far apart two times are that a clip can tell.
local EPS = 1e-6
--- How far apart two shifts may be that are one, for the same reason.
local SAME = 1e-4
--- A tick and a little: a note is on a line only when a hand put it there.
local TICK = 2e-5

local function within(x, range) return x > range[1] and x < range[2] end

--- How far `x` is from the grid of `1 / parts` of a beat.
local function off_grid(x, parts) return x - floor(x * parts + 0.5) / parts end

--- Where a tuplet was when its notes were written, and how long: the notes
--- keep their places of that time, and an edit of the clip moved the tuplet
--- since then.
local function then_at(tp) return tp.from or tp.start, tp.len or tp.length end

--- Where a tuplet is, and how long.
local function now_at(tp) return tp.start, tp.length end

--- The tuplets by the beats that they reach into, by `where` they are.
local function by_beat(tuplets, where)
  local out = {}
  for _, tp in ipairs(tuplets or {}) do
    local start, length = where(tp)
    for beat = floor(start - SLACK), floor(start + length + SLACK) do
      out[beat] = out[beat] or {}
      table.insert(out[beat], tp)
    end
  end
  return out
end

--- Whether a tuplet is one that a note at `t` can be in (`own`, the note's
--- `meta.notation`), by `where` it is.
local function holds(tp, t, own, where)
  local start, length = where(tp)
  return t >= start - SLACK
    and t <= start + length + SLACK
    and (not tp.staff or not own.staff or tp.staff == own.staff)
    and (not tp.voice or tp.voice == (own.voice or 1))
end

--- The place at `t` on the grid of a tuplet, or nil.
local function place_in(tp, t, own)
  if tp.plain or not holds(tp, t, own, now_at) then return nil end
  local ratio = tp.normal and tp.n / tp.normal or 1
  local inside = (t - tp.start) * ratio
  local off = off_grid(inside, WRITTEN)
  return abs(off) < SLACK and tp.start + (inside - off) / ratio or nil
end

--- The written place at `t`: in a tuplet of the note's voice (then the tuplet
--- is the second value), or on the grid of the bars, which starts at `phase`
--- (or on that of `sixths` parts of a beat, if given). Nil when `t` is on
--- neither.
local function place_at(t, own, tuplets, phase, sixths)
  for _, tp in ipairs(tuplets[floor(t)] or {}) do
    local place = place_in(tp, t, own)
    if place then return place, tp end
  end
  local off = off_grid(t - phase, WRITTEN)
  if abs(off) >= SLACK and sixths then off = off_grid(t - phase, sixths) end
  return abs(off) < SLACK and t - off or nil
end

local function by_start(a, b)
  if a.s ~= b.s then return a.s < b.s end
  return a.at < b.at
end

--- The notes that have a place, in time: `{ i, note, own, at, from, by, s }`.
local function written_notes(notes)
  local out = {}
  for i, n in ipairs(notes) do
    local own = n.meta and type(n.meta.notation) == "table" and n.meta.notation
    local at = own and not own.grace and tonumber(own.at)
    if at then
      local x = { i = i, note = n, own = own, at = at, s = n.start }
      x.from, x.by = tonumber(own.from) or at, tonumber(own.by) or 0
      out[#out + 1] = x
    end
  end
  table.sort(out, by_start)
  return out
end

--- How many times longer most of the notes are apart than they played before:
--- 1, or a ratio of small numbers that a stretch of them gave.
local function scale_of(list)
  local slopes = {}
  for i = 2, #list do
    local apart = list[i].from - list[i - 1].from
    if abs(apart) > SLACK then slopes[#slopes + 1] = (list[i].s - list[i - 1].s) / apart end
  end
  if #slopes < 2 then return 1 end
  table.sort(slopes)
  local middle = slopes[floor((#slopes + 1) / 2)]
  for den = 1, 8 do
    local scale = floor(middle * den + 0.5) / den
    if scale > 0 and abs(middle - scale) < 2e-3 * scale then
      local like = 0
      for i = 2, #list do
        local apart, now = list[i].from - list[i - 1].from, list[i].s - list[i - 1].s
        if abs(apart) > SLACK and abs(now - scale * apart) < SAME then like = like + 1 end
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
    x.group = group_of(x.s - scale * x.from)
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
    if abs(by) < NUDGE then return abs(off_grid(by, 2 * MOVED)) >= SAME and by or nil end
  end
end

--- Split the groups by how far a command moved their notes on the page (`by`),
--- each with the shift of its written places.
local function by_move(groups, scale)
  local out = {}
  for _, g in ipairs(groups) do
    local parts = {}
    for _, x in ipairs(g.notes) do
      local key = floor(x.by / SAME + 0.5)
      local part = parts[key]
      if not part then
        part = { shift = g.shift + scale * x.by, played = g.shift, by = scale * x.by, notes = {} }
        parts[key], out[#out + 1] = part, part
      end
      table.insert(part.notes, x)
      x.group = part
    end
  end
  return out
end

--- The one shift that notes which all went their own way are near: the clip
--- was cut after they were nudged. Zero when most of them are not near one.
local function shared(list, scale, phase)
  if #list < 3 then return 0 end
  local shifts = {}
  for i, x in ipairs(list) do
    shifts[i] = x.s - scale * x.from
  end
  table.sort(shifts)
  local middle = shifts[floor((#shifts + 1) / 2)]
  if abs(middle) < NUDGE then return 0 end
  local near = 0
  for _, shift in ipairs(shifts) do
    if abs(shift - middle) < NUDGE then near = near + 1 end
  end
  return 2 * near > #list and middle - off_grid(middle - phase, MOVED) or 0
end

--- Whether an edit of the clip moved a tuplet with its notes.
local function went(tp)
  local start, length = then_at(tp)
  return abs(tp.start - start) >= SAME or abs(tp.length - length) >= SAME
end

--- Whether an edit of the clip moved the tuplet `tp` of a note, or the note
--- into it (`x.into`), and the note is on its grid now, `shift` on.
local function goes_with(tp, x, scale, shift)
  return tp and (x.into or went(tp)) and place_in(tp, scale * x.at + shift, x.own) ~= nil
end

--- Where a group of notes goes so that each has a written place. Its `shift`
--- stays when the grid of 64ths or that of `sixths` has the notes. If not,
--- it is without its nudge, or goes to the nearest 32nd. A tuplet starts on
--- the grid of 32nds. The bars start at `bars_at` in the clip. When less
--- than half of the `count` written notes have the shift, and it is small,
--- it is a nudge on any grid: played notes agree by chance now and then. Of
--- notes that a command moved, only the rest of the shift can be a nudge. `of`
--- gives the tuplet of a note.
local function settle(g, scale, bars_at, starts, count, of)
  -- Notes made longer or shorter by thirds are on both grids.
  g.sixths = scale ~= 1 and 24 or nil
  local phase = off_grid(bars_at, MOVED)
  local line = scale * line_of(g.notes, starts)
  if g.by ~= 0 then g.shift = g.shift - (nudge_of(g.played, line, bars_at) or 0) end
  if g.by == 0 and 2 * #g.notes <= count and abs(g.shift - phase + line) < NUDGE then
    g.shift = phase - line
    return
  end
  local nearest, on_sixths = 0, true
  for i, x in ipairs(g.notes) do
    local t = scale * (starts[x] or x.at) + g.shift - phase
    local off = off_grid(t, MOVED)
    if i == 1 or abs(off) < abs(nearest) then nearest = off end
    if goes_with(of[x], x, scale, g.shift) then return end
    if abs(off_grid(t, starts[x] and MOVED or 2 * MOVED)) < SAME then return end
    if starts[x] or abs(off_grid(t, 6)) >= SAME then on_sixths = false end
  end
  if on_sixths then
    g.sixths = 6
  else
    g.shift = g.shift - (g.by == 0 and nudge_of(g.shift, line, bars_at) or nearest)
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

--- The tuplet that a written note was in when it was written: of two that
--- were at one place in the clips of a join, the one that went with it. Also
--- whether it did.
local function tuplet_of(x, tuplets, scale)
  local found, least
  for _, tp in ipairs(tuplets[floor(x.at)] or {}) do
    if holds(tp, x.at, x.own, then_at) then
      local apart = abs(x.s - scale * x.from - tp.start + scale * (tp.from or tp.start))
      if not found or apart < least - SAME then
        found, least = tp, apart
      end
    end
  end
  return found, found and least < NUDGE
end

--- Put notes in the tuplet where they are now, `lost` by the tuplet that did
--- not go with them (or by the note, with none), when all of them are on its
--- grid. A tuplet that a cut put in two clips is one again after a join, and
--- the notes of the right half have their places of that clip.
local function into_tuplets(lost, of, tuplets)
  for old, notes in pairs(lost) do
    local function all_in(tp)
      if tp == old then return false end
      for _, x in ipairs(notes) do
        if not place_in(tp, x.at + x.s - x.from, x.own) then return false end
      end
      return true
    end
    local first = notes[1]
    for _, tp in ipairs(tuplets[floor(first.at + first.s - first.from)] or {}) do
      if all_in(tp) then
        for _, x in ipairs(notes) do
          of[x], x.into = tp, true
        end
        break
      end
    end
  end
end

--- Where a tuplet is when a command stretched its `notes` or turned them
--- round: `{ start, length }`, or nil when they did not go so. A note that is
--- turned round ends where its start went.
local function turned(tp, notes)
  local start, length = then_at(tp)
  local first, last = notes[1], notes[1]
  for _, x in ipairs(notes) do
    x.now = x.at + x.by + x.s - x.from
    x.done = x.now + (tonumber(x.own.len) or 0)
    if x.at < first.at then first = x end
    if x.at > last.at then last = x end
  end
  local apart = last.at - first.at
  if apart < SLACK then return nil end
  local field = last.now > first.now and "now" or "done"
  local ratio = (last[field] - first[field]) / apart
  if abs(ratio - 1) < SAME or (ratio > 0) ~= (field == "now") then return nil end
  for _, x in ipairs(notes) do
    if abs(first[field] + ratio * (x.at - first.at) - x[field]) >= SLACK then return nil end
  end
  local edge = first[field] + ratio * (start - first.at)
  return { start = edge + math.min(0, ratio * length), length = abs(ratio) * length }
end

--- Take the tuplets with the notes that a command stretched or turned round.
local function turn(tuplets, of)
  local notes, any = {}, false
  for x, tp in pairs(of) do
    notes[tp] = notes[tp] or {}
    notes[tp].moved = notes[tp].moved or x.by ~= 0
    table.insert(notes[tp], x)
  end
  local out = {}
  for i, tp in ipairs(tuplets) do
    local mine = notes[tp]
    local now = mine and mine.moved and turned(tp, mine)
    if now then
      if abs(now.start - tp.start) < SAME and abs(now.length - tp.length) < SAME then
        now = tp
      else
        now.n, now.normal, now.plain, now.staff, now.voice = tp.n, tp.normal, tp.plain, tp.staff, tp.voice
        any = true
      end
      for _, x in ipairs(mine) do
        of[x], x.into = now, true
      end
    end
    out[i] = now or tp
  end
  return any and out or tuplets
end

--- The tuplets where their notes are now: one for each group that left it.
local function moved_tuplets(tuplets, groups, scale, of)
  local places = {}
  for _, g in ipairs(groups) do
    for _, x in ipairs(g.notes) do
      local tp = of[x]
      if goes_with(tp, x, scale, g.shift) then
        places[tp] = places[tp] or {}
        if not places[tp].stays then
          places[tp].stays = true
          table.insert(places[tp], tp)
        end
      elseif tp then
        places[tp] = places[tp] or {}
        if not places[tp][g] then
          places[tp][g] = true
          local start, length = then_at(tp)
          start, length = scale * start + g.shift, scale * length
          local stays = abs(start - tp.start) < SAME and abs(length - tp.length) < SAME
          table.insert(places[tp], stays and tp or { start = start, length = length })
        end
      end
    end
  end
  local out, changed = {}, false
  for _, tp in ipairs(tuplets) do
    for _, now in ipairs(places[tp] or { tp }) do
      if now ~= tp then
        now.n, now.normal, now.plain = tp.n, tp.normal, tp.plain
        now.staff, now.voice, changed = tp.staff, tp.voice, true
      end
      out[#out + 1] = now
    end
  end
  return changed and out or tuplets
end

--- Where the note `n` with the written place `place` ends on the page, and
--- what it keeps for its length, `scale` times as long as it was: its end
--- (nil when that is a guess from how it was played), whether it is the
--- length that it was written with, and its `len` and `sounding`. A note that
--- notation made shorter keeps these two, for its sign to be read by. `at` is
--- where the note was written, `place_of` gives the written place of a time.
--- The last value is whether the note plays that length as it is written.
local function ending(n, own, scale, at, place, place_of)
  local len, sounding = tonumber(own.len), tonumber(own.sounding)
  if not len then return place_of(at + n.length) end
  len, sounding = scale * len, sounding and scale * sounding
  local ratio = n.length / (own.held and scale * own.held or sounding or len)
  if abs(ratio - 1) < SAME then return place + len, true, len, sounding end
  local finish = place_of(at + n.length)
  local drawn = scale == 1 and abs(n.start - at) < SAME and abs(off_grid(n.length, 2)) < SAME
  if finish and (drawn or not within(ratio, HELD)) then
    return finish, false, sounding and len or finish - place, sounding
  end
  if within(ratio, PLAYED) then return place + len, true, len, sounding end
  return nil, false, len, sounding
end

--- How far the note `n` plays from what is written, or nil when it is near:
--- `{ late }`, an eighth of a beat or more from its place; or `{ longer }`,
--- its end as far away and less than half of the length `asked` of it, or
--- more than one and a half.
local function far_from(n, place, asked)
  local late = n.start - place
  if abs(late) >= NUDGE - SAME then return { late = late } end
  local longer = asked and n.length - asked or 0
  if abs(longer) >= NUDGE - SAME and not within(n.length / asked, LONG) then return { longer = longer } end
end

--- What a note keeps from now on, that is written at `at` for `len` and plays
--- where `n` does. Its length is `known` when `len` says it.
local function keep(n, at, len, sounding, known, held)
  local late = abs(n.start - at) > EPS and n.start or nil
  if known then held = abs(n.length - (sounding or len)) > EPS and n.length or nil end
  return { at = at, from = late, len = len, sounding = sounding, held = held }
end

--- The places of notes that no one moved since they were written, and what
--- they keep when one was made another value; or nil.
local function unmoved(notes, tuplets, phase)
  if abs(phase) >= SAME then return nil end
  local out, now_in = {}, by_beat(tuplets, now_at)
  local settled, changed, far = {}, false, {}
  for i, n in ipairs(notes) do
    local own = n.meta and type(n.meta.notation) == "table" and n.meta.notation
    local at = own and not own.grace and tonumber(own.at)
    if at then
      if own.by or abs(n.start - (own.from or at)) >= SAME then return nil end
      local place, tuplet = place_at(at, own, now_in, 0)
      if not place then return nil end
      local finish, held, len, sounding = ending(
        n,
        own,
        1,
        at,
        place,
        function(t) return (place_at(t, own, now_in, 0)) end
      )
      out[i] = { place = place, place_end = finish, written = held and len or nil, tuplet = tuplet }
      far[i] = far_from(n, place, held and (sounding or len))
      local new = len and abs(len - own.len) > SAME
      settled[i] = keep(n, at, len, sounding, new, own.held)
      changed = changed or new or false
    end
  end
  return out, settled, far, changed
end

--- Where a note that went alone is written, near notes that went `shift` on:
--- the rules at the top of this file. `len` is its written length now.
local function alone_at(x, scale, near, phase, len)
  local at = scale * (x.at + x.by) + near
  local went = x.s - scale * x.from - near
  if abs(went) < NUDGE then return at end
  if abs(off_grid(went, 4)) < TICK or abs(off_grid(at + went - phase, 4)) < TICK then return at + went end
  if abs(went) < math.max(FAR, len / 2) then return at end
  return at + went - off_grid(went, 2)
end

--- Read where the notes of a clip are written, with the tuplets kept beside
--- them and the bars (`{ start, num, den }`, in beats of the clip).
function M.read(notes, tuplets, bars)
  local kept = tuplets
  local phase = off_grid(bars[1].start, MOVED)
  local out = { tuplets = tuplets }
  out.notes, out.kept, out.far, out.moved = unmoved(notes, tuplets, phase)
  if out.notes then return out end
  out.notes, out.far = {}, {}
  local list = written_notes(notes)
  if #list == 0 then
    out.kept = {}
    return out
  end
  local scale = scale_of(list)
  local together = group(list, scale)
  local groups = by_move(together, scale)
  local of, starts = {}, {}
  local then_in, lost = by_beat(tuplets, then_at), {}
  for _, x in ipairs(list) do
    local tp, together = tuplet_of(x, then_in, scale)
    of[x] = tp
    if tuplets and not together and scale == 1 then
      lost[tp or x] = lost[tp or x] or {}
      table.insert(lost[tp or x], x)
    end
  end
  if tuplets then into_tuplets(lost, of, by_beat(tuplets, now_at)) end
  local function begin()
    for x, tp in pairs(of) do
      starts[x] = not tp.plain and then_at(tp) or nil
    end
  end
  begin()
  local lines = {}
  for _, g in ipairs(groups) do
    lines[g] = line_of(g.notes, starts)
  end
  if tuplets and scale == 1 then tuplets = turn(tuplets, of) end
  local all = add_told(list, of, tuplets, lines)
  begin()
  -- Notes that all go their own way are beside the place where they were.
  local still = { shift = 0, by = 0, notes = #groups == 0 and list or {} }
  if #groups == 0 then still.shift = shared(list, scale, phase) end
  if still.shift == 0 then settle(still, scale, bars[1].start, starts, #list, of) end
  for _, g in ipairs(groups) do
    settle(g, scale, bars[1].start, starts, #list, of)
  end
  if all then out.tuplets = moved_tuplets(all, groups, scale, of) end
  local now_in = by_beat(out.tuplets, now_at)
  local settled, changed = {}, out.tuplets ~= kept or scale ~= 1
  for _, x in ipairs(list) do
    local n, own, g = x.note, x.own, x.group
    local at
    if x.alone then
      g = x.near and x.near.notes[1].group or still
      at = alone_at(x, scale, g.shift - g.by, phase, scale * (tonumber(own.len) or 0))
    else
      at = scale * x.at + g.shift
    end
    local place, tuplet = place_at(at, own, now_in, phase, g.sixths)
    if not place and (x.alone or x.by ~= 0) then
      at = at - off_grid(at - phase, MOVED)
      place = at
    end
    local len, sounding, known = tonumber(own.len), tonumber(own.sounding), false
    if place then
      local finish, held
      finish, held, len, sounding = ending(
        n,
        own,
        scale,
        at,
        place,
        function(t) return (place_at(t, own, now_in, phase, g.sixths)) end
      )
      out.notes[x.i] = { place = place, place_end = finish, written = held and len or nil, tuplet = tuplet }
      out.far[x.i] = far_from(n, place, held and (sounding or len))
      local new = len and abs(len - scale * own.len) > SAME
      known = len and (held or new)
      changed = changed or new or false
    end
    settled[x.i] = keep(n, at, len, sounding, known, own.held and scale * own.held)
    changed = changed or abs(at - x.at) > SAME
  end
  out.kept, out.moved = settled, changed
  return out
end

return M
