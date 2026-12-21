-- `paw.tempo`: the tempo map. Tempo and time signature can change along the
-- song; everything that turns beats into seconds or bars asks here.
--
--   paw.tempo.at(17)                       -- BPM at beat 17
--   paw.tempo.set(16, 96)                  -- 96 BPM from beat 16 on
--   paw.tempo.set(8, 120, { ramp = true }) -- from beat 8, ramp to the next point
--   paw.tempo.remove(16)
--   paw.tempo.points()                     -- { { beat, bpm, ramp }, ... }
--   paw.tempo.set_signature(9, 6, 8)       -- bar 9 and on in 6/8
--   paw.tempo.signature_at(33)             -- 6, 8
--   paw.tempo.beats_to_seconds(16)  paw.tempo.seconds_to_beats(8)
--   paw.tempo.bar_of(33)                   -- 9 (bars count from 1)
--
-- A ramp changes the tempo linearly in time, as REAPER's does. A signature
-- change starts a new bar where it is, cutting short a bar it falls inside.
-- `paw.project.tempo` is the tempo at the start.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type CommandModule = require("paw.command")

--- What `paw.tempo.set` takes besides the beat and the tempo.
local record SetOptions
  ramp: boolean
end

--- A change that a ruler marks (`paw.tempo.marks`).
local record Mark
  beat: number
  text: string
  kind: string
end

--- A change of the time axis as `paw.tempo.change_at` reads it: its beat
--- and its words (`78 bpm`, `6/8`, `A minor`).
local record Change
  beat: number
  text: string
end

--- What a command that takes a change says when the place has none: the
--- kind of change (`tempo change`), the command before the place
--- (`:tempo.move 85`) and its verb (`moves`).
local record ChangeAsk
  what: string
  command: string
  verb: string
end

--- How `paw.tempo.commands` defines a command: as `paw.command` does.
local type Define = function(
  name: string, run: function(ctx: CommandModule.Context): (CommandModule.Result), opts?: CommandModule.Options
)

local record M
  type SetOptions = SetOptions
  type Mark = Mark
  type Define = Define
  type Change = Change
  type ChangeAsk = ChangeAsk
  beats_to_seconds: function(beat: number): number
  seconds_to_beats: function(seconds: number): number
  is_bar_line: function(beat: number): boolean
end

--- The tempo at a beat (the start if left out).
function M.at(beat?: number): number
  return api.tempo_at(beat or 0)
end

--- Set the tempo from `beat`. With `opts.ramp`, ramp from here to the tempo
--- of the next point, and do not hold. Without it, a point keeps its value.
function M.set(beat: number, bpm: number, opts?: SetOptions)
  api.tempo_set(beat, bpm, opts and opts.ramp)
end

--- Remove the tempo change at `beat`.
function M.remove(beat: number)
  api.tempo_remove(beat)
end

--- Every tempo point, the start's first: { beat, bpm, ramp }.
function M.points(): {types.TempoPoint}
  return api.tempo_points().tempos
end

--- Every signature point, the start's first: `{ beat, bar, num, den }`.
function M.signatures(): {types.SigPoint}
  return api.tempo_points().signatures
end

--- The signature at a beat, as two numbers.
function M.signature_at(beat?: number): integer, integer
  return api.tempo_signature(beat or 0)
end

--- Start bar `bar` (the first bar is 1) in `num`/`den`, up to the next change.
function M.set_signature(bar: integer, num: integer, den: integer)
  api.signature_set(api.tempo_bar_start(bar - 1), num, den)
end

--- Remove the signature change that starts bar `bar`.
function M.remove_signature(bar: integer)
  api.signature_remove(api.tempo_bar_start(bar - 1))
end

--- Replace the whole map: `set_points({ { beat = 0, bpm = 120 } }, { { beat = 0, num = 4, den = 4 } })`.
function M.set_points(tempos?: {types.TempoPoint}, signatures?: {types.SigPoint})
  api.tempo_set_points(tempos or M.points(), signatures or M.signatures())
end

