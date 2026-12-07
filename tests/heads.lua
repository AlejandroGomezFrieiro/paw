-- The heads of the arrange view's rows (paw/heads.tl): the default head
-- made of pieces, the choice of a head by name, the lit flags, the keys of
-- a head, the height that a head wishes for, and the hits of the pointer.
local T = ...
local test, eq, fresh, expect_screen = T.test, T.eq, T.fresh, T.expect_screen
local paw = require("paw")

--- A song of three parts with the arrange view alone: an audio part with
--- an input and a pan, a MIDI part with a synth, and a part of a kind
--- that an extension defines, with a send.
local function three_parts()
  fresh()
  paw.cmd("view.only")
  paw.ui.views:get("arrange").scroll = 0
  paw.kinds.define("part", "testvocal", { title = "Test vocal part", letter = "V" })
  T.after(function() paw.kinds.remove("part", "testvocal") end)
  local guitar = paw.add_part({ name = "Guitar" })
  local piano = paw.add_part({ name = "Piano" })
  local vocal = paw.add_part({ name = "Vocal" })
  local reverb = paw.add_part({ name = "Reverb" })
  guitar.input = "1"
  guitar.volume = -3.5
  guitar.pan = -0.3
  vocal.sends = { { target = reverb.id, level = -9 } }
  piano:add_device("synth")
  piano.solo = true
  guitar.mute = true
  paw.part_kinds.set(vocal, "testvocal")
  paw.cursor.set_part(guitar)
  paw.flush()
  -- The meters are on the screen: the sound of an earlier test falls first.
  T.until_meters_at_rest()
  return guitar, piano, vocal
end

-- The header columns at each width: the part column, the head and the rule.
local widths = { { 60, 3, 15 }, { 100, 3, 25 }, { 140, 4, 29 } }

test("the default head draws the same cells at 60, 100 and 140 columns", function()
  three_parts()
  for _, w in ipairs(widths) do
    paw.opt.part_height = w[2]
    paw.flush()
    expect_screen("default_" .. w[1], w[1], 20, { rows = { 2, 1 + 3 * w[2] }, cols = { 1, w[3] } })
  end
end)

