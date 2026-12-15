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

local MARKS = {
  Cursor = "#ff0001",
  RollCursor = "#ff0001",
  CursorLine = "#ff0001",
  CursorLineMark = "#ff0001",
  CursorHollow = "#00ff02",
}

local function mark(on)
  for group, colour in pairs(MARKS) do
    paw.ui.hl(group, on and { bg = colour, fg = "#000000" } or paw.theme.groups[group])
  end
end

--- The cursor of each window, in the order of the layout: its view and
--- whether its cells show the filled style, the hollow style, both or
--- none.
local function cursors()
  T.after(function() mark(false) end)
  mark(true)
  local frame = paw.api.ui_frame_snapshot(W, H)
  mark(false)
  local windows = {}
  for _, r in ipairs(paw.ui.arrange()) do
    if r.win then windows[#windows + 1] = r end
  end
  local count = {}
  for i = 1, #windows do
    count[i] = { filled = 0, hollow = 0 }
  end
  for y = 1, H do
    local x = 0
    for ch, bg in frame.cells[y]:gmatch("Cell { ch: '(.-)', fg: .-, bg: (.-), attrs") do
      if ch ~= "\\0" then
        x = x + 1
        for i, r in ipairs(windows) do
          if x > r.x and x <= r.x + r.w and y > r.y and y <= r.y + r.h then
            if bg == FILLED then count[i].filled = count[i].filled + 1 end
            if bg == HOLLOW then count[i].hollow = count[i].hollow + 1 end
          end
        end
      end
    end
  end
  local out = {}
  for i, r in ipairs(windows) do
    local filled, hollow = count[i].filled > 0, count[i].hollow > 0
    local kind = filled and hollow and "both" or filled and "filled" or hollow and "hollow" or "none"
    out[i] = r.name .. " " .. kind
  end
  return out
end

test("the roll beside the arrange view: only the window with the keys has a filled cursor", function()
  song()
  T.keys("<C-w>v<CR>k")
  T.settle()
  T.eq(paw.ui.focused, "pianoroll", "the roll has the keys")
  T.eq(cursors(), { "arrange hollow", "pianoroll filled" }, "the cursor of each window")
  T.expect_screen("roll-has-keys", W, H)
  T.keys("<C-w>w")
  T.settle()
  T.eq(paw.ui.focused, "arrange", "the arrange view has the keys")
  T.eq(cursors(), { "arrange filled", "pianoroll hollow" }, "the cursor of each window")
  T.expect_screen("arrange-has-keys", W, H)
end)

test("the mixer beside the arrange view: only the window with the keys has a filled cursor", function()
  song()
  T.keys("<C-w>v<leader>mm")
  T.settle()
  T.eq(paw.ui.focused, "mixer", "the mixer has the keys")
  T.eq(cursors(), { "arrange hollow", "arrange hollow", "mixer filled" }, "the cursor of each window")
  T.expect_screen("mixer-has-keys", W, H)
  T.keys("<C-w>w")
  T.settle()
  T.eq(paw.ui.focused, "arrange", "the arrange view has the keys")
  T.eq(cursors(), { "arrange filled", "arrange hollow", "mixer hollow" }, "the cursor of each window")
  T.expect_screen("mixer-lacks-keys", W, H)
end)
