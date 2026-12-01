-- The project builder of the harness: T.start(spec) gives a fresh session in
-- the state of a short table.
local T = ...
local test, eq = T.test, T.eq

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

test("T.start without a table starts again from an empty project", function()
  T.start({ parts = { { name = "Lead" } } })
  T.start()
  eq(#paw.parts(), 0, "no part is left")
end)

test("a reset of the table runs once at the start", function()
  local runs = 0
  T.start({ reset = function() runs = runs + 1 end })
  eq(runs, 1, "it ran at the start")
end)
