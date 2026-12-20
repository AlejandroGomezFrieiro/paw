-- Robustness of the kernel's interface: values out of range, big projects,
-- and what is said when something cannot be done. tests/api_boundary.lua
-- gives wrong arguments to every `paw.api` function.
local T = ...
local eq, fresh = T.eq, T.fresh
local paw = require("paw")
local api = paw.api

-- These tests say a great deal. What they said is forgotten after each, so
-- that the list of messages (500 at most) has room for the tests after
-- them, which count what is added to it.
local function test(name, fn)
  T.test(name, function()
    T.after(function()
      local messages = paw.ui.messages()
      for i = #messages, 1, -1 do
        messages[i] = nil
      end
    end)
    return fn()
  end)
end

-- What the screen said last, at a level.
local function said(level)
  for i = #paw.ui.messages(), 1, -1 do
    local m = paw.ui.messages()[i]
    if not level or m.level == level then return m.text end
  end
  return ""
end

local function has(text, part, what)
  eq(tostring(text):find(part, 1, true) ~= nil, true, (what or "message") .. ": " .. tostring(text))
end

local function step()
  local tree = api.undo_tree()
  for _, s in ipairs(tree.states) do
    if s.id == tree.current then return s end
  end
end

test("ui_caps_set takes a table and says so when it is given something else", function()
  local before = api.ui_caps()
  for _, bad in ipairs({ 1, "abc", true }) do
    local ok, err = pcall(api.ui_caps_set, bad)
    eq(ok, false, "refused: " .. tostring(bad))
    eq(tostring(err):find("takes a table", 1, true) ~= nil, true, tostring(err))
  end
  api.ui_caps_set({})
  api.ui_caps_set({ cell = 3 })
  api.ui_caps_set(before)
end)

test("an option takes values of its type and range, and :set says what it takes", function()
  fresh()
  local grid = paw.opt.grid
  T.keys(":set grid=abc<CR>")
  has(said("error"), "grid takes a number of beats, a note value (1/8, 1/8t), bar, auto, frame", ":set grid=abc")
  eq(paw.opt.grid, grid, "and grid keeps what it had")
  for _, bad in ipairs({ 0, -1, 1e-9, 1e300, 0 / 0, "2", true }) do
    local ok, err = pcall(function() paw.opt.grid = bad end)
    eq(ok, false, "grid = " .. tostring(bad) .. " is refused")
    has(err, "grid takes a number", "grid = " .. tostring(bad))
  end
  eq(paw.opt.grid, grid, "grid unchanged")
  paw.add_part({ name = "Steps" })
  T.keys(":set grid=0.5<CR>")
  eq(paw.opt.grid, 0.5, ":set grid=0.5")
  T.keys("l")
  eq(paw.cursor.beat, 0.5, "and l steps by it")
  paw.opt.grid = grid
  T.keys(":set part_height=3<CR>")
  eq(paw.opt.part_height, 3, 'a number where "auto" is the default')
  T.keys(":set part_height=auto<CR>")
  eq(paw.opt.part_height, "auto", '"auto" again')
  T.keys(":set part_height=40<CR>")
  has(said("error"), 'part_height takes a whole number from 1 to 12, or "auto"', "out of range")
  local ffmpeg = paw.opt.ffmpeg
  T.keys(":set ffmpeg=7<CR>")
  eq(paw.opt.ffmpeg, "7", "text stays text for an option that takes text")
  paw.opt.ffmpeg = ffmpeg
  paw.option.define("zz_lanes", 4, { min = 1, max = 16, integer = true })
  T.fails(
    function() paw.opt.zz_lanes = 2.5 end,
    "zz_lanes takes a whole number from 1 to 16",
    "an extension's own range"
  )
  paw.opt.zz_lanes = 16
  eq(paw.opt.zz_lanes, 16, "in range is taken")
  paw.opt.zz_free = { 1 }
  eq(paw.opt.zz_free[1], 1, "an option nobody defined takes anything")
end)