M.beats_to_seconds = api.tempo_seconds
M.seconds_to_beats = api.tempo_beat

--- Seconds from beat `from` to beat `to`.
function M.seconds_between(from: number, to: number): number
  return api.tempo_seconds(to) - api.tempo_seconds(from)
end

--- The bar that contains a beat, counted from 1.
function M.bar_of(beat: number): integer
  return api.tempo_bar_of(beat) + 1
end

--- Where bar `n` (the first bar is 1) starts, in beats.
function M.bar_start(n: integer): number
  return api.tempo_bar_start(n - 1)
end

--- The song's beat of beat 0 of the window's time (`paw.time.origin`):
--- where the subproject the window is in starts. The functions below that
--- take a place in the window (`place`, `marks`, `is_bar_line` and the
--- commands) add it; the others take beats of the song.
local function origin(): number
  return paw.time and paw.time.origin() or 0
end

--- The own time of the subproject the window is in, when it has its own
--- tempo or meter (`paw.time.own`): the window's beats are its beats then.
local function own(): types.NestTime
  return paw.time and paw.time.own() or nil
end

--- Whether a bar starts at this beat of the window's time.
function M.is_bar_line(beat: number): boolean
  local o = own()
  if o then
    return o:is_bar_line(beat)
  end
  return api.tempo_is_bar_line(beat + origin())
end

--- The bar and beat lines from one beat to another: { beat, bar, index },
--- `index` 0 on a bar line (bars count from 1).
function M.lines(from: number, to: number, limit?: integer): {types.TempoLine}
  return api.tempo_lines(from, to, limit)
end

--- What a tempo change reads as on a ruler: "96" or "120>" for a ramp.
function M.label(point: types.TempoPoint): string
  return string.format("%g", math.floor(point.bpm * 100 + 0.5) / 100) .. (point.ramp and ">" or "")
end

