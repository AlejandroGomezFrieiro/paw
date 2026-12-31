-- The signs of the score that write the tempo, and the points of the tempo
-- map that they write. A metronome mark (`Allegro q=132`) writes the tempo
-- that holds from it. `rit.` and `accel.` ramp to a fifth slower or faster,
-- and never go past the next change of the tempo. `a tempo` goes back to
-- the tempo from before the `rit.`.
--
-- The tempo map is the truth. Each mark keeps the points that it wrote
-- (`wrote` in the clip's `meta.notation.marks`), and a point belongs to its
-- mark while it is as the mark wrote it. All other points are the user's.
-- The signs belong to the whole score, so the signs of all the clips of the
-- timeline count. An edit of a sign writes the points of that sign, and of
-- the signs that say something else because of it: a ramp that ends or
-- starts at it, an `a tempo` that takes its value. The map stays as it is
-- everywhere else. A sign with a point that the user changed is held: it
-- writes nothing until the user edits that sign.
--
--   tempo.follow(clip, marks)   after an edit of the clip's marks
--   tempo.yield(beat, clip.id)  take the tempo signs of the other clips at a beat
--
-- Written in Teal (paw/lang.tl): paw compiles it as it loads.

local type types = require("paw.types")
local times = require("notation.times")

--- A point of the tempo map that a mark wrote, in beats of the window's
--- time. `under` is the point of the user that it covers.
local record Point
  beat: number
  bpm: number
  ramp: boolean
  under: types.TempoPoint
end

--- The points that a mark wrote when it stood at the beat `at` of the
--- window's time.
local record Wrote
  at: number
  points: {Point}
end

--- A mark that the notation keeps with a clip, in beats of the clip.
local record Mark
  id: string
  kind: string
  at: number
  to: number
  value: string
  bpm: number
  change: string
  wrote: Wrote
end

--- A sign that writes the tempo, in beats of the window's time. `bpm` or
--- `change` is set. A sign with words only has none of them.
local record Sign
  key: string
  clip: integer
  kept: Wrote
  at: number
  to: number
  value: string
  bpm: number
  change: string

  --- The points of the map that are as the sign wrote them.
  points: {Point}
  --- What the sign says where it stands: the points that it would write.
  says: {Point}
  --- The user changed a point of the sign, so it writes nothing.
  held: boolean
  --- The sign has no points at its place yet.
  fresh: boolean
end

local record M
  type Mark = Mark
  type Sign = Sign

  --- How far a sign that ramps goes: a fifth slower or faster.
  RAMPS: {string: number}
end

local NEAR = 1e-6
local TICK = 1 / paw.timegrid.TPQ

M.RAMPS = {["rit."] = 0.8, ["accel."] = 1.2}

local function near(a: number, b: number): boolean
  return math.abs(a - b) < NEAR
end

local function ramps(s: Sign): boolean
  return M.RAMPS[s.change] ~= nil
end

--- The index of the point in effect at a beat, or 1.
local function index_at(points: {types.TempoPoint}, beat: number): integer
  local found = 1
  for i, p in ipairs(points) do
    if p.beat < beat + NEAR then
      found = i
    end
  end
  return found
end

--- The point that is at a beat, or nil.
local function point_at(points: {types.TempoPoint}, beat: number): types.TempoPoint
  local i = index_at(points, beat)
  if points[i] and near(points[i].beat, beat) then
    return points[i]
  end
end

--- The tempo at a beat. A ramp is linear in time, so the square of the
--- tempo is linear in beats, as in the kernel.
local function tempo_at(points: {types.TempoPoint}, beat: number): number
  local i = index_at(points, beat)
  local p, after = points[i], points[i + 1]
  if not (p.ramp and after) then
    return p.bpm
  end
  local part = math.max(0, beat - p.beat) / (after.beat - p.beat)
  return math.sqrt(p.bpm ^ 2 + (after.bpm ^ 2 - p.bpm ^ 2) * part)
end

local function put(points: {types.TempoPoint}, beat: number, bpm: number, ramp: boolean)
  local p = point_at(points, beat)
  if p then
    p.bpm, p.ramp = bpm, ramp
  else
    local at = 1
    while points[at] and points[at].beat < beat do
      at = at + 1
    end
    table.insert(points, at, {beat = beat, bpm = bpm, ramp = ramp})
  end
end

--- A list without the points at the beats of `points`.
local function without(list: {types.TempoPoint}, points: {Point}): {types.TempoPoint}
  local out: {types.TempoPoint} = {}
  for _, p in ipairs(list) do
    local gone = false
    for _, own in ipairs(points) do
      gone = gone or near(own.beat, p.beat)
    end
    if not gone then
      out[#out + 1] = {beat = p.beat, bpm = p.bpm, ramp = p.ramp}
    end
  end
  return out
end

local function copied(list: {types.TempoPoint}): {types.TempoPoint}
  return without(list, {})
end

local function lay(map: {types.TempoPoint}, points: {Point})
  for _, p in ipairs(points) do
    put(map, p.beat, p.bpm, p.ramp)
  end
end

local function same(a: {Point}, b: {Point}): boolean
  for i, p in ipairs(a) do
    local q = b[i]
    if not (q and near(p.beat, q.beat) and near(p.bpm, q.bpm) and p.ramp == q.ramp) then
      return false
    end
  end
  return #a == #b
end

--- The first sign after the beat of sign `k`, or nil.
local function next_sign(signs: {Sign}, k: integer): Sign
  for j = k + 1, #signs do
    if signs[j].at > signs[k].at + NEAR then
      return signs[j]
    end
  end
end

--- The next change of the tempo after sign `k`: its beat, and its tempo
--- when it says one. `steady` is the tempo of an `a tempo` there.
local function following(map: {types.TempoPoint}, signs: {Sign}, k: integer, steady: number): number, number
  local at, bpm: number, number
  local p = map[index_at(map, signs[k].at) + 1]
  if p then
    at, bpm = p.beat, p.bpm
  end
  local s = next_sign(signs, k)
  if s and (not at or s.at < at + NEAR) then
    local there = at and near(at, s.at) and bpm or nil
    local says = not s.held and (s.bpm or s.change == "a tempo" and steady) or nil
    at, bpm = s.at, says or there
  end
  return at, bpm
end

--- What a ramp says: its start, and its end where nothing else gives it. The
--- next change keeps its own tempo, so the ramp ends a tick before it.
local function ramp_points(map: {types.TempoPoint}, signs: {Sign}, k: integer, steady: number): {Point}
  local s = signs[k]
  local now = tempo_at(map, s.at)
  local to = math.max(1, math.min(999, now * M.RAMPS[s.change]))
  local stop, bpm = following(map, signs, k, steady)
  local finish = s.to or stop or paw.time.bar_ceil(s.at + 2 * NEAR)
  local out: {Point} = {{beat = s.at, bpm = now, ramp = true}}
  if not stop or finish < stop - NEAR then
    out[2] = {beat = finish, bpm = to, ramp = false}
  elseif not bpm then
    out[2] = {beat = stop, bpm = to, ramp = false}
  elseif (to - now) * (to - bpm) >= 0 and stop - TICK > s.at + NEAR then
    out[2] = {beat = stop - TICK, bpm = to, ramp = false}
  end
  return out
end

--- What a sign says that holds `bpm` from a beat. Inside a ramp of the
--- user, a point a tick before it keeps the ramp up to there. `ramp` is the
--- beat of the last sign that ramps.
local function hold_points(map: {types.TempoPoint}, at: number, bpm: number, ramp: number): {Point}
  local out: {Point} = {}
  local p = map[index_at(map, at - 2 * NEAR)]
  local cuts = p.ramp and p.beat < at - TICK - NEAR and not (ramp and near(p.beat, ramp))
  if cuts and not near(tempo_at(map, at), bpm) then
    out[1] = {beat = at - TICK, bpm = tempo_at(map, at - TICK), ramp = false}
  end
  out[#out + 1] = {beat = at, bpm = bpm, ramp = false}
  return out
end

--- The map without the points of a held sign. A sign with no record has
--- the point at its beat. The map keeps the point at its start.
local function map_around(map: {types.TempoPoint}, s: Sign): {types.TempoPoint}
  if not s.held then
    return map
  end
  local out = without(map, s.kept and s.kept.points or {{beat = s.at}})
  if not out[1] or out[1].beat > map[1].beat + NEAR then
    table.insert(out, 1, map[1])
  end
  return out
end

--- Go through the signs in the order of their beats: set what each one says
--- on the map with the signs before it, and put the points that `write`
--- gives for it and the sign after it on the map. `steady` is the tempo from
--- before the ramps, and `ramp` the beat of the last ramp.
local function each_says(map: {types.TempoPoint}, signs: {Sign}, write: function(Sign, Sign): {Point})
  local steady, ramp: number, number
  for k, s in ipairs(signs) do
    local around = map_around(map, s)
    if ramps(s) then
      steady = steady or tempo_at(around, s.at)
      s.says = ramp_points(around, signs, k, steady)
    elseif s.bpm or s.change then
      s.says = hold_points(around, s.at, s.bpm or steady or tempo_at(around, s.at), ramp)
      steady = nil
    else
      s.says = {}
    end
    lay(map, write(s, next_sign(signs, k)))
    if ramps(s) and not s.held then
      ramp = s.at
    end
  end
end

--- The points of `kept` that the map still has as they were written, `by`
--- beats later. A ramp can start where another one ends, and then they share
--- the point.
local function intact(map: {types.TempoPoint}, signs: {Sign}, kept: Wrote, by: number): {Point}
  local out: {Point} = {}
  for _, w in ipairs(kept.points) do
    local beat = w.beat + by
    local p = point_at(map, beat)
    local ramp = w.ramp
    for _, s in ipairs(signs) do
      ramp = ramp or p and p.ramp and ramps(s) and near(s.at, beat)
    end
    if p and near(p.bpm, w.bpm) and p.ramp == ramp then
      out[#out + 1] = {beat = beat, bpm = w.bpm, ramp = w.ramp, under = w.under}
    end
  end
  return out
end

--- Find the points of a sign on the map. Gives how far away they are when
--- the sign moved and left them behind. A mark with no record of its points
--- is from a file or from an older version of paw. A copy of a clip finds the
--- points of its source, which writes them again.
local function find_points(map: {types.TempoPoint}, signs: {Sign}, s: Sign): number
  s.points = {}
  if not (s.bpm or s.change) then
    return 0
  end
  local there = point_at(map, s.at)
  if not s.kept then
    if s.bpm and there and near(there.bpm, s.bpm) and not there.ramp then
      s.points = {{beat = s.at, bpm = s.bpm, ramp = false}}
    else
      s.held = true
    end
    return 0
  end
  local by = s.at - s.kept.at
  local here = intact(map, signs, s.kept, by)
  if #here == #s.kept.points then
    s.points = here
  elseif #here > 0 or near(by, 0) then
    s.held = true
  else
    s.points = intact(map, signs, s.kept, 0)
    s.held = #s.points == 0 and there ~= nil
    s.fresh = not s.held
    return s.held and 0 or -by
  end
  return 0
end

--- The map as the user made it: without the points of the signs, and with
--- the points that they cover.
local function own_map(map: {types.TempoPoint}, signs: {Sign}): {types.TempoPoint}
  local out = map
  for _, s in ipairs(signs) do
    out = without(out, s.points)
  end
  for _, s in ipairs(signs) do
    for _, p in ipairs(s.points) do
      if p.under then
        put(out, p.beat, p.under.bpm, p.under.ramp)
      end
    end
  end
  if not out[1] or out[1].beat > map[1].beat + NEAR then
    table.insert(out, 1, {beat = map[1].beat, bpm = map[1].bpm, ramp = false})
  end
  return out
end

local function by_place(a: Sign, b: Sign): boolean
  if not near(a.at, b.at) then
    return a.at < b.at
  end
  return a.bpm ~= nil and b.bpm == nil
end

--- The signs on the map before an edit, with their points: a sign whose
--- clip moved is where its points are, and a sign with none is not there.
local function signs_before(map: {types.TempoPoint}, all: {Sign}): {Sign}
  local moves: {integer: number} = {}
  for i, s in ipairs(all) do
    moves[i] = find_points(map, all, s)
  end
  local out: {Sign} = {}
  for i, s in ipairs(all) do
    if not s.fresh or #s.points > 0 then
      s.at, s.to = s.at + moves[i], s.to and s.to + moves[i]
      out[#out + 1] = s
    end
  end
  table.sort(out, by_place)
  return out
end

--- The marks that the notation keeps with a clip.
function M.marks(c: types.Clip): {Mark}
  return (times.kept(c) as {string: {Mark}}).marks or {}
end

--- What tells a mark of a clip from the others and from itself before an
--- edit.
local function key_of(m: Mark): string
  return table.concat({tostring(m.id), m.at, tostring(m.to), tostring(m.value), tostring(m.bpm)}, " ")
end

--- Set the marks of a clip.
local function set_marks(c: types.Clip, marks: {Mark})
  local meta = paw.util.merge(c.meta, {}) as {string: {string: {Mark}}}
  meta.notation = paw.util.merge(meta.notation, {}) as {string: {Mark}}
  meta.notation.marks = #marks > 0 and marks or nil
  paw.api.clip_set(c.id, {meta = meta})
end

--- Keep with each mark the points that its sign has on the map.
local function keep(signs: {Sign})
  local by_clip: {integer: {string: Sign}} = {}
  for _, s in ipairs(signs) do
    local moved = s.kept and not near(s.kept.at, s.at)
    if not s.held and (moved or not same(s.points, s.kept and s.kept.points or {})) then
      by_clip[s.clip] = by_clip[s.clip] or {}
      by_clip[s.clip][s.key] = s
    end
  end
  for _, id in ipairs(paw.util.sorted_ids(by_clip)) do
    local c = paw.api.clip_get(id)
    local marks: {Mark} = {}
    for i, m in ipairs(M.marks(c)) do
      local s = by_clip[id][id .. " " .. key_of(m)]
      marks[i] = s and paw.util.shallow_copy(m) or m
      if s then
        marks[i].wrote = {at = s.at, points = s.points}
      end
    end
    set_marks(c, marks)
  end
end

local function bpm_text(bpm: number): string
  return string.format("%g", paw.util.round(bpm, 0.1))
end

--- Add "the rit. at 3.1.00 <one>" to `out` for the first of the signs, or
--- "the rit. at 3.1.00 and 2 more tempo marks <more>" for all of them.
local function add_words(out: {string}, signs: {Sign}, one: string, more: string)
  if #signs == 0 then
    return
  end
  local first = "the " .. signs[1].value .. " at " .. paw.tempo.place_text(signs[1].at)
  if #signs == 1 then
    out[#out + 1] = first .. " " .. one
  else
    out[#out + 1] = first .. " and " .. paw.util.amount(#signs - 1, "more tempo mark") .. " " .. more
  end
end

--- Add the words for the signs that the edit reaches and that write nothing.
local function left_words(out: {string}, left: {Sign})
  local changed, unknown: {Sign}, {Sign} = {}, {}
  for _, s in ipairs(left) do
    local list = s.kept and changed or unknown
    list[#list + 1] = s
  end
  add_words(out, changed, "keeps the tempo that you gave it", "keep the tempo that you gave them")
  add_words(out, unknown, "keeps the tempo that the song has there", "keep the tempo that the song has there")
end

--- Add the words for each `a tempo` that has another tempo after the edit.
local function moved_words(out: {string}, after: {Sign}, was: {string: Sign})
  local moved: {Sign} = {}
  local from, to: number, number
  for _, s in ipairs(after) do
    local old = was[s.key]
    local a, b = old and old.points[#old.points], s.points[#s.points]
    if s.change == "a tempo" and a and b and not near(a.bpm, b.bpm) then
      moved[#moved + 1] = s
      from, to = from or a.bpm, to or b.bpm
    end
  end
  if #moved > 0 then
    add_words(out, moved, "goes from " .. bpm_text(from) .. " to " .. bpm_text(to), "change their tempo")
  end
end

--- A command that acts on the change at a beat, as the user types it.
local function typed(name: string, beat: number, rest: string): string
  local place = paw.tempo.place_text(beat)
  local short = place:match("^(%d+%.%d+)%.00$")
  if short then
    return "`:" .. name .. " " .. short .. rest .. "`"
  end
  return "`:" .. name .. rest .. "` at " .. place
end

--- Whether a point of the map is of a sign: at its beat, or one that it
--- wrote.
local function is_of(p: types.TempoPoint, s: Sign): boolean
  return near(p.beat, s.at) or point_at(s.points as {types.TempoPoint}, p.beat) ~= nil
end

--- Add the words for the points that stay on the map when a sign `s` goes:
--- those of a held sign, or a ramp of the user that the sign covered. They
--- say what plays there, and the commands that take it away. `map` is the
--- map before the edit, `now` the map after it, and `after` the signs after
--- it. A point a tick before the next one ends a ramp, and nobody hears it.
local function stay_words(out: {string}, s: Sign, map: {types.TempoPoint}, now: {types.TempoPoint}, after: {Sign})
  local kept = s.held and s.kept
  local source = s.held and map or now
  local start = point_at(source, s.at)
  local finish = not kept and start and start.ramp and source[index_at(source, s.at) + 1]
  local what, how: string, {string} = nil, {}
  for i, p in ipairs(now) do
    local own = near(p.beat, s.at) or finish and near(p.beat, finish.beat)
    for _, w in ipairs(kept and kept.points or {}) do
      own = own or near(p.beat, w.beat + s.at - kept.at)
    end
    for _, sign in ipairs(after) do
      own = own and not is_of(p, sign)
    end
    local next_point = now[i + 1]
    if own and p.ramp and next_point then
      what = string.format("the ramp %s to %s", bpm_text(p.bpm), bpm_text(next_point.bpm))
      how[#how + 1] = typed("tempo.ramp", p.beat, " off")
    elseif own and not near(p.beat, s.at) and not (next_point and next_point.beat < p.beat + 2 * TICK) then
      what = what or "the tempo " .. bpm_text(p.bpm) .. " at " .. paw.tempo.place_text(p.beat)
      how[#how + 1] = typed("tempo.remove", p.beat, "")
    end
  end
  if what then
    out[#out + 1] = what
      .. " stays: "
      .. table.concat(how, " and ")
      .. (#how == 1 and " takes" or " take")
      .. " it away"
  end
end

--- Hold each sign of `after` whose points the user changed, and each sign
--- that holds a tempo and that its clip moved to a point of the user. `own` is
--- the map as the user made it. Gives the signs of the second kind.
local function hold(after: {Sign}, was: {string: Sign}, own: {types.TempoPoint}): {Sign}
  local left: {Sign} = {}
  for _, s in ipairs(after) do
    local old = was[s.key]
    s.held = old and old.held
    if old and old.fresh and (s.bpm or s.change == "a tempo") and s.at > NEAR and point_at(own, s.at) then
      s.held = true
      left[#left + 1] = s
    end
  end
  return left
end

--- Whether an edit reaches a sign, so that it writes its points: the sign is
--- new or moved, it says something else than before the edit, or the sign
--- `after_it` is now inside its ramp.
local function reaches(s: Sign, old: Sign, after_it: Sign): boolean
  if not old or old.fresh or not same(old.says, s.says) then
    return true
  end
  local last = old.points[#old.points]
  return last and after_it and last.beat > after_it.at + NEAR
end

--- Write the tempo after an edit that made the signs `before` into `after`.
--- Gives the words for what the user does not see at the edited sign, or nil:
--- the points that stay when a sign goes, the signs that keep their tempo,
--- and each `a tempo` that has another one.
local function retime(before: {Sign}, after: {Sign}): string
  local map = paw.tempolane.points()
  local was: {string: Sign} = {}
  for _, s in ipairs(before) do
    was[s.key] = s
  end
  before = signs_before(map, before)
  local own = own_map(map, before)
  each_says(copied(own), before, function(s: Sign): {Point} return s.points end)
  local left = hold(after, was, own)
  local out = copied(own)
  each_says(
    out,
    after,
    function(s: Sign, after_it: Sign): {Point}
      local old = was[s.key]
      local reached = reaches(s, old, after_it)
      if s.held and reached and not old.fresh then
        left[#left + 1] = s
      end
      s.points = s.held and {} or reached and s.says or old.points
      for _, p in ipairs(s.points) do
        p.under = point_at(own, p.beat)
      end
      return s.points
    end
  )
  paw.tempolane.set_points(out)
  keep(after)
  local stays: {string: boolean} = {}
  for _, s in ipairs(after) do
    stays[s.key] = true
  end
  local words: {string} = {}
  for _, s in ipairs(before) do
    if not stays[s.key] then
      stay_words(words, s, map, out, after)
    end
  end
  left_words(words, left)
  moved_words(words, after, was)
  return #words > 0 and table.concat(words, "; ") or nil
end

--- Whether a mark of clip `c` starts on its page: in the clip or in the bar
--- that it starts in, or after it where no other clip of the part plays. A
--- mark that a cut left in two clips starts in the first one.
local function starts(c: types.Clip, m: Mark, clips: {types.Clip}): boolean
  local beat = c.start + m.at
  if beat < times.page(c) + c.start - NEAR or m.at < -NEAR and m.to and m.to > NEAR then
    return false
  end
  if beat < c.start + c.length - NEAR then
    return true
  end
  for _, other in ipairs(clips) do
    if other.id ~= c.id and beat > other.start - NEAR and beat < other.start + other.length - NEAR then
      return false
    end
  end
  return true
end

--- Add the tempo signs among `marks` of clip `c` to `out`. `clips` are the
--- clips of its part.
local function add_signs(out: {Sign}, c: types.Clip, marks: {Mark}, clips: {types.Clip})
  for _, m in ipairs(marks) do
    if m.kind == "tempo" and starts(c, m, clips) then
      out[#out + 1] = {
        key = c.id .. " " .. key_of(m),
        clip = c.id,
        kept = m.wrote and m.wrote.at and m.wrote or nil,
        at = c.start + m.at,
        to = m.to and c.start + m.to,
        value = m.value,
        bpm = m.bpm,
        change = m.change,
      }
    end
  end
end

--- The parts of the timeline that the window shows: the song's, or those of
--- the subproject.
local function timeline(): {integer}
  local nest = paw.scope.nest()
  return paw.api.part_list({nest = nest and nest.id})
end

--- The tempo signs of the timeline of the window, in the order of their
--- beats, with `marks` in place of the marks of the clip `id`.
local function all_signs(id?: integer, marks?: {Mark}): {Sign}
  local out: {Sign} = {}
  for _, part in ipairs(timeline()) do
    local clips = paw.api.clip_list(part)
    for _, c in ipairs(clips) do
      if c.kind == "midi" then
        add_signs(out, c, c.id == id and marks or M.marks(c), clips)
      end
    end
  end
  table.sort(out, by_place)
  return out
end

--- The point that the ramp from a beat of the window's time goes to.
function M.ramp_end(beat: number): types.TempoPoint
  local points = paw.tempolane.points()
  return points[index_at(points, beat) + 1]
end

--- Take the tempo marks at a beat of the window's time from the clips that
--- are not the clip `id`: a beat of the score has one tempo mark.
local function take(beat: number, id: integer): boolean
  local taken = false
  for _, part in ipairs(timeline()) do
    for _, c in ipairs(paw.api.clip_list(part)) do
      local kept: {Mark} = {}
      local marks = c.id ~= id and M.marks(c) or {}
      for _, m in ipairs(marks) do
        if not (m.kind == "tempo" and near(c.start + m.at, beat)) then
          kept[#kept + 1] = m
        end
      end
      if #kept < #marks then
        set_marks(c, kept)
        taken = true
      end
    end
  end
  return taken
end

--- Take the tempo marks at a beat of the window's time from the clips that
--- are not the clip `id`, with the tempo that they wrote. Gives the words
--- of `retime`.
function M.yield(beat: number, id: integer): string
  local before = all_signs()
  return take(beat, id) and retime(before, all_signs()) or nil
end

--- The beat of each tempo mark of a list.
local function tempo_marks(marks: {Mark}): {string: number}
  local out: {string: number} = {}
  for _, m in ipairs(marks) do
    if m.kind == "tempo" then
      out[key_of(m)] = m.at
    end
  end
  return out
end

--- Add the beats of the marks of `a` that are not in `b` to `out`.
local function add_changed(out: {number}, a: {string: number}, b: {string: number})
  for key, at in pairs(a) do
    if not b[key] then
      out[#out + 1] = at
    end
  end
end

--- After an edit of the marks of a clip, which were `marks` before it:
--- write the tempo that the edited marks say, in the same undo step. A mark
--- at the beat of an edited one goes from the other clips. Gives the words of
--- `retime`.
function M.follow(clip: paw.Clip, marks: {Mark}): string
  local c = clip:get()
  local was, now = tempo_marks(marks), tempo_marks(M.marks(c))
  local changed: {number} = {}
  add_changed(changed, was, now)
  add_changed(changed, now, was)
  if #changed == 0 then
    return nil
  end
  local before = all_signs(c.id, marks)
  for _, at in ipairs(changed) do
    take(c.start + at, c.id)
  end
  return retime(before, all_signs())
end

return M
