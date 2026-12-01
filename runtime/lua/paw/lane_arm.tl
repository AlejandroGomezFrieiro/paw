--- The keys of a clip lane row and the arm of a part row: mute, arm,
--- monitor, input and solo of the lanes of a part. A lane whose kind
--- records (audio and MIDI) has an arm and an input; each lane has a mute.
---
---   paw.lane_arm.mute(part, lane)     -- `M` on a lane row
---   paw.lane_arm.arm(part, lane)      -- `r` on a lane row
---   paw.lane_arm.arm_part(part)       -- `r` on a part row: each lane that records
---   paw.lane_arm.monitor(part, lane)  -- `<A-i>` on a lane row
---   paw.lane_arm.solo(part, lane)     -- `s` on a lane row
---   paw.lane_arm.set_input(part, lane, "1/2") -- `I` on a lane row picks one of `choices`
---
---   paw.lane_arm.strip(part, lane, "on") -- `:lane.strip` on a lane row
---
--- Each is one undo step and says what it did. The kernel keeps the
--- fields (`paw.api.lane_set`); this module gives the keys their words.
local api = require("paw.api")
local type types = require("paw.types")
local type partial = require("paw.partial")

--- One input that a lane can take: its words, the input, and whether the
--- lane has it.
local record Choice
  label: string
  input: string | types.MidiInput
  checked: boolean
end

local record MidiPort
  name: string
end
local record Midi
  inputs: function(): {MidiPort}
end
local record Paw is partial.Paw
  midi: Midi
end
local paw = (_G as {string: Paw}).paw

local record M
  type Choice = Choice
  enum StripChange
    "on"
    "off"
    "toggle"
  end
end

--- `part_get(id, key)`: one field of a part, without its clips.
local text_of = api.part_get as function(integer, string): string
local lanes_field = api.part_get as function(integer, string): {types.PartLane}
local flag_of = api.part_get as function(integer, string): boolean
local heard_of = api.part_get as function(integer, string): types.HeardLanes
local meta_of = api.part_get as function(integer, string): types.Meta
local strips_of = api.part_get as function(integer, string): {types.LaneStripView}

local function name_of(part: integer): string
  return text_of(part, "name")
end

