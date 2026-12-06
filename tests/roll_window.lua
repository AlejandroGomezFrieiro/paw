--- Tests of the window of the piano roll (paw/roll_window.tl): the map of
--- its rows of pitch alone, without a draw, and what each window of the
--- roll keeps of its own: its zoom, its note grid, and a draw that changes
--- nothing. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local L = paw.layout
local TPQ = paw.timegrid.TPQ
local RW = require("paw.roll_window")
local roll_rows = require("paw.roll_rows")

local W, H = 160, 40

--- A function that gives the pitches of `list` as a set, as the roll
--- gives the pitches with a note.
local function used(list)
  local set = {}
  for _, p in ipairs(list) do
    set[p] = true
  end
  return function() return set end
end

local function unread() error("a window without folds reads no notes") end

test(
  "roll map: rows are pitches from the top row, two lines a row give their pitch, the top row stops at the end, and folds make gap rows",
  function()
    local start_options = paw.option.snapshot()
    do
      local map = RW.map({}, unread, 12, 72)
      eq(map:top(), 72, "the top row")
      eq(map:low(), 61, "twelve rows down")
      eq(map:line(72), 0, "the top row's line")
      eq(map:line(61), 11, "the last row's line")
      eq(map:line(60), nil, "a row under the screen has no line")
      eq(map:pitch_at(5.5), 67, "a line within a row gives its pitch")
      eq(map:moved(60, -3), 63, "three rows up")
      eq(map:folded(), false, "no row is hidden")
    end
    do
      paw.option.restore(start_options)
      local map = RW.map({ vzoom = { key_rows = 2 } }, unread, 12, 72)
      eq(map:line(70), 4, "two rows down is four lines down")
      eq(map:pitch_at(5), 70, "the second line of a row")
      eq(map:cursor_line(70), 4, "the cursor's line")
    end
    do
      paw.option.restore(start_options)
      local map = RW.map({}, unread, 12, 127)
      eq(map:scrolled(-5):top(), 127, "nothing above the highest pitch")
      eq(map:scrolled(500):top(), 11, "the lowest rows fill the screen")
      eq(map:scrolled(500):low(), 0, "down to pitch 0")
      local cursor = RW.map({}, unread, 12, 72, 40)
      eq(cursor:visible(40), true, "a cursor under the screen comes on it")
      eq(cursor:low(), 40, "as the lowest row")
      local first, shown, total = cursor:bar()
      eq({ first, shown, total }, { 76, 12, 128 }, "the scroll bar: rows before, on screen, in all")
    end
    do
      paw.option.restore(start_options)
      local notes = used({ 90, 40 })
      local win = { pitch_folds = roll_rows.fit(notes(), 4) }
      local map = RW.map(win, notes, 3, 90)
      eq(select(3, map:bar()), 5, "a gap row, 90, a gap row, 40, a gap row")
      eq(map:folded(), true, "rows are hidden")
      eq({ map:top(), map:low() }, { 90, 40 }, "the notes' rows on screen")
      eq(map:line(40), 2, "40 is two rows under 90")
      eq(map:line(60), nil, "a pitch in a gap row has no open row")
      eq(map:offset(60), 1, "but its gap row is one row down")
      eq(map:pitch_at(1), 89, "a gap row gives the top pitch of its run")
      eq(map:moved(90, 2), 40, "two rows down: over the gap row")
      eq(map:moved(40, 5), 39, "it stops at the last row")
      eq(map:rank(40), 1, "the rank of a row counts from the lowest")
      eq(map:pitch_at_rank(1), 40, "and gives the row back")
      local down = map:scrolled(1)
      eq(down:top(), 89, "scrolled a row: the gap row at the top")
      eq(down:keep(90), 89, "a cursor scrolled off comes to the nearest row on screen")
      eq(down:keep(40), 40, "a cursor on screen stays")
      eq(map:open(91), 91, "a pitch in a gap row is the cursor's own")
    end
  end
)

local initial = L.capture()

local function reset()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.start_layout = nil
  L.restore(initial)
  paw.ui.focus("arrange")
end

local function screen() return table.concat(api.ui_snapshot(W, H), "\n") end

local function sized(fn)
  local size = api.ui_size
  api.ui_size = function() return W, H end
  local ok, err = xpcall(fn, debug.traceback)
  api.ui_size = size
  if not ok then error(err, 0) end
end

