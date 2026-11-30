local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- The last message paw gave.
local function said()
  local m = paw.ui.messages[#paw.ui.messages]
  return m and m.text or ""
end

--- Each clip lane of a part as `name:flags`, as its row shows them.
local function lanes(part)
  local out = {}
  for _, lane in ipairs(paw.lanes.clip_lanes(part.id)) do
    out[#out + 1] = lane.name .. ":" .. paw.lanes.flags(lane)
  end
  return table.concat(out, " ")
end

--- A part with a MIDI lane, which holds a clip, and an audio lane with
--- input 1, its lanes shown as rows, and the cursor on its row.
local function bass()
  T.start()
  paw.ui.focus("arrange")
  local part = T.tone("Bass", 4)
  part.input = "1"
  api.part_set(part.id, "armed", false)
  paw.cursor.set_part(part)
  keys("<leader>aa")
  api.undo_checkpoint()
  T.after(function() paw.lanes.open(part, false) end)
  return part
end

test("j goes down onto each clip lane row of a part that has two lanes", function()
  local part = bass()
  eq(lanes(part), "Notes: Audio:I1", "two lanes, the audio lane with its input")
  keys("j")
  eq(paw.cursor.source() ~= nil, true, "j stands on the first lane row")
  keys("j")
  local audio = paw.lanes.clip_lanes(part.id)[2]
  eq(paw.cursor.source(), audio.id, "and then on the second")
  keys("k")
  keys("k")
  eq(paw.cursor.source(), nil, "k goes back onto the part row")
end)

test("a clip lane row shows the name of the lane and its flags under the part", function()
  local part = bass()
  keys("jM")
  api.lane_set(paw.lanes.clip_lanes(part.id)[2].id, { arm = { armed = true } })
  T.settle()
  T.expect_screen("clip_lane_rows", 80, 20, { rows = { 1, 10 }, styles = false })
end)

test("M on a lane row mutes the lane, and u unmutes it", function()
  local part = bass()
  keys("jM")
  eq(lanes(part), "Notes:M Audio:I1", "M mutes the lane of the row, not the part")
  eq(said(), "muted Bass/Notes", "and says so")
  eq(part.mute, false, "the part stays unmuted")
  keys("u")
  eq(lanes(part), "Notes: Audio:I1", "one u unmutes it")
end)

test("r on a lane row arms that lane, and r again disarms it", function()
  local part = bass()
  keys("jjr")
  eq(lanes(part), "Notes: Audio:R I1", "r arms the audio lane")
  eq(said(), "armed Bass/Audio (input 1)", "and names it with its input")
  keys("r")
  eq(lanes(part), "Notes: Audio:I1", "r again disarms it")
  eq(said(), "disarmed Bass/Audio", "and says so")
  keys("r")
  keys("u")
  eq(lanes(part), "Notes: Audio:I1", "u undoes an arm")
end)

test("r on a part row arms each lane that records", function()
  local part = bass()
  keys("r")
  eq(lanes(part), "Notes:R Audio:R I1", "both lanes")
  eq(said(), "armed Bass/Notes (MIDI from every port), Bass/Audio (input 1)", "the message names each")
  keys("r")
  eq(lanes(part), "Notes: Audio:I1", "r again disarms them")
end)

test("r on an empty part adds a MIDI lane in the same undo step and names it", function()
  T.start()
  paw.ui.focus("arrange")
  local keys_part = paw.add_part({ name = "Keys" })
  paw.cursor.set_part(keys_part)
  api.undo_checkpoint()
  keys("r")
  eq(lanes(keys_part), "Notes:R", "a new armed MIDI lane")
  eq(said(), "armed Keys/Notes (MIDI from every port, a new lane)", "the message names the new lane")
  keys("u")
  eq(lanes(keys_part), "", "one u takes the lane away")
end)

test("I on a lane row chooses the input of that lane from a list", function()
  local part = bass()
  api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
  T.after(function() api.engine_restart({}) end)
  keys("jjI")
  keys("Input 1/2<CR>")
  eq(lanes(part), "Notes: Audio:I1/2", "the audio lane takes the pair")
  eq(said(), "Bass/Audio ← 1/2", "and says so")
  keys("u")
  eq(lanes(part), "Notes: Audio:I1", "one u gives the lane its input back")
end)

test(":part.input on a lane row sets the input of that lane, and refuses one of the other kind", function()
  local part = bass()
  keys("jj:part.input 1/2<CR>")
  eq(lanes(part), "Notes: Audio:I1/2", "the audio lane takes the pair")
  T.expect_error("bad input `Keystation`")
  keys(":part.input Keystation<CR>")
  eq(lanes(part), "Notes: Audio:I1/2", "a refused input changes nothing")
end)

test("s on a lane row solos the strip and mutes the other lanes, and s again reverses it", function()
  local part = bass()
  keys("js")
  eq(part.solo, true, "the strip that the lane feeds is soloed")
  eq(lanes(part), "Notes: Audio:M I1", "the other lane is muted")
  eq(said(), "soloed Bass/Notes: muted Audio", "the message names the lanes it muted")
  keys("s")
  eq(part.solo, false, "s again takes the solo off")
  eq(lanes(part), "Notes: Audio:I1", "and unmutes the other lanes")
  eq(said(), "unsoloed Bass/Notes: unmuted Audio", "and says so")
  keys("s")
  keys("u")
  eq(tostring(part.solo) .. " " .. lanes(part), "false Notes: Audio:I1", "one u undoes a solo of a lane")
end)

test("a muted lane plays nothing", function()
  local part = bass()
  local notes = paw.lanes.clip_lanes(part.id)[1]
  eq(T.render({ tail = 0 }).peak > 0.05, true, "the clip of the lane sounds")
  api.lane_set(notes.id, { mute = true })
  eq(T.render({ tail = 0 }).peak, 0, "a muted lane is silent")
  api.lane_set(notes.id, { mute = false })
  eq(T.render({ tail = 0 }).peak > 0.05, true, "and sounds again when unmuted")
end)

--- Record from beat 0 for a moment with the test input of two channels,
--- and give the event of the take.
local function record_a_moment()
  api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
  T.after(function() api.engine_restart({}) end)
  paw.opt.count_in = 0
  paw.cursor.set_beat(0)
  local recorded
  local listener = paw.once("transport.recorded", function(e) recorded = e end)
  T.after(function() paw.off(listener) end)
  keys("R")
  T.until_(function() return paw.transport.take ~= nil and paw.transport.playing end, "the take")
  T.until_beat(1)
  keys("<leader><Space>")
  T.until_(function() return recorded ~= nil end, "the event of the take")
  return recorded
end

--- A part named Duo with two armed audio lanes, on input 1 and input 2:
--- the project with the second lane put in its place.
local function duo()
  T.start()
  paw.ui.focus("arrange")
  local part = paw.add_part({ name = "Duo" })
  part.input = "1"
  part.armed = true
  api.undo_checkpoint()
  local project = api.undo_project()
  local lanes = project.parts[1].clip_lanes
  local second = api.json_decode(api.json_encode(lanes[1]))
  second.id, second.name, second.active = 90001, "Room", 90002
  second.takes = { { id = 90002, name = "1" } }
  second.arm.input = "2"
  lanes[2] = second
  api.project_replace(project)
  paw.flush()
  api.undo_checkpoint()
  part = paw.part("Duo")
  paw.cursor.set_part(part)
  return part
end

--- The lane of each clip of a part, by the take that the clip is on, as
--- `lane@start`.
local function clips_by_lane(part)
  local lane_of = {}
  for _, lane in ipairs(paw.lanes.clip_lanes(part.id)) do
    for _, take in ipairs(lane.takes) do
      lane_of[take.id] = lane.name
    end
  end
  local out = {}
  for _, clip in ipairs(api.clip_list(part.id)) do
    out[#out + 1] = (lane_of[clip.take] or "?") .. "@" .. clip.start
  end
  table.sort(out)
  return table.concat(out, " ")
end

test("R records a take into each armed lane of a part, at the same beat", function()
  local part = duo()
  eq(lanes(part), "Audio:R I1 Room:R I2", "two armed audio lanes")
  record_a_moment()
  eq(clips_by_lane(part), "Audio@0 Room@0", "one take on each lane, both at beat 0")
  keys("u")
  eq(clips_by_lane(part), "", "one u removes both takes")
end)

test("an armed audio lane with no input records nothing and says so", function()
  local part = duo()
  local room = paw.lanes.clip_lanes(part.id)[2]
  api.lane_set(room.id, { arm = { input = "none" } })
  local messages = #paw.ui.messages
  record_a_moment()
  eq(clips_by_lane(part), "Audio@0", "only the lane with an input records")
  local warned = false
  for i = messages + 1, #paw.ui.messages do
    warned = warned or paw.ui.messages[i].text == "Duo/Room has no input: I picks one"
  end
  eq(warned, true, "the message names the lane without an input")
end)
