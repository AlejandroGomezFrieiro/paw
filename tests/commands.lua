-- Commands and keys tests.
local T = ...
local test, eq, fails, fresh, tone = T.test, T.eq, T.fails, T.fresh, T.tone
local scratch = T.scratch
local paw = require("paw")
local api = paw.api

test("command lines parse into arguments", function()
  local name, args = paw.commands.parse('part.add "Lead Guitar" volume=-6 solo=true note="two words" plain')
  eq(name, "part.add", "name")
  eq(args[1], "Lead Guitar", "quoted positional")
  eq(args.volume, -6, "number")
  eq(args.solo, true, "boolean")
  eq(args.note, "two words", "quoted named")
  eq(args[2], "plain", "second positional")
  local _, raw = paw.commands.parse("lua  return 1 + 1 ")
  eq(raw[1], "return 1 + 1", "raw commands keep their text")
end)

test("custom commands, mappings and counts work", function()
  fresh()
  local got
  paw.command("test.echo", function(ctx) got = { ctx.args[1], ctx.args.loud, ctx.count } end, { desc = "test" })
  paw.cmd("test.echo", { "hi", loud = true })
  eq(got[1], "hi", "positional")
  eq(got[2], true, "named")
  paw.keymap.set("<leader>te", "test.echo mapped")
  paw.keymap.feed("3<leader>te")
  eq(got[1], "mapped", "mapping ran the command")
  eq(got[3], 3, "count")
  fails(function() paw.cmd("no.such.command") end, "no.such.command", "unknown command")
end)

test("a command with a key runs from the key in its modes, and the hint gives its description", function()
  T.start()
  local ran = 0
  paw.command(
    "test.keyed",
    function() ran = ran + 1 end,
    { desc = "Count a run", key = { "gzq", "gzw" }, mode = { "n", "x" } }
  )
  T.after(function()
    paw.command.specs:remove("test.keyed")
    for _, lhs in ipairs({ "gzq", "gzw" }) do
      for _, mode in ipairs({ "n", "x" }) do
        paw.keymap.del(lhs, { mode = mode })
      end
    end
  end)
  T.keys("gzq")
  T.keys("gzw")
  eq(ran, 2, "each key runs the command")
  T.keys("v")
  T.keys("gzq")
  T.keys("<Esc>")
  eq(ran, 3, "the key runs in visual mode too")
  local map = paw.keymap.first("n", function(m) return m.lhs == "gzq" end)
  eq(map and map.desc, "Count a run", "the mapping has the description of the command")
end)

test("a command with a key in a view runs from the key only in that view", function()
  T.start()
  local ran = 0
  paw.command("test.viewkey", function() ran = ran + 1 end, { desc = "Count a run", key = "gzv", view = "mixer" })
  T.after(function()
    paw.command.specs:remove("test.viewkey")
    paw.keymap.del("gzv", { view = "mixer" })
    paw.ui.hide("mixer")
    paw.ui.focus("arrange")
  end)
  paw.ui.focus("arrange")
  T.keys("gzv<Esc>")
  eq(ran, 0, "the key does nothing in the arrange view")
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  T.keys("gzv")
  eq(ran, 1, "the key runs the command in the mixer")
end)