--- Two windows of the roll side by side: `riff` on the left, `hook` on the
--- right with the keys. Gives the two windows.
local function two_rolls()
  T.start()
  reset()
  T.after(reset)
  local t = paw.add_part({ name = "Keys" })
  t:add_clip({ start = 0, length = 8, name = "riff", notes = { { pitch = 60, start = 0, length = 1 } } })
  t:add_clip({ start = 8, length = 8, name = "hook", notes = { { pitch = 72, start = 0, length = 2 } } })
  sized(function()
    T.keys(":e roll://riff<CR>")
    T.keys(":vs roll://hook<CR>")
  end)
  screen()
  local wins = {}
  for _, win in ipairs(L.windows(paw.ui.layout)) do
    if win.view == "pianoroll" then wins[#wins + 1] = win end
  end
  eq(#wins, 2, "two windows of the roll")
  return wins[1], wins[2]
end

--- The rect of `win` on the screen.
local function rect_of(win)
  for _, r in ipairs(paw.ui.rects) do
    if r.win == win.id then return r end
  end
end

test("roll window: the draw of the roll changes none of its window's state", function()
  local left = two_rolls()
  local roll = paw.ui.views:get("pianoroll")
  local function state()
    return {
      top = roll.top,
      scroll = roll.scroll,
      pitch = roll.pitch,
      tick = roll.tick,
      zoom = left.note_zoom,
      folds = left.pitch_folds and table.concat(left.pitch_folds.hidden, " "),
      note_zoom = paw.opt.note_zoom,
    }
  end
  local render = roll.render
  local changed = {}
  T.after(function() roll.render = render end)
  roll.render = function(self, buf, ctx)
    local before = state()
    render(self, buf, ctx)
    local after = state()
    for k, v in pairs(before) do
      if after[k] ~= v then changed[#changed + 1] = k end
    end
  end
  T.keys("<C-w>h")
  paw.ui.views:get("pianoroll"):set(20, 0)
  screen()
  screen()
  eq(table.concat(changed, " "), "", "each draw read the state and wrote none")
end)

test("roll window: the wheel over folded rows keeps the cursor on its row while the row shows", function()
  local left = two_rolls()
  T.keys("<C-w>h")
  local roll = paw.ui.views:get("pianoroll")
  roll:clip():add_note({ pitch = 90, start = 2, length = 1 })
  roll:clip():add_note({ pitch = 40, start = 3, length = 1 })
  left.pitch_folds = roll_rows.close_all({ [90] = true, [60] = true, [40] = true })
  roll:set(40, 3)
  screen()
  local r = rect_of(left)
  paw.ui.mouse({
    kind = "scroll_up",
    x = r.x + math.floor(r.w / 2),
    y = r.y + math.floor(r.h / 2),
    button = "",
    mods = "",
  })
  screen()
  eq(roll.pitch, 40, "the cursor stays on the row of 40")
  eq(roll.geometry.map:visible(40), true, "which shows")
end)

test(
  "roll window: Ctrl and the wheel zoom the window under the pointer, and l then acts by the grid of the window with the keys",
  function()
    local start_options = paw.option.snapshot()
    do
      local left, right = two_rolls()
      local zooms = { RW.zoom(left), RW.zoom(right) }
      local r = rect_of(left)
      local x, y = r.x + math.floor(r.w / 2), r.y + math.floor(r.h / 2)
      paw.ui.mouse({ kind = "scroll_up", x = x, y = y, button = "", mods = "C" })
      screen()
      eq(RW.zoom(left) > zooms[1], true, "the window under the pointer zooms in")
      eq(RW.zoom(right), zooms[2], "the window with the keys keeps its zoom")
    end
    do
      paw.option.restore(start_options)
      local left, right = two_rolls()
      paw.opt.note_grid = "auto"
      RW.set_zoom(left, 4)
      RW.set_zoom(right, 32)
      screen()
      local roll = paw.ui.views:get("pianoroll")
      local function step_of(keys)
        local before = roll.tick
        T.keys(keys)
        return (roll.tick - before) / TPQ
      end
      eq(step_of("l"), RW.step(right), "the right window: its own grid")
      T.keys("<C-w>h")
      eq(step_of("l"), RW.step(left), "the left window: its own grid")
      eq(RW.step(left) > RW.step(right), true, "fewer columns a beat, a longer step")
    end
    do
      paw.option.restore(start_options)
      local left, right = two_rolls()
      paw.opt.note_grid = "auto"
      RW.set_zoom(left, 4)
      RW.set_zoom(right, 32)
      screen()
      local r = rect_of(left)
      paw.ui.mouse({
        kind = "scroll_up",
        x = r.x + math.floor(r.w / 2),
        y = r.y + math.floor(r.h / 2),
        button = "",
        mods = "C",
      })
      screen()
      local function ticks()
        return L.within(left, function(v) return v.tick end, paw.ui.views:get("pianoroll")),
          L.within(right, function(v) return v.tick end, paw.ui.views:get("pianoroll"))
      end
      local left_before, right_before = ticks()
      T.keys("l")
      local left_after, right_after = ticks()
      eq(left_after, left_before, "the window under the pointer before keeps its cursor")
      eq((right_after - right_before) / TPQ, RW.step(right), "the window with the keys moves by its own grid")
    end
  end
)
