-- The signs of the score that write the tempo, and the points of the tempo
-- map that they write. A metronome mark (`Allegro q=132`) writes the tempo
-- that holds from it. `rit.` and `accel.` ramp to a fifth slower or faster,
-- and never go past the next change of the tempo. `a tempo` goes back to
-- the tempo from before the `rit.`.
--
-- The signs belong to the whole score, so the signs of all the clips of the
-- timeline count. `without` takes away the points that signs wrote, where
-- they are still as the signs left them, and `with` writes the points of
-- signs. Each edit of a sign does the first with the signs before the edit
-- and the second with the signs after it. So the map depends on the signs,
-- and not on the order in which they were written.
--
--   tempo.follow(clip, marks)   after an edit of the clip's marks
--   tempo.yield(beat, clip.id)  take the tempo signs of the other clips at a beat
--
-- Written in Teal (paw/lang.tl): paw compiles it as it loads.

local type types = require("paw.types")

--- A mark that the notation keeps with a clip, in beats of the clip.
local record Mark
  kind: string
  at: number
  to: number
  value: string
  bpm: number
  change: string
end

--- A sign that writes the tempo, in beats of the window's time. `bpm` or
--- `change` is set. A sign with words only has none of them.
local record Sign
  at: number
  to: number
  value: string
  bpm: number
  change: string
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

--- The tempo that a ramp goes to from `bpm`.
local function goal(sign: Sign, bpm: number): number
  return math.max(1, math.min(999, bpm * M.RAMPS[sign.change]))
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

--- The point that is at a beat, and its index, or nil.
local function point_at(points: {types.TempoPoint}, beat: number): types.TempoPoint, integer
  local i = index_at(points, beat)
  if points[i] and near(points[i].beat, beat) then
    return points[i], i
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

--- Whether a sign that writes a point is at a beat.
local function sign_at(signs: {Sign}, beat: number, ramps?: boolean): boolean
  for _, s in ipairs(signs) do
    if near(s.at, beat) and (M.RAMPS[s.change] or not ramps and (s.bpm or s.change)) then
      return true
    end
  end
  return false
end

