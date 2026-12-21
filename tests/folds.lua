-- Tests of folds (paw/folds.tl): view state of each window, as Vim's,
-- never an undo step, kept in the project's screen. Loaded by
-- tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local L = paw.layout
local keys = T.keys

local initial = L.capture()

local function start() return T.start({ reset = T.restore_layout }) end

--- Drums, a group Strings (Violins, Cellos), Bass, Keys and Pad.
local function band()
  local drums = paw.add_part({ name = "Drums" })
  local violins, cellos = paw.add_part({ name = "Violins" }), paw.add_part({ name = "Cellos" })
  local bass, keys_, pad =
    paw.add_part({ name = "Bass" }), paw.add_part({ name = "Keys" }), paw.add_part({ name = "Pad" })
  local strings = paw.groups.make({ violins, cellos }, "Strings")
  paw.flush()
  api.undo_checkpoint()
  return { drums = drums, strings = strings, violins = violins, cellos = cellos, bass = bass, keys = keys_, pad = pad }
end

--- The arrange view's scene of a window, as the graphical window gets it.
local function scene(win)
  paw.ui.render_scene("arrange", 120, 30, { w = 8, h = 16 }, win)
  local patch = api.scene_end(0, "folds" .. win.id) or ""
  api.scene_forget(0)
  return patch
end

test(
  "za folds a group in one window only, makes no undo step, the window's scene draws it, and K says it is folded",
  function()
    start()
    local b = band()
    local edits = api.project_get().edits
    local left = L.current()
    keys(":vs<CR>")
    local right = L.current()
    eq(right ~= left, true, "a second window")
    paw.cursor.set_part(b.strings)
    keys("za")
    eq(T.part_names(paw.groups.rows()), "Drums Strings Bass Keys Pad", "folded in this window")
    eq(paw.folds.group_closed(b.strings.id, left), false, "the other window shows the group open")
    eq(api.project_get().edits, edits, "no edit of the project: the undo tree is as it was")
    eq(scene(right):find("Strings +2", 1, true) ~= nil, true, "the folded window's scene draws the fold")
    eq(scene(left):find("Violins", 1, true) ~= nil, true, "the other's draws the members")
    keys("K")
    local text = T.hover_text()
    eq(text:find("Fold  Strings\n  Song › Strings · 3 parts · folded", 1, true) ~= nil, true, text)
  end
)

test("a search for a part in a folded group opens the fold and goes to the part", function()
  start()
  local b = band()
  paw.cursor.set_part(b.strings)
  keys("za")
  keys("gg/Cellos<CR>")
  eq(paw.folds.group_closed(b.strings.id), false, "the fold opens")
  eq(paw.cursor.part_id(), b.cellos.id, "and the cursor is on the part")
  eq(T.said("opened the fold of Strings to show what matches"), true, "and says so")
end)

