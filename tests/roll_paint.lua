local T = ...
local test, eq = T.test, T.eq

local RW = require("paw.roll_window")

--- A roll on the clip `riff` (four beats from beat 4) with `notes`, the
--- note grid `grid` and the lanes `lanes` under it (none when nil, the
--- lanes that a roll opens with when "default"), in a song with the parts
--- `others` too.
local function roll_on(notes, grid, lanes, others)
  local parts = { { name = "Keys", clips = { { name = "riff", start = 4, length = 4, notes = notes } } } }
  for _, part in ipairs(others or {}) do
    parts[#parts + 1] = part
  end
  T.start({ parts = parts })
  paw.opt.note_grid = grid or "1/4"
  T.keys(":e roll://riff<CR>")
  T.input("<Esc><Esc>")
  local win = RW.window()
  RW.set_folds(win, nil)
  if lanes ~= "default" then win.lanes = lanes or { list = {}, focus = 0, custom = true } end
  local roll = paw.ui.views:get("pianoroll")
  T.after(function() roll.kernel_paints = true end)
  local start = 4 * paw.timegrid.TPQ
  roll.pitch, roll.tick, roll.want = 60, start, start
  return roll, win
end

--- The frame that the view draws whole and the frame that the kernel
--- paints, and why the kernel declined, if it did.
local function frames(roll)
  roll.kernel_paints = false
  local lua = paw.api.ui_frame_snapshot(80, 24)
  roll.kernel_paints = true
  local kernel = paw.api.ui_frame_snapshot(80, 24)
  return lua, kernel, roll.kernel_declined
end

local RIFF = { { pitch = 64, start = 0, length = 1 }, { pitch = 60, start = 1, length = 1 } }

--- Two parts whose notes sound behind the riff: one under a note of the
--- riff, one on a row of its own, and one that starts before the riff.
local OTHERS = {
  {
    name = "Bass",
    clips = {
      {
        name = "low",
        start = 4,
        length = 4,
        notes = { { pitch = 64, start = 0, length = 2 }, { pitch = 62, start = 1.5, length = 1 } },
      },
    },
  },
  {
    name = "Pad",
    clips = {
      {
        name = "pad",
        start = 2,
        length = 8,
        notes = { { pitch = 67, start = 1, length = 4 }, { pitch = 59, start = 3, length = 3 } },
      },
    },
  },
}

--- Two parts whose notes of one pitch overlap behind the riff, each in
--- the color of its part.
local OVERLAP = {
  {
    name = "Bass",
    clips = { { name = "low", start = 4, length = 4, notes = { { pitch = 62, start = 0, length = 2 } } } },
  },
  {
    name = "Pad",
    clips = { { name = "pad", start = 4, length = 4, notes = { { pitch = 62, start = 1, length = 2 } } } },
  },
}

test("the kernel paints the roll as the view draws it, for each edge of a window", function()
  local cases = {
    { what = "notes on a plain roll" },
    {
      what = "folds of pitch",
      folds = function() return require("paw.roll_rows").close_all({ [64] = true, [60] = true }) end,
    },
    {
      what = "a scale",
      folds = function()
        return require("paw.roll_rows").scale({ [64] = true, [60] = true }, 0, { 0, 2, 4, 5, 7, 9, 11 })
      end,
    },
    { what = "a zoom with the steps of the grid", zoom = 16, grid = "1/16" },
    { what = "the first zoom with the steps of the grid", zoom = 8, grid = "1/16" },
    { what = "two lines to a row of pitch", rows = 1 },
    { what = "a scroll", scroll = 2 },
    { what = "a note across the left edge", notes = { { pitch = 60, start = 0, length = 3 } }, scroll = 1 },
    { what = "a note across the right edge", notes = { { pitch = 60, start = 3, length = 1 } }, zoom = 24 },
    {
      what = "a short note and a late start",
      notes = { { pitch = 62, start = 0.05, length = 0.05 }, { pitch = 60, start = 0.125, length = 1 } },
      zoom = 4,
    },
    {
      what = "overlapping notes",
      notes = { { pitch = 60, start = 0.5, length = 2 }, { pitch = 60, start = 1, length = 2 } },
    },
    {
      what = "the colours of velocity",
      notes = {
        { pitch = 64, start = 0, length = 1, velocity = 30 },
        { pitch = 62, start = 1, length = 1, velocity = 70 },
        { pitch = 60, start = 2, length = 1, velocity = 110 },
      },
    },
    { what = "a lyric", notes = { { pitch = 60, start = 0, length = 2, lyric = "la" } } },
    { what = "the cursor on a note", pitch = 64 },
    { what = "the cursor off the grid", off = true },
    { what = "the playhead over the clip", at = 5.5 },
    { what = "the playhead before the clip", at = 2 },
    { what = "the playhead on the cursor", at = 4 },
    { what = "the playhead on a range", notes = { { pitch = 60, start = 0, length = 3 } }, keys = "vl", at = 4 },
    { what = "plain text", opts = { ascii = true } },
    { what = "the palette of paw", opts = { termpalette = false } },
    { what = "256 colours", opts = { termcolors = "256" } },
    { what = "a range of visual mode", keys = "vll" },
    {
      what = "a range over the note under the cursor",
      notes = { { pitch = 60, start = 0, length = 3 } },
      keys = "vl",
    },
    {
      what = "a colour of the theme changed",
      hl = { RollRow = { fg = "#a0b0c0", bg = "#203040" } },
    },
    { what = "the notes of a selection", keys = "vll<Esc>" },
    { what = "the notes of other parts", others = OTHERS },
    { what = "the notes of other parts with a scroll", others = OTHERS, scroll = 1 },
    { what = "the notes of other parts at a zoom", others = OTHERS, zoom = 24 },
    {
      what = "the notes of other parts in folds",
      others = OTHERS,
      folds = function() return require("paw.roll_rows").close_all({ [64] = true, [60] = true }) end,
    },
    { what = "the notes of other parts in plain text", others = OTHERS, opts = { ascii = true } },
    { what = "the notes of other parts in the palette of paw", others = OTHERS, opts = { termpalette = false } },
    { what = "the notes of other parts under a lane", others = OTHERS, lanes = "default" },
    { what = "notes of two parts that overlap behind the notes", others = OVERLAP },
    { what = "a window that is not focused with the cursor on a note", pitch = 64, keys = "<C-w>v" },
  }
  local lane = { kind = "velocity" }
  local lanes = {
    { what = "a lane of velocity", lanes = "default" },
    { what = "an empty lane", notes = {}, lanes = "default" },
    {
      what = "a lane of loud and soft notes and a chord",
      notes = {
        { pitch = 64, start = 0, length = 1, velocity = 127 },
        { pitch = 60, start = 0, length = 1, velocity = 20 },
        { pitch = 62, start = 1, length = 1, velocity = 1 },
        { pitch = 60, start = 2.5, length = 1, velocity = 64 },
        { pitch = 67, start = 3.75, length = 0.25, velocity = 100 },
      },
      lanes = "default",
    },
    { what = "a lane with the cursor on a note", pitch = 64, lanes = "default" },
    {
      what = "a lane with notes past both edges",
      notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 3.5, length = 0.5 } },
      scroll = 1,
      zoom = 24,
      lanes = "default",
    },
    { what = "a lane with the notes of a selection", keys = "vll", lanes = "default" },
    { what = "a lane after a selection", keys = "vll<Esc>", lanes = "default" },
    { what = "a tall lane", lanes = { list = { { kind = "velocity", height = 7 } }, focus = 0, custom = true } },
    { what = "a lane that has the keys", lanes = { list = { lane }, focus = 1, custom = true } },
    { what = "a lane in plain text", opts = { ascii = true }, lanes = "default" },
    { what = "a lane in the palette of paw", opts = { termpalette = false }, lanes = "default" },
    { what = "a lane in 256 colours", opts = { termcolors = "256" }, lanes = "default" },
  }
  for _, case in ipairs(lanes) do
    cases[#cases + 1] = case
  end
  for _, case in ipairs(cases) do
    local roll, win = roll_on(case.notes or RIFF, case.grid, case.lanes, case.others)
    paw.api.ui_frame_snapshot(80, 24)
    local before = {}
    for name, value in pairs(case.opts or {}) do
      before[name] = paw.opt[name]
      paw.opt[name] = value
    end
    if case.folds then RW.set_folds(win, case.folds()) end
    if case.rows then paw.vzoom.step(case.rows, { view = "pianoroll" }) end
    for name, def in pairs(case.hl or {}) do
      paw.ui.hl(name, def)
    end
    if case.zoom then RW.set_zoom(win, case.zoom) end
    if case.scroll then roll.scroll = case.scroll end
    if case.pitch then roll.pitch = case.pitch end
    if case.off then roll.tick = roll.tick + 7 end
    if case.keys then T.input(case.keys) end
    if case.at then
      paw.api.transport_seek(case.at)
      T.after(function() paw.api.transport_seek(0) end)
    end
    local lua, kernel, declined = frames(roll)
    eq(declined, nil, case.what .. ": the kernel paints it")
    for y, row in ipairs(lua.cells) do
      eq(kernel.cells[y], row, case.what .. ", line " .. y)
    end
    eq(kernel, lua, case.what)
    for name, value in pairs(before) do
      paw.opt[name] = value
    end
    for name in pairs(case.hl or {}) do
      paw.ui.hl(name, paw.theme.groups[name])
    end
    if case.rows then paw.vzoom.fit({ view = "pianoroll" }) end
  end
end)

