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

test("paw.extmarks: del, clear and get keep the marks of a namespace in the order of their beats", function()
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
end)

test("paw.ruler.route: a route that is not row: or over: gives a clear message", function()
  local ok, err = pcall(paw.ruler.route, "paw.marks", 5)
  T.eq(ok, false, "refused")
  T.eq(tostring(err):find('a route is "row:<row>" or "over:<row>", not 5', 1, true) ~= nil, true, tostring(err))
end)

test("ruler-everything: the playhead on bar 2 leaves the number of the bar on the ruler", function()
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
end)

test("ruler-everything: the playhead on a tempo mark shows its cap and keeps the value", function()
  everything(T)
  paw.opt.zoom = 2
  T.keys("0WWWgp")
  T.eq(paw.cursor.beat, 12, "the cursor on the tempo change of beat 12")
  T.settle()
  local cells, column = column_of(12)
  T.eq(cells[column], "▼", "the cap on the sign's column:\n" .. table.concat(cells))
  T.eq(table.concat(cells, "", column + 1, column + 2), "90", "the value next to it")
end)

--- The frame of the arrange view `w` by 24 with the ruler of the
--- compositor of Lua, then with the ruler of the kernel.
local function both_rulers(w)
  paw.ruler.kernel = false
  local lua = paw.api.ui_frame_snapshot(w, 24)
  paw.ruler.kernel = true
  local kernel = paw.api.ui_frame_snapshot(w, 24)
  return lua, kernel
end

local function load_sections()
  paw.ext.load("extensions/sections")
  local sections = require("sections")
  sections.add("Intro", 0)
  sections.add("A verse with a long name", 12)
  T.after(function()
    if paw.ext.loaded.sections then paw.ext.unload("sections") end
  end)
end

--- A ruler row whose marks fail, which the first line of the ruler names.
local function failing_row()
  paw.ruler.row("failing", { after = "bars", marks = function() error("no marks today", 0) end })
  T.after(function() paw.ruler.remove("failing") end)
end

test("the ruler, row by row", function()
  T.after(function() paw.ruler.kernel = true end)
  local rows = {
    { "default" },
    { "sections", setup = load_sections },
    {
      "loop",
      setup = function()
        paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 8, 20, true
      end,
    },
    {
      "loop_off",
      setup = function()
        paw.transport.loop_start, paw.transport.loop_end = 8, 20
      end,
    },
    { "selection", keys = "v6l" },
    { "tempo", setup = function() paw.api.tempo_set(8, 90) end },
    { "meter", setup = function() paw.api.signature_set(12, 3, 4) end },
    { "zoom_in", keys = "zizi" },
    { "zoom_out", keys = "zozo" },
    { "scroll", keys = "3zl" },
    { "relativebar", keys = "8l", setup = function() paw.opt.relativebar = true end },
    { "narrow", w = 50 },
    { "failing_row", setup = failing_row },
    { "pianoroll", keys = "<CR>" },
    { "everything", setup = function() everything(T) end, golden = false },
    {
      "everything_zoom_2",
      setup = function()
        everything(T)
        paw.opt.zoom = 2
      end,
      golden = false,
    },
    {
      "everything_zoom_half",
      setup = function()
        everything(T)
        paw.opt.zoom = 0.5
      end,
      golden = false,
    },
    {
      "everything_subproject",
      keys = ":narrow Verse<CR>:scope.write! Bridge<CR>",
      setup = function() everything(T) end,
      golden = false,
    },
  }
  for _, row in ipairs(rows) do
    T.start({ parts = { { name = "Keys", clips = { { start = 0, length = 16 } } }, { name = "Bass" } } })
    paw.opt.zoom, paw.opt.relativebar = 1, false
    paw.transport.loop_enabled = false
    if row.setup then row.setup() end
    if row.keys then T.keys(row.keys) end
    T.settle()
    local lua, kernel = both_rulers(row.w or 100)
    T.eq(kernel.text, lua.text, row[1] .. ": the text")
    T.eq(kernel.cells, lua.cells, row[1] .. ": the cells")
    if row.golden ~= false then T.expect_screen("row_" .. row[1], row.w or 100, 24, { rows = row.rows or { 1, 3 } }) end
    T.keys("<Esc>")
    paw.keymap.feed("<Esc>zw")
  end
end)
