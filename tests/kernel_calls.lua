local T = ...
local test, eq = T.test, T.eq
local api = paw.api

--- The file whose text the head `pad` of the setup `head` shows on its
--- third line. The head has a hit named `pad` there while the cursor is
--- on its row.
local pad = T.scratch .. "/kernel-calls-pad.txt"

--- Load the extension `name` of the code `code` once in a test.
local function extension(name, code)
  if paw.ext.loaded[name] then return end
  local dir = T.scratch .. "/kernel_calls/" .. name
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/manifest.lua", 'return { version = "1.0.0" }')
  T.write_file(dir .. "/init.lua", code)
  eq(paw.ext.load(dir).ok, true, "the extension " .. name .. " loads")
  T.after(function()
    if paw.ext.loaded[name] then paw.ext.unload(name) end
  end)
end

local function two_parts() return T.start({ parts = { { name = "A" }, { name = "B" } } }) end

local function song()
  return T.start({
    parts = {
      { name = "A", clips = { { name = "one", start = 4, length = 4 }, { name = "two", start = 12, length = 2 } } },
      { name = "B" },
      { name = "C" },
    },
  })
end

--- Show a subproject of one part (Piano, a clip at 0+4) in place under the
--- part B, which plays it in a block at beat 8. The cursor stays on A.
local function in_place(parts)
  local nest = api.nest_add({ name = "Ballad", length = 32 })
  local piano = api.part_add({ name = "Piano", nest = nest })
  api.clip_add(piano, { start = 0, length = 4 })
  api.clip_add(parts[2].id, { nest = nest, start = 8 })
  paw.flush()
  paw.cursor.set_part(parts[2].id)
  T.keys("za")
  paw.cursor.set_part(parts[1].id)
end

--- Enter the subproject Ballad that the part B plays in a block at beat
--- 8: Piano and Cello, each with clips at 0+4 and 8+2, and Hold, which
--- plays the subproject Inner (Deep, a clip at 0+4) at beat 2. At `depth`
--- 2 enter Inner too. The cursor goes to the first part inside.
local function inside(parts, depth)
  local nest = api.nest_add({ name = "Ballad", length = 32 })
  local inner = api.nest_add({ name = "Inner", length = 8 })
  for _, name in ipairs({ "Piano", "Cello" }) do
    local part = api.part_add({ name = name, nest = nest })
    api.clip_add(part, { start = 0, length = 4 })
    api.clip_add(part, { start = 8, length = 2 })
  end
  local hold = api.part_add({ name = "Hold", nest = nest })
  api.clip_add(hold, { nest = inner, start = 2, length = 4 })
  api.clip_add(api.part_add({ name = "Deep", nest = inner }), { start = 0, length = 4 })
  api.clip_add(parts[2].id, { nest = nest, start = 8 })
  paw.flush()
  paw.cursor.set_part(parts[2].id)
  paw.cursor.set_beat(9)
  T.keys("znn")
  if depth == 2 then
    paw.cursor.set_part(hold)
    paw.cursor.set_beat(3)
    T.keys("znn")
  end
  T.keys("gg0")
end

--- What a row of the moves does first, by its word: open the curve lanes
--- of the first part, play the song, show the take lanes, add a sound on
--- a clip lane, show the take lanes of a sound of two takes, close a fold of the parts B and C, or make B and C a bus
--- group, open or folded, or show a subproject in place under B, or add
--- a sound on B, or close a fold of the beats 2 to 10, or close a block
--- of B and C, or enter a subproject that B plays (`inside`), or a
--- subproject inside it (`inner`), or add a sound stretched and shifted
--- in pitch on A, or a modifier on the first clip of A, or freeze A.
local setups = {
  nest = in_place,
  inside = inside,
  inner = function(parts) inside(parts, 2) end,
  lanes = function(parts)
    api.lane_add(parts[1].id, { target = "volume", points = { { 0, -6 }, { 8, 0 } } })
    api.lane_add(parts[1].id, { target = "pan" })
    paw.lanes.open(parts[1].id, true)
  end,
  play = function()
    paw.transport.play()
    T.after(paw.transport.stop)
  end,
  takes = function(parts)
    local clip = api.clip_list(parts[1].id)[1]
    paw.takes.new(clip.id)
    paw.takes.new(clip.id)
    paw.takes.show_lanes(parts[1].id, true)
  end,
  soundtakes = function(parts)
    local wav = T.write_wav(T.scratch .. "/kernel-calls-takes.wav", { 0, 0.5, -0.5, 0 })
    local clip = parts[1]:add_clip({ name = "hum", file = wav, start = 0, length = 2 })
    paw.takes.new(clip.id)
    paw.takes.show_lanes(parts[1].id, true)
  end,
  sources = function(parts)
    local wav = T.write_wav(T.scratch .. "/kernel-calls-hum.wav", { 0, 0.5, -0.5, 0 })
    parts[1]:add_clip({ name = "hum", file = wav, start = 0, length = 2 })
    paw.lanes.open(parts[1].id, true)
  end,
  fold = function(parts)
    paw.cursor.set_part(parts[2].id)
    T.keys("<Esc>Vjzf")
    paw.cursor.set_part(parts[1].id)
  end,
  group = function(parts)
    parts.group = paw.groups.make({ parts[2], parts[3] }, "G")
    paw.cursor.set_part(parts[1].id)
  end,
  folded = function(parts) paw.groups.fold(parts.group, true) end,
  timefold = function() paw.folds.make({ kind = "range", from = 2, to = 10 }) end,
  block = function(parts) paw.folds.make({ kind = "range", parts = { parts[2].id, parts[3].id }, from = 0, to = 16 }) end,
  sound = function(parts)
    local wav = T.write_wav(T.scratch .. "/kernel-calls-hum-b.wav", { 0, 0.5, -0.5, 0 })
    parts[2]:add_clip({ name = "hum", file = wav, start = 0, length = 2 })
  end,
  marks = function(parts)
    local clip = api.clip_list(parts[1].id)[1].id
    paw.view.set_marks("arrange", "lint", {
      marks = {
        { clip = clip, text = "!", style = "DiagnosticError", place = "end" },
        { part = parts[2].id, text = "▌", style = "ExCurrent" },
        { from = 6, style = "SectionEdge", place = "over" },
      },
    })
    T.after(function() paw.view.set_marks("arrange", "lint", nil) end)
  end,
  curve = function(parts)
    api.lane_add(parts[1].id, { target = "volume", points = { { 0, -6 }, { 8, 0 }, { 16, -30 } } })
  end,
  stretched = function(parts)
    local wav = T.write_wav(T.scratch .. "/kernel-calls-slow.wav", { 0, 0.5, -0.5, 0 })
    local clip = parts[1]:add_clip({ name = "slow", file = wav, start = 0, length = 2 })
    paw.stretch.set(clip.id, 1.5)
    paw.stretch.pitch(clip.id, 2)
    T.advance_until(function() return not api.clip_get(clip.id).stretching end, "the stretched sound is made", 60000)
  end,
  modifiers = function(parts)
    local clip = api.clip_list(parts[1].id)[1].id
    api.clip_set(clip, { modifiers = { { kind = "transpose", params = { semitones = 3 } } } })
  end,
  frozen = function(parts)
    paw.freeze.freeze(parts[1], { wait = true })
    T.after(function() paw.freeze.unfreeze(parts[1]) end)
  end,
  kind = function(parts)
    paw.kinds.define("part", "kit", { title = "Kit part", letter = "K" })
    T.after(function() paw.kinds.remove("part", "kit") end)
    paw.part_kinds.set(parts[2], "kit")
  end,
  head = function(parts)
    T.write_file(pad, "one")
    extension(
      "padhead",
      string.format(
        [[local function word()
          local f = io.open(%q)
          local text = f:read("*a")
          f:close()
          return text
        end
        paw.heads.define("pad", {
          stamp = word,
          render = function(ctx)
            ctx:line(0, { "badge", "name" }, { "chips" })
            ctx:line(1, { "meter" }, {})
            ctx:text(1, 2, ctx.width - 2, word(), "PartInfo")
            if ctx.selected then ctx:hit(1, 2, 3, 1, "echo pad", "pad") end
          end,
        })
        paw.kinds.define("part", "pad", { title = "Pad part", letter = "P", head = "pad" })]],
        pad
      )
    )
    paw.part_kinds.set(parts[2], "pad")
  end,
  own = function()
    extension(
      "ownhead",
      [[paw.heads.define("default", { render = function(ctx) ctx:line(0, { "name" }, { "chips" }) end })]]
    )
  end,
}

