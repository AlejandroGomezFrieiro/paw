-- The time axis (paw/axis.tl): every row of the arrange view, the ruler,
-- the playhead and the cursor put a beat in the same column, the one that
-- holds it, at each zoom and scroll, with and without a time fold.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local W, H = 110, 24

-- The text and the background of each cell of the screen, row by row (from 0).
local function frame()
  local f = api.ui_frame_snapshot(W, H)
  local rows = {}
  for y = 0, H - 1 do
    local text, debug_cells = f.text[y + 1], f.cells[y + 1]
    local chars = {}
    for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
      chars[#chars + 1] = ch
    end
    local row = {}
    for ch, bg in debug_cells:gmatch("Cell { ch: '(.-)', fg: .-, bg: (.-), attrs: %d+ }") do
      if ch ~= "\\0" then
        local r, g, b = bg:match("Rgb%((%d+), (%d+), (%d+)%)")
        row[#row + 1] = { chars[#row + 1], r and string.format("#%02x%02x%02x", r, g, b) or bg }
      end
    end
    rows[y] = row
  end
  return rows
end

local function text_of(row, from)
  local out = {}
  for x = from or 1, #row do
    out[#out + 1] = row[x][1]
  end
  return table.concat(out)
end

--- The row whose text has `words`, from row `from` (0).
local function row_with(rows, words, from)
  for y = from or 0, H - 1 do
    if text_of(rows[y]):find(words, 1, true) then return y end
  end
  error("no row has " .. words)
end

--- The column of the rule before the timeline, from 1: the timeline's
--- column x is the screen's `at + x`, from 0.
local function rule_of(rows)
  for x, cell in ipairs(rows[0]) do
    if cell[1] == "│" then return x end
  end
  error("no rule on the ruler")
end

local NOTE = { ["▄"] = true, ["▀"] = true, ["█"] = true }

--- The first column of the timeline (`at`, from 0) with a note's glyph,
--- in `count` rows from `y`.
local function first_note(rows, at, y, count)
  local best
  for r = y, y + count - 1 do
    for x = at + 1, #rows[r] do
      if NOTE[rows[r][x][1]] then
        best = math.min(best or x, x)
        break
      end
    end
  end
  return best and best - at - 1
end

local function scenario()
  T.start()
  paw.ui.focus("arrange")
  paw.project.tempo = 120
  paw.opt.grid = 0.25
  local vox = paw.add_part({ name = "Vox" })
  local notes = {}
  for i, at in ipairs({ 1.5, 3.125, 5 }) do
    notes[i] = { pitch = 60 + i * 3, start = at, length = 0.75 }
  end
  local take = vox:add_clip({ name = "vox", start = 4.375, length = 7.25, notes = notes })
  paw.takes.new(take.id, "b")
  paw.takes.show_lanes(vox.id, true)
  local keys = paw.add_part({ name = "Keys" })
  keys:add_clip({ name = "k2", start = 9.5, length = 4, notes = { { pitch = 64, start = 0, length = 1 } } })
  api.lane_add(keys.id, { target = "volume", points = { { 2, -6 }, { 7.375, 0 }, { 13, -12 } } })
  paw.lanes.open(keys.id, true)
  paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 8, 16, true
  paw.transport.punch_start, paw.transport.punch_end, paw.transport.punch_enabled = 5.5, 10.25, true
  paw.marks.add(4.375, { name = "verse" })
  paw.transport.seek(11.125)
  paw.cursor.set_part(vox.id)
  paw.cursor.set_beat(0)
  paw.opt.zoom = 1
  T.after(function()
    paw.transport.loop_enabled, paw.transport.punch_enabled = false, false
  end)
end

--- Each thing drawn at a beat is in the column that the axis gives that
--- beat: the bar numbers and the playhead's cap on the ruler, the loop's
--- and the punch's edges, the marker, the notes of the clip and of its
--- takes, a point of automation, the cursor and a selection.
local function check_aligned(what)
  T.settle()
  local view = paw.ui.views:get("arrange")
  local rows = frame()
  local ax = view.axis
  local ruler = rows[0]
  local at = rule_of(rows)
  local tw = #ruler - at
  local function shown(beat)
    local x = ax:x_of(beat)
    return x >= 0 and x < tw and not ax:fold_at(x) and x
  end
  local function col_of(row, ch)
    local out = {}
    for x = at + 1, #row do
      if row[x][1] == ch then out[#out + 1] = x - at - 1 end
    end
    return out
  end
  local where = what .. " (zoom " .. paw.opt.zoom .. ", scroll " .. view.scroll .. ")"

  -- The bar numbers: each one shown is where its bar starts.
  local labels = 0
  for x = at + 1, #ruler do
    local before = ruler[x - 1][1]
    if ruler[x][1]:match("^%d$") and not before:match("^[%d▾]$") then
      local digits = {}
      for k = x, #ruler do
        if not ruler[k][1]:match("^%d$") then break end
        digits[#digits + 1] = ruler[k][1]
      end
      local number = tonumber(table.concat(digits))
      -- Not a number cut at the right edge, nor one in a fold's name.
      if x + #digits <= #ruler and not ax:fold_at(x - at - 1) then
        labels = labels + 1
        eq(x - at - 1, ax:x_of(paw.time.bar_start(number)), "bar " .. number .. " on the ruler, " .. where)
      end
    end
  end
  eq(labels > 0, true, "the ruler shows bars, " .. where)

  -- The playhead's cap.
  if shown(11.125) then eq(col_of(ruler, "▼")[1], ax:x_of(11.125), "the playhead's cap, " .. where) end

  -- The loop's and the punch's edges sit in the cell before their beat
  -- (before its fold, when a fold holds the beat).
  local edges = {}
  for _, beat in ipairs({ 5.5, 8, 10.25, 16 }) do
    edges[ax:x_of(beat) - 1] = true
  end
  for _, e in ipairs(col_of(ruler, paw.draw.g.loop_in)) do
    eq(edges[e] or false, true, "an edge of the loop or the punch at column " .. e .. ", " .. where)
  end

  -- The marker: its sign on the regions' row (its name can have no room).
  local markers = row_with(rows, "▼", 1)
  if shown(4.375) then eq(col_of(rows[markers], "▼")[1], ax:x_of(4.375), "the marker, " .. where) end

  -- The first note of the clip, and of each of its takes, 1.5 beats in:
  -- the box starts a part of a cell in, and the note is where the ruler
  -- puts its beat, not that part of a cell later.
  if shown(5.875) and shown(4.375) then
    local vox = row_with(rows, "Vox")
    eq(first_note(rows, at, vox, 3), ax:x_of(5.875), "the clip's first note, " .. where)
    for _, name in ipairs({ "take 1", "take 2" }) do
      local take = row_with(rows, name)
      eq(first_note(rows, at, take, 2), ax:x_of(5.875), "the first note of " .. name .. ", " .. where)
    end
  end

  -- A point of automation on its lane row.
  local lane = rows[row_with(rows, "Volume")]
  local points = col_of(lane, paw.draw.g.point)
  local want = {}
  for _, beat in ipairs({ 2, 7.375, 13 }) do
    want[#want + 1] = shown(beat) or nil
  end
  eq(points, want, "the points of the lane, " .. where)

  -- The cursor.
  eq(view.caret.x - at, ax:x_of(paw.cursor.beat), "the cursor, " .. where)
end

-- The take lanes against the ruler, as the owner sees them while recording:
-- the clip starts between two cells (beat 4.375), at zoom 2, then with a
-- time fold at a zoom with a fraction.
test(
  "the axis puts a beat in the cell that holds it, and rows, the ruler, takes, the playhead and the cursor share its column at each zoom",
  function()
    local start_options = paw.option.snapshot()
    do
      local ax = paw.axis.new(0.3, math.sqrt(2))
      for _, beat in ipairs({ 0.3, 1, 4.375, 7.25, 12 }) do
        local exact = (beat - 0.3) * math.sqrt(2)
        local x = ax:x_of(beat)
        eq(x <= exact + 1e-9 and exact < x + 1, true, "beat " .. beat .. " at " .. exact .. " is in cell " .. x)
        local from, to = ax:cell_span(x)
        eq(from <= beat + 1e-9 and beat < to, true, "and the cell's span holds it")
      end
      -- A cell's left edge is in that cell, not the one before it.
      eq(paw.axis.new(0, 4):x_of(2.25), 9, "an edge on a cell's left side")
      eq({ paw.axis.new(0, 2):range(1, 1.1) }, { 2, 3 }, "a short stretch takes one cell")
      eq({ paw.axis.new(0, 2):range(1, 2.5) }, { 2, 5 }, "a long one each cell it covers")
    end
    do
      paw.option.restore(start_options)
      scenario()
      -- The cursor to the clip's start, off the grid, then along it.
      T.keys("w")
      eq(paw.cursor.beat, 4.375, "the cursor at the clip's start")
      check_aligned("zoom 1")
      T.keys("zi")
      check_aligned("zoomed in once")
      T.keys("zi3l")
      check_aligned("zoomed in twice, the cursor moved")
      T.keys("zozozo")
      check_aligned("zoomed out")
      T.keys("zizi")
      T.keys(":zoom 1.4142<CR>")
      check_aligned("a zoom with a fraction")
      T.keys("zl")
      check_aligned("scrolled a bar")
      T.keys("zh")
      -- A wheel's zoom leaves a scroll with a fraction.
      paw.ui.views:get("arrange").scroll = 0.3
      check_aligned("a scroll with a fraction")
    end
    do
      paw.option.restore(start_options)
      scenario()
      paw.folds.make({ kind = "range", from = 6.5, to = 9 })
      T.keys("w")
      check_aligned("a fold")
      T.keys("zi")
      check_aligned("a fold, zoomed in")
      T.keys(":zoom 1.4142<CR>")
      check_aligned("a fold, a zoom with a fraction")
    end
    do
      paw.option.restore(start_options)
      scenario()
      T.keys("wzi")
      T.settle()
      T.expect_screen("takes_zoom_2", 100, 16, { rows = { 1, 12 } })
      paw.folds.make({ kind = "range", from = 6.5, to = 9 })
      T.keys(":zoom 1.4142<CR>")
      T.settle()
      T.expect_screen("takes_fold", 100, 16, { rows = { 1, 12 } })
    end
  end
)

--- The columns of a glyph on a row of the timeline, from 0.
local function glyph_columns(row, at, glyph)
  local out = {}
  for x = at + 1, #row do
    if row[x][1] == glyph then out[#out + 1] = x - at - 1 end
  end
  return out
end

--- The cells of a text, one glyph each.
local function glyphs(text)
  local out = {}
  for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    out[#out + 1] = ch
  end
  return out
end

-- Every mark of the ruler, as the frame shows it: each sign in the column
-- that the axis gives its time (the cell before, for an edge), each label
-- spelled where it is placed and whole when it must be, no two in one
-- cell, and no sign under a label. The playhead's cap is drawn last, over
-- all of them.
local function check_marks(what)
  T.settle()
  local view = paw.ui.views:get("arrange")
  local rows = frame()
  local ax = view.axis
  local at = rule_of(rows)
  local where = what .. " (zoom " .. paw.opt.zoom .. ", scroll " .. view.scroll .. ")"
  local cap = ax:x_of(view.geometry.ruler.ctx.here(paw.ui.transport().position))
  local taken, signs, count = {}, {}, 0
  local function take(y, x, by)
    taken[y] = taken[y] or {}
    eq(taken[y][x], nil, by .. " takes a free cell (" .. y .. ", " .. x .. "), " .. where)
    taken[y][x] = by
  end
  local function cell(y, x)
    local c = rows[y] and rows[y][at + 1 + x]
    return c and c[1]
  end
  for _, p in ipairs(view.geometry.ruler.placed) do
    local m = p.mark
    if not m.to then
      local name = (m.text or m.label or m.kind or "a mark") .. " on " .. p.row
      eq(p.x, ax:x_of(m.beat) - (m.edge and 1 or 0), name .. " is in the column of its time, " .. where)
      if p.sign then
        signs[p.y] = signs[p.y] or {}
        signs[p.y][p.x] = m
      end
      if p.sign and p.x ~= cap then
        count = count + 1
        eq(cell(p.y, p.x), m.sign, name .. ": its sign in its column, " .. where)
        take(p.y, p.x, name)
      end
      if p.label then
        local chars = glyphs(p.label)
        if m.whole then eq(p.label:sub(-#m.label), m.label, name .. ": a whole label, " .. where) end
        for k, ch in ipairs(chars) do
          local x = p.x1 - #chars + k - 1
          if x ~= cap then
            eq(cell(p.y, x), ch, name .. ": its label at column " .. x .. ", " .. where)
            take(p.y, x, name)
          end
        end
      end
    end
  end
  -- A sign that does not show gives way to another sign in its column,
  -- or is a tick of the grid under a label.
  for _, p in ipairs(view.geometry.ruler.placed) do
    local m = p.mark
    if m.sign and not m.to and not p.sign and not p.inline and not m.soft then
      local other = signs[p.y] and signs[p.y][p.x]
      eq(other ~= nil and other ~= m, true, (m.text or m.kind) .. " gives way to another sign only, " .. where)
    end
  end
  eq(count > 0, true, "the ruler shows marks, " .. where)
end

-- A 6/8 section at bar 47, whose number the ruler draws: the meter mark, the
-- section, the clip and the cursor all start in one column, and the bar
-- number gives way to the value.
test(
  "a selection covers its beats' cells, the cursor keeps its beat over many keys, and a meter change keeps its bar's column",
  function()
    local start_options = paw.option.snapshot()
    do
      scenario()
      T.keys("zizi")
      T.keys("wv3l")
      T.settle()
      local view = paw.ui.views:get("arrange")
      local rows = frame()
      local vox = rows[row_with(rows, "Vox")]
      local at = rule_of(rows)
      local visual = require("paw.theme").groups.Visual.bg
      local first, last
      for x = at + 1, #vox do
        if vox[x][2] == visual then
          first, last = first or x - at - 1, x - at - 1
        end
      end
      local region = paw.selection.extent()
      eq({ first, last + 1 }, { view.axis:range(region.c0, region.c1) }, "the selection's cells")
      T.keys("<Esc>")
    end
    do
      paw.option.restore(start_options)
      api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
      T.after(function() api.engine_restart({}) end)
      T.start()
      paw.ui.focus("arrange")
      paw.project.tempo = 120
      paw.opt.grid = 0.25
      -- A take punched in and out between two grid lines, as a recording leaves it.
      local mic = paw.add_part({ name = "mic" })
      mic.input, mic.armed = "1", true
      paw.transport.punch_start, paw.transport.punch_end, paw.transport.punch_enabled = 4.375, 6.625, true
      T.after(function() paw.transport.punch_enabled = false end)
      paw.transport.seek(3)
      paw.transport.record()
      T.until_beat(7)
      T.stop()
      paw.flush()
      local take = mic:clips()[1]:get()
      eq(take.start .. "+" .. take.length, "4.375+2.25", "the take, off the grid at both ends")
      paw.cursor.set_part(mic.id)
      paw.cursor.set_beat(0)
      local view = paw.ui.views:get("arrange")
      local function at(keys, beat)
        T.keys(keys)
        T.settle()
        eq(paw.cursor.beat, beat, "the cursor's beat after " .. keys)
        -- The frame first: the caret and the axis are those of the frame drawn last.
        local rule = rule_of(frame())
        eq(view.caret.x - rule, view.axis:x_of(beat), "its column after " .. keys .. " at zoom " .. paw.opt.zoom)
      end
      -- The clip's edges are exact, and a grid key goes to a grid line.
      at("w", 4.375)
      at("l", 4.5)
      at("3l", 5.25)
      at("e", 6.5)
      at("h", 6.25)
      at("b", 4.375)
      at("zi", 4.375)
      at("2h", 4)
      at(":zoom 1.4142<CR>", 4)
      at("8l", 6)
      at("zl", 6)
      at("0", 0)
      -- A tenth of a beat: thirty steps there and back are exact.
      paw.opt.grid = 0.1
      for _ = 1, 30 do
        T.keys("l")
      end
      at("", 3)
      at("30h", 0)
      -- A tempo change moves no beat.
      api.tempo_set(2, 90)
      at("7l", 0.7)
    end
    do
      paw.option.restore(start_options)
      T.start()
      paw.ui.focus("arrange")
      paw.project.tempo = 120
      api.signature_set(184, 6, 8)
      api.tempo_set(187, 100)
      paw.regions.add(184, 24, "Part A")
      local piano = paw.add_part({ name = "Piano" })
      piano:add_clip({ name = "take", start = 184, length = 8, notes = { { pitch = 60, start = 0, length = 1 } } })
      paw.cursor.set_part(piano.id)
      paw.cursor.set_beat(184)
      local view = paw.ui.views:get("arrange")
      view.scroll = 170
      T.settle()
      local rows = frame()
      local at = rule_of(rows)
      local column = view.axis:x_of(184)
      eq(glyph_columns(rows[0], at, "‖"), { column }, "the meter mark is in the column of bar 47")
      eq(view.caret.x - at, column, "the cursor is in that column")
      local bar = rows[0]
      eq(
        bar[at + column + 2][1] .. bar[at + column + 3][1] .. bar[at + column + 4][1],
        "6/8",
        "the value follows the mark"
      )
      -- The tempo mark on the next bar line shows its value, where there is room.
      eq(text_of(bar, at + 1 + view.axis:x_of(187)):sub(1, 6), "▾100", "the tempo value follows its glyph")
      T.expect_screen("meter_at_bar_47", 100, 16, { rows = { 1, 3 } })
    end
  end
)

test("every mark of the ruler is in the column of its time, at each zoom and scroll, on ruler-everything", function()
  dofile("tests/fixtures/ruler_everything.lua")(T)
  local view = paw.ui.views:get("arrange")
  check_marks("zoom 1")
  T.keys("zi")
  check_marks("zoomed in")
  T.keys("zi")
  check_marks("zoomed in twice")
  T.keys(":zoom 1.4142<CR>")
  check_marks("a zoom with a fraction")
  T.keys("zozozozo")
  check_marks("zoomed out")
  paw.opt.zoom = 1
  view.scroll = 10.3
  check_marks("scrolled")
  paw.cursor.set_beat(34)
  check_marks("the cursor on a beat inside a 6/8 bar")
  T.keys(":narrow Verse<CR>")
  T.after(function() paw.keymap.feed("<Esc>zw") end)
  check_marks("narrowed to a region")
end)
