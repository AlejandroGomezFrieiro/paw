-- Note names and a few scales, for scripts that would rather say "C4" than 60.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.

--- A pitch as typed in a query or a range: one pitch, or a pitch class.
local record PitchWord
  pitch: integer
  class: integer
end

local record M
  type PitchWord = PitchWord
  scales: {string: {integer}}
end

local consts = require("paw.types.consts")

local names = consts.PITCH_NAMES
local offsets: {string: integer} = {C = 0, D = 2, E = 4, F = 5, G = 7, A = 9, B = 11}

--- MIDI note number for a name such as "C4", "f#3" or "Bb2". Numbers pass through.
function M.pitch(note: number | string): integer
  -- A number passes as it is, as the Lua did: a pitch is a whole number.
  if note is number then
    return note as integer
  end
  local letter, accidental, octave = tostring(note):match("^([A-Ga-g])([#b]?)(-?%d+)$")
  if not letter then
    error("not a note name: " .. tostring(note), 2)
  end
  local semitone = offsets[letter:upper()] + (accidental == "#" and 1 or accidental == "b" and -1 or 0)
  return ((tonumber(octave) as integer) + 1) * 12 + semitone
end

--- Name of a MIDI note number: 60 -> "C4".
function M.name(pitch: integer): string
  return names[pitch % 12 + 1] .. (math.floor(pitch / 12) - 1)
end

local cc_names: {integer: string} = {
  [0] = "Bank select",
  [1] = "Modulation",
  [2] = "Breath",
  [4] = "Foot pedal",
  [5] = "Portamento time",
  [6] = "Data entry",
  [7] = "Volume",
  [8] = "Balance",
  [10] = "Pan",
  [11] = "Expression",
  [12] = "Effect 1",
  [13] = "Effect 2",
  [16] = "General 1",
  [17] = "General 2",
  [18] = "General 3",
  [19] = "General 4",
  [64] = "Sustain pedal",
  [65] = "Portamento",
  [66] = "Sostenuto pedal",
  [67] = "Soft pedal",
  [68] = "Legato",
  [69] = "Hold 2",
  [70] = "Variation",
  [71] = "Resonance",
  [72] = "Release",
  [73] = "Attack",
  [74] = "Cutoff",
  [75] = "Decay",
  [76] = "Vibrato rate",
  [77] = "Vibrato depth",
  [78] = "Vibrato delay",
  [84] = "Portamento control",
  [91] = "Reverb",
  [92] = "Tremolo",
  [93] = "Chorus",
  [94] = "Detune",
  [95] = "Phaser",
  [96] = "Data increment",
  [97] = "Data decrement",
  [98] = "NRPN fine",
  [99] = "NRPN coarse",
  [100] = "RPN fine",
  [101] = "RPN coarse",
  [120] = "All sound off",
  [121] = "Reset controllers",
  [122] = "Local control",
  [123] = "All notes off",
  [124] = "Omni off",
  [125] = "Omni on",
  [126] = "Mono",
  [127] = "Poly",
}

--- The name of MIDI controller `number` as MIDI 1.0 defines it
--- ("Modulation" for 1), the fine half of one for 32 to 63, or nil for a
--- number that MIDI 1.0 leaves free.
function M.cc_name(number: integer): string
  if number >= 32 and number <= 63 and cc_names[number - 32] then
    return cc_names[number - 32] .. " fine"
  end
  return cc_names[number]
end

--- True if a MIDI pitch is a black key.
function M.is_black(pitch: integer): boolean
  return #names[pitch % 12 + 1] == 2
end

M.scales = {
  major = {0, 2, 4, 5, 7, 9, 11},
  minor = {0, 2, 3, 5, 7, 8, 10},
  dorian = {0, 2, 3, 5, 7, 9, 10},
  pentatonic = {0, 2, 4, 7, 9},
  minor_pentatonic = {0, 3, 5, 7, 10},
  blues = {0, 3, 5, 6, 7, 10},
  chromatic = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11},
}