test("a move of the cursor alone draws its frame with no whole frame of Lua", function()
  local rows = { "j", "k", "w", "b", "G", "gg", "l", "h", "3l", "e", "0", "$", "^" }
  rows[#rows + 1] = { "dd", "j" }
  rows[#rows + 1] = { "ddku", "j" }
  rows[#rows + 1] = { "play", "j" }
  rows[#rows + 1] = { "play", "l" }
  rows[#rows + 1] = { "lanes", "j" }
  rows[#rows + 1] = { "lanes j", "j" }
  rows[#rows + 1] = { "lanes jj", "k" }
  rows[#rows + 1] = { "lanes j", "w" }
  rows[#rows + 1] = { "lanes play j", "j" }
  rows[#rows + 1] = { "takes", "j" }
  rows[#rows + 1] = { "takes j", "j" }
  rows[#rows + 1] = { "takes jjj", "k" }
  rows[#rows + 1] = { "takes j", "w" }
  rows[#rows + 1] = { "takes j", "b" }
  rows[#rows + 1] = { "soundtakes", "j" }
  rows[#rows + 1] = { "soundtakes j", "j" }
  rows[#rows + 1] = { "sources", "j" }
  rows[#rows + 1] = { "sources j", "j" }
  rows[#rows + 1] = { "sources jj", "k" }
  rows[#rows + 1] = { "fold", "j" }
  rows[#rows + 1] = { "fold", "w" }
  rows[#rows + 1] = { "group", "j" }
  rows[#rows + 1] = { "group folded", "j" }
  rows[#rows + 1] = { "group folded", "w" }
  rows[#rows + 1] = { "group folded j", "k" }
  rows[#rows + 1] = { "sound group folded", "j" }
  rows[#rows + 1] = { "sound group folded", "w" }
  rows[#rows + 1] = { "nest", "j" }
  rows[#rows + 1] = { "nest j", "j" }
  rows[#rows + 1] = { "nest jj", "k" }
  rows[#rows + 1] = { "nest jj", "w" }
  rows[#rows + 1] = { "nest jj", "b" }
  rows[#rows + 1] = { "nest jj", "j" }
  rows[#rows + 1] = { "timefold", "j" }
  rows[#rows + 1] = { "timefold", "w" }
  rows[#rows + 1] = { "timefold w", "w" }
  rows[#rows + 1] = { "block", "j" }
  rows[#rows + 1] = { "block j", "w" }
  rows[#rows + 1] = { "block j", "j" }
  rows[#rows + 1] = { "inside", "j" }
  rows[#rows + 1] = { "inside", "w" }
  rows[#rows + 1] = { "inside j", "k" }
  rows[#rows + 1] = { "inside timefold", "w" }
  rows[#rows + 1] = { "inner", "j" }
  rows[#rows + 1] = { "inner", "w" }
  rows[#rows + 1] = { "marks", "j" }
  rows[#rows + 1] = { "marks", "w" }
  rows[#rows + 1] = { "marks play", "j" }
  rows[#rows + 1] = { "curve", "w" }
  rows[#rows + 1] = { "curve", "j" }
  rows[#rows + 1] = { "curve j", "k" }
  rows[#rows + 1] = { "stretched", "j" }
  rows[#rows + 1] = { "stretched", "w" }
  rows[#rows + 1] = { "modifiers", "j" }
  rows[#rows + 1] = { "modifiers", "w" }
  rows[#rows + 1] = { "frozen", "j" }
  rows[#rows + 1] = { "frozen j", "k" }
  rows[#rows + 1] = { "kind", "j" }
  rows[#rows + 1] = { "kind j", "k" }
  rows[#rows + 1] = { "head", "j" }
  rows[#rows + 1] = { "head j", "k" }
  rows[#rows + 1] = { "head j", "j" }
  rows[#rows + 1] = { "head j", "w" }
  rows[#rows + 1] = { "head play j", "j" }
  rows[#rows + 1] = { "own", "j" }
  rows[#rows + 1] = { "own j", "k" }
  for _, row in ipairs(rows) do
    local first, keys = "", row
    if type(row) == "table" then
      first, keys = row[1], row[2]
    end
    local parts = song()
    for word in first:gmatch("%S+") do
      if setups[word] then
        setups[word](parts)
      else
        T.input(word)
      end
    end
    local before = api.ui_frames().moved
    local calls = T.input(keys)
    local what = first .. " " .. keys .. ": no whole frame, one frame of the move"
    eq({ calls.render, api.ui_frames().moved - before }, { 0, 1 }, what)
    if first:match("^in") or first:match("^head") or first:match("^own") then
      eq(calls.key, 0, first .. " " .. keys .. ": the kernel takes the key")
    end
  end
end)

test("a change of the marks of a layer, or of the name of a part of a kind, draws one whole frame", function()
  local changes = {
    marks = function(parts)
      paw.view.set_marks(
        "arrange",
        "lint",
        { marks = { { clip = api.clip_list(parts[1].id)[2].id, text = "?", style = "Error" } } }
      )
    end,
    kind = function(parts) parts[2].name = "Kit" end,
  }
  for _, word in ipairs({ "marks", "kind" }) do
    local parts = song()
    setups[word](parts)
    T.input({})
    local before, renders = api.ui_frames().full, api.kernel_calls().render
    changes[word](parts)
    T.input({})
    eq({ api.kernel_calls().render - renders, api.ui_frames().full - before }, { 1, 1 }, word .. ": one whole frame")
    local win = paw.layout.current()
    eq(paw.ui.instance_of(win).kernel_declined, nil, word .. ": the kernel drew the rows")
  end
end)

test(
  "the screen after a change of how the volume curve or a waveform shows is the frame that Lua draws whole",
  function()
    local changes = {
      glyphs = function() paw.opt.curve_glyphs = "braille" end,
      lanes = function(parts) paw.lanes.open(parts[1].id, true) end,
      graphics = function() paw.opt.graphics = false end,
      pixels = function() paw.opt.graphics = true end,
    }
    local before = {
      glyphs = setups.curve,
      lanes = setups.curve,
      graphics = function(parts)
        setups.soundtakes(parts)
        api.ui_caps_set({ graphics = true, cell = { w = 8, h = 16 }, under = true })
      end,
      pixels = function(parts)
        setups.soundtakes(parts)
        api.ui_caps_set({ graphics = true, cell = { w = 8, h = 16 }, under = true })
        paw.opt.graphics = false
      end,
    }
    local view = paw.ui.views:get("arrange")
    T.after(function()
      view.kernel_paints = true
      api.ui_caps_set({ graphics = false, cell = { w = 0, h = 0 } })
    end)
    for _, word in ipairs({ "glyphs", "lanes", "graphics", "pixels" }) do
      local parts = song()
      before[word](parts)
      T.input({})
      changes[word](parts)
      T.input("l")
      T.input("h")
      local shown = api.ui_screen_snapshot()
      local width, height = api.ui_size()
      view.kernel_paints = false
      local whole = api.ui_frame_snapshot(width, height)
      view.kernel_paints = true
      for row = 1, height do
        eq(shown.text[row], whole.text[row], word .. ", row " .. row)
      end
    end
  end
)

test(
  "the moves after a new stamp of a head of an extension are move frames with the hits of the state of each row",
  function()
    local parts = song()
    setups.head(parts)
    T.input("j")
    T.write_file(pad, "two")
    paw.ui.redraw()
    local before, renders = api.ui_frames().full, api.kernel_calls().render
    T.input({})
    eq({ api.kernel_calls().render - renders, api.ui_frames().full - before }, { 1, 1 }, "one whole frame")
    eq(paw.ui.instance_of(paw.layout.current()).kernel_declined, nil, "the kernel draws the new head")
    local function pad_hits()
      local n = 0
      for _, hit in ipairs(paw.ui.instance_of(paw.layout.current()).head_hits) do
        if hit.name == "pad" then n = n + 1 end
      end
      return n
    end
    eq(pad_hits(), 1, "the head on the row of the cursor has its hit")
    local moved = api.ui_frames().moved
    local calls = T.input("k")
    eq(
      { calls.key, calls.render, api.ui_frames().moved - moved, pad_hits() },
      { 0, 0, 1, 0 },
      "k after it: one move frame, and the hit goes"
    )
    calls = T.input("j")
    eq({ calls.render, pad_hits() }, { 0, 1 }, "j: the hit comes back with no whole frame")
  end
)

--- The cells of the head of each row that a press reaches in the arrange
--- window now: `{ y, x, w, h, name }` each, in order.
local function hits_now()
  local out = {}
  for _, hit in ipairs(paw.ui.instance_of(paw.layout.current()).head_hits) do
    out[#out + 1] = { hit.y, hit.x, hit.w, hit.h, hit.name }
  end
  table.sort(out, function(a, b)
    if a[1] ~= b[1] then return a[1] < b[1] end
    return a[2] < b[2]
  end)
  return out
end

--- The rows of the screen that the loop showed last, other than the rows
--- of the frame that Lua draws whole, and the hits of the heads of the
--- screen, of that frame and of the whole frame that the painter of the
--- kernel draws (the view of Lua gives no hits for a head of a lane).
local function rows_other_than_lua_frame()
  local view = paw.ui.views:get("arrange")
  T.after(function() view.kernel_paints = true end)
  local width, height = api.ui_size()
  local shown, shown_hits = api.ui_screen_snapshot(), hits_now()
  view.kernel_paints = false
  local whole = api.ui_frame_snapshot(width, height)
  local whole_hits = hits_now()
  view.kernel_paints = true
  api.ui_frame_snapshot(width, height)
  local rows = {}
  for row = 1, height do
    if shown.cells[row] ~= whole.cells[row] then rows[#rows + 1] = row end
  end
  return rows, shown_hits, whole_hits, hits_now()
end

--- The rows of the screen that a key changed.
local function rows_changed(before, after)
  local rows = {}
  for row = 1, #after do
    if before[row] ~= after[row] then rows[#rows + 1] = row end
  end
  return rows
end

for _, case in ipairs({
  {
    what = "a piece of an extension, so that the lane heads go through Lua, shows the value of the lane at the cursor",
    setup = function(parts)
      setups.lanes(parts)
      extension(
        "chipspiece",
        [[paw.heads.piece("chips", { width = function() return 2 end, draw = function(ctx, x, y)
            ctx.buf:text(x, y, "ch", "PartInfo")
            return 2
          end })]]
      )
    end,
    first = "j",
    keys = "w",
    changes = true,
  },
  {
    what = "a head of an extension that reads the beat of the cursor",
    setup = function(parts)
      extension(
        "beathead",
        [[paw.heads.define("beat", { render = function(ctx)
            ctx:line(0, { "name" }, {})
            ctx:text(1, 1, ctx.width - 2, string.format("beat %g", paw.cursor.beat), "PartInfo")
          end })
          paw.kinds.define("part", "beat", { title = "Beat part", letter = "B", head = "beat" })]]
      )
      paw.part_kinds.set(parts[1], "beat")
    end,
    first = "",
    keys = "w",
    changes = true,
  },
  {
    what = "a head of an extension that reads the row of the cursor",
    setup = function(parts)
      extension(
        "rowhead",
        [[paw.heads.define("row", { render = function(ctx)
            ctx:line(0, { "name" }, {})
            ctx:text(1, 1, ctx.width - 2, paw.cursor.part_id() == ctx.part.id and "here" or "away", "PartInfo")
          end })
          paw.kinds.define("part", "row", { title = "Row part", letter = "R", head = "row" })]]
      )
      paw.part_kinds.set(parts[1], "row")
      paw.part_kinds.set(parts[2], "row")
    end,
    first = "",
    keys = "j",
    changes = true,
  },
  {
    what = "a head of an extension that reads the level of its part",
    setup = function(parts)
      extension(
        "peakhead",
        [[paw.heads.define("peak", { render = function(ctx)
            ctx:line(0, { "name" }, {})
            ctx:text(1, 1, ctx.width - 2, string.format("peak %.2f", paw.draw.part_peak(ctx.part.id)), "PartInfo")
          end })
          paw.kinds.define("part", "peak", { title = "Peak part", letter = "P", head = "peak" })]]
      )
      paw.part_kinds.set(parts[1], "peak")
    end,
    first = "",
    keys = "j",
  },
}) do
  test("a key that moves the cursor shows what a head reads, as a whole frame does: " .. case.what, function()
    local parts = song()
    case.setup(parts)
    if case.first ~= "" then T.input(case.first) end
    T.input({})
    eq(paw.ui.instance_of(paw.layout.current()).kernel_declined, nil, case.what .. ": the kernel draws the rows")
    local before = api.ui_screen_snapshot().cells
    local calls = T.input(case.keys)
    local rows, shown_hits, whole_hits = rows_other_than_lua_frame()
    eq(rows, {}, case.what .. ": the rows other than the frame that Lua draws whole")
    eq(shown_hits, whole_hits, case.what .. ": the hits of its heads")
    eq(calls.render, 1, case.what .. ": a frame that Lua draws, as the head read what moved")
    if case.changes then
      eq(#rows_changed(before, api.ui_screen_snapshot().cells) > 0, true, case.what .. ": the key changed the screen")
    end
  end)
end

test(
  "the heads of a lane row and of the master show their selected state and its hits after a move, as a whole frame does",
  function()
    for _, case in ipairs({
      { what = "j onto the volume lane", keys = "j", row = "the lane" },
      { what = "j then k, back on the part", keys = "jk", row = "the part" },
      { what = "G then j onto the master", keys = "Gj", row = "the master" },
      { what = "G then j then k, back on the last part", keys = "Gjk", row = "the part" },
    }) do
      local parts = song()
      setups.lanes(parts)
      extension(
        "selectedhead",
        [[local function render(ctx)
        ctx:line(0, { "name" }, {})
        ctx:text(ctx.width - 5, 0, 4, ctx.selected and "SEL" or "off", "PartInfo")
        if ctx.selected then ctx:hit(ctx.width - 5, 0, 3, 1, "echo pad", "pad") end
      end
      paw.heads.define("curve", { render = render })
      paw.heads.define("master", { render = render })
      paw.heads.define("default", { render = render })]]
      )
      T.input({})
      local calls = T.input(case.keys)
      local rows, shown_hits, _, whole_hits = rows_other_than_lua_frame()
      eq(calls.key, 0, case.what .. ": the kernel takes the keys")
      eq(rows, {}, case.what .. ": the rows other than the frame that Lua draws whole")
      eq(shown_hits, whole_hits, case.what .. ": the hits of the heads, as a whole frame of the painter gives them")
      local selected = 0
      for _, line in ipairs(api.ui_screen_snapshot().text) do
        if line:find("SEL", 1, true) then selected = selected + 1 end
      end
      local pads = 0
      for _, hit in ipairs(shown_hits) do
        if hit[5] == "pad" then pads = pads + 1 end
      end
      eq({ selected, pads }, { 1, 1 }, case.what .. ": " .. case.row .. " is the one row in its selected state")
    end
  end
)

--- The steps of a walk in the arrange view, as the user does them: the
--- motions, edits and their undo, a new size of the terminal, a change of
--- the palette, a split of the window and its end, and a fold of parts and
--- its end. A step is keys, or a list of inputs.
local walk_steps = {
  "j",
  "k",
  "3j",
  "2k",
  "w",
  "b",
  "e",
  "l",
  "h",
  "0",
  "$",
  "gg",
  "G",
  "x",
  "u",
  "<C-r>",
  "dd",
  { { kind = "resize", width = 100, height = 30 } },
  { { kind = "resize", width = 120, height = 40 } },
  ":set notermpalette<CR>",
  ":set termpalette<CR>",
  "<C-w>s",
  "<C-w>o",
  "<Esc>Vjzf",
  "zE",
}

--- A song of twelve parts of two lines with clips at many beats, the
--- curve lanes of the first part open, which show their value at the
--- cursor, a head of an extension on the second part and marks of a
--- layer.
local function walk_song()
  local spec = { parts = {}, opts = { part_height = 2 } }
  for i = 1, 12 do
    spec.parts[i] = {
      name = "P" .. i,
      clips = { { name = "a" .. i, start = i % 5, length = 3 }, { name = "b" .. i, start = 8 + i % 3, length = 2 } },
    }
  end
  local parts = T.start(spec)
  local steps = { { 0, -24 }, { 1, -18 }, { 2, -12 }, { 3, -6 }, { 4, 0 }, { 6, -9 }, { 9, -3 }, { 11, -15 } }
  api.lane_add(parts[1].id, { target = "volume", points = steps })
  api.lane_add(parts[1].id, { target = "pan" })
  paw.lanes.open(parts[1].id, true)
  setups.head(parts)
  setups.marks(parts)
  local width, height = api.ui_size()
  T.after(function()
    paw.opt.termpalette = true
    T.input({ { kind = "resize", width = width, height = height } })
  end)
  T.input({ { kind = "resize", width = 120, height = 40 } })
  return parts
end

test("after each step of a walk, the screen and the hits of the heads are those of a whole frame", function()
  for seed = 1, 4 do
    walk_song()
    local state = seed
    local function next_index(n)
      state = (state * 1103515245 + 12345) % 2147483648
      return math.floor(state / 65536) % n + 1
    end
    local walked = {}
    for _ = 1, 16 do
      local inputs = {}
      for _ = 1, next_index(4) do
        local step = walk_steps[next_index(#walk_steps)]
        walked[#walked + 1] = type(step) == "string" and step or (step[1].width .. "x" .. step[1].height)
        inputs[#inputs + 1] = type(step) == "string" and step or step[1]
      end
      T.input(inputs)
      local what = "seed " .. seed .. ", steps " .. table.concat(walked, " ")
      local width, height = api.ui_size()
      local shown, shown_hits = api.ui_screen_snapshot(), hits_now()
      local whole = api.ui_frame_snapshot(width, height)
      for row = 1, height do
        eq(
          shown.cells[row],
          whole.cells[row],
          what .. ", row " .. row .. ":\n" .. shown.text[row] .. "\n" .. whole.text[row]
        )
      end
      eq(shown_hits, hits_now(), what .. ": the hits of the heads")
      paw.ui.redraw()
      T.input({})
    end
  end
end)

test("a move of the cursor alone paints again only the rows that it changes", function()
  for _, case in ipairs({
    { keys = "j", rows = 2, what = "j from the third part to the fourth: their rows" },
    { keys = "w", rows = 3, what = "w on the third part: its row and the curve lanes, which read the beat" },
    { keys = "<F5>", rows = 2, what = "a Lua mapping of j", map = "j" },
  }) do
    local parts = walk_song()
    if case.map then
      paw.keymap.set(case.keys, function() paw.keymap.normal(case.map) end, { mode = "n" })
      T.after(function() paw.keymap.del(case.keys, { mode = "n" }) end)
    end
    paw.cursor.set_part(parts[3].id)
    local function painted(input)
      local before = api.ui_frames().painted
      T.input(input)
      return api.ui_frames().painted - before
    end
    local whole = painted({})
    eq(whole >= 15, true, case.what .. ": a whole frame paints each row")
    local moved = painted(case.keys) - whole
    local width, height = api.ui_size()
    local shown, full = api.ui_screen_snapshot(), api.ui_frame_snapshot(width, height)
    for row = 1, height do
      eq(
        shown.cells[row],
        full.cells[row],
        case.what .. ", row " .. row .. ":\n" .. shown.text[row] .. "\n" .. full.text[row]
      )
    end
    eq(moved, case.rows, case.what)
  end
end)

test("a move drawn on a frame that the last paint of the window did not draw paints each row", function()
  local parts = walk_song()
  paw.cursor.set_part(parts[3].id)
  local width, height = api.ui_size()
  api.ui_frame_snapshot(width, height)
  T.input("j")
  T.keys("j")
  local moved = api.ui_move_snapshot(width, height)
  eq(moved ~= nil, true, "the move is drawn as a move")
  local whole = api.ui_frame_snapshot(width, height)
  for row = 1, height do
    eq(moved.cells[row], whole.cells[row], "row " .. row .. ":\n" .. moved.text[row] .. "\n" .. whole.text[row])
  end
end)

test("a kind of part that is defined or removed between keys asks for a whole frame", function()
  song()
  T.after(function() paw.kinds.remove("part", "kit") end)
  for _, change in ipairs({
    function() paw.kinds.define("part", "kit", { title = "Kit part", letter = "K" }) end,
    function() paw.kinds.remove("part", "kit") end,
  }) do
    T.input({})
    eq(api.ui_whole_asked(), false, "no whole frame is asked for after the frame")
    change()
    eq(api.ui_whole_asked(), true, "the change asks for a whole frame")
  end
end)

--- The entries of `paw._kernel` that `calls` called, by name: what is not
--- a read or a build of the kernel.
local function entries(calls)
  local reads = { refused = true, events = true, rows_built = true, rows_read = true, styles_made = true }
  local called = {}
  for name, n in pairs(calls) do
    if n ~= 0 and not reads[name] and not name:match("_reads$") then called[name] = n end
  end
  return called
end

test("a move in the mixer draws its frame in the kernel with no call into Lua", function()
  for _, row in ipairs({
    { "", "j" },
    { "", "k" },
    { "", "l" },
    { "", "h" },
    { "j", "k" },
    { "l", "j" },
    { "jj", "j" },
    { "play", "j" },
    { "play", "l" },
    { "group", "l" },
  }) do
    local parts = song()
    parts[1]:add_device("eq")
    paw.ui.show("mixer")
    paw.ui.focus("mixer")
    paw.cmd("view.only")
    for word in row[1]:gmatch("%S+") do
      if setups[word] then
        setups[word](parts)
      else
        T.input(word)
      end
    end
    paw.cursor.set_part(parts[1].id)
    T.input({})
    local before = api.ui_frames().moved
    local calls = T.input(row[2])
    eq(
      { entries(calls), api.ui_frames().moved - before },
      { {}, 1 },
      row[1] .. " " .. row[2] .. " in the mixer: no call into Lua, one frame of the move"
    )
  end
end)

--- The mixer alone on the screen, the cursor on its first part (which has
--- an equalizer), and the frame that waits drawn.
local function mixer_song()
  local parts = song()
  parts[1]:add_device("eq")
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  paw.cmd("view.only")
  paw.cursor.set_part(parts[1].id)
  T.input({})
  return parts
end

--- The rows of the screen that the loop showed last, other than the rows
--- of a whole frame drawn now.
local function rows_other_than_a_whole_frame()
  local width, height = api.ui_size()
  local shown = api.ui_screen_snapshot()
  local whole = api.ui_frame_snapshot(width, height)
  local rows = {}
  for row = 1, height do
    if shown.cells[row] ~= whole.cells[row] then rows[#rows + 1] = row end
  end
  return rows
end

test(
  "a move in the mixer goes to the kernel or to Lua by what the screen shows, and the cells are those of a whole frame",
  function()
    for _, row in ipairs({
      { what = "after an edit", before = function() T.input("+") end, kernel = true },
      {
        what = "after a message of the status line",
        before = function() T.input(":lua paw.notify('hi')<CR>") end,
        kernel = true,
      },
      { what = "in visual mode", before = function() T.input("v") end, kernel = false },
      { what = "under the box of K", before = function() T.input("K") end, kernel = false },
      {
        what = "beside another window",
        before = function()
          paw.ui.show("arrange")
          paw.ui.focus("mixer")
          T.input({})
        end,
        kernel = false,
      },
    }) do
      mixer_song()
      row.before()
      local moved = api.ui_frames().moved
      local calls = T.input("j")
      eq(
        { next(entries(calls)) == nil, api.ui_frames().moved - moved },
        row.kernel and { true, 1 } or { false, 0 },
        row.what .. ": j in the " .. (row.kernel and "kernel" or "runtime")
      )
      eq(rows_other_than_a_whole_frame(), {}, row.what .. ": the rows that j drew other than a whole frame")
    end
  end
)

--- Edit in the arrange view, then back to the mixer alone.
local function arrange_edit(keys)
  paw.ui.show("arrange")
  paw.ui.focus("arrange")
  T.input(keys)
  paw.ui.focus("mixer")
  paw.cmd("view.only")
  T.input({})
end

--- An equalizer on the first part, in an undo step of its own.
local function add_equalizer()
  api.undo_checkpoint()
  T.input(":lua paw.cursor.part():add_device('eq')<CR>")
end

test("a move in the mixer after an undo or a redo goes to the kernel", function()
  for _, row in ipairs({
    { what = "u after a volume edit", edit = "+", keys = "u", move = "j" },
    { what = "u after a mute", edit = "m", keys = "u", move = "j" },
    { what = "u after an edit of the arrange view", edit = function() arrange_edit("yyp") end, keys = "u", move = "j" },
    { what = "u after a delete in the arrange view", edit = function() arrange_edit("dd") end, keys = "u", move = "j" },
    { what = "Ctrl-r after u", edit = "+", keys = "u<C-r>", move = "j" },
    { what = "u of two steps", edit = "+-", keys = "2u", move = "j" },
    { what = "u of a device that the cursor is not on", edit = add_equalizer, keys = "u", move = "j" },
    {
      what = "u of the device that the row of the cursor is on",
      edit = function()
        add_equalizer()
        T.input("G")
      end,
      keys = "u",
      move = "k",
    },
  }) do
    mixer_song()
    if type(row.edit) == "function" then
      row.edit()
    else
      T.input(row.edit)
    end
    T.input(row.keys)
    local moved = api.ui_frames().moved
    local calls = T.input(row.move)
    eq(
      { entries(calls), api.ui_frames().moved - moved },
      { {}, 1 },
      row.what .. ": the move draws one kernel frame with no call into Lua"
    )
    eq(rows_other_than_a_whole_frame(), {}, row.what .. ": the rows other than a whole frame")
  end
end)

test("a count with j after an undo in the mixer is a move of the kernel", function()
  mixer_song()
  T.input("+")
  T.input("u")
  local moved = api.ui_frames().moved
  local calls = T.input("2j")
  eq(
    { calls.key, calls.render, calls.render_view, api.ui_frames().moved - moved },
    { 0, 0, 0, 1 },
    "2j after u: no key and no render into Lua, one frame of the move"
  )
end)

test("the mark of the row of the cursor in the mixer is on the row that j moved to", function()
  mixer_song()
  T.input("j")
  local text = api.ui_screen_snapshot().text
  local values, marked
  marked = {}
  for row, line in ipairs(text) do
    if row > 1 and line:find("▌", 1, true) then marked[#marked + 1] = row end
    if line:find("          0.0       0.0       0.0 ", 1, true) == 1 then values = row end
  end
  eq(marked, { values + 1 }, "the mark is on the line under the values, which is the row of the pan")
  eq(text[values + 1]:find("    ▌───┃", 1, true), 1, "the mark is in the first strip")
  eq(text[1]:find("A pan +0.00", 1, true) ~= nil, true, "the title bar names the row")
end)

test("a move in the mixer is not drawn from a frame that another seat, another screen or another mode made", function()
  local width, height = api.ui_size()
  mixer_song()
  paw.seats.open(31, "window")
  T.after(function() paw.seats.close(31, "window") end)
  for _, row in ipairs({
    {
      what = "the frame of the same seat and screen",
      act = function() api.ui_frame_snapshot(width, height) end,
      drawn = true,
    },
    {
      what = "the frame of a seat that went into visual mode since",
      act = function()
        api.ui_frame_snapshot(width, height)
        T.keys("v")
      end,
      drawn = false,
    },
    {
      what = "the frame of another seat",
      act = function()
        api.ui_frame_snapshot(width, height)
        return 31
      end,
      drawn = false,
    },
    {
      what = "a frame that an older whole frame of the screen followed",
      act = function()
        api.ui_frame_snapshot(width, height)
        T.input({})
      end,
      drawn = false,
    },
  }) do
    local seat = row.act()
    local lua_moves = api.kernel_calls().moved
    local moved
    if seat then
      moved = paw.seats.within(seat, function() return api.ui_move_snapshot(width, height) end)
    else
      moved = api.ui_move_snapshot(width, height)
    end
    eq(
      moved ~= nil and api.kernel_calls().moved == lua_moves,
      row.drawn,
      row.what .. ": the kernel draws the move, with no call of the runtime"
    )
    T.keys("<Esc>")
  end
end)

test("a key goes to the seat whose turn it is after Lua entered another seat", function()
  mixer_song()
  paw.seats.open(31, "window")
  T.after(function()
    paw.seats.enter(0)
    paw.seats.close(31, "window")
  end)
  paw.seats.enter(31)
  local calls = T.input("j")
  eq(
    { paw.seats.current, next(entries(calls)) == nil, require("paw.mixer_rows").current().key ~= "volume" },
    { 0, true, true },
    "the key is a move of the first seat in the kernel"
  )
end)

test("a motion of the mixer runs in the kernel and goes where Lua goes", function()
  for _, keys in ipairs({ "jjj", "4j", "kkk", "jjjjjjjjj", "jjl", "jjjjjjll", "lljjjjh", "$k", "3jlk" }) do
    local got = {}
    for _, feed in ipairs({ T.input, T.keys }) do
      local parts = song()
      parts[1]:add_device("eq")
      parts[1]:add_device("delay")
      api.part_set(parts[1].id, "sends", { { target = parts[3].id, level = -6 } })
      paw.ui.show("mixer")
      paw.ui.focus("mixer")
      paw.cmd("view.only")
      paw.cursor.set_part(parts[1].id)
      feed(keys)
      got[#got + 1] = { api.part_get(paw.cursor.part_id(), "name"), require("paw.mixer_rows").current().key }
    end
    eq(got[1], got[2], keys .. " in the mixer through the kernel, then through Lua")
  end
end)

test("j after w past the edge of a subproject keeps the cursor in its scope with no key call", function()
  local parts = song()
  local nest = api.nest_add({ name = "Ballad", length = 8 })
  api.clip_add(api.part_add({ name = "Piano", nest = nest }), { start = 0, length = 12 })
  api.clip_add(api.part_add({ name = "Cello", nest = nest }), { start = 0, length = 12 })
  api.clip_add(parts[2].id, { nest = nest, start = 8 })
  paw.flush()
  paw.cursor.set_part(parts[2].id)
  paw.cursor.set_beat(9)
  T.keys("znn")
  T.keys("gg0")
  local calls = T.input("wwwwj")
  eq(calls.key, 0, "no key went to Lua")
  eq({ paw.cursor.part().name, paw.cursor.tick }, { "Cello", 8 * paw.timegrid.TPQ }, "j keeps the edge of the scope")
end)

test("a key after a message of the arrange view runs in the kernel and leaves the message", function()
  local rows = {
    { what = "an info", say = function() paw.notify("saved") end },
    { what = "an error", say = function() paw.notify("broke", "error") end },
    { what = "a message that a key made", say = function() T.input("dd") end },
  }
  for _, row in ipairs(rows) do
    song()
    row.say()
    local text = paw.ui.message.text
    local calls = T.input("j")
    eq(
      { calls.key, paw.ui.message and paw.ui.message.text },
      { 0, text },
      row.what .. ": no key call, the message stays"
    )
  end
end)

test("the motions of the arrange view run in the kernel with no call of the key", function()
  song()
  local calls = T.input("jkwbGgg")
  eq(calls.key, 0, "no key went to Lua")
  eq(calls.events, 0, "a motion changes no data")
  eq(paw.cursor.part().name, "A", "gg went back to the first part")
end)

--- A song for the graph view: A and B send to the bus R, and the VCA V
--- moves A and B. The graph view shows the project graph alone.
local function graph_song()
  local parts = T.start({ parts = { { name = "A" }, { name = "B" }, { name = "R" } } })
  api.node_set(paw.graph.head(parts[3].id), { role = "bus" })
  parts[1]:send(parts[3], -9)
  parts[2]:send(parts[3], -6)
  paw.vca.make({ parts[1], parts[2] }, "V")
  api.undo_checkpoint()
  paw.cursor.set_part(parts[1].id)
  T.input("<Space>mg")
  T.input({})
  return parts, paw.ui.views:get("graph")
end

test("the motions of the graph view run in the kernel with no call of a key or of its render", function()
  local _, view = graph_song()
  local calls = T.input("jkhlwbGgg")
  eq({ calls.key, calls.render, calls.render_view }, { 0, 0, 0 }, "no key and no render of Lua")
  eq(view:item().name, "A", "gg is the first node")
end)

test("e and ^ of the graph view walk the path in the kernel with no call of a key or of its render", function()
  local parts, view = graph_song()
  view:go(paw.graph.head(parts[3].id))
  local rows = { { "^", "B" }, { "e", "B" } }
  for _, row in ipairs(rows) do
    local calls = T.input(row[1])
    eq({ calls.key, calls.render, calls.render_view }, { 0, 0, 0 }, row[1] .. ": no key and no render of Lua")
    eq(view:item().name, row[2], row[1] .. ": the node that the walk ends on")
  end
end)

--- The screen cell of the first `text` of the screen shown last below its
--- two top rows: its column and row, from 0.
local function graph_cell(text)
  for y, row in ipairs(api.ui_screen_snapshot().text) do
    local x = y > 2 and row:find(text, 1, true)
    if x then return #(row:sub(1, x - 1):gsub("[\128-\191]", "")), y - 1 end
  end
end

test("a click on a card, a send, a row of a VCA and a wire of the graph puts the cursor there with one call", function()
  for _, row in ipairs({
    { "B", function(view) return view:item().name end, "B" },
    { "◇-6.0", function(view) return view:item().kind end, "send" },
    { "◆ V", function(view) return view:item().name end, "V" },
    { "─", function(view) return view:line() ~= nil end, true },
  }) do
    local _, view = graph_song()
    local x, y = graph_cell(row[1])
    local calls = T.input({
      { kind = "down", button = "left", x = x, y = y, mods = "" },
      { kind = "up", button = "left", x = x, y = y, mods = "" },
    })
    eq({ calls.mouse, calls.box_press, row[2](view) }, { 0, 1, row[3] }, "a click on " .. row[1])
  end
end)

--- Close the region from beat `from` to beat `to` with `za` on it, and put
--- the cursor back at beat 0.
local function closed_region(from, to)
  paw.regions.add(from, to - from, "R")
  paw.flush()
  paw.cursor.set_beat(from)
  T.keys("za")
  paw.cursor.set_beat(0)
end

--- The regions Outer (beats 0 to 16), with In A (2 to 8) and In B (10 to
--- 12) inside it, and the fold level that `keys` set.
local function nested_regions(keys)
  return function()
    paw.regions.add(0, 16, "Outer")
    paw.regions.add(2, 6, "In A")
    paw.regions.add(10, 2, "In B")
    paw.flush()
    T.keys(keys)
    paw.cursor.set_beat(0)
  end
end

--- Each row is a view where a row of the arrange view is not one part of
--- the scope, and the keys. The kernel moves the cursor there with no call
--- of the key, to where Lua moves it. The rows of folds also guard the
--- copies of the rules of folds that Lua keeps for the keys that it runs
--- (`paw.cursor.over`, `paw.cursor.stop` and `paw.cursor.move_part`).
local shapes = {
  {
    "a closed group fold",
    function(parts)
      paw.groups.fold(paw.groups.make({ parts[2], parts[3] }, "G"), true)
      paw.flush()
    end,
    "jkwbGgg",
  },
  {
    "open lanes",
    function(parts)
      parts[1]:automate("volume")
      paw.lanes.open(parts[1], true)
    end,
    "jkwbGgg",
  },
  { "a block open in place", in_place, "jkwbGgg" },
  { "the second of two windows", function() T.keys("<C-w>v") end, "jkwbGgg" },
  { "the master after the last row", function() end, "Gjk" },
  {
    "the lane row of a part",
    function(parts)
      parts[2]:automate("volume")
      paw.lanes.open(parts[2], true)
    end,
    "jjjk",
  },
  { "the clip of a part open in place, at its block", in_place, "jjww" },
  { "a closed fold of time", function() paw.folds.make({ kind = "range", from = 2, to = 10 }) end, "jkwbGgg" },
  {
    "a closed fold of time, crossed in one step",
    function() paw.folds.make({ kind = "range", from = 2, to = 10 }) end,
    "ww",
  },
  {
    "a closed block",
    function(parts) paw.folds.make({ kind = "range", parts = { parts[1].id, parts[2].id }, from = 0, to = 16 }) end,
    "jkwbGgg",
  },
  {
    "a closed block, as one row",
    function(parts) paw.folds.make({ kind = "range", parts = { parts[1].id, parts[2].id }, from = 0, to = 16 }) end,
    "j",
  },
  {
    "a closed block, then a row down from its end",
    function(parts) paw.folds.make({ kind = "range", parts = { parts[1].id, parts[2].id }, from = 0, to = 16 }) end,
    "wj",
  },
  {
    "a closed block, from a part outside it",
    function(parts) paw.folds.make({ kind = "range", parts = { parts[2].id, parts[3].id }, from = 0, to = 16 }) end,
    "jkjwb",
  },
  {
    "a closed fold of time, crossed and crossed back",
    function() paw.folds.make({ kind = "range", from = 2, to = 10 }) end,
    "wwb",
  },
  { "a closed region", function() closed_region(2, 10) end, "wwwbb" },
  { "zm with nested regions", nested_regions("zm"), "wwwbbb" },
  { "zm twice with nested regions", nested_regions("zmzm"), "wwb" },
  { "zm twice and zr with nested regions", nested_regions("zmzmzr"), "wwwbbb" },
}
for _, case in ipairs(shapes) do
  test("a motion runs in the kernel and goes where Lua goes: " .. case[1], function()
    local got = {}
    for _, feed in ipairs({ T.input, T.keys }) do
      local parts = song()
      case[2](parts)
      local calls = feed(case[3])
      got[#got + 1] = {
        paw.cursor.part_id() and api.part_get(paw.cursor.part_id(), "name"),
        paw.cursor.tick,
        paw.cursor.lane_id() and "on a lane row" or "on the part",
        feed == T.input and calls.key or 0,
      }
    end
    eq(got[1], got[2], case[3] .. " through the kernel, then through Lua")
  end)
end

--- Each row splits the arrange view above the mixer into three windows
--- (`split`), makes the terminal `h` rows high, types `after`, then checks
--- the keys or the new height `act`: the cursor ends on `want`. With
--- `lua`, Lua runs the keys (`T.keys`), else the kernel. At 20 rows the
--- two windows on the right are too short for the master, and the window
--- on the left is not. At 24 rows each window has a master row.
test("j goes to the master only in a window that gives the master a row", function()
  local layout = require("paw.layout")
  local width, height = api.ui_size()
  local function resize(h) T.input({ { kind = "resize", width = width, height = h } }) end
  local function start()
    resize(height)
    layout.restore({ { layout = layout.default_tree() } })
  end
  T.after(start)
  local split = "<C-w>v<C-w>s"
  local rows = {
    { what = "the short window beside a tall one", h = 20, act = "Gj", want = "C" },
    { what = "the tall window beside two short ones", h = 20, after = "<C-w>h", act = "Gj", want = "master" },
    { what = "a resize that hides the master under the cursor", h = 24, after = "Gj", act = 20, want = "C" },
    { what = "the short window, with the keys of Lua", h = 20, act = "Gj", want = "C", lua = true },
    {
      what = "the short window that shows the mixer now",
      h = 20,
      after = "G:e mixer<CR>",
      act = "l",
      want = "master",
    },
  }
  for _, row in ipairs(rows) do
    song()
    start()
    paw.ui.toggle("mixer")
    T.input("<C-w>k" .. split)
    resize(row.h)
    T.input(row.after or {})
    local calls
    if type(row.act) == "number" then
      eq(paw.cursor.on_master(), true, row.what .. ": the cursor is on the master first")
      resize(row.act)
    elseif row.lua then
      T.keys(row.act)
    else
      calls = T.input(row.act)
    end
    local on = paw.cursor.on_master() and "master" or api.part_get(paw.cursor.part_id(), "name")
    eq(on, row.want, row.what .. ": the row of the cursor")
    if calls then eq(calls.key, 0, row.what .. ": the kernel takes " .. row.act) end
  end
end)

--- What the layout of the arrange view tells of the master is the fact of
--- the seat that draws the frame: a frame of another seat at a height too
--- short for the master changes nothing for the first seat.
test("the master row of a window is the fact of the seat that drew it", function()
  song()
  local window = paw.layout.current().id
  local width = api.ui_size()
  paw.seats.open(31, "window")
  T.after(function() paw.seats.close(31, "window") end)
  local other = paw.seats.within(31, function()
    paw.ui.toggle("mixer")
    api.ui_frame_snapshot(width, 18)
    return require("paw.view_state").row_map(window).master
  end)
  eq(other, nil, "the seat whose frame is too short has no master row")
  eq(require("paw.view_state").row_map(window).master ~= nil, true, "the first seat keeps its master row")
end)

--- Each row is regions and the keys that close some of them. The row map
--- closes the regions that the tree of `paw.regions` closes at the fold
--- level of the window, the outermost of them, with the bars that
--- `paw.folds.bars` counts.
test("the row map closes the regions that the region tree of Lua closes", function()
  local regions = {
    { 0, 32, "Chorus" },
    { 0, 16, "Verse A" },
    { 16, 16, "Verse B" },
    { 4, 4, "Hook" },
    { 4, 4, "Hook 2" },
  }
  for _, case in ipairs({
    { keys = "zm" },
    { keys = "zmzm" },
    { keys = "zmzmzm" },
    { keys = "zmzmzmzr" },
    { keys = "zm", signature = "3/4" },
  }) do
    song()
    if case.signature then T.keys(":timesig " .. case.signature .. "<CR>") end
    for _, r in ipairs(regions) do
      paw.regions.add(r[1], r[2], r[3])
    end
    paw.flush()
    T.keys(case.keys)
    local level = require("paw.view_state").folds(paw.layout.current().id).level
    local want, got = {}, {}
    for _, node in ipairs(paw.regions.walk()) do
      if node.depth == level + 1 then
        local fold = { kind = "region", id = node.region.id }
        want[#want + 1] = {
          node.region.beat,
          node.region.beat + node.region.length,
          node.region.name .. " ▸ " .. paw.folds.bars(fold),
        }
      end
    end
    table.sort(want, function(a, b) return a[1] < b[1] end)
    for i, span in ipairs(paw.folds.time_spans()) do
      got[i] = { span.from, span.to, span.label }
    end
    eq(got, want, case.keys .. (case.signature and (" in " .. case.signature) or ""))
  end
end)

test("a fold of time that holds all the time of the scope is open, as paw.scope.span says", function()
  for _, case in ipairs({ { 0, 16 }, { 0, 8 }, { 4, 20 }, { 0, 20 } }) do
    song()
    paw.scope.enter({ kind = "region", id = paw.regions.add(0, 16, "Verse").id })
    paw.folds.make({ kind = "range", from = case[1], to = case[2] })
    local from, to = paw.scope.span()
    local whole = case[1] <= from and case[2] >= to
    eq(#paw.folds.time_spans(), whole and 0 or 1, ("a fold of %d to %d"):format(case[1], case[2]))
  end
end)

--- The status line shows what the cursor is on after a move that the
--- kernel takes and after a move that Lua takes.
test("the status line names the part and the clip under the cursor after a move", function()
  paw.statusline.setup({ sections = { a = { "mode" }, c = { "cursor" }, x = {}, y = {}, z = {} } })
  T.after(paw.statusline.reset)
  for _, case in ipairs({
    { "w", "A  one", key = 0 },
    { "ww", "A  two", key = 0 },
    { "jj", "C", key = 0 },
    { "4l", "A  one", key = 1 },
  }) do
    song()
    eq(T.input(case[1]).key, case.key, case[1] .. ": the calls of the key")
    local status = T.screen():match("[^\n]*NORMAL[^\n]*"):gsub("%s+$", "")
    eq(status:sub(-#case[2] - 2), "  " .. case[2], case[1] .. ": the status line ends with what the cursor is on")
  end
end)

test("the cursor of the status line is the cursor of the seat whose turn it is", function()
  local glyphs = { rec = "o", play = ">", stop = "x", eighths = { "_" }, ellipsis = "~" }
  local function named()
    local pieces = api.status_format({ value = "cursor" }, glyphs)
    return pieces[1][1] .. (pieces[2] and pieces[2][1] or "")
  end
  local parts = song()
  T.input("w")
  paw.seats.open(31, "window")
  T.after(function() paw.seats.close(31, "window") end)
  local second = paw.seats.within(31, function()
    paw.cursor.set_part(parts[1].id)
    paw.cursor.set_beat(12)
    return named()
  end)
  eq({ second, named() }, { "A  two", "A  one" }, "the second seat, then the first")
end)

test("the row map is built again only when its inputs change", function()
  for _, case in ipairs({
    { "jjkGgg", 0 },
    { "x", 0, before = "w", what = "x on a plain part" },
    { "za", 1, before = "j", setup = in_place, what = "za on a return row" },
    { "x", 1, before = "j8|", setup = in_place, what = "x on a return row open in place" },
  }) do
    local parts = song()
    if case.setup then case.setup(parts) end
    if case.before then T.input(case.before) end
    eq(T.input(case[1]).rows_built, case[2], case.what or case[1])
  end
end)

test("a frame of the arrange view reads the row map as many times with 24 parts as with 4", function()
  local reads = {}
  for _, count in ipairs({ 4, 24 }) do
    local parts = {}
    for i = 1, count do
      parts[i] = { name = "P" .. i, clips = { { start = 0, length = 4 } } }
    end
    T.start({ parts = parts })
    in_place(paw.parts())
    paw.groups.make({ paw.parts()[3], paw.parts()[4] }, "G")
    local before = api.kernel_calls().rows_read
    T.screen(160, 100)
    reads[#reads + 1] = api.kernel_calls().rows_read - before
  end
  eq(reads[2], reads[1], "the reads of the frame with 24 parts, then with 4")
end)

test("a key that the kernel takes moves the cursor as its command does", function()
  local TPQ = paw.timegrid.TPQ
  for _, case in ipairs({
    { "2j", "C", 0 },
    { "jjk", "B", 0 },
    { "w", "A", 4 * TPQ },
    { "2w", "A", 12 * TPQ },
    { "3w", "A", 14 * TPQ },
    { "ww2b", "A", 0 },
    { "G", "C", 0 },
    { "2G", "B", 0 },
    { "Ggg", "A", 0 },
    { "3gg", "C", 0 },
    { "g<Esc>j", "B", 0 },
    { "2<Esc>j", "B", 0 },
  }) do
    local parts = song()
    local calls = T.input(case[1])
    eq(
      { paw.cursor.part().name, paw.cursor.tick, #parts[1]:clips(), calls.key },
      { case[2], case[3], 2, 0 },
      "the keys " .. case[1]
    )
  end
end)

test("a count that waits in the kernel goes to the key that Lua runs", function()
  song()
  local calls = T.input("3l")
  eq({ calls.key, paw.cursor.tick }, { 1, 3 * paw.timegrid.TPQ }, "3l moved three steps of the grid")
end)

test("zl, zh, zi and zo run in the kernel with no call of the key", function()
  song()
  local heard = {}
  local handle = paw.on("view.scrolled", function(scroll) heard[#heard + 1] = scroll.left end)
  T.after(function() paw.off(handle) end)
  eq(paw.opt.zoom, 2, "Lua read the zoom before the keys")
  local calls = T.input("3zlzhzizizo", { one_turn = true })
  eq({ calls.key, heard[#heard], paw.opt.zoom }, { 0, 8, 4 }, "the view scrolled two bars and zoomed in once")
end)

--- What `K` says after `keys`, and the screen with its float.
local function described(keys)
  T.input(keys .. "K")
  local said = { T.hover_text(), api.ui_screen_snapshot().cells }
  T.input("<Esc>")
  return said
end

test(
  "a scroll or a zoom of the arrange view draws in the kernel with no call into Lua, as a whole frame does",
  function()
    local parts = song()
    local default = paw.opt.rulerrows
    paw.ext.load("extensions/sections")
    T.after(function()
      if paw.ext.loaded.sections then paw.ext.unload("sections") end
    end)
    require("sections").add("Intro", 0)
    require("sections").add("Verse", 12)
    local sections = { "bars", "sections", "beats", "regions", "tempo" }
    local view = paw.ui.views:get("arrange")
    local derived = require("paw.derived")
    local busy = derived.busy
    T.after(function() derived.busy = busy end)
    local rows = {}
    for _, ruler in ipairs({ "default", "sections" }) do
      for _, keys in ipairs({ "zl", "zh", "zi", "zo", "3zl", "zlzi" }) do
        rows[#rows + 1] = { keys = keys, ruler = ruler }
      end
    end
    rows[#rows + 1] = { keys = "zl", ruler = "sections", K = "zl" }
    local function play()
      paw.transport.play()
      T.after(paw.transport.stop)
    end
    rows[#rows + 1] = { keys = "zl", ruler = "default", what = "while it plays", follow = false, setup = play }
    rows[#rows + 1] = { keys = "zl", ruler = "default", what = "and the playhead behind", lua = true, setup = play }
    rows[#rows + 1] = {
      keys = "zl",
      ruler = "default",
      what = "and a derived lane to make",
      lua = true,
      derived = true,
      setup = paw.transport.stop,
    }
    rows[#rows + 1] = {
      keys = "zl",
      ruler = "default",
      what = "and a fold",
      lua = true,
      setup = function() paw.folds.make({ kind = "range", from = 20, to = 24 }) end,
    }
    for _, row in ipairs(rows) do
      local what = row.keys .. " with the " .. row.ruler .. " ruler " .. (row.K and "then K" or row.what or "")
      paw.opt.rulerrows = row.ruler == "sections" and sections or default
      paw.opt.follow = row.follow ~= false
      derived.busy = row.derived and function() return true end or busy
      paw.opt.zoom = 2
      paw.cursor.set_part(parts[2].id)
      paw.cursor.set_beat(12)
      view.scroll = 4
      if row.setup then row.setup() end
      T.input({})
      if row.K then
        eq(
          described(row.K),
          described(""),
          what .. ": K after a frame of the kernel says what it says after a whole frame"
        )
      else
        local before = api.ui_frames().moved
        local calls = T.input(row.keys, { one_turn = true })
        eq(
          { calls.render > 0, api.ui_frames().moved - before },
          { row.lua or false, row.lua and 0 or 1 },
          what .. ": a frame of Lua or of the kernel"
        )
        if not row.lua then eq(entries(calls), {}, what .. ": no call into Lua") end
      end
      eq(rows_other_than_lua_frame(), {}, what .. ": the rows other than the frame that Lua draws whole")
    end
  end
)

test("the scroll and zoom keys through the kernel go where the keys of Lua go", function()
  for _, case in ipairs({
    { keys = "3zl", left = 12, zoom = 2 },
    { keys = "zh", left = 0, zoom = 2 },
    { keys = "zizi", left = 0, zoom = 8 },
    { keys = "zozo", from = 0.25, left = 0, zoom = 0.125 },
    { keys = "2zl", signature = "3/4", left = 6, zoom = 2 },
  }) do
    local got = {}
    for _, feed in ipairs({ T.input, T.keys }) do
      song()
      if case.signature then T.keys(":timesig " .. case.signature .. "<CR>") end
      paw.opt.zoom = case.from or 2
      paw.ui.views:get("arrange").scroll = 0
      feed(case.keys)
      got[#got + 1] = { paw.ui.views:get("arrange").scroll, paw.opt.zoom }
    end
    eq(
      got,
      { { case.left, case.zoom }, { case.left, case.zoom } },
      case.keys .. " through the kernel, then through Lua"
    )
  end
end)

test("a listener of key.pre makes each key a call of the key", function()
  song()
  local heard = 0
  local handle = paw.on("key.pre", function() heard = heard + 1 end)
  T.after(function() paw.off(handle) end)
  eq(T.input("jk").key, 2, "one call for each key")
  eq(heard, 2, "the listener heard each key")
end)

test("G, <C-o> and <C-i> walk the jump list in the kernel with no call of the key", function()
  song()
  local calls = T.input("G<C-o>", { one_turn = true })
  eq({ calls.key, paw.cursor.part().name }, { 0, "A" }, "<C-o> went back to where G jumped from")
  eq(T.input("<C-i>").key, 0, "<C-i> runs in the kernel too")
  eq(paw.cursor.part().name, "C", "<C-i> went forward to where G went")
end)

test("<C-o> through the kernel goes where the <C-o> of Lua goes", function()
  for _, case in ipairs({
    { { "jVjzn", "G", "zw", "<C-o>" }, "C", 2, "<C-o> after zw goes back into the scope of B and C" },
    { { "j", "G", "k", "dd", "<C-o>" }, "C", 2, "<C-o> to a part that is gone stays on the part" },
  }) do
    song()
    for _, keys in ipairs(case[1]) do
      T.input(keys)
    end
    eq({ paw.cursor.part().name, #paw.scope.parts() }, { case[2], case[3] }, case[4])
  end
end)

test("a second seat has a jump list of its own", function()
  song()
  T.input("G")
  local before = #paw.keymap.jumps()
  paw.seats.open(31, "window")
  T.after(function() paw.seats.close(31, "window") end)
  eq(#paw.seats.within(31, paw.keymap.jumps), 0, "the new seat starts with no jump")
  paw.seats.within(31, paw.keymap.push_jump)
  eq(#paw.seats.within(31, paw.keymap.jumps), 1, "the jump went on the list of the new seat")
  eq(#paw.keymap.jumps(), before, "and left the list of the instance")
end)

test("a key that waits asks for a whole frame when its hint is due, and keys that ran before ask for none", function()
  paw.keymap.set("<F8>q", function() end, { desc = "Test wait" })
  paw.keymap.set("<F9>", function() end)
  T.after(function()
    paw.keymap.del("<F8>q")
    paw.keymap.del("<F9>")
  end)
  for _, row in ipairs({
    { keys = "g", pending = "g", lists = "First part", what = "g waits in the kernel" },
    { keys = "dd", pending = "", what = "dd ran before its hint was due" },
    { keys = { "y", "l" }, pending = "", what = "yl, typed in two turns, ran before its hint was due" },
    { keys = "<F8>", pending = "<F8>", lists = "Test wait", what = "<F8> waits for a map of Lua" },
    { keys = { "<F8>", "q" }, pending = "", what = "<F8>q, typed in two turns, ran before its hint was due" },
    { keys = "<F9>d", turn = true, pending = "d", lists = "Next part", what = "d after a key of Lua waits in Lua" },
    { keys = "<F9>dd", turn = true, pending = "", what = "dd after a key of Lua ran in Lua before its hint was due" },
  }) do
    song()
    T.input(row.keys, { one_turn = row.turn })
    T.advance(paw.opt.hint_delay)
    T.input({})
    eq({ paw.keymap.pending(), api.ui_whole_asked() }, { row.pending, false }, row.what .. ": the hint is not due yet")
    T.advance(2)
    eq(api.ui_whole_asked(), row.lists ~= nil, row.what .. ": a whole frame asked when the hint is due")
    if row.lists then
      eq(T.screen():find(row.lists, 1, true) ~= nil, true, row.what .. ": the frame lists the keys that can follow")
    end
  end
end)

test("a key after a key of Lua in the same turn goes to Lua", function()
  song()
  T.input("dj", { one_turn = true })
  eq({ #api.part_list(), paw.cursor.part().name, paw.keymap.pending() }, { 1, "C", "" }, "dj deleted A and B")
end)

test("the kernel reads a command line until Enter, then Lua runs its command once", function()
  local t = T.three_clips()
  local b = t:clips()[2]
  b:set_note(2, { start = 1.3 })
  api.undo_checkpoint()
  local runs = 0
  local handle = paw.on("command.pre", function(e)
    if e.command == "quantize" then runs = runs + 1 end
  end)
  T.after(function()
    paw.off(handle)
    paw.keymap.feed("<Esc><Esc>")
    paw.ui.views:get("pianoroll").clip_id = nil
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
  end)
  paw.cursor.set_part(t)
  paw.cursor.set_beat(4)
  T.keys("<CR>")
  local before = #api.undo_tree().states
  T.input(":")
  local typed = T.input("quantize 1/4", { one_turn = true })
  eq({ typed.key, typed.cmdline_changed, runs }, { 0, 0, 0 }, "the kernel read each key of the line")
  eq(require("paw.views.cmdline").state().before, "quantize 1/4", "the line holds what was typed")
  local enter = T.input("<CR>")
  eq({ enter.key, enter.cmdline_enter, runs }, { 0, 1, 1 }, "Enter ran the command once")
  local starts = {}
  for _, n in ipairs(b:notes()) do
    starts[#starts + 1] = n.start
  end
  table.sort(starts)
  eq(starts[2], 1, "the note at 1.3 is on the beat")
  eq(#api.undo_tree().states, before + 1, "the line is one undo step")
end)

test("a key of the command line that the kernel cannot read goes to Lua", function()
  song()
  T.input(":")
  local calls = T.input("5,8", { one_turn = true })
  eq(
    { calls.key, calls.cmdline_changed },
    { 2, 1 },
    "the range went to the preview, then Lua read the keys of the turn"
  )
  local escaped = T.input("<Esc>")
  eq({ escaped.key, require("paw.views.cmdline").state() }, { 1, nil }, "Escape went to Lua and closed the line")
end)

test("the line that the kernel read is run again by @: and by the dot of the command", function()
  local t = T.three_clips()
  local b = t:clips()[2]
  local runs = 0
  local handle = paw.on("command.pre", function(e)
    if e.command == "quantize" then runs = runs + 1 end
  end)
  T.after(function()
    paw.off(handle)
    paw.keymap.feed("<Esc><Esc>")
    paw.ui.views:get("pianoroll").clip_id = nil
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
  end)
  paw.cursor.set_part(t)
  paw.cursor.set_beat(4)
  T.keys("<CR>")
  local function second_note_start() return b:notes()[2].start end
  for _, again in ipairs({ "@:", "." }) do
    b:set_note(2, { start = 1.3 })
    T.input(":")
    T.input("quantize 1/4<CR>")
    local after_line = runs
    b:set_note(2, { start = 1.3 })
    T.input(again)
    eq({ runs - after_line, second_note_start() }, { 1, 1 }, again .. " typed the line again")
  end
end)

test("a range left lit by a start text is put out when the line is cleared", function()
  song()
  T.input("V")
  T.input(":")
  local function lit()
    local s = paw.ex.shown()
    return s ~= nil and (s.from ~= nil or s.parts ~= nil)
  end
  eq(lit(), true, "the range of the selection shows in the views")
  T.input("<C-u>")
  eq(lit(), false, "an empty line lights nothing")
  T.input("<Esc>")
end)

test("a prompt with many candidates gives Lua only the ten in view", function()
  local cmdline = require("paw.views.cmdline")
  local list = {}
  for n = 1, 5000 do
    list[n] = string.format("item%04d", n)
  end
  cmdline.open({ prompt = "pick: ", complete = function() return list end }, function() end)
  T.after(function() T.keys("<Esc>") end)
  T.input("<Tab>")
  local shown = api.cmdline_state()
  eq({ #shown.matches, shown.total, shown.first, shown.chosen }, { 10, 5000, 1, 1 }, "the first candidate is chosen")
  for _ = 1, 14 do
    T.input("<Tab>")
  end
  shown = api.cmdline_state()
  eq(
    { #shown.matches, shown.first, shown.chosen, shown.matches[#shown.matches].text },
    { 10, 6, 15, "item0015" },
    "the window follows the chosen one"
  )
  eq(api.cmdline_text(), "item0015", "the text comes alone")
end)

test("a command defined while the command line is open completes at the next key", function()
  song()
  T.input(":")
  T.after(function()
    paw.commands.specs:remove("zzfresh")
    T.keys("<Esc>")
  end)
  paw.command("zzfresh", function() end, { desc = "A command of this test" })
  T.input("zzfr")
  local shown = api.cmdline_state()
  eq(shown.matches[1] and shown.matches[1].text, "zzfresh", "the kernel completes the new name")
end)

test("a key of the user wins over the key of an extension that loads after it", function()
  local dir = T.scratch .. "/keyorigin"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/init.lua", 'paw.keymap.set("<F8>", function() paw.notify("extension") end)')
  local said
  paw.keymap.set("<F8>", function() said = "user" end)
  T.after(function() paw.keymap.del("<F8>") end)
  eq(paw.ext.load(dir).ok, true, "the extension loaded")
  T.after(function() paw.ext.unload("keyorigin") end)
  song()
  T.input("<F8>")
  eq(said, "user", "the key of the user ran")
end)

test("an edit typed through the kernel's input gives its change events to Lua and makes one undo step", function()
  local part = T.three_clips()
  local calls = T.input("x")
  eq(#part:clips(), 2, "x deleted the clip at the cursor")
  eq(calls.events, 3, "Lua took the change events of the edit")
  T.input("u")
  eq(#part:clips(), 3, "one u undoes it")
end)

test("a key after a click in the same turn goes to Lua", function()
  T.start({ parts = { { name = "A" }, { name = "B" } }, opts = { mouse = true } })
  T.after(function() require("paw.menu").close(0) end)
  T.input({})
  local a = paw.cursor.part()
  local y
  for _, row in ipairs(paw.ui.views:get("arrange").geometry.layout.rows) do
    if row.id == a.id and row.kind == "part" then y = row.y + 1 end
  end
  local right = { kind = "down", button = "right", x = 3, y = y }
  local calls = T.input({ right, { kind = "up", button = "right", x = 3, y = y }, "j" }, { one_turn = true })
  eq({ calls.key, paw.cursor.part().name }, { 1, "A" }, "j went to the menu that the click opened")
  eq(T.screen():find("Bounce to audio", 1, true) ~= nil, true, "the menu of the part is open")
end)

test("a key gives the same counts after an earlier frame of another view with live parts", function()
  for _, case in ipairs({
    {
      "arrange",
      { 0, 0, 1 },
      "the kernel takes both keys: g waits and draws only the live parts, gg draws the move alone",
    },
    { "mixer", { 1, 1, 1 }, "the kernel waits on g, and Lua takes gg in the mixer" },
  }) do
    local view, want, what = case[1], case[2], case[3]
    two_parts()
    paw.ui.focus(view)
    T.input("gg")
    local first = T.input("gg")
    paw.ui.focus(view == "mixer" and "arrange" or "mixer")
    T.input("l")
    two_parts()
    paw.ui.focus(view)
    local again = T.input("gg")
    again.cursor_reads, again.scroll_reads, again.zoom_reads = first.cursor_reads, first.scroll_reads, first.zoom_reads
    eq(
      again,
      first,
      "the counts of the calls of gg in the " .. view .. ": the reads depend on the copy of the view state"
    )
    eq({ first.key, first.render, first.render_live }, want, what)
  end
end)

test("a key typed inside a turn is an error", function()
  two_parts()
  paw.keymap.set("<F9>", function() api.input_keys({ "j" }) end)
  T.after(function() paw.keymap.del("<F9>") end)
  T.expect_error("between turns")
  T.input("<F9>")
  eq(paw.cursor.part().name, "A", "the cursor did not move")
end)

test("a move gives Lua no event with no listener, and one event to a listener of cursor.moved", function()
  local parts = two_parts()
  eq(T.input("j").events, 0, "j with no listener")
  local heard = {}
  local handle = paw.on("cursor.moved", function(place) heard[#heard + 1] = place end)
  T.after(function() paw.off(handle) end)
  local calls = T.input("k")
  eq(calls.events, 1, "k with a listener")
  eq(#heard, 1, "the listener heard the move once")
  eq({ heard[1].part, heard[1].beat, heard[1].seat }, { parts[1].id, 0, 0 }, "where the cursor went")
  paw.off(handle)
  eq(T.input("j").events, 0, "j after the listener went")
end)

--- Each row: what waits for Lua at the end of the turn, the keys, the
--- calls of `close_turn` that they give, and whether the handler heard
--- its event. The collector of Lua has work when the heap left its bounds
--- (a test before made garbage), and a frame that a test drew at another
--- size must be drawn whole again, so each row first moves until a turn needs
--- no call. A connection that watches the state is in tests/frontend.lua.
test("the end of a turn calls Lua only for a listener, an edit hook, a key of Lua or a watched screen", function()
  local rows = {
    { what = "nothing", keys = "jkwb", calls = 0 },
    { what = "a listener of cursor.moved", keys = "j", calls = 1, event = "cursor.moved", heard = true },
    { what = "an edit hook", keys = "dd", calls = 1, event = "edit.after", heard = true },
    { what = "a key that Lua takes", keys = "l", calls = 1 },
    { what = "a connection that watches the scenes", keys = "j", calls = 1, scenes = true },
    { what = "a connection that watched the scenes and stopped", keys = "j", calls = 0, scenes = true, stops = true },
  }
  local handle
  local function stop()
    if handle then paw.off(handle) end
    handle = nil
    paw.remote.methods["scene.unwatch"](77)
  end
  T.after(stop)
  for _, row in ipairs(rows) do
    song()
    for _ = 1, 10 do
      if T.input("jk").close_turn == 0 then break end
    end
    local heard = 0
    if row.event then handle = paw.on(row.event, function() heard = heard + 1 end) end
    if row.scenes then paw.remote.methods["scene.watch"](77, { cell = { 8, 16 } }) end
    if row.stops then paw.remote.methods["scene.unwatch"](77) end
    local calls = T.input(row.keys)
    stop()
    eq({ calls.close_turn, heard > 0 }, { row.calls, row.heard or false }, row.what .. ": " .. row.keys)
  end
end)

test("w and x on the automation lane row that j moved onto in the kernel run the keys of the lane", function()
  local parts = song()
  local lane = parts[1]:automate("volume")
  lane:add(2, -6)
  lane:add(6, 0)
  paw.lanes.open(parts[1], true)
  T.input("jwx")
  eq(
    { paw.cursor.tick / paw.timegrid.TPQ, lane:points()[1][1], #lane:points(), #parts[1]:clips() },
    { 2, 6, 1, 2 },
    "w went to the next point, x took it away and left the clips"
  )
end)

--- `w` is a motion of the kernel in the arrange view: a map of `w` in the
--- scope of the take lane row must win there.
test("a key on the take lane row that j moved onto in the kernel finds the keys of the take lane", function()
  local parts = song()
  paw.takes.new(parts[1]:clips()[1].id)
  paw.takes.show_lanes(parts[1].id, true)
  local ran = 0
  paw.keymap.set("w", function() ran = ran + 1 end, { view = "arrange.take" })
  T.after(function() paw.keymap.del("w", { view = "arrange.take" }) end)
  T.input("jw")
  eq(ran, 1, "w ran the map of the take lane")
end)

test("a scroll that a frame makes reaches its listener at the end of the turn of the frame", function()
  local parts = {}
  for i = 1, 60 do
    parts[i] = { name = "P" .. i }
  end
  T.start({ parts = parts })
  local heard = {}
  local handle = paw.on("view.scrolled", function(scroll) heard[#heard + 1] = scroll.top end)
  T.after(function() paw.off(handle) end)
  T.input("G")
  eq(#heard, 1, "G scrolled the arrange view to the last part")
end)

test("a scroll gives Lua no event with no listener, and one event to a listener of view.scrolled", function()
  two_parts()
  eq(T.input("zl").events, 0, "zl with no listener")
  local heard = {}
  local handle = paw.on("view.scrolled", function(scroll) heard[#heard + 1] = scroll end)
  T.after(function() paw.off(handle) end)
  eq(T.input("zl").events, 1, "zl with a listener")
  eq({ heard[1].view, heard[1].left }, { "arrange", 8 }, "the arrange view scrolled two bars from the start")
end)

test("a zoom of the kernel gives Lua no event when no handler hears the zoom", function()
  two_parts()
  local calls = T.input("zi")
  eq({ calls.key, calls.events, paw.opt.zoom }, { 0, 0, 4 }, "zi zoomed in with no call into Lua")
end)

test("a listener that names the zoom hears a zoom of the kernel until it goes", function()
  two_parts()
  local heard = {}
  local handles = {}
  for _, names in ipairs({ { "ascii" }, { "zoom" } }) do
    handles[names[1]] = paw.on(
      "option.changed",
      function(change) heard[#heard + 1] = names[1] .. " " .. change.name end,
      { names = names }
    )
    T.after(function() paw.off(handles[names[1]]) end)
  end
  local calls = T.input("zi")
  eq({ calls.key, calls.events, heard }, { 0, 1, { "zoom zoom" } }, "one event, to the listener of the zoom")
  paw.off(handles.zoom)
  eq(T.input("zo").events, 0, "no event after the last listener of the zoom went")
end)

test("a listener of option.changed hears a zoom of the kernel as it hears one of Lua", function()
  two_parts()
  local heard = {}
  local handle = paw.on("option.changed", function(change)
    if change.name == "zoom" then heard[#heard + 1] = change end
  end)
  T.after(function() paw.off(handle) end)
  local calls = T.input("zizi", { one_turn = true })
  paw.opt.zoom = 2
  T.settle()
  eq(
    { calls.key, calls.events, heard },
    { 0, 1, { { name = "zoom", value = 8, old = 2 }, { name = "zoom", value = 2, old = 8 } } },
    "one event for the turn of the keys, and one for the write of Lua"
  )
end)

test("selection.changed reaches Lua only when a listener hears it", function()
  two_parts()
  eq(T.input("vjj<Esc>").events, 2, "v j j Esc with no listener of selection.changed: the two changes of the mode")
  local heard = {}
  local handle = paw.on("selection.changed", function(change) heard[#heard + 1] = change end)
  T.after(function() paw.off(handle) end)
  eq(T.input("vk<Esc>").events, 5, "v, k and Esc with a listener: three changes of the set and two of the mode")
  eq({ heard[1].count, heard[1].family, heard[1].view }, { 1, "ranges", "arrange" }, "v opened a set of ranges")
  eq({ heard[3].count, heard[3].family }, { 0, nil }, "Esc closed it")
end)

--- What visual mode left after keys: the mode, the part of the cursor, the
--- rows, the beats and the shape of the primary range, and the marks `<`
--- and `>`.
local function visual_left()
  local sel = paw.selection.get()
  local region = sel and sel.members[sel.primary].region
  local first, last = paw.keymap.auto("<"), paw.keymap.auto(">")
  return {
    mode = paw.keymap.mode,
    part = paw.cursor.part().name,
    rows = region and { region.r0, region.r1, region.c0, region.kind },
    marks = first and { first.beat, last.beat },
  }
end

test("v j j in the arrange view selects the rows of the motion with no call of the key", function()
  song()
  local calls = T.input("vjj")
  eq({ calls.key, visual_left() }, {
    0,
    { mode = "x", part = "C", rows = { 1, 3, 0, "char" } },
  }, "the range covers the rows of A to C")
end)

test("the keys of visual mode select through the kernel what they select through Lua", function()
  local rows = {
    { "vjj", { mode = "x", part = "C", rows = { 1, 3, 0, "char" } } },
    { "Vjjk", { mode = "x", part = "B", rows = { 1, 2, 0, "line" } } },
    { "jv2k", { mode = "x", part = "A", rows = { 1, 2, 0, "char" } } },
    { "vG", { mode = "x", part = "C", rows = { 1, 3, 0, "char" } } },
    { "GvggjV", { mode = "x", part = "B", rows = { 2, 3, 0, "line" } } },
    { "vjjo", { mode = "x", part = "A", rows = { 1, 3, 0, "char" } } },
    { "vjj<Esc>", { mode = "n", part = "C", marks = { 0, 0 } } },
    { "vjvk", { mode = "n", part = "A", marks = { 0, 0 } } },
    { "vj<Esc>kgv", { mode = "x", part = "B", rows = { 1, 2, 0, "char" }, marks = { 0, 0 } } },
    { "wvjw", { mode = "x", part = "B", rows = { 1, 2, 4, "char" } } },
  }
  local runs = {
    { "through Lua", { lua = true } },
    { "one key a turn", {} },
    { "in one turn", { one_turn = true } },
  }
  for _, row in ipairs(rows) do
    local keys, want = row[1], row[2]
    for _, run in ipairs(runs) do
      song()
      local handle = run[2].lua and paw.on("key.pre", function() end)
      local calls = T.input(keys, { one_turn = run[2].one_turn })
      if handle then
        paw.off(handle)
        eq(calls.key, #paw.keymap.parse(keys), keys .. ": a listener of key.pre gives each key to Lua")
      end
      eq(visual_left(), want, keys .. " " .. run[1])
      T.input("<Esc><Esc>")
    end
  end
end)

test("an assignment to paw.keymap.mode changes the mode that the kernel keeps", function()
  song()
  T.input("vj")
  paw.keymap.mode = "n"
  eq({ paw.keymap.mode, paw.selection.get() }, { "n" }, "normal mode, and the selection closed")
  T.input("v")
  eq(paw.keymap.mode, "x", "v in the kernel puts the seat in visual mode again")
end)

test("u after a selection undoes the last edit", function()
  local part = T.three_clips()
  T.input("x")
  T.input("vl<Esc>")
  T.input("u")
  eq(#part:clips(), 3, "u undid the delete")
end)

test("a key that changes the scope gives Lua its event only when a listener of scope.changed exists", function()
  local parts = two_parts()
  local function next_then_up()
    T.input("ggznn")
    return { T.input("]z").events, T.input("zw").events }
  end
  eq(next_then_up(), { 0, 0 }, "]z and zw with no listener")
  local heard = {}
  local handle = paw.on("scope.changed", function(scope) heard[#heard + 1] = scope end)
  T.after(function() paw.off(handle) end)
  eq(next_then_up(), { 1, 1 }, "]z and zw with a listener: one event each")
  eq(heard[2].levels[1].id, parts[2].id, "]z: the window shows the next part")
  eq(#heard[3].levels, 0, "zw: the window shows the song")
end)

test("} pans at once and waits for no key, also when a key of the user starts with it", function()
  local parts = two_parts()
  paw.keymap.set("}x", function() end, { desc = "test: a longer key" })
  T.after(function() paw.keymap.del("}x") end)
  T.input("gg}")
  T.near(parts[1].pan, 0.1, 1e-9, "one } pans at once")
  eq(paw.keymap.pending(), "", "and leaves nothing half typed")
  T.input("}z")
  T.near(parts[1].pan, 0.2, 1e-9, "}z pans again")
  eq(paw.keymap.pending(), "z", "and z waits for the rest of its key")
end)

test("the scope key ]z is no undo step", function()
  local parts = two_parts()
  T.input("gg}znn")
  T.input("]z")
  eq(paw.scope.breadcrumb(), "Song › B", "]z: the window shows the next part")
  T.input("u")
  T.near(parts[1].pan, 0, 1e-9, "one u undoes the pan before it")
end)

test("a move of the cursor is no undo step", function()
  local part = T.three_clips()
  T.input("x")
  T.input("l")
  local beat = paw.cursor.beat
  T.input("u")
  eq(#part:clips(), 3, "u undid the delete, not the move")
  eq(paw.cursor.beat, beat, "and the cursor stayed")
end)

test("j in the arrange view reads the cursor and the scroll of the kernel at most twice each", function()
  two_parts()
  local calls = T.input("j")
  eq(paw.cursor.part().name, "B", "j moved the cursor down one part")
  eq(
    calls.cursor_reads <= 2 and calls.scroll_reads <= 2,
    true,
    ("at most 2 reads each: %d of the cursor, %d of the scroll"):format(calls.cursor_reads, calls.scroll_reads)
  )
end)

test("Lua's copy of the view state sees a change that the kernel made without it", function()
  local rows = {
    { "a change of the kernel", function() end },
    { "then a scroll through the copy", function() paw.ui.views:get("arrange").scroll = 8 end },
  }
  for _, row in ipairs(rows) do
    two_parts()
    local win = paw.layout.current()
    eq(paw.vzoom.part_rows(), nil, row[1] .. ": no zoom")
    api.view_zoom_set(win.id, { part_rows = 5 })
    T.after(function() api.view_zoom_set(win.id, {}) end)
    row[2]()
    eq(paw.vzoom.part_rows(), 5, row[1])
  end
end)

test("dd on a part runs in the kernel with no call into Lua", function()
  local parts = song()
  parts[1]:add_device("delay")
  parts[1].sends = { { target = parts[2].id, level = -6 } }
  api.undo_checkpoint()
  local calls = T.input("dd")
  eq({ calls.key, calls.operator or 0 }, { 0, 0 }, "dd made no call into Lua")
  eq({ #paw.parts(), paw.cursor.part().name }, { 2, "B" }, "A went, and the cursor is on the part after it")
  local reg = paw.keymap.getreg()
  eq({ reg.kind, #reg.parts, reg.parts[1].name, #reg.parts[1].clips }, { "parts", 1, "A", 2 }, "the register holds A")
  eq(paw.messages.last_text.info, "deleted part A", "dd says what it took")
  T.input("u")
  local back = paw.parts()[1]
  eq(
    { #paw.parts(), back.name, #back:clips(), #back:devices(), #back.sends },
    { 3, "A", 2, 1, 1 },
    "one u puts A back with its clips, its device and its send"
  )
end)

test("a key after a command of the kernel in the same turn sees what the command did", function()
  song()
  for _, case in ipairs({
    { "ggdd.", 1, "C", ". deleted the next part too" },
    { "gg2yyP", 5, nil, "2yy filled the register that P pasted" },
    { "ggddk", 2, "B", "k after dd stays on the first part that is left" },
    { "ggjddkj", 2, "C", "k and j after dd move over the parts that are left" },
    { "Gdddd", 1, "A", "the second dd deletes the part that the first left the cursor on" },
  }) do
    T.input(case[1], { one_turn = true })
    eq({ #paw.parts(), case[3] and paw.cursor.part().name }, { case[2], case[3] }, case[1] .. ": " .. case[4])
    T.input("u")
  end
end)

--- The kind of what the register `name` holds, or nil.
local function kind_in(name)
  local value = paw.keymap.getreg(name)
  return value and value.kind
end

test("the commands of the registers run in the kernel with no call of the key", function()
  for _, case in ipairs({
    { keys = "ggqajq@a", part = "C", parts = 3, a = "keys", what = "qa j q @a: the macro moved down again" },
    { keys = "ggdd.", part = "C", parts = 1, unnamed = "parts", what = "dd .: . deleted the next part" },
    { keys = "ggdd.", part = "C", parts = 1, unnamed = "parts", what = "dd . in one turn", one_turn = true },
    { keys = 'gg"add', part = "B", parts = 2, a = "parts", unnamed = "parts", what = '"add: the register a holds A' },
    { keys = 'gg"<Esc>dd', part = "B", parts = 2, unnamed = "parts", what = '" Esc: dd fills no named register' },
  }) do
    song()
    paw.keymap.registers.a, paw.keymap.registers['"'] = nil, nil
    local calls = T.input(case.keys, { one_turn = case.one_turn })
    eq({
      calls.key,
      calls.operator or 0,
      calls.replay or 0,
      paw.cursor.part().name,
      #paw.parts(),
      kind_in("a"),
      kind_in(),
    }, { 0, 0, 0, case.part, case.parts, case.a, case.unnamed }, case.what)
  end
end)

test("a key of Lua goes on from a command of the registers that waits in the kernel", function()
  local layout = paw.layout.capture()
  local said = {}
  paw.command("test.say", function() said[#said + 1] = true end, { desc = "test" })
  T.after(function()
    paw.commands.specs:remove("test.say")
    for _, buf in ipairs(paw.layout.buffers_list()) do
      if buf.type == "textbuf" then paw.layout.buf_delete(buf) end
    end
    paw.layout.restore(layout)
  end)
  local names = function()
    local out = {}
    for i, part in ipairs(paw.parts()) do
      out[i] = part.name
    end
    return table.concat(out, " ")
  end
  for _, case in ipairs({
    {
      before = 'gg"ayyjyy',
      keys = '"aP',
      check = names,
      want = "A A B C",
      what = '"aP pastes a, not the unnamed register',
    },
    {
      before = ":test.say<CR>",
      keys = "@:",
      check = function() return #said end,
      want = 2,
      what = "@: runs the last command again",
    },
    {
      keys = "q:",
      check = function() return paw.textbuf.buf() ~= nil end,
      want = true,
      what = "q: opens the command-line window",
    },
  }) do
    song()
    said = {}
    if case.before then T.input(case.before) end
    T.input(case.keys)
    eq(case.check(), case.want, case.what)
  end
end)

test("a register that Lua names after the kernel took the quote holds what the next command took", function()
  song()
  T.input("gg")
  paw.keymap.registers.a = nil
  T.input('"')
  local listen = paw.on("key.pre", function() end)
  T.after(function() paw.off(listen) end)
  local calls = T.input("add")
  eq({ calls.key, kind_in("a"), #paw.parts() }, { 3, "parts", 2 }, "Lua named a, and dd filled it")
end)

test("one u undoes what one key of the kernel changed", function()
  for _, case in ipairs({
    { before = "ggdd", key = ".", what = "." },
    { before = "gg", key = "@a", macro = "dddd", what = "a macro of two changes" },
  }) do
    song()
    if case.macro then paw.keymap.registers.a = { kind = "keys", keys = case.macro } end
    T.input(case.before)
    local parts = #paw.parts()
    T.input(case.key)
    eq(#paw.parts() < parts, true, case.what .. " deleted")
    T.input("u")
    eq(#paw.parts(), parts, "one u undoes " .. case.what)
  end
end)

test("q says the register that holds the keys of the macro", function()
  song()
  T.input("ggqajq")
  eq({ paw.keymap.registers.a.keys, paw.messages.last_text.info }, { "j", "recorded @a" }, "q says where the keys went")
end)

test("@ with a count that types too many keys says so and types none", function()
  song()
  paw.keymap.registers.a = { kind = "keys", keys = "j" }
  T.input("gg999999@a")
  eq(
    { paw.cursor.part().name, paw.messages.last_text.error },
    { "A", "@a 999999 times types more than 100000 keys: give a smaller count" },
    "the cursor did not move"
  )
end)

test("a macro gives Lua its keys from the first key that the kernel cannot take", function()
  song()
  local ran = 0
  paw.keymap.set("<F8>", function() ran = ran + 1 end, { view = "arrange" })
  T.after(function() paw.keymap.del("<F8>", { view = "arrange" }) end)
  T.input("ggqa<F8>jq")
  eq(paw.keymap.registers.a.keys, "<F8>j", "the macro holds the key of Lua and the key of the kernel")
  local calls = T.input("@a")
  eq({ calls.key, calls.replay, ran, paw.cursor.part().name }, { 0, 1, 2, "C" }, "Lua typed <F8> and j of @a")
end)

test("an operator of an extension runs one time with the region that the kernel found", function()
  song()
  local regions = {}
  paw.keymap.operator("gx", function(sel) regions[#regions + 1] = sel end, { view = "arrange" })
  T.after(function()
    paw.keymap.del("gx", { view = "arrange" })
    paw.keymap.del("gx", { view = "arrange", mode = "x" })
  end)
  local calls = T.input("gxj")
  eq({ calls.key, calls.operator, #regions }, { 0, 1, 1 }, "one call of the operator")
  local span = paw.selection.span(regions[1])
  eq({ span.kind, span.r0, span.r1 }, { "line", 1, 2 }, "j gave the rows of A and B")
end)

test("an operator that waits in the kernel shows as pending", function()
  song()
  T.input("2d")
  eq({ paw.keymap.shown_mode(), paw.keymap.pending() }, { "o", "2d" }, "the mode and the keys that wait")
  eq(T.screen():find("PENDING", 1, true) ~= nil, true, "the status line says PENDING")
  T.input("<Esc><Esc>")
  eq({ paw.keymap.shown_mode(), #paw.parts() }, { "n", 3 }, "Esc dropped the operator")
end)

--- The clips of the part `name`, as `name@start+length` in time order;
--- "-" when there is no such part.
local function clips_of(name)
  local part = paw.part(name)
  if not part then return "-" end
  local out = {}
  for _, clip in ipairs(part:clips()) do
    out[#out + 1] = clip.name .. "@" .. clip.start .. "+" .. clip.length
  end
  return table.concat(out, " ")
end

--- The names of the parts, in order.
local function part_names()
  local out = {}
  for i, part in ipairs(paw.parts()) do
    out[i] = part.name
  end
  return table.concat(out, " ")
end

for _, case in ipairs({
  { before = "w", keys = "x", clips = "two@12+2", said = "deleted the clip one" },
  { before = "w", keys = "dw", clips = "two@12+2", said = "deleted 8 beats" },
  { before = "w", keys = "x", clips = "two@8+2", ripple = "parts", what = "x with ripple pulls what follows" },
  { before = "w", keys = "yw", clips = "one@4+4 two@12+2", said = "yanked 8 beats", no_step = true },
  { before = "w", keys = "cw", clips = "one@4+8 two@12+2", mode = "i", what = "cw leaves a clip to fill" },
  { before = "wcw<Esc><C-w>p", keys = ".", clips = "one@4+8 two@12+2", mode = "i", what = ". after cw changes again" },
  { before = "ggdd", keys = "p", parts = "B A C", said = "pasted 1 part", what = "p after dd puts the part below" },
  { before = "wx", keys = "p", clips = "one@4+4 two@12+2", said = "pasted 4 beats" },
  {
    before = "wx",
    keys = "p",
    clips = "one@4+4 two@12+2",
    ripple = "parts",
    what = "p with ripple pushes what follows",
  },
  { before = "wx", keys = "2p", clips = "one@4+4 one@8+4 two@12+2", said = "pasted 8 beats" },
  { before = "wxp", keys = ".", clips = "one@4+4 one@8+4 two@12+2", what = ". after p goes on after it" },
  { before = "wyw", keys = "P", clips = "one@4+4 two@12+2", said = "pasted 8 beats" },
  { before = 'w"axyy', keys = '"ap', clips = "one@4+4 two@12+2", what = '"ap pastes a, not the parts of yy' },
}) do
  local what = case.what or case.keys
  test("an edit of time in the arrange view runs in the kernel as one undo step: " .. what, function()
    T.start({
      opts = { ripple = case.ripple or "off" },
      parts = {
        { name = "A", clips = { { name = "one", start = 4, length = 4 }, { name = "two", start = 12, length = 2 } } },
        { name = "B" },
        { name = "C" },
      },
    })
    paw.keymap.registers.a, paw.keymap.registers['"'] = nil, nil
    T.input(case.before)
    local before = { clips_of("A"), part_names() }
    paw.messages.last_text.info = nil
    local calls = T.input(case.keys)
    eq(
      { calls.key, calls.operator or 0, calls.replay or 0, paw.keymap.mode },
      { 0, 0, 0, case.mode or "n" },
      what .. ": no call into Lua"
    )
    eq(case.parts and part_names() or clips_of("A"), case.parts or case.clips, what)
    if case.said then eq(paw.messages.last_text.info, case.said, what .. ": the message") end
    if case.mode then T.input("<Esc>") end
    if not case.no_step then
      T.input("u")
      eq({ clips_of("A"), part_names() }, before, what .. ": one u undoes it")
    end
  end)
end

-- The admission of the calls of the kernel into Lua -----------------------------

test("each entry point of paw._kernel has one row in the table of the kernel, with its kind", function()
  local want = {
    startup = "free",
    exit = "free",
    seat = "free",
    seat_open = "free",
    seat_close = "guarded",
    key = "input",
    cmdline_key = "reserved",
    operator = "input",
    replay = "input",
    pick_moved = "guarded",
    cmdline_changed = "input",
    cmdline_enter = "input",
    paste = "input",
    cmdline_paste = "reserved",
    mouse = "input",
    box_press = "input",
    resize = "free",
    focus = "free",
    timer = "guarded",
    close_turn = "guarded",
    modifier_jobs = "free",
    render = "guarded",
    render_live = "guarded",
    moved = "guarded",
    render_view = "guarded",
    surface = "guarded",
    animate = "guarded",
    status = "guarded",
    heap_full = "reserved",
    rpc = "request",
    rpc_closed = "free",
  }
  local rows, functions = {}, {}
  for _, row in ipairs(api.kernel_entries()) do
    rows[row.name] = row.kind
  end
  for name, fn in pairs(paw._kernel) do
    if type(fn) == "function" then functions[name] = rows[name] or "no row" end
  end
  eq(rows, want, "the kind of each row")
  eq(functions, want, "no function without a row, no row without a function")
end)

test("a key that a full Lua heap refuses runs no Lua", function()
  two_parts()
  local heard = 0
  local handle = paw.on("key.pre", function() heard = heard + 1 end)
  local cap = paw.opt.lua_memory
  local held
  T.after(function()
    paw.off(handle)
    held = nil
    collectgarbage("collect")
    paw.opt.lua_memory = cap
  end)
  collectgarbage("collect")
  paw.opt.lua_memory = math.ceil(2 * collectgarbage("count") / 1024) + 12
  held = string.rep("x", paw.opt.lua_memory * 1024 * 1024)
  T.input("j")
  local calls = T.input("j")
  local ran = 0
  for _, row in ipairs(api.kernel_entries()) do
    if row.kind ~= "free" then ran = ran + calls[row.name] end
  end
  eq(
    { ran = ran, heard = heard, refused = calls.refused > 0, held = #held > 0 },
    { ran = 0, heard = 0, refused = true, held = true },
    "no call into Lua but the free ones (the seat), and the key arrived"
  )
end)

--- A song with the clip `riff` (C5 at 0, C3 at 1, or `notes`, four beats
--- from beat 4) open in the piano roll with each row open, after its first
--- frame, with the cursor on C4 at the start of the clip. With `engine`,
--- the part plays a synth. Gives the roll.
local function roll_on_riff(engine, notes, others, controls)
  local parts = {
    {
      name = "Keys",
      clips = {
        {
          name = "riff",
          start = 4,
          length = 4,
          notes = notes or { { pitch = 72, start = 0, length = 1 }, { pitch = 48, start = 1, length = 1 } },
          controls = controls,
        },
      },
    },
  }
  for _, part in ipairs(others or {}) do
    parts[#parts + 1] = part
  end
  T.start({ engine = engine, parts = parts })
  paw.opt.note_grid = "1/4"
  if engine then paw.parts()[1]:add_device("synth", { wave = 0, attack = 0.001, release = 0.02, sustain = 1 }) end
  T.keys(":e roll://riff<CR>")
  T.input("<Esc><Esc>")
  local RW = require("paw.roll_window")
  RW.set_folds(RW.window(), nil)
  local roll = paw.ui.views:get("pianoroll")
  local start = 4 * paw.timegrid.TPQ
  roll.pitch, roll.tick, roll.want = 60, start, start
  return roll
end

test("the motions of the piano roll run in the kernel with no call of the key", function()
  local TPQ = paw.timegrid.TPQ
  for _, case in ipairs({
    { "j", 59, 4, 0 },
    { "llh", 60, 5, 0 },
    { "9l", 60, 8, 0, what = "it stops at the end of the clips" },
    { "<C-d>", 48, 4, 0 },
    { "j", 48, 4, 0, folded = 72, what = "over the folds, to the next row that shows" },
    { "vj", 59, 4, 2, what = "visual mode is Lua's" },
  }) do
    local roll = roll_on_riff()
    if case.folded then
      local RW = require("paw.roll_window")
      RW.set_folds(RW.window(), require("paw.roll_rows").close_all({ [72] = true, [48] = true }))
      roll.pitch = case.folded
    end
    local calls = T.input(case[1])
    eq({ roll.pitch, roll.tick / TPQ, calls.key }, { case[2], case[3], case[4] }, case.what or case[1])
  end
end)

local MOVES = {
  { start = 0.5, type = "cc", number = 1, value = 0.2 },
  { start = 2.5, type = "cc", number = 1, value = 0.5 },
  { start = 1, type = "bend", value = -0.5 },
  { start = 0.75, type = "pressure", value = 0.4 },
  { start = 0, type = "program", program = 5 },
}

test("a motion in a roll that the kernel paints draws a frame of the move alone", function()
  local bass = { { pitch = 60, start = 0, length = 2 }, { pitch = 59, start = 2, length = 2 } }
  for _, case in ipairs({
    { what = "a roll alone" },
    {
      what = "a roll with the notes of another part",
      others = { { name = "Bass", clips = { { start = 4, length = 4, notes = bass } } } },
    },
    { what = "a roll with a lane of a controller", lanes = { { kind = "cc", number = 1 } } },
    {
      what = "a roll with a lane of a controller that has the keys",
      lanes = { { kind = "cc", number = 1 } },
      focus = 1,
      keys = "lh",
    },
    { what = "a roll with the lane of the pitch wheel", lanes = { { kind = "bend" } } },
    { what = "a roll with the lane of the pressure", lanes = { { kind = "pressure" } } },
    { what = "a roll with the lane of the program", lanes = { { kind = "program" } } },
    {
      what = "a roll with what its stack plays and the legend",
      notes = { { pitch = 72, start = 0.25, length = 1 }, { pitch = 48, start = 1.25, length = 1 } },
      stack = {
        { kind = "quantize", params = { grid = 1, strength = 1 } },
        { kind = "velocity", params = { add = 20 } },
      },
    },
    {
      what = "a roll with notes of their own bends",
      notes = { { pitch = 72, start = 0, length = 1 }, { pitch = 48, start = 1, length = 1 } },
      controls = {
        { start = 0.5, type = "bend", value = 0.5, key = 72 },
        { start = 1.5, type = "bend", value = -0.5, key = 48 },
      },
    },
  }) do
    local roll = roll_on_riff(nil, case.notes, case.others, case.controls or (case.lanes and MOVES))
    if case.stack then
      paw.opt.roll_legend = "always"
      api.clip_set(paw.parts()[1]:clips()[1].id, { modifiers = case.stack })
      paw.flush()
      T.settle()
    end
    local win = require("paw.roll_window").window()
    if not case.lanes then eq(#win.lanes.list, 1, case.what .. ": the roll opens with its lane of velocity") end
    eq(#paw.roll_clips.context(), case.others and 2 or 0, case.what .. ": the notes behind it")
    if case.lanes then win.lanes = { list = case.lanes, focus = case.focus or 0, custom = true } end
    T.input("<Esc>jk")
    local before = api.ui_frames().moved
    local keys = case.keys or "jklh"
    local calls = T.input(keys)
    eq(
      { calls.key, calls.render, api.ui_frames().moved - before, roll.pitch },
      { 0, 0, #keys, 60 },
      case.what .. ": a move of the cursor alone for each key"
    )
  end
end)

test("a burst of motions in one turn of the piano roll moves as each key does", function()
  local roll = roll_on_riff()
  local calls = T.input("jjjl", { one_turn = true })
  eq(
    { roll.pitch, roll.tick / paw.timegrid.TPQ, calls.key, calls.rows_built },
    { 57, 5, 0, 0 },
    "three rows and a line"
  )
end)

test("a pitch that a motion of the kernel reaches sounds for 180 ms", function()
  roll_on_riff(true)
  local keys = paw.parts()[1]
  T.advance(2000)
  eq(api.ui_active(), false, "nothing moves before the key")
  eq(T.input("j").key, 0, "the kernel runs j")
  eq(api.ui_active(), true, "the meters move after the key")
  T.until_(function() return T.level(keys) > 0.01 end, "the pitch to sound")
  T.advance(180)
  T.until_(function() return T.level(keys) < 0.005 end, "the pitch to stop")
end)

test("a second motion before the end of the first pitch stops both pitches", function()
  roll_on_riff(true)
  local keys = paw.parts()[1]
  T.input("j")
  T.advance(100)
  T.input("j")
  T.until_(function() return T.level(keys) > 0.01 end, "the pitches to sound")
  T.advance(180)
  T.until_(function() return T.level(keys) < 0.005 end, "both pitches to stop")
end)

--- The motions of the roll from the cursor on `pitch` at `beat` of the
--- clip (wanting `want`): the pitch, the beat and the wanted beat after
--- the keys, whether a pitch sounds, and the calls of `key` on the
--- kernel's path. Each row also runs through Lua (`T.keys`), which must
--- give the same cursor and sound.
for _, row in ipairs({
  { "l", { 60, 1, 1, false } },
  { "h", beat = 2, { 60, 1, 1, false } },
  { "j", { 59, 0, 0, true } },
  { "k", { 61, 0, 0, true } },
  { "3j", { 57, 0, 0, true } },
  { "3l", { 60, 3, 3, false } },
  { "9l", { 60, 4, 9, false }, what = "9l stops at the end of the clips and wants the ninth line" },
  { "h", { 60, 0, -1, false }, what = "h at the start of the clip stays and wants the line before" },
  { "l", beat = 4, { 60, 4, 5, false }, what = "l at the end of the clips stays and wants the next line" },
  { "k", pitch = 127, { 127, 0, 0, false }, what = "k on the top pitch stays and sounds nothing" },
  { "j", pitch = 0, { 0, 0, 0, false }, what = "j on the lowest pitch stays and sounds nothing" },
  { "j", want = 9, beat = 1, { 59, 4, 9, true }, what = "j goes back to the tick that the cursor wants" },
  { "j", folded = 72, { 48, 0, 0, true }, what = "j over the folds goes to the next row that shows" },
  { "2k", folded = 48, { 72, 0, 0, true }, what = "2k over the folds stops at the top row that shows" },
  { "<C-d>", { 48, 0, 0, true } },
  { "2<C-u>", { 84, 0, 0, true } },
  { "3<Esc>j", { 59, 0, 0, true }, what = "Esc drops the count" },
  { "l", grid = "500ms", { 60, 1, 1, false }, calls = 1, what = "l on a grid of seconds, which Lua walks" },
}) do
  local what = row.what or row[1]
  test("a motion of the piano roll moves and sounds the same through Lua and the kernel: " .. what, function()
    local TPQ = paw.timegrid.TPQ
    local function ready()
      local roll = roll_on_riff()
      if row.grid then paw.opt.note_grid = row.grid end
      if row.folded then
        local RW = require("paw.roll_window")
        RW.set_folds(RW.window(), require("paw.roll_rows").close_all({ [72] = true, [48] = true }))
      end
      roll.pitch = row.folded or row.pitch or 60
      roll.tick = (4 + (row.beat or 0)) * TPQ
      roll.want = (4 + (row.want or row.beat or 0)) * TPQ
      T.advance(2000)
      return roll
    end
    local function after(roll) return { roll.pitch, roll.tick / TPQ - 4, roll.want / TPQ - 4, api.ui_active() } end
    local roll = ready()
    T.keys(row[1])
    eq(after(roll), row[2], what .. ": through Lua")
    roll = ready()
    local calls = T.input(row[1])
    eq(after(roll), row[2], what .. ": through the kernel")
    eq(calls.key, row.calls or 0, what .. ": the calls of key")
  end)
end

--- An operator of Lua in the piano roll: it gives its region, its counts
--- and the cursor when it runs, and adds a note at the top pitch, so that
--- `.` does it again.
local function lua_operator(got)
  paw.keymap.operator("gs", function(sel, ctx)
    local region = sel.members[1].region
    local roll = paw.ui.views:get("pianoroll")
    paw.parts()[1]:clips()[1]:add_note({ pitch = 127, start = 0, length = 1 })
    got[#got + 1] = {
      region.kind,
      region.r0,
      region.r1,
      region.c0,
      region.c1,
      ctx.count,
      roll.pitch,
      roll.tick / paw.timegrid.TPQ - 4,
    }
  end, { view = "pianoroll", desc = "Show the region" })
  T.after(function()
    paw.keymap.del("gs", { view = "pianoroll" })
    paw.keymap.del("gs", { mode = "x", view = "pianoroll" })
  end)
end

for _, row in ipairs({
  { "gsj", { { "line", 59, 60, 1, 1, nil, 60, 1 } } },
  { "gs2k", { { "line", 60, 62, 1, 1, 2, 62, 1 } } },
  { "2gsk", { { "line", 60, 62, 1, 1, 2, 62, 1 } } },
  { "gss", { { "line", 60, 60, 1, 1, 1, 60, 1 } } },
  { "gsl", { { "char", 60, 60, 1, 2, nil, 60, 1 } } },
  { "gs2h", { { "char", 60, 60, 0, 1, 2, 60, 0 } } },
  { "gs<C-d>", { { "line", 48, 60, 1, 1, nil, 60, 1 } } },
  { "gsj.", { { "line", 59, 60, 1, 1, nil, 60, 1 }, { "line", 59, 60, 1, 1, nil, 60, 1 } } },
  { "2gss", { { "line", 59, 60, 1, 1, 2, 60, 1 } } },
  { "gsh", {}, beat = 0, what = "gsh at the start of the clip runs nothing" },
}) do
  local what = row.what or row[1]
  test("an operator of Lua in the piano roll gets the region of the kernel: " .. what, function()
    local TPQ = paw.timegrid.TPQ
    local got
    local function ready()
      local roll = roll_on_riff()
      got = {}
      lua_operator(got)
      roll.tick = (4 + (row.beat or 1)) * TPQ
      roll.want = roll.tick
      return roll
    end
    ready()
    T.keys(row[1])
    eq(got, row[2], what .. ": through Lua")
    ready()
    local calls = T.input(row[1])
    eq(got, row[2], what .. ": through the kernel")
    eq({ calls.key, calls.operator or 0, calls.replay or 0 }, row.calls or { 0, #row[2], 0 }, what .. ": the calls")
  end)
end

test("Enter on a clip opens the piano roll with its context and no call of clip_played or clip_list", function()
  T.start({
    parts = {
      {
        name = "Keys",
        clips = { { name = "riff", start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } } },
      },
      {
        name = "Bass",
        clips = { { name = "low", start = 0, length = 8, notes = { { pitch = 36, start = 1, length = 1 } } } },
      },
      {
        name = "Pad",
        clips = { { name = "pad", start = 2, length = 4, notes = { { pitch = 72, start = 0, length = 1 } } } },
      },
    },
    cursor = { part = 1, beat = 0 },
  })
  T.input("<Esc>")
  local counted = { clip_played = 0, clip_list = 0 }
  for name in pairs(counted) do
    local real = api[name]
    api[name] = function(...)
      counted[name] = counted[name] + 1
      return real(...)
    end
    T.after(function() api[name] = real end)
  end
  T.input("<CR>")
  eq(paw.ui.focused, "pianoroll", "Enter opened the roll")
  local behind = {}
  for _, n in ipairs(paw.roll_clips.context()) do
    behind[#behind + 1] = n.pitch .. "@" .. n.start
  end
  eq({ counted.clip_played, counted.clip_list, table.concat(behind, " ") }, { 0, 0, "36@1 72@2" }, "the notes behind")
end)

--- The notes of the roll for the operators: C4 twice, a chord at beat 1,
--- and a note between two lines of the grid.
local LINE = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 2, length = 1 } }

local CHORDS = {
  { pitch = 60, start = 0, length = 2 },
  { pitch = 64, start = 0, length = 1 },
  { pitch = 67, start = 0, length = 0.5 },
  { pitch = 59, start = 2, length = 1 },
  { pitch = 62, start = 2, length = 1 },
  { pitch = 72, start = 3, length = 1 },
}

local ROLL_NOTES = {
  { pitch = 60, start = 0, length = 1 },
  { pitch = 64, start = 0.5, length = 0.5 },
  { pitch = 61, start = 0.75, length = 0.25 },
  { pitch = 59, start = 1, length = 1 },
  { pitch = 62, start = 1, length = 1 },
  { pitch = 60, start = 2, length = 1 },
  { pitch = 48, start = 3, length = 1 },
}

--- What an operator of the roll changed: the notes of the clip, the
--- register, the cursor, the message, the marks `[` and `]`, and where `g;`
--- goes after `gg`.
local function roll_after(roll, register)
  local TPQ = paw.timegrid.TPQ
  local notes = {}
  for _, n in ipairs(paw.parts()[1]:clips()[1]:notes()) do
    notes[#notes + 1] = n.pitch .. "@" .. n.start
  end
  table.sort(notes)
  local reg = paw.keymap.getreg(register)
  local held = {}
  for _, n in ipairs(reg and reg.notes or {}) do
    held[#held + 1] = n.pitch .. "@" .. n.start
  end
  local marks = require("paw.keymap.marks")
  local first, last = marks.auto("["), marks.auto("]")
  local said = paw.messages.last_text.info
  local cursor = { roll.pitch, roll.tick / TPQ, roll.want / TPQ }
  T.keys("ggg;")
  return {
    notes = table.concat(notes, " "),
    register = reg and { reg.kind, reg.shape, reg.top, reg.length, table.concat(held, " ") },
    cursor = cursor,
    said = said,
    marks = { first and first.beat, last and last.beat },
    change = { roll.pitch, roll.tick / TPQ },
  }
end

--- A register of two pieces: C4 at the first beat, and E4 two beats on.
local PIECES = {
  kind = "pieces",
  pieces = {
    {
      beat = 0,
      row = 0,
      value = {
        kind = "notes",
        shape = "char",
        top = 60,
        length = 1,
        notes = { { pitch = 60, start = 0, length = 1 } },
      },
    },
    {
      beat = 2,
      row = 0,
      value = {
        kind = "notes",
        shape = "char",
        top = 64,
        length = 1,
        notes = { { pitch = 64, start = 0, length = 1 } },
      },
    },
  },
}

for _, row in ipairs({
  { "dd" },
  { "3dd" },
  { "dj" },
  { "2dk" },
  { "d2j" },
  { "dl" },
  { "3dl" },
  { "dh", beat = 1 },
  { "dh", what = "at the start of the clip, on nothing", undo = false },
  { "dl", what = "at the end of the clips, on nothing", beat = 4, undo = false },
  { "d<Esc>", what = "Esc after d at the start of the clip", undo = false },
  { "d<Esc>", what = "Esc after d at the end of the clips", beat = 4, undo = false },
  { "2d<Esc>j", what = "Esc drops the operator and its count", undo = false },
  { "cl<Esc>", what = "c, an operator of Lua, on the region of the kernel", undo = true, calls = { 1, 1, 0 } },
  { "c2j<Esc>", undo = true, calls = { 1, 1, 0 } },
  { "d<C-d>" },
  { "yy" },
  { "2yy", pitch = 62, beat = 1 },
  { "yl" },
  { "3yl" },
  { '"add', register = "a" },
  { "ddj.", undo = false },
  { "dd.", undo = false },
  { "dd", what = "on a row with no note", pitch = 70, undo = false },
  { "yy", what = "on a row with no note", pitch = 70, undo = false },
  { "dj", what = "at the lowest pitch", pitch = 0, undo = false },
  { "yy", what = 'yy fills "0', register = "0", undo = false },
  { "qaddq@a", undo = false },
  { '"adw', register = "a", calls = { 1, 0, 0 } },
  { '"ayw', register = "a", undo = false, calls = { 1, 0, 0 } },
  { '"ayw"ap', register = "a", undo = false, calls = { 1, 0, 0 } },
  { "x" },
  { "3x" },
  { "x.", undo = false },
  { "3x.", undo = false },
  { "x", what = "x on a row with no note", pitch = 70, undo = false },
  { "yyp" },
  { "yyP" },
  { "yy3p" },
  { "yy3P" },
  { "yyp.", undo = false },
  { "yyP.", undo = false },
  { '"ayy"ap.', register = "a", undo = false },
  { "y$pp", what = "the paste that goes on from the last paste", undo = false, calls = { 1, 0, 0 } },
  { '"ayy"ap', register = "a" },
  { "yyp", what = "a paste past the end of the clip", pitch = 48, beat = 3 },
  { "p", what = "a paste of a register of pieces", held = PIECES },
  { "p", what = "a paste of an empty register", undo = false },
  { "din" },
  { "din", what = "din on a note in a chord", pitch = 62, beat = 1 },
  { "din", what = "din on an empty row", pitch = 70, undo = false },
  { "2din" },
  { "dan" },
  { "dan", what = "dan on the last note of its voice", pitch = 48, beat = 3 },
  { "yan" },
  { "yan", what = "yan on a note with no note on the way to the next of its voice", notes = LINE },
  { "2yan", pitch = 62, beat = 1 },
  { "din.", undo = false },
  { "yan.", undo = false },
  { "din", what = "din in a clip with no notes", notes = {}, undo = false },
  { "yan", what = "yan in a clip with no notes", notes = {}, undo = false },
  { "din", what = "din on the only note of a clip", notes = { { pitch = 60, start = 0, length = 1 } } },
  { "dan", what = "dan on the only note of a clip", notes = { { pitch = 60, start = 0, length = 1 } } },
  {
    "2din",
    what = "2din on a middle note of notes that start together with different lengths",
    notes = CHORDS,
    pitch = 64,
  },
  {
    "dan",
    what = "dan on a middle note of notes that start together with different lengths",
    notes = CHORDS,
    pitch = 64,
  },
  {
    "yan",
    what = "yan on a middle note of notes that start together with different lengths",
    notes = CHORDS,
    pitch = 64,
  },
  { "dan", what = "dan on the lowest of notes that start together with different lengths", notes = CHORDS, pitch = 60 },
}) do
  local keys = row[1]
  local what = row.what or keys
  test("an operator of the piano roll runs in the kernel as in Lua: " .. what, function()
    local TPQ = paw.timegrid.TPQ
    local function ready()
      local roll = roll_on_riff(false, row.notes or ROLL_NOTES)
      roll.pitch = row.pitch or 60
      roll.tick = (4 + (row.beat or 0)) * TPQ
      roll.want = roll.tick
      paw.keymap.registers.a, paw.keymap.registers['"'], paw.keymap.registers["0"] = nil, nil, nil
      if row.held then paw.keymap.registers['"'] = row.held end
      api.change_set({ kind = "keys", keys = { "h" } })
      paw.messages.last_text.info = nil
      return roll
    end
    local roll = ready()
    T.keys(keys)
    local lua = roll_after(roll, row.register)
    local lua_undo
    if row.undo or (row.undo ~= false and keys:find("[dxpP]")) then
      T.keys("u")
      lua_undo = paw.messages.last_text.info
    end
    roll = ready()
    local before = roll_after(roll).notes
    roll = ready()
    local calls = T.input(keys)
    eq(roll_after(roll, row.register), lua, what .. ": the kernel does what Lua does")
    eq(
      { calls.key, calls.operator or 0, calls.replay or 0 },
      row.calls or { 0, 0, 0 },
      what .. ": the calls of key, operator and replay into Lua"
    )
    if row.undo or (row.undo ~= false and keys:find("[dxpP]")) then
      T.input("u")
      eq(
        { roll_after(roll).notes, paw.messages.last_text.info },
        { before, lua_undo },
        what .. ": one u puts the notes back"
      )
    end
  end)
end

for _, keys in ipairs({ "dd", "din", "x", "yyp", "yyP" }) do
  test("an edit in the piano roll that a clip refuses goes to Lua, which says why: " .. keys, function()
    local roll = roll_on_riff(false, ROLL_NOTES)
    roll.look = "played"
    T.after(function() roll.look = nil end)
    T.expect_error("the roll shows what plays")
    local calls = T.input(keys)
    eq(calls.key, 1, "the one key that Lua takes")
    eq(#paw.parts()[1]:clips()[1]:notes(), #ROLL_NOTES, "no note changed")
  end)
end

test("a delete in the piano roll that an extension refuses goes to Lua, which says why", function()
  roll_on_riff(false, ROLL_NOTES)
  local clips, own = paw.roll_clips, paw.roll_clips.refusal
  clips.refusal = function() return "the score locks riff" end
  T.after(function() clips.refusal = own end)
  T.settle()
  T.expect_error("the score locks riff")
  local calls = T.input("dd")
  eq(calls.key, 1, "the one key that Lua takes")
  eq(#paw.parts()[1]:clips()[1]:notes(), #ROLL_NOTES, "no note went")
end)

test("the key after a message of the piano roll takes the message away with no Lua", function()
  roll_on_riff(false, ROLL_NOTES)
  T.input("z+")
  eq(paw.ui.message.text, "piano roll: 2 rows per key", "z+ says what it did")
  local calls = T.input("l")
  eq({ paw.ui.message, calls.key }, { nil, 0 }, "the kernel takes l and the message away")
end)

for _, row in ipairs({
  { "din", { { pitch = 60, start = 0, length = 1 } }, 60, 0, {} },
  { "2din", CHORDS, 64, 0, { "59@2", "60@0", "62@2", "67@0", "72@3" } },
  { "din", CHORDS, 67, 0, { "59@2", "60@0", "62@2", "64@0", "72@3" } },
  { "3din", CHORDS, 60, 0, { "62@2", "64@0", "67@0" } },
  { "2din", CHORDS, 62, 2, { "59@2", "60@0", "64@0", "67@0" } },
}) do
  local keys, notes, pitch, beat, want = unpack(row)
  test(
    "the notes that "
      .. keys
      .. " takes are the voice of the note under the cursor: "
      .. #notes
      .. " notes, at "
      .. pitch
      .. "@"
      .. beat,
    function()
      local roll = roll_on_riff(false, notes)
      roll.pitch, roll.tick, roll.want = pitch, (4 + beat) * paw.timegrid.TPQ, (4 + beat) * paw.timegrid.TPQ
      local calls = T.input(keys)
      local left = {}
      for _, n in ipairs(paw.parts()[1]:clips()[1]:notes()) do
        left[#left + 1] = n.pitch .. "@" .. n.start
      end
      table.sort(left)
      eq({ calls.key, left }, { 0, want }, "the kernel took " .. keys .. " and the notes of the voice went")
    end
  )
end

local function paste_from_another_clip(feed)
  local RW = require("paw.roll_window")
  roll_on_riff(false, ROLL_NOTES, {
    {
      name = "Bass",
      clips = { { name = "other", start = 4, length = 4, notes = { { pitch = 40, start = 0, length = 1 } } } },
    },
  })
  paw.keymap.registers['"'], paw.keymap.registers["0"] = nil, nil
  T.keys("yy")
  T.keys(":e roll://other<CR>")
  T.input("<Esc><Esc>")
  RW.set_folds(RW.window(), nil)
  local roll = paw.ui.views:get("pianoroll")
  roll.pitch, roll.tick, roll.want = 40, 4 * paw.timegrid.TPQ, 4 * paw.timegrid.TPQ
  local calls = feed("p")
  local notes = {}
  for _, n in ipairs(paw.parts()[2]:clips()[1]:notes()) do
    notes[#notes + 1] = n.pitch .. "@" .. n.start
  end
  table.sort(notes)
  return { notes, #paw.parts()[1]:clips()[1]:notes(), calls }
end

test("p in the roll of one clip puts the notes that yy took in another clip, in the kernel as in Lua", function()
  local lua = paste_from_another_clip(function(keys) T.keys(keys) end)
  local kernel = paste_from_another_clip(function(keys) return T.input(keys) end)
  eq(kernel[3].key, 0, "the kernel took p")
  eq({ kernel[1], kernel[2] }, { lua[1], lua[2] }, "the kernel does what Lua does")
  eq(kernel[1], { "40@0", "40@2" }, "the notes of the first clip came at the pitch of the cursor")
  eq(kernel[2], #ROLL_NOTES, "the first clip keeps its notes")
end)

test("p in the roll of a clip that an extension locks goes to Lua, which says why, and no note comes", function()
  roll_on_riff(false, ROLL_NOTES)
  T.keys("yy")
  local clips, own = paw.roll_clips, paw.roll_clips.refusal
  clips.refusal = function() return "the score locks riff" end
  T.after(function() clips.refusal = own end)
  T.settle()
  T.expect_error("the score locks riff")
  local calls = T.input("p")
  eq({ calls.key, #paw.parts()[1]:clips()[1]:notes() }, { 1, #ROLL_NOTES }, "the one key of Lua, and no note more")
end)

test("the key after a message that the kernel made in the piano roll takes it away with no Lua", function()
  roll_on_riff(false, ROLL_NOTES)
  T.input("yy")
  local said = paw.ui.message
  eq(said and said.text, "yanked 2 notes", "yy says what it did")
  local calls = T.input("l")
  eq({ paw.ui.message, calls.key }, { nil, 0 }, "the kernel takes l and the message away")
end)

test("a message that no view marked stays in the piano roll when a key comes", function()
  roll_on_riff(false, ROLL_NOTES)
  api.message_push("kept by the kernel")
  local calls = T.input("l")
  eq({ paw.ui.message.text, calls.key }, { "kept by the kernel", 0 }, "the kernel takes l and leaves the message")
end)

test("a message of a full Lua heap that is shown again in the piano roll goes at the next key", function()
  roll_on_riff(false, ROLL_NOTES)
  local cap = paw.opt.lua_memory
  local held
  T.after(function()
    held = nil
    collectgarbage("collect")
    paw.opt.lua_memory = cap
  end)
  collectgarbage("collect")
  paw.opt.lua_memory = math.ceil(2 * collectgarbage("count") / 1024) + 12
  held = string.rep("x", paw.opt.lua_memory * 1024 * 1024)
  T.input("j")
  T.input("j")
  local full = paw.ui.message and paw.ui.message.text
  eq(type(full), "string", "a full heap says so, key after key")
  eq(#held > 0, true, "the heap stayed full until here")
  paw.opt.lua_memory = 0
  local calls = T.input("j")
  eq({ paw.ui.message, calls.key }, { nil, 0 }, "the key after the cap went takes the message away")
end)

test("the motions and the edits of normal mode in a text buffer run in the kernel with no call of the key", function()
  song()
  local layout = paw.layout.capture()
  T.after(function()
    for _, buf in ipairs(paw.layout.buffers_list()) do
      if buf.type == "textbuf" then paw.layout.buf_delete(buf) end
    end
    paw.layout.restore(layout)
  end)
  T.keys(":e paw://parts<CR>ggdGione two<CR>three four<Esc>gg0")
  local function now()
    local out = {}
    for i, line in ipairs(paw.textbuf.buf().state.text.lines) do
      out[i] = line.text
    end
    local _, _, _, cursor = paw.textbuf.here()
    return { out, { cursor.row, cursor.col }, paw.ui.message and paw.ui.message.text }
  end
  for _, case in ipairs({
    { "w", { "one two", "three four" }, { 1, 4 } },
    { "e", { "one two", "three four" }, { 1, 6 } },
    { "b", { "one two", "three four" }, { 1, 4 } },
    { "j", { "one two", "three four" }, { 2, 4 } },
    { "k", { "one two", "three four" }, { 1, 4 } },
    { "x", { "one wo", "three four" }, { 1, 4 } },
    { "dd", { "three four" }, { 1, 0 } },
    { "p", { "three four", "one wo" }, { 2, 0 } },
    { "kJ", { "three four one wo" }, { 1, 10 } },
    { "0~", { "Three four one wo" }, { 1, 1 } },
    { "u", { "three four one wo" }, { 1, 0 } },
    { "<C-r>", { "Three four one wo" }, { 1, 1 } },
    { "<C-r>", { "Three four one wo" }, { 1, 1 }, "already at the newest change" },
  }) do
    local calls = T.input(case[1])
    eq({ calls.key, now() }, { 0, { case[2], case[3], case[4] } }, case[1])
  end
end)

test("an edit key of a text buffer runs in the kernel and a listener of textbuf.changed hears it once", function()
  song()
  local layout = paw.layout.capture()
  T.after(function()
    for _, buf in ipairs(paw.layout.buffers_list()) do
      if buf.type == "textbuf" then paw.layout.buf_delete(buf) end
    end
    paw.layout.restore(layout)
  end)
  local heard = {}
  local function run(typed)
    T.keys(":e! paw://parts<CR>ggdGione two<CR>three four<Esc>gg0")
    heard = {}
    local calls = T.input(typed)
    local _, _, _, cursor = paw.textbuf.here()
    return { calls.key, #heard, { cursor.row, cursor.col }, calls.events }
  end
  local typed = { "x", "dd", "J", "yyp", "u" }
  local silent = {}
  for i, keys in ipairs(typed) do
    silent[i] = run(keys)
    eq(
      { silent[i][1], silent[i][2], silent[i][4] },
      { 0, 0, 0 },
      keys .. " with no listener: no event, no key call and no change events for Lua"
    )
  end
  local handle = paw.on("textbuf.changed", function(payload) heard[#heard + 1] = payload.tick end)
  T.after(function() paw.off(handle) end)
  for i, keys in ipairs(typed) do
    local got = run(keys)
    eq(
      { got[1], got[2], got[3] },
      { 0, 1, silent[i][3] },
      keys .. " with a listener: no key call, one event, the same cursor"
    )
    eq(type(heard[1]), "number", keys .. " gives the tick")
  end
end)

--- The notes of the clip of the roll as `pitch@start/velocity`, in order,
--- and the pitch of the cursor.
local function notes_and_cursor(roll)
  local notes = {}
  for _, n in ipairs(paw.parts()[1]:clips()[1]:notes()) do
    notes[#notes + 1] = ("%d@%g/%d"):format(n.pitch, n.start, n.velocity)
  end
  table.sort(notes)
  return { table.concat(notes, " "), roll.pitch }
end

for _, row in ipairs({
  { "+" },
  { "-" },
  { "3+" },
  { "<C-a>" },
  { "2<C-x>" },
  { "}" },
  { "{" },
  { "5}", what = "} with a count stops at the loudest" },
  { "20{", what = "{ with a count stops at the softest" },
  { "+", what = "on a row with no note", pitch = 70 },
  { "+", what = "at the highest pitch", notes = { { pitch = 127, start = 0, length = 1 } }, pitch = 127 },
  { "-", what = "on the second note of a chord", pitch = 62, beat = 1 },
  { "+.", what = ". after + moves the note again" },
  { "}.", what = ". after } makes the note louder again" },
  { "2<C-a>.", what = ". after Ctrl-a with a count" },
  { "99999999999+", what = "+ with a huge count stops at the highest pitch" },
  { "99999999999}", what = "} with a huge count stops at the loudest" },
}) do
  local keys = row[1]
  local what = row.what or keys
  test("a key of the value of a note in the piano roll runs in the kernel as in Lua: " .. what, function()
    local function ready()
      local roll = roll_on_riff(false, row.notes or ROLL_NOTES)
      roll.pitch = row.pitch or 60
      roll.tick = (4 + (row.beat or 0)) * paw.timegrid.TPQ
      roll.want = roll.tick
      api.change_set({ kind = "keys", keys = { "k" } })
      return roll
    end
    local roll = ready()
    local before = notes_and_cursor(roll)
    T.keys(keys)
    local lua = notes_and_cursor(roll)
    roll = ready()
    local calls = T.input(keys)
    eq({ notes_and_cursor(roll), calls.key }, { lua, 0 }, what .. ": the kernel does what Lua does, with no key call")
    if lua[1] ~= before[1] and not keys:find(".", 1, true) then
      T.input("u")
      eq(notes_and_cursor(roll)[1], before[1], what .. ": one u puts the note back")
    end
  end)
end

--- Each row: the keys before, the keys of the undo tree, the parts left,
--- and what the message says. `added` makes a step with no key and no
--- label first.
for _, case in ipairs({
  { "ggdd", "u", 3, "undid removed the part A" },
  { "ggdddd", "2u", 3, "undid removed the part B, removed the part A" },
  { "ggddu", "<C-r>", 2, "redid removed the part A" },
  { "999u", "u", 0, "nothing to undo" },
  { "ggddu", "3<C-r>", 2, "redid removed the part A" },
  { "", "u", 3, "undid added the part D", added = true },
}) do
  test("u and Ctrl-r run in the kernel and say what they moved: " .. case[1] .. " then " .. case[2], function()
    song()
    api.undo_checkpoint()
    if case.added then
      paw.add_part({ name = "D" })
      api.undo_checkpoint()
    end
    T.input(case[1])
    local calls = T.input(case[2])
    local said = paw.ui.message or {}
    eq(
      { #paw.parts(), calls.key, said.text, said.level },
      { case[3], 0, case[4], "info" },
      case[1] .. " then " .. case[2]
    )
  end)
end

test("u in the kernel puts the cursor where u in Lua puts it", function()
  local function after(run)
    song()
    api.undo_checkpoint()
    T.input("jddG")
    run("u")
    return { #paw.parts(), paw.cursor.index(), paw.cursor.tick, paw.keymap.mode }
  end
  eq(after(T.input), after(T.keys), "the parts, the cursor and the mode after u")
end)

--- Each row: the event that a handler listens for, the keys before, and
--- the key that goes to Lua.
for _, case in ipairs({
  { "undo", "ggdd", "u" },
  { "redo", "ggddu", "<C-r>" },
  { "*", "ggdd", "u" },
}) do
  test("u and Ctrl-r go to Lua while a handler listens: " .. case[1], function()
    song()
    T.input(case[2])
    local heard = 0
    local handle = paw.on(case[1], function() heard = heard + 1 end)
    local calls = T.input(case[3])
    paw.off(handle)
    eq({ calls.key, heard > 0 }, { 1, true }, "a handler of " .. case[1] .. " hears " .. case[3])
  end)
end

--- What d and y of visual mode leave: the project, the registers, the
--- message, the cursor and the mode.
local function visual_operated()
  local said = paw.ui.message
  local marks = require("paw.keymap.marks")
  local label
  for _, state in ipairs(api.undo_tree().states) do
    if state.id == api.undo_current() then label = state.label end
  end
  local function without_inputs(value)
    if type(value) ~= "table" then return value end
    local out = {}
    for key, item in pairs(value) do
      out[key] = key ~= "inputs" and without_inputs(item) or nil
    end
    return out
  end
  local function beat_of(name)
    local mark = marks.auto(name)
    return mark and mark.beat
  end
  return {
    label = label,
    steps = #api.undo_tree().states,
    change = api.change_get(),
    marks = { beat_of("<"), beat_of(">"), beat_of("["), beat_of("]") },
    project = T.fixture_text(),
    registers = without_inputs({ paw.keymap.getreg(nil), paw.keymap.getreg("a"), paw.keymap.getreg("0") }),
    message = said and { said.text, said.level },
    cursor = { paw.cursor.index(), paw.cursor.tick },
    mode = paw.keymap.mode,
  }
end

local function without_cursor(text) return (text:gsub("\n%s*cursor[^\n]*", "")) end

--- A project of the song and no register.
local function visual_song(grid)
  song()
  paw.opt.grid, paw.opt.zoom = grid or paw.opt.grid, 2
  for name in pairs(api.register_all()) do
    api.register_put(name, nil)
  end
  api.undo_checkpoint()
end

--- Each row: the keys, and the key calls of the kernel (0 when it runs the
--- operator, 1 when Lua does more and takes the operator key). Lua types
--- the keys before a dot and the dot in two calls, as the kernel's turns
--- do: one call would join both changes in one undo step.
local function derived_clip_on_b()
  local parts = paw.parts()
  local source = parts[1]:clips()[1]
  local clip =
    parts[2]:add_clip({ name = "sung", start = 4, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.producers.define(
    "p",
    { tier = "kernel", run = function() return { notes = { { pitch = 62, start = 0, length = 1 } } } end }
  )
  T.after(function() paw.producers.remove("p") end)
  paw.takes.derive(clip, "p", nil, { from = source.id, seed = 1, name = "s1" })
  T.settle()
  local s1 = api.clip_get(clip.id).takes.list[2]
  api.clip_takes_set(
    clip.id,
    { active = 2, list = { { name = "sung", from = 1 }, { name = "s1", provenance = s1.provenance, from = 2 } } }
  )
  api.undo_checkpoint()
end

local function folded_group()
  local parts = paw.parts()
  paw.groups.fold(paw.groups.make({ parts[2], parts[3] }, "G"), true)
  api.undo_checkpoint()
end

local visual_rows = {
  { "vd", 0 },
  { "vjd", 0 },
  { "vjjd", 0 },
  { "jvkd", 0 },
  { "jjvkkd", 0 },
  { "Vd", 0 },
  { "Vjd", 0 },
  { "jVkd", 0 },
  { "Vjjd", 0 },
  { "vy", 0 },
  { "vjy", 0 },
  { "Vy", 0 },
  { "Vjjy", 0 },
  { 'vj"ad', 0 },
  { 'Vj"ay', 0 },
  { 'vjj"ay', 0 },
  { "vj2d", 0 },
  { "V2y", 0 },
  { 'Vj"a3d', 0 },
  { "wvbd", 0 },
  { "vwd", 1 },
  { "vjc", 1, undo = false },
  { "v<C-v>d", 1 },
  {
    "vjd.",
    0,
    name = "that changes nothing keeps the change before",
    setup = function() api.change_set({ kind = "keys", keys = { "d", "d" } }) end,
  },
  { "vjd.", 1, name = "with no change to repeat" },
  { "Vjd.", 1 },
  { "jVd.", 1 },
  { 'Vj"ad.', 1 },
  { "Vjdu.", 1, name = "after an undo" },
  { "Vjy.", 1, name = "with no change to repeat" },
  { "Vjy.", 0, name = "after a change", setup = function() api.change_set({ kind = "keys", keys = { "d", "d" } }) end },
  { "Vj<Esc>.", 0, name = "after Esc", setup = function() api.change_set({ kind = "keys", keys = { "d", "d" } }) end },
  { "Vjd2.", 1 },
  { "jjVd", 0 },
  { "jjVy", 0 },
  { "jjvd", 0 },
  { "vjjjd", 0 },
  { "Vjjjd", 0 },
  { "vjjd", 0, name = "over a derived take", setup = derived_clip_on_b },
  { "Vjd", 0, name = "over a derived take", setup = derived_clip_on_b },
  { "Vjjd", 0, name = "over a folded group", setup = folded_group },
  { "vjjd", 0, name = "over a folded group", setup = folded_group },
  { "vd", 0, name = "in a clip", setup = function() paw.cursor.set_beat(5) end },
  { "vjd", 0, name = "at the end of a clip", setup = function() paw.cursor.set_beat(7.9) end },
  { "vzid", 1, grid = "auto" },
  { "vzod", 1, grid = "auto" },
  { "vjzid", 1, grid = "auto" },
}

for _, row in ipairs(visual_rows) do
  local keys, calls_want = row[1], row[2]
  test(
    "d and y of visual mode run in the kernel as in Lua: " .. keys .. (row.name and (" " .. row.name) or ""),
    function()
      local grid = paw.opt.grid
      T.after(function()
        paw.opt.grid, paw.opt.zoom = grid, 2
      end)
      visual_song(row.grid)
      if row.setup then row.setup() end
      local before = without_cursor(T.fixture_text())
      local dot = keys:find(".", 1, true)
      if dot then
        T.keys(keys:sub(1, dot - 1))
        T.keys(keys:sub(dot))
      else
        T.keys(keys)
      end
      local lua = visual_operated()
      T.keys("<Esc>")
      visual_song(row.grid)
      if row.setup then row.setup() end
      local calls = T.input(keys)
      local kernel = visual_operated()
      eq({ kernel, calls.key }, { lua, calls_want }, keys .. ": the kernel does what Lua does, with its key calls")
      if row.undo ~= false and without_cursor(kernel.project) ~= before and not keys:find(".", 1, true) then
        T.input("u")
        eq(without_cursor(T.fixture_text()), before, keys .. ": one u puts the project back")
      end
    end
  )
end

for _, event in ipairs({ "selection.changed", "mode.changed" }) do
  test("d and y of visual mode give a listener of " .. event .. " the events that Lua gives it", function()
    for _, keys in ipairs({ "Vjd", "vjy", 'vj"ad' }) do
      local function heard_after(run)
        visual_song()
        local heard = {}
        local handle = paw.on(
          event,
          function(e) heard[#heard + 1] = e.old and (e.old .. ">" .. e.mode) or tostring(e.count) end
        )
        T.settle()
        run(keys)
        T.settle()
        paw.off(handle)
        return { visual_operated(), heard }
      end
      local function through_lua(typed)
        local handle = paw.on("key.pre", function() end)
        T.input(typed)
        paw.off(handle)
      end
      eq(heard_after(T.input), heard_after(through_lua), keys .. ": the events of " .. event)
    end
  end)
end

test("d of visual mode in one turn leaves the project and the registers that Lua leaves", function()
  for _, keys in ipairs({ "Vjd", "vjd", 'Vj"ay' }) do
    visual_song()
    T.keys(keys)
    local plain = visual_operated()
    visual_song()
    local burst = T.input(keys, { one_turn = true })
    eq({ visual_operated(), burst.key }, { plain, 0 }, keys .. ": one turn, the same project and registers")
  end
end)

test("T.fresh forgets the change that . does again", function()
  api.change_set({ kind = "keys", keys = { "d", "d" } })
  T.fresh()
  eq(api.change_get(), nil, "no change to repeat in a new test")
end)

test("T.start leaves no change for . after a key went to a menu", function()
  two_parts()
  paw.opt.mouse = true
  T.after(function() require("paw.menu").close(0) end)
  T.input({})
  local row = paw.ui.views:get("arrange").geometry.layout.rows[1]
  local click = { kind = "down", button = "right", x = 3, y = row.y + 1 }
  T.input({ click, { kind = "up", button = "right", x = 3, y = row.y + 1 }, "j" }, { one_turn = true })
  require("paw.menu").close(0)
  T.start()
  eq(api.change_get(), nil, "the key of the menu is no change to repeat")
end)

local waiting_views = {
  mixer = function() mixer_song() end,
  arrange = function()
    song()
    paw.ui.focus("arrange")
    T.input({})
  end,
  graph = function() graph_song() end,
  roll = function()
    local t = T.three_clips()
    T.after(function()
      paw.ui.views:get("pianoroll").clip_id = nil
      paw.ui.hide("pianoroll")
      paw.ui.focus("arrange")
    end)
    paw.cursor.set_part(t)
    paw.cursor.set_beat(4)
    T.keys("<CR>")
    T.input({})
  end,
}

--- The status row and the command row of the screen shown last.
local function bottom_rows()
  local _, height = api.ui_size()
  local text = api.ui_screen_snapshot().text
  return text[height - 1], text[height]:match("^%s*(.-)%s*$")
end

test("the status row shows the keys that wait once, as a whole frame shows them, after each key", function()
  local waits = {
    { { "2j", "" } },
    { { "3k", "" } },
    { { "10j", "" } },
    { { "2", "2" }, { "j", "" } },
    { { "d", "d" }, { "<Esc>", "" } },
    { { '"a', '"a' }, { "j", "" } },
  }
  for _, view in ipairs({ "mixer", "arrange", "roll", "graph" }) do
    for _, steps in ipairs(waits) do
      waiting_views[view]()
      local before = ""
      for _, step in ipairs(steps) do
        local keys, shown = step[1], step[2]
        T.input(keys)
        local what = keys .. " in the " .. view
        eq(rows_other_than_a_whole_frame(), {}, what .. ": the rows other than a whole frame")
        eq(paw.keymap.pending(), shown, what .. ": paw.keymap.pending is the kernel text")
        local status, command = bottom_rows()
        eq(
          { status:find(" " .. shown .. " │", 1, true) ~= nil, command == shown },
          { shown ~= "", false },
          what .. ": the keys that wait are " .. (shown ~= "" and shown or "none") .. " on the status row alone"
        )
        if before ~= "" then
          eq(status:find(" " .. before .. " │", 1, true), nil, what .. ": the keys " .. before .. " are gone")
        end
        before = shown
      end
    end
  end
end)

test("the move that ends a count in the mixer runs no Lua and shows the keys of a whole frame", function()
  mixer_song()
  for _, row in ipairs({ { "2", "j" }, { "3", "k" }, { "10", "j" } }) do
    T.input(row[1])
    local calls = T.input(row[2])
    eq(entries(calls), {}, row[1] .. row[2] .. " in the mixer: the move calls no Lua")
    eq(rows_other_than_a_whole_frame(), {}, row[1] .. row[2] .. " in the mixer: the rows other than a whole frame")
  end
end)

local function seven_parts()
  local parts = {}
  for _, name in ipairs({ "A", "B", "C", "D", "E", "F", "G" }) do
    parts[#parts + 1] = { name = name }
  end
  T.start({ parts = parts })
  api.undo_checkpoint()
end

--- Each row: the keys of the first change, the keys typed after it, and
--- the parts that are left.
for _, row in ipairs({
  { "Vjd", ".", "E F G", what = "the same count of parts from the cursor" },
  { "Vjjd", ".", "G", what = "three parts" },
  { "Vjd", "j.", "C F G", what = "from another part" },
  { "Vjd", "2.", "E F G", what = "a count of dot does not grow the range" },
  { "Vjd", "V<Esc>.", "E F G", what = "Esc leaves the repeat as it was" },
  { "Vjd", "Vjy.", "E F G", what = "a yank leaves the repeat as it was" },
  { "dd", "Vjy.", "C D E F G", what = "a yank after dd leaves dd to repeat" },
  { "Vjd", "u.", "A B E F G", what = "dot after an undo, with the cursor where the undo left it" },
  { 'Vj"ad', ".", "E F G", what = "with a register" },
  { "Vjd", "$.", "E F G", what = "after a motion" },
}) do
  test("dot repeats a visual operator on a selection of the same size: " .. row.what, function()
    seven_parts()
    T.input(row[1])
    T.input(row[2])
    eq(part_names(), row[3], row[1] .. row[2])
    T.input("u")
    eq(#paw.parts() > 3, true, row[1] .. row[2] .. ": u undoes only the repeat")
  end)
end

test("dot after a visual yank does nothing when nothing was changed before", function()
  seven_parts()
  T.input("Vjy.")
  eq(part_names(), "A B C D E F G", "Vjy.")
end)

test("dot after a visual operator is one undo step and the same in the kernel and in Lua", function()
  local function after(run)
    seven_parts()
    run("Vjd")
    run(".")
    local names = part_names()
    run("u")
    return { names, part_names() }
  end
  eq(after(T.input), after(T.keys), "the parts after the repeat and after one u")
  eq(after(T.input), { "E F G", "C D E F G" }, "one u undoes the repeat only")
end)

test("dot repeats a visual operator that the user defined with the same range", function()
  seven_parts()
  paw.keymap.operator("X", function(sel)
    local span = paw.selection.span(sel)
    for row = span.r1, span.r0, -1 do
      paw.parts()[row]:remove()
    end
  end, { view = "arrange", desc = "Remove parts" })
  T.after(function()
    paw.keymap.del("X", { view = "arrange" })
    paw.keymap.del("X", { view = "arrange", mode = "x" })
  end)
  T.input("VjX")
  eq(part_names(), "C D E F G", "VjX")
  T.input(".")
  eq(part_names(), "E F G", "VjX.")
  T.input("u")
  eq(part_names(), "C D E F G", "one u undoes the repeat")
end)

--- Each row: the keys of the first change on the song at beat 5, and the
--- keys that must give what the same change gives at beat 12.
for _, row in ipairs({ { "vd" }, { "vjd" }, { "Vd" }, { 'vj"ad' } }) do
  test("dot repeats a visual operator over the same span of time: " .. row[1], function()
    local function project_after(again)
      visual_song()
      paw.cursor.set_beat(5)
      T.input(row[1])
      paw.cursor.set_beat(12)
      T.input(again)
      return without_cursor(T.fixture_text())
    end
    eq(project_after("."), project_after(row[1]), row[1] .. " then dot at beat 12 is " .. row[1] .. " at beat 12")
  end)
end
