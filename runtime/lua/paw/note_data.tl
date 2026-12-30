local api = require("paw.api")
local util = require("paw.util")
local music = require("paw.music")
local written = require("paw.written")
local type types = require("paw.types")
local type objects = require("paw.objects")

local EPS = 1e-9

--- A field of a note, as the note line shows it and `:note.set` sets it.
--- `text` gives the field of a note in the units of the roll (`clip` is the
--- note's clip, for times in bars). `parse` reads a typed value into a
--- change of the note, or gives nil and what is wrong. `step` gives the
--- change that `+` (`by` 1) or `-` (`by` -1) makes, on the note grid of
--- the window (`grid`, its step in beats), or nil when the field has no
--- steps. `label` names the field in `K` and in the completion.
--- `toggle` gives the change that `~` makes, for a field with a switch.
--- `readonly` says why no key changes the field, for a field of data that
--- nothing can change now.
local record Field
  key: string
  label: string
  text: function(note: types.Note, clip: objects.Clip): string
  parse: function(text: string, note: types.Note, clip: objects.Clip): objects.NoteChangeInput, string
  step: function(note: types.Note, by: integer, clip: objects.Clip, grid: number): objects.NoteChangeInput
  toggle: function(note: types.Note, clip: objects.Clip): objects.NoteChangeInput
  readonly: string
end

--- A move of a note's own, kept with its start from the note's start: what
--- a register holds for each note that it holds.
local record Relative
  start: number
  type: types.ControlType
  number: integer
  value: number
end

--- `paw.note_data`: the data that belongs to one note, and its units. A
--- note has its fields (pitch, start, length, velocity, lyric) and its own
--- controllers as MIDI 2.0 has them: its pitch bend, its pressure and its
--- controllers. A clip keeps a note's controllers in its list of moves,
--- each with the note's key, and a move belongs to the note on its key
--- that sounds at its start. Every edit of notes takes them with the note
--- (the kernel does it). Each view that shows this data (`K`, the note
--- line, the note lanes, the event list) writes it with the functions
--- here, so that the units agree: time in bars, beats and hundredths, a
--- length in beats, a pitch bend in cents.
local record M
  type Field = Field
  type Relative = Relative
  --- The semitones of a note's pitch bend at its end of the wheel (MIDI
  --- 2.0, 48).
  BEND_RANGE: number
  --- The fields of a note, in the order the note line shows them.
  fields: {Field}
end

M.BEND_RANGE = 48

--- A value of a note's own pitch bend (-1 to 1) in cents.
function M.cents(value: number): integer
  local cents = value * M.BEND_RANGE * 100
  return math.floor(cents + (cents < 0 and -0.5 or 0.5))
end

--- A value of a move of a note in its units: "+100 cents" for the pitch
--- bend, else from 0 to 127.
function M.format(kind: types.ControlType, value: number): string
  if kind == "bend" then
    local cents = M.cents(value)
    return cents == 0 and "0 cents" or string.format("%+d cents", cents)
  end
  return tostring(math.floor(value * 127 + 0.5))
end

--- A typed value of a move of a note ("+100", "-50 cents", "64") as the
--- value that the clip keeps, or nil and what is wrong.
function M.parse(kind: types.ControlType, text: string): number, string
  local number = tonumber((text:gsub("%s*cents?%s*$", ""):gsub("%s*c%s*$", ""):gsub("^%s*%+?", "")))
  if not number then
    return nil, kind == "bend" and "a pitch bend is a number of cents, like +100" or "a value is 0 to 127"
  end
  if kind == "bend" then
    return util.clamp(number / (M.BEND_RANGE * 100), -1, 1)
  end
  return util.clamp(number / 127, 0, 1)
end

--- A number of beats in words: "1 beat", "0.5 beats".
function M.beats(beats: number): string
  return string.format("%g beat%s", beats, beats == 1 and "" or "s")
end

--- A time typed as bars, beats and hundredths ("3.2.50", "3.2", "3") as
--- a beat of the song, or nil and what is wrong.
function M.parse_time(text: string): number, string
  local bar, beat, part = text:match("^%s*(%d+)%.?(%d*)%.?(%d*)%s*$")
  if not bar then
    return nil, "a time is bar.beat.hundredths, like 3.2.50"
  end
  local at = paw.time.bar_start(math.floor(tonumber(bar)))
  local _, den = api.tempo_signature(at)
  local unit = 4 / (den or 4)
  return at + ((tonumber(beat) or 1) - 1 + (tonumber(part) or 0) / 100) * unit
end

--- True if the move `c` is a move of the note `note`: on its key, from its
--- start up to its end.
function M.owns(note: types.Note, c: types.Control): boolean
  return c.key == note.pitch and c.start >= note.start - EPS and c.start < note.start + note.length - EPS
end

--- The place of the first move of `controls` (in the order of their
--- start) at `beat` or after it.
local function first_at(controls: {types.Control}, beat: number): integer
  local lo, hi = 1, #controls + 1
  while lo < hi do
    local mid = (lo + hi) // 2
    if controls[mid].start < beat then
      lo = mid + 1
    else
      hi = mid
    end
  end
  return lo
end

