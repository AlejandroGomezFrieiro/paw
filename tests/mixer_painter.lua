-- Tests of the painter of the mixer in the kernel (`paw.api.mixer_paint`):
-- it draws the body of each window as paw/views/mixer_strip.tl draws it,
-- cell for cell, and declines the columns that it does not draw.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq

--- The mixer of the window with the keys, as Lua keeps it.
local function mixer() return paw.ui.instance("mixer") end

--- The places of the pieces of each strip that the mixer drew last.
local function places()
  local out = {}
  for i, s in ipairs(mixer().geometry.strips) do
    out[i] = { s.x, s.w, s.id, s.y, s.output, s.devices, s.sends, s.compact, s.fader, s.rows, s.vol, s.pan, s.chips }
  end
  return out
end

--- The frame of `w` by `h` that Lua draws, the same frame with the body
--- that the kernel drew, and why the kernel declined the body, if it did.
local function frames(w, h)
  local view = paw.ui.views:get("mixer")
  view.kernel_paints = false
  local lua = paw.api.ui_frame_snapshot(w, h)
  lua.places = places()
  view.kernel_paints = true
  local kernel = paw.api.ui_frame_snapshot(w, h)
  kernel.places = places()
  return lua, kernel, mixer().kernel_declined
end

--- A song with a part of each kind that a strip shows: devices, sends, a
--- bus that the sends feed, a group with members, a part muted and one
--- soloed, a volume over 0 dB and a pan, and the mixer alone on the
--- screen with the cursor on the bus.
local function song()
  T.start()
  local p = {}
  p.kick = paw.add_part({ name = "Kick" })
  p.snare = paw.add_part({ name = "Snare" })
  p.bass = paw.add_part({ name = "Bass" })
  p.pad = paw.add_part({ name = "Pad" })
  p.reverb = paw.add_part({ name = "Reverb" })
  for _, kind in ipairs({ "synth", "compressor", "delay", "eq", "reverb" }) do
    p.bass:add_device(kind)
  end
  p.pad:add_device("synth")
  paw.api.device_set(paw.api.part_get(p.pad.id).devices[1], { bypass = true })
  p.kick.mute, p.snare.solo = true, true
  p.bass.volume, p.bass.pan = 2.5, -0.4
  p.pad.color = "#1b7a6e"
  paw.api.node_set(paw.graph.head(p.reverb.id), { role = "bus" })
  paw.api.part_set(p.bass.id, "sends", { { target = p.reverb.id, level = -9 }, { target = p.reverb.id, level = -3 } })
  paw.api.part_set(p.pad.id, "sends", { { target = p.reverb.id, level = -12 } })
  p.drums = paw.groups.make({ p.kick.id, p.snare.id }, "Drums")
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  paw.cmd("view.only")
  paw.cursor.set_part(p.bass.id)
  T.until_meters_at_rest()
  return p
end

--- What a row does before its frame. Each stays for the rows after it.
local befores = {
  pan = function() mixer().row = "pan" end,
  insert = function() mixer().row = "insert5" end,
  send = function() mixer().row = "send2" end,
  solo = function() mixer().row = "solo" end,
  master = function() paw.cursor.set_part(require("paw.songmaster").id()) end,
  group = function(p) paw.cursor.set_part(p.drums.id) end,
  folded = function(p) paw.groups.fold(p.drums.id, true) end,
  chosen = function(p)
    paw.cursor.set_part(p.bass.id)
    T.keys("<Esc>vl")
  end,
  held = function(p)
    T.keys("<Esc>")
    local meter = paw.api.part_meter
    paw.api.part_meter = function() return 1, 0.5 end
    paw.draw.part_peak(p.pad.id)
    paw.api.part_meter = meter
  end,
  terminal = function()
    paw.opt.termpalette = true
    T.after(function() paw.opt.termpalette = false end)
  end,
  vca = function(p) paw.vca.make({ p.kick.id }, "Ride") end,
}

test("the painter of the kernel draws the strips of the mixer as the view draws them, cell for cell", function()
  local p = song()
  T.after(function() paw.opt.ascii = false end)
  -- Each row names what the painter declines, if anything.
  local cases = {
    { 120, 40 },
    { 120, 40, "pan" },
    { 120, 40, "insert" },
    { 120, 16, "insert" },
    { 120, 16, "send" },
    { 120, 40, "solo" },
    { 79, 40 },
    { 60, 30 },
    { 120, 11 },
    { 120, 40, "master" },
    { 120, 26, "group" },
    { 120, 40, "folded" },
    { 120, 40, "chosen" },
    { 120, 40, "held" },
    { 120, 40, ascii = true },
    { 120, 40, "terminal" },
    { 120, 40, "vca", declined = "a VCA" },
  }
  for _, case in ipairs(cases) do
    local what = case[1] .. " by " .. case[2] .. " " .. (case[3] or "") .. (case.ascii and "ascii" or "")
    paw.opt.ascii = case.ascii == true
    if case[3] then befores[case[3]](p) end
    paw.flush()
    local lua, kernel, declined = frames(case[1], case[2])
    eq(declined, case.declined, "what the painter declines at " .. what)
    eq(kernel.text, lua.text, "the text at " .. what)
    eq(kernel.cells, lua.cells, "the cells at " .. what)
    eq(kernel.places, lua.places, "the places of the strips at " .. what)
  end
end)