--- Pitch of scale degree `degree` (1 is the root, 8 the octave above).
function M.degree(root: number | string, scale: string | {integer}, degree: integer): integer
  local steps: {integer}
  if scale is {integer} then
    steps = scale
  else
    steps = M.scales[scale]
  end
  if not steps then
    error("unknown scale " .. tostring(scale), 2)
  end
  local index = degree - 1
  return M.pitch(root) + steps[index % #steps + 1] + 12 * math.floor(index / #steps)
end

local NOTE: {string: integer} = {c = 0, d = 2, e = 4, f = 5, g = 7, a = 9, b = 11}

--- A pitch as typed in a query or an Ex range: `{ pitch = 61 }` for `c#4`
--- or `61`, `{ class = 1 }` for `c#` in any octave; nil when it is not one.
function M.pitch_word(text: string): PitchWord
  local n = text:match("^%d+$")
  if n then
    local number = tonumber(n) as integer
    return number <= 127 and {pitch = number} or nil
  end
  local letter, acc, octave = text:match("^([A-Ga-g])([#b]?)(%-?%d*)$")
  if not letter or octave == "-" then
    return nil
  end
  local semitone = NOTE[letter:lower()] + (acc == "#" and 1 or acc == "b" and -1 or 0)
  if octave == "" then
    return {class = semitone % 12}
  end
  local pitch = ((tonumber(octave) as integer) + 1) * 12 + semitone
  if pitch < 0 or pitch > 127 then
    return nil
  end
  return {pitch = pitch}
end

local LETTERS = "cdefgab"
local NATURAL: {integer} = {0, 2, 4, 5, 7, 9, 11}
local SHARP_ORDER = "fcgdaeb"

--- The alteration that a key signature of `fifths` (sharps above zero,
--- flats below) gives the letter at `index` (1 for c, 7 for b).
local function key_alter(index: integer, fifths: integer): integer
  local letter = LETTERS:sub(index, index)
  local place = SHARP_ORDER:find(letter, 1, true)
  if fifths > 0 and place <= fifths then
    return 1
  elseif fifths < 0 and 8 - place <= -fifths then
    return -1
  end
  return 0
end

--- The diatonic step of `pitch` (7 for each octave, 0 for C-1), read with
--- the letters of the key: the letter that the key gives that pitch
--- class, else the natural letter below it with sharps or above it with
--- flats.
local function step_of(pitch: integer, fifths: integer): integer
  local octave = math.floor(pitch / 12)
  local pc = pitch % 12
  for index = 1, 7 do
    local altered = NATURAL[index] + key_alter(index, fifths)
    if altered % 12 == pc then
      return (octave - math.floor(altered / 12)) * 7 + index - 1
    end
  end
  local best = 1
  for index = 1, 7 do
    local natural = NATURAL[index]
    if (fifths >= 0 and natural <= pc) or (fifths < 0 and natural >= pc and NATURAL[best] < pc) then
      best = index
    end
  end
  return octave * 7 + best - 1
end

--- The pitch of the diatonic step `step` (7 for each octave, 0 for C-1)
--- as the key signature of `fifths` alters its letter, or nil when that
--- pitch is outside 0 to 127.
function M.at_step(step: integer, fifths: integer): integer
  local index = step % 7 + 1
  local pitch = math.floor(step / 7) * 12 + NATURAL[index] + key_alter(index, fifths)
  if pitch < 0 or pitch > 127 then
    return nil
  end
  return pitch
end

--- The rule of `paw.music.nearest` on diatonic steps (7 for each octave, C on a
--- multiple of 7): the step of the note name `letter` at most three
--- letters from the step `from`. A score that spells its notes uses it.
---   paw.music.nearest_step("a", 15) --> 12
function M.nearest_step(letter: string, from: integer): integer
  local index = LETTERS:find(letter:lower(), 1, true)
  if not index or #letter ~= 1 then
    error("not a note name: " .. tostring(letter), 2)
  end
  local step = math.floor(from / 7) * 7 + index - 1
  if step - from > 3 then
    step = step - 7
  elseif from - step > 3 then
    step = step + 7
  end
  return step
end

--- The pitch of the note name `letter` (c to b) nearest the pitch `from`:
--- the letter as the key signature of `fifths` alters it (sharps above
--- zero, flats below: -1 is F major and D minor), in the octave where it
--- is at most three letters from the letter of `from`. The relative
--- mode of LilyPond has the same rule: in D minor after D2, `f` is F2, `a`
--- is A1 and `b` is B flat 1. At the ends of 0 to 127, the octave inside them.
---   paw.music.nearest("b", 38, -1) --> 34
function M.nearest(letter: string, from: integer, fifths?: integer): integer
  fifths = fifths or 0
  local step = M.nearest_step(letter, step_of(from, fifths))
  return M.at_step(step, fifths) or M.at_step(step - 7, fifths) or M.at_step(step + 7, fifths)
end

--- The pitch `letters` letters above `from` in the key of `fifths`: 1 a
--- second, 2 a third, 7 an octave. Nil when it is above 127.
---   paw.music.above(62, 2, -1) --> 65
function M.above(from: integer, letters: integer, fifths?: integer): integer
  return M.at_step(step_of(from, fifths or 0) + letters, fifths or 0)
end

local NOTE_VALUES = {"1", "2", "4", "8", "16", "32", "64", "128"}
local MOST_DOTS = 2

--- The length in beats of a note value in LilyPond's words, as step input
--- reads it after `=`: 4 a beat, 8 half of one, 2. a dotted half, 8t a
--- triplet eighth. Nil when `text` is not a note value.
---   paw.music.note_value("4.") --> 1.5
function M.note_value(text: string): number
  local n, dots, triplet = text:match("^(%d+)(%.*)(t?)$")
  local whole = tonumber(n)
  if
    not whole
    or whole < 1
    or whole > 128
    or math.floor(math.log(whole) / math.log(2) + 0.5) ~= math.log(whole) / math.log(2)
  then
    return nil
  end
  local beats = 4 / whole * (2 - 0.5 ^ (#dots))
  if triplet ~= "" then
    beats = beats * 2 / 3
  end
  return beats
end

--- True when more keys can make `text` a note value, or a longer one: a
--- reader of `=` takes keys while this holds.
---   paw.music.note_value_grows("1") --> true (16)
function M.note_value_grows(text: string): boolean
  local digits, dots, triplet = text:match("^(%d*)(%.*)(t?)$")
  if not digits then
    return false
  end
  if dots == "" and triplet == "" then
    for _, value in ipairs(NOTE_VALUES) do
      if value:sub(1, #digits) == digits then
        return true
      end
    end
    return false
  end
  return M.note_value(digits) ~= nil and #dots <= MOST_DOTS
end

return M
