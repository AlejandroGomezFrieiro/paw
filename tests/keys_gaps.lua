-- Keys that the user guide found missing or slow: fades on the clip's local
-- leader, counts before Alt-j, Alt-k and &, `{` and `}` that act at once,
-- tap tempo, and searches over the whole description of a key.
local T = ...
local test, eq, near, keys = T.test, T.eq, T.near, T.keys
local api = paw.api

local function start() return T.start({ read_errors = true }) end

local function message() return paw.ui.message and paw.ui.message.text or "" end

test("\\fi and \\fo fade the audio clip up to the cursor and from it; a count gives the beats", function()
  start()
  local s = {}
  for i = 1, 48000 * 4 do
    s[i] = 0.25
  end
  local file = T.write_wav(T.scratch .. "/fade-keys.wav", s)
  local t = paw.add_part({ name = "Guitar" })
  local clip = t:add_clip({ file = file, start = 0, length = 8 })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(2)
  keys("<localleader>fi")
  eq(clip.fade_in, 2, "\\fi fades in from the start of the clip to the cursor")
  paw.cursor.set_beat(5)
  keys("<localleader>fo")
  eq(clip.fade_out, 3, "\\fo fades out from the cursor to the end")
  keys("1<localleader>fo")
  eq(clip.fade_out, 1, "a count is the beats")
  eq(message():find("fades out over 1 beat", 1, true) ~= nil, true, "it says what it did: " .. message())
  paw.undo()
  eq(clip.fade_out, 3, "one undo step")
  keys("<localleader>ff1 2<CR>")
  eq(clip.fade_in .. " " .. clip.fade_out, "1 2", "\\ff types both lengths")
end)

test("<Space>. after \\fi changes the curve of the fade with + in one undo step", function()
  start()
  local file = T.write_wav(T.scratch .. "/Guitar.wav", { 0.25, 0.25, 0.25, 0.25 })
  local t = paw.add_part({ name = "Guitar" })
  local clip = t:add_clip({ file = file, start = 0, length = 8 })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(2)
  api.undo_checkpoint()
  keys("<localleader>fi")
  eq(
    message(),
    "Guitar fades in over 2 beats, with the curve 0, to 1.3.00 · 0:01.000",
    "\\fi says the curve and the exact end"
  )
  keys("<Space>.")
  eq(paw.ui.float.title, "Fade the clip · the fade-in of Guitar", "the panel names the fade")
  keys("++<Esc>")
  eq(clip.fade_in .. " " .. clip.fade_in_curve, "2 0.5", "two steps of 0.25 make the fade slower at its start")
  eq(
    message(),
    "Guitar fades in over 2 beats, with the curve 0.5, to 1.3.00 · 0:01.000",
    "the message gives the curve"
  )
  keys("u")
  eq(clip.fade_in .. " " .. clip.fade_in_curve, "0 0", "one u undoes the fade and its curve")
end)

test(
  "} and { act at once in the mixer and on velocity, also pressed fast, and z[ after them changes only the grid",
  function()
    start()
    local t = paw.add_part({ name = "A" })
    paw.cursor.set_part(t)
    paw.ui.focus("mixer")
    T.after(function()
      paw.ui.hide("mixer")
      paw.ui.focus("arrange")
    end)
    paw.keymap.feed("{")
    near(t.pan, -0.1, 1e-9, "one { pans at once, with no wait")
    paw.keymap.feed("{{")
    near(t.pan, -0.3, 1e-9, "{ pressed fast three times is three steps")
    paw.keymap.feed("}}}")
    near(t.pan, 0, 1e-9, "and } the same")
    paw.ui.hide("mixer")
    local c = t:add_clip({ start = 0, length = 8, notes = { { "C4", 0, 1 }, { "C4", 3, 1 } } })
    local roll = paw.ui.views:get("pianoroll")
    roll:edit(c)
    T.after(function()
      roll.clip_id = nil
      paw.ui.hide("pianoroll")
    end)
    paw.ui.focus("pianoroll")
    roll:set(60, 0)
    api.undo_checkpoint()
    T.input("}")
    eq(c:notes()[1].velocity, 110, "} is louder at once")
    T.input("}")
    eq(c:notes()[1].velocity, 120, "a second } is louder again")
    local function grids() return paw.opt.note_grid .. " " .. paw.opt.note_grid_density end
    local before = grids()
    T.input("z[")
    eq(c:notes()[1].velocity, 120, "z[ leaves the velocity as it is")
    eq(grids() ~= before, true, "and z[ made the grid finer")
    paw.undo()
    eq(c:notes()[1].velocity, 110, "each press is one undo step")
  end
)