test("a command that needs a clip gets the clip at the cursor, or says what is missing", function()
  local message = function()
    local last = paw.ui.messages()[#paw.ui.messages()]
    return last and last.text or ""
  end
  local got
  for _, need in ipairs({ "notes", "fade" }) do
    paw.command("test.needs." .. need, function(ctx) got = ctx.clip end, { needs = { clip = need } })
  end
  T.after(function()
    paw.command.specs:remove("test.needs.notes")
    paw.command.specs:remove("test.needs.fade")
  end)
  local parts = T.start({ parts = { { name = "Bass", clips = { { name = "riff", start = 4, length = 8 } } } } })
  local rows = {
    { beat = 0, command = "test.needs.notes", says = "no clip under the cursor" },
    { beat = 5, command = "test.needs.fade", says = "only audio clips fade" },
    { beat = 5, command = "test.needs.notes", clip = "riff" },
  }
  for _, row in ipairs(rows) do
    got = nil
    paw.cursor.set_part(parts[1])
    paw.cursor.set_tick(row.beat * paw.timegrid.TPQ)
    paw.commands.run(row.command)
    eq(got and got.name, row.clip, row.command .. " at beat " .. row.beat .. ": the clip it gets")
    if row.says then eq(message(), row.says, row.command .. " at beat " .. row.beat .. ": the message") end
  end
end)

test("the command line knows a command from its definition to its removal", function()
  fresh()
  local function known(typed)
    local out = {}
    for _, match in ipairs(api.ex_complete_names(typed)) do
      out[#out + 1] = match.text .. " " .. match.desc
    end
    return table.concat(out, ", ")
  end
  paw.command("zq.fresh", function() end, { desc = "a fresh one" })
  paw.commands.alias("zq.other", "zq.fresh")
  eq(known("zq."), "zq.fresh a fresh one, zq.other → zq.fresh", "the line completes both before a line is typed")
  paw.commands.specs:remove("zq.other")
  paw.commands.specs:remove("zq.fresh")
  eq(known("zq."), "", "a removed command is no command of the line")
end)

test("the default keys edit a project", function()
  fresh()
  paw.cursor.set_beat(0)
  paw.keymap.feed("oo")
  eq(#paw.parts(), 2, "o adds parts")
  eq(paw.cursor.index(), 2, "cursor follows")
  paw.keymap.feed("k")
  eq(paw.cursor.index(), 1, "k moves up")
  paw.keymap.feed("Ms")
  local t = paw.cursor.part()
  eq(t.mute and t.solo, true, "M and s toggle")
  paw.keymap.feed("3-")
  eq(t.volume, -3, "count with volume")
  paw.keymap.feed("4l:clip.add<CR>")
  local clip = t:clips()[1]
  eq(clip.start, 4, "clip at the cursor")
  paw.keymap.feed("&")
  eq(#t:clips(), 2, "& repeats the clip")
  paw.keymap.feed("0x")
  eq(#t:clips(), 2, "x off a clip does nothing")
  paw.keymap.feed("4lx")
  eq(#t:clips(), 1, "x removes the clip")
  paw.keymap.feed("ggdd")
  eq(#paw.parts(), 1, "dd removes the part")
  paw.keymap.feed("O")
  eq(paw.cursor.index(), 1, "O adds a part above")
  eq(#paw.parts(), 2, "O adds a part")
end)

test("the built-in commands do what their descriptions say", function()
  fresh()
  local run = paw.commands.exec
  paw.cursor.set_beat(0)
  run("part.add Lead device=synth")
  local t = paw.cursor.part()
  eq(t.name .. "/" .. t:devices()[1].kind, "Lead/synth", "part.add with a device")
  fails(function() run("part.add Broken device=nope") end, "nope", "part.add with a bad device")
  eq(#paw.parts(), 1, "which leaves no part behind")
  paw.cursor.set_part(t)
  run('part.rename "Lead Guitar"')
  eq(t.name, "Lead Guitar", "part.rename")
  run("part.volume -6")
  run("part.volume by=2")
  eq(t.volume, -4, "part.volume sets and nudges")
  run("part.pan by=-0.3")
  eq(t.pan, -0.3, "part.pan")
  run("device.add dela")
  eq(t:devices()[2].kind, "delay", "device.add takes part of a name")
  run("device.set delay time=250 mix=0.5")
  eq(t:device("delay").params.time, 250, "device.set")

  run("clip.add length=8")
  local clip = t:clips()[1]
  clip:add_notes({ { pitch = 60, start = 1, length = 4 }, { pitch = 64, start = 6, length = 1 } })
  paw.cursor.set_beat(4)
  run("clip.split")
  local left, right = t:clips()[1], t:clips()[2]
  eq(left.length .. "+" .. right.length, "4+4", "clip.split lengths")
  eq(left:notes()[1].length, 3, "a note crossing the split is cut")
  eq(right:notes()[1].start, 2, "notes after the split keep their place")
  run("clip.move by=2")
  eq(right.start, 6, "clip.move")
  run("clip.resize by=-1")
  eq(right.length, 3, "clip.resize")
  T.keys(":clip.resize 16<CR>")
  eq(right.length, 16, ":clip.resize 16 makes it 16 beats long")
  T.keys(":clip.resize 8 to=2<CR>")
  eq(right.length, 16, "a word that clip.resize does not read changes nothing")
  eq(T.message(), "clip.resize does not read to=2: it takes [length [bars]] [by=N]; nothing changed", "and says so")
  T.keys(":clip.resize 2 bars<CR>")
  eq(right.length, 8, ":clip.resize 2 bars counts bars of 4/4")
  T.keys(":clip.resize 12 by=2<CR>")
  eq(right.length, 12, "a length with by= sets the length")
  eq(T.message(), "clip.resize 12 sets the length: by= is not read with a length", "and says that by= is not read")
  run("clip.resize 3")
  run("clip.mute")
  eq(right.muted, true, "clip.mute")
  run("clip.duplicate")
  eq(#t:clips(), 3, "clip.duplicate")

  run("part.duplicate")
  local copy = paw.cursor.part()
  eq(copy.name, "Lead Guitar copy", "part.duplicate name")
  eq(copy.index, 2, "the copy follows the original")
  eq(#copy:clips() .. "/" .. #copy:devices(), "3/2", "with clips and devices")
  eq(copy:device("delay").params.time, 250, "and device parameters")
  run("part.add Bus")
  paw.cursor.set_part(t)
  run("part.output Bus")
  eq(t.output, paw.part("Bus").id, "part.output")
  run("part.move by=1")
  eq(t.index, 2, "part.move")

  run("tempo 140")
  eq(paw.project.tempo, 140, "tempo")
  run("transport.loop 2 3")
  local tr = paw.transport.get()
  eq(tr.loop_start .. "-" .. tr.loop_end .. " " .. tostring(tr.loop_enabled), "4-12 true", "transport.loop over bars")
  run("transport.seek 3")
  eq(paw.transport.position, 8, "transport.seek to a bar")
  run("grid 0.5")
  eq(paw.opt.grid, 0.5, "grid")
  run("zoom by=2")
  eq(paw.opt.zoom, 4, "zoom")
  paw.opt.grid, paw.opt.zoom = 1, 2

  local song = scratch .. "/commands"
  run("write " .. song)
  run("new")
  eq(#paw.parts(), 0, "new")
  run("edit " .. song)
  eq(#paw.parts(), 3, "write and edit round-trip")
  run("export " .. scratch .. "/commands.wav tail=0 bits=16")
  -- It renders in the background.
  T.until_(function() return not paw.render.status() end, "the export to end")
  eq(io.open(scratch .. "/commands.wav", "rb") ~= nil, true, "export wrote a file")
  eq(paw.cmd("lua", { "return 6 * 7" }), nil, "lua runs")
  fails(function() run("no.such") end, "no.such", "unknown command")
end)

test("automation is edited at the cursor, drawn and reported", function()
  fresh()
  local run = paw.commands.exec
  local t = tone("Lead", 8)
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  run("lane.add -60")
  paw.cursor.set_beat(8)
  run("lane.add 0")
  run("lane.add by=-3")
  eq(paw.inspect(t:lane("volume"):points()), paw.inspect({ { 0, -60 }, { 8, -3 } }), "lane.add sets and nudges")
  local pad = tone("Pad", 8)
  paw.cursor.set_part(pad)
  paw.cursor.set_beat(8)
  T.keys("A<C-u>-8<CR>")
  eq(
    paw.ui.message.text,
    "volume -8 at 3.1.00: the first point, -8 plays from the start of the song up to it",
    "A names the value and the place, and that the first point plays from the start"
  )
  T.keys("K")
  eq(
    T.hover_text():find("automation  volume, 1 point, -8 plays from the start up to 3.1.00", 1, true) ~= nil,
    true,
    "K says it too"
  )
  T.keys("<Esc>")
  paw.cursor.set_part(t)
  run("lane.add 0.5 target=pan")
  eq(t:lane("pan"):value_at(0), 0.5, "lane.add target=pan")
  run("lane.add 800 target=cutoff device=synth")
  eq(t:device("synth"):lane("cutoff"):value_at(0), 800, "lane.add for a device parameter")
  paw.keymap.feed("<leader>at")
  eq(t:lane("volume").enabled, false, "<leader>at turns the lane off")

  paw.opt.part_height = 3
  local text = table.concat(api.ui_snapshot(100, 30), "\n")
  paw.opt.part_height = "auto"
  -- Past the clip the lane holds -3 dB: a line of sextants near the top.
  eq(text:find("(\240\159[\172-\175][\128-\191])%1%1") ~= nil, true, "the volume curve is drawn")
  run("lane.toggle")
  local state = paw.frontend.state(-1)
  local lanes = state.parts[1].lanes
  eq(#lanes, 3, "the frontend state lists the lanes")
  eq(
    lanes[1].target .. "/" .. tostring(lanes[1].enabled) .. "/" .. #lanes[1].points,
    "volume/true/2",
    "with their points"
  )

  local copy = t:duplicate()
  eq(#copy:lanes(), 3, "a duplicated part keeps its automation")
  eq(copy:device("synth"):lane("cutoff"):value_at(0), 800, "on its own devices")
  paw.keymap.feed("<leader>ax")
  eq(#t:lane("volume"):points(), 0, "<leader>ax clears the lane")
  run("lane.remove target=pan")
  eq(t:lane("pan"), nil, "lane.remove")
end)

test(":clip.transpose moves the notes of the clip at the cursor, not those of a clip over it", function()
  fresh()
  local part = paw.add_part({ name = "Keys" })
  local under = part:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 3, length = 1 } } })
  local over = part:add_clip({ start = 2, length = 4, notes = { { pitch = 67, start = 1, length = 1 } } })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  T.keys(":clip.transpose 2<CR>")
  eq(under:notes()[1].pitch, 62, "the clip at the cursor moved")
  eq(over:notes()[1].pitch, 67, "the clip over it kept its notes")
end)

test("a count before Alt-j and Alt-k moves the part that many places, and before & makes that many copies", function()
  T.start({ read_errors = true })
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
  T.keys("3<A-j>")
  eq(order(), "BCDAE", "3 Alt-j moves A down three places")
  eq(paw.cursor.part().name, "A", "the cursor goes with it")
  T.keys("9<A-j>")
  eq(order(), "BCDEA", "a count past the end stops at the last place")
  T.keys("2<A-k>")
  eq(order(), "BCADE", "2 Alt-k moves it up two")
  paw.undo()
  eq(order(), "BCDEA", "one undo step")
  T.keys("ggVj2<A-j>")
  eq(order(), "DEBCA", "on a selection, 2 Alt-j moves the parts as one block")
  T.keys("9<A-j>")
  eq(order(), "DEABC", "it stays selected, and stops at the last place")
  T.keys("<Esc>")
  paw.undo()
  paw.undo()
  eq(order(), "BCDEA", "each move is one undo step")
  local t = paw.parts()[1]
  t:add_clip({ start = 0, length = 4, name = "riff" })
  api.undo_checkpoint()
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  T.keys("3&")
  eq(T.layout(t), "riff@0+4 riff@4+4 riff@8+4 riff@12+4", "3& makes three copies, one after the other")
  eq(paw.cursor.beat, 12, "the cursor goes to the last")
  paw.undo()
  eq(#t:clips(), 1, "one undo step")
end)

test(":luafile runs a file of Lua as Vim's does, and says in one line why a file did not run", function()
  T.start()
  local function file(name, text)
    local path = scratch .. "/" .. name
    if text then T.write_file(path, text) end
    return path
  end
  local ran = file("luafile.lua", "paw.add_part({ name = 'From a file' })\n")
  local fails = file("fails.lua", "error('x')\n")
  local broken = file("broken.lua", "local = 1\n")
  local none = file("none.lua")
  T.after(function() paw.files.cd(false) end)
  T.keys(":cd " .. scratch .. "<CR>")
  for _, row in ipairs({
    { ran, "ran " .. ran, "it says which file ran" },
    {
      "none.lua",
      "no file " .. none .. ": a relative name is in " .. scratch .. ", as :pwd shows",
      "a file that is not there: its full path and the folder of relative names",
    },
    { broken, "cannot run " .. broken .. ", line 1: '<name>' expected near '='", "a file that does not parse" },
    { fails, fails .. " stopped at line 1: x", "a file that raises an error" },
  }) do
    T.keys(":luafile " .. row[1] .. "<CR>")
    eq(T.message():sub(1, #row[2]), row[2], row[3])
    eq(T.message():find("\n"), nil, row[3] .. ": one line, no stack trace")
  end
  eq(paw.part("From a file") ~= nil, true, "the file ran")
end)