--- Make the second take of the clip `riff`, which a producer derives from
--- a clip of another part, the take that plays.
local function play_a_derived_take()
  local riff = paw.parts()[1]:clips()[1]
  local words = paw.add_part({ name = "Words" }):add_clip({ name = "words", start = 0, length = 4, notes = RIFF })
  paw.producers.define("sing", { tier = "kernel", run = function() return { notes = RIFF } end })
  T.after(function() paw.producers.remove("sing") end)
  paw.takes.derive(riff, "sing", nil, { from = words.id, seed = 1, name = "sung" })
  T.settle()
  local takes = paw.api.clip_get(riff.id).takes.list
  paw.api.clip_takes_set(
    riff.id,
    { active = 2, list = { { name = "own", from = 1 }, { name = "sung", provenance = takes[2].provenance, from = 2 } } }
  )
end

test("a roll that shows what the painter does not draw is drawn whole by the view", function()
  for _, case in ipairs({
    {
      what = "a lane that the painter does not draw",
      setup = function(_, win) win.lanes = { list = { { kind = "cc", number = 1 } }, focus = 0, custom = true } end,
    },
    { what = "a clip that plays a derived take", setup = play_a_derived_take },
  }) do
    local roll, win = roll_on(RIFF)
    case.setup(roll, win)
    local lua, kernel, declined = frames(roll)
    eq({ declined, kernel == nil }, { case.what, false }, case.what .. ": the view draws it")
    eq(kernel, lua, case.what .. ": the same frame")
  end
end)