test("} and { on a selection of notes act at once, as in normal mode", function()
  start()
  local t = paw.add_part({ name = "A" })
  local c = t:add_clip({ start = 0, length = 4, notes = { { "C4", 0, 1 }, { "E4", 1, 1 } } })
  local roll = paw.ui.views:get("pianoroll")
  roll:edit(c)
  T.after(function()
    roll.clip_id = nil
    paw.ui.hide("pianoroll")
  end)
  paw.ui.focus("pianoroll")
  roll:set(60, 0)
  api.undo_checkpoint()
  paw.keymap.feed("vie}")
  eq(c:notes()[1].velocity .. " " .. c:notes()[2].velocity, "110 110", "vie } is louder at once")
  paw.keymap.feed("gv{")
  eq(c:notes()[1].velocity .. " " .. c:notes()[2].velocity, "100 100", "gv { is softer at once")
end)

test(
  "in the arrange view and the piano roll } is the second value at once, and ]q 3]q go through the quickfix list",
  function()
    start()
    local t = paw.add_part({ name = "A" })
    local notes = {}
    for beat = 0, 4 do
      notes[#notes + 1] = { "C4", beat, 0.5 }
    end
    local c = t:add_clip({ start = 0, length = 8, notes = notes })
    local at_parts, at_notes = {}, {}
    for i, note in ipairs(c:notes()) do
      at_parts[i] = { address = paw.address.part(t.id), selector = { time = { i, i } }, text = "beat " .. i }
      at_notes[i] = { address = paw.address.note(c.id, note.id), text = "note " .. i }
    end
    local roll = paw.ui.views:get("pianoroll")
    T.after(function()
      roll.clip_id = nil
      paw.ui.hide("pianoroll")
      paw.ui.focus("arrange")
    end)
    local views = {
      {
        "arrange",
        at_parts,
        function()
          paw.cursor.set_part(t)
          paw.cursor.set_beat(0)
          paw.ui.focus("arrange")
        end,
        function() return t.pan end,
        0.1,
        function() return paw.cursor.beat end,
      },
      {
        "pianoroll",
        at_notes,
        function()
          roll:edit(c)
          paw.ui.focus("pianoroll")
          roll:set(60, 0)
        end,
        function() return c:notes()[1].velocity end,
        110,
        function() return roll:beat() end,
      },
    }
    for _, case in ipairs(views) do
      local name, places, open, value, after, beat = unpack(case)
      open()
      api.undo_checkpoint()
      T.input("}")
      near(value(), after, 1e-9, name .. ": } changes the second value at once")
      eq(paw.keymap.pending(), "", name .. ": and waits for no other key")
      paw.qf.set(places, { title = "Places " .. name })
      T.keys("]q")
      eq(paw.ui.focused .. " " .. paw.qf.current().idx, name .. " 1", name .. ": ]q goes to the first entry")
      T.keys("3]q")
      eq(paw.qf.current().idx .. " " .. beat(), "4 " .. (name == "arrange" and 4 or 3), name .. ": 3]q goes three on")
      near(value(), after, 1e-9, name .. ": and the second value stays")
    end
  end
)

test("? and Space fk search the whole description of a key, not the part that 80 columns show", function()
  start()
  local size = api.ui_size
  api.ui_size = function() return 80, 24 end
  T.after(function()
    api.ui_size = size
    while paw.ui.float do
      paw.ui.close()
    end
  end)
  for _, lhs in ipairs({ "?", "<Space>fk" }) do
    paw.keymap.feed(lhs)
    local shown = paw.pick.state().matches
    local cut
    for _, line in ipairs(shown) do
      if line:match("^gm ") then cut = line end
    end
    eq(
      cut ~= nil and cut:find("metronome", 1, true) == nil,
      true,
      lhs .. ": the line of gm is cut before the word: " .. tostring(cut)
    )
    paw.keymap.feed("metronome")
    local found = false
    for _, line in ipairs(paw.pick.state().matches) do
      if line:match("^gm ") then found = true end
    end
    eq(found, true, lhs .. ": metronome finds gm")
    paw.keymap.feed("<Esc>")
  end
end)

test("the device panel's cursor starts on the first device of another part and of another project", function()
  start()
  local a = paw.add_part({ name = "A" })
  a:add_device("synth")
  a:add_device("delay")
  local b = paw.add_part({ name = "B" })
  b:add_device("synth")
  b:add_device("delay")
  local path = paw.project.save(T.scratch .. "/panel-row")
  paw.cursor.set_part(a)
  paw.ui.focus("inspector")
  T.after(function()
    paw.ui.hide("devices")
    paw.ui.focus("arrange")
  end)
  local panel = paw.ui.views:get("inspector")
  paw.keymap.feed("G")
  eq(panel.row > 1, true, "G goes down the chain of A")
  paw.cursor.set_part(b)
  local _, row = panel:selected()
  eq(panel.row, 1, "on B the cursor is on the first row")
  eq(row.param, nil, "a device's own row")
  paw.keymap.feed("w")
  _, row = panel:selected()
  eq(row.param == nil and row.device.kind, "delay", "w goes to the next device")
  paw.cursor.set_part(a)
  paw.keymap.feed("G")
  eq(panel.row > 1, true, "G goes down the chain of A again")
  paw.project.load(path)
  paw.flush()
  paw.cursor.set_part(paw.parts()[1])
  _, row = panel:selected()
  eq(panel.row .. " " .. tostring(row.param), "1 nil", "the same part id in the project opened: the first row")
end)

test("m Enter with no name typed makes no mark, and the list of marks finds names, not its line numbers", function()
  start()
  for i, name in ipairs({ "Intro", "Verse", "Chorus", "Bridge" }) do
    paw.marks.add((i - 1) * 16, { name = name })
  end
  paw.marks.add(64, { name = "Chorus 2" })
  paw.cursor.set_beat(80)
  keys("m<CR>")
  eq(#paw.marks.list(), 5, "a prompt asks first")
  keys("<CR>")
  eq(#paw.marks.list(), 5, "Enter alone makes no mark")
  keys("<Space>f'")
  keys("Chorus 2")
  local lines = paw.pick.state().matches
  eq(lines[1]:find("Chorus 2", 1, true) ~= nil, true, "Chorus 2 first: " .. tostring(lines[1]))
  for _, line in ipairs(lines) do
    eq(line:find("Verse", 1, true), nil, "line 2 (Verse) does not match by its number: " .. line)
  end
  keys("<CR>")
  eq(paw.cursor.beat, 64, "and Enter goes there")
end)

test("the piano roll names the rows of a part with the drums device: kick, snare, closed hat", function()
  start()
  local t = paw.add_part({ name = "Drums" })
  t:add_device("drums")
  local c = t:add_clip({ start = 0, length = 4 })
  local roll = paw.ui.views:get("pianoroll")
  roll:edit(c)
  T.after(function()
    roll.clip_id = nil
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
  end)
  paw.ui.focus("pianoroll")
  roll:set(38, 0)
  local names = paw.plugins.key_names(t.id)
  eq(names[36] .. "/" .. names[38] .. "/" .. names[42], "Kick/Snare/Closed hat", "the kit's pieces by pitch")
  local screen = table.concat(api.ui_snapshot(120, 40), "\n")
  eq(
    screen:find("Snare", 1, true) ~= nil and screen:find("Kick", 1, true) ~= nil,
    true,
    "the rows show them:\n" .. screen
  )
end)

test("a count before Alt-j and Alt-k moves the part that many places, and before & makes that many copies", function()
  start()
  for _, name in ipairs({ "A", "B", "C", "D", "E" }) do
    paw.add_part({ name = name })
  end
  local function order()
    local out = {}
    for _, t in ipairs(paw.parts()) do
      out[#out + 1] = t.name
    end
    return table.concat(out)
  end
  paw.cursor.set_part(paw.parts()[1])
  keys("3<A-j>")
  eq(order(), "BCDAE", "3 Alt-j moves A down three places")
  eq(paw.cursor.part().name, "A", "the cursor goes with it")
  keys("9<A-j>")
  eq(order(), "BCDEA", "a count past the end stops at the last place")
  keys("2<A-k>")
  eq(order(), "BCADE", "2 Alt-k moves it up two")
  paw.undo()
  eq(order(), "BCDEA", "one undo step")
  local t = paw.parts()[1]
  t:add_clip({ start = 0, length = 4, name = "riff" })
  api.undo_checkpoint()
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  keys("3&")
  eq(T.layout(t), "riff@0+4 riff@4+4 riff@8+4 riff@12+4", "3& makes three copies, one after the other")
  eq(paw.cursor.beat, 12, "the cursor goes to the last")
  paw.undo()
  eq(#t:clips(), 1, "one undo step")
end)
