-- Stretching, pitch shifting and looping clips: `paw.stretch`.
--
-- An audio clip plays its file `clip.stretch` times as long (2 is half
-- speed) and `clip.pitch` semitones higher, each without changing the
-- other. The stretched sound is made once, apart, and played when it is
-- ready; until then the clip is silent and says so (`clip.stretching`).
-- `clip.offset` stays in seconds of the file, so a second of the clip is
-- `1 / stretch` seconds of the file (`M.file_seconds`), unless warp
-- markers stretch its parts differently (`M.warp_add`): each is a moment
-- of the file pinned to a place in the clip, `{ source, target, beat }`
-- in `clip.warp`, and moving one stretches the sound between it and its
-- neighbours alone. The sound is made a part at a time, from its start,
-- and plays as far as it is made: a long file is heard at once.
--
-- A clip in the "stretch" timebase keeps its start and its length on their
-- beats when the tempo changes: its stretch follows, from the tempo its
-- sound is at (`clip.source_tempo`, which recordings know).
--
-- Any clip can loop (`clip.repeat`): it repeats what it plays from
-- `clip.loop_start` (beats from its start, 0 or less) for
-- `clip.loop_length` beats, again and again to its end. Trimming its start
-- turns the loop round rather than running out of it; a cut gives both
-- pieces the same loop, each from where it begins.
--
-- The rules of where a clip plays its file from are the kernel's
-- (crates/paw-core/src/session/clip_time.rs), in the time of the window.
local api = require("paw.api")
local options = require("paw.options")
local time = require("paw.time")
local timegrid = require("paw.timegrid")
local util = require("paw.util")
local type types = require("paw.types")
local type TakesModule = require("paw.takes")

local record M
end

local EPS = 1e-9

--- The fields of how a clip plays that `M.carry` gives a piece.
local CARRIED = {
  "timebase",
  "stretch",
  "pitch",
  "stretch_mode",
  "source_tempo",
  "warp",
  "formants",
  "loop",
  "loop_length",
  "loop_start",
}

--- The time in the file of an audio clip that plays `by` beats after its start.
function M.file_at(c: types.Clip, by: number): number
  return api.clip_file_at(c, by, time.window())
end

--- How many seconds of its file an audio clip plays in `beats` beats from
--- `at` beats after its start (0 when left out).
function M.file_seconds(c: types.Clip, beats: number, at?: number): number
  return api.clip_file_seconds(c, beats, at, time.window())
end

--- How many seconds of its file an audio clip plays before its start: the
--- room there is to drag its start earlier.
function M.lead(c: types.Clip): number
  return api.clip_lead(c, time.window())
end

--- The time in the file of an audio clip that plays `by` beats after its
--- start. It obeys the stretch, the warp markers and the bend of the clip
--- along the tempo (`clip.bent`, when it follows a tempo that changes in it).
function M.moved(c: types.Clip, by: number): types.ClipMoved
  return api.clip_moved(c, by, time.window())
end

