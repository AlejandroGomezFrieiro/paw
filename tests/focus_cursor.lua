-- One focus rule for the cursor of each window: only the window with the
-- keys draws a filled cursor, a window without them draws a hollow one.
-- Real keys move the focus between the arrange view, the piano roll and
-- the mixer. Loaded by tests/suite.lua with its helpers.
local T = ...
local test = T.test

local function song()
  T.start()
  local keys = paw.add_part({ name = "Keys" })
  keys:add_device("synth")
  keys:add_clip({
    name = "verse",
    start = 0,
    length = 8,
    notes = {
      { pitch = 60, start = 0, length = 2, velocity = 90 },
      { pitch = 64, start = 2, length = 2, velocity = 90 },
    },
  })
  paw.ui.focus("arrange")
  paw.cursor.set_part(keys)
  paw.cursor.set_beat(0)
  paw.flush()
end

test("the roll beside the arrange view: one filled cursor, in the window with the keys", function()
  song()
  T.keys("<C-w>v<CR>k")
  T.settle()
  T.expect_screen("roll-has-keys", 100, 24)
  T.keys("<C-w>w")
  T.settle()
  T.expect_screen("arrange-has-keys", 100, 24)
end)

test("the mixer beside the arrange view: one filled cursor, in the window with the keys", function()
  song()
  T.keys("<C-w>v<leader>mm")
  T.settle()
  T.expect_screen("mixer-has-keys", 100, 24)
  T.keys("<C-w>w")
  T.settle()
  T.expect_screen("mixer-lacks-keys", 100, 24)
end)