test("the notes of other parts behind a roll follow an edit of those parts", function()
  local roll = roll_on(RIFF, nil, nil, OTHERS)
  frames(roll)
  for _, case in ipairs({
    {
      what = "a note added",
      edit = function(bass) bass:clips()[1]:add_note({ pitch = 69, start = 2, length = 1 }) end,
    },
    { what = "a part hidden", edit = function(bass) paw.roll_clips.show_part(bass.id, false) end },
  }) do
    case.edit(paw.parts()[2])
    local lua, kernel, declined = frames(roll)
    eq(declined, nil, case.what .. ": the kernel paints it")
    for y, row in ipairs(lua.cells) do
      eq(kernel.cells[y], row, case.what .. ", line " .. y .. ":\n" .. kernel.text[y] .. "\n" .. lua.text[y])
    end
  end
end)

test("a move of the cursor in a roll draws the frame that the view draws whole", function()
  local roll = roll_on(RIFF, nil, "default")
  paw.api.transport_seek(5.5)
  T.after(function() paw.api.transport_seek(0) end)
  for _, keys in ipairs({ "j", "k", "l", "h", "w", "kk" }) do
    paw.api.ui_frame_snapshot(80, 24)
    T.keys(keys)
    local moved = paw.api.ui_move_snapshot(80, 24)
    eq(moved ~= nil, true, keys .. ": drawn as a move")
    roll.kernel_paints = false
    local whole = paw.api.ui_frame_snapshot(80, 24)
    roll.kernel_paints = true
    for y, row in ipairs(whole.cells) do
      eq(moved.cells[y], row, keys .. ", line " .. y)
    end
  end
end)

test("the live playhead of a roll on the cursor and on a range draws the frame that the view draws whole", function()
  for _, case in ipairs({
    { what = "on the cursor", at = 4 },
    { what = "on a range", keys = "vl", at = 4 },
  }) do
    local roll = roll_on({ { pitch = 64, start = 0, length = 3 } })
    if case.keys then T.input(case.keys) end
    T.after(function() paw.api.transport_seek(0) end)
    paw.api.transport_seek(5.5)
    paw.api.ui_frame_snapshot(80, 24)
    eq(roll.kernel_declined, nil, case.what .. ": the kernel paints it")
    paw.api.transport_seek(case.at)
    local live = paw.api.ui_frame_snapshot(80, 24, true)
    eq(live ~= nil, true, case.what .. ": drawn by its live parts")
    roll.kernel_paints = false
    local whole = paw.api.ui_frame_snapshot(80, 24)
    roll.kernel_paints = true
    for y, row in ipairs(whole.cells) do
      eq(live.cells[y], row, case.what .. ", line " .. y .. ":\n" .. live.text[y] .. "\n" .. whole.text[y])
    end
  end
end)

test("a move in a roll that shows a hint draws the frame whole", function()
  roll_on({})
  paw.api.ui_frame_snapshot(80, 24)
  T.keys("j")
  eq(paw.api.ui_move_snapshot(80, 24), nil, "the hint goes with the move")
end)

test("a move in a roll under a float draws the frame whole", function()
  local hint_delay = paw.opt.hint_delay
  T.after(function() paw.opt.hint_delay = hint_delay end)
  for _, case in ipairs({
    { what = "the description of K", open = function() T.keys("K") end, key = "j" },
    {
      what = "the hint of the keys",
      open = function()
        paw.opt.hint_delay = 0
        T.keys("g")
      end,
      key = "g",
    },
  }) do
    roll_on(RIFF)
    paw.api.ui_frame_snapshot(80, 24)
    case.open()
    paw.api.ui_frame_snapshot(80, 24)
    T.keys(case.key)
    eq(paw.api.ui_move_snapshot(80, 24), nil, case.what .. " goes with the move")
  end
end)
