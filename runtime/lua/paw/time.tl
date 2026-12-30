-- Musical time: bars, beats, seconds and timecode, by the tempo map of the
-- song or of the subproject that the window is in.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local type types = require("paw.types")

--- A bar line of `paw.time.bars`: its beat and its bar, from 1.
local record BarLine
  beat: number
  bar: integer
end

--- `paw.time`: musical time, by the tempo map.
local record M
  type BarLine = BarLine

  bar: function(at?: number): number
  bar_start: function(n: integer): number
  signature_at: function(beat?: number): integer, integer
  tempo_at: function(beat?: number): number
  tempo_points: function(): {types.TempoPoint}
  signature_points: function(): {types.SigPoint}
  bar_of: function(beat: number): integer
  bar_floor: function(beat: number): number
  bar_ceil: function(beat: number): number
  bars: function(from: number, to: number): {BarLine}
  lines: function(from: number, to: number, limit?: integer): {types.TempoLine}
  format: function(beats: number): string
  --- What a place typed after `:` can be, in words (`place`).
  PLACES: string
  at_text: function(beat: number): string
  place: function(text: string, from: number, song_bar?: function(n: integer): integer): number
  seconds: function(beats: number, at?: number): number
  to_seconds: function(beat: number): number
  to_beat: function(seconds: number): number
  clock: function(beat: number): string
  frame_rate: function(): number
  smpte: function(seconds: number): string
  smpte_seconds: function(text: string): number, string
  origin: function(): number
  own: function(): types.NestTime
  window: function(): types.WindowTime
  song_beat: function(beat: number): number
  local_beat: function(song_beat: number): number
  span: function(from: number, to: number): string
  rearrange: function(plan: types.RearrangePlan): types.Rearranged, string
  refused_text: function(refused: types.RearrangeRefused): string
end

