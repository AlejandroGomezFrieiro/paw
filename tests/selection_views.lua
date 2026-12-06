local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

local function said() return paw.ui.messages[#paw.ui.messages].text end

local function part_with(name, kinds)
  local t = paw.add_part({ name = name })
  for _, kind in ipairs(kinds) do
    t:add_device(kind)
  end
  api.undo_checkpoint()
  return t
end

local function open_devices(t)
  paw.cursor.set_part(t)
  keys(":only<CR>")
  keys(":e devices<CR>")
  paw.ui.focus("devices")
  api.ui_snapshot(100, 24)
end

local function bypassed(t)
  local out = {}
  for _, id in ipairs(api.part_get(t.id).devices) do
    local d = api.device_get(id)
    out[#out + 1] = d.kind .. (d.bypass and "~" or "")
  end
  return table.concat(out, " ")
end

--- The bus of the example of the design: five devices, two compressors.
local function bus() return part_with("Bus", { "eq", "compressor", "saturation", "compressor", "limiter" }) end

test(
  "in the devices view m makes a set of nodes, gc bypasses each, gs wraps one piece, and Enter takes the set to the inspector",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      local t = bus()
      open_devices(t)
      keys("lvm")
      eq(said(), "added Compressor: 1 node", "v then m on a node makes a set of it")
      keys("llm")
      eq(said(), "added Compressor: 2 nodes", "m adds a node two places on")
      T.expect_screen("node_set", 100, 24)
      keys("gc")
      eq(
        bypassed(t),
        "eq compressor~ saturation compressor~ limiter",
        "gc bypasses the two members, not the node between"
      )
      keys("u")
      eq(bypassed(t), "eq compressor saturation compressor limiter", "one u plays them again")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local t = bus()
      open_devices(t)
      keys("lvmllmgs")
      eq(said(), "gs wraps nodes that follow each other in one branch: the selection has 2 pieces", "the refusal")
      eq(paw.chain.get({ part = t.id }), nil, "no split is made")
      keys("<Esc>hvmlmgsl")
      eq(#paw.chain.get({ part = t.id }).root.branches[1].nodes, 4, "two nodes side by side wrap in one layer")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local t = bus()
      paw.cursor.set_part(t)
      keys(":only<CR>")
      keys("<leader>dd")
      keys("<C-w>klvmllm<CR>")
      eq(said(), "the value keys of the inspector change 2 devices", "Enter says what the keys change")
      local panel = paw.ui.views:get("inspector")
      eq(panel:title_of(), "Inspector · Compressor · 2 devices", "the title names the set")
      keys("jj")
      local _, row = panel:selected()
      eq(row.param.key, "threshold", "on the first parameter")
      local ids = api.part_get(t.id).devices
      local function thresholds()
        return api.device_get(ids[2]).params.threshold .. " " .. api.device_get(ids[4]).params.threshold
      end
      keys("+")
      eq(said(), "Threshold on 2 devices", "+ says how many devices it changed")
      eq(thresholds(), "-17.39999961853 -17.39999961853", "both compressors moved")
      keys("u")
      eq(thresholds(), "-18 -18", "one u takes both back")
      keys("<C-w>k<C-w>j+")
      eq(thresholds(), "-18 -17.39999961853", "after the keys left the inspector, + changes the device shown alone")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local t = part_with("Bus", { "eq", "compressor", "saturation" })
      t:add_device("compressor")
      api.undo_checkpoint()
      paw.cursor.set_part(t)
      keys(":only<CR>")
      keys("<leader>dd")
      keys("<C-w>klllvmhhm<CR>jj")
      local first = api.part_get(t.id).devices[2]
      keys("u")
      eq(#api.part_get(t.id).devices, 3, "u took the second compressor away")
      keys("+")
      eq(said(), "Threshold on 1 device; 1 device gone", "+ changes the device left and says one is gone")
      eq(api.device_get(first).params.threshold .. "", "-17.39999961853", "the device left moved")
    end
  end
)

--- Three parts A, B and C, and the mixer alone on the screen on A.
local function mixer_of_three()
  local parts = {}
  for i, name in ipairs({ "A", "B", "C" }) do
    parts[i] = paw.add_part({ name = name })
  end
  api.undo_checkpoint()
  paw.cursor.set_part(parts[1])
  keys(":only<CR>")
  keys(":e mixer<CR>")
  paw.ui.focus("mixer")
  api.ui_snapshot(100, 24)
  return parts
end

test("in the mixer m makes a set of strips, gc and + act on each, and a folder column mutes its parts", function()
  local start_options = paw.option.snapshot()
  do
    T.start()
    local parts = mixer_of_three()
    local a, b, c = parts[1], parts[2], parts[3]
    keys("vm")
    eq(said(), "added A: 1 part", "v then m on a strip makes a set of its part")
    keys("llm")
    eq(said(), "added C: 2 parts", "m adds a strip two columns on")
    T.expect_screen("strip_set", 100, 24)
    keys("gc")
    eq({ a.mute, b.mute, c.mute }, { true, false, true }, "gc mutes the two members, not the strip between")
    keys("u")
    eq({ a.mute, b.mute, c.mute }, { false, false, false }, "one u takes it back")
    keys("gv+")
    eq({ a.volume, b.volume, c.volume }, { 1, 0, 1 }, "gv and + raise the volume of each member")
  end
  do
    paw.option.restore(start_options)
    T.start()
    local a = paw.add_part({ name = "A" })
    local b = paw.add_part({ name = "B" })
    local c = paw.add_part({ name = "C" })
    paw.ui.focus("arrange")
    paw.cursor.set_part(a)
    keys("V<Down>:group.sum Drums<CR>")
    api.undo_checkpoint()
    local folder = paw.part("Drums")
    keys(":only<CR>")
    keys(":e mixer<CR>")
    paw.ui.focus("mixer")
    paw.cursor.set_part(folder)
    keys("vm")
    paw.cursor.set_part(c)
    keys("m")
    eq(said(), "added C: 2 parts", "a set of the folder and C")
    keys("gc")
    eq({ a.mute, b.mute, c.mute }, { true, true, true }, "gc mutes the parts of the folder and C")
    keys("u")
    eq({ a.mute, b.mute, c.mute }, { false, false, false }, "one u takes it back")
    a.mute = true
    api.undo_checkpoint()
    keys("gvM")
    eq(said(), "muted 3 parts", "M on a set where some parts are muted mutes all")
    eq({ a.mute, b.mute, c.mute }, { true, true, true }, "all three are muted")
    keys("gvM")
    eq(said(), "unmuted 3 parts", "M on a set where all are muted unmutes all")
    eq({ a.mute, b.mute, c.mute }, { false, false, false }, "all three play")
    keys("gvs")
    eq(said(), "soloed 3 parts", "s on the set solos the parts of the folder and C")
    eq({ a.solo, b.solo, c.solo }, { true, true, true }, "all three are soloed")
    keys("gvs")
    eq({ a.solo, b.solo, c.solo }, { false, false, false }, "s again unsolos all")
    keys("u")
    eq({ a.solo, b.solo, c.solo }, { true, true, true }, "u takes back the unsolo")
  end
end)

--- The points of the lane `lane` as `beat:value`.
local function points(lane)
  local out = {}
  for i, p in ipairs(api.lane_points(lane)) do
    out[i] = string.format("%g:%g", p[1], p[2])
  end
  return table.concat(out, " ")
end

--- A clip of four notes and four modulation moves, open in the piano roll
--- alone on the screen with the keys.
local function roll_with_moves()
  T.start()
  paw.opt.note_grid, paw.opt.snap = 0.25, true
  local t = paw.add_part({ name = "Keys" })
  local clip = t:add_clip({ start = 0, length = 4 })
  clip:set_notes({
    { pitch = 60, start = 0, length = 1, velocity = 60 },
    { pitch = 62, start = 1, length = 1, velocity = 80 },
    { pitch = 64, start = 2, length = 1, velocity = 100 },
    { pitch = 65, start = 3, length = 1, velocity = 120 },
  })
  clip:set_controls({
    { start = 0, type = "cc", number = 1, value = 0.2 },
    { start = 1, type = "cc", number = 1, value = 0.4 },
    { start = 2, type = "cc", number = 1, value = 0.6 },
    { start = 3, type = "cc", number = 1, value = 0.8 },
  })
  api.undo_checkpoint()
  paw.cursor.set_part(t)
  keys(":only<CR>")
  paw.ui.views:get("pianoroll"):edit(clip)
  paw.ui.focus("pianoroll")
  return clip
end

test(
  "on a lane row m, < > + and x act on a set of points, and the roll's chosen moves and velocity bars are its set",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      paw.ui.focus("arrange")
      local t = paw.add_part({ name = "Lead", volume = -6 })
      local lane = t:automate("volume")
      lane:set_points({ { 0, -6 }, { 1, -3 }, { 2, 0 }, { 4, -10 } })
      api.undo_checkpoint()
      paw.opt.grid = 1
      paw.lanes.open(t)
      T.after(function() paw.lanes.open(t, false) end)
      paw.cursor.set_part(t.id, lane.id)
      paw.cursor.set_beat(1)
      keys("vmlm")
      eq(said(), "added the point at 1.3.00: 2 points", "a set of the points at beats 1 and 2")
      keys("<lt>")
      eq(points(lane.id), "0:-3 1:0 4:-10", "< moves both a beat earlier, the first in place of the point at 0")
      keys("gv2>")
      eq(points(lane.id), "2:-3 3:0 4:-10", "gv and 2> move the set on two beats")
      keys("u")
      eq(points(lane.id), "0:-3 1:0 4:-10", "u takes back the 2>")
      keys("u")
      eq(points(lane.id), "0:-6 1:-3 2:0 4:-10", "and u the <")
    end
    do
      paw.option.restore(start_options)
      T.start()
      paw.ui.focus("arrange")
      local t = paw.add_part({ name = "Lead", volume = -6 })
      local lane = t:automate("volume")
      lane:set_points({ { 0, -6 }, { 1, -3 }, { 2, 0 }, { 3, -10 } })
      api.undo_checkpoint()
      paw.opt.grid = 1
      paw.lanes.open(t)
      T.after(function() paw.lanes.open(t, false) end)
      paw.cursor.set_part(t.id, lane.id)
      paw.cursor.set_beat(0)
      keys("vm")
      eq(said(), "added the point at 1.1.00: 1 point", "v then m on a point makes a set of it")
      keys("llm")
      eq(said(), "added the point at 1.3.00: 2 points", "m adds a point two beats on")
      T.expect_screen("point_set", 100, 24)
      keys("+")
      eq(points(lane.id), "0:-5 1:-3 2:1 3:-10", "+ raises the two members, not the point between")
      keys("u")
      eq(points(lane.id), "0:-6 1:-3 2:0 3:-10", "one u takes both back")
      keys("gvx")
      eq(points(lane.id), "1:-3 3:-10", "gv and x remove the members")
      keys("u")
      eq(points(lane.id), "0:-6 1:-3 2:0 3:-10", "one u puts both back")
    end
    do
      paw.option.restore(start_options)
      local clip = roll_with_moves()
      local id = clip.id
      paw.frontend.act.select_controls(id, "cc", 1, 0.5, 0, 2.5, 1, "only")
      local sel = paw.selection.get()
      eq(sel and sel.kind, "move", "the moves chosen are a set of the kind move")
      eq(paw.keymap.mode, "x", "in visual mode")
      eq(paw.controls.chosen(id), { 2, 3 }, "paw.controls.chosen reads the set")
      keys("+")
      eq(said(), "this key acts on notes: on a set of controller moves, x and d take them away", "+ refuses")
      eq(#clip:notes(), 4, "and leaves the notes")
      keys("gvx")
      eq(said(), "2 moves taken away", "x takes the members away")
      eq(#clip:controls(), 2, "two are left")
      eq(#clip:notes(), 4, "and no note")
      keys("u")
      eq(#clip:controls(), 4, "one u brings them back")
    end
    do
      paw.option.restore(start_options)
      roll_with_moves()
      local roll = paw.ui.views:get("pianoroll")
      local lanes = roll:lanes(roll:clip())
      lanes.list, lanes.custom = { { kind = "velocity" } }, true
      roll:set(60, 0)
      keys("vm")
      eq(said(), "added C4: 1 note", "v then m on the note makes a set")
      roll:set(64, 2)
      keys("m")
      eq(said(), "added E4: 2 notes", "m adds the note of beat 2")
      T.expect_screen("velocity_set", 80, 24)
    end
  end
)

test("m in the event list adds a note to the set of the clip, which gv opens in the piano roll", function()
  local clip = roll_with_moves()
  keys("E")
  eq(paw.ui.focused, "eventlist", "E shows the list in the window")
  keys("m")
  eq(said(), "added C4: 1 note", "m adds the note of the row")
  keys("jjjjm")
  eq(said(), "added E4: 2 notes", "m on another row adds its note")
  keys("jm")
  eq(said(), "m takes notes: choose controller moves in the lane under the roll", "a move is refused")
  T.expect_screen("eventlist_set", 80, 16)
  keys("<C-^>")
  eq(paw.ui.focused, "pianoroll", "Ctrl-^ goes back to the roll")
  keys("gv")
  eq(said(), "2 notes again", "gv opens the set of the list")
  keys("+")
  local pitches = {}
  for _, n in ipairs(clip:notes()) do
    pitches[#pitches + 1] = n.pitch
  end
  eq(pitches, { 61, 62, 65, 65 }, "+ moves the two notes up a semitone")
  keys("u")
  pitches = {}
  for _, n in ipairs(clip:notes()) do
    pitches[#pitches + 1] = n.pitch
  end
  eq(pitches, { 60, 62, 64, 65 }, "one u takes it back")
end)