test("a fold of a group comes back with the project, in its window; the group keeps no fold", function()
  start()
  local b = band()
  paw.cursor.set_part(b.violins)
  keys("za")
  eq(T.part_names(paw.groups.rows()), "Drums Strings Bass Keys Pad", "za on a member folds its group")
  local path = T.scratch .. "/folds-project"
  keys(":w " .. path .. "<CR>")
  L.restore(initial)
  keys(":e " .. path .. "<CR>")
  eq(T.part_names(paw.groups.rows()), "Drums Strings Bass Keys Pad", "folded again when opened")
  local strings = paw.scope.named("Strings").id
  eq(api.part_get(strings).meta.group_folded, nil, "nothing about the fold in the group's meta")
  keys("zR")
  eq(#paw.groups.rows(), 7, "zR opens it")
end)

test(
  "Vjjzf folds three parts into a row named Fold 1; znn enters it, zw comes back closed, zd deletes the fold, zE every fold",
  function()
    start()
    local b = band()
    paw.cursor.set_part(b.bass)
    keys("Vjjzf")
    eq(T.part_names(paw.groups.rows()), "Drums Strings Violins Cellos Bass", "one row for the three")
    eq(paw.cursor.part_id(), b.bass.id, "the cursor on the fold's row")
    local text = table.concat(api.ui_snapshot(120, 30), "\n")
    eq(text:find("Fold 1 +3", 1, true) ~= nil, true, "the row has the fold's name:\n" .. text)
    keys("za")
    eq(#paw.groups.rows(), 7, "za opens it")
    keys("za")
    eq(#paw.groups.rows(), 5, "and folds it again")
    keys("znn")
    eq(paw.scope.breadcrumb(), "Song › Fold 1", "znn enters the fold")
    eq(T.part_names(paw.groups.rows()), "Bass Keys Pad", "its parts, open")
    keys("j")
    keys("zw")
    eq(paw.scope.current(), nil, "zw: the song again")
    eq(T.part_names(paw.groups.rows()), "Drums Strings Violins Cellos Bass", "the fold is closed as it was")
    eq(paw.cursor.part_id(), b.bass.id, "the cursor on its row")
    keys("zd")
    eq(T.part_names(paw.groups.rows()), "Drums Strings Violins Cellos Bass Keys Pad", "zd: the fold is gone")
    eq(#api.part_list(), 7, "and every part is there")
    paw.cursor.set_part(b.drums)
    keys("Vjzf")
    paw.cursor.set_part(b.bass)
    keys("Vjzf")
    eq(#paw.groups.rows(), 5, "two folds")
    keys("zE")
    eq(#paw.groups.rows(), 7, "zE deletes them both")
    eq(#api.part_list(), 7, "the parts stay")
  end
)

test("<Space>zz lists the window's folds, marked fold, with the path; choosing one enters it", function()
  start()
  local b = band()
  paw.cursor.set_part(b.bass)
  keys("Vjjzf")
  keys("<Space>zz")
  keys("Fold")
  local text = table.concat(api.ui_snapshot(160, 40), "\n")
  eq(text:find("fold%s+Fold 1") ~= nil, true, "marked fold:\n" .. text)
  eq(text:find("│ Song › Fold 1%s") ~= nil, true, "the path in the preview:\n" .. text)
  eq(text:find("│ 3 parts · folded%s") ~= nil, true, "and what it holds:\n" .. text)
  keys("<CR>")
  eq(paw.scope.breadcrumb(), "Song › Fold 1", "entered")
  eq(T.part_names(paw.groups.rows()), "Bass Keys Pad", "its parts")
end)

-- Time folds -------------------------------------------------------------------------------

local W, H = 160, 40

--- Two parts with a synth and a clip of 16 bars each, in 4/4, a region
--- Bridge over bars 5 to 12 (beats 16 to 48), and the cursor on the first
--- part. A column a beat, the grid a beat.
local function song()
  start()
  api.engine_restart({})
  local saved = { zoom = paw.opt.zoom, grid = paw.opt.grid }
  T.after(function()
    paw.opt.zoom, paw.opt.grid = saved.zoom, saved.grid
  end)
  paw.opt.zoom, paw.opt.grid = 1, 1
  paw.ui.views:get("arrange").scroll = 0
  for i, name in ipairs({ "Keys", "Bass" }) do
    local t = paw.add_part({ name = name })
    t:add_device("synth", { attack = 0.001, release = 0.05 })
    local notes = {}
    for beat = 0, 62, 2 do
      notes[#notes + 1] = { pitch = 40 + 12 * i + beat % 7, start = beat, length = 1 }
    end
    t:add_clip({ name = name .. " part", start = 0, length = 64, notes = notes })
    if i == 1 then paw.cursor.set_part(t) end
  end
  paw.regions.add(16, 32, "Bridge")
  paw.flush()
  api.undo_checkpoint()
end

--- A render of the song, as bytes.
local function render(name)
  local path = T.scratch .. "/" .. name .. ".wav"
  paw.render(path, { bits = 32, tail = 1 })
  local f = assert(io.open(path, "rb"))
  local bytes = f:read("*a")
  f:close()
  return bytes
end

test(
  "zfar folds a region into one column 'Bridge ▸ 8'; l takes it as one step; a render is the same; znn enters it and zw closes it again",
  function()
    song()
    local open = render("folds-open")
    local edits = api.project_get().edits
    paw.cursor.set_beat(20)
    keys("zfar")
    eq(paw.cursor.beat, 16, "the cursor on the fold's column")
    local text = T.screen(W, H)
    eq(text:find("Bridge ▸ 8", 1, true) ~= nil, true, "one column with the name and the bars:\n" .. text)
    local view = paw.ui.views:get("arrange")
    eq(view.axis:x_of(48) - view.axis:x_of(16) < 32, true, "the bars after it move left: 8 bars in a narrow column")
    paw.cursor.set_beat(15)
    keys("l")
    eq(paw.cursor.beat, 16, "l onto the fold")
    local lines = api.ui_snapshot(W, H)
    local bottom = lines[#lines - 1] .. "\n" .. lines[#lines]
    eq(bottom:find("Bridge ▸ 8", 1, true) ~= nil, true, "the status line names it:\n" .. bottom)
    keys("l")
    eq(paw.cursor.beat, 48, "l again: past the fold in one step")
    keys("h")
    eq(paw.cursor.beat, 16, "h: back onto it")
    paw.cursor.set_beat(60)
    view.scroll = 12
    keys("zl")
    keys("zl")
    eq(view.scroll, 48, "zl scrolls past the fold in one step")
    eq(api.project_get().edits, edits, "no edit of the project")
    eq(render("folds-closed") == open, true, "a render with the fold is the same, bit for bit")
    paw.cursor.set_beat(20)
    keys("znn")
    eq(paw.scope.breadcrumb(), "Song › Bridge", "znn enters the region")
    eq(#paw.folds.time_spans(), 0, "open inside it")
    keys("zw")
    eq(paw.scope.current(), nil, "zw: the song")
    eq(paw.folds.time_spans()[1].label, "Bridge ▸ 8", "the fold closed as it was")
    keys("zd")
    eq(#paw.folds.time_spans(), 0, "zd deletes it")
  end
)

test("the fold level of a window comes back with the project", function()
  song()
  keys("zm")
  local function folded()
    local out = {}
    for _, s in ipairs(paw.folds.time_spans()) do
      out[#out + 1] = s.label
    end
    return table.concat(out, ", ")
  end
  eq(folded(), "Bridge ▸ 8", "zm closes the one level of regions")
  local path = T.scratch .. "/foldlevel-project"
  keys(":w " .. path .. "<CR>")
  L.restore(initial)
  keys(":e " .. path .. "<CR>")
  eq(folded(), "Bridge ▸ 8", "closed again when opened")
end)

test("zm closes the deepest level of regions first, a second zm the next; zr opens one again", function()
  song()
  paw.regions.remove(paw.regions.find("Bridge").id)
  paw.regions.add(0, 32, "Chorus 2")
  paw.regions.add(0, 16, "Verse A")
  paw.regions.add(16, 16, "Verse B")
  paw.flush()
  local function folded()
    local out = {}
    for _, s in ipairs(paw.folds.time_spans()) do
      out[#out + 1] = s.label
    end
    return table.concat(out, ", ")
  end
  keys("zm")
  eq(folded(), "Verse A ▸ 4, Verse B ▸ 4", "zm closes Verse A and Verse B")
  keys("zm")
  eq(folded(), "Chorus 2 ▸ 8", "a second zm closes Chorus 2")
  eq(T.screen(W, H):find("Chorus 2 ▸ 8", 1, true) ~= nil, true, "drawn")
  keys("zr")
  eq(folded(), "Verse A ▸ 4, Verse B ▸ 4", "zr opens Chorus 2 again")
  keys("zR")
  eq(folded(), "", "zR opens every level")
end)

-- Block folds ------------------------------------------------------------------------------

--- Keys, Bass and Pad with a clip of 16 bars each (as `song`, without a
--- region), and the cursor on Keys at bar 5.
local function trio()
  song()
  paw.regions.remove(paw.regions.find("Bridge").id)
  local pad = paw.add_part({ name = "Pad" })
  pad:add_device("synth", { attack = 0.001, release = 0.05 })
  pad:add_clip({ name = "Pad part", start = 0, length = 64, notes = { { pitch = 60, start = 0, length = 64 } } })
  paw.flush()
  api.undo_checkpoint()
  paw.cursor.set_beat(16)
end

--- The lines of the screen that a part's rows take: from its header to
--- the next part's header, or to the master.
local function rows_of(text, name, next_name)
  local from = text:find("\n[^\n]*" .. name)
  local to = text:find("\n[^\n]*" .. (next_name or "master"), from + 1)
  return text:sub(from, to)
end

test("a visual block over two parts and four bars, then zf, draws one cell; the other part shows its clip", function()
  trio()
  paw.opt.zoom = 2
  local open = render("block-open")
  local edits = api.project_get().edits
  local before = T.screen(W, H)
  keys("<C-v>j15lzf")
  local f = paw.folds.list()[1]
  eq({ f.kind, #f.parts, f.from, f.to, f.closed }, { "range", 2, 16, 32, true }, "a closed block of two parts")
  local text = T.screen(W, H)
  local keys_rows = rows_of(text, "Keys", "Bass")
  eq(keys_rows:find("Keys, Bass 5-8", 1, true) ~= nil, true, "one cell named by its parts and bars:\n" .. keys_rows)
  eq(rows_of(text, "Pad", "new part"), rows_of(before, "Pad", "new part"), "Pad shows its clip there as before")
  eq(scene(L.current()):find("Keys, Bass 5-8", 1, true) ~= nil, true, "the scene of the window carries the cell")
  eq(#paw.folds.time_spans(), 0, "no column: the time of the other parts stays")
  eq(render("block-closed") == open, true, "a render with the fold is the same, bit for bit")
  eq(api.project_get().edits, edits, "no edit of the project")

  keys("za")
  eq(rows_of(T.screen(W, H), "Keys", "Bass"), rows_of(before, "Keys", "Bass"), "za opens it: the clips again")
  keys("za")
  keys("znn")
  eq(paw.scope.breadcrumb(), "Song › Keys, Bass 5-8", "znn enters it")
  eq(#paw.folds.blocks(), 0, "open inside it")
  keys("zw")
  eq(rows_of(T.screen(W, H), "Keys", "Bass"):find("Keys, Bass 5-8", 1, true) ~= nil, true, "zw: back, closed as it was")
  keys("zd")
  eq(#paw.folds.list(), 0, "zd deletes it")
  eq(rows_of(T.screen(W, H), "Keys", "Bass"), rows_of(before, "Keys", "Bass"), "the clips are drawn as before")
end)

--- Keys, Bass, Pad and Lead, a grid of one bar, two columns a beat, and a
--- closed block over Bass and Pad in bars 5 to 8, made with the keys. The
--- cursor is on Bass at bar 5, on the block.
local function quartet()
  trio()
  paw.add_part({ name = "Lead" })
  paw.flush()
  api.undo_checkpoint()
  paw.opt.zoom, paw.opt.grid, paw.opt.part_height = 2, 4, 3
  keys("j<C-v>j3lzf")
end

local function on() return api.part_get(paw.cursor.part_id()).name .. " " .. paw.cursor.beat end

test("a closed block is one row for j and k and one step for l and h; an open block is not", function()
  quartet()
  keys("k")
  eq(on(), "Keys 16", "k from the block: the row above it")
  keys("3lj")
  eq(on(), "Bass 28", "j onto the block from bar 8: the cursor keeps its time inside it")
  keys("j")
  eq(on(), "Lead 28", "j past the block: the same time")
  keys("kk3h")
  eq(on(), "Keys 16", "back above the block")
  keys("j")
  eq(on(), "Bass 16", "j onto the block: its first row")
  keys("j")
  eq(on(), "Lead 16", "j again: the row below the block, in one step")
  keys("k")
  eq(on(), "Bass 16", "k back onto the block")
  keys("h")
  eq(on(), "Bass 12", "h: the bar before the block")
  keys("l")
  eq(on(), "Bass 16", "l onto the block")
  keys("l")
  eq(on(), "Bass 32", "l again: the bar after the block, in one step")
  keys("h")
  eq(on(), "Bass 16", "h back onto it")
  keys("k2j")
  eq(on(), "Lead 16", "a count takes the block as one row")

  keys("kza")
  eq(#paw.folds.blocks(), 0, "za opens the block")
  keys("hl")
  eq(on(), "Bass 16", "open: l lands on the first bar of the block")
  keys("l")
  eq(on(), "Bass 20", "and l goes on through it bar by bar")
  keys("kjj")
  eq(on(), "Pad 20", "j and k go through its rows")
end)

test("a closed block is a frame with its name, its bars and the keys; a narrow cell keeps the name", function()
  quartet()
  -- The top edge: the name `Bass, Pad 5-8` and `4 bars`.
  T.expect_screen("block_fold", 100, 30, { rows = { 3, 14 } })
  -- At one column a beat the cell is 16 cells wide: the name stays, the bars go.
  paw.opt.zoom = 1
  local text = table.concat(api.ui_snapshot(100, 30), "\n")
  local edge = text:match("[^\n]*╭▸[^\n]*") or ""
  eq(edge:find("╭▸ Bass, Pad 5-8", 1, true) ~= nil, true, "the name:\n" .. text)
  eq(edge:find("bars", 1, true), nil, "the count is cut first:\n" .. edge)
end)

-- Overviews --------------------------------------------------------------------------------

--- A group Drums of Kick and Snare, each with a clip of 8 bars, and Bass
--- with no clip; three rows a part, the cursor on Kick.
local function drums()
  start()
  local saved = { zoom = paw.opt.zoom, grid = paw.opt.grid }
  T.after(function()
    paw.opt.zoom, paw.opt.grid = saved.zoom, saved.grid
  end)
  paw.opt.zoom, paw.opt.grid, paw.opt.part_height = 1, 4, 3
  paw.ui.views:get("arrange").scroll = 0
  local members = {}
  for i, name in ipairs({ "Kick", "Snare" }) do
    local t = paw.add_part({ name = name })
    local notes = {}
    for beat = 0, 30, 4 do
      notes[#notes + 1] = { pitch = 36 + 2 * i, start = beat + i - 1, length = 1 }
    end
    t:add_clip({ name = name, start = 4 * i, length = 32, notes = notes })
    members[i] = t
  end
  paw.add_part({ name = "Bass" })
  paw.groups.make(members, "Drums")
  paw.flush()
  api.undo_checkpoint()
  paw.cursor.set_part(members[1])
  paw.cursor.set_beat(0)
end

test("a group's row shows where its parts have clips; a folded group lists its members with their notes", function()
  drums()
  T.expect_screen("group_open", 100, 30, { rows = { 2, 13 }, styles = false })
  keys("za")
  T.expect_screen("group_folded", 100, 30, { rows = { 2, 7 }, styles = false })
  paw.opt.part_height = 2
  local text = table.concat(api.ui_snapshot(100, 30), "\n")
  eq(text:find("+2 more", 1, true) ~= nil, true, "two lines: the overview, then how many members:\n" .. text)
end)

--- The attribute bits (`paw_scene::cells`) of each cell in the columns of
--- `text` on the first row from `first_row` of the frame that holds it.
local function attrs_of(frame, text, first_row)
  for y = first_row, #frame.text do
    local row = frame.text[y]
    local at = row:find(text, 1, true)
    at = at and #row:sub(1, at - 1):gsub("[\128-\191]", "") + 1
    if at then
      local out = {}
      local x = 0
      local _, width = text:gsub("[^\128-\191]", "")
      for ch, attrs in frame.cells[y]:gmatch("Cell { ch: '(.-)', fg: .-, bg: .-, attrs: (%d+) }") do
        x = x + 1
        if x >= at and x < at + width then out[#out + 1] = tonumber(attrs) end
      end
      return out
    end
  end
end

test("a closed block fold over a muted clip name draws its edge without the attributes of the clip text", function()
  start()
  local view = paw.ui.views:get("arrange")
  view.kernel_paints = false
  T.after(function() view.kernel_paints = true end)
  local vox, lead = paw.add_part({ name = "Vox" }), paw.add_part({ name = "Lead" })
  paw.add_part({ name = "Pad" })
  for _, part in ipairs({ vox, lead }) do
    part:add_clip({ name = "Chorus", start = 0, length = 16 }).muted = true
  end
  paw.opt.part_height = 3
  paw.flush()
  paw.api.ui_frame_snapshot(100, 20)
  paw.folds.make({ kind = "range", parts = { vox.id, lead.id }, from = 4, to = 12 })
  paw.flush()
  local attrs = attrs_of(paw.api.ui_frame_snapshot(100, 20), "\u{256D}\u{25B8} Vox", 2)
  eq(#attrs > 0, true, "the edge of the block is on the screen")
  for i, attr in ipairs(attrs) do
    eq(attr, 1, "cell " .. i .. " of the edge has the bold of the fold and no italic")
  end
end)
