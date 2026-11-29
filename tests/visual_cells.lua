local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")

local function arrange(spec) return T.fixture(spec) end

test("v15l and d delete a clip of four bars at a grid of one beat, and no more", function()
  T.start()
  paw.opt.grid = 1
  T.check_keys(
    "part T\n clip a 0+16\n clip b 16+16\n cursor @0",
    "v15ld",
    "part T\n clip b 16+16\n cursor @0",
    "v15l ends in the cell of beat 15, which is the last of the four bars"
  )
  T.check_keys(
    "part T\n clip a 0+16\n clip b 16+16\n cursor @0",
    "v16ld",
    "part T\n clip b 17+15\n cursor @0",
    "v16l takes in the cell of beat 16 too"
  )
end)

test("v15h covers the same cells as v15l, from the other side", function()
  T.start()
  paw.opt.grid = 1
  T.check_keys(
    "part T\n clip a 0+16\n clip b 16+16\n cursor @15",
    "v15hd",
    "part T\n clip b 16+16\n cursor @0",
    "the start cell and the cursor's cell are both in"
  )
end)

test("the selection of the arrange view ends after the cursor's cell", function()
  T.start()
  paw.opt.grid = 1
  arrange("part T\n clip a 0+16\n cursor @0")
  keys("v15l")
  local sel = paw.keymap.selection()
  eq({ sel.c0, sel.c1 }, { 0, 16 }, "v15l is the beats 0 to 16")
  keys("o")
  sel = paw.keymap.selection()
  eq({ sel.c0, sel.c1 }, { 0, 16 }, "o swaps the ends and keeps the region")
  keys("<Esc>v")
  sel = paw.keymap.selection()
  eq({ sel.c0, sel.c1 }, { 0, 1 }, "a selection that did not grow is the cursor's cell")
  keys("<Esc>")
end)

test(":'<,'> names the cells of the last selection, the cursor's cell included", function()
  T.start()
  paw.opt.grid = 1
  arrange("part T\n clip a 0+16\n cursor @0")
  keys("v3l<Esc>")
  local seen
  paw.command.define("test.visual_cells", function() seen = paw.keymap.selection() end, { desc = "test" })
  T.after(function() paw.command.remove("test.visual_cells") end)
  paw.keymap.feed(":'<,'>test.visual_cells<CR>")
  eq({ seen.c0, seen.c1 }, { 0, 4 }, "the range of v3l is four beats")
  keys("gv")
  local sel = paw.keymap.selection()
  eq({ sel.c0, sel.c1 }, { 0, 4 }, "gv opens the same selection")
  keys("<Esc>")
end)

test("an operator with a motion does not take the cell it lands on", function()
  T.start()
  paw.opt.grid = 1
  T.check_keys(
    "part T\n clip a 0+16\n clip b 16+16\n cursor @0",
    "d16l",
    "part T\n clip b 16+16\n cursor @0",
    "d16l is sixteen beats, as before"
  )
end)

local function roll_fixture(notes, cursor)
  return "part T\n clip a 0+4\n " .. table.concat(notes, "\n ") .. "\n cursor " .. cursor
end

test("in the piano roll, v with a count takes the notes in the cell under the cursor", function()
  T.start()
  paw.opt.grid, paw.opt.note_grid, paw.opt.ripple = 1, 0.25, false
  local notes = { "60 0+0.1", "60 0.5+0.1", "60 0.8+0.1", "60 1+0.25" }
  T.check_keys(
    roll_fixture(notes, "60@0"),
    "v3ld",
    roll_fixture({ "60 1+0.25" }, "60@0"),
    "v3ld takes the note that starts inside the last cell and not the note after it"
  )
  T.check_keys(
    roll_fixture(notes, "60@0.75"),
    "v3hd",
    roll_fixture({ "60 1+0.25" }, "60@0"),
    "v3hd covers the same cells from the other side"
  )
end)

test("a block selection takes in the cursor's cell too", function()
  T.start()
  paw.opt.grid, paw.opt.note_grid, paw.opt.ripple = 1, 0.25, false
  local notes = { "60 0+0.1", "60 0.8+0.1", "61 0.8+0.1", "62 0.8+0.1", "60 1+0.25" }
  T.check_keys(
    roll_fixture(notes, "60@0"),
    "<C-v>k3ld",
    roll_fixture({ "62 0.8+0.1", "60 1+0.25" }, "61@0"),
    "<C-v>k3ld takes two pitches and the four cells of the first beat"
  )
end)

test("V takes whole parts as before", function()
  T.start()
  paw.opt.grid = 1
  T.check_keys(
    "part A\n clip a 0+4\n cursor @0\npart B\n clip b 0+4\npart C\n clip c 0+4",
    "Vjd",
    "part C\n clip c 0+4\n cursor @0",
    "V and j take two whole parts"
  )
end)
