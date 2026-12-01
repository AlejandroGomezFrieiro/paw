-- The project builder of the harness: T.start(spec) gives a fresh session in
-- the state of a short table.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

test("T.start with a table makes the parts, the clips, the options and the cursor", function()
  local made = T.start({
    opts = { grid = 2 },
    tempo = 97,
    parts = {
      { name = "Bass", clips = { { name = "riff", start = 4, length = 8 } } },
      { name = "Keys" },
    },
    cursor = { part = 2, beat = 3 },
    checkpoint = true,
  })
  eq(#made, 2, "two parts made")
  eq(made[1].name, "Bass", "in the order of the table")
  local clips = made[1]:clips()
  eq(#clips, 1, "the clip of the first part")
  eq(clips[1].name, "riff", "its name")
  eq(clips[1].start, 4, "its start")
  eq(clips[1].length, 8, "its length")
  eq(#made[2]:clips(), 0, "the second part has no clip")
  eq(paw.opt.grid, 2, "the option")
  eq(paw.project.tempo, 97, "the tempo")
  eq(paw.cursor.part_id(), made[2].id, "the cursor is on the part of the table")
  eq(paw.cursor.beat, 3, "at its beat")
  eq(paw.ui.focused, "arrange", "the arrange view has the focus")
end)

local after_runs = nil

test("setup runs before the parts, and reset runs now and again after the test", function()
  local order = {}
  local runs = 0
  after_runs = function() return runs end
  local made = T.start({
    setup = function() order[#order + 1] = "setup:" .. #paw.parts() end,
    reset = function() runs = runs + 1 end,
    parts = { { name = "Lead" } },
  })
  eq(order, { "setup:0" }, "no part is there when setup runs")
  eq(#made, 1, "the part is made after it")
  eq(runs, 1, "reset ran at the start")
end)

local engine_input = nil

test("hide takes the views away, and an engine table gives the engine its arguments", function()
  paw.ui.show("mixer")
  T.start({
    hide = { "mixer", "devices" },
    engine = { test_input = { frequency = 440, level = -12, channels = 2 } },
  })
  eq(paw.ui.visible("mixer"), false, "the mixer is hidden")
  eq(paw.ui.visible("devices"), false, "and the devices view")
  eq(api.engine_get().input_channels, 2, "the engine runs with the test input")
  engine_input = true
end)

T.last("the reset and the engine of the table are put back when the test ended", function()
  if not after_runs or not engine_input then return "the tests of the builder did not run in this pass" end
  eq(after_runs(), 2, "reset ran again after the test")
  eq(api.engine_get().input_channels, 0, "the engine has no test input again")
end)