--- The moves of a clip that belong to `note`, in the order they happen.
--- `controls` is a list of moves of the clip in the order of their start.
--- `owner_of` gives the id of the note that owns each move, as the kernel
--- tells it (`api.clip_control_owners`): of two notes on a key that sound
--- at a move, the one that started last. Without it, every move on the
--- key in the time of the note is the note's.
function M.own(controls: {types.Control}, note: types.Note, owner_of?: {types.Control: integer}): {types.Control}
  local out: {types.Control} = {}
  local finish = note.start + note.length - EPS
  local by_id = owner_of and note.id
  for i = first_at(controls, note.start - EPS), #controls do
    local c = controls[i]
    if c.start >= finish then
      break
    end
    if c.key == note.pitch and (not by_id or owner_of[c] == note.id) then
      out[#out + 1] = c
    end
  end
  return out
end

--- The owner of each move of `controls` (the list of the moves of the
--- clip `id`, in the kernel's order), by the move: for `own`.
function M.owners(id: integer, controls: {types.Control}): {types.Control: integer}
  local out: {types.Control: integer} = {}
  for i, owner in ipairs(api.clip_control_owners(id)) do
    if owner ~= 0 and controls[i] then
      out[controls[i]] = owner
    end
  end
  return out
end

--- The moves of `clip`: none read when it has none.
function M.controls_of(clip: objects.Clip): {types.Control}
  if (clip:get().control_count or 0) == 0 then
    return {}
  end
  return clip:controls()
end

--- The moves of `note`, each with its start from the note's start.
function M.relative(controls: {types.Control}, note: types.Note, owner_of?: {types.Control: integer}): {Relative}
  local out: {Relative} = {}
  for _, c in ipairs(M.own(controls, note, owner_of)) do
    out[#out + 1] = {start = c.start - note.start, type = c.type, number = c.number, value = c.value}
  end
  return out
end

--- The moves of `relative` for a note that starts at `start` on `pitch`.
function M.placed(relative: {Relative}, start: number, pitch: integer): {types.Control}
  local out: {types.Control} = {}
  for _, r in ipairs(relative or {}) do
    out[#out + 1] = {start = start + r.start, type = r.type, number = r.number, value = r.value, key = pitch}
  end
  return out
end

--- A text of a note's own pitch bend (`bends`, from `paw.clip_moves`): the
--- bend where the note ends, and
--- how many moves make it ("+100 cents at its end, 3 moves"), or nil.
function M.bend_text(bends: {types.Control}): string
  local last = bends[#bends]
  local count = #bends
  if not last then
    return nil
  end
  return string.format("%s at its end, %d move%s", M.format("bend", last.value), count, count == 1 and "" or "s")
end

local function whole(text: string, low: number, high: number, what: string): number, string
  local n = tonumber((text:gsub("^%s*v", "")))
  if not n or n ~= math.floor(n) or n < low or n > high then
    return nil, what
  end
  return n
end

M.fields = {
  {
    key = "pitch",
    label = "the pitch, a name like E5 or a number to 127",
    text = function(note: types.Note): string return music.name(note.pitch) end,
    parse = function(text: string): objects.NoteChangeInput, string
      local name: number | string = tonumber(text)
      if not name then
        name = text:gsub("%s", "")
      end
      local ok, pitch = pcall(music.pitch, name) as (boolean, integer)
      if not ok or not pitch or pitch < 0 or pitch > 127 then
        return nil, "a pitch is a name like E5 or a number to 127"
      end
      return {pitch = pitch}
    end,
    step = function(note: types.Note, by: integer): objects.NoteChangeInput
      return {pitch = math.floor(util.clamp(note.pitch + by, 0, 127))}
    end,
  },
  {
    key = "start",
    label = "where the note starts, in bars: 2.1.50",
    text = function(note: types.Note, clip: objects.Clip): string return paw.time.format(clip.start + note.start) end,
    parse = function(text: string, _: types.Note, clip: objects.Clip): objects.NoteChangeInput, string
      local beat, why = M.parse_time(text)
      if not beat then
        return nil, why
      end
      return {start = beat - clip.start}
    end,
    step = function(note: types.Note, by: integer, _: objects.Clip, grid: number): objects.NoteChangeInput
      local start = note.start + by * grid
      return {start = start, meta = written.goes(note, by * grid, start)}
    end,
  },
  {
    key = "length",
    label = "how long the note is, in beats",
    text = function(note: types.Note): string return M.beats(note.length) end,
    parse = function(text: string): objects.NoteChangeInput, string
      local beats = tonumber((text:gsub("%s*beats?%s*$", "")))
      if not beats or beats <= 0 then
        return nil, "a length is a number of beats above 0"
      end
      return {length = beats}
    end,
    step = function(note: types.Note, by: integer, _: objects.Clip, grid: number): objects.NoteChangeInput
      local length = math.max(grid, note.length + by * grid)
      return {length = length, meta = written.ends(note, length - note.length, length)}
    end,
  },
  {
    key = "velocity",
    label = "how hard the note plays, 1 to 127",
    text = function(note: types.Note): string return "v" .. note.velocity end,
    parse = function(text: string): objects.NoteChangeInput, string
      local v, why = whole(text, 1, 127, "a velocity is a whole number from 1 to 127")
      if not v then
        return nil, why
      end
      return {velocity = math.floor(v)}
    end,
    step = function(note: types.Note, by: integer): objects.NoteChangeInput
      local velocity = math.floor(util.clamp(note.velocity + by, 1, 127))
      return {velocity = velocity, meta = written.varies(note, velocity)}
    end,
  },
  {
    key = "lyric",
    label = "the words sung on the note",
    text = function(note: types.Note): string return note.lyric or "" end,
    parse = function(text: string): objects.NoteChangeInput, string return {lyric = text} end,
  },
}

--- The field `key`, or nil.
function M.field(key: string): Field
  for _, f in ipairs(M.fields) do
    if f.key == key then
      return f
    end
  end
  return nil
end

--- Add a field of notes, or put `field` in place of the field of its key.
function M.define(field: Field)
  for i, f in ipairs(M.fields) do
    if f.key == field.key then
      M.fields[i] = field
      return
    end
  end
  M.fields[#M.fields + 1] = field
end

return M