--- The points without those that the signs wrote. A point that is not as
--- its sign left it stays, and so does the point at the start.
function M.without(points: {types.TempoPoint}, signs: {Sign}): {types.TempoPoint}
  local gone, holds: {integer: boolean}, {integer: boolean} = {}, {}
  for _, s in ipairs(signs) do
    local p, i = point_at(points, s.at)
    if p and s.bpm then
      gone[i] = near(p.bpm, s.bpm) and not p.ramp
    elseif p and s.change == "a tempo" then
      gone[i] = true
    elseif p and p.ramp and M.RAMPS[s.change] then
      local last, before = points[i + 1], points[i - 1]
      if last and near(last.bpm, goal(s, p.bpm)) and not sign_at(signs, last.beat) then
        gone[i + 1] = true
      end
      -- A ramp that starts at a change of the user leaves that change.
      if before and (before.ramp and sign_at(signs, before.beat, true) or near(before.bpm, p.bpm)) then
        gone[i] = true
      else
        holds[i] = true
      end
    end
  end
  local out: {types.TempoPoint} = {}
  for i, p in ipairs(points) do
    if i == 1 or not gone[i] then
      out[#out + 1] = {beat = p.beat, bpm = p.bpm, ramp = p.ramp and not holds[i]}
    end
  end
  return out
end

--- The next change of the tempo after sign `k`: its beat, and its tempo
--- when it says one. `steady` is the tempo of an `a tempo` there.
local function following(points: {types.TempoPoint}, signs: {Sign}, k: integer, steady: number): number, number
  local at, bpm: number, number
  local p = points[index_at(points, signs[k].at) + 1]
  if p then
    at, bpm = p.beat, p.bpm
  end
  for j = k + 1, #signs do
    local s = signs[j]
    if s.at > signs[k].at + NEAR then
      if not at or s.at < at + NEAR then
        local there = at and near(at, s.at) and bpm or nil
        at, bpm = s.at, s.bpm or (s.change == "a tempo" and steady) or there
      end
      break
    end
  end
  return at, bpm
end

--- The points with those that the signs write, `signs` in the order of
--- their beats.
function M.with(points: {types.TempoPoint}, signs: {Sign}): {types.TempoPoint}
  local out: {types.TempoPoint} = {}
  for i, p in ipairs(points) do
    out[i] = {beat = p.beat, bpm = p.bpm, ramp = p.ramp}
  end
  -- The tempo from before the ramps, and the beat of the first of them.
  local steady, since: number, number
  for k, s in ipairs(signs) do
    local now = tempo_at(out, s.at)
    if since then
      local p = points[index_at(points, s.at - 2 * NEAR)]
      if p.beat > since + NEAR then
        steady, since = nil, nil
      end
    end
    if s.bpm then
      local p = point_at(out, s.at)
      put(out, s.at, s.bpm, p ~= nil and p.ramp and near(p.bpm, s.bpm))
      steady, since = nil, nil
    elseif s.change == "a tempo" then
      put(out, s.at, steady or now, false)
      steady, since = nil, nil
    elseif M.RAMPS[s.change] then
      steady, since = steady or now, since or s.at
      local stop, bpm = following(points, signs, k, steady)
      local to = goal(s, now)
      local finish = s.to or stop or paw.time.bar_ceil(s.at + 2 * NEAR)
      put(out, s.at, now, true)
      if not stop or finish < stop - NEAR then
        put(out, finish, to, false)
      elseif not bpm then
        put(out, stop, to, false)
      elseif (to - now) * (to - bpm) >= 0 and stop - TICK > s.at + NEAR then
        -- The next change keeps its own tempo: the ramp ends a tick before it.
        put(out, stop - TICK, to, false)
      end
    end
  end
  return out
end

local function by_place(a: Sign, b: Sign): boolean
  if not near(a.at, b.at) then
    return a.at < b.at
  end
  return a.bpm ~= nil and b.bpm == nil
end

--- The marks that the notation keeps with a clip.
function M.marks(c: types.Clip): {Mark}
  local own = c.meta and (c.meta as {string: {string: {Mark}}}).notation
  return own and own.marks or {}
end

--- Whether the page shows a mark of clip `c` at a beat: the beat is in the
--- clip, or after it where no other clip of the part plays.
local function shows(c: types.Clip, beat: number, clips: {types.Clip}): boolean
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
    if m.kind == "tempo" and shows(c, c.start + m.at, clips) then
      out[#out + 1] = {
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

local function retime(before: {Sign}, after: {Sign})
  paw.tempolane.set_points(M.with(M.without(paw.tempolane.points(), before), after))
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
        local meta = paw.util.merge(c.meta, {}) as {string: {string: {Mark}}}
        meta.notation = paw.util.merge(meta.notation, {}) as {string: {Mark}}
        meta.notation.marks = #kept > 0 and kept or nil
        paw.api.clip_set(c.id, {meta = meta})
        taken = true
      end
    end
  end
  return taken
end

--- Take the tempo marks at a beat of the window's time from the clips that
--- are not the clip `id`, with the tempo that they wrote.
function M.yield(beat: number, id: integer)
  local before = all_signs()
  if take(beat, id) then
    retime(before, all_signs())
  end
end

--- Each tempo mark of a list as text, with its beat.
local function tempo_marks(marks: {Mark}): {string: number}
  local out: {string: number} = {}
  for _, m in ipairs(marks) do
    if m.kind == "tempo" then
      out[table.concat({m.at, tostring(m.to), tostring(m.value), tostring(m.bpm)}, " ")] = m.at
    end
  end
  return out
end

--- After an edit of the marks of a clip, which were `marks` before it:
--- write the tempo that the signs of the score say, in the same undo step.
function M.follow(clip: paw.Clip, marks: {Mark})
  local c = clip:get()
  local was, now = tempo_marks(marks), tempo_marks(M.marks(c))
  local before: {Sign}
  for key, at in pairs(now) do
    if not was[key] then
      before = before or all_signs(c.id, marks)
      take(c.start + at, c.id)
    end
  end
  for key in pairs(was) do
    before = before or not now[key] and all_signs(c.id, marks) or nil
  end
  if before then
    retime(before, all_signs())
  end
end

return M
