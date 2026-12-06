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
  T.expect_screen("clip_lane_rows", 80, 20, { rows = { 1, 6 }, cols = { 1, 21 } })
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

--- The largest id in a table of the project, at any depth.
local function max_id(t)
  local most = 0
  for k, v in pairs(t) do
    if k == "id" and type(v) == "number" then
      most = math.max(most, v)
    elseif type(v) == "table" then
      most = math.max(most, max_id(v))
    end
  end
  return most
end

--- Give part `name` one more clip lane: a copy of its first lane of
--- `kind`, named `lane_name`, with new ids and the arm `arm`. The project
--- with the new lane is put in place, and the part is given.
local function add_lane(name, kind, lane_name, arm)
  api.undo_checkpoint()
  local project = api.undo_project()
  for _, p in ipairs(project.parts) do
    if p.name == name then
      for _, lane in ipairs(p.lanes) do
        if lane.kind == kind then
          local copy = api.json_decode(api.json_encode(lane))
          local id = max_id(project) + 1
          copy.id, copy.name, copy.active = id, lane_name, id + 1
          copy.takes = { { id = id + 1, name = "1" } }
          copy.arm = arm
          p.lanes[#p.lanes + 1] = copy
          break
        end
      end
    end
  end
  api.project_replace(project)
  paw.flush()
  api.undo_checkpoint()
  return paw.part(name)
end

--- A part named Duo with two armed audio lanes, Audio on input 1 and
--- Room on input 2, and the cursor on its row.
local function duo()
  T.start()
  paw.ui.focus("arrange")
  local part = paw.add_part({ name = "Duo" })
  part.input = "1"
  part.armed = true
  part = add_lane("Duo", "audio", "Room", { armed = true, input = "2" })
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

test("r on a second audio lane says that the part plays the input of the first", function()
  local part = duo()
  local room = paw.lanes.clip_lanes(part.id)[2]
  api.lane_set(room.id, { arm = { armed = false } })
  api.undo_checkpoint()
  keys("<leader>aa")
  T.after(function() paw.lanes.open(part, false) end)
  keys("jjr")
  eq(lanes(part), "Audio:R I1 Room:R I2", "both lanes are armed")
  eq(
    said(),
    "armed Duo/Room (input 2): it records, and Duo plays the input of Duo/Audio, one lane at a time: :lane.strip gives it a strip of its own",
    "the message names the lane that the part plays"
  )
end)

test("a second armed MIDI lane says that it records nothing, at r and at R", function()
  T.start()
  paw.ui.focus("arrange")
  local part = add_lane(T.tone("Keys", 4).name, "midi", "Keys 2")
  paw.cursor.set_part(part)
  keys("<leader>aa")
  T.after(function() paw.lanes.open(part, false) end)
  keys("jr")
  eq(said(), "armed Keys/Notes (MIDI from every port)", "the first MIDI lane")
  keys("jr")
  eq(
    said(),
    "armed Keys/Keys 2 (MIDI from every port): it records nothing, Keys records MIDI into Keys/Notes, one lane at a time",
    "the second MIDI lane"
  )
  local messages = #paw.ui.messages
  record_a_moment()
  local warned = false
  for i = messages + 1, #paw.ui.messages do
    warned = warned
      or paw.ui.messages[i].text
        == "Keys/Keys 2 records nothing: Keys records MIDI into Keys/Notes, one lane at a time"
  end
  eq(warned, true, "R says which armed lane records nothing")
end)

test("a recording over a clip becomes its take only on the lane of the clip", function()
  local part = duo()
  local audio = paw.lanes.clip_lanes(part.id)[1]
  api.clip_add(part.id, { file = "tests/fixtures/shape.wav", start = 0, lane = audio.id })
  api.undo_checkpoint()
  record_a_moment()
  eq(clips_by_lane(part), "Audio@0 Audio@0.5 Room@0", "the Room recording stays a clip of its own")
  local takes = 0
  for _, clip in ipairs(api.clip_list(part.id)) do
    if clip.takes then takes = #clip.takes.list end
  end
  eq(takes, 2, "the clip on Audio gets the recording on Audio as its take")
end)

test("I on a part row with two audio lanes names the lane that takes the input", function()
  local part = duo()
  api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
  T.after(function() api.engine_restart({}) end)
  keys("I")
  keys("· 2<CR>")
  eq(said():match("^Duo/Audio ← ") ~= nil, true, "the message names the lane: " .. said())
  eq(lanes(part), "Audio:R I2 Room:R I2", "the first audio lane takes it")
end)

test("s on a lane of a part soloed by s keeps the solo of the part after s, u and s again", function()
  local part = bass()
  keys("s")
  eq(part.solo, true, "s on the part row solos the part")
  keys("js")
  keys("s")
  keys("u")
  eq(lanes(part), "Notes: Audio:M I1", "u gives back the solo of the lane")
  keys("s")
  eq(part.solo, true, "the part stays soloed")
  eq(said(), "unsoloed Bass/Notes: unmuted Audio, and Bass stays soloed", "the message says so")
end)

test("s on a lane of a soloed part keeps the solo of the part after :w, s and a reopen", function()
  local part = bass()
  keys("s")
  keys("js")
  local song = T.scratch .. "/lane-solo-song"
  keys(":w " .. song .. "<CR>")
  keys("s")
  api.project_load(song)
  paw.flush()
  part = paw.part(api.part_list()[1])
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.lanes.open(part, true)
  T.after(function() paw.lanes.open(part, false) end)
  eq(lanes(part), "Notes: Audio:M I1", "the reopened lane is soloed")
  keys("js")
  eq(part.solo, true, "the part stays soloed")
  eq(said(), "unsoloed Bass/Notes: unmuted Audio, and Bass stays soloed", "the message says so")
end)

test("a project put in place with an audio input on a MIDI lane rests that arm and says so", function()
  T.start()
  local messages = #paw.ui.messages
  local part = add_lane(T.tone("Keys", 4).name, "midi", "Keys 2", { armed = true, input = "1" })
  eq(lanes(part), "Notes: Keys 2:", "the arm of the second MIDI lane is at rest")
  eq(part:get().heard.audio, nil, "the strip hears no audio")
  local warned = false
  for i = messages + 1, #paw.ui.messages do
    warned = warned or paw.ui.messages[i].text:find("Keys/Keys 2: lane Keys 2 records MIDI", 1, true) ~= nil
  end
  eq(warned, true, "a message names the lane whose arm is left out")
end)

--- The names of the clip lanes of `part` that have a strip of their own.
local function lane_strips(part)
  local out = {}
  for _, lane in ipairs(paw.lanes.clip_lanes(part.id)) do
    if paw.lane_arm.strip_of(part.id, lane.id) then out[#out + 1] = lane.name end
  end
  return table.concat(out, " ")
end

test("<leader>tS on a lane row gives the lane a strip of its own, and one u plays it into the part again", function()
  local part = duo()
  keys("<leader>aa")
  T.after(function() paw.lanes.open(part, false) end)
  api.undo_checkpoint()
  keys("jj<leader>tS")
  eq(lane_strips(part), "Room", "Room has a strip of its own")
  eq(said(), "Duo/Room: a strip of its own, which plays into Duo", "and says so")
  local room = paw.lanes.clip_lanes(part.id)[2]
  local strip = paw.lane_arm.strip_of(part.id, room.id)
  local fed = false
  for _, wire in ipairs(api.graph_project().wires) do
    fed = fed or (wire.from.lane == room.id and wire.to.node == strip)
  end
  eq(fed, true, "the graph of the project has the wire from Room into its strip")
  eq(paw.lane_arm.unheard(part.id, room), "", "the strip of Room plays its input")
  keys("u")
  eq(lane_strips(part), "", "one u takes the strip away")
  keys("<leader>tS")
  keys("<leader>tS")
  eq(said(), "Duo/Room plays into Duo again", "<leader>tS again takes it away")
end)

test("two armed audio lanes on two inputs both play once the second has a strip of its own", function()
  local part = duo()
  api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
  T.after(function() api.engine_restart({}) end)
  local room = paw.lanes.clip_lanes(part.id)[2]
  api.lane_set(room.id, { strip = true })
  local strip = paw.lane_arm.strip_of(part.id, room.id)
  T.next_block(4)
  local left = api.part_meter(strip)
  eq(left > 0.1, true, "the strip of Room plays input 2: " .. left)
  eq(T.level(part) > 0.1, true, "the part plays input 1 and the strip of Room")
end)

test(":lane.strip refuses a MIDI lane and a part row, and says why", function()
  local part = bass()
  keys(":lane.strip<CR>")
  eq(said(), "the cursor is not on a clip lane: `Space aa` shows the lanes", "a part row")
  keys("j:lane.strip<CR>")
  eq(
    said(),
    "Bass/Notes holds midi clips: only an audio lane takes a strip of its own, which has no instrument",
    "a MIDI lane"
  )
  eq(lane_strips(part), "", "nothing changed")
end)

--- Duo with a strip of its own for Room, shown in the mixer, and the
--- cursor on the column of Duo. Gives the part and the node of the strip.
local function mixed()
  local part = duo()
  local room = paw.lanes.clip_lanes(part.id)[2]
  api.lane_set(room.id, { strip = true })
  keys("<leader>mm")
  T.after(function() keys("<leader>mm") end)
  api.undo_checkpoint()
  return part, paw.lane_arm.strip_of(part.id, room.id)
end

--- The column that the cursor is on in the mixer: a part or a lane strip.
local function column()
  local _, id = require("paw.mixer_rows").current()
  return id
end

test("the mixer shows the strip of a lane as a column after its part, and l puts the cursor on it", function()
  mixed()
  keys("l")
  T.settle()
  T.expect_screen("mixer_lane_strip", 60, 30, { rows = { 9, 28 }, cols = { 1, 40 }, styles = false })
end)

test("l and h go onto the strip of a lane and back, and + - [ ] M s change it, each by one undo step", function()
  local part, strip = mixed()
  keys("l")
  eq(column(), strip, "l: the strip of Room")
  local function node() return api.node_get(strip) end
  keys("+")
  eq({ node().gain, part:get().volume }, { 1, 0 }, "+ raises the fader of the strip, not of the part")
  eq(said(), "Duo/Room: volume +1.0 dB", "and says so")
  keys("u")
  eq(node().gain, 0, "u lowers it again")
  keys("3<C-x>")
  eq(node().gain, -3, "Ctrl-x with a count")
  keys("u")
  keys("]")
  eq({ node().pan, said() }, { 0.1, "Duo/Room: pan +0.10" }, "] pans it right")
  keys("u")
  eq(node().pan, 0, "u centres it")
  keys("M")
  eq({ node().mute, part:get().mute, said() }, { true, false, "Duo/Room: muted" }, "M mutes the strip alone")
  keys("u")
  eq(node().mute, false, "u unmutes it")
  keys("s")
  eq({ node().solo, said() }, { true, "Duo/Room: soloed" }, "s solos it")
  keys("u")
  eq(node().solo, false, "u takes the solo back")
  keys("h")
  eq(column(), part.id, "h: the part again")
  keys("+")
  eq({ node().gain, part:get().volume }, { 0, 1 }, "+ on the part is the part's")
end)

test("a move of the cursor to another part forgets the strip of a lane, also when it comes back", function()
  local part, strip = mixed()
  local other = paw.add_part({ name = "Other" })
  T.input("l")
  eq(column(), strip, "l: the strip of Room")
  paw.cursor.set_part(other)
  paw.flush()
  paw.cursor.set_part(part)
  paw.flush()
  eq(column(), part.id, "the column of Duo, not the strip of Room")
end)

test("K on the strip of a lane says whose lane it is and where it plays", function()
  mixed()
  keys("l")
  keys("K")
  local text = T.hover_text()
  paw.ui.close()
  eq(text:find("Room, a strip of the lane Room of Duo, plays into Duo", 1, true) ~= nil, true, "K: " .. text)
  eq(text:find("Part  Duo", 1, true), nil, "the strip, not the part")
end)

test("the pointer drags the fader of a lane strip as one undo step, and its switches switch", function()
  local _, strip = mixed()
  api.ui_snapshot(60, 30)
  local rect
  for _, r in ipairs(paw.ui.rects) do
    if r.name == "mixer" then rect = r end
  end
  local s = paw.ui.views:get("mixer").geometry.strips[2]
  eq(s.id, strip, "the second column is the strip of Room")
  local function mouse(kind, x, y)
    paw.ui.mouse({ kind = kind, x = rect.x + x, y = rect.y + 1 + y, button = "left", mods = "" })
  end
  local fx, fy = s.x + math.floor(s.w / 2) + 1, s.fader + s.rows - 2
  mouse("down", fx, fy)
  mouse("drag", fx, fy - 1)
  mouse("drag", fx, fy - 3)
  mouse("up", fx, fy - 3)
  paw.mouse.forget()
  local gain = api.node_get(strip).gain
  eq(gain > 0, true, "dragged up, louder: " .. gain)
  eq(column(), strip, "the press put the cursor on the strip")
  eq(said(), "Duo/Room: volume " .. paw.draw.db_text(gain) .. " dB", "the end of the drag says where it is")
  keys("u")
  eq(api.node_get(strip).gain, 0, "one u takes the whole drag back")
  mouse("down", s.x + 1, s.chips)
  mouse("up", s.x + 1, s.chips)
  paw.mouse.forget()
  eq({ api.node_get(strip).mute, said() }, { true, "Duo/Room: muted" }, "a click on M mutes the strip")
end)
