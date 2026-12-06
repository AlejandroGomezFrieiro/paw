local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")

local function arrange(spec) return T.fixture(spec) end

test("v with a count, from either side, ends after the cursor's cell, and :'<,'> names those cells", function()
  local start_options = paw.option.snapshot()
  do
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
  end
  do
    paw.option.restore(start_options)
    T.start()
    paw.opt.grid = 1
    T.check_keys(
      "part T\n clip a 0+16\n clip b 16+16\n cursor @15",
      "v15hd",
      "part T\n clip b 16+16\n cursor @0",
      "the start cell and the cursor's cell are both in"
    )
  end
  do
    paw.option.restore(start_options)
    T.start()
    paw.opt.grid = 1
    arrange("part T\n clip a 0+16\n cursor @0")
    keys("v15l")
    local sel = paw.selection.extent()
    eq({ sel.c0, sel.c1 }, { 0, 16 }, "v15l is the beats 0 to 16")
    keys("o")
    sel = paw.selection.extent()
    eq({ sel.c0, sel.c1 }, { 0, 16 }, "o swaps the ends and keeps the region")
    keys("<Esc>v")
    sel = paw.selection.extent()
    eq({ sel.c0, sel.c1 }, { 0, 1 }, "a selection that did not grow is the cursor's cell")
    keys("<Esc>")
  end
  do
    paw.option.restore(start_options)
    T.start()
    paw.opt.grid = 1
    arrange("part T\n clip a 0+16\n cursor @0")
    keys("v3l<Esc>")
    local seen
    paw.command.define("test.visual_cells", function() seen = paw.selection.extent() end, { desc = "test" })
    T.after(function() paw.command.remove("test.visual_cells") end)
    paw.keymap.feed(":'<,'>test.visual_cells<CR>")
    eq({ seen.c0, seen.c1 }, { 0, 4 }, "the range of v3l is four beats")
    keys("gv")
    local sel = paw.selection.extent()
    eq({ sel.c0, sel.c1 }, { 0, 4 }, "gv opens the same selection")
    keys("<Esc>")
  end
end)

local function roll_fixture(notes, cursor)
  return "part T\n clip a 0+4\n " .. table.concat(notes, "\n ") .. "\n cursor " .. cursor
end

test(
  "an operator with a motion stops before its cell, a block takes the cursor's cell, V whole parts, and the roll's v the note under it",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      paw.opt.grid = 1
      T.check_keys(
        "part T\n clip a 0+16\n clip b 16+16\n cursor @0",
        "d16l",
        "part T\n clip b 16+16\n cursor @0",
        "d16l is sixteen beats, as before"
      )
    end
    do
      paw.option.restore(start_options)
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
    end
    do
      paw.option.restore(start_options)
      T.start()
      paw.opt.grid, paw.opt.note_grid, paw.opt.ripple = 1, 0.25, false
      local notes = { "60 0+0.1", "60 0.8+0.1", "61 0.8+0.1", "62 0.8+0.1", "60 1+0.25" }
      T.check_keys(
        roll_fixture(notes, "60@0"),
        "<C-v>k3ld",
        roll_fixture({ "62 0.8+0.1", "60 1+0.25" }, "61@0"),
        "<C-v>k3ld takes two pitches and the four cells of the first beat"
      )
    end
    do
      paw.option.restore(start_options)
      T.start()
      paw.opt.grid = 1
      T.check_keys(
        "part A\n clip a 0+4\n cursor @0\npart B\n clip b 0+4\npart C\n clip c 0+4",
        "Vjd",
        "part C\n clip c 0+4\n cursor @0",
        "V and j take two whole parts"
      )
    end
  end
)

