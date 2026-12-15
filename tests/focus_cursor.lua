-- One focus rule for the cursor of each window: only the window with the
-- keys draws a filled cursor, a window without them draws a hollow one.
-- Real keys move the focus between the arrange view, the piano roll and
-- the mixer. Loaded by tests/suite.lua with its helpers.
local T = ...
local test = T.test
local W, H = 100, 24

local FILLED, HOLLOW = "Rgb(255, 0, 1)", "Rgb(0, 255, 2)"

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

local MARKS = { Cursor = "#ff0001", RollCursor = "#ff0001", CursorHollow = "#00ff02" }

local function mark(on)
  for group, colour in pairs(MARKS) do
    paw.ui.hl(group, on and { bg = colour, fg = "#000000" } or paw.theme.groups[group])
  end
end

--- The cells of the screen in the filled and in the hollow cursor style,
--- for the left half of the screen (the first window) and the right half.
local function counted()
  T.after(function() mark(false) end)
  mark(true)
  local frame = paw.api.ui_frame_snapshot(W, H)
  mark(false)
  local count = { left = { filled = 0, hollow = 0 }, right = { filled = 0, hollow = 0 } }
  for y = 1, H do
    local x = 0
    for ch, bg in frame.cells[y]:gmatch("Cell { ch: '(.-)', fg: .-, bg: (.-), attrs") do
      if ch ~= "\\0" then
        x = x + 1
        local side = count[x <= W / 2 and "left" or "right"]
        if bg == FILLED then side.filled = side.filled + 1 end
        if bg == HOLLOW then side.hollow = side.hollow + 1 end
      end
    end
  end
  return count
end

local function shows(count, left, right)
  local function kind(side)
    local filled, hollow = side.filled > 0, side.hollow > 0
    return filled and hollow and "both" or filled and "filled" or hollow and "hollow" or "none"
  end
  T.eq({ kind(count.left), kind(count.right) }, { left, right }, "the cursor of the left and of the right window")
end

test("the roll beside the arrange view: only the window with the keys has a filled cursor", function()
  song()
  T.keys("<C-w>v<CR>k")
  T.settle()
  T.eq(paw.ui.focused, "pianoroll", "the roll has the keys")
  shows(counted(), "hollow", "filled")
  T.expect_screen("roll-has-keys", W, H)
  T.keys("<C-w>w")
  T.settle()
  T.eq(paw.ui.focused, "arrange", "the arrange view has the keys")
  shows(counted(), "filled", "hollow")
  T.expect_screen("arrange-has-keys", W, H)
end)

test("the mixer beside the arrange view: its screens with and without the keys", function()
  song()
  T.keys("<C-w>v<leader>mm")
  T.settle()
  T.eq(paw.ui.focused, "mixer", "the mixer has the keys")
  T.expect_screen("mixer-has-keys", W, H)
  T.keys("<C-w>w")
  T.settle()
  T.eq(paw.ui.focused, "arrange", "the arrange view has the keys")
  T.expect_screen("mixer-lacks-keys", W, H)
end)
