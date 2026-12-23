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

--- A note as the instrument gets it: `velocity` from 0 to 1, `channel`
--- from 0, and the attribute of a MIDI 2.0 note as its type and its data.
local record Asked
  key: integer
  velocity: number
  channel: integer
  attribute: {integer}
end

local record Answer
  note: integer
  silent: When
  why: string
end

local record M
  type Told = Told
end

--- The answers of each device, by the note asked about: false when the
--- note sounds.
local told: {integer: {string: Told | boolean}} = {}
--- The device of each part that answers for its sound, or false.
local devices: {integer: integer | boolean} = {}
--- Whether each device answers the call.
local answers: {integer: boolean} = {}

--- Forget what the devices told: one of them has another instrument.
function M.forget()
  told, devices, answers = {}, {}, {}
end

--- Forget only which device answers for each part.
function M.forget_parts()
  devices = {}
end

--- The device whose word on a note is the truth for the sound of the
--- part: the first one that plays, when it is the only instrument.
local function device_of(part: integer): integer
  local known = devices[part]
  if known is integer then
    return known
  end
  if known == false then
    return nil
  end
  local found: integer
  local plays = 0
  for _, id in ipairs(api.part_get(part).devices or {}) do
    local device = api.device_get(id)
    if not device.bypass and not device.offline then
      plays = plays + 1
      local info = api.device_find({kind = device.kind})
      if info and info.category == "instrument" then
        if plays > 1 or device.status ~= "running" then
          found = nil
          break
        end
        found = id
      end
    end
  end
  devices[part] = found or false
  return found
end

--- Whether the instrument of `part` answers `silent-notes`.
function M.tells(part: integer): boolean
  local device = device_of(part)
  if not device then
    return false
  end
  if answers[device] == nil then
    answers[device] = (pcall(api.device_call, device, "silent-notes", "[]"))
  end
  return answers[device]
end

local function text_of(a: Asked): string
  local attribute = a.attribute and (a.attribute[1] .. ":" .. a.attribute[2]) or ""
  return string.format("%d %.4f %s", a.key, a.velocity, attribute)
end

--- What the instrument of `part` tells of `notes`, by their places. A note
--- that sounds, or that the instrument is not sure of, is not there.
--- `attribute` gives the attribute that the instrument gets with a note.
function M.of(
  part: integer, notes: {types.Note}, attribute?: function(note: types.Note): types.NoteAttr
): {integer: Told}
  local out: {integer: Told} = {}
  if not M.tells(part) then
    return out
  end
  local device = device_of(part)
  local known = told[device] or {}
  told[device] = known
  local asked: {Asked} = {}
  local texts: {string} = {}
  local waits: {string: boolean} = {}
  local by_place: {integer: string} = {}
  for place, note in ipairs(notes) do
    local attr = attribute and attribute(note)
    local a: Asked = {
      key = note.pitch,
      velocity = note.velocity / 127,
      channel = 0,
      attribute = attr and {attr.type, attr.data} or nil,
    }
    local text = text_of(a)
    by_place[place] = text
    if known[text] == nil and not waits[text] then
      waits[text] = true
      asked[#asked + 1], texts[#texts + 1] = a, text
    end
  end
  if #asked > 0 then
    local ok, answer = pcall(api.device_call, device, "silent-notes", paw.json.encode(asked) as string)
      as (boolean, string)
    if ok then
      for _, text in ipairs(texts) do
        known[text] = false
      end
      for _, a in ipairs(paw.json.decode(answer) as {Answer}) do
        known[texts[a.note + 1]] = {silent = a.silent, why = a.why}
      end
    end
  end
  for place, text in pairs(by_place) do
    local found = known[text]
    if found is Told then
      out[place] = found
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
