-- Tests of the painter of the mixer in the kernel (`paw.api.mixer_paint`):
-- it draws the body of each window as paw/views/mixer_strip.tl draws it,
-- cell for cell, and declines the columns that it does not draw.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

--- The mixer of the window with the keys, as Lua keeps it.
local function mixer() return paw.ui.instance("mixer") end

--- The places of the pieces of each strip that the mixer drew last.
local function places()
  local out = {}
  for i, s in ipairs(mixer().geometry.strips) do
    out[i] = { s.x, s.w, s.id, s.y, s.output, s.devices, s.sends, s.compact, s.fader, s.rows, s.vol, s.pan, s.chips }
  end
  return out
end

--- A hit region as a line of text: its place on the screen and its action.
local function hit_line(x, y, w, h, action)
  return table.concat({ x, y, w, h, action.kind, action.part or "", action.index or "", action.flag or "" }, " ")
end

--- The hit regions that `fn` draws, as sorted lines. Each goes through
--- `buf:hit` or the `hit` of a mark.
local function hits_of(fn)
  local Buf = require("paw.buf")
  local hit, mark = Buf.hit, Buf.mark
  local lines = {}
  Buf.hit = function(buf, x, y, w, h, action)
    lines[#lines + 1] = hit_line(buf.x + x, buf.y + y, w, h, action)
    return hit(buf, x, y, w, h, action)
  end
  Buf.mark = function(buf, role, x, y, w, h, props)
    if props and props.hit then lines[#lines + 1] = hit_line(buf.x + x, buf.y + y, w, h, props.hit) end
    return mark(buf, role, x, y, w, h, props)
  end
  local ok, err = pcall(fn)
  Buf.hit, Buf.mark = hit, mark
  assert(ok, err)
  table.sort(lines)
  return lines
end

--- The frame of `w` by `h` that Lua draws, the same frame with the body
--- that the kernel drew, and why the kernel declined the body, if it did.
--- Both start from the scroll that the view had.
local function frames(w, h)
  local view = paw.ui.views:get("mixer")
  local scroll = mixer().scroll
  local lua, kernel
  view.kernel_paints = false
  local lua_hits = hits_of(function() lua = api.ui_frame_snapshot(w, h) end)
  lua.places, lua.hits = places(), lua_hits
  mixer().scroll = scroll
  view.kernel_paints = true
  local kernel_hits = hits_of(function() kernel = api.ui_frame_snapshot(w, h) end)
  kernel.places, kernel.hits = places(), kernel_hits
  return lua, kernel, mixer().kernel_declined
end

--- Whether two values hold the same, tables by their values.
local function equal(a, b)
  if type(a) ~= "table" or type(b) ~= "table" then return a == b end
  for k, v in pairs(a) do
    if not equal(v, b[k]) then return false end
  end
  for k in pairs(b) do
    if a[k] == nil then return false end
  end
  return true
end

--- What the kernel drew other than Lua did: the words of the pieces that
--- differ, or nothing.
local function differences(lua, kernel, what)
  local out = {}
  for _, piece in ipairs({ "text", "cells", "places", "hits" }) do
    if not equal(kernel[piece], lua[piece]) then out[#out + 1] = piece end
  end
  return #out > 0 and (what .. ": " .. table.concat(out, " ")) or nil
end

--- Show the mixer alone on the screen.
local function show_mixer()
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  paw.cmd("view.only")
end

--- A song with a part of each kind that a strip shows: devices, sends, three
--- buses that the sends feed (one named with an accent, one with wide
--- characters), a group with members, a part muted and one soloed, a
--- volume over 0 dB and a pan, and the mixer alone on the screen with the
--- cursor on a part, or beside the arrange view, which has the keys, when
--- `beside`.
local function song(beside)
  T.start()
  local p = {}
  p.kick = paw.add_part({ name = "Kick" })
  p.snare = paw.add_part({ name = "Snare" })
  p.bass = paw.add_part({ name = "Bass" })
  p.pad = paw.add_part({ name = "Pad" })
  p.reverb = paw.add_part({ name = "Reverb" })
  p.echo = paw.add_part({ name = "Écho" })
  p.wide = paw.add_part({ name = "日本語" })
  for _, kind in ipairs({ "synth", "compressor", "delay", "eq", "reverb" }) do
    p.bass:add_device(kind)
  end
  p.pad:add_device("synth")
  api.device_set(api.part_get(p.pad.id).devices[1], { bypass = true })
  p.kick.mute, p.snare.solo = true, true
  p.bass.volume, p.bass.pan = 2.5, -0.4
  p.pad.color = "#1b7a6e"
  for _, bus in ipairs({ p.reverb, p.echo, p.wide }) do
    api.node_set(paw.graph.head(bus.id), { role = "bus" })
  end
  api.part_set(p.bass.id, "sends", { { target = p.reverb.id, level = -9 }, { target = p.reverb.id, level = -3 } })
  api.part_set(p.pad.id, "sends", { { target = p.reverb.id, level = -12 }, { target = p.echo.id, level = -6 } })
  api.part_set(p.snare.id, "sends", { { target = p.wide.id, level = -7.5 } })
  api.part_set(p.kick.id, "sends", { { target = p.echo.id, level = -1.4 } })
  p.drums = paw.groups.make({ p.kick.id, p.snare.id }, "Drums")
  if beside then
    paw.ui.show("mixer")
    paw.ui.focus("arrange")
  else
    show_mixer()
  end
  paw.cursor.set_part(p.bass.id)
  return p
end

--- What a row does before its frame. Each stays for the rows after it.
local befores = {
  pan = function() mixer().row = "pan" end,
  insert = function() mixer().row = "insert5" end,
  send = function() mixer().row = "send2" end,
  solo = function() mixer().row = "solo" end,
  master = function() paw.cursor.set_part(require("paw.songmaster").id()) end,
  group = function(p) paw.cursor.set_part(p.drums.id) end,
  folded = function(p) paw.groups.fold(p.drums.id, true) end,
  chosen = function(p)
    paw.cursor.set_part(p.bass.id)
    T.keys("<Esc>vl")
  end,
  held = function(p)
    T.keys("<Esc>")
    local meter = api.part_meter
    api.part_meter = function() return 1, 0.5 end
    paw.draw.part_peak(p.pad.id)
    api.part_meter = meter
  end,
  terminal = function()
    paw.opt.termpalette = true
    T.after(function() paw.opt.termpalette = false end)
  end,
  reverb = function(p)
    mixer().row = "send1"
    paw.cursor.set_part(p.reverb.id)
  end,
  echo = function(p) paw.cursor.set_part(p.echo.id) end,
  wide = function(p) paw.cursor.set_part(p.wide.id) end,
  last = function(p) paw.cursor.set_part(p.wide.id) end,
}

test("the painter of the kernel draws the strips of the mixer as the view draws them, cell for cell", function()
  local p = song()
  T.after(function() paw.opt.ascii = false end)
  local cases = {
    { 120, 40 },
    { 120, 40, "pan" },
    { 120, 40, "insert" },
    { 120, 16, "insert" },
    { 120, 16, "send" },
    { 120, 40, "solo" },
    { 79, 40 },
    { 60, 30 },
    { 120, 11 },
    { 120, 40, "master" },
    { 120, 26, "group" },
    { 120, 40, "folded" },
    { 120, 40, "chosen" },
    { 120, 40, "held" },
    { 120, 40, ascii = true },
    { 120, 40, "terminal" },
    { 120, 40, "reverb" },
    { 120, 40, "echo" },
    { 120, 40, "wide" },
    { 47, 30, "last" },
    { 120, 30 },
  }
  local bad = {}
  for _, case in ipairs(cases) do
    local what = case[1] .. " by " .. case[2] .. " " .. (case[3] or "") .. (case.ascii and "ascii" or "")
    paw.opt.ascii = case.ascii == true
    if case[3] then befores[case[3]](p) end
    paw.flush()
    local lua, kernel, declined = frames(case[1], case[2])
    bad[#bad + 1] = declined and (what .. ": declined " .. declined) or differences(lua, kernel, what)
  end
  eq(bad, {}, "the frames that the kernel drew other than Lua did")
end)

--- A part that sounds from the start with a synth and a note that lasts.
local function sounding(name)
  local part = paw.add_part({ name = name })
  part:add_device("synth", { attack = 0.001, release = 0.05 })
  part:add_clip({ start = 0, length = 64, notes = { { pitch = "A3", start = 0, length = 64 } } })
  return part
end

test("the painter draws the meters, the peaks and the clip light of sounding parts as the view draws them", function()
  T.start()
  local volumes = { 12, 0, -10, -20, -30, -40, -50, -58 }
  local parts = {}
  for i, db in ipairs(volumes) do
    parts[i] = sounding("P" .. i)
    parts[i].volume = db
  end
  show_mixer()
  paw.cursor.set_part(parts[1].id)
  paw.transport.play()
  T.after(paw.transport.stop)
  T.until_(function() return T.level(parts[2]) > 0.01 end, "the parts to sound")
  T.advance(300)
  local bad = {}
  for _, case in ipairs({ { 120, 40 }, { 120, 11 }, { 90, 24 } }) do
    paw.flush()
    local lua, kernel, declined = frames(case[1], case[2])
    local what = "a signal at " .. case[1] .. " by " .. case[2]
    bad[#bad + 1] = declined and (what .. ": declined " .. declined) or differences(lua, kernel, what)
  end
  eq(bad, {}, "the frames that the kernel drew other than Lua did")
  local loud, quiet = T.meter(parts[2]), T.meter(parts[#parts])
  eq(quiet > 0 and quiet < loud, true, "the quiet part sounds under the loud one")
end)

test("the cells that a move of the cursor draws are the cells of a whole frame, with a signal on the meters", function()
  T.start()
  local parts = {}
  for i = 1, 6 do
    parts[i] = sounding("P" .. i)
    parts[i].volume = -6 * (i - 1)
  end
  show_mixer()
  paw.cursor.set_part(parts[1].id)
  paw.transport.play()
  T.after(paw.transport.stop)
  T.until_(function() return T.level(parts[1]) > 0.01 end, "the parts to sound")
  T.advance(300)
  for _, keys in ipairs({ "j", "j", "l", "j", "k", "h", "3j" }) do
    api.ui_frame_snapshot(120, 40)
    T.keys(keys)
    local moved = api.ui_move_snapshot(120, 40)
    eq(moved ~= nil, true, keys .. ": drawn as a move")
    local whole = api.ui_frame_snapshot(120, 40)
    eq(moved.text, whole.text, "the text of the move " .. keys)
    for row = 1, 40 do
      local a, b = moved.cells[row], whole.cells[row]
      local at = 1
      while a:sub(at, at) == b:sub(at, at) and at <= #a do
        at = at + 1
      end
      eq(
        a == b,
        true,
        "row "
          .. row
          .. " of the move "
          .. keys
          .. " differs at "
          .. at
          .. ":\n"
          .. a:sub(at - 60, at + 80)
          .. "\n"
          .. b:sub(at - 60, at + 80)
      )
    end
  end
end)

test(
  "the kernel draws a move in the mixer with the title bar and the strips of a whole frame, cell for cell",
  function()
    local p = song()
    T.after(function() paw.opt.ascii = false end)
    local cases = {
      { 120, 40, "j" },
      { 120, 40, "k", "pan" },
      { 120, 40, "j", "insert" },
      { 120, 16, "k", "send" },
      { 120, 40, "j", "solo" },
      { 120, 40, "l" },
      { 120, 40, "h", "master" },
      { 120, 40, "k", "master" },
      { 120, 26, "j", "group" },
      { 60, 16, "k", "bass" },
      { 79, 24, "j" },
      { 120, 40, "l", "folded" },
      { 120, 40, "j", "reverb" },
      { 120, 40, "k", "echo" },
      { 120, 40, "h", "wide" },
      { 120, 40, "j", ascii = true },
      { 120, 40, "l", ascii = true },
    }
    befores.bass = function() paw.cursor.set_part(p.bass.id) end
    local bad = {}
    for _, case in ipairs(cases) do
      local w, h, keys = case[1], case[2], case[3]
      local what = w .. " by " .. h .. " " .. (case[4] or "") .. (case.ascii and " ascii" or "") .. " then " .. keys
      paw.opt.ascii = case.ascii == true
      if case[4] then befores[case[4]](p) end
      paw.flush()
      api.ui_frame_snapshot(w, h)
      T.keys(keys)
      local before = api.kernel_calls().moved
      local moved = api.ui_move_snapshot(w, h)
      local lua = api.kernel_calls().moved - before
      local whole = api.ui_frame_snapshot(w, h)
      if not moved then
        bad[#bad + 1] = what .. ": drawn whole"
      elseif lua ~= 0 then
        bad[#bad + 1] = what .. ": Lua drew the move"
      else
        for row = 1, h do
          if moved.cells[row] ~= whole.cells[row] then
            bad[#bad + 1] = what .. ": row " .. row .. "\n" .. moved.cells[row] .. "\n" .. whole.cells[row]
          end
        end
      end
    end
    eq(bad, {}, "the moves that the kernel drew other than a whole frame")
  end
)

test("the title of the mixer names the row of the cursor and counts the strips of the scope", function()
  local p = song()
  local bass_devices = api.part_get(p.bass.id).devices
  local pad_synth = api.device_get(api.part_get(p.pad.id).devices[1]).name
  local reverb = api.device_get(bass_devices[5]).name
  local lead = paw.add_part({ name = "Lead" })
  api.lane_add(lead.id, { target = "volume", points = { { 0, -6 }, { 64, -6 } } })
  local got, want = {}, {}
  for _, case in ipairs({
    { p.bass, "volume", "Bass volume +2.5" },
    { lead, "volume", "Lead volume -6.0 A" },
    { p.bass, "pan", "Bass pan -0.40" },
    { p.bass, "send2", "Bass send to Reverb -3.0 dB" },
    { p.snare, "send1", "Snare send to 日本語 -7.5 dB" },
    { p.bass, "insert5", "Bass insert 5 " .. reverb .. " on" },
    { p.pad, "insert1", "Pad insert 1 " .. pad_synth .. " off" },
    { p.kick, "mute", "Kick mute on" },
    { p.snare, "solo", "Snare solo on" },
    { p.bass, "armed", "Bass arm off" },
    { p.bass, "monitor", "Bass monitor off" },
  }) do
    local text = api.mixer_row_text(case[1].id, case[2])
    got[#got + 1], want[#want + 1] = text and text.title, case[3]
  end
  eq(got, want, "the title of each row")
  paw.ui.show("mixer")
  eq(T.screen(160, 40):find("-6.0 A", 1, true) ~= nil, true, "the strip of Lead marks the value of its lane")
  local parts = T.start({ parts = { { name = "A" }, { name = "B" }, { name = "C" } } })
  api.node_set(paw.graph.head(parts[3].id), { role = "bus" })
  local win = paw.scope.window()
  eq(api.mixer_counts(win and win.id or 0), "2 strips, 1 bus", "the strips and the bus of the scope")
end)

test("the runtime draws a move in the mixer when a winbar adds to its title bar", function()
  song()
  paw.statusline.setup({ winbar = { sections = { x = { function() return "on " .. tostring(mixer().row) end } } } })
  T.after(function() paw.statusline.setup({ winbar = false }) end)
  paw.flush()
  api.ui_frame_snapshot(120, 40)
  T.keys("j")
  local before = api.kernel_calls().moved
  local moved = api.ui_move_snapshot(120, 40)
  eq({ moved ~= nil, api.kernel_calls().moved - before }, { true, 1 }, "drawn as a move, by the runtime")
  eq(moved.cells, api.ui_frame_snapshot(120, 40).cells, "the cells of a whole frame")
end)

--- A part with a synth and a few notes, so that it can freeze and hold a
--- macro.
local function with_synth(name)
  local part = paw.add_part({ name = name })
  part:add_device("synth", { attack = 0.001, release = 0.05 })
  part:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 2 } } })
  paw.flush()
  return part
end

--- Give part `name` a second clip lane, a copy of its first audio lane,
--- with a strip of its own.
local function add_lane_strip(name)
  api.undo_checkpoint()
  local project = api.undo_project()
  local most = 0
  local function walk(t)
    for k, v in pairs(t) do
      if k == "id" and type(v) == "number" then
        most = math.max(most, v)
      elseif type(v) == "table" then
        walk(v)
      end
    end
  end
  walk(project)
  for _, p in ipairs(project.parts) do
    for _, lane in ipairs(p.name == name and p.lanes or {}) do
      if lane.kind == "audio" then
        local copy = api.json_decode(api.json_encode(lane))
        copy.id, copy.name, copy.active = most + 1, "Room", most + 2
        copy.takes = { { id = most + 2, name = "1" } }
        p.lanes[#p.lanes + 1] = copy
        break
      end
    end
  end
  api.project_replace(project)
  paw.flush()
  api.lane_set(paw.lanes.clip_lanes(paw.part(name).id)[2].id, { strip = true })
  paw.flush()
end

--- What each reason to decline does to the song, with the words that the
--- view keeps of the reason.
local declines = {
  {
    "a folder",
    "a folder",
    function(p) paw.groups.make({ p.kick.id, p.snare.id }, "Kit", true) end,
  },
  {
    "a strip of a lane",
    "a strip of a lane",
    function(p)
      p.kick.input, p.kick.armed = "1", true
      add_lane_strip("Kick")
    end,
  },
  {
    "a frozen part",
    "a frozen part",
    function(p)
      paw.cursor.set_part(p.keys.id)
      T.keys(":freeze<CR>")
      T.until_(function() return paw.freeze.state(p.keys.id) == "frozen" end, "the freeze to end")
    end,
  },
  {
    "the return row of a subproject",
    "the return row of a subproject",
    function()
      local row = paw.add_part({ name = "Ballad" })
      local nest = api.nest_add({ name = "Ballad", length = 8 })
      local inside = api.part_add({ name = "Inside", nest = nest })
      api.clip_add(inside, { start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
      api.clip_add(row.id, { nest = nest, start = 32 })
      paw.flush()
    end,
  },
  {
    "the macros of a chain",
    "the macros of a chain",
    function(p) api.chain_macro_add({ part = p.keys.id }, nil, "Drive") end,
  },
  {
    "a layer of the strips",
    "a layer of the strips",
    function()
      paw.ui.layer("mixer", "strip", "declines", 99, function() end)
      return function() paw.ui.layer("mixer", "strip", "declines", 99, nil) end
    end,
  },
  {
    "a layer of the foot of the strips",
    "a layer of the strips",
    function()
      paw.ui.layer("mixer", "strip_foot", "declines", 99, function() end)
      return function() paw.ui.layer("mixer", "strip_foot", "declines", 99, nil) end
    end,
  },
  {
    "a core role defined again",
    "the role meter defined again",
    function()
      local spec = paw.roles.registry:get("meter")
      paw.roles.define("meter", { cells = spec.cells, props = spec.props })
      return function() paw.roles.registry:put("meter", spec) end
    end,
  },
  {
    "a VCA",
    "a VCA",
    function(p) paw.vca.make({ p.kick.id }, "Ride") end,
  },
  {
    "a layer that has nothing to draw now",
    nil,
    function()
      paw.ui.layer("mixer", "strip", "idle", 99, function() end, function() return false end)
      return function() paw.ui.layer("mixer", "strip", "idle", 99, nil) end
    end,
  },
}

test("the painter declines the columns that it does not draw, and the view draws them as it did", function()
  local got, want, bad = {}, {}, {}
  for _, row in ipairs(declines) do
    T.start()
    local p = { kick = paw.add_part({ name = "Kick" }), snare = paw.add_part({ name = "Snare" }) }
    p.keys = with_synth("Keys")
    p.kick:add_device("synth")
    show_mixer()
    paw.cursor.set_part(p.kick.id)
    local restore = row[3](p)
    paw.flush()
    local lua, kernel, declined = frames(120, 30)
    if restore then restore() end
    got[row[1]], want[row[1]] = declined or "none", row[2] or "none"
    bad[#bad + 1] = differences(lua, kernel, row[1])
  end
  eq(got, want, "why the painter declines each row")
  eq(bad, {}, "the frames that the kernel drew other than Lua did")
end)

test("the row of a window of the mixer: a bad key is refused, a copy and a forget go by window", function()
  local bad = { "Volume", "", "12", "volume!", "a b", "/tmp/x", "insertinsertinsert1" }
  api.mixer_row_set(90001, "pan")
  local refused = {}
  for _, key in ipairs(bad) do
    refused[key] = pcall(api.mixer_row_set, 90001, key) and "taken" or "refused"
  end
  local want_refused = {}
  for _, key in ipairs(bad) do
    want_refused[key] = "refused"
  end
  eq(refused, want_refused, "a key that is not a word of lower case letters and a place")
  local seen = { kept = api.mixer_row(90001), fresh = api.mixer_row(90002) }
  api.mixer_row_copy(90001, 90002)
  seen.copied = api.mixer_row(90002)
  api.mixer_row_set(90002, "send2")
  seen.own = api.mixer_row(90001)
  api.mixer_row_forget(90001)
  seen.forgotten, seen.other = api.mixer_row(90001), api.mixer_row(90002)
  api.mixer_row_forget(90002)
  eq(seen, {
    kept = "pan",
    fresh = "volume",
    copied = "pan",
    own = "pan",
    forgotten = "volume",
    other = "send2",
  }, "a bad key leaves the row, a copy starts a split where its window is, a forget goes by window")
end)

--- What a row changes in the song while the mixer has no keys.
local changes = {
  { "the name of a part", function(p) p.bass.name = "Bassline" end },
  { "a part muted", function(p) p.bass.mute = true end },
  {
    "the color mode",
    function()
      paw.opt.termpalette = true
      T.after(function() paw.opt.termpalette = false end)
    end,
  },
  { "a fold of a group", function(p) paw.groups.fold(p.drums.id, true) end },
}

test("a mixer window that has no keys shows what a whole frame shows after each change of the song", function()
  local p = song(true)
  for _, change in ipairs(changes) do
    api.ui_frame_snapshot(120, 40)
    api.ui_frame_snapshot(120, 40)
    change[2](p)
    paw.flush()
    api.ui_frame_snapshot(120, 40)
    api.ui_frame_snapshot(120, 40)
    eq(
      #paw.ui.stamp_misses,
      0,
      "the kept window of the mixer after " .. change[1] .. ": " .. table.concat(paw.ui.stamp_misses, "\n")
    )
  end
end)
