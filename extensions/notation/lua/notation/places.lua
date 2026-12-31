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
--- A tuplet goes where its notes went: along with them, longer or shorter, or
--- turned round. It keeps `from` and `len`, its start and length when notation
--- wrote its notes. A tuplet of an older project has neither, and the notes in
--- it say where it was. A copy of its notes has a tuplet of its own when the
--- page cannot write them without one.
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
--- The parts of a beat that a note is on when a command put it there by
--- triplets: 64ths of a triplet.
local SIXTHS = 24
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
--- `meta.notation`), by `where` it is. The note after a tuplet is not in it,
--- and with `ends`, `t` is an end, which can be there.
local function holds(tp, t, own, where, ends)
  local start, length = where(tp)
  return t >= start - SLACK
    and t <= start + length + (ends and SLACK or -SLACK)
    and (not tp.staff or not own.staff or tp.staff == own.staff)
    and (not tp.voice or tp.voice == (own.voice or 1))
end

--- The place at `t` on the grid of a tuplet, or nil. With `ends`, `t` is
--- where a note ends.
local function place_in(tp, t, own, ends)
  if tp.plain or not holds(tp, t, own, now_at, ends) then return nil end
  local ratio = tp.normal and tp.n / tp.normal or 1
  local inside = (t - tp.start) * ratio
  local off = off_grid(inside, WRITTEN)
  return abs(off) < SLACK and tp.start + (inside - off) / ratio or nil
end

--- The written place at `t`: in a tuplet of the note's voice (then the tuplet
--- is the second value), or on the grid of the bars, which starts at `phase`
--- (or on that of `sixths` parts of a beat, if given). Nil when `t` is on
--- neither. With `ends`, `t` is where a note ends.
local function place_at(t, own, tuplets, phase, sixths, ends)
  for _, tp in ipairs(tuplets[floor(t)] or {}) do
    local place = place_in(tp, t, own, ends)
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