--- Tempo and signature changes from one beat to another, for a ruler to
--- mark: { beat, text, kind = "tempo" | "signature" }, the start's left out.
function M.marks(from: number, to: number): {Mark}
  -- In the window's time: in a subproject, from its start, or its own
  -- changes when it has its own time.
  local out: {Mark} = {}
  for i, t in ipairs(paw.time.tempo_points()) do
    if i > 1 and t.beat >= from and t.beat < to then
      out[#out + 1] = {beat = t.beat, text = M.label(t), kind = "tempo"}
    end
  end
  for i, s in ipairs(paw.time.signature_points()) do
    if i > 1 and s.beat >= from and s.beat < to then
      out[#out + 1] = {beat = s.beat, text = s.num .. "/" .. s.den, kind = "signature"}
    end
  end
  table.sort(out, function(a: Mark, b: Mark): boolean return a.beat < b.beat end)
  return out
end

-- Commands ------------------------------------------------------------------

--- A place given to a command: a bar (`17`), a bar and beat (`17.3`), a
--- bar of the song (`@19`), or `cursor` / `here`. The beat of the cursor
--- when nothing is given. In a scope with time (`paw.scope`), bars are its
--- own, from 1 at its start; `@19` is bar 19 of the song all the same.
--- The beat is of the window's time (in a subproject, from its start).
function M.place(text?: CommandModule.Arg): number
  if text == nil or text == "cursor" or text == "here" then
    return paw.cursor.beat
  end
  -- `@19`: a bar of the song, whatever bar a scope shows there.
  local song, bar_text, beat = tostring(text):match("^(@?)(%d+)%.?(%d*)$")
  if not bar_text then
    error(
      "a place is a bar (17), a bar and beat (17.3), a bar of the song (@19) or `cursor`, not " .. tostring(text), 0
    )
  end
  local bar = tonumber(bar_text) as integer
  if bar < 1 then
    error("bars count from 1", 0)
  end
  -- In a scope with time, its own bars.
  local offset = song == "" and paw.scope and paw.scope.bar_offset() or 0
  local unit = math.max(0, (tonumber(beat) or 1) - 1) as integer
  local mine = own()
  if mine and song == "" then
    return mine:from_bbt(bar - 1 + offset, unit)
  end
  return paw.time.local_beat(api.tempo_from_bbt(bar - 1 + offset, unit))
end

--- The tempo point in effect at a beat.
function M.point_at(beat: number): types.TempoPoint
  local found: types.TempoPoint
  for _, p in ipairs(M.points()) do
    if p.beat <= beat + 1e-9 then
      found = p
    end
  end
  return found
end

--- The bar of a place that a command takes counts from the start of the
--- scope (`paw.tempo.place`).
local function bar_offset(): integer
  return paw.scope and paw.scope.bar_offset() or 0
end

--- A beat in the words of a command's message, in the bars that a typed
--- place counts: "90.3.00" (bar, beat of the meter, hundredths). A beat
--- before the start of the window reads as its start.
function M.place_text(beat: number): string
  local bar, rest = paw.time.format(math.max(beat, 0)):match("^(%-?%d+)(%..*)$")
  return tostring(math.floor(tonumber(bar) - bar_offset())) .. rest
end

--- The bar.beat to type after a command for a change at `beat` (`90.3`),
--- when it is on a beat of the meter; else nil.
local function typed_place(beat: number): string
  local place, hundredths = M.place_text(beat):match("^(%d+%.%d+)%.(%d+)$")
  if hundredths ~= "00" then
    return nil
  end
  return place
end

--- The words of a change: "78 bpm at 90.3.00".
local function change_words(c: Change): string
  return c.text .. " at " .. M.place_text(c.beat)
end

--- Why no change is at a place, with the nearest before and after it and
--- the command that takes the nearer one.
local function none_at(changes: {Change}, from: number, to: number, place: string, ask: ChangeAsk): string
  local before, after: Change, Change
  for _, c in ipairs(changes) do
    if c.beat < from - 1e-6 then
      before = c
    elseif c.beat >= to - 1e-6 and not after then
      after = c
    end
  end
  local text = string.format("no %s %s", ask.what, place)
  local near: {string} = {}
  if before then
    near[#near + 1] = change_words(before)
  end
  if after then
    near[#near + 1] = change_words(after)
  end
  if #near == 0 then
    return text
  end
  text = text .. ". The nearest: " .. table.concat(near, ", ")
  local nearer = before
  if not nearer or (after and after.beat - to < from - before.beat) then
    nearer = after
  end
  local typed = typed_place(nearer.beat)
  if typed then
    text = string.format("%s. %s %s %s the one at %s", text, ask.command, typed, ask.verb, typed)
  end
  return text
end

--- The tempo changes of the window's time, without the start's, as
--- `change_at` reads them.
function M.tempo_changes(): {Change}
  local out: {Change} = {}
  for i, p in ipairs(paw.time.tempo_points()) do
    if i > 1 then
      out[#out + 1] = {beat = p.beat, text = string.format("%g bpm", p.bpm)}
    end
  end
  return out
end

--- The signature changes of the window's time, without the start's, as
--- `change_at` reads them.
function M.signature_changes(): {Change}
  local out: {Change} = {}
  for i, s in ipairs(paw.time.signature_points()) do
    if i > 1 then
      out[#out + 1] = {beat = s.beat, text = s.num .. "/" .. s.den}
    end
  end
  return out
end

--- The change that a command of the time axis takes: the one at the
--- place, never one far from it. `place` is nil for the cursor (the change
--- at the cursor's beat, else the one change in its bar), a bar (`17`,
--- `@19`: the one change in that bar) or a bar and beat (`17.3`: the
--- change at that beat). `changes` are in order of beat. Gives the change,
--- or nil and why: the nearest changes and the command that takes one, or
--- each change of a bar that has more than one.
function M.change_at(changes: {Change}, place: string, ask: ChangeAsk): Change, string
  local by_beat = place ~= nil and tostring(place):match("^%d+%.%d+$") ~= nil
  local beat = M.place(place)
  if place == nil or place == "cursor" or place == "here" or by_beat then
    for _, c in ipairs(changes) do
      if math.abs(c.beat - beat) < 1e-6 then
        return c
      end
    end
    if by_beat then
      return nil, none_at(changes, beat, beat + 1e-6, "at " .. M.place_text(beat), ask)
    end
  end
  local from = paw.time.bar_floor(beat + 1e-9)
  local to = paw.time.bar_ceil(from + 1e-6)
  local bar = paw.time.bar_of(from) - bar_offset()
  local inside: {Change} = {}
  for _, c in ipairs(changes) do
    if c.beat >= from - 1e-6 and c.beat < to - 1e-6 then
      inside[#inside + 1] = c
    end
  end
  if #inside == 1 then
    return inside[1]
  end
  if #inside == 0 then
    return nil, none_at(changes, from, to, "in bar " .. bar, ask)
  end
  local words: {string} = {}
  for _, c in ipairs(inside) do
    words[#words + 1] = change_words(c)
  end
  local last = words[#words]
  table.remove(words)
  local text = string.format("bar %d has %d %ss: %s and %s", bar, #inside, ask.what, table.concat(words, ", "), last)
  local typed = typed_place(inside[#inside].beat)
  return nil, typed and string.format("%s. Give the beat: %s %s", text, ask.command, typed) or text
end

--- What a position of the window's time reads as in commands' messages:
--- "bar 9" or "9.2.50".
local function where(beat: number): string
  local offset = paw.scope and paw.scope.bar_offset() or 0
  if M.is_bar_line(beat) then
    return "bar " .. (paw.time.bar_of(beat) - offset)
  end
  return paw.time.format(beat)
end

local nest_tempo = api.nest_get as function(id: integer, key: string): types.NestTempo

--- The subproject the window is in when it follows the song's tempo, or
--- nil: there `:tempo` changes the song's map at its place, and says so.
local function following(): contracts.Scope
  local nest = paw.scope and paw.scope.nest()
  if not nest then
    return nil
  end
  local ok, tempo = pcall(nest_tempo, nest.id, "tempo") as (boolean, types.NestTempo)
  if ok and tempo and tempo.mode == "own" then
    return nil
  end
  return nest
end

--- The subproject the window is in when it has a tempo of its own, or
--- nil: there `:tempo` changes its own map.
local function owning(): contracts.Scope
  local nest = paw.scope and paw.scope.nest()
  if not nest then
    return nil
  end
  local ok, tempo = pcall(nest_tempo, nest.id, "tempo") as (boolean, types.NestTempo)
  if ok and tempo and tempo.mode == "own" then
    return nest
  end
  return nil
end

--- Where a change at a beat of the window is, for a message: in a
--- subproject that follows the song's tempo, the song's bar
--- ("the song's tempo at bar 33").
local function changed_at(beat: number): string
  if following() then
    local song = paw.time.song_beat(beat)
    if api.tempo_is_bar_line(song) then
      return "the song's tempo at bar " .. M.bar_of(song)
    end
    local bar, b = api.tempo_bbt(song)
    return string.format("the song's tempo at %d.%d", bar + 1, b + 1)
  end
  return where(beat)
end

--- The whole map as text, for example "120 bpm 4/4 at bar 1, 90 bpm from bar 3 with a ramp, ...".
function M.describe(): {string}
  local parts: {string} = {}
  for _, p in ipairs(M.points()) do
    parts[#parts + 1] = string.format(
      "%s: %g bpm%s", where(p.beat - origin()), p.bpm, p.ramp and ", ramping to the next" or ""
    )
  end
  for _, s in ipairs(M.signatures()) do
    parts[#parts + 1] = string.format("bar %d: %d/%d", s.bar, s.num, s.den)
  end
  return parts
end

local taps: {number} = {}

--- Completion for a place: `at`, `here`, and the bars where something changes.
local function places(_: string, info: CommandModule.Info): {string}
  if info.words[#info.words] == "at" then
    local out = {"cursor"}
    for _, p in ipairs(M.points()) do
      out[#out + 1] = tostring(M.bar_of(p.beat))
    end
    for _, sig in ipairs(M.signatures()) do
      out[#out + 1] = tostring(sig.bar)
    end
    return out
  end
  return {"at", "here"}
end

local SIGNATURES = {"4/4", "3/4", "6/8", "2/4", "5/4", "7/8", "12/8", "9/8"}

--- Define the tempo and time signature commands with `command`.
function M.commands(command: Define)
  command(
    "tempo",
    function(ctx: CommandModule.Context): CommandModule.Result
      local a = ctx.args
      local bpm = tonumber(a[1])
      if a.by then
        bpm = paw.project.tempo + (tonumber(a.by) or 0 / 0)
      end
      if not bpm and a[1] == nil and a.by == nil then
        local beat = paw.cursor.beat
        paw.notify(
          string.format(
            "tempo is %g bpm at the start, %g at the cursor (%s)", paw.project.tempo, M.at(beat), where(beat)
          )
        )
        return
      end
      if not bpm or not (bpm >= 1 and bpm <= 999) then
        error(string.format("a tempo is from 1 to 999 bpm, not %s", a.by and tostring(bpm) or tostring(a[1])), 0)
      end
      local at = a.at or (a[2] == "at" and (a[3] or "cursor")) or ((a[2] == "here" or a[2] == "cursor") and "cursor")
      -- Without a place, the tempo at the window's start: in a subproject
      -- that follows the song's tempo, the song's where it starts.
      local beat = at and M.place(at) or 0
      local owned, follows = owning(), following()
      if not (at or owned or follows) then
        paw.project.tempo = bpm
        paw.notify(string.format("%g bpm", bpm))
        return
      end
      paw.tempolane.add(beat, bpm)
      if owned then
        paw.notify(string.format("%g bpm: the subproject's own tempo%s", bpm, at and (" from " .. where(beat)) or ""))
      elseif follows then
        paw.notify(string.format("%g bpm: %s", bpm, changed_at(beat)))
      else
        paw.notify(string.format("%g bpm from %s", bpm, where(beat)))
      end
    end,
    {
      desc = "Show or set the tempo: `tempo 140` (at the start), `tempo 96 at 17` (bar 17), `tempo 96 here`, `tempo by=-1`",
      label = "Set the tempo",
      complete = function(text: string, info: CommandModule.Info): {string}
        if info.index == 1 then
          return {tostring(math.floor(M.at(paw.cursor.beat) + 0.5))}
        end
        return places(text, info)
      end,
    }
  )

  command(
    "tempo.ramp",
    function(ctx: CommandModule.Context): CommandModule.Result
      local a = ctx.args
      local beat = (a[1] or a.at) and M.place(a.at or (a[1] == "at" and a[2] or a[1])) or paw.cursor.beat
      local p = paw.tempolane.point_at(beat)
      local on = not p.ramp
      if a.off or a[1] == "off" then
        on = false
      end
      paw.tempolane.ramp(p.beat, on)
      paw.notify(string.format("%g bpm at %s %s", p.bpm, where(p.beat), on and "ramps to the next change" or "holds"))
    end,
    {
      desc = "Make the tempo change before the cursor ramp to the next one, or hold again: `tempo.ramp`, `tempo.ramp 9`",
      label = "Ramp the tempo",
      complete = function(): {string} return {"off", "at"} end,
    }
  )

  command(
    "tempo.remove",
    function(ctx: CommandModule.Context): CommandModule.Result
      local place = ctx.args[1] and tostring(ctx.args[1]) or nil
      local ask: ChangeAsk = {what = "tempo change", command = ":tempo.remove", verb = "removes"}
      local c, why = M.change_at(M.tempo_changes(), place, ask)
      if not c then
        paw.notify(why, "warn")
        return nil
      end
      local before: types.TempoPoint
      for _, p in ipairs(paw.time.tempo_points()) do
        if p.beat < c.beat - 1e-6 then
          before = p
        end
      end
      paw.tempolane.remove(c.beat)
      paw.notify(
        string.format("removed %s: %g bpm from %s plays on", change_words(c), before.bpm, M.place_text(before.beat))
      )
    end,
    {
      desc = "Remove the tempo change at the cursor or in its bar, or in a bar or at a beat: `tempo.remove 17`, `tempo.remove 17.3`",
      label = "Remove a tempo change",
      complete = function(): {CommandModule.Candidate}
        local out: {CommandModule.Candidate} = {}
        for i, p in ipairs(M.points()) do
          if i > 1 then
            out[#out + 1] = {text = tostring(M.bar_of(p.beat)), desc = string.format("%g bpm", p.bpm)}
          end
        end
        return out
      end,
    }
  )

  command(
    "tempo.tap",
    function(): CommandModule.Result
      local now = api.now()
      -- A pause of 2 s starts again, and so does a clock that went back
      -- (another clock: a test steps its own).
      if #taps > 0 and (now - taps[#taps] > 2000 or now < taps[#taps]) then
        taps = {}
      end
      taps[#taps + 1] = now
      while #taps > 8 do
        table.remove(taps, 1)
      end
      if #taps < 2 then
        paw.notify("tap again in time")
        return
      end
      local bpm = 60000 * (#taps - 1) / (taps[#taps] - taps[1])
      bpm = math.floor(math.max(1, math.min(999, bpm)) * 10 + 0.5) / 10
      local p = paw.tempolane.point_at(paw.cursor.beat)
      paw.tempolane.add(p.beat, bpm)
      paw.notify(string.format("tapped %g bpm at %s", bpm, where(p.beat)))
    end,
    {desc = "Tap in time, again and again, to set the tempo in effect at the cursor", label = "Tap the tempo"}
  )

  command(
    "timesig",
    function(ctx: CommandModule.Context): CommandModule.Result
      local a = ctx.args
      local text = a[1]
      if text == nil then
        local num, den = paw.time.signature_at(paw.cursor.beat)
        paw.notify(string.format("%d/%d at %s", num, den, where(paw.cursor.beat)))
        return
      end
      local num, den = tostring(text):match("^(%d+)/(%d+)$")
      if not num then
        error("write a time signature as 6/8", 0)
      end
      local at = a.at or (a[2] == "at" and a[3]) or a[2]
      local beat = at and M.place(at) or paw.time.bar_floor(paw.cursor.beat)
      paw.tempolane.signature_set(beat, tonumber(num) as integer, tonumber(den) as integer)
      paw.notify(string.format("%s/%s from %s", num, den, where(beat)))
    end,
    {
      desc = "Set the time signature from the cursor's bar on, or from a bar: `timesig 6/8`, `timesig 3/4 at 9`",
      label = "Set the time signature",
      complete = function(text: string, info: CommandModule.Info): {string}
        if info.index == 1 then
          return SIGNATURES
        end
        return places(text, info)
      end,
    }
  )

  command(
    "timesig.remove",
    function(ctx: CommandModule.Context): CommandModule.Result
      local place = ctx.args[1] and tostring(ctx.args[1]) or nil
      local ask: ChangeAsk = {what = "signature change", command = ":timesig.remove", verb = "removes"}
      local c, why = M.change_at(M.signature_changes(), place, ask)
      if not c then
        paw.notify(why, "warn")
        return nil
      end
      local before: types.SigPoint
      for _, s in ipairs(paw.time.signature_points()) do
        if s.beat < c.beat - 1e-6 then
          before = s
        end
      end
      paw.tempolane.signature_remove(c.beat)
      paw.notify(
        string.format(
          "removed %s: %d/%d from %s goes on", change_words(c), before.num, before.den, M.place_text(before.beat)
        )
      )
    end,
    {
      desc = "Remove the time signature change at the cursor or in its bar, or in a bar or at a beat: `timesig.remove 9`",
      label = "Remove a time signature change",
      complete = function(): {CommandModule.Candidate}
        local out: {CommandModule.Candidate} = {}
        for i, sig in ipairs(M.signatures()) do
          if i > 1 then
            out[#out + 1] = {text = tostring(sig.bar), desc = sig.num .. "/" .. sig.den}
          end
        end
        return out
      end,
    }
  )
end

return M