local function lanes_of(part: integer): {types.ClipLane}
  local out: {types.ClipLane} = {}
  for _, lane in ipairs(lanes_field(part, "lanes") or {}) do
    if lane.takes then
      out[#out + 1] = lane as types.ClipLane
    end
  end
  return out
end

local function lane_of(part: integer, id: integer): types.ClipLane
  for _, lane in ipairs(lanes_of(part)) do
    if lane.id == id then
      return lane
    end
  end
  error("no lane " .. id .. " in " .. name_of(part), 0)
end

--- Whether a lane records: an audio lane or a MIDI lane.
function M.records(lane: types.ClipLane): boolean
  return lane.kind == "audio" or lane.kind == "midi"
end

--- The name of a lane for a message: `Part/Lane`.
function M.label(part: integer, lane: types.ClipLane): string
  return name_of(part) .. "/" .. lane.name
end

--- The input of a lane in words, for the message of an arm.
local function input_words(lane: types.ClipLane): string
  local input = lane.arm and lane.arm.input
  if input is string then
    return "input " .. input
  elseif input is types.MidiInput then
    return "input " .. (input.port or "every port") .. (input.channel and (" channel " .. input.channel) or "")
  elseif lane.kind == "midi" then
    return "MIDI from every port"
  end
  return "no input: I picks one"
end

local function refuse_unless_records(part: integer, lane: types.ClipLane): boolean
  if M.records(lane) then
    return false
  end
  paw.notify(M.label(part, lane) .. " holds " .. lane.kind .. " clips, which do not record", "warn")
  return true
end

--- Mute lane `id` of `part`, or unmute it.
function M.mute(part: integer, id: integer)
  local lane = lane_of(part, id)
  local on = not lane.mute
  api.lane_set(id, {mute = on} as types.ClipLaneChanges)
  paw.notify((on and "muted " or "unmuted ") .. M.label(part, lane))
end

--- The node of the strip of lane `id` of `part`, or nil when the lane
--- plays into the head of the part.
function M.strip_of(part: integer, id: integer): integer
  for _, entry in ipairs(strips_of(part, "lane_strips") or {}) do
    if entry.lane == id then
      return entry.strip
    end
  end
  return nil
end

--- How `M.strip` changes the strip of a lane: give it, take it away, or
--- the other of the two.
--- Give lane `id` of `part` a strip of its own (`"on"`), or play it into
--- the head of the part again (`"off"`), as one undo step. A lane strip
--- plays the clips and the input of its lane, and plays into the head.
function M.strip(part: integer, id: integer, change: M.StripChange)
  local lane = lane_of(part, id)
  local had = M.strip_of(part, id) ~= nil
  local on = change == "on" or (change == "toggle" and not had)
  if on == had then
    return paw.notify(M.label(part, lane) .. (had and " has a strip of its own" or " plays into " .. name_of(part)))
  end
  local ok, err = pcall(api.lane_set, id, {strip = on} as types.ClipLaneChanges) as (boolean, string)
  if not ok then
    return paw.notify(tostring(err):match("^[^\n]*"), "warn")
  end
  if on then
    return paw.notify(M.label(part, lane) .. ": a strip of its own, which plays into " .. name_of(part))
  end
  paw.notify(M.label(part, lane) .. " plays into " .. name_of(part) .. " again")
end

--- What a message adds about lane `lane` of `part` when the strip of the
--- part does not play its input: a strip plays one audio lane and one
--- MIDI lane (`part_get(id, "heard")`). An audio lane still records, and
--- a MIDI lane records nothing. Empty when the strip plays the lane.
function M.unheard(part: integer, lane: types.ClipLane): string
  local heard = heard_of(part, "heard") or {} as types.HeardLanes
  local by = lane.kind == "audio" and heard.audio or heard.midi
  if not by or by == lane.id or M.strip_of(part, lane.id) then
    return ""
  end
  local other = M.label(part, lane_of(part, by))
  if lane.kind == "audio" then
    return ": it records, and "
      .. name_of(part)
      .. " plays the input of "
      .. other
      .. ", one lane at a time: :lane.strip gives it a strip of its own"
  end
  return ": it records nothing, " .. name_of(part) .. " records MIDI into " .. other .. ", one lane at a time"
end

--- Arm lane `id` of `part`, or disarm it.
function M.arm(part: integer, id: integer)
  local lane = lane_of(part, id)
  if refuse_unless_records(part, lane) then
    return
  end
  local on = not (lane.arm and lane.arm.armed)
  api.lane_set(id, {arm = {armed = on}} as types.ClipLaneChanges)
  if on then
    paw.notify("armed " .. M.label(part, lane) .. " (" .. input_words(lane) .. ")" .. M.unheard(part, lane))
  else
    paw.notify("disarmed " .. M.label(part, lane))
  end
end

--- Hear the input of lane `id` of `part` without an arm, or stop.
function M.monitor(part: integer, id: integer)
  local lane = lane_of(part, id)
  if refuse_unless_records(part, lane) then
    return
  end
  local on = not (lane.arm and lane.arm.monitor)
  api.lane_set(id, {arm = {monitor = on}} as types.ClipLaneChanges)
  paw.notify(M.label(part, lane) .. (on and ": monitoring its input" or ": not monitoring"))
end

--- Arm each lane of `part` that records, or disarm them. A part with no
--- such lane gets a MIDI lane in the same undo step, and the message
--- names it.
function M.arm_part(part: integer)
  local before: {integer: boolean} = {}
  for _, lane in ipairs(lanes_of(part)) do
    before[lane.id] = true
  end
  local on = not (flag_of(part, "armed"))
  api.part_set(part, {armed = on})
  if not on then
    return paw.notify("disarmed " .. name_of(part))
  end
  local names: {string} = {}
  for _, lane in ipairs(lanes_of(part)) do
    if M.records(lane) then
      local new = not before[lane.id] and ", a new lane" or ""
      names[#names + 1] = M.label(part, lane) .. " (" .. input_words(lane) .. new .. ")"
    end
  end
  paw.notify("armed " .. table.concat(names, ", "))
end

--- Whether lane `id` of `part` is soloed: the strip of the part is soloed,
--- the lane plays and each other lane is muted.
local function soloed(part: integer, id: integer, lanes: {types.ClipLane}): boolean
  if not (flag_of(part, "solo")) then
    return false
  end
  for _, lane in ipairs(lanes) do
    if (lane.id == id) == (lane.mute == true) then
      return false
    end
  end
  return true
end

--- The key of a part's meta that is true while a lane of the part is
--- soloed and the part was soloed before that solo. The project keeps it,
--- so undo, save and open keep it with the solo of the lane.
local kept_solo_key = "lane_solo_kept"

local function solo_was_kept(part: integer): boolean
  local meta = meta_of(part, "meta") or {}
  return meta[kept_solo_key] == true
end

local function keep_solo(part: integer, keep: boolean)
  if solo_was_kept(part) == keep then
    return
  end
  local meta: types.Meta = {}
  for key, value in pairs(meta_of(part, "meta") or {}) do
    meta[key] = value
  end
  meta[kept_solo_key] = keep or nil
  api.part_set(part, {meta = meta})
end

--- Solo lane `id` of `part`: solo the strip that it feeds and mute the
--- other lanes into it, in one undo step. On a soloed lane, the reverse:
--- it unmutes the other lanes, and takes the solo off the part when the
--- part was not soloed before. The message names the lanes that it muted
--- or unmuted.
function M.solo(part: integer, id: integer)
  local lanes = lanes_of(part)
  local lane = lane_of(part, id)
  local back = soloed(part, id, lanes)
  local changed: {string} = {}
  local keep = back and solo_was_kept(part)
  keep_solo(part, not back and flag_of(part, "solo") == true)
  api.part_set(part, {solo = keep or not back})
  for _, other in ipairs(lanes) do
    local mute = not back and other.id ~= id
    if (other.mute == true) ~= mute then
      api.lane_set(other.id, {mute = mute} as types.ClipLaneChanges)
      if other.id ~= id then
        changed[#changed + 1] = other.name
      end
    end
  end
  local what = back and "unsoloed " or "soloed "
  local others = #changed > 0 and ((back and ": unmuted " or ": muted ") .. table.concat(changed, ", ")) or ""
  local kept = keep and (", and " .. name_of(part) .. " stays soloed") or ""
  paw.notify(what .. M.label(part, lane) .. others .. kept)
end

--- The inputs that lane `lane` can take, with the one it has checked.
function M.choices(lane: types.ClipLane): {Choice}
  local now = lane.arm and lane.arm.input
  local out: {Choice} = {}
  if lane.kind == "audio" then
    out[1] = {label = "No audio input", input = "none", checked = now == nil}
    local n = api.engine_get().input_channels
    for ch = 1, n do
      out[#out + 1] = {label = "Input " .. ch, input = tostring(ch), checked = now == tostring(ch)}
    end
    for ch = 1, n - 1 do
      local spec = ch .. "/" .. (ch + 1)
      out[#out + 1] = {label = "Input " .. spec, input = spec, checked = now == spec}
    end
    return out
  end
  local port = now is types.MidiInput and now.port or nil
  out[1] = {label = "All MIDI ports", input = "all", checked = port == nil}
  for _, p in ipairs(paw.midi.inputs()) do
    out[#out + 1] = {label = p.name, input = {port = p.name}, checked = p.name == port}
  end
  return out
end

--- Set the input of lane `id` of `part`: channels such as "1/2" or
--- "none" for an audio lane, a port or "all" for a MIDI lane.
function M.set_input(part: integer, id: integer, input: string | types.MidiInput)
  local lane = lane_of(part, id)
  api.lane_set(id, {arm = {input = input}} as types.ClipLaneChanges)
  local now = lane_of(part, id)
  local words = input_words(now):gsub("^input ", "")
  paw.notify(M.label(part, lane) .. " ← " .. words)
end

return M
