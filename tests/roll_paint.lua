local T = ...
local test, eq = T.test, T.eq

local RW = require("paw.roll_window")

--- A roll on the clip `riff` (four beats from beat 4) with `notes`, the
--- note grid `grid` and no lanes under it: a roll that the kernel paints.
local function roll_on(notes, grid)
  T.start({ parts = { { name = "Keys", clips = { { name = "riff", start = 4, length = 4, notes = notes } } } } })
  paw.opt.note_grid = grid or "1/4"
  T.keys(":e roll://riff<CR>")
  T.input("<Esc><Esc>")
  local win = RW.window()
  RW.set_folds(win, nil)
  win.lanes = { list = {}, focus = 0, custom = true }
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
    { what = "plain text", opts = { ascii = true } },
    { what = "the palette of paw", opts = { termpalette = false } },
    { what = "256 colours", opts = { termcolors = "256" } },
    { what = "a range of visual mode", keys = "vll" },
    { what = "the notes of a selection", keys = "vll<Esc>" },
  }
  for _, case in ipairs(cases) do
    local roll, win = roll_on(case.notes or RIFF, case.grid)
    local before = {}
    for name, value in pairs(case.opts or {}) do
      before[name] = paw.opt[name]
      paw.opt[name] = value
    end
    if case.folds then RW.set_folds(win, case.folds()) end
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
  end
end)

test("a roll with lanes under its grid is drawn by the view", function()
  local roll, win = roll_on(RIFF)
  win.lanes = nil
  local lua, kernel, declined = frames(roll)
  eq({ declined, kernel == nil }, { "lanes under the grid", false }, "the view draws it")
  eq(kernel, lua, "the same frame")
end)

test("a move of the cursor in a roll draws the frame that the view draws whole", function()
  local roll = roll_on(RIFF)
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

test("a move in a roll that shows a hint draws the frame whole", function()
  roll_on({})
  paw.api.ui_frame_snapshot(80, 24)
  T.keys("j")
  eq(paw.api.ui_move_snapshot(80, 24), nil, "the hint goes with the move")
end)
