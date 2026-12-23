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

--- The cells of the heads that a press reaches in each window of the
--- arrange view, in the order of the windows, then of the lines and the
--- columns: `{x, y, w, h, name}` each.
local function head_hits()
  local out = {}
  for _, win in ipairs(paw.layout.windows(paw.ui.layout)) do
    if win.view == "arrange" then
      local hits = {}
      for _, hit in ipairs(paw.ui.instance_of(win).head_hits) do
        hits[#hits + 1] = { hit.y, hit.x, hit.w, hit.h, hit.name }
      end
      table.sort(hits, function(a, b)
        if a[1] ~= b[1] then return a[1] < b[1] end
        if a[2] ~= b[2] then return a[2] < b[2] end
        return a[5] < b[5]
      end)
      out[#out + 1] = hits
    end
  end
  return out
end

--- Why the painter of the kernel declined a window of the arrange view
--- at the last frame, if it declined one.
local function declined_now()
  for _, win in ipairs(paw.layout.windows(paw.ui.layout)) do
    local declined = win.view == "arrange" and paw.ui.instance_of(win).kernel_declined
    if declined then return declined end
  end
  return nil
end

--- The frame of `width` by 45 that the view draws whole, the same frame
--- with the rows that the painter of the kernel drew, and why the painter
--- declined a window (nil: it drew the rows of each). The view draws
--- first, so that the colors of the parts have their highlight groups.
--- Each frame has `hits`, the cells of its heads that a press reaches, and
--- `caret`, where the view keeps the cursor on the screen (nil: none).
--- The pictures of the waveforms of the arrange view that the last frame
--- kept, by their keys: where each shows, and what its drawing paints.
local function pictures()
  local out = {}
  for _, s in ipairs(paw.ui.rects.surfaces or {}) do
    if s.key:match("^arrange:") then
      local cw, ch = s.cell.w, s.cell.h
      local px = { w = s.whole_w * cw, h = s.whole_h * ch, cell = s.cell }
      px.view = { x = s.left * cw, y = s.top * ch, w = s.w * cw, h = s.h * ch }
      out[#out + 1] = { s.key, s.x, s.y, s.w, s.h, s.left, s.top, s.whole_w, s.whole_h, paw.canvas.draw(s.draw, px) }
    end
  end
  table.sort(out, function(a, b) return a[1] < b[1] end)
  return out
end

local function frames(width)
  local view = paw.ui.views:get("arrange")
  local function caret()
    local at = view.caret
    return at and { x = at.x, y = at.y, w = at.w, h = at.h } or false
  end
  view.kernel_paints = false
  local lua = paw.api.ui_frame_snapshot(width, 45)
  lua.hits, lua.caret, lua.pictures = head_hits(), caret(), pictures()
  view.kernel_paints = true
  local kernel = paw.api.ui_frame_snapshot(width, 45)
  kernel.hits, kernel.caret, kernel.pictures = head_hits(), caret(), pictures()
  return lua, kernel, declined_now()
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

--- Make the meter of `part` hold a peak, as after a sound.
local function hold_peak(part)
  T.metered(0.5, 0.5, function() paw.draw.part_peak(part) end)
end

--- What a case does before its frame: a peak that a meter holds after a
--- sound, the cursor on the master, two windows, a closed fold of two
--- parts in one window again, a bus group that a send feeds, folded then
--- linked, the bus made a strip again with its members still in it, a
--- folder, a frozen group with its parts held and then not frozen, a
--- part column without its folds, a kind of part with a head of an
--- extension on two parts, one with a held peak and a mark, the cursor
--- on that part, a piece of an extension in place of a piece of paw, and
--- a default head of an extension, and a VCA over Guitar and Vocal.
--- Each stays for the cases after it.
local befores = {
  held = function() hold_peak(paw.api.part_list()[6]) end,
  fold = function()
    paw.cmd("view.only")
    paw.cursor.set_part(paw.api.part_list()[7])
    T.keys("<Esc>Vjzf")
  end,
  master = function() paw.cursor.set_part(require("paw.songmaster").id()) end,
  bus = function()
    local list = paw.api.part_list()
    local strings = paw.groups.make({ list[3], list[4] }, "Strings")
    paw.api.part_set(list[1], "sends", { { target = strings.id, level = -6 } })
    paw.cursor.set_part(list[3])
  end,
  folded = function() paw.groups.fold(paw.api.part_list()[3], true) end,
  linked = function() paw.groups.link(paw.api.part_list()[3], true) end,
  strip = function()
    local strings = paw.api.part_list()[3]
    paw.api.node_set(require("paw.graph").head(strings), { role = "strip" })
  end,
  folder = function()
    local list = paw.api.part_list()
    paw.api.part_set(list[1], "mute", true)
    paw.groups.make({ list[1], list[2] }, "Rhythm", true)
  end,
  kinds = function()
    load_ext("kindhead", [[paw.kinds.define("part", "kit", { title = "Kit part", letter = "K" })]])
    local list = paw.api.part_list()
    paw.part_kinds.set(list[2], "kit")
    paw.api.part_set(list[5], { kind = "ghost" })
  end,
  kindhead = function()
    paw.opt.partcolumn = { "number", "signs", "fold" }
    load_ext(
      "padhead",
      [[paw.heads.define("pad", { render = function(ctx)
        ctx:line(0, { "badge", "name" }, { "chips" })
        ctx:line(1, { "meter" }, {})
        ctx:piece("input", 1, 2, ctx.width - 2)
      end })
      paw.kinds.define("part", "pad", { title = "Pad part", letter = "P", head = "pad" })]]
    )
    local list = paw.api.part_list()
    paw.part_kinds.set(list[1], "pad")
    paw.part_kinds.set(list[6], "pad")
    hold_peak(list[6])
    paw.view.set_marks("arrange", "heads", { marks = { { part = list[6], text = "◆", style = "ExMatch" } } })
    T.after(function() paw.view.set_marks("arrange", "heads", nil) end)
  end,
  padcursor = function() paw.cursor.set_part(paw.api.part_list()[6]) end,
  piece = function()
    paw.ext.unload("padhead")
    load_ext(
      "chipspiece",
      [[paw.heads.piece("chips", { width = function() return 2 end, draw = function(ctx, x, y)
        ctx.buf:text(x, y, "ch", "PartInfo")
        return 2
      end })]]
    )
  end,
  frozen = function()
    local by = {}
    for _, id in ipairs(paw.api.part_list()) do
      by[paw.api.part_get(id, "name")] = id
    end
    paw.api.clip_add(by.Vocal, { start = 0, length = 4 })
    paw.freeze.freeze(by.Strings, { wait = true })
  end,
  thaw = function()
    for _, id in ipairs(paw.api.part_list()) do
      if paw.freeze.frozen(id) then paw.freeze.unfreeze(id) end
    end
    T.settle()
  end,
  bare = function()
    local column = paw.opt.partcolumn
    paw.opt.partcolumn = { "number", "signs" }
    T.after(function() paw.opt.partcolumn = column end)
  end,
  own = function()
    paw.opt.partcolumn = { "number", "signs", "fold" }
    load_ext("ownhead", [[paw.heads.define("default", { render = function(ctx) ctx:line(0, { "name" }, {}) end })]])
  end,
  vca = function() paw.vca.make({ paw.part("Guitar"), paw.part("Vocal") }, "Faders") end,
  two = function()
    T.keys("<C-w>v")
    paw.ui.instance_of(paw.layout.current()).scroll = 3
  end,
}

test("the painter of the kernel draws the heads of a window as the view draws them, cell for cell", function()
  fresh()
  paw.cmd("view.only")
  paw.ui.views:get("arrange").scroll = 0
  T.after(function() paw.ui.views:get("arrange").kernel_paints = true end)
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
  T.until_meters_at_rest()
  -- Each row names what the painter does not draw yet, if any.
  local cases = {
    { width = 60, height = 3 },
    { width = 100, height = 3 },
    { width = 140, height = 3 },
    { width = 140, height = 3, ascii = true },
    { width = 100, height = 2, ascii = true },
    { width = 100, height = 4 },
    { width = 100, height = 3, before = "held" },
    { width = 100, height = 3, before = "master" },
    { width = 140, height = 3, before = "two" },
    { width = 100, height = 3, before = "fold" },
    { width = 140, height = 3, before = "bus" },
    { width = 100, height = 3, before = "folded" },
    { width = 100, height = 3, before = "linked" },
    { width = 100, height = 3, before = "strip" },
    { width = 140, height = 3, before = "folder" },
    { width = 100, height = 3, before = "kinds" },
    { width = 140, height = 1 },
    { width = 60, height = 3 },
    { width = 140, height = 3, before = "frozen" },
    { width = 60, height = 3 },
    { width = 100, height = 3, before = "thaw" },
    { width = 100, height = 3, before = "bare", declined = "a part column without its folds" },
    { width = 100, height = 3, before = "kindhead" },
    { width = 60, height = 3 },
    { width = 140, height = 4, before = "padcursor" },
    { width = 100, height = 3, before = "piece" },
    { width = 100, height = 3, before = "own" },
    { width = 60, height = 3 },
    { width = 140, height = 3 },
    { width = 140, height = 3, before = "vca" },
    { width = 60, height = 3 },
  }
  for _, case in ipairs(cases) do
    local what = case.width .. " columns, " .. case.height .. " rows, " .. (case.ascii and "ascii" or case.before or "")
    paw.opt.part_height, paw.opt.ascii = case.height, case.ascii == true
    if case.before then befores[case.before]() end
    paw.flush()
    local lua, kernel, declined = frames(case.width)
    eq(declined, case.declined, "what the painter declines at " .. what)
    eq(kernel.text, lua.text, "the text at " .. what)
    eq(kernel.cells, lua.cells, "the cells at " .. what)
    eq(kernel.hits, lua.hits, "the cells of the heads that a press reaches at " .. what)
    if case.before == "two" then eq(#head_hits(), 2, "two windows drew their heads") end
  end
end)

test("the painter of the kernel names the input of a part and shows its level as the view does", function()
  fresh()
  paw.cmd("view.only")
  T.after(function() paw.ui.views:get("arrange").kernel_paints = true end)
  local guitar = paw.add_part({ name = "Guitar" })
  guitar.input = "1"
  paw.opt.part_height = 4
  paw.flush()
  local function same(what)
    local lua, kernel, declined = frames(100)
    eq(declined, nil, "what the painter declines " .. what)
    eq(kernel.text, lua.text, "the text " .. what)
    eq(kernel.cells, lua.cells, "the cells " .. what)
    return kernel.text
  end
  local text = table.concat(same("with no input device"), "\n")
  eq(text:find("no input · 1", 1, true) ~= nil, true, "the head says that no device is open")
  paw.api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
  T.after(function() paw.api.engine_restart({}) end)
  T.until_(function() return paw.audio.level(guitar:get()) > 0.1 end, "the input to arrive")
  text = table.concat(same("with the test input"), "\n")
  eq(text:find("test signal", 1, true) ~= nil, true, "the head names the device that opened")
  guitar.armed = true
  paw.flush()
  same("with the part armed")
end)

test(
  "a head of an extension with a level at its input keeps the same cells at each level, and the overlay shows the level",
  function()
    fresh()
    paw.cmd("view.only")
    local view = paw.ui.views:get("arrange")
    T.after(function() view.kernel_paints = true end)
    load_ext(
      "levelhead",
      [[paw.heads.define("level", { render = function(ctx)
      ctx:line(0, { "name" }, {})
      ctx:piece("input", 1, 1, ctx.width - 2)
    end })
    paw.kinds.define("part", "level", { title = "Level part", letter = "L", head = "level" })]]
    )
    local guitar = paw.add_part({ name = "Guitar" })
    guitar.input = "1"
    paw.part_kinds.set(guitar, "level")
    paw.opt.part_height = 3
    paw.flush()
    T.after(function() paw.api.engine_restart({}) end)
    local function level_row(db)
      paw.api.engine_restart({ test_input = { frequency = 440, level = db, channels = 2 } })
      T.until_(
        function() return math.abs(paw.audio.level(guitar:get()) - 10 ^ (db / 20)) < 0.02 end,
        "the input to settle"
      )
      for _, line in ipairs(paw.api.ui_frame_snapshot(100, 20).text) do
        if line:find("test signal", 1, true) then return line end
      end
      return "no row"
    end
    local loud_row = level_row(-12)
    local draws = paw.heads.draws
    local quiet_row = level_row(-40)
    eq(paw.heads.draws, draws, "the head is not drawn again for another level")
    eq(declined_now(), nil, "the painter draws the head")
    eq(
      loud_row ~= quiet_row,
      true,
      "the overlay shows another level: " .. tostring(loud_row) .. " then " .. tostring(quiet_row)
    )
  end
)

test("a head with two meters is out, and the message says that a head has one meter", function()
  fresh()
  paw.cmd("view.only")
  T.after(function() paw.ui.views:get("arrange").kernel_paints = true end)
  load_ext(
    "twometers",
    [[paw.heads.define("twin", { render = function(ctx)
      ctx:line(0, { "name" }, {})
      ctx:line(1, { "meter" }, {})
      ctx:line(2, { "meter" }, {})
    end })
    paw.kinds.define("part", "twin", { title = "Twin part", letter = "T", head = "twin" })]]
  )
  paw.part_kinds.set(paw.add_part({ name = "Twin" }), "twin")
  paw.opt.part_height = 3
  paw.flush()
  for _, painted in ipairs({ true, false }) do
    paw.heads.out.twin = nil
    paw.ui.views:get("arrange").kernel_paints = painted
    paw.api.ui_frame_snapshot(100, 20)
    eq(
      tostring(paw.heads.out.twin):find("a head has one meter", 1, true) ~= nil,
      true,
      "the second meter is refused" .. (painted and " by the painter of the kernel" or " by the view")
    )
  end
end)

test("the painter of the kernel draws the first frame of a part of a color that nothing drew yet", function()
  fresh()
  paw.add_part({ name = "Teal" }).color = "#1b7a6e"
  paw.flush()
  paw.api.ui_frame_snapshot(100, 30)
  eq(declined_now(), nil, "the kernel made the shades of the color")
end)

--- A part with its volume lane and its pan lane open, the cursor on the
--- part at beat 4 and the screen drawn.
local function lane_song()
  fresh()
  paw.cmd("view.only")
  local part = paw.add_part({ name = "Keys" })
  paw.api.lane_add(part.id, { target = "volume", points = { { 4, -6 }, { 13, -3 } } })
  paw.api.lane_add(part.id, { target = "pan", points = { { 4, 0.2 } } })
  paw.lanes.open(part.id, true)
  paw.opt.zoom = 2
  paw.cursor.set_part(part)
  paw.cursor.set_beat(4)
  T.input("<Esc>")
  T.settle()
  return part
end

test(
  "a key that moves the cursor onto a lane row shows its cursor cell, and a key that moves off takes it away",
  function()
    lane_song()
    local view = paw.ui.views:get("arrange")
    local region = { rows = { 1, 9 }, cols = { 1, 50 } }
    local function caret() return { view.caret.x, view.caret.y, view.caret.w } end
    local on_part = caret()
    expect_screen("lane_cursor_on_part", 60, 18, region)
    T.input("j")
    T.settle()
    eq(paw.cursor.lane_id() ~= nil, true, "j moved the cursor onto the volume lane row")
    local on_volume = caret()
    eq(on_volume[2], on_part[2] + 3, "the caret is on the line of the volume lane row")
    eq(on_volume[1], on_part[1], "and in the column of the cursor")
    expect_screen("lane_cursor_on_volume", 60, 18, region)
    T.input("j")
    T.settle()
    eq(caret()[2], on_part[2] + 5, "the caret is on the line of the pan lane row")
    expect_screen("lane_cursor_on_pan", 60, 18, region)
    T.input("kk")
    T.settle()
    eq(caret(), on_part, "two k bring the caret back to the part row")
    expect_screen("lane_cursor_back_on_part", 60, 18, region)
  end
)

--- A song for the timelines of the rows. Notes: a riff and its linked
--- copy, a looped clip, a muted clip, a name too long, and the moves of a
--- controller. Audio: a sound that starts loud after a silence and fades.
--- Vox: a clip with takes and a warp marker, a clip whose file is gone,
--- and a clip that follows the tempo. Then an empty part, and a part with
--- a curve of its volume, a lane of its pan that is off and a lane of the
--- level of its send. Lanes: a muted MIDI lane with two clips and an
--- audio lane with a sound. Takes: a clip of two takes and a looped clip
--- of three. The playhead is far after the view. Gives the parts and the
--- lanes of the volume and the pan by name.
local function timeline_song()
  fresh()
  paw.cmd("view.only")
  local parts = {}
  for _, name in ipairs({ "Notes", "Audio", "Vox", "Empty", "Auto", "Lanes", "Takes" }) do
    parts[name] = paw.add_part({ name = name })
  end
  local one = { { pitch = 60, start = 0, length = 1 }, { pitch = 67, start = 1.5, length = 0.5 } }
  parts.Lanes:add_clip({ name = "left", start = 1, length = 3, notes = one })
  parts.Lanes:add_clip({ name = "right", start = 8, length = 2 })
  local first = parts.Takes:add_clip({ name = "first", start = 0, length = 4, notes = one })
  paw.api.clip_takes_set(first.id, {
    active = 2,
    list = {
      { name = "early", content = { kind = "midi", notes = { { pitch = 48, start = 2, length = 2 } } } },
      { name = "late" },
    },
  })
  local again =
    parts.Takes:add_clip({ name = "again", start = 6, length = 6, loop = true, loop_length = 2, notes = one })
  paw.api.clip_takes_set(again.id, {
    active = 1,
    list = {
      { name = "one" },
      { name = "two", content = { kind = "midi", notes = { { pitch = 72, start = 0, length = 1 } } } },
      { name = "three", content = { kind = "midi", notes = { { pitch = 50, start = 1, length = 3 } } } },
    },
  })
  parts.volume = paw.api.lane_add(parts.Auto.id, {
    target = "volume",
    points = { { 0, -6 }, { 4, 0 }, { 8, -40 }, { 12, 3 }, { 30, -12 } },
  })
  parts.Auto:add_clip({ name = "under", start = 5, length = 2 })
  parts.pan = paw.api.lane_add(parts.Auto.id, { target = "pan" })
  paw.api.lane_set(parts.pan, { enabled = false })
  parts.Auto.sends = { { target = parts.Empty.id, level = -9 } }
  for _, node in ipairs(paw.api.part_get(parts.Auto.id).graph.nodes) do
    if node.level then
      paw.api.lane_add(parts.Auto.id, { target = "send", node = node.id, points = { { 0, -100 }, { 6, 20 } } })
    end
  end
  local notes = parts.Notes
  local chord = {}
  for i, pitch in ipairs({ 60, 64, 67, 72, 62 }) do
    chord[i] = { pitch = pitch, start = (i - 1) * 0.75, length = 1.25 }
  end
  local riff = notes:add_clip({ name = "riff", start = 0, length = 4, notes = chord })
  paw.api.clip_link(riff.id)
  local ring = notes:add_clip({
    name = "ring",
    start = 9,
    length = 7,
    loop = true,
    loop_length = 2,
    notes = { { pitch = 48, start = 0, length = 0.5 }, { pitch = 55, start = 1, length = 0.5 } },
  })
  local muted =
    notes:add_clip({ name = "muted", start = 17, length = 2, notes = { { pitch = 70, start = 0, length = 1 } } })
  muted.muted = true
  local up = { kind = "transpose", params = { semitones = 3 } }
  local grid = { kind = "quantize", params = { strength = 0.6, grid = 0.25 } }
  paw.api.clip_set(riff.id, { modifiers = { up, { kind = "transpose", params = { semitones = 1 }, off = true } } })
  paw.api.clip_set(ring.id, { modifiers = { up, grid, up, grid } })
  notes:add_clip({ name = "a name much too long", start = 20, length = 1.5 })
  notes:add_clip({
    name = "moves",
    start = 22,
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
    samples[i] = i < 12000 and 0 or (0.7 - 0.6 * i / 96000) * math.sin(i / 9)
  end
  local wav = T.write_wav(T.scratch .. "/heads-wave.wav", samples)
  parts.Audio:add_clip({ name = "take", file = wav, start = 2, length = 4 })
  parts.Lanes:add_clip({ name = "hum", file = wav, start = 4, length = 2 })
  paw.api.lane_set(paw.lanes.clip_lanes(parts.Lanes.id)[1].id, { mute = true })
  local vox = parts.Vox:add_clip({ name = "vox", file = wav, start = 0, length = 4 })
  paw.api.clip_takes_set(vox.id, {
    active = 2,
    list = { { name = "vox.1", content = { kind = "audio", file = wav, offset = 0, gain = -6 } }, { name = "vox.2" } },
  })
  paw.stretch.warp_add(vox.id, 2)
  local gone = T.write_wav(T.scratch .. "/heads-gone.wav", samples)
  parts.Vox:add_clip({ name = "gone", file = gone, start = 6, length = 2 })
  os.remove(gone)
  local tempo = parts.Vox:add_clip({ name = "tempo", file = wav, start = 10, length = 4 })
  tempo.timebase = "stretch"
  local slow = parts.Vox:add_clip({ name = "slow", file = wav, start = 16, length = 4 })
  paw.stretch.set(slow.id, 1.5)
  paw.stretch.pitch(slow.id, -2)
  for i, by in ipairs({ 1.25, 0.5, 1.0004, 12.5 }) do
    local clip = parts.Audio:add_clip({ name = "by", file = wav, start = 26.5 + 3.5 * i, length = 3 })
    paw.api.clip_set(clip.id, { stretch = math.min(by, 4), pitch = by })
  end
  for i, on in ipairs({ { true, true, true }, { true, false, true, false, true } }) do
    local stack = {}
    for k, is_on in ipairs(on) do
      stack[k] = { kind = "transpose", params = { semitones = k }, off = not is_on }
    end
    local clip = notes:add_clip({ name = "on", start = 26 + 4 * i, length = 3.5 })
    paw.api.clip_set(clip.id, { modifiers = stack })
  end
  paw.api.transport_seek(400)
  T.after(function() paw.api.transport_seek(0) end)
  paw.flush()
  T.settle()
  return parts
end

--- Put the state of `case` that the frame shows, each field to its
--- value or its default, so that a case does not depend on the one before
--- it: the size, the zoom, the scroll, the glyphs, the scale of a
--- waveform, the loop, a change of meter and tempo, the scope, the
--- cursor, the set of visual mode, the keys of visual mode, the
--- playhead, which group is folded and the colors of the groups. The
--- groups stay from the first case that names one, and the group Outer
--- around Band from the first case that names it, so those cases come
--- last.
--- The marks of two layers of the arrange view on the parts of
--- `timeline_song`, by the name of the layer. The set `true`: a clip lit,
--- a count and a sign at the end of clips, a mark on a head, a line down
--- the parts and a stretch of time with a word. The set `edges`: a sign of
--- a second layer over the count of the first, a mark at the end of a
--- head, a count too wide for its clip, a wide character, a word at the
--- start of a clip that the left edge cuts, and words on a stretch of time
--- of no length.
local function marks_on(parts, set)
  local function clip(part, name)
    for _, c in ipairs(paw.api.clip_list(part.id)) do
      if c.name == name then return c.id end
    end
  end
  local left, first = clip(parts.Lanes, "left"), clip(parts.Takes, "first")
  if set == "edges" then
    return {
      parity = {
        priority = 5,
        marks = {
          { clip = left, text = "3", style = "ExCurrent", place = "end" },
          { clip = clip(parts.Notes, "muted"), text = "112", style = "ExMatch", place = "end" },
          { clip = first, text = "音", style = "Annotation", place = "end" },
          { clip = clip(parts.Notes, "riff"), text = "long", style = "Annotation" },
          { part = parts.Notes.id, text = "◆", style = "ExMatch", place = "end" },
          { from = 10, to = 10, text = "x", style = "Annotation" },
          { from = 14, to = 14, text = "xy", style = "Annotation" },
        },
      },
      parity_over = {
        priority = 6,
        marks = { { clip = left, text = "9", style = "DiagnosticWarn", place = "end" } },
      },
    }
  end
  return {
    parity = {
      priority = 5,
      marks = {
        { clip = left, style = "ExMatch", place = "over" },
        { clip = left, text = "3", style = "ExCurrent", place = "end" },
        { clip = first, text = "E", style = "DiagnosticError", place = "end" },
        { clip = first, text = "start", style = "Annotation" },
        { part = parts.Notes.id, text = "▌", style = "ExCurrent" },
        { part = parts.Takes.id, style = "ExMatch", place = "over" },
        { from = 6, style = "SectionEdge", place = "over" },
        { from = 10, to = 12.5, text = "v", style = "Annotation", place = "end" },
      },
    },
  }
end

local function timeline_case(case, parts)
  local layers = case.marks and marks_on(parts, case.marks) or {}
  for _, name in ipairs({ "parity", "parity_over" }) do
    paw.view.set_marks("arrange", name, layers[name])
  end
  paw.opt.part_height, paw.opt.zoom, paw.opt.ascii = case.height, case.zoom, case.ascii == true
  paw.opt.wave_scale = case.db and "db" or "linear"
  for _, audio in ipairs(paw.api.clip_list(parts.Audio.id)) do
    paw.api.clip_set(audio.id, { muted = case.mute_audio == true })
  end
  if case.pixels then
    paw.api.ui_caps_set({ graphics = true, cell = { w = 8, h = 16 }, under = true })
  else
    paw.api.ui_caps_set({ graphics = false, cell = { w = 0, h = 0 } })
  end
  paw.opt.curve_glyphs = case.curve or "sextant"
  paw.api.lane_set_points(parts.volume, case.points or { { 0, -6 }, { 4, 0 }, { 8, -40 }, { 12, 3 }, { 30, -12 } })
  paw.api.lane_set(parts.volume, { enabled = not case.faint })
  paw.lanes.open(parts.Auto, case.lanes == true)
  paw.lanes.open(parts.Lanes, case.lanes == true)
  local audio_lane = paw.lanes.clip_lanes(parts.Lanes.id)[2]
  parts.arm = parts.arm or audio_lane.arm
  paw.api.lane_set(audio_lane.id, { arm = case.arm or parts.arm })
  for _, name in ipairs({ "Takes", "Vox" }) do
    paw.takes.show_lanes(parts[name].id, case.takes == name)
  end
  if case.group and not parts.Band then
    parts.Band = paw.groups.make({ parts.Notes, parts.Empty }, "Band")
    parts.Sound = paw.groups.make({ parts.Audio }, "Sound", true)
    parts.Voices = paw.groups.make({ parts.Vox }, "Voices", true)
  end
  if (case.group == "nested" or case.group == "outer") and not parts.Outer then
    parts.Outer = paw.groups.make({ parts.Band }, "Outer")
  end
  if parts.Band then
    paw.groups.fold(parts.Band, case.group == "folded")
    paw.groups.fold(parts.Sound, case.group == "sound")
    paw.groups.fold(parts.Voices, case.group == "voices")
  end
  if parts.Outer then paw.groups.fold(parts.Outer, case.group == "outer") end
  for _, name in ipairs({ "Band", "Outer" }) do
    if parts[name] then paw.api.part_set(parts[name].id, "color", (case.colours or {})[name]) end
  end
  paw.transport.loop_enabled = case.loop ~= nil
  if case.loop then
    paw.transport.loop_start, paw.transport.loop_end = case.loop[1], case.loop[2]
  end
  if case.meter then
    paw.tempo.set_signature(3, 3, 4)
    paw.tempo.set(16, 90)
  else
    paw.tempo.set_points({ { beat = 0, bpm = 120 } }, { { beat = 0, num = 4, den = 4 } })
  end
  paw.scope.widen(true)
  paw.folds.clear()
  for _, spec in ipairs(case.folds or {}) do
    local ids = nil
    for i, name in ipairs(spec.parts or {}) do
      ids = ids or {}
      ids[i] = parts[name].id
    end
    paw.folds.make({ kind = "range", from = spec[1], to = spec[2], parts = ids, name = spec.name })
  end
  if case.scope then
    paw.scope.enter({
      kind = "range",
      parts = paw.api.part_list(),
      from = case.scope[1],
      to = case.scope[2],
      name = "Verse",
    })
  end
  T.keys("<Esc><Esc>")
  local cursor = case.cursor or { "Empty", 0 }
  paw.cursor.set_part(parts[cursor[1]], cursor.lane and parts[cursor.lane])
  paw.cursor.set_beat(cursor[2])
  if case.chosen then paw.commands.exec("select clip[name^=" .. case.chosen .. "]") end
  if not case.curve_head and paw.ext.loaded.curvehead then paw.ext.unload("curvehead") end
  if case.curve_head then
    load_ext(
      "curvehead",
      [[paw.heads.define("curve", { render = function(ctx) ctx:text(1, 0, ctx.width - 2, "mine", "PartInfo") end })]]
    )
  end
  if case.visual then T.keys(case.visual) end
  paw.ui.views:get("arrange").scroll = case.scroll or 0
  paw.api.transport_seek(case.playhead or 400)
  T.advance_until(function()
    for _, clip in ipairs(paw.api.clip_list(parts.Vox.id)) do
      if paw.api.clip_get(clip.id).stretching then return false end
    end
    return true
  end, "the sounds that follow the tempo are made", 60000)
  require("paw.derived").run()
  paw.flush()
  T.settle()
end

test("the painter of the kernel draws the timelines of a window as the view draws them, cell for cell", function()
  local parts = timeline_song()
  T.after(function()
    paw.scope.widen(true)
    paw.folds.clear()
    paw.transport.loop_enabled = false
    paw.lanes.open(parts.Auto, false)
    paw.lanes.open(parts.Lanes, false)
    paw.takes.show_lanes(parts.Takes.id, false)
    paw.takes.show_lanes(parts.Vox.id, false)
    paw.ui.views:get("arrange").kernel_paints = true
    paw.view.set_marks("arrange", "parity", nil)
    paw.view.set_marks("arrange", "parity_over", nil)
    paw.api.ui_caps_set({ graphics = false, cell = { w = 0, h = 0 } })
  end)
  -- Each row names a change of the painter that fails it.
  local cases = {
    -- `cell` without its EDGE; the half blocks of `wave::cells` as full
    -- blocks; no link mark, no `offline ·`, no mark of the takes, no warp
    -- tick, no `♩` badge, no `×1.5 -2st` badge, no `+3` or `ƒ4` of the
    -- modifiers
    { width = 120, height = 3, zoom = 2 },
    -- `LaneLoop` drawn as `Lane`; `LaneBeat` from 2 columns a beat
    { width = 120, height = 4, zoom = 4, loop = { 4, 9 } },
    -- the modifiers of a clip left out of its title
    { width = 140, height = 3, zoom = 8 },
    -- the stretch at 1.25, 0.5, 1.0004 and 4 and the pitch at 12.5 not as
    -- `%.3g` writes them; three modifiers that are on as `ƒ3`; a stack of
    -- five with three on as `ƒ5`
    { width = 140, height = 3, zoom = 8, scroll = 29 },
    -- `ascii` of the description ignored in `wave::cells`
    { width = 100, height = 2, zoom = 1.5, scroll = 3, ascii = true },
    -- `along` without `max(1)`
    { width = 60, height = 3, zoom = 0.75 },
    -- the `_cur` hue of the cursor's clip
    { width = 140, height = 5, zoom = 8, scroll = 20, cursor = { "Notes", 23 } },
    -- `Member::Primary` as `Visual`
    { width = 120, height = 3, zoom = 2, chosen = "ri" },
    -- `cut_in` drawn at `cut_out`
    { width = 120, height = 3, zoom = 3, scope = { 3, 14 } },
    -- the edges of the scope not over the cursor of the view
    { width = 120, height = 3, zoom = 3, scope = { 3, 14 }, cursor = { "Notes", 15 } },
    -- the title row drawn on a row of one line as two
    { width = 120, height = 1, zoom = 2.5, scroll = 1 },
    -- `+ 48.0` as `+ 60.0` in `wave::reach`
    { width = 120, height = 4, zoom = 2, db = true },
    -- a bar line on each fourth beat whatever the meter (`time::grid_lines`)
    { width = 120, height = 3, zoom = 2, meter = true },
    -- the columns of the clips (`covered`) one off: the playhead on the
    -- last column of a clip, then on the gap just after it
    { width = 120, height = 3, zoom = 2, playhead = 21 },
    { width = 120, height = 3, zoom = 2, playhead = 21.5 },
    -- a range of whole parts without its heads, a range of time one cell
    -- off, the edges of the scope under a range
    { width = 120, height = 3, zoom = 2, cursor = { "Notes", 2 }, visual = "Vj" },
    { width = 120, height = 3, zoom = 3, scope = { 3, 14 }, cursor = { "Audio", 12 }, visual = "vllllj" },
    { width = 120, height = 3, zoom = 2, lanes = true },
    -- marks on a clip, a head and a stretch of time (`painter/marks.rs`):
    -- clip marks under the cursor, cut at the left edge, after a fold
    { width = 120, height = 3, zoom = 2, marks = true },
    { width = 120, height = 3, zoom = 2, marks = true, cursor = { "Takes", 2 } },
    { width = 100, height = 2, zoom = 1.5, scroll = 3, marks = true },
    { width = 120, height = 3, zoom = 2, marks = true, folds = { { 6, 9 } } },
    { width = 120, height = 3, zoom = 2, marks = "edges" },
    { width = 100, height = 2, zoom = 1.5, scroll = 3, marks = "edges" },
    -- the curve of the volume on the cursor's part: no `covered` columns,
    -- `+ 60.0` as `+ 66.0`, a curve on a row of one line, the kept row
    -- after the points change, `Faint` as `Automation` for a lane that is
    -- off
    { width = 120, height = 3, zoom = 2, cursor = { "Auto", 6 } },
    { width = 120, height = 3, zoom = 2, cursor = { "Auto", 6 }, points = { { 0, -30 }, { 16, 0 } } },
    { width = 100, height = 2, zoom = 1.5, scroll = 3, cursor = { "Auto", 6 }, curve = "braille" },
    { width = 120, height = 4, zoom = 3, cursor = { "Auto", 6 }, ascii = true },
    { width = 120, height = 1, zoom = 2, cursor = { "Auto", 6 } },
    { width = 120, height = 3, zoom = 2, cursor = { "Auto", 6 }, faint = true },
    { width = 120, height = 3, zoom = 3, lanes = true, curve = "braille" },
    { width = 100, height = 2, zoom = 1.5, lanes = true, ascii = true },
    { width = 120, height = 3, zoom = 2, lanes = true, cursor = { "Auto", 4, lane = "volume" }, scope = { 3, 14 } },
    { width = 120, height = 3, zoom = 2, lanes = true, cursor = { "Auto", 6 }, playhead = 5 },
    { width = 120, height = 3, zoom = 2, lanes = true, cursor = { "Auto", 6.5, lane = "pan" } },
    { width = 120, height = 3, zoom = 2, takes = "Takes" },
    { width = 120, height = 2, zoom = 3, takes = "Takes", ascii = true, scope = { 1, 9 } },
    { width = 120, height = 1, zoom = 2, takes = "Takes", lanes = true },
    { width = 120, height = 3, zoom = 2, takes = "Takes", cursor = { "Takes", 2 }, visual = "j" },
    { width = 120, height = 3, zoom = 2, takes = "Takes", cursor = { "Takes", 7 }, visual = "jj", playhead = 6.5 },
    { width = 140, height = 3, zoom = 4, lanes = true, cursor = { "Lanes", 2 }, visual = "j" },
    { width = 60, height = 3, zoom = 2, lanes = true, cursor = { "Lanes", 2 }, visual = "jj", playhead = 1.5 },
    { width = 120, height = 3, zoom = 2, takes = "Takes", cursor = { "Takes", 2 }, visual = "Vj" },
    { width = 140, height = 3, zoom = 2, lanes = true, arm = { armed = true, input = "1/2" } },
    -- the waveform of a take that does not play read as the clip's own, or
    -- without the warp marker of the clip
    { width = 120, height = 3, zoom = 2, takes = "Vox" },
    { width = 100, height = 2, zoom = 1.5, takes = "Vox", ascii = true, db = true },
    -- the waveforms in pixels: a picture where the view keeps none, one
    -- column off, the cells of its body not blank, the color of a take that
    -- plays on one that does not, the clip cut at the left edge, a muted
    -- clip faint
    { width = 120, height = 3, zoom = 2, pixels = true },
    { width = 120, height = 3, zoom = 2, pixels = true, mute_audio = true },
    { width = 120, height = 3, zoom = 2, takes = "Vox", pixels = true },
    { width = 100, height = 2, zoom = 1.5, scroll = 3, takes = "Vox", pixels = true },
    {
      width = 120,
      height = 3,
      zoom = 2,
      takes = "Takes",
      cursor = { "Takes", 2 },
      visual = "jvl",
      declined = "a range of time with the cursor on a lane",
    },
    {
      width = 120,
      height = 3,
      zoom = 2,
      lanes = true,
      cursor = { "Auto", 4, lane = "volume" },
      visual = "vll",
      declined = "a range of time with the cursor on a lane",
    },
    {
      width = 120,
      height = 3,
      zoom = 2,
      lanes = true,
      cursor = { "Auto", 4, lane = "volume" },
      visual = "vm",
      declined = "points of a lane chosen",
    },
    {
      width = 120,
      height = 3,
      zoom = 2,
      lanes = true,
      curve_head = true,
    },
    {
      width = 120,
      height = 3,
      zoom = 2,
      lanes = true,
      curve_head = true,
      cursor = { "Auto", 4, lane = "volume" },
    },
    { width = 120, height = 3, zoom = 2, group = "open", cursor = { "Vox", 0 } },
    { width = 120, height = 3, zoom = 2, group = "open", cursor = { "Vox", 0 }, colours = { Band = "#3080c0" } },
    { width = 120, height = 3, zoom = 2, group = "open", cursor = { "Band", 2 } },
    { width = 120, height = 3, zoom = 2, group = "folded", cursor = { "Vox", 0 } },
    { width = 120, height = 2, zoom = 3, group = "folded", cursor = { "Vox", 0 }, ascii = true },
    { width = 120, height = 3, zoom = 3, group = "folded", cursor = { "Vox", 4 }, scope = { 3, 14 } },
    { width = 120, height = 3, zoom = 2, group = "sound", cursor = { "Vox", 0 } },
    { width = 120, height = 2, zoom = 3, group = "sound", cursor = { "Vox", 2 }, ascii = true },
    { width = 120, height = 3, zoom = 2, group = "voices", cursor = { "Notes", 0 } },
    { width = 120, height = 1, zoom = 2, group = "sound", cursor = { "Notes", 0 } },
    { width = 120, height = 3, zoom = 2, group = "nested", cursor = { "Vox", 0 }, colours = { Outer = "#c05030" } },
    { width = 120, height = 3, zoom = 2, group = "outer", cursor = { "Vox", 0 }, colours = { Outer = "#c05030" } },
    { width = 120, height = 3, zoom = 2, group = "nested", cursor = { "Notes", 0 }, visual = "Vjzf" },
    { width = 120, height = 3, zoom = 2, folds = { { 4, 10 } }, name = "a clip cut at a fold" },
    { width = 120, height = 3, zoom = 2, folds = { { 0, 3 } }, playhead = 1, name = "a fold at beat 0" },
    { width = 120, height = 3, zoom = 2, folds = { { 2, 4 }, { 4, 7 } }, playhead = 9, name = "two folds that touch" },
    {
      width = 120,
      height = 3,
      zoom = 2,
      takes = "Takes",
      folds = { { 1, 3 } },
      declined = "a clip of a take or source lane across a time fold",
    },
    {
      width = 120,
      height = 3,
      zoom = 4,
      scroll = 2,
      folds = { { 3, 5 }, { 7, 20, name = "Bridge" } },
      cursor = { "Notes", 8 },
    },
    { width = 100, height = 2, zoom = 1.5, folds = { { 1, 3 } }, ascii = true, loop = { 2, 9 }, playhead = 2 },
    { width = 100, height = 2, zoom = 1.5, folds = { { 1, 3 } }, playhead = 5, name = "the playhead after a fold" },
    {
      width = 120,
      height = 3,
      zoom = 3,
      folds = { { 4, 6 } },
      scope = { 3, 14 },
      cursor = { "Audio", 12 },
      playhead = 12,
    },
    { width = 120, height = 4, zoom = 2, folds = { { 2, 6 } }, lanes = true },
    { width = 120, height = 3, zoom = 2, folds = { { 4, 10 } }, group = "folded", cursor = { "Vox", 0 } },
    { width = 120, height = 3, zoom = 2, folds = { { 4, 10 } }, group = "open", cursor = { "Band", 2 } },
    {
      width = 120,
      height = 3,
      zoom = 2,
      folds = { { 2, 12, parts = { "Notes", "Audio" } } },
      cursor = { "Notes", 3 },
      name = "the cursor inside a block",
    },
    { width = 120, height = 1, zoom = 2, folds = { { 2, 12, parts = { "Notes", "Audio", "Vox", "Empty" } } } },
    { width = 60, height = 2, zoom = 3, folds = { { 0, 6, parts = { "Audio" }, name = "Intro" } }, ascii = true },
    {
      width = 120,
      height = 3,
      zoom = 2,
      folds = { { 4, 6 }, { 8, 14, parts = { "Notes", "Vox" } } },
      cursor = { "Vox", 9 },
    },
  }
  for _, case in ipairs(cases) do
    local what = string.format("%d columns, %d rows, zoom %g", case.width, case.height, case.zoom)
    if case.playhead then what = what .. ", the playhead at " .. case.playhead end
    if case.name then what = what .. ", " .. case.name end
    for _, key in ipairs({
      "scroll",
      "ascii",
      "loop",
      "cursor",
      "chosen",
      "scope",
      "db",
      "meter",
      "visual",
      "lanes",
      "curve",
      "curve_head",
      "takes",
      "pixels",
      "mute_audio",
      "arm",
      "group",
      "colours",
      "folds",
    }) do
      if case[key] then what = what .. ", " .. key end
    end
    if case.group then what = what .. " " .. case.group end
    timeline_case(case, parts)
    local lua, kernel, declined = frames(case.width)
    eq(declined, case.declined, "what the painter declines at " .. what)
    eq(kernel.text, lua.text, "the text at " .. what)
    eq(kernel.cells, lua.cells, "the cells at " .. what)
    if not case.declined then eq(kernel.caret, lua.caret, "the cursor on the screen at " .. what) end
    eq(kernel.pictures, lua.pictures, "the waveforms in pixels at " .. what)
    eq(#lua.pictures > 0, case.pixels == true, "a waveform in pixels at " .. what)
  end
end)

--- A song with a subproject: Lead, then Row, which plays the subproject
--- Bridge in two blocks (the second from beat 2 of Bridge), then After.
--- Bridge holds Piano and Bass, each with notes. Gives the parts by name.
local function nest_song(blocks)
  fresh()
  paw.cmd("view.only")
  local api = paw.api
  local parts = {}
  for _, name in ipairs({ "Lead", "Row", "After" }) do
    parts[name] = paw.add_part({ name = name }).id
  end
  local notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 67, start = 2, length = 1 } }
  api.clip_add(parts.Lead, { name = "lead", start = 0, length = 6, notes = notes })
  parts.nest = api.nest_add({ name = "Bridge", length = 16 })
  parts.Piano = api.part_add({ name = "Piano", nest = parts.nest })
  parts.Bass = api.part_add({ name = "Bass", nest = parts.nest })
  api.clip_add(parts.Piano, { name = "keys", start = 0, length = 4, notes = notes })
  api.clip_add(parts.Bass, { name = "low", start = 2, length = 6, notes = { { pitch = 36, start = 1, length = 3 } } })
  for _, block in ipairs(blocks or { { start = 4, length = 8 }, { start = 16, length = 6, offset = 2 } }) do
    api.clip_add(
      parts.Row,
      { name = "Bridge", nest = parts.nest, start = block.start, length = block.length, offset = block.offset }
    )
  end
  paw.flush()
  return parts
end

test("the painter of the kernel draws a subproject in place as the view draws it, cell for cell", function()
  local parts = nest_song()
  local unicode = paw.draw.glyphs.unicode
  local nest_guide = unicode.nest_guide
  T.after(function()
    paw.scope.widen(true)
    unicode.nest_guide = nest_guide
    paw.opt.ascii = not paw.opt.ascii
    paw.opt.ascii = false
    paw.draw.use_glyphs()
    paw.ui.views:get("arrange").kernel_paints = true
  end)
  local cases = {
    { width = 120, height = 3, zoom = 2 },
    { width = 60, height = 2, zoom = 1.5, ascii = true },
    { width = 120, height = 3, zoom = 2, open = true },
    { width = 120, height = 3, zoom = 2, open = true, cursor = { "Piano", 5 } },
    { width = 120, height = 4, zoom = 3, open = true, scroll = 6 },
    { width = 120, height = 1, zoom = 2, open = true },
    { width = 100, height = 2, zoom = 1.5, open = true, ascii = true },
    { width = 120, height = 3, zoom = 2, open = true, scope = { 2, 14 } },
    { width = 120, height = 3, zoom = 2, open = true, letter = true },
    { width = 120, height = 3, zoom = 2, open = true, blocks = { { start = 4, length = 0.5 } } },
    { width = 120, height = 3, zoom = 2, open = true, blocks = { { start = 4, length = 1 } } },
    {
      width = 120,
      height = 3,
      zoom = 2,
      open = true,
      blocks = { { start = 4, length = 4 }, { start = 8, length = 4 } },
    },
    { width = 120, height = 3, zoom = 2, open = true, blocks = { { start = 4, length = 2 } } },
    { width = 20, height = 3, zoom = 2, open = true, scroll = 6, blocks = { { start = 2, length = 16 } } },
    {
      width = 120,
      height = 3,
      zoom = 2,
      open = true,
      wide_glyph = true,
      declined = "the view gives no glyphs and no hues",
    },
    {
      width = 120,
      height = 3,
      zoom = 2,
      open = true,
      nest_head = true,
    },
  }
  for _, case in ipairs(cases) do
    local what = string.format("%d columns, %d rows, zoom %g", case.width, case.height, case.zoom)
    for _, key in ipairs({ "open", "ascii", "cursor", "scroll", "scope", "letter", "nest_head", "blocks", "wide_glyph" }) do
      if case[key] then what = what .. ", " .. key end
    end
    if case.blocks then parts = nest_song(case.blocks) end
    paw.opt.part_height, paw.opt.zoom, paw.opt.ascii = case.height, case.zoom, case.ascii == true
    if unicode.nest_guide ~= (case.wide_glyph and "┆┆" or nest_guide) then
      unicode.nest_guide = case.wide_glyph and "┆┆" or nest_guide
      paw.opt.ascii = not paw.opt.ascii
      paw.opt.ascii = case.ascii == true
    end
    paw.scope.widen(true)
    if case.letter then
      load_ext("nestkind", [[paw.nest.define_kind("pattern", { letter = "P" })]])
      paw.api.nest_set(parts.nest, { kind = "pattern" })
    end
    if case.nest_head then
      load_ext(
        "nesthead",
        [[paw.heads.define("nest", { render = function(ctx) ctx:text(1, 0, ctx.width - 2, "mine", "PartInfo") end })]]
      )
    end
    if paw.nest.is_open(parts.Row) ~= (case.open == true) then
      paw.cursor.set_part(parts.Row)
      T.keys("za")
    end
    if case.scope then
      paw.scope.enter({
        kind = "range",
        parts = paw.api.part_list(),
        from = case.scope[1],
        to = case.scope[2],
        name = "Verse",
      })
    end
    local cursor = case.cursor or { "Lead", 0 }
    paw.cursor.set_part(parts[cursor[1]])
    paw.cursor.set_beat(cursor[2])
    paw.ui.views:get("arrange").scroll = case.scroll or 0
    paw.flush()
    T.settle()
    local lua, kernel, declined = frames(case.width)
    eq(declined, case.declined, "what the painter declines at " .. what)
    eq(kernel.text, lua.text, "the text at " .. what)
    eq(kernel.cells, lua.cells, "the cells at " .. what)
    eq(kernel.hits, lua.hits, "the cells of the heads that a press reaches at " .. what)
  end
end)

--- The song of `nest_song` with a subproject inside the subproject:
--- Bridge holds Hold, which plays the subproject Inner from beat 2 of
--- Bridge for 4 beats. Inner holds Deep, with notes.
local function deep_song()
  local parts = nest_song()
  local api = paw.api
  parts.inner = api.nest_add({ name = "Inner", length = 8 })
  parts.Deep = api.part_add({ name = "Deep", nest = parts.inner })
  api.clip_add(
    parts.Deep,
    { name = "deep", start = 0, length = 3, notes = { { pitch = 64, start = 0.5, length = 2 } } }
  )
  parts.Hold = api.part_add({ name = "Hold", nest = parts.nest })
  api.clip_add(parts.Hold, { name = "Inner", nest = parts.inner, start = 2, length = 4 })
  paw.flush()
  return parts
end

--- Put the state of `case` that the window of a subproject shows, each
--- field to its value or its default: the size, the zoom, the glyphs, the
--- song's meter, the own time of Bridge, the loop, the playhead, the fold
--- of parts, the time fold, the group, then the subprojects that the
--- window enters (Bridge by the block at `block`, then Inner at `depth`
--- 2), the cursor and the scroll. The group stays from the first case
--- that names one, so those cases come last.
local function nested_case(case, parts)
  local api = paw.api
  paw.opt.part_height, paw.opt.zoom, paw.opt.ascii = case.height or 3, case.zoom or 2, case.ascii == true
  paw.scope.widen(true)
  paw.folds.clear()
  if case.meter then
    paw.tempo.set_points({ { beat = 0, bpm = 120 } }, { { beat = 0, num = 3, den = 4 } })
  else
    paw.tempo.set_points({ { beat = 0, bpm = 120 } }, { { beat = 0, num = 4, den = 4 } })
  end
  api.nest_set(parts.nest, {
    tempo = case.own and { mode = "own", points = { { beat = 0, bpm = 90 } } } or { mode = "follow" },
    meter = case.own and { mode = "own", changes = { { beat = 0, num = 5, den = 4 } } } or { mode = "follow" },
  })
  paw.transport.loop_enabled = case.loop ~= nil
  if case.loop then
    paw.transport.loop_start, paw.transport.loop_end = case.loop[1], case.loop[2]
  end
  T.keys("<Esc><Esc>")
  paw.cursor.set_part(parts.Row)
  paw.cursor.set_beat(case.block or 5)
  T.keys("znn")
  if case.depth == 2 then
    paw.cursor.set_part(parts.Hold)
    paw.cursor.set_beat(3)
    T.keys("znn")
  end
  if case.group and not parts.Duo then
    parts.Duo = paw.groups.make({ paw.part(parts.Piano), paw.part(parts.Bass) }, "Duo")
  end
  if parts.Duo then paw.groups.fold(parts.Duo, case.group == "folded") end
  if case.fold then
    paw.folds.make({ kind = "range", from = 0, to = 16, parts = { parts.Piano, parts.Bass }, name = "Pair" })
  end
  if case.time_fold then paw.folds.make({ kind = "range", from = case.time_fold[1], to = case.time_fold[2] }) end
  local cursor = case.cursor or { case.depth == 2 and "Deep" or "Piano", 0 }
  paw.cursor.set_part(parts[cursor[1]])
  paw.cursor.set_beat(cursor[2])
  paw.ui.views:get("arrange").scroll = case.scroll or 0
  api.transport_seek(case.playhead or 400)
  paw.flush()
  T.settle()
end

test("the painter of the kernel draws the window of a subproject as the view draws it, cell for cell", function()
  local parts = deep_song()
  T.after(function()
    paw.scope.widen(true)
    paw.folds.clear()
    paw.transport.loop_enabled = false
    paw.api.transport_seek(0)
    paw.opt.ascii = false
    paw.ui.views:get("arrange").kernel_paints = true
  end)
  local cases = {
    { name = "inside Bridge", width = 120 },
    { name = "inside Bridge by its second block", width = 120, block = 17 },
    { name = "inside Bridge in a song of 3/4", width = 120, meter = true },
    { name = "inside Bridge with its own tempo and meter", width = 120, own = true, meter = true },
    { name = "inside Bridge, scrolled, the cursor on Bass", width = 100, scroll = 3, cursor = { "Bass", 3 } },
    { name = "inside Bridge in ascii", width = 60, height = 2, zoom = 1.5, ascii = true },
    { name = "inside Bridge with a loop and the playhead", width = 120, loop = { 6, 10 }, playhead = 7 },
    { name = "inside Bridge with a closed fold of its parts", width = 120, fold = true },
    {
      name = "inside Bridge with a time fold and the cursor on it",
      width = 120,
      time_fold = { 1, 3 },
      cursor = { "Piano", 2 },
    },
    { name = "inside Inner", width = 120, depth = 2 },
    { name = "inside Inner with its own time above it", width = 120, depth = 2, own = true, meter = true },
    { name = "inside Inner with a time fold", width = 120, depth = 2, time_fold = { 1, 2 } },
    { name = "inside Bridge with a group", width = 120, group = "open" },
    { name = "inside Bridge with a folded group", width = 120, group = "folded" },
  }
  for _, case in ipairs(cases) do
    nested_case(case, parts)
    local lua, kernel, declined = frames(case.width)
    eq(declined, nil, "what the painter declines " .. case.name)
    eq(kernel.text, lua.text, "the text " .. case.name)
    eq(kernel.cells, lua.cells, "the cells " .. case.name)
    eq(kernel.hits, lua.hits, "the cells of the heads that a press reaches " .. case.name)
    eq(kernel.caret, lua.caret, "the cursor on the screen " .. case.name)
  end
end)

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

--- `w` is a motion of the kernel in the arrange view: a map of `w` in the
--- scope of the keys of a head must win on its rows and only there.
test("a key on the row that j moved onto in the kernel finds the keys of the head of that row", function()
  kind_song()
  T.keys("<Esc><Esc>")
  local ran = 0
  paw.keymap.set("w", function() ran = ran + 1 end, { view = "arrange.head.testhead" })
  T.after(function() paw.keymap.del("w", { view = "arrange.head.testhead" }) end)
  T.input("jw")
  local on_head = ran
  T.input("jw")
  eq({ on_head, ran }, { 1, 1 }, "w ran the map on the head's row, and not on the row after it")
end)

test(
  "a key of the head of a part finds its keys at once after the kind of the part changes, and not after the change is undone",
  function()
    local _, _, last, state = kind_song()
    T.keys("<Esc><Esc>")
    T.input("jj")
    eq(paw.cursor.part_id(), last.id, "the cursor is on the last part")
    paw.part_kinds.set(last, "testkind")
    T.input("\\x")
    eq(table.concat(state.said, ","), "Last", "the key of the new head runs on its row")
    T.input("u\\x")
    eq(table.concat(state.said, ","), "Last", "after u the row has the default head and the key does nothing")
  end
)

test("a key of a head that failed does nothing, because the row shows the default head", function()
  fresh()
  paw.cmd("view.only")
  paw.opt.head_limit = 0
  local state = { said = 0, fail = false }
  package.loaded.heads_out = state
  T.after(function() package.loaded.heads_out = nil end)
  load_ext(
    "headout",
    [[
local state = package.loaded.heads_out
paw.heads.define("out", {
  stamp = function() return tostring(state.fail) end,
  render = function(ctx)
    if state.fail then error("boom") end
    ctx:line(0, { "name" }, {})
  end,
  keys = { { lhs = "x", run = function() state.said = state.said + 1 end, desc = "Say" } },
})
paw.kinds.define("part", "outkind", { title = "Out part", head = "out" })
]]
  )
  local first = paw.add_part({ name = "First" })
  local broken = paw.part_kinds.add("outkind", { name = "Broken" })
  paw.cursor.set_part(first)
  T.keys("<Esc><Esc>")
  T.screen(100, 20)
  T.input("j\\x")
  eq(state.said, 1, "the key of the head runs while the head works")
  state.fail = true
  T.screen(100, 20)
  eq(paw.heads.out.out ~= nil, true, "the head is out")
  T.input("\\x")
  eq({ state.said, paw.cursor.part_id() }, { 1, broken.id }, "the key does nothing once the head is out")
end)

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

test(
  "the cache of the heads that the view draws: after j only the two heads that the cursor left and reached draw again",
  function()
    three_parts()
    paw.ui.views:get("arrange").kernel_paints = false
    T.after(function() paw.ui.views:get("arrange").kernel_paints = true end)
    T.keys("<Esc><Esc>")
    paw.cursor.set_part(paw.api.part_list()[1])
    T.screen(100, 20)
    T.screen(100, 20)
    local before = paw.heads.draws
    T.keys("j")
    T.screen(100, 20)
    eq(paw.heads.draws - before, 2, "two heads drew again")
  end
)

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

test(
  "a head of an extension shows in the window that the kernel draws, with a new stamp on the next whole frame",
  function()
    fresh()
    paw.cmd("view.only")
    paw.opt.head_limit = 0
    local file = T.scratch .. "/heads-stamp.txt"
    T.write_file(file, "one")
    local first = paw.add_part({ name = "First" })
    paw.add_part({ name = "Second" })
    T.keys("<Esc><Esc>")
    paw.cursor.set_part(first)
    load_ext(
      "headdefault",
      string.format(
        [[local function word()
        local f = io.open(%q)
        local text = f:read("*a")
        f:close()
        return text
      end
      paw.heads.define("default", {
        stamp = word,
        render = function(ctx) ctx:text(1, 0, ctx.width - 2, "my head " .. word(), "PartInfo") end,
      })]],
        file
      )
    )
    local function shown(word)
      local _, count = table.concat(paw.api.ui_screen_snapshot().text, "\n"):gsub("my head " .. word, "")
      return count
    end
    T.input("j")
    eq({ declined_now(), shown("one") }, { nil, 2 }, "the kernel draws the head of the extension on each part")
    T.write_file(file, "two")
    paw.ui.redraw()
    T.input({})
    eq({ declined_now(), shown("two") }, { nil, 2 }, "the whole frame shows the new stamp")
    paw.ext.unload("headdefault")
    T.input({})
    eq({ declined_now(), shown("two") }, { nil, 0 }, "the heads of paw come back")
  end
)

--- A dense song at 1 column a beat: ten parts with clips of notes over 64
--- beats, two of them set off their defaults, one muted, one with a solo,
--- one armed, and the cursor on Bass.
local function dense_song()
  fresh()
  paw.cmd("view.only")
  paw.ui.views:get("arrange").scroll = 0
  paw.opt.part_height, paw.opt.zoom = 2, 1
  local parts = {}
  for _, name in ipairs({ "Kick", "Snare", "Hats", "Bass", "Keys", "Pad", "Lead", "Vox", "Gtr", "FX" }) do
    local part = paw.add_part({ name = name })
    parts[name] = part
    for start = 0, 48, 16 do
      part:add_clip({
        name = name:lower(),
        start = start,
        length = 16,
        notes = { { pitch = 60, start = 0, length = 2 } },
      })
    end
  end
  parts.Keys.volume, parts.Gtr.pan = -6, 0.4
  parts.Pad.mute, parts.Lead.solo, parts.Vox.armed = true, true, true
  paw.cursor.set_part(parts.Bass)
  paw.flush()
  return parts
end

test("on a dense song, a head shows off switches and default values only on the cursor row", function()
  dense_song()
  expect_screen("dense_187", 187, 56)
end)

test("on a row of one line, a long name takes the columns that show nothing, and a press on it selects", function()
  T.start()
  paw.opt.part_height = 1
  local first = paw.add_part({ name = "Oboe" })
  local names = { "Violins I solo", "Violins II loud", "Violins III armed" }
  local parts = {}
  for i, name in ipairs(names) do
    parts[i] = paw.add_part({ name = name })
  end
  parts[2].volume, parts[3].armed = -6, true
  paw.cursor.set_part(first)
  paw.flush()
  local rows = {}
  for line in T.screen(120, 20):gmatch("[^\n]+") do
    rows[#rows + 1] = line
  end
  local function row_of(text)
    for y, line in ipairs(rows) do
      local x = line:find(text, 1, true)
      if x then return y - 1, paw.api.str_width(line:sub(1, x - 1)), line end
    end
  end
  local y, x = row_of("Violins I solo")
  eq(y ~= nil, true, "the whole name shows on a row with nothing after it: " .. table.concat(rows, "\n"))
  eq(select(3, row_of("-6.0")):find("Violins II loud", 1, true), nil, "a volume that shows keeps its columns")
  T.click(x + 12, y)
  eq(paw.cursor.part_id(), parts[1].id, "a press on the end of the name goes to the part")
  eq(parts[1].mute or parts[1].solo or parts[1].armed or false, false, "and switches nothing")
end)

--- The colours of each cell of a frame of `width` by `height`, as the
--- `Debug` text of their foreground and background.
local function cell_colours(width, height)
  local out = {}
  for y, cells in ipairs(paw.api.ui_frame_snapshot(width, height).cells) do
    for ch, fg, bg in cells:gmatch("Cell { ch: '(.-)', fg: (.-), bg: (.-), attrs: %d+ }") do
      out[#out + 1] = { y = y, ch = ch, fg = fg, bg = bg }
    end
  end
  return out
end

--- Whether the `Debug` text of a 24-bit colour is a gray of the theme: its
--- channels differ by 24 or less.
local function is_gray(colour)
  local r, g, b = colour:match("^Rgb%((%d+), (%d+), (%d+)%)$")
  if not r then return false end
  r, g, b = tonumber(r), tonumber(g), tonumber(b)
  return math.max(r, g, b) - math.min(r, g, b) <= 24
end

local sixteen_blues = { ["Indexed(4)"] = true, ["Indexed(12)"] = true }

test("at 16 colours the dense song shows no gray of the theme as blue", function()
  dense_song()
  local depth = paw.opt.termcolors
  T.after(function() paw.opt.termcolors = depth end)
  paw.opt.termcolors = "true"
  local full = cell_colours(187, 56)
  paw.opt.termcolors = 16
  local sixteen, wrong = cell_colours(187, 56), {}
  for i, cell in ipairs(full) do
    for _, side in ipairs({ "fg", "bg" }) do
      local shown = sixteen[i][side]
      if is_gray(cell[side]) and sixteen_blues[shown] and cell.ch ~= " " then
        wrong[#wrong + 1] = string.format("row %d %s: %s %s as %s", cell.y, cell.ch, side, cell[side], shown)
      end
    end
  end
  eq(#full, 187 * 56, "a cell of 24-bit colour for each cell")
  eq(wrong, {}, "the cells whose gray shows as blue")
  expect_screen("dense_187_16", 187, 56)
end)

test("names of wide characters and stacked marks keep the columns after them in place", function()
  fresh()
  paw.cmd("view.only")
  paw.ui.views:get("arrange").scroll = 0
  paw.opt.part_height, paw.opt.zoom = 1, 1
  local names = {
    "ที่นี่ดี",
    "हिन्दी",
    "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t",
    "合\u{301}唱パート",
    "q\u{323}\u{301}x\u{20dd}",
  }
  for _, name in ipairs(names) do
    local part = paw.add_part({ name = name })
    part:add_clip({ name = name, start = 0, length = 16 })
    part:add_clip({ name = "next", start = 16, length = 8 })
  end
  paw.flush()
  expect_screen("stacked_marks", 80, 16, { rows = { 1, 7 }, cols = { 1, 80 } })
end)

--- The background of the first letter of the clip named `name` on a
--- screen of 120 by 20, or nil where no clip has the name.
local function clip_ground(name)
  local frame = paw.api.ui_frame_snapshot(120, 20)
  for _, line in ipairs(frame.cells) do
    local text, grounds = {}, {}
    for ch, bg in line:gmatch("Cell { ch: '(.-)', fg: .-, bg: (.-), attrs: %d+ }") do
      text[#text + 1], grounds[#grounds + 1] = ch, bg
    end
    local at = table.concat(text):find(name, 1, true)
    if at then return grounds[at] end
  end
end

test("the clips of a part that the mix silences are faint as M, s and u change it", function()
  fresh()
  paw.cmd("view.only")
  paw.opt.part_height, paw.opt.zoom = 2, 2
  local parts = {}
  for _, name in ipairs({ "Keys", "Bass", "Pad" }) do
    parts[name] = paw.add_part({ name = name })
    parts[name]:add_clip({
      name = "q" .. name,
      start = 0,
      length = 16,
      notes = { { pitch = 60, start = 0, length = 1 } },
    })
  end
  paw.cursor.set_beat(30)
  paw.flush()
  T.keys("<Esc><Esc>")
  local plain = {}
  for name in pairs(parts) do
    plain[name] = clip_ground("q" .. name)
  end
  local function faint()
    local out = {}
    for _, name in ipairs({ "Keys", "Bass", "Pad" }) do
      out[#out + 1] = clip_ground("q" .. name) ~= plain[name] and name or nil
    end
    return table.concat(out, " ")
  end
  local rows = {
    { "Keys", "M", "Keys" },
    { "Bass", "s", "Keys Pad" },
    { "Bass", "u", "Keys" },
    { "Keys", "u", "" },
  }
  for _, row in ipairs(rows) do
    paw.cursor.set_part(parts[row[1]])
    paw.cursor.set_beat(30)
    T.keys(row[2])
    eq(faint(), row[3], row[2] .. " on " .. row[1] .. ": the parts whose clips are faint")
  end
end)

test("while paw records, the painter of the kernel draws the red playhead as the view draws it", function()
  three_parts()
  paw.api.transport_seek(2)
  paw.transport.recording = true
  T.after(function() paw.transport.recording = false end)
  local lua, kernel = frames(100)
  eq(kernel.cells, lua.cells, "the cells of the frame")
  local r, g, b = require("paw.theme").palette.red:match("#(%x%x)(%x%x)(%x%x)")
  local red = string.format("fg: Rgb(%d, %d, %d)", tonumber(r, 16), tonumber(g, 16), tonumber(b, 16))
  eq(table.concat(kernel.cells):find(red, 1, true) ~= nil, true, "the playhead is red")
end)

--- The status line and the key bar of a screen of `width` by `height`,
--- one row each, with runs of spaces made into one.
local function bottom(width, height)
  local lines = paw.api.ui_snapshot(width or 187, height or 56)
  local rows = {}
  for i = #lines - 1, #lines do
    rows[#rows + 1] = (lines[i]:gsub("%s+", " "))
  end
  return table.concat(rows, "\n")
end

--- The dense song at rest: normal mode, no float, nothing pending. Gives
--- the bottom rows to compare after each state.
local function dense_at_rest()
  dense_song()
  T.keys("<Esc><Esc>")
  paw.ui.message = nil
  eq(paw.keymap.pending(), "", "nothing waits at rest")
  eq(paw.ui.float, nil, "no float at rest")
  return bottom()
end

--- Whether `text` has `part` in plain form.
local function has(text, part) return text:find(part, 1, true) ~= nil end

test("on the dense song, a count and an operator show once and leave no hint after Esc", function()
  local rest = dense_at_rest()
  T.input("3d")
  local shown = bottom()
  eq(
    { has(shown, "PENDING"), has(shown, " 3d "), has(shown, "motions"), has(shown, "<Esc> cancel") },
    { true, true, true, true },
    "3d waits: " .. shown
  )
  eq(select(2, shown:gsub(" 3d ", "")), 1, "the count and operator show once")
  T.input("<Esc>")
  eq(bottom(), rest, "Esc leaves no PENDING, count or motions")
end)

test("on the dense song, K opens the description of the cursor and Esc leaves no hint", function()
  local rest = dense_at_rest()
  T.input("K")
  eq(has(T.hover_text(), "Part  Bass"), true, "K describes the part: " .. T.hover_text())
  T.input("<Esc>")
  eq(paw.ui.float, nil, "Esc closes the float")
  eq(bottom(), rest, "the bottom rows are those of rest")
end)

test("on the dense song, ? opens the key finder with its own keys and Esc leaves no hint", function()
  local rest = dense_at_rest()
  T.input("?")
  local shown = bottom()
  eq(
    { paw.ui.float ~= nil, has(shown, "<C-]> help"), has(shown, "<Esc> close") },
    { true, true, true },
    "the finder: " .. shown
  )
  eq(has(shown, "open clip"), false, "the keys of the arrange view are gone")
  T.input("<Esc>")
  eq(paw.ui.float, nil, "Esc closes the finder")
  eq(bottom(), rest, "the bottom rows are those of rest")
end)

test("on the dense song, Esc cancels each key that waits for more and leaves no hint", function()
  local rest = dense_at_rest()
  for _, keys in ipairs({ "<Space>", '"', "g", "d", "3" }) do
    T.input(keys)
    T.input("<Esc>")
    eq(paw.keymap.pending(), "", keys .. " then Esc: nothing waits")
    eq(bottom(), rest, keys .. " then Esc: the bottom rows are those of rest")
  end
end)

test("on the dense song, a resize keeps a waiting operator and leaves no hint when it ends", function()
  local rest = dense_at_rest()
  T.input("3d")
  T.input({ { kind = "resize", width = 100, height = 30 } })
  local narrow = bottom(100, 30)
  eq(
    { has(narrow, "PENDING"), has(narrow, " 3d "), has(narrow, "<Esc> cancel") },
    { true, true, true },
    "3d still waits at 100 by 30: " .. narrow
  )
  T.input("<Esc>")
  narrow = bottom(100, 30)
  eq(
    { has(narrow, "PENDING"), has(narrow, " 3d "), has(narrow, "motions") },
    { false, false, false },
    "Esc at 100 by 30: " .. narrow
  )
  T.input({ { kind = "resize", width = 187, height = 56 } })
  eq(bottom(), rest, "back at 187 by 56 the bottom rows are those of rest")
end)

test("with ? remapped, the key bar and the finder name the new key", function()
  local rest = dense_at_rest()
  eq(has(rest, " ? keys"), true, "the default key shows: " .. rest)
  local help = paw.keymap.first("n", function(m) return m.lhs == "?" end)
  T.after(function()
    paw.keymap.del("<leader>x")
    paw.keymap.put("n", help.scope, table.concat(help.keys), help)
  end)
  paw.keymap.set("<leader>x", help.rhs)
  paw.keymap.del("?")
  local moved = bottom()
  eq({ has(moved, " <Space>x keys"), has(moved, " ? keys") }, { true, false }, "the new key shows: " .. moved)
  T.input("<Space>x")
  eq(paw.ui.float ~= nil, true, "the new key opens the finder")
  T.input("<Esc>")
  eq(bottom(), moved, "Esc leaves the rows of the new key")
end)
