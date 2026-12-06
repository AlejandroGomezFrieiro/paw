-- The ruler of the arrange view, as a musician reads it: the test project
-- ruler-everything (tests/fixtures/ruler_everything.lua) has each row and
-- mark that paw and its bundled extensions put on the ruler. Its golden
-- screens show the ruler at three zoom levels and in a narrow window.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test = T.test
local everything = dofile("tests/fixtures/ruler_everything.lua")

--- The ruler's row, one glyph for each cell, and the screen column of the
--- timeline's first cell.
local function ruler_cells()
  local row = T.screen(120, 18):match("^[^\n]*")
  local cells = {}
  for ch in row:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    cells[#cells + 1] = ch
  end
  for i, ch in ipairs(cells) do
    if ch == "│" then return cells, i + 1 end
  end
  error("no rule before the timeline: " .. row)
end

--- The screen column of the cell of `beat` in the arrange view's timeline.
local function column_of(beat)
  local cells, first = ruler_cells()
  return cells, first + paw.ui.views:get("arrange").axis:x_of(beat)
end

--- The ruler and the first part rows, with a time selection made with the keys.
local function screen(name, w)
  T.keys("v4l")
  T.settle()
  T.expect_screen(name, w, 18, { rows = { 1, 13 } })
  T.keys("<Esc>")
end

test("ruler-everything: every row and mark of the ruler at three zoom levels and in a narrow window", function()
  everything(T)
  screen("zoom_1", 120)
  paw.opt.zoom = 2
  screen("zoom_2", 120)
  paw.opt.zoom = 0.5
  screen("zoom_half", 120)
  paw.opt.zoom = 1
  screen("narrow", 64)
end)

test("K on a column of the ruler lists every mark there, with the labels that have no room", function()
  local song = everything(T)
  -- At zoom 1/2 the tempo's value at beat 12 has no room before the phrase
  -- mark of bar 5. The bass has no clip there.
  paw.opt.zoom = 0.5
  paw.cursor.set_part(song.bass.id)
  paw.cursor.set_beat(12)
  T.settle()
  T.screen(120, 18)
  T.keys("K")
  local text = T.hover_text()
  T.eq(text:find("Ruler  column 6", 1, true) ~= nil, true, "the column of the cursor:\n" .. text)
  T.eq(
    text:find("▾ tempo 90  (no room for 90)", 1, true) ~= nil,
    true,
    "the tempo, with its value that is not shown:\n" .. text
  )
  T.eq(text:find("mk", 1, true) ~= nil, true, "the marker there:\n" .. text)
  T.keys("<Esc>")
end)

test("ruler-everything: inside a subproject, the bars of the scope over the song's", function()
  everything(T)
  -- Back to the song, which the next test does not leave by itself.
  T.after(function() paw.keymap.feed("<Esc>zw") end)
  T.keys(":narrow Verse<CR>")
  T.keys(":scope.write! Bridge<CR>")
  T.settle()
  T.expect_screen("subproject", 100, 18, { rows = { 1, 13 } })
end)

test("paw.extmarks keep a namespace's marks in beat order, and paw.ruler.route refuses a bad route clearly", function()
  local start_options = paw.option.snapshot()
  do
    T.fresh()
    local ns = paw.extmarks.namespace("test.todo", {})
    T.after(function() paw.extmarks.namespaces:remove("test.todo") end)
    paw.extmarks.set(ns, 32, { label = "late" })
    local early = paw.extmarks.set(ns, 4, { label = "early" })
    local middle = paw.extmarks.set("test.todo", 16, { label = "middle" })
    local function labels()
      local out = {}
      for _, m in ipairs(paw.extmarks.get(ns)) do
        out[#out + 1] = m.label
      end
      return table.concat(out, ",")
    end
    T.eq(labels(), "early,middle,late", "get: by beat")
    paw.extmarks.set(ns, 40, { id = early, label = "early" })
    T.eq(labels(), "middle,late,early", "set with an id moves the mark")
    T.eq(paw.extmarks.del(ns, middle), true, "del: the mark was there")
    T.eq(paw.extmarks.del(ns, middle), false, "del: it is gone")
    T.eq(labels(), "late,early", "del")
    paw.extmarks.clear(ns, 30, 40)
    T.eq(labels(), "early", "clear from 30 up to 40 keeps beat 40")
    paw.extmarks.set(ns, 8, { label = "again" })
    paw.extmarks.clear(ns)
    T.eq(labels(), "", "clear with no time")
  end
  do
    paw.option.restore(start_options)
    local ok, err = pcall(paw.ruler.route, "paw.marks", 5)
    T.eq(ok, false, "refused")
    T.eq(tostring(err):find('a route is "row:<row>" or "over:<row>", not 5', 1, true) ~= nil, true, tostring(err))
  end
end)

test("ruler-everything: the playhead on a bar or a tempo mark keeps the number and the value", function()
  local start_options = paw.option.snapshot()
  do
    everything(T)
    -- At zoom 2 a bar's number is one cell, the cell that the playhead's cap
    -- takes when the playhead stands on the bar. Without the relative counts,
    -- bar 2 shows "2" there.
    paw.opt.relativebar = false
    paw.opt.zoom = 2
    T.keys("0Wgp")
    T.eq(paw.cursor.beat, 4, "the cursor on bar 2")
    T.settle()
    T.expect_screen("playhead_on_bar", 120, 18, { rows = { 1, 2 }, styles = false })
    -- Between two bars the column has no label, and the cap shows there.
    T.keys("l")
    T.eq(paw.cursor.beat, 5, "the cursor a grid step after bar 2")
    T.keys("gp")
    T.settle()
    local cells, column = column_of(5)
    T.eq(cells[column], "▼", "the cap in the playhead's column:\n" .. table.concat(cells))
  end
  do
    paw.option.restore(start_options)
    everything(T)
    paw.opt.zoom = 2
    T.keys("0WWWgp")
    T.eq(paw.cursor.beat, 12, "the cursor on the tempo change of beat 12")
    T.settle()
    local cells, column = column_of(12)
    T.eq(cells[column], "▼", "the cap on the sign's column:\n" .. table.concat(cells))
    T.eq(table.concat(cells, "", column + 1, column + 2), "90", "the value next to it")
  end
end)
