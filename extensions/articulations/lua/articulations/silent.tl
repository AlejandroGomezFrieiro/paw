-- Which notes the instrument of a part does not sound, as the instrument
-- tells it (the call `silent-notes` of the page "Attachments"). A device
-- that does not know the call tells nothing. The kernel asks the same
-- question for the notes of a render.
--
-- Written in Teal (paw/lang.tl): paw compiles it as it loads.

local type types = require("paw.types")
local api = paw.api

--- When a note gives no sound: `always`, `turn` (not in this turn of a
--- round robin), `sometimes` (in another turn of it) and `switch` (a
--- keyswitch, which is no fault).
local enum When
  "always"
  "turn"
  "sometimes"
  "switch"
end

--- What an instrument tells of a note with no sound. `why` comes after the
--- name of the key, such as `has no region`.
local record Told
  silent: When
  why: string
end

local record M
  type Told = Told
end

--- What a device told of notes, by the attribute (`attribute_of`), then by
--- the key and the velocity (`place_of`): false when the note sounds.
local type Answers = {integer: {number: Told | boolean}}

--- The answers of each device: false when it tells nothing, and nil before
--- it is asked.
local told: {integer: Answers | boolean} = {}
--- Whether a question waits: a device could not be asked while the song
--- played.
local waiting = false

--- Forget what the devices told: one of them has another instrument.
function M.forget()
  told, waiting = {}, false
end

--- Whether a question waits for the end of the song.
function M.waits(): boolean
  return waiting
end

--- Whether a question waits, which it does no more after this call.
function M.take_waiting(): boolean
  local waited = waiting
  waiting = false
  return waited
end

--- Ask `device` about `notes`: what it tells by the place of the note, or
--- nil when it tells nothing now.
local function ask(device: integer, notes: {types.AskedNote}): {integer: Told}
  local silent, later = api.device_silent_notes(device, notes)
  if later then
    waiting = true
    return nil
  end
  if not silent then
    told[device] = false
    return nil
  end
  local out: {integer: Told} = {}
  for _, note in ipairs(silent) do
    out[note.note + 1] = {silent = note.silent as When, why = note.why}
  end
  return out
end

--- The answers of the instrument of `part` so far, or nil when it tells
--- nothing.
local function answers_of(part: integer): Answers, integer
  local device = api.part_instrument(part)
  if not device then
    return nil
  end
  if told[device] == nil and ask(device, {}) then
    told[device] = {}
  end
  local known = told[device]
  if known is Answers then
    return known, device
  end
  return nil
end

--- Whether the instrument of `part` tells which notes it does not sound.
function M.tells(part: integer): boolean
  return answers_of(part) ~= nil
end

--- An attribute as one number, 0 for none.
local function attribute_of(attr: types.NoteAttr): integer
  return attr and (attr.type + 1) * 65536 + attr.data or 0
end

--- The key and the velocity of a note as one number.
local function place_of(note: types.Note): number
  return note.pitch * 1024 + note.velocity
end

--- What the instrument of `part` tells of `notes`, by their places. A note
--- that sounds, or that the instrument is not sure of, is not there.
--- `attribute` gives the attribute that the instrument gets with a note.
function M.of(
  part: integer, notes: {types.Note}, attribute?: function(note: types.Note): types.NoteAttr
): {integer: Told}
  local out: {integer: Told} = {}
  local known, device = answers_of(part)
  if not known then
    return out
  end
  local asked: {types.AskedNote} = {}
  local fresh: {integer} = {}
  local by_attribute: {integer: {number: Told | boolean}} = {}
  for place, note in ipairs(notes) do
    local attr = attribute and attribute(note)
    local code = attribute_of(attr)
    local answers = known[code]
    if not answers then
      answers = {}
      known[code] = answers
    end
    by_attribute[place] = answers
    local found = answers[place_of(note)]
    if found is Told then
      out[place] = found
    elseif found == nil then
      fresh[#fresh + 1] = place
      asked[#asked + 1] = {
        key = note.pitch,
        velocity = note.velocity / 127,
        channel = 0,
        attribute = attr and {attr.type, attr.data} or nil,
      }
    end
  end
  local answer = #asked > 0 and ask(device, asked)
  if answer then
    for i, place in ipairs(fresh) do
      by_attribute[place][place_of(notes[place])] = answer[i] or false
      out[place] = answer[i]
    end
  end
  return out
end

--- The keys of `part` that do not sound, or not each time, at velocity
--- 100, for a source of `paw.harmony.compasses`.
function M.keys(part: integer): {integer: boolean}
  local notes: {types.Note} = {}
  for key = 0, 127 do
    notes[key + 1] = {pitch = key, velocity = 100} as types.Note
  end
  local out: {integer: boolean} = {}
  for place in pairs(M.of(part, notes)) do
    out[place - 1] = true
  end
  return out
end

return M
