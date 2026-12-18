local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local TPQ = paw.timegrid.TPQ

local function message() return paw.ui.message and paw.ui.message.text or "" end

--- A part with one MIDI clip of two bars, the arrange view at one column
--- a beat: the grid of "auto" has cells of two beats.
local function start()
  local parts = T.start({
    opts = { zoom = 1, grid = "auto", grid_density = 2 },
    parts = { { name = "Bass", clips = { { start = 0, length = 8, name = "loop" } } } },
    cursor = { part = 1, beat = 0 },
  })
  return parts[1]
end

test("places typed after : move the cursor: a bar, beat and hundredths, bars, a note value, a time", function()
  start()
  for _, row in ipairs({
    { ":1.2.50", 1.5 * TPQ },
    { ":+1/16", 1.75 * TPQ },
    { ":+2", 9.75 * TPQ },
    { ":-2", 1.75 * TPQ },
    { ":-1/8t", 1.75 * TPQ - TPQ / 3 },
    { ":+12ms", 1.75 * TPQ - TPQ / 3 + 1475 },
  }) do
    keys(row[1] .. "<CR>")
    eq(paw.cursor.tick, row[2], row[1])
  end
  keys(":+1/0<CR>")
  eq(
    message():find("a place is bar.beat.hundredths", 1, true) ~= nil,
    true,
    "a place that is no place says what one is"
  )
end)

test("S, ma and P act at the point of a coarse cursor, and say the exact time", function()
  local part = start()
  eq(paw.timegrid.label(nil, paw.cursor.tick), "auto 1/2", "the grid is coarse at this zoom")
  keys(":1.2.50<CR>")
  keys("S")
  eq(message(), "split loop at 1.2.50 · 0:00.750", "S says where it split")
  local clips = part:clips()
  table.sort(clips, function(a, b) return a.start < b.start end)
  eq(#clips .. " " .. clips[2].start, "2 1.5", "the right half starts at the point, not at the line of the grid")
  keys("u")
  eq(#part:clips(), 1, "one u takes the split back")
  keys("ma")
  eq(message(), "set mark a at 1.2.50 · 0:00.750, m Enter names it", "ma says where the mark is")
  eq(paw.marks.get("a").beat, 1.5, "at the point")
  keys("yl:2.1.25<CR>P")
  eq(message():find("at 2.1.25 · 0:02.125", 1, true) ~= nil, true, "P says where it pasted: " .. message())
end)

test("with the grid and the zoom that paw starts with, l, S and Enter, l, zw act on the auto grid", function()
  local part = T.start({
    parts = { { name = "Bass", clips = { { start = 0, length = 8, name = "loop" } } } },
    cursor = { part = 1, beat = 0 },
  })[1]
  for _, name in ipairs({ "grid", "note_grid", "zoom", "grid_density", "note_grid_density" }) do
    paw.opt[name] = nil
  end
  eq({ paw.opt.grid, paw.opt.note_grid }, { "auto", "auto" }, "the grids that paw starts with")
  keys("l")
  eq(paw.cursor.tick, TPQ, "l: a cell of auto at the zoom that paw starts with is a beat")
  keys("S")
  eq(message(), "split loop at 1.2.00 · 0:00.500", "S at the point")
  eq(#part:clips(), 2, "two clips")
  keys("u")
  keys("<CR>")
  eq(paw.ui.focused, "pianoroll", "Enter opens the roll in the window")
  local roll = paw.editor.focused()
  eq(roll.tick, TPQ, "at the time of the arrange cursor")
  keys("l")
  eq(roll.tick, TPQ + TPQ / 4, "l: a cell of auto in the roll is a sixteenth")
  keys("zw")
  eq(paw.cursor.tick, TPQ + TPQ / 4, "zw: the arrange cursor takes the time of the roll")
end)
