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
local function bus()
  return part_with("Bus", { "eq", "compressor", "saturation", "compressor", "limiter" })
end

test("in the devices view m makes a set of nodes apart, and gc bypasses each in one undo step", function()
  T.start()
  local t = bus()
  open_devices(t)
  keys("lvm")
  eq(said(), "added Compressor: 1 node", "v then m on a node makes a set of it")
  keys("llm")
  eq(said(), "added Compressor: 2 nodes", "m adds a node two places on")
  T.expect_screen("node_set", 100, 24)
  keys("gc")
  eq(bypassed(t), "eq compressor~ saturation compressor~ limiter", "gc bypasses the two members, not the node between")
  keys("u")
  eq(bypassed(t), "eq compressor saturation compressor limiter", "one u plays them again")
end)

test("gs refuses a set of nodes in many pieces, and wraps a set of one piece", function()
  T.start()
  local t = bus()
  open_devices(t)
  keys("lvmllmgs")
  eq(said(), "gs wraps nodes that follow each other in one branch: the selection has 2 pieces", "the refusal")
  eq(paw.chain.get({ part = t.id }), nil, "no split is made")
  keys("<Esc>hvmlmgsl")
  eq(#paw.chain.get({ part = t.id }).root.branches[1].nodes, 4, "two nodes side by side wrap in one layer")
end)

test("Enter on a set of nodes takes it to the inspector, whose value keys change the parameter on each", function()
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
end)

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

test("in the mixer m makes a set of strips apart, and gc and + act on each in one undo step", function()
  T.start()
  local a, b, c = table.unpack(mixer_of_three())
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
end)

--- The points of the lane `lane` as `beat:value`.
local function points(lane)
  local out = {}
  for i, p in ipairs(api.lane_points(lane)) do
    out[i] = string.format("%g:%g", p[1], p[2])
  end
  return table.concat(out, " ")
end

test("on a lane row m makes a set of points apart, and + and x act on each in one undo step", function()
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
end)