-- These ask the tempo map (`paw.tempo`): bars follow the signature changes
-- along the song and seconds follow the tempo changes.
--
-- Beats are the beats of the window's time: in a window inside a
-- subproject, beat 0 is where the subproject's block starts in the song
-- (`origin`), and bars are the song's bars there, so that a subproject
-- shows the song's meter at its place. Bar numbers stay the song's;
-- `paw.scope.bar_offset` counts them from 1 at the scope's start.
--
-- A subproject with its own tempo or meter counts in its own map instead
-- (`paw.scope.own_time`): its bars from 1, at its tempo. A beat of the song
-- (the playhead's) is `paw.time.local_beat(beat)` in the window's time, and
-- back with `paw.time.song_beat`.

--- The map the window counts in, and the song's beat of its beat 0: the
--- song's map, or a subproject's own map (no offset then).
local record Map
  bar_of: function(self: Map, beat: number): integer
  bar_start: function(self: Map, bar: integer): number
  bar_length: function(self: Map, beat: number): number
  signature: function(self: Map, beat: number): integer, integer
  tempo: function(self: Map, beat: number): number
  bbt: function(self: Map, beat: number): integer, integer, number
  seconds: function(self: Map, beat: number): number
  lines: function(self: Map, from: number, to: number, limit?: integer): {types.TempoLine}
end

local song_map: Map = {
  bar_of = function(_: Map, beat: number): integer return api.tempo_bar_of(beat) end,
  bar_start = function(_: Map, bar: integer): number return api.tempo_bar_start(bar) end,
  bar_length = function(_: Map, beat: number): number return api.tempo_bar_length(beat) end,
  signature = function(_: Map, beat: number): (integer, integer) return api.tempo_signature(beat) end,
  tempo = function(_: Map, beat: number): number return api.tempo_at(beat) end,
  bbt = function(_: Map, beat: number): (integer, integer, number) return api.tempo_bbt(beat) end,
  seconds = function(_: Map, beat: number): number return api.tempo_seconds(beat) end,
  lines = function(_: Map, from: number, to: number, limit?: integer): {types.TempoLine}
    return api.tempo_lines(from, to, limit)
  end,
}

--- The song's beat of beat 0 of the window's time: where the subproject
--- the window is in starts in the song; 0 in the song.
function M.origin(): number
  local scope = paw.scope
  return scope and scope.origin and scope.origin() or 0
end

--- The own time of the subproject the window is in, when it has its own
--- tempo or meter; else nil.
function M.own(): types.NestTime
  local scope = paw.scope
  return scope and scope.own_time and scope.own_time() or nil
end

--- How the window counts time, for the kernel's edits on its beats: the
--- blocks that it was entered through, from the song inwards, and the
--- song's beat of beat 0 of the window. The row
--- map of the window gives it (`paw.groups.row_map`).
function M.window(): types.WindowTime
  local given = paw.scope and paw.scope.given_time()
  if given then
    return given
  end
  local groups = paw.groups
  if not groups then
    return {origin = 0}
  end
  local t = groups.row_map().time
  return {path = t.path, origin = t.origin, folds = t.folds}
end

--- The map the window counts in, and what to add to its beats for that map.
local function window_map(): Map, number
  local own = M.own()
  if own then
    return own as Map, 0
  end
  return song_map, M.origin()
end

--- The song's beat of a beat of the window's time.
function M.song_beat(beat: number): number
  local own = M.own()
  if own then
    return own:song_beat(beat)
  end
  return beat + M.origin()
end

--- The beat of the window's time at a beat of the song.
function M.local_beat(song_beat: number): number
  local own = M.own()
  if own then
    return own:nest_beat(song_beat)
  end
  return song_beat - M.origin()
end

--- Length in beats of the bar at beat `at` (the first bar if left out).
function M.bar(at?: number): number
  local m, o = window_map()
  return m:bar_length((at or 0) + o)
end

--- Beat where bar `n` (1-based) starts.
function M.bar_start(n: integer): number
  local m, o = window_map()
  return m:bar_start(n - 1) - o
end

--- The signature at a beat, as two numbers, as `paw.tempo` has it.
function M.signature_at(beat?: number): integer, integer
  local m, o = window_map()
  return m:signature((beat or 0) + o)
end

--- The tempo at a beat, as `paw.tempo` has it.
function M.tempo_at(beat?: number): number
  local m, o = window_map()
  return m:tempo((beat or 0) + o)
end

--- The tempo points of the window's time, the start's first:
--- `{ beat, bpm, ramp }`, beats of the window. In a subproject with its own tempo, its
--- own points; else the song's, from the window's origin.
function M.tempo_points(): {types.TempoPoint}
  local own = M.own()
  if own then
    return own:points().tempos
  end
  local o = M.origin()
  local out: {types.TempoPoint} = {}
  for i, p in ipairs(api.tempo_points().tempos) do
    out[i] = {beat = p.beat - o, bpm = p.bpm, ramp = p.ramp}
  end
  return out
end

--- The signature points of the window's time, the start's first:
--- `{ beat, num, den, bar }`, beats of the window, bars of its map. In a subproject
--- with its own tempo or meter, its own points; else the song's, from the
--- window's origin.
function M.signature_points(): {types.SigPoint}
  local own = M.own()
  if own then
    return own:points().signatures
  end
  local o = M.origin()
  local out: {types.SigPoint} = {}
  for i, s in ipairs(api.tempo_points().signatures) do
    out[i] = {beat = s.beat - o, num = s.num, den = s.den, bar = s.bar}
  end
  return out
end

--- The bar (1-based) a beat is in.
function M.bar_of(beat: number): integer
  local m, o = window_map()
  return m:bar_of(beat + o) + 1
end

--- Where the bar a beat is in starts.
function M.bar_floor(beat: number): number
  local m, o = window_map()
  return m:bar_start(m:bar_of(beat + o)) - o
end

--- The first bar line at or after a beat.
function M.bar_ceil(beat: number): number
  local m, o = window_map()
  local song = beat + o
  local bar = m:bar_of(song)
  local start = m:bar_start(bar)
  -- The bar of a beat a hair before a bar line can be the bar after the
  -- line (the kernel rounds): its start is then the line asked for, not
  -- a bar before the next one.
  if start >= song - 1e-12 then
    return start - o
  end
  return m:bar_start(bar + 1) - o
end

--- The bar lines from beat `from` up to `to`: { beat, bar } each, bars
--- counting from 1.
function M.bars(from: number, to: number): {BarLine}
  local m, o = window_map()
  local out: {BarLine} = {}
  from, to = from + o, to + o
  local bar = m:bar_of(math.max(0, from))
  if m:bar_start(bar) < from - 1e-9 then
    bar = bar + 1
  end
  while #out < 10000 do
    local beat = m:bar_start(bar)
    if beat >= to then
      break
    end
    out[#out + 1] = {beat = beat - o, bar = bar + 1}
    bar = bar + 1
  end
  return out
end

--- The bar and beat lines from beat `from` up to `to`, at most `limit`:
--- { beat, bar, index } each, `index` 0 on a bar line, bars from 1, as
--- `paw.tempo.lines` gives them for the song. In a subproject with its own
--- meter, they are its bars.
function M.lines(from: number, to: number, limit?: integer): {types.TempoLine}
  local m, o = window_map()
  local out = m:lines(from + o, to + o, limit)
  if o ~= 0 then
    for _, line in ipairs(out) do
      line.beat = line.beat - o
    end
  end
  return out
end

--- "bar.beat.hundredths" for a position in beats, counting from 1; beats
--- are of the signature's unit (an eighth in 6/8).
function M.format(beats: number): string
  local m, o = window_map()
  local bar, beat, frac = m:bbt(beats + o)
  local part = math.floor(frac * 100 + 0.5)
  if part >= 100 then
    part = 99
  end
  return string.format("%d.%d.%02d", bar + 1, beat + 1, part)
end

--- The exact place of a beat for a message of an action at the cursor:
--- its bar, beat and hundredths, and its time from the start of the song
--- to the millisecond: `1.2.37 · 0:00.897`.
function M.at_text(beat: number): string
  local seconds = M.to_seconds(beat)
  return string.format("%s · %d:%06.3f", M.format(beat), math.floor(seconds / 60), seconds % 60)
end

--- What a place typed after `:` can be, in words.
M.PLACES = "a place is bar.beat.hundredths (3.2.50), or an offset: bars (+2), a note value (+1/16) or a time (+12ms)"

--- The beat of a place typed after `:`, from the beat `from`: `3.2.50`
--- (bar, beat of the meter, hundredths), `+2` `-1` (bars, with the same
--- place in the bar), `+1/16` `-3/8t` (note values) or `+12ms` `-1.5s`
--- (time, by the tempo map). `song_bar` gives the bar of the window for
--- a typed bar (its scope's bar 1 is its start). Nil when the text is no
--- place.
function M.place(text: string, from: number, song_bar?: function(n: integer): integer): number
  text = text:match("^%s*(.-)%s*$")
  local bar, beat, part = text:match("^(%d+)%.(%d+)%.?(%d*)$")
  if bar then
    local at = M.bar_start(song_bar and song_bar(math.tointeger(tonumber(bar))) or math.tointeger(tonumber(bar)))
    local _, den = M.signature_at(at)
    return at + (tonumber(beat) - 1 + (tonumber(part) or 0) / 100) * 4 / den
  end
  local sign, rest = text:match("^([+-])(.+)$")
  if not sign then
    return nil
  end
  local dir = sign == "+" and 1 or -1
  local bars = rest:match("^(%d+)$")
  if bars then
    local n = M.bar_of(from)
    local start = M.bar_start(n)
    return M.bar_start(n + dir * math.tointeger(tonumber(bars))) + from - start
  end
  local num, den, triplet = rest:match("^(%d+)/(%d+)(t?)$")
  if num and tonumber(den) > 0 then
    return from + dir * tonumber(num) * 4 / tonumber(den) * (triplet == "t" and 2 / 3 or 1)
  end
  local amount, unit = rest:match("^(%d*%.?%d+)(m?s)$")
  if amount then
    local seconds = tonumber(amount) / (unit == "ms" and 1000 or 1)
    return M.to_beat(M.to_seconds(from) + dir * seconds)
  end
end

--- Seconds that `beats` beats take from beat `at` (the start if left out).
function M.seconds(beats: number, at?: number): number
  local m, o = window_map()
  at = (at or 0) + o
  return m:seconds(at + beats) - m:seconds(at)
end

--- Seconds from the start of the song to beat `beat`.
function M.to_seconds(beat: number): number
  return api.tempo_seconds(M.song_beat(beat))
end

--- The beat at `seconds` from the start of the song.
function M.to_beat(seconds: number): number
  return M.local_beat(api.tempo_beat(seconds))
end

--- "m:ss.s" for a beat's time from the start of the song.
function M.clock(beat: number): string
  local seconds = M.to_seconds(beat)
  return string.format("%d:%04.1f", math.floor(seconds / 60), seconds % 60)
end

--- The frames per second of the project (`paw.project.frame_rate`), or
--- nil when none is set.
function M.frame_rate(): number
  return (api.project_get as function(string): number)("frame_rate")
end

--- Frames in one second of timecode at `rate`: 30 at 29.97, 24 at 23.976.
local function nominal(rate: number): integer
  return math.ceil(rate - 1e-6) as integer
end

--- "hh:mm:ss:ff", the SMPTE timecode of a time in seconds, in the frames
--- of the project; nil when the project has no frame rate. A time between
--- two frames shows the frame that it is in. A rate that is not whole,
--- such as 29.97, counts its frames without drop frames.
function M.smpte(seconds: number): string
  local rate = M.frame_rate()
  if not rate then
    return nil
  end
  local per = nominal(rate)
  local frames = math.floor(math.max(0, seconds) * rate + 1e-6)
  local whole = math.floor(frames / per)
  return string.format(
    "%02d:%02d:%02d:%02d", math.floor(whole / 3600), math.floor(whole / 60) % 60, whole % 60, frames % per
  )
end

--- The seconds of an SMPTE timecode "hh:mm:ss:ff" in the frames of the
--- project, or nil and why not.
function M.smpte_seconds(text: string): number, string
  local h, m, s, f = text:match("^(%d+):(%d%d):(%d%d):(%d+)$")
  if not h then
    return nil, "a timecode is hh:mm:ss:ff, like 00:00:22:05"
  end
  local rate = M.frame_rate()
  if not rate then
    return nil, "a timecode needs the frame rate of the project: `:framerate 25`"
  end
  local per = nominal(rate)
  if tonumber(f) >= per or tonumber(m) >= 60 or tonumber(s) >= 60 then
    return nil, string.format("%s is not a timecode at %g frames per second", text, rate)
  end
  local whole = (tonumber(h) * 60 + tonumber(m)) * 60 + tonumber(s)
  return (whole * per + tonumber(f)) / rate
end

--- The bars of the time from `from` to `to`, both counted whole: "bars 77
--- to 86", or "bar 77" for a time in one bar.
function M.span(from: number, to: number): string
  local first, last = M.bar_of(from), M.bar_of(math.max(from, to - 1e-6))
  if first == last then
    return "bar " .. first
  end
  return string.format("bars %d to %d", first, last)
end

--- Rearrange the time of the song, or of the subproject that the window
--- shows, in one undo step named `plan.label`. The time from `plan.from`
--- to `plan.to` goes, and the spans of the old time in `plan.pieces` take
--- its place, one after another from `plan.from`. The time after `plan.to`
--- moves by the change of length. Each piece moves its clips and its
--- automation, and with `carry = "all"` (the default) its marks, regions,
--- key changes, tempo and meter: it starts with the tempo, meter and key
--- that were in effect at its old start. `carry = "parts"` moves the clips
--- and the automation only, and `plan.parts`, a list of part ids, then moves
--- just those parts.
---
--- `plan.taken` is for a move, a plan with two pieces that change places: it
--- is the piece that moves. A region that an edge cuts then does not stop
--- the plan. It gets shorter where these beats leave it, and longer where
--- they land inside it.
---
--- ```lua
--- -- Swap bars 5 to 8 and bars 9 to 12 of a song in 4/4.
--- paw.time.rearrange({ from = 16, to = 48, pieces = { { from = 32, to = 48 }, { from = 16, to = 32 } } })
--- ```
---
--- Returns the report: for each piece, its new start (`at`), the counts
--- of its `clips`, `parts`, `marks` and `regions`, the `tempo`, `meter` and
--- `key` that it brings to its new place, and its `words`. Nothing
--- changes, and it returns the report with `refused` and a message, when
--- a piece edge cuts a region and the plan has no `taken` (`refused.kind`
--- is `"region"`), or when the song has key changes but no key before the
--- first one and the plan puts a stretch with no key where a key is
--- (`"key"`): that stretch would play in a key that it never had.
function M.rearrange(plan: types.RearrangePlan): types.Rearranged, string
  local window = plan.window
  if window == nil and paw.scope then
    local win = paw.scope.window()
    window = win and win.id
  end
  local report = api.time_rearrange(
    {
      from = plan.from,
      to = plan.to,
      pieces = plan.pieces,
      carry = plan.carry,
      parts = plan.parts,
      taken = plan.taken,
      label = plan.label,
      window = window,
    }
  )
  local refused = report.refused
  if refused then
    return report, M.refused_text(refused)
  end
  return report
end

--- The words of the refusal of a rearrange: "the region Build (bars 11
--- to 13) crosses the edge at 13.1.00", or "bars 1 to 4 have no key: set
--- the key of the song first (:key at bar 1)".
function M.refused_text(refused: types.RearrangeRefused): string
  if refused.kind == "key" then
    local first = "the song from bar " .. M.bar_of(refused.beat) .. " has"
    if refused.length then
      local span = M.span(refused.beat, refused.beat + refused.length)
      first = span .. (span:find("^bars ") and " have" or " has")
    end
    return first .. " no key: set the key of the song first (:key at bar 1)"
  end
  local name = refused.name or "with no name"
  local span = M.span(refused.beat, refused.beat + (refused.length or 0))
  return string.format("the region %s (%s) crosses the edge at %s", name, span, M.format(refused.edge or refused.beat))
end

return M
