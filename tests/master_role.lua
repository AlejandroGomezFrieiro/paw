-- The master part of the song is found by the project, not by an id: a
-- project file can give it any id. Each test moves the master to another
-- id first, so a reader that names the master by the id 0 fails.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local MASTER = 7

local function song()
  T.start()
  api.part_add({ name = "Bass" })
  api.part_add({ name = "Lead" })
  T.move_master(MASTER)
end

local function last_part() return api.part_list()[2] end

test("paw.master is the master part of the project, whatever its id", function()
  song()
  eq(paw.master.id, MASTER, "its id")
  eq(paw.master.name, "Master", "its name")
  paw.master.volume = -3
  eq(api.part_get(MASTER, "volume"), -3, "a change reaches the master")
  eq(paw.master == paw.part(MASTER), true, "the same part as the one of its id")
  eq(paw.master.master, true, "its head is a master")
end)

test("the cursor reaches the master with j from the last part, and leaves it with k", function()
  song()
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
  song()
  paw.cursor.set_part(MASTER)
  paw.ui.focus("arrange")
  T.settle()
  eq(T.screen():find("Master", 1, true) ~= nil, true, "the master row is on the screen")
end)

test("the mixer draws the master strip that the cursor is on", function()
  song()
  paw.ui.show("mixer")
  T.after(function() paw.ui.hide("mixer") end)
  paw.cursor.set_part(MASTER)
  paw.ui.focus("mixer")
  T.settle()
  eq(T.screen():find("Master", 1, true) ~= nil, true, "the master strip is on the screen")
  eq(paw.cursor.on_master(), true, "the cursor stays on it")
end)

test("the routing of a part lists the master first, by its id", function()
  song()
  local routing = paw.frontend.routing(last_part())
  eq(routing.targets[1].id, MASTER, "the first target")
  eq(routing.output_id, MASTER, "a part with no output plays into the master")
  paw.frontend.act.set_output(last_part(), MASTER)
  eq(api.part_get(last_part(), "output"), nil, "a choice of the master clears the output")
end)

test("the master part cannot be frozen, whatever its id", function()
  song()
  T.fails(function() paw.freeze.freeze(MASTER) end, "the master part cannot be frozen", "the master")
end)