--- How many times longer most of the notes (or `all` of them) are apart than
--- they played before: 1, or a ratio of small numbers that a stretch of them
--- gave.
local function scale_of(list, all)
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
      return (all and like == #slopes or not all and 2 * like > #slopes) and scale or 1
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

--- Whether an edit of the clip moved the tuplet of a note with it, `shift` on.
local function goes_with(x, scale, shift)
  return x.of and went(x.of) and place_in(x.of, scale * x.at + shift, x.own) ~= nil
end

--- Where a group of notes goes so that each has a written place. Its `shift`
--- stays when the grid of 64ths or that of `sixths` has the notes. If not,
--- it is without its nudge, or goes to the nearest 32nd. A tuplet starts on
--- the grid of 32nds. The bars start at `bars_at` in the clip. When less
--- than half of the `count` written notes have the shift, and it is small,
--- it is a nudge on any grid: played notes agree by chance now and then. Of
--- notes that a command moved, only the rest of the shift can be a nudge.
local function settle(g, scale, bars_at, starts, count)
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
    if goes_with(x, scale, g.shift) then return end
    if abs(off_grid(t, starts[x] and MOVED or 2 * MOVED)) < SAME then return end
    if starts[x] or abs(off_grid(t, 6)) >= SAME then on_sixths = false end
  end
  if on_sixths then return end
  g.shift = g.shift - (g.by == 0 and nudge_of(g.shift, line, bars_at) or nearest)
end

-- The tuplets of one beat that places alone can tell, and their normal notes.
local TOLD = { { 3, 2 }, { 5, 4 }, { 7, 4 }, { 9, 8 }, { 11, 8 }, { 13, 8 } }

--- The tuplet that a written note was in when it was written: of two that
--- were at one place in the clips of a join, the one that went with it.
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
  return found
end

--- Whether a note that is written from `t` on is on the grid of the bars,
--- which starts at `phase`, by 128ths.
local function on_bars(t, phase) return abs(off_grid(t - phase, WRITTEN)) < SLACK end

--- Where the tuplet `tp` is when a command took its `notes` to their places
--- (`x.goal`) and stretched them or turned them round: `{ start, length }`, or
--- nil when they did not go so. A note that is turned round ends where its
--- start went.
local function turned(tp, notes)
  local start, length = then_at(tp)
  local first, last = notes[1], notes[1]
  for _, x in ipairs(notes) do
    x.done = x.goal + (x.len or 0)
    if x.at < first.at then first = x end
    if x.at > last.at then last = x end
  end
  local apart = last.at - first.at
  if apart < SLACK then return nil end
  local field = last.goal > first.goal and "goal" or "done"
  local ratio = (last[field] - first[field]) / apart
  if (ratio > 0) ~= (field == "goal") then return nil end
  for _, x in ipairs(notes) do
    if abs(first[field] + ratio * (x.at - first.at) - x[field]) >= SLACK then return nil end
  end
  local edge = first[field] + ratio * (start - first.at)
  return { start = edge + math.min(0, ratio * length), length = abs(ratio) * length }
end

--- Whether two tuplets are of one voice and share time.
local function clash(a, b)
  return a.start < b.start + b.length - SLACK
    and b.start < a.start + a.length - SLACK
    and (not a.staff or not b.staff or a.staff == b.staff)
    and (not a.voice or not b.voice or a.voice == b.voice)
end

--- What is in each beat: the notes by their places (`x.goal`), and the
--- tuplets that are there now.
local function beats_of(list)
  local beats = { notes = {}, tuplets = {} }
  for _, x in ipairs(list) do
    local beat = floor(x.goal)
    beats.notes[beat] = beats.notes[beat] or {}
    table.insert(beats.notes[beat], x)
  end
  return beats
end

--- Put the tuplet `tp` in `beats` and in the list `out`.
local function put(tp, out, beats)
  out[#out + 1] = tp
  for beat = floor(tp.start), floor(tp.start + tp.length) do
    beats.tuplets[beat] = beats.tuplets[beat] or {}
    table.insert(beats.tuplets[beat], tp)
  end
end

--- Whether the tuplet `tp` shares no time with those that are there now.
local function is_free(tp, beats)
  for beat = floor(tp.start), floor(tp.start + tp.length) do
    for _, other in ipairs(beats.tuplets[beat] or {}) do
      if clash(tp, other) then return false end
    end
  end
  return true
end

--- Whether the tuplet `tp` can be put there: it is free, and the notes in it
--- are on its grid.
local function fits(tp, beats)
  if not is_free(tp, beats) then return false end
  for beat = floor(tp.start - SLACK), floor(tp.start + tp.length) do
    for _, x in ipairs(beats.notes[beat] or {}) do
      if holds(tp, x.goal, x.own, now_at) and not place_in(tp, x.goal, x.own) then return false end
    end
  end
  return true
end

--- The tuplets of one beat that the places of notes alone tell: of those that
--- are on no grid of two or three parts, where `out` has no tuplet.
local function add_told(out, beats_in, list, phase)
  local beats, order = {}, {}
  for _, x in ipairs(list) do
    if not on_bars(x.goal, phase) and abs(off_grid(x.goal - phase, SIXTHS)) >= SLACK then
      local beat = floor(x.goal - phase + SLACK) + phase
      local key = table.concat({ beat, x.own.staff or 1, x.own.voice or 1 }, ":")
      if not beats[key] then
        beats[key] = { start = beat }
        order[#order + 1] = beats[key]
      end
      table.insert(beats[key], x)
    end
  end
  for _, beat in ipairs(order) do
    for _, told in ipairs(TOLD) do
      local own, all = beat[1].own, true
      for _, x in ipairs(beat) do
        all = all and abs(off_grid(x.goal - beat.start, 4 * told[1])) < SLACK
      end
      local tp = { start = beat.start, length = 1, n = told[1], normal = told[2], staff = own.staff, voice = own.voice }
      if all and fits(tp, beats_in) then
        put(tp, out, beats_in)
        break
      end
    end
  end
end

--- Whether the page does not show where the note `x` ends: another note of
--- its voice starts before that, or starts with it and ends later.
local function hides_end(x, beats)
  local finish = x.goal + (x.len or 0)
  for beat = floor(x.goal - SLACK), floor(finish) do
    for _, y in ipairs(beats.notes[beat] or {}) do
      if y ~= x and (y.own.voice or 1) == (x.own.voice or 1) and (y.own.staff or 1) == (x.own.staff or 1) then
        local later = y.goal - x.goal
        if later > SLACK and y.goal < finish - SLACK then return true end
        if abs(later) <= SLACK and y.goal + (y.len or 0) > finish + SLACK then return true end
      end
    end
  end
  return false
end

--- Whether the grid of the bars does not have a start or an end of `notes`
--- that the page shows.
local function off_bars(notes, phase, beats)
  for _, x in ipairs(notes) do
    if not on_bars(x.goal, phase) then return true end
    if not on_bars(x.goal + (x.len or 0), phase) and not hides_end(x, beats) then return true end
  end
  return false
end

--- The parts of a beat, by halves, that the time `t` is on in a tuplet `tp`
--- from `start` on.
local function parts_in(tp, t, start)
  local inside, parts = (t - start) * (tp.normal and tp.n / tp.normal or 1), 1
  while parts < WRITTEN and abs(off_grid(inside, parts)) >= SLACK do
    parts = 2 * parts
  end
  return parts
end

--- The tuplet `tp` at another place.
local function copy_at(tp, start, length)
  return { start = start, length = length, n = tp.n, normal = tp.normal, staff = tp.staff, voice = tp.voice }
end

--- Whether the notes of a tuplet went apart as one, `now` is where `turned`
--- puts it: three places tell it, or two that still follow each other.
local function is_stretched(tp, now, notes)
  local _, length = then_at(tp)
  if not now or abs(now.length - length) < SLACK then return false end
  local places, by_key = {}, {}
  for _, x in ipairs(notes) do
    local key = floor(x.at / SLACK + 0.5)
    if not by_key[key] then
      by_key[key], places[#places + 1] = true, x
    end
  end
  if #places ~= 2 then return #places > 2 end
  local a, b = places[1], places[2]
  return abs(math.min(a.done, b.done) - math.max(a.goal, b.goal)) < SLACK
end

--- Copies of the tuplet `tp`, one after the other from `first` on, that the
--- starts and ends of `notes` need, or nil when these are not on their grid
--- or that of the bars. Notes that were in `tp` from `start` on do not get
--- shorter values than the shortest of them had.
local function rebarred(tp, first, start, length, notes, phase)
  local out, at, parts = {}, {}, 1
  for _, x in ipairs(notes) do
    parts = math.max(parts, parts_in(tp, x.goal, start), parts_in(tp, x.goal + (x.len or 0), start))
  end
  local function shows(x, t, ends)
    if on_bars(t, phase) then return true end
    local k = floor((t - first) / length + (ends and -SLACK or SLACK))
    local now = at[k] or copy_at(tp, first + k * length, length)
    if not place_in(now, t, x.own, ends) or parts_in(tp, t, now.start) > parts then return false end
    if not at[k] then
      at[k], out[#out + 1] = now, now
    end
    return true
  end
  for _, x in ipairs(notes) do
    if not (shows(x, x.goal) and shows(x, x.goal + (x.len or 0), true)) then return nil end
  end
  return out
end

--- The tuplets, at best on the beats, that notes from the tuplet `tp` need
--- where they went: `tp` went to `start` with them. Nil when they need none.
local function taken(tp, start, length, notes, phase, beats)
  if not off_bars(notes, phase, beats) then return nil end
  if abs(off_grid(start - phase, 1)) >= SLACK then
    local beat = floor(notes[1].goal - phase + SLACK) + phase
    for first = beat, beat - length + SLACK, -1 do
      local all = rebarred(tp, first, start, length, notes, phase)
      for _, now in ipairs(all or {}) do
        all = all and fits(now, beats) and all or nil
      end
      if all then return all end
    end
  end
  local now = copy_at(tp, start, length)
  return fits(now, beats) and { now } or nil
end

--- The notes of `list` by the tuplet that they are in now (`inside`), and by
--- the one that they were in when they were written (`were`).
local function by_tuplet(list, tuplets)
  local inside, were, now_in = {}, {}, by_beat(tuplets, now_at)
  for _, x in ipairs(list) do
    for _, tp in ipairs(now_in[floor(x.goal)] or {}) do
      if holds(tp, x.goal, x.own, now_at) then
        inside[tp] = inside[tp] or {}
        table.insert(inside[tp], x)
      end
    end
    if x.of then
      were[x.of] = were[x.of] or {}
      table.insert(were[x.of], x)
    end
  end
  return inside, were
end

--- The notes that went as far as each other from their written places.
local function by_shift(notes)
  local out, by_key = {}, {}
  for _, x in ipairs(notes) do
    local key = floor((x.goal - x.at) / SAME + 0.5)
    if not by_key[key] then
      by_key[key] = {}
      out[#out + 1] = by_key[key]
    end
    table.insert(by_key[key], x)
  end
  return out
end

--- The tuplets of the notes `list` at their places (`x.goal`): first those
--- that have a note of theirs still, or never had one; then those that notes
--- took with them; then those that the places tell; and those with other
--- notes in them, where nothing else is.
local function arranged(list, tuplets, phase)
  local out, beats = {}, beats_of(list)
  local inside, were = by_tuplet(list, tuplets)
  local rest, went_to = {}, {}
  for _, tp in ipairs(tuplets or {}) do
    local now, was = inside[tp] or {}, were[tp]
    local start, length = then_at(tp)
    went_to[tp] = was and not tp.plain and turned(tp, was) or nil
    local still = not was
    for _, x in ipairs(was or {}) do
      still = still or abs(tp.start + (x.at - start) * tp.length / length - x.goal) < SLACK
    end
    if tp.plain or still and not is_stretched(tp, went_to[tp], was or {}) and fits(tp, beats) then
      put(tp, out, beats)
    elseif #now > 0 then
      rest[#rest + 1] = tp
    end
  end
  local function take(tp, start, length, notes)
    for _, now in ipairs(taken(tp, start, length, notes, phase, beats) or {}) do
      put(now, out, beats)
    end
  end
  for _, tp in ipairs(tuplets or {}) do
    local was = not tp.plain and were[tp]
    local now = went_to[tp]
    if now then
      take(tp, now.start, now.length, was)
    elseif was then
      for _, notes in ipairs(by_shift(was)) do
        local start, length = then_at(tp)
        take(tp, start + notes[1].goal - notes[1].at, length, notes)
      end
    end
  end
  add_told(out, beats, list, phase)
  for _, tp in ipairs(rest) do
    if off_bars(inside[tp], phase, beats) and is_free(tp, beats) then put(tp, out, beats) end
  end
  table.sort(out, function(a, b)
    if a.start ~= b.start then return a.start < b.start end
    return (a.voice or 0) < (b.voice or 0)
  end)
  local same = #out == #(tuplets or {})
  for i, tp in ipairs(out) do
    same = same and tp == tuplets[i]
  end
  return same and tuplets or out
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

--- The end of a note that is written from `place` on, for the page: `finish`,
--- when `place_of` has a place there. A length that no line fits, as that of
--- a note of a quintuplet that stands alone now, ends at the nearest 16th
--- (or 32nd, when it is as short), or line of the tuplet `tp` that it is in.
local function drawn_end(finish, place, place_of, tp, phase)
  if not finish or place_of(finish) or abs(off_grid(finish - phase, SIXTHS)) < SLACK then return finish end
  if tp and not tp.plain and finish < tp.start + tp.length then
    local ratio = tp.normal and 2 * tp.n / tp.normal or 2
    return math.max(tp.start + floor((finish - tp.start) * ratio + 0.5) / ratio, place + 1 / ratio)
  end
  local parts = finish - place < 1 / 6 and MOVED or 4
  local near = finish - off_grid(finish - phase, parts)
  return near > place + SLACK and near or near + 1 / parts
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
      local function place_of(t) return (place_at(t, own, now_in, 0, nil, true)) end
      local finish, held, len, sounding = ending(n, own, 1, at, place, place_of)
      local drawn = drawn_end(finish, place, place_of, tuplet, 0)
      out[i] = { place = place, place_end = drawn, written = held and drawn == finish and len or nil, tuplet = tuplet }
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

--- Where a command said that a note is written: its own fields say it, when
--- nothing but a cut of the clip by quarter beats is left. Else nil.
local function said(x)
  local went = x.s - x.from
  local off = off_grid(went, 4)
  return abs(off) < SAME and x.at + x.by + went - off or nil
end

--- Where each note of `list` is written (`x.goal`), when most of them do not
--- say it: the rules at the top of this file. `x.of` is the tuplet that a
--- note was in. The bars start at `bars_at` in the clip.
local function guess(list, scale, bars_at)
  local phase = off_grid(bars_at, MOVED)
  local groups, starts = by_move(group(list, scale), scale), {}
  for _, x in ipairs(list) do
    starts[x] = x.of and not x.of.plain and then_at(x.of) or nil
  end
  local still = { shift = 0, by = 0, notes = #groups == 0 and list or {} }
  if #groups == 0 then still.shift = shared(list, scale, phase) end
  if still.shift == 0 then settle(still, scale, bars_at, starts, #list) end
  for _, g in ipairs(groups) do
    settle(g, scale, bars_at, starts, #list)
  end
  for _, x in ipairs(list) do
    if x.alone then
      local g = x.near and x.near.notes[1].group or still
      x.goal = alone_at(x, scale, g.shift - g.by, phase, x.len or 0)
    else
      x.goal = scale * x.at + x.group.shift
    end
  end
end

--- The notes of `list` by the beat of the time that `time` gives.
local function by_time(list, time)
  local out = {}
  for _, x in ipairs(list) do
    local t = time(x)
    if t then
      local beat = floor(t + SLACK)
      out[beat] = out[beat] or {}
      table.insert(out[beat], x)
    end
  end
  return out
end

--- How many of `notes` are in the tuplet `tp` and need its grid, at the time
--- that `time` gives.
local function count_in(tp, notes, time, phase)
  local count = 0
  for _, x in ipairs(notes) do
    if place_in(tp, time(x), x.own) and not on_bars(time(x), phase) then count = count + 1 end
  end
  return count
end

--- Where a tuplet was that does not say it, `{ from, len }`: where the notes
--- that are in it now went from, when these are more than those that were
--- written in it where it is. Else nil.
local function went_from(tp, goals, then_in, now_in, phase)
  local were, are = {}, {}
  for beat = floor(tp.start), floor(tp.start + tp.length) do
    for _, x in ipairs(then_in[beat] or {}) do
      were[#were + 1] = x
    end
    for _, x in ipairs(now_in[beat] or {}) do
      if holds(tp, goals[x], x.own, now_at) then are[#are + 1] = x end
    end
  end
  local first, last = are[1], are[1]
  for _, x in ipairs(are) do
    if goals[x] > goals[last] then last = x end
    if goals[x] < goals[first] then first = x end
  end
  if not first then return nil end
  local apart = goals[last] - goals[first]
  local ratio = apart > SLACK and (last.at - first.at) / apart or 1
  local together = {}
  for _, x in ipairs(are) do
    if abs(first.at + ratio * (goals[x] - goals[first]) - x.at) < SLACK then together[#together + 1] = x end
  end
  local now = count_in(tp, together, function(x) return goals[x] end, phase)
  if ratio <= 0 or now <= count_in(tp, were, function(x) return x.at end, phase) then return nil end
  return { from = first.at - ratio * (goals[first] - tp.start), len = ratio * tp.length }
end

--- The tuplets, each with the place where it was when its notes were written.
--- Those of an older project do not say it.
local function since(tuplets, list, goals, phase)
  local out, then_in, now_in
  for i, tp in ipairs(tuplets or {}) do
    if not tp.from and not tp.plain then
      then_in = then_in or by_time(list, function(x) return x.at end)
      now_in = now_in or by_time(list, function(x) return goals[x] end)
      local was = went_from(tp, goals, then_in, now_in, phase)
      if was then
        out = out or { unpack(tuplets) }
        out[i] = setmetatable(was, { __index = tp })
      end
    end
  end
  return out or tuplets
end

--- Read where the notes of a clip are written, with the tuplets kept beside
--- them and the bars (`{ start, num, den }`, in beats of the clip).
function M.read(notes, given, bars)
  local tuplets = given
  local phase = off_grid(bars[1].start, MOVED)
  local out = { tuplets = tuplets }
  out.notes, out.kept, out.far, out.moved = unmoved(notes, tuplets, phase)
  if out.notes then return out end
  out.notes, out.far, out.kept = {}, {}, {}
  local list = written_notes(notes)
  if #list == 0 then return out end
  local known, goals = 0, {}
  for _, x in ipairs(list) do
    goals[x] = said(x)
    if goals[x] then known = known + 1 end
  end
  local most = 2 * known >= #list
  local scale = scale_of(list, most)
  if scale ~= 1 then
    known, most = 0, false
  end
  tuplets = since(tuplets, list, goals, phase)
  local then_in = by_beat(tuplets, then_at)
  for _, x in ipairs(list) do
    x.of = tuplet_of(x, then_in, scale)
    x.len = tonumber(x.own.len)
    x.len = x.len and scale * x.len
  end
  if known < #list then guess(list, scale, bars[1].start) end
  for _, x in ipairs(list) do
    x.goal = most and goals[x] or x.goal
  end
  out.tuplets = arranged(list, tuplets, phase)
  out.moved = out.tuplets ~= given or scale ~= 1
  local now_in = by_beat(out.tuplets, now_at)
  for _, x in ipairs(list) do
    local n, own = x.note, x.own
    local place, tuplet = place_at(x.goal, own, now_in, phase, SIXTHS)
    place = place or place_at(x.goal, own, now_in, phase, SIXTHS, true) or x.goal - off_grid(x.goal - phase, MOVED)
    local function place_of(t) return (place_at(t, own, now_in, phase, SIXTHS, true)) end
    local finish, held, len, sounding = ending(n, own, scale, place, place, place_of)
    local drawn = drawn_end(finish, place, place_of, tuplet, phase)
    local written = held and drawn == finish and len or nil
    out.notes[x.i] = { place = place, place_end = drawn, written = written, tuplet = tuplet }
    out.far[x.i] = far_from(n, place, held and (sounding or len))
    local new = len and abs(len - scale * own.len) > SAME or false
    out.kept[x.i] = keep(n, place, len, sounding, len and (held or new), own.held and scale * own.held)
    out.moved = out.moved or new or abs(place - x.at) > SAME
  end
  return out
end

return M