test("e and E stand on last cells of a clip, a note and a bar, and ve, de, ye and v3E take what they end", function()
  local start_options = paw.option.snapshot()
  do
    T.start()
    paw.opt.grid = 1
    local two = "part T\n clip a 0+4\n clip b 4+4\n cursor @0"
    T.check_keys(two, "e", "part T\n clip a 0+4\n clip b 4+4\n cursor @3", "e stands on the last cell of the clip")
    T.check_keys(
      two,
      "ee",
      "part T\n clip a 0+4\n clip b 4+4\n cursor @7",
      "and the next e on the last cell of the next clip"
    )
    T.check_keys(two, "ved", "part T\n clip b 4+4\n cursor @0", "ved deletes only the first clip")
    T.check_keys(two, "de", "part T\n clip b 4+4\n cursor @0", "de deletes only the first clip")
    T.check_keys(two, "deu", two, "u undoes it in one step")
  end
  do
    paw.option.restore(start_options)
    T.start()
    paw.opt.grid = 1
    T.check_keys(
      "part T\n clip a 0+4\n clip b 4+4\n cursor @7",
      "de",
      "part T\n clip a 0+4\n clip b 4+3\n cursor @7",
      "de on the last cell of the last clip takes that cell"
    )
    T.check_keys(
      "part T\n clip a 0+3.5\n clip b 3.75+4\n cursor @0",
      "de",
      "part T\n clip b 3.75+4\n cursor @0",
      "de takes a clip to its exact end, between two lines"
    )
    T.check_keys(
      "part T\n clip a 0+3.5\n clip b 3.75+4\n cursor @0",
      "ved",
      "part T\n clip b 4+3.75\n cursor @0",
      "ve takes the cell of its last line: b starts inside it, so it is cut"
    )
  end
  do
    paw.option.restore(start_options)
    T.start()
    paw.opt.grid = 1
    local four = "part T\n clip a 0+4\n clip b 4+4\n clip c 8+4\n clip d 12+4\n cursor @0"
    T.check_keys(
      four,
      "E",
      "part T\n clip a 0+4\n clip b 4+4\n clip c 8+4\n clip d 12+4\n cursor @3",
      "E: the last beat of the bar"
    )
    T.check_keys(
      four,
      "2E",
      "part T\n clip a 0+4\n clip b 4+4\n clip c 8+4\n clip d 12+4\n cursor @7",
      "2E: the last beat of the next bar"
    )
    T.check_keys(four, "v3Ed", "part T\n clip d 12+4\n cursor @0", "v3E and d take exactly three bars")
    T.check_keys(four, "d2E", "part T\n clip c 8+4\n clip d 12+4\n cursor @0", "d2E takes two bars")
    T.check_keys(four, "dE", "part T\n clip b 4+4\n clip c 8+4\n clip d 12+4\n cursor @0", "dE takes the bar")
  end
  do
    paw.option.restore(start_options)
    T.start()
    paw.opt.grid, paw.opt.note_grid, paw.opt.ripple = 1, 0.25, false
    T.check_keys(
      roll_fixture({ "60 0+0.9", "64 0+1", "62 0.95+0.05" }, "60@0"),
      "de",
      roll_fixture({}, "60@0"),
      "the region ends at 1, so the note at 0.95 goes too"
    )
  end
  do
    paw.option.restore(start_options)
    T.start()
    paw.opt.grid, paw.opt.note_grid, paw.opt.ripple = 1, 0.25, false
    local notes = { "60 0+0.9", "60 0.95+0.05" }
    T.check_keys(
      roll_fixture(notes, "60@0"),
      "e",
      roll_fixture(notes, "60@0.75"),
      "e stands on the last cell of the note"
    )
    T.check_keys(
      roll_fixture({ "60 0+1", "60 1+0.25" }, "60@0"),
      "ved",
      roll_fixture({ "60 1+0.25" }, "60@0"),
      "ved takes the note and not the next one"
    )
    T.check_keys(
      roll_fixture(notes, "60@0"),
      "de",
      roll_fixture({ "60 0.95+0.05" }, "60@0"),
      "de takes the note, to its exact end"
    )
  end
end)