--- Move what a looped clip plays as `M.moved` says, in the project: its
--- offset or notes (and other takes' notes), and where its loop begins.
function M.move_content(id: integer, by: number)
  local c = api.clip_get(id)
  local m = M.moved(c, by)
  if c.kind == "audio" then
    api.clip_set(id, {offset = m.offset})
  elseif math.abs(m.shift) > EPS then
    local notes = api.clip_notes(id)
    for _, n in ipairs(notes) do
      n.start = n.start + m.shift
    end
    local controls = c.control_count > 0 and api.clip_controls(id) or nil
    api.clip_set_notes(id, notes)
    if controls then
      for _, move in ipairs(controls) do
        move.start = move.start + m.shift
      end
      api.clip_set_controls(id, controls)
    end
    (require("paw.takes") as TakesModule).shift(id, m.shift)
    api.clip_move_times(id, m.shift)
  end
  if m.loop_start then
    api.clip_set(id, {loop_start = m.loop_start})
  end
end

--- Give `snap` the playback values of `c`. `snap` is the snapshot of a
--- piece of clip `c` that starts `by` beats into it. The values are its
--- stretch, shift and timebase, and its loop from the start of the piece.
--- Returns `M.moved(c, by)`.
function M.carry(c: types.Clip, snap: types.ClipSnapshot, by: number): types.ClipMoved
  local fields = snap as {string: types.Meta}
  for _, key in ipairs(CARRIED) do
    fields[key] = nil
  end
  local carried, m = api.clip_carry(c, by, time.window())
  for key, value in pairs(carried as {string: types.Meta}) do
    fields[key] = value
  end
  return m
end

local function need_audio(c: types.Clip)
  if c.kind ~= "audio" then
    error("only audio clips are stretched or shifted", 3)
  end
end

--- Make what a clip plays `k` times as long: its length, fades and loop
--- with it, from its start. With `set`, its stretch too.
local function scale(c: types.Clip, k: number, set: boolean)
  if set then
    api.clip_set(c.id, {stretch = c.stretch * k})
  end
  local seconds = time.seconds(c.length, c.start) * k
  local length = time.to_beat(time.to_seconds(c.start) + seconds) - c.start
  api.clip_set(c.id, {length = length})
  local ratio = length / c.length
  api.clip_move_times(c.id, 0, ratio)
  api.clip_set(c.id, {fade_in = math.min(c.fade_in * ratio, length)})
  api.clip_set(c.id, {fade_out = math.min(c.fade_out * ratio, length)})
  if c.loop_length then
    api.clip_set(c.id, {loop_length = c.loop_length * ratio})
    api.clip_set(c.id, {loop_start = (c.loop_start or 0) * ratio})
  end
end

--- Stretch an audio clip to play its file `ratio` times as long, with the
--- same sound. It becomes longer or shorter from its start by the same ratio.
function M.set(id: integer, ratio: number)
  local c = api.clip_get(id)
  need_audio(c)
  if math.abs(ratio - c.stretch) > EPS then
    scale(c, ratio / c.stretch, true)
  end
end

--- Stretch an audio clip. Its current sound then lasts `beats` beats.
function M.to(id: integer, beats: number)
  local c = api.clip_get(id)
  need_audio(c)
  if beats <= 0 then
    error("a clip lasts more than 0 beats", 2)
  end
  local k = time.seconds(beats, c.start) / time.seconds(c.length, c.start)
  scale(c, k, true)
end

--- Stretch an audio clip over beats `from` to `to`. It starts at `from`,
--- continues until `to`, and plays its current sound.
function M.fit(id: integer, from: number, to: number)
  api.clip_set(id, {start = math.max(0, from)})
  M.to(id, to - from)
end

--- Play an audio clip's file at its own speed again, at its own length,
--- without warp markers.
function M.reset(id: integer)
  if #(api.clip_get(id).warp or {}) > 0 then
    api.clip_set(id, {warp = {}})
  end
  M.set(id, 1)
end

--- A warp marker as it is saved: the time of the file, and the time of
--- the clip where it plays.
local record Marker
  source: number
  target: number
end

--- A clip's warp markers as they are saved (`{ source, target }` each),
--- nil for none.
function M.markers(c: types.Clip): {Marker}
  if #(c.warp or {}) == 0 then
    return nil
  end
  local out: {Marker} = {}
  for i, m in ipairs(c.warp) do
    out[i] = {source = m.source, target = m.target}
  end
  return out
end

--- Put a warp marker on an audio clip at `beat`. It pins the time of its
--- file that plays there (nothing moves). Returns its index.
function M.warp_add(id: integer, beat: number): integer
  need_audio(api.clip_get(id))
  return api.clip_warp_add(id, beat)
end

--- Move warp marker `index` of a clip to play at `beat`. The sound between
--- it and the markers next to it stretches, and the start and the end of
--- the clip do not move. The stretch on each side stays between 0.25 and 4.
--- Returns its index, which can be different.
function M.warp_move(id: integer, index: integer, beat: number): integer
  return api.clip_warp_move(id, index, beat)
end

--- Take warp marker `index` off a clip.
function M.warp_remove(id: integer, index: integer)
  api.clip_warp_remove(id, index)
end

--- The index of a clip's warp marker nearest `beat`, and how far it is.
function M.warp_near(c: types.Clip, beat: number): integer, number
  local best: integer
  local dist: number
  for i, m in ipairs(c.warp or {}) do
    local d = math.abs(m.beat - beat)
    if not dist or d < dist then
      best, dist = i, d
    end
  end
  return best, dist
end

--- Move every warp marker of a clip onto the nearest line of a grid of
--- `step` beats (`paw.timegrid.step()` when left out), from the first on.
function M.warp_snap(id: integer, step?: number)
  step = step or timegrid.step()
  local n = #(api.clip_get(id).warp or {})
  local i = 1
  while i <= n do
    local m = api.clip_get(id).warp[i]
    local to = math.floor(m.beat / step + 0.5) * step
    i = M.warp_move(id, i, to) + 1
    n = #api.clip_get(id).warp
  end
end

--- Shift an audio clip's pitch to `semitones` (fractions allowed) above its file's.
function M.pitch(id: integer, semitones: number)
  need_audio(api.clip_get(id))
  api.clip_set(id, {pitch = semitones})
end

--- Make an audio clip follow the tempo, with its sound at `bpm`. If `bpm`
--- is not given, it is the tempo at the start of the clip, for its current
--- stretch. With `bpm` false, the clip keeps its time again. Its length
--- changes with its stretch, so it plays the same sound.
function M.follow(id: integer, bpm?: number | boolean)
  local c = api.clip_get(id)
  need_audio(c)
  if bpm == false then
    return api.clip_set(id, {timebase = "time"})
  end
  api.clip_set(id, {timebase = "stretch"})
  if bpm is number then
    api.clip_set(id, {source_tempo = bpm})
    local now = api.clip_get(id).stretch
    if math.abs(now - c.stretch) > EPS then
      scale(c, now / c.stretch, false)
    end
  end
end

--- Loop a clip (`on` true), or stop its loop (false). `beats`, when given,
--- is the length of the part that repeats.
function M.loop(id: integer, on: boolean, beats?: number)
  if beats then
    api.clip_set(id, {loop_length = beats})
  end
  api.clip_set(id, {loop = on})
end

--- Where a looped clip's repeats begin, in beats from its start, past the
--- first: where its notches are drawn. At most `limit` (256) of them.
function M.repeats(c: types.Clip, limit?: integer): {number}
  local out: {number} = {}
  if not (c.loop and c.loop_length and c.loop_length > EPS) then
    return out
  end
  local at = (c.loop_start or 0) % c.loop_length
  if at < EPS then
    at = c.loop_length
  end
  while at < c.length - EPS and #out < (limit or 256) do
    out[#out + 1] = at
    at = at + c.loop_length
  end
  return out
end

--- The `notes` of a MIDI clip as they sound, counted from its start. For a
--- looped clip, these are the notes of its repeated range again and again,
--- each cut at the end of its repeat. At most `limit` of them.
function M.sounding(c: types.Clip, notes: {types.Note}, limit?: integer): {types.Note}
  if not (c.loop and c.loop_length and c.loop_length > EPS) then
    return notes
  end
  local out: {types.Note} = {}
  local period, from = c.loop_length, c.loop_start or 0
  local most: number = limit or math.huge
  local base = from % period
  base = base > EPS and base - period or 0
  while base < c.length - EPS and #out < most do
    for _, n in ipairs(notes) do
      if n.start >= from - EPS and n.start < from + period - EPS then
        local at = base + n.start - from
        if at >= -EPS and at < c.length - EPS and #out < most then
          local note = util.shallow_copy(n)
          note.start, note.length = at, math.min(n.length, base + period - at)
          out[#out + 1] = note
        end
      end
    end
    base = base + period
  end
  table.sort(out, function(a: types.Note, b: types.Note): boolean return a.start < b.start end)
  return out
end

--- The stretch, shift and loop of a clip in a few characters, for its
--- label: "×1.5 +3st ↻". `stretching…` shows while paw makes its sound. Nil
--- for a clip with none of these.
function M.badge(c: types.Clip): string
  local ascii = options.opt.ascii
  local parts: {string} = {}
  if c.stretching then
    parts[#parts + 1] = ascii and "stretching~" or "stretching…"
  end
  if c.stretch and math.abs(c.stretch - 1) > EPS then
    parts[#parts + 1] = string.format(ascii and "x%.3g" or "×%.3g", c.stretch)
  end
  if c.pitch and math.abs(c.pitch) > EPS then
    parts[#parts + 1] = string.format("%+.3gst", c.pitch)
  end
  if c.timebase == "stretch" then
    parts[#parts + 1] = ascii and "bpm" or "♩"
  end
  if c.loop then
    parts[#parts + 1] = ascii and "loop" or "↻"
  end
  return #parts > 0 and table.concat(parts, " ") or nil
end

return M