test("commands given what they cannot take say so and change nothing", function()
  fresh()
  local a = paw.add_part({ name = "A" })
  paw.add_part({ name = "B" })
  paw.cursor.set_part(a)
  local tempo = paw.project.tempo
  T.expect_error("^a tempo is from 1 to 999 bpm")
  T.expect_error("^part.remove removes the part at the cursor and takes no argument")
  T.expect_error("^clip.add puts a clip at the cursor and takes length= and name=")
  T.expect_error("^a clip's length is a number of beats above 0")
  for _, line in ipairs({ "tempo abc", "tempo 0", "tempo -1", "tempo by=abc" }) do
    T.keys(":" .. line .. "<CR>")
    has(said("error"), "a tempo is from 1 to 999 bpm", ":" .. line)
  end
  eq(paw.project.tempo, tempo, "the tempo is as it was")
  T.keys(":tempo 133<CR>")
  eq(paw.project.tempo, 133, ":tempo 133 sets it")
  has(said("info"), "133 bpm", "and says so")
  for _, line in ipairs({ "part.remove 99", "part.remove abc" }) do
    T.keys(":" .. line .. "<CR>")
    has(said("error"), "takes no argument", ":" .. line)
  end
  eq(#paw.parts(), 2, "no part was removed")
  for line, why in pairs({
    ["clip.add -1 4"] = "takes length= and name=",
    ["clip.add abc"] = "takes length= and name=",
    ["clip.add length=-4"] = "not -4",
    ["clip.add length=0"] = "not 0",
    ["clip.add length=abc"] = "not abc",
  }) do
    T.keys(":" .. line .. "<CR>")
    has(said("error"), why, ":" .. line .. " is refused")
  end
  eq(#a:clips(), 0, "no clip was made")
  T.fails(
    function() T.render({ rate = -5 }) end,
    "a sample rate is a whole number of Hz from 8000 to 384000, not %-5",
    "rate=-5"
  )
  a:add_clip({ start = 0, length = 1 })
  T.fails(function() T.render({ tail = 1e9 }) end, "tail is at most 600 seconds", "an absurd tail")
end)

test("stems add up to the mix with buses and returns on the way", function()
  fresh()
  local bus = paw.add_part({ name = "Bus" })
  bus.volume = -6
  local ret = paw.add_part({ name = "Return" })
  ret.volume = -3
  T.tone("A", 4, "A3").output = bus.id
  T.tone("C", 4, "E4"):send(ret, -6)
  local d = T.tone("D", 4, "C5")
  d:send(ret, -3)
  d.volume = -4
  paw.flush()
  local mix = T.render({ master = false, bits = 32, tail = 0 })
  local files = {}
  paw.export.run(paw.export.plan(T.scratch .. "/bus-stems/ each=part tap=groups bits=32 tail=0 wait=true"))
  for i, r in ipairs(paw.export.last().results) do
    files[i] = r.path
  end
  eq(#files, 3, "a stem for each part with clips")
  local m, n = T.float_samples(mix.path)
  local sum = {}
  for i = 0, n - 1 do
    sum[i] = 0
  end
  for _, f in ipairs(files) do
    local x, k = T.float_samples(f)
    for i = 0, math.min(n, k) - 1 do
      sum[i] = sum[i] + x[i]
    end
  end
  local worst = 0
  for i = 0, n - 1 do
    worst = math.max(worst, math.abs(sum[i] - m[i]))
  end
  eq(worst < 1e-5, true, "they add up to the mix: " .. worst)
end)

test("a MIDI file cut short does not open as an empty project", function()
  fresh()
  paw.add_part({ name = "Keep" })
  api.undo_checkpoint()
  -- A header that promises a part, and the part cut off after its start.
  local path = T.scratch .. "/cut.mid"
  T.write_file(path, "MThd\0\0\0\6\0\1\0\1\1\224MTrk\0\0\1\0\0\255")
  T.keys(":open! " .. path .. "<CR>")
  eq(paw.parts()[1] and paw.parts()[1].name, "Keep", "the project is as it was")
  has(said("error"), "no notes", "and it says why")
end)

test("thousands of parts and the warnings they bring stay usable", function()
  fresh()
  for i = 1, 1200 do
    api.part_add({ name = "T" .. i })
  end
  local before = #paw.ui.messages()
  paw.flush()
  local said_count = #paw.ui.messages() - before
  eq(said_count >= 2 and said_count <= 6, true, "a few warnings and how many more, not hundreds: " .. said_count)
  eq(#paw.parts(), 1200, "paw.parts() lists them all")
  eq(#api.part_list(), 1200, "and so does the api")
  fresh()
end)

test("an error in init.lua is one line that names its line and what did not run", function()
  local userconfig = require("paw.userconfig")
  local path = T.scratch .. "/init.lua"
  T.after(function() _G.init_lines = nil end)
  local rows = {
    { "a whole file", "init_lines = { 1 }\ninit_lines[2] = 2\n", "ran", { 1, 2 }, nil },
    {
      "an error while it runs",
      "init_lines = { 1 }\nnot_a_function()\ninit_lines[2] = 2\n",
      "stopped",
      { 1 },
      ", line 2: attempt to call global 'not_a_function' (a nil value). The lines after it did not run, "
        .. "so what the rest of it sets, such as options and extensions, is missing",
    },
    {
      "an error raised in a call",
      "init_lines = { 1 }\nerror('a reason of the call', 0)\ninit_lines[2] = 2\n",
      "stopped",
      { 1 },
      ", line 2: a reason of the call. The lines after it did not run, "
        .. "so what the rest of it sets, such as options and extensions, is missing",
    },
    {
      "a syntax error at the end",
      "init_lines = { 1 }\ninit_lines[2] = 2\npaw.opt.x = = y\n",
      "part",
      { 1, 2 },
      ", line 3: unexpected symbol near '='. paw ran lines 1 to 2 and none after them, "
        .. "so what the rest of it sets, such as options and extensions, is missing",
    },
    {
      "a syntax error inside a table",
      "init_lines = { 1 }\nlocal t = {\n  a = = 1,\n}\n",
      "part",
      { 1 },
      ", line 3: unexpected symbol near '='. paw ran line 1 and none after it, "
        .. "so what the rest of it sets, such as options and extensions, is missing",
    },
    {
      "a syntax error on the first line",
      "init_lines = = { 1 }\n",
      "none",
      nil,
      ", line 1: unexpected symbol near '='. paw did not run it and uses its defaults",
    },
  }
  for _, row in ipairs(rows) do
    local what, text, status, lines, message = row[1], row[2], row[3], row[4], row[5]
    _G.init_lines = nil
    T.write_file(path, text)
    local outcome = userconfig.source(path)
    eq(outcome.status, status, what)
    eq(_G.init_lines, lines, what .. ": the lines that ran")
    if message then eq(said("error"), paw.util.tilde(path) .. message, what .. ": the message") end
  end
end)

test("an undo step is named by what changed the project, and a command line by the line", function()
  T.three_clips()
  T.keys("x")
  local x = step().label
  eq(x ~= nil, true, "x names its step")
  paw.undo()
  T.keys("ggGx")
  eq(step().label, x, "a motion before it in the same turn leaves the name to x")
  T.keys(":%d<CR>")
  eq(step().label, ":%d", "a command line is named by the line")
  paw.undo()
  T.keys(":part.add<CR>")
  eq(step().label, ":part.add", "a command without a range too")
  for _, s in ipairs(api.undo_tree().states) do
    eq(s.label ~= "Type a command" and s.keys ~= "<CR>", true, "no step is named by the keys that typed a line")
  end
end)

test("setting a value to what it already is makes no undo step", function()
  fresh()
  local t = paw.add_part({ name = "Same" })
  local clip = t:add_clip({ start = 4, length = 4 })
  t.volume = -6
  paw.project.meta = { a = 1 }
  api.undo_checkpoint()
  local before = #api.undo_tree().states
  t.volume = -6
  t.name = "Same"
  clip.start = 4
  paw.project.tempo = paw.project.tempo
  paw.project.meta = { a = 1 }
  api.tempo_set(0, paw.project.tempo)
  api.undo_checkpoint()
  eq(#api.undo_tree().states, before, "no step")
  eq(api.undo_tree().pending, false, "and nothing pending")
  t.volume = -5
  api.undo_checkpoint()
  eq(#api.undo_tree().states, before + 1, "a real change is a step")
end)

test("muting twice says the second time that they were muted already", function()
  fresh()
  for i = 1, 4 do
    paw.add_part({ name = "M" .. i })
  end
  T.keys(":t2,t4 mute<CR>")
  eq(said("info"), "muted 3 parts", "the first time")
  T.keys(":t2,t4 mute<CR>")
  eq(said("info"), "3 parts were muted already", "the second time")
  T.keys(":t1,t2 mute<CR>")
  eq(said("info"), "muted 1 part (1 was already)", "some of them")
end)

test("a yank and a paste say how many beats they took, in the singular for one", function()
  fresh()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  local t = paw.add_part({ name = "Lead" })
  t:add_clip({ name = "tune", start = 16, length = 16, notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(20)
  paw.opt.grid, paw.opt.ripple = 1, "off"
  api.undo_checkpoint()
  T.keys("vicy")
  eq(said("info"), "yanked 16 beats", "the yank of a clip of 16 beats")
  T.keys("0P")
  eq(said("info"), "pasted 16 beats at 1.1.00 · 0:00.000", "and its paste, at the exact place")
  eq(T.layout(t), "tune@0+16 tune@16+16", "which put the clip at the start")
  paw.cursor.set_beat(40)
  T.keys("vy")
  eq(said("info"), "yanked 1 beat", "one beat")
  T.keys("P")
  eq(said("info"), "pasted 1 beat at 11.1.00 · 0:20.000", "and its paste")
end)

test("Ctrl-^ goes back to what the window showed before, from a text buffer too", function()
  fresh()
  paw.add_part({ name = "Back" })
  T.keys(":e paw://parts<CR>")
  eq(paw.layout.buf_of(paw.layout.current()).name, "paw://parts", ":e shows the listing here")
  T.keys("<C-^>")
  eq(paw.layout.current().view, "arrange", "Ctrl-^ goes back to the arrange view")
  T.keys(":b #<CR>")
  eq(paw.layout.buf_of(paw.layout.current()).name, "paw://parts", ":b # goes to the listing again")
  T.keys("<C-^>")
  eq(paw.layout.current().view, "arrange", "and back")
end)

test(":vimgrep takes % as Vim does, for the whole project", function()
  fresh()
  paw.add_part({ name = "Lead g3" })
  paw.add_part({ name = "Bass" })
  T.keys(":vimgrep /g3/j %<CR>")
  local list = paw.qf.current(paw.qf.stack())
  eq(list and #list.entries, 1, "found with % as without")
end)

test(":query in a tab narrowed to a group sees that group, as Ex ranges do", function()
  fresh()
  local a, b = paw.add_part({ name = "Violins" }), paw.add_part({ name = "Cellos" })
  paw.add_part({ name = "Drums" })
  paw.groups.make({ a, b }, "Strings")
  paw.flush()
  eq(#paw.query("part"), 4, "the whole song: the group and its parts, and the drums")
  paw.scope.narrow("Strings")
  local names = {}
  for _, n in ipairs(paw.query("part")) do
    names[#names + 1] = n.data.name
  end
  eq(table.concat(names, " "), "Strings Violins Cellos", "narrowed: the group's")
  paw.scope.widen()
end)

test("a Lua device that fails or hangs in a render is ended as soon as it would be live", function()
  fresh()
  local dir = T.scratch .. "/failing-devices"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(
    dir .. "/zz_fails.lua",
    [[
local dev = require("paw.dsp").device { name = "Fails" }
local n = 0
function dev.process(b) n = n + 1 if n > 3 then error("broken") end end
return dev
]]
  )
  T.write_file(
    dir .. "/zz_hangs.lua",
    [[
local dev = require("paw.dsp").device { name = "Hangs" }
local n = 0
function dev.process(b) n = n + 1 if n > 3 then while true do end end end
return dev
]]
  )
  paw.luadev.add_dir(dir)
  for _, kind in ipairs({ "lua:zz_fails", "lua:zz_hangs" }) do
    fresh()
    local t = T.tone("T", 8)
    t:add_device(kind)
    paw.flush()
    local info = T.render({ tail = 0 })
    eq(info.peak > 0, true, kind .. ": the rest was rendered without it")
  end
  fresh()
end)