--- The frame of `width` by 45 that Lua draws, and the same frame with the
--- heads of its part rows drawn again by the painter of the kernel. The
--- arrange view is alone on the screen, from its top left corner.
local function painted(width)
  local frame = paw.api.ui_frame_snapshot(width, 45)
  local geometry = paw.ui.views:get("arrange").geometry
  local column = geometry.layout.column.width
  local rows = {}
  for _, row in ipairs(geometry.layout.rows) do
    if row.kind == "part" then
      local selected = row.id == paw.cursor.part_id()
      rows[#rows + 1] =
        { part = row.id, y = row.y, h = row.h, selected = selected, fold = paw.folds.row(row.id) ~= nil }
    end
  end
  local heads = { x = column, width = geometry.hw - 1 - column, top = 0, bottom = 45, rows = rows }
  return frame, paw.api.ui_painted_snapshot(heads)
end

--- A part for each state that a head shows, after the parts of
--- `three_parts`: an output, sends, the modes of automation, an arm and a
--- monitor, a name of wide characters, and a name and a route too long.
local states = {
  { name = "Bus" },
  { name = "Keys", automation = "touch", sends = { { "Reverb", -9 }, { "Bus", -12.5 } } },
  { name = "Drums", automation = "latch", armed = true, monitor = true },
  { name = "合唱パート", automation = "write" },
  { name = "A name much too long for a head", devices = { "synth", "delay", "compressor", "eq" } },
}

--- What a case does before its frame: a peak that a meter holds after a
--- sound, and a closed fold of two parts.
local befores = {
  held = function()
    local meter = paw.api.part_meter
    paw.api.part_meter = function() return 0.5, 0.5 end
    paw.draw.part_peak(paw.api.part_list()[6])
    paw.api.part_meter = meter
  end,
  fold = function()
    paw.cursor.set_part(paw.api.part_list()[7])
    T.keys("<Esc>Vjzf")
  end,
}

test("the painter of the kernel draws the heads of a frame of Lua cell for cell", function()
  local guitar = three_parts()
  local ids = {}
  for _, part in ipairs(paw.api.part_list()) do
    ids[paw.api.part_get(part, "name")] = part
  end
  for _, state in ipairs(states) do
    local part = paw.add_part({ name = state.name })
    ids[state.name] = part.id
    for _, field in ipairs({ "automation", "armed", "monitor" }) do
      if state[field] ~= nil then part[field] = state[field] end
    end
    for _, kind in ipairs(state.devices or {}) do
      part:add_device(kind)
    end
  end
  for _, state in ipairs(states) do
    local sends = {}
    for _, send in ipairs(state.sends or {}) do
      sends[#sends + 1] = { target = ids[send[1]], level = send[2] }
    end
    if #sends > 0 then paw.api.part_set(ids[state.name], "sends", sends) end
  end
  paw.api.part_set(ids.Piano, "output", ids.Bus)
  paw.cursor.set_part(guitar)
  paw.flush()
  local kind, input = "Vocal: a part of a kind", "Guitar: a head that names its input"
  local cases = {
    { width = 60, height = 3, declined = { kind } },
    { width = 100, height = 3, declined = { kind } },
    { width = 140, height = 4, declined = { input, kind } },
    { width = 140, height = 4, ascii = true, declined = { input, kind } },
    { width = 100, height = 2, ascii = true, declined = { kind } },
    { width = 100, height = 3, before = "held", declined = { "Keys: a meter that holds a peak", kind } },
    {
      width = 100,
      height = 3,
      before = "fold",
      declined = { "Drums: the first row of a closed fold", "Keys: a meter that holds a peak", kind },
    },
  }
  for _, case in ipairs(cases) do
    local what = case.width .. " columns, " .. case.height .. " rows, " .. (case.ascii and "ascii" or case.before or "")
    paw.opt.part_height, paw.opt.ascii = case.height, case.ascii == true
    if case.before then befores[case.before]() end
    paw.flush()
    local frame, heads = painted(case.width)
    eq(heads.cells, frame.cells, "the cells at " .. what)
    local declined = {}
    for _, d in ipairs(heads.declined) do
      declined[#declined + 1] = paw.api.part_get(d.part, "name") .. ": " .. d.reason
    end
    table.sort(declined)
    eq(declined, case.declined, "the rows that Lua draws at " .. what)
  end
end)

--- A song for the timelines of the rows: MIDI clips with notes, a loop,
--- a mute, a name too long and the moves of a controller, an audio clip
--- with a sound that grows from silence, and an empty part. The playhead
--- is far after the view.
local function timeline_song()
  fresh()
  paw.cmd("view.only")
  local notes = paw.add_part({ name = "Notes" })
  local audio = paw.add_part({ name = "Audio" })
  paw.add_part({ name = "Empty" })
  local chord = {}
  for i, pitch in ipairs({ 60, 64, 67, 72, 62 }) do
    chord[i] = { pitch = pitch, start = (i - 1) * 0.75, length = 1.25 }
  end
  notes:add_clip({ name = "riff", start = 0, length = 4, notes = chord })
  notes:add_clip({
    name = "ring",
    start = 5,
    length = 7,
    loop = true,
    loop_length = 2,
    notes = { { pitch = 48, start = 0, length = 0.5 }, { pitch = 55, start = 1, length = 0.5 } },
  })
  local muted =
    notes:add_clip({ name = "muted", start = 13, length = 2, notes = { { pitch = 70, start = 0, length = 1 } } })
  muted.muted = true
  notes:add_clip({ name = "a name much too long", start = 16, length = 1.5 })
  notes:add_clip({
    name = "moves",
    start = 18,
    length = 4,
    notes = { { pitch = 40, start = 0, length = 4 } },
    controls = {
      { start = 0.5, type = "cc", number = 1, value = 0.2 },
      { start = 1.5, type = "cc", number = 1, value = 0.9 },
      { start = 2.5, type = "bend", value = -0.5 },
      { start = 3, type = "cc", number = 1, value = 0.5 },
    },
  })
  local samples = {}
  for i = 1, 48000 * 2 do
    samples[i] = i < 12000 and 0 or (i / 96000) * math.sin(i / 9)
  end
  audio:add_clip({ name = "take", file = T.write_wav(T.scratch .. "/heads-wave.wav", samples), start = 2, length = 4 })
  paw.cursor.set_part(notes)
  paw.api.transport_seek(400)
  T.after(function() paw.api.transport_seek(0) end)
  paw.flush()
  T.settle()
end

--- The timelines of the part rows of a frame of Lua, drawn again by the
--- painter of the kernel: as `painted`, with what Lua knows of the frame
--- and the cells of the cursor, which Lua draws over its row.
local function painted_timelines(width)
  local frame = paw.api.ui_frame_snapshot(width, 45)
  local view = paw.ui.views:get("arrange")
  local geometry = view.geometry
  local column = geometry.layout.column.width
  local rows, cursor_h = {}, 1
  for _, row in ipairs(geometry.layout.rows) do
    if row.kind == "part" then
      local selected = row.id == paw.cursor.part_id()
      if selected then cursor_h = row.h end
      rows[#rows + 1] = { part = row.id, y = row.y, h = row.h, selected = selected }
    end
  end
  local chosen = {}
  local set = paw.selection.get()
  if paw.ui.focused == "arrange" and set and set.kind == "clip" then
    for i, m in ipairs(set.members) do
      chosen[i] = { clip = m.ref.id, primary = #set.members > 1 and i == set.primary }
    end
  end
  local from, to = paw.scope.span()
  local clip = paw.cursor.clip()
  local caret = view.caret
  local timeline = {
    x = geometry.hw,
    width = width - geometry.hw,
    window = paw.layout.current().id,
    cursor_clip = clip and clip.id,
    chosen = chosen,
    scope = from and { from = from, to = to },
    caret = caret and { x = caret.x, y = caret.y, w = caret.w, h = cursor_h },
  }
  local heads = { x = column, width = geometry.hw - 1 - column, top = 0, bottom = 45, rows = rows, timeline = timeline }
  return frame, paw.api.ui_painted_snapshot(heads)
end

--- What a case does before its frame.
local timeline_befores = {
  loop = function()
    paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 4, 9, true
    T.after(function() paw.transport.loop_enabled = false end)
  end,
  cursor = function() paw.cursor.set_beat(19) end,
  chosen = function() paw.commands.exec("select clip[name^=ri]") end,
  scope = function()
    local parts = paw.api.part_list()
    paw.scope.enter({ kind = "range", parts = parts, from = 3, to = 14, name = "Verse" })
    T.after(function() paw.scope.widen(true) end)
  end,
}

test("the painter of the kernel draws the timelines of a frame of Lua cell for cell", function()
  timeline_song()
  local cases = {
    { width = 120, height = 3, zoom = 2 },
    { width = 120, height = 4, zoom = 4, before = "loop" },
    { width = 100, height = 2, zoom = 1.5, scroll = 3, ascii = true },
    { width = 60, height = 3, zoom = 0.75 },
    { width = 140, height = 5, zoom = 8, scroll = 12, before = "cursor" },
    { width = 120, height = 3, zoom = 2, before = "chosen" },
    { width = 120, height = 3, zoom = 3, before = "scope" },
    { width = 120, height = 1, zoom = 2.5, scroll = 1 },
  }
  for _, case in ipairs(cases) do
    local what = case.width .. " columns, " .. case.height .. " rows, zoom " .. case.zoom .. " " .. (case.before or "")
    paw.opt.part_height, paw.opt.zoom, paw.opt.ascii = case.height, case.zoom, case.ascii == true
    paw.ui.views:get("arrange").scroll = case.scroll or 0
    if case.before then timeline_befores[case.before]() end
    paw.flush()
    local frame, painted = painted_timelines(case.width)
    eq(painted.text, frame.text, "the text at " .. what)
    eq(painted.cells, frame.cells, "the cells at " .. what)
    eq(painted.bodies_declined, {}, "the timelines that Lua draws at " .. what)
  end
end)

--- Load the code `code` as the extension `name`, and unload it when the
--- test ends.
local function load_ext(name, code)
  local dir = T.scratch .. "/heads/" .. name
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/manifest.lua", 'return { version = "1.0.0" }')
  T.write_file(dir .. "/init.lua", code)
  local entry = paw.ext.load(dir)
  eq(entry.ok, true, "the extension loads: " .. tostring(entry.error))
  T.after(function()
    if paw.ext.loaded[name] then paw.ext.unload(name) end
  end)
end

-- A kind of part whose head wishes for the rows of the test's state, has
-- a key `\x` that writes in the state, and a line of text. The test gives
-- the state in `package.loaded.heads_test`.
local KIND_HEAD = [[
local heads_test = package.loaded.heads_test
paw.heads.define("testhead", {
  title = "Test head",
  rows = function() return heads_test.rows end,
  stamp = function() return tostring(heads_test.rows) end,
  render = function(ctx)
    ctx:line(0, { "badge", "name" }, { "chips" })
    ctx:text(1, 1, ctx.width - 2, "a test head", "PartInfo")
  end,
  keys = {
    { lhs = "x", run = function(s) heads_test.said[#heads_test.said + 1] = paw.api.part_get(s.part).name end, desc = "Name the part" },
  },
  describe = function() return { "a test head" } end,
})
paw.kinds.define("part", "testkind", { title = "Test part", letter = "T", head = "testhead" })
]]

--- The state of the extension of KIND_HEAD, given to it.
local function head_state(rows)
  local state = { rows = rows, said = {} }
  package.loaded.heads_test = state
  T.after(function() package.loaded.heads_test = nil end)
  return state
end

--- Parts `Plain`, `Tested` (of the kind of KIND_HEAD) and `Last`, with
--- the arrange view alone and the cursor on `Plain`. Gives them and the
--- state of the extension.
local function kind_song()
  fresh()
  paw.cmd("view.only")
  paw.ui.views:get("arrange").scroll = 0
  paw.opt.head_limit = 0
  local state = head_state(3)
  load_ext("headtest", KIND_HEAD)
  local plain = paw.add_part({ name = "Plain" })
  local tested = paw.part_kinds.add("testkind", { name = "Tested" })
  local last = paw.add_part({ name = "Last" })
  paw.cursor.set_part(plain)
  paw.flush()
  T.until_meters_at_rest()
  return plain, tested, last, state
end

test(
  "a head of a kind draws its row, its key works on its rows only, and without its extension the row has the default head",
  function()
    local plain, _, last, state = kind_song()
    paw.opt.part_height = 3
    expect_screen("kind_head", 100, 20, { rows = { 2, 10 }, cols = { 1, 25 } })
    T.keys("<Esc><Esc>")
    paw.cursor.set_part(plain)
    T.keys("j\\x")
    eq(table.concat(state.said, ","), "Tested", "\\x on the head's row")
    T.keys("<Esc>j\\x<Esc>")
    eq(paw.cursor.part_id(), last.id, "the cursor went on")
    eq(table.concat(state.said, ","), "Tested", "and \\x does nothing on a row of the default head")
    T.fails(
      function()
        paw.heads.define("clash", { render = function() end, keys = { { lhs = "fi", run = "messages" } } })
      end,
      "the head clash cannot take .*fi: the arrange view uses it %(fades%)",
      "the clash is refused with who uses the key"
    )
    eq(paw.heads.heads:get("clash"), nil, "and the head is not defined")
    paw.cursor.set_part(plain)
    T.keys("<Esc>")
    paw.ext.unload("headtest")
    paw.flush()
    eq(#paw.api.part_list(), 3, "the part stays")
    expect_screen("kind_head_unloaded", 100, 20, { rows = { 2, 10 }, cols = { 1, 25 } })
  end
)

test("a head that fails gives one message, and the row shows the default head", function()
  fresh()
  paw.cmd("view.only")
  paw.opt.head_limit = 0
  load_ext(
    "headbroken",
    [[
paw.heads.define("broken", { render = function() error("boom") end })
paw.kinds.define("part", "brokenkind", { title = "Broken part", head = "broken" })
]]
  )
  local first = paw.add_part({ name = "First" })
  paw.part_kinds.add("brokenkind", { name = "Broken" })
  T.keys("<Esc><Esc>")
  paw.cursor.set_part(first)
  T.keys("j")
  T.screen(100, 20)
  T.screen(100, 20)
  local said = 0
  for _, m in ipairs(paw.ui.messages()) do
    if m.text:find("the head broken failed", 1, true) then
      said = said + 1
      eq(m.text:find("boom; paw shows the default head", 1, true) ~= nil, true, "the error in one line: " .. m.text)
      eq(m.text:find("traceback", 1, true), nil, "no stack trace")
    end
  end
  eq(said, 1, "one message")
  eq(T.screen(100, 20):find("Broken", 1, true) ~= nil, true, "the default head names the part")
  T.keys("K")
  eq(T.hover_text():find("head    broken (out: ", 1, true) ~= nil, true, "K says the head is out: " .. T.hover_text())
end)

test("a switch that is on and that the head does not show is lit by paw, and K says it", function()
  fresh()
  paw.cmd("view.only")
  paw.opt.head_limit = 0
  paw.opt.part_height = 2
  load_ext(
    "headplain",
    [[
paw.heads.define("plain", { render = function(ctx) ctx:line(0, { "name" }, {}) end })
paw.kinds.define("part", "plainkind", { title = "Plain part", head = "plain" })
]]
  )
  local part = paw.part_kinds.add("plainkind", { name = "Quiet" })
  T.keys("<Esc><Esc>")
  paw.cursor.set_part(part)
  T.until_meters_at_rest()
  T.keys("M")
  eq(part:get().mute, true, "M mutes the part")
  expect_screen("lit_flag", 100, 20, { rows = { 2, 2 }, cols = { 1, 25 } })
  T.keys("K")
  eq(T.hover_text():find("muted", 1, true) ~= nil, true, "K says muted: " .. T.hover_text())
end)

--- The first line and the height of each part's row, by the part's id.
local function rows_of()
  local out = {}
  for _, row in ipairs(paw.ui.views:get("arrange").geometry.layout.rows) do
    if row.kind == "part" then out[row.id] = { row.y, row.h } end
  end
  return out
end

test("a head that wishes for 3 rows is one step of j, and a wish below the cursor does not move it", function()
  fresh()
  paw.cmd("view.only")
  paw.ui.views:get("arrange").scroll = 0
  paw.opt.head_limit = 0
  local state = head_state(3)
  load_ext("headtest", KIND_HEAD)
  local parts = {}
  for i = 1, 10 do
    parts[i] = i == 5 and paw.part_kinds.add("testkind", { name = "P5" }) or paw.add_part({ name = "P" .. i })
  end
  T.keys("<Esc><Esc>")
  paw.cursor.set_part(parts[4])
  T.screen(100, 30)
  local rows = rows_of()
  eq(rows[parts[4].id][2], 2, "the parts are two rows each")
  eq(rows[parts[5].id][2], 3, "the head's wish gives its row three")
  T.keys("j")
  eq(paw.cursor.part_id(), parts[5].id, "j goes onto the tall row")
  T.keys("j")
  eq(paw.cursor.part_id(), parts[6].id, "and one more j goes past it")
  T.keys("kk")
  eq(paw.cursor.part_id(), parts[4].id, "k comes back in two steps")
  T.screen(100, 30)
  local line = rows_of()[parts[4].id][1]
  state.rows = 5
  T.screen(100, 30)
  rows = rows_of()
  eq(rows[parts[5].id][2], 5, "the new wish gives five rows")
  eq(rows[parts[4].id][1], line, "the cursor's row stays on its line")
end)

test("after j only the two heads that the cursor left and reached draw again", function()
  three_parts()
  T.keys("<Esc><Esc>")
  paw.cursor.set_part(paw.api.part_list()[1])
  T.screen(100, 20)
  T.screen(100, 20)
  local before = paw.heads.draws
  T.keys("j")
  T.screen(100, 20)
  eq(paw.heads.draws - before, 2, "two heads drew again")
end)

test("a head shows a picture in half blocks where the terminal shows no images", function()
  fresh()
  paw.cmd("view.only")
  paw.opt.head_limit = 0
  paw.opt.graphics = false
  paw.opt.part_height = 3
  -- A picture of 4 by 6 pixels: red on top, blue under it.
  local red, blue = string.char(220, 40, 40, 255), string.char(40, 40, 220, 255)
  package.loaded.heads_picture = paw.canvas.image(red:rep(12) .. blue:rep(12), 4, 6, "rgba")
  T.after(function() package.loaded.heads_picture = nil end)
  load_ext(
    "headpicture",
    [[
paw.heads.define("picture", {
  render = function(ctx)
    ctx:picture(0, 0, 4, ctx.height, package.loaded.heads_picture)
    local body = ctx:sub(5, 0, ctx.width - 5, ctx.height)
    body:line(0, { "name" }, {})
  end,
})
paw.kinds.define("part", "picturekind", { title = "Picture part", head = "picture" })
]]
  )
  paw.part_kinds.add("picturekind", { name = "Face" })
  paw.flush()
  T.until_meters_at_rest()
  expect_screen("picture", 100, 20, { rows = { 2, 4 }, cols = { 1, 25 } })
end)

--- A song of a part `Keys` with its volume lane open and a subproject
--- `Ballad` on its return row, with the tempo lane shown and the cursor on
--- `Keys` at the song's start.
local function lane_song()
  fresh()
  paw.cmd("view.only")
  paw.ui.views:get("arrange").scroll = 0
  paw.opt.part_height = 2
  paw.project.tempo = 120
  paw.tempolane.show(true)
  T.after(function() paw.tempolane.show(false) end)
  local keys = paw.add_part({ name = "Keys" })
  paw.api.lane_add(keys.id, { target = "volume", points = { { 0, -6 }, { 4, 0 } } })
  T.keys("<Esc><Esc>")
  paw.cursor.set_part(keys)
  T.keys(":nest.new Ballad 2<CR>")
  T.keys("zw")
  paw.lanes.open(keys.id, true)
  T.after(function() paw.lanes.open(keys.id, false) end)
  paw.cursor.set_part(keys)
  paw.cursor.set_beat(0)
  paw.flush()
  T.until_meters_at_rest()
  return keys
end

test("the tempo lane, an automation lane and a return row draw by the heads of the core or of an extension", function()
  lane_song()
  paw.opt.head_limit = 0
  expect_screen("lane_heads", 100, 20, { rows = { 1, 9 }, cols = { 1, 25 } })
  load_ext(
    "headlanes",
    [[
paw.heads.define("tempo", { render = function(ctx) ctx:text(1, 0, ctx.width - 2, "my tempo", "PartInfo") end })
paw.heads.define("curve", { render = function(ctx) ctx:text(1, 0, ctx.width - 2, "my " .. ctx.subject.kind, "PartInfo") end })
paw.heads.define("nest", { render = function(ctx) ctx:line(0, { "name" }, {}) ctx:text(1, 1, ctx.width - 2, "my return", "PartInfo") end })
]]
  )
  expect_screen("lane_heads_extension", 100, 20, { rows = { 1, 9 }, cols = { 1, 25 } })
  paw.ext.unload("headlanes")
  paw.flush()
  expect_screen("lane_heads", 100, 20, { rows = { 1, 9 }, cols = { 1, 25 } })
end)
