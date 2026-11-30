-- The master part of the song is found by the project, not by an id: a
-- project file can give it any id. Each test moves the master to another
-- id first, so a reader that names the master by the id 0 fails.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local function song()
  T.start()
  api.part_add({ name = "Bass" })
  api.part_add({ name = "Lead" })
  return T.move_master()
end

local function last_part() return api.part_list()[2] end

test("paw.master is the master part of the project, whatever its id", function()
  local MASTER = song()
  eq(paw.master.id, MASTER, "its id")
  eq(paw.master.name, "Master", "its name")
  paw.master.volume = -3
  eq(api.part_get(MASTER, "volume"), -3, "a change reaches the master")
  eq(paw.master == paw.part(MASTER), true, "the same part as the one of its id")
  eq(paw.master.master, true, "its head is a master")
end)

test("the cursor reaches the master with j from the last part, and leaves it with k", function()
  local MASTER = song()
  paw.cursor.set_part(last_part())
  T.keys("j")
  eq(paw.cursor.part_id(), MASTER, "on the master")
  eq(paw.cursor.on_master(), true, "and it says so")
  eq(paw.cursor.row(), 3, "the row after the last part")
  T.keys("k")
  eq(paw.cursor.part_id(), last_part(), "back on the last part")
  eq(paw.cursor.on_master(), false, "off the master")
end)

test("the arrange view draws the master that the cursor is on", function()
  local MASTER = song()
  paw.cursor.set_part(MASTER)
  paw.ui.focus("arrange")
  T.settle()
  eq(T.screen():find("Master", 1, true) ~= nil, true, "the master row is on the screen")
end)

test("the mixer draws the master strip that the cursor is on", function()
  local MASTER = song()
  paw.ui.show("mixer")
  T.after(function() paw.ui.hide("mixer") end)
  paw.cursor.set_part(MASTER)
  paw.ui.focus("mixer")
  T.settle()
  eq(T.screen():find("Master", 1, true) ~= nil, true, "the master strip is on the screen")
  eq(paw.cursor.on_master(), true, "the cursor stays on it")
end)

test("the routing of a part lists the master first, by its id", function()
  local MASTER = song()
  local routing = paw.frontend.routing(last_part())
  eq(routing.targets[1].id, MASTER, "the first target")
  eq(routing.output_id, MASTER, "a part with no output plays into the master")
  paw.frontend.act.set_output(last_part(), MASTER)
  eq(api.part_get(last_part(), "output"), nil, "a choice of the master clears the output")
end)

test("the master part cannot be frozen, whatever its id", function()
  local MASTER = song()
  T.fails(function() paw.freeze.freeze(MASTER) end, "the master part cannot be frozen", "the master")
end)

local function states(moved)
  T.start()
  local bass = api.part_add({ name = "Bass" })
  api.part_add({ name = "Lead" })
  api.clip_add(bass, { name = "riff", start = 0, length = 4, notes = {} })
  local id = moved and T.move_master() or 0
  paw.master.volume = -3
  paw.ui.show("mixer")
  paw.cursor.set_part(api.part_list()[1])
  paw.ui.focus("arrange")
  T.settle()
  return id
end

test("the arrange view, the mixer and the frontend state are the same for a master of any id", function()
  T.after(function() paw.ui.hide("mixer") end)
  local seen = {}
  for _, moved in ipairs({ false, true }) do
    local id = states(moved)
    local state = paw.frontend.state(-1)
    local last = state.parts[#state.parts]
    eq(last.master, true, "the last part of the state is the master, id " .. id)
    eq(last.id, id, "with its id")
    eq(last.kind, nil, "it has no kind")
    seen[#seen + 1] = { screen = T.screen(120, 40), parts = #state.parts, name = last.name }
  end
  eq(seen[2], seen[1], "the same screen and the same parts")
end)

test("the grid of the arrange view and of the mixer reaches the master past the last part", function()
  for _, view in ipairs({ "arrange", "mixer" }) do
    local MASTER = song()
    paw.ui.show("mixer")
    T.after(function() paw.ui.hide("mixer") end)
    local grid = paw.ui.views:get(view).grid
    paw.cursor.set_part(api.part_list()[1])
    grid.set(#api.part_list() + 1, 0)
    eq(paw.cursor.part_id(), MASTER, view .. ": a row past the last part is the master")
    eq(paw.cursor.on_master(), true, view .. ": the cursor says so")
  end
end)

test("the geometry of the arrange view gives the master its id", function()
  local MASTER = song()
  paw.cursor.set_part(MASTER)
  paw.ui.focus("arrange")
  T.settle()
  T.screen()
  eq(paw.ui.views:get("arrange").geometry.layout.master.id, MASTER, "the master row")
end)

test("a send menu does not offer the master, whatever its id", function()
  song()
  local items = require("paw.window_menus").send(last_part())
  eq(items[1].label, "Master", "the master is first")
  eq(items[1].enabled, false, "and it is not enabled")
  eq(items[2].enabled, true, "a part is")
end)

test("an export plan names the master that hears each file alone", function()
  song()
  for _, id in ipairs(api.part_list()) do
    api.clip_add(id, { name = "riff", start = 0, length = 4, notes = {} })
  end
  paw.master:add_device("limiter")
  eq(
    paw.export.plan("each=part").notes,
    { "the master has Limiter: it hears each file alone, so the files differ a little from the mix" },
    "the note of the master"
  )
end)

test("step input on the master asks for no part", function()
  local MASTER = song()
  paw.cursor.set_part(MASTER)
  local step = require("paw.step")
  local asked = "not asked"
  local was = step.ask_input
  step.ask_input = function(part)
    asked = part
    return true
  end
  T.after(function() step.ask_input = was end)
  paw.commands.exec("step.input")
  eq(asked, nil, "the part is nil")
end)

test("the diagnostic of a mix finding with no part is on the master, whatever its id", function()
  local MASTER = song()
  paw.ext.load("extensions/mixdiag")
  local lens = require("mixdiag.lens")
  local d = lens.diagnostic({ severity = "warn", rule = "true_peak", message = "hot", lower = 1 })
  eq(d.data.location.uri, paw.address.part(MASTER), "its place")
  eq(d.data.fixes[1].title, "Lower the master by 1.0 dB", "its fix")
end)
