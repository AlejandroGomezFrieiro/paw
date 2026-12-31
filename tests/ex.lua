-- Tests of Ex: ranges over time and parts, and the commands that take
-- them (`:5,8d`, `:%s/c4/d4/g`, `:g/vel<20/d`, `:t* volume -=3`), with the
-- live preview, confirming each change, and undo. Loaded by
-- tests/suite.lua with its helpers.
local T = ...
local test, eq, fails, keys = T.test, T.eq, T.fails, T.keys
local api = paw.api
local ex = paw.ex

--- Part T with clips a, b, c (bars 1 to 3, notes C4 D♭4 D4 E♭4 on the
--- beats of each), and part Drums with clip d over bars 1 and 2.
local function song()
  local t = T.three_clips()
  -- What a line opens to show a match (the piano roll) is closed again.
  T.after(function()
    paw.keymap.feed("<Esc><Esc>")
    paw.ui.views:get("pianoroll").clip_id = nil
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
    paw.opt.gdefault = false
  end)
  local drums = paw.add_part({ name = "Drums" })
  drums:add_clip({
    name = "d",
    start = 0,
    length = 8,
    notes = { { 36, 0, 1 }, { 38, 1, 1, 30 }, { 36, 4, 1, 120 }, { 38, 5, 1 } },
  })
  paw.cursor.set_part(t)
  api.undo_checkpoint()
  return t, drums
end

--- Run a line as typed after `:`, as one turn.
local function run(line)
  paw.commands.exec(line)
  api.undo_checkpoint()
end

local function pitches(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[#out + 1] = n.pitch
  end
  return table.concat(out, " ")
end

test("ex: ranges name bars, beats, the cursor, the end, marks and offsets", function()
  song()
  local r = ex.range("5,8d")
  eq(
    r.from .. "-" .. r.to,
    paw.time.bar_start(5) .. "-" .. paw.time.bar_start(9),
    "5,8 is bars 5 to 8, the end of 8 included"
  )
  r = ex.range("2.3,2.4y")
  eq(r.from .. "-" .. r.to, "6-8", "2.3,2.4 is beats 3 and 4 of bar 2")
  paw.cursor.set_beat(5)
  r = ex.range(".,.+1d")
  eq(r.from .. "-" .. r.to, "4-12", "`.` is the cursor's bar, `.+1` the next")
  r = ex.range("%d")
  eq(r.from .. "-" .. r.to, "0-12", "% is the whole song, to the end of its last bar")
  r = ex.range("$d")
  eq(r.from, 8, "$ is the last bar")
  paw.cursor.set_beat(2)
  keys("ma")
  paw.cursor.set_beat(9)
  keys("mb")
  r = ex.range("'a,'bd")
  eq(r.from .. "-" .. r.to, "2-9", "from mark a up to mark b, exactly")
  r = ex.range("'ad")
  eq(r.from .. "-" .. r.to, "0-4", "a mark alone stands for its bar, as for a line in Vim")
  local _, rest, err = ex.range("'qd")
  eq(rest, nil, "an unset mark names nothing")
  eq(err:find("mark q is not set", 1, true) ~= nil, true, "and says which: " .. err)
  _, _, err = ex.range("8,5d")
  eq(err:find("`8,5`", 1, true) ~= nil, true, "a backwards range names itself: " .. err)
  _, _, err = ex.range("3.9d")
  eq(err:find("no beat 9", 1, true) ~= nil, true, "a beat a bar does not have: " .. err)
  eq(ex.range("part.mute"), nil, "a command's name is no range")
  eq(select(2, ex.range("tempo 120")), "tempo 120", "nor is a name that starts with t")
end)

test("ex: a view names clips by an address of its own, and a command takes them in turn or as a whole", function()
  local t = song()
  local clips = t:clips()
  local arrange = ex.views:get("arrange")
  T.after(function()
    ex.view("arrange", arrange)
    paw.command.del("test.each")
    paw.command.del("test.whole")
  end)
  local ran = {}
  ex.view("arrange", {
    song = arrange.song,
    col = arrange.col,
    clips_at = function(s, i)
      local to = s:match("^@()", i)
      if to then return { clips[1].id, -t.id, clips[2].id }, to end
      return nil, i
    end,
    each_clip = function() ran[#ran + 1] = "each" end,
  })
  local function whole(ctx) ran[#ran + 1] = #ctx.range.clips .. " at once" end
  paw.command("test.each", whole, { range = true, desc = "For the test" })
  paw.command("test.whole", whole, { range = true, whole = true, desc = "For the test" })
  run("@test.each")
  run("@test.whole")
  eq(ran, { "each", "3 at once" }, "how each command runs")
  run("@s/c4/c5/")
  eq({ pitches(clips[1]), pitches(clips[2]), pitches(clips[3]) }, {
    "72 61 62 63",
    "72 61 62 63",
    "60 61 62 63",
  }, "a place with no clip has no notes to change")
end)

test("ex: ranges of parts by number, name, all of them and the cursor's, and with time", function()
  local t, drums = song()
  local r = ex.range("t2 mute")
  eq(#r.parts == 1 and r.parts[1], drums.id, "t2 is the second part")
  r = ex.range("t1,t2 mute")
  eq(#r.parts, 2, "t1,t2 both")
  eq(#ex.range("t1,2 mute").parts, 2, "and so is t1,2")
  eq(#ex.range("t* mute").parts, 2, "t* every part")
  r = ex.range("t/dru/ solo")
  eq(r.parts[1], drums.id, "t/dru/ the parts whose names hold it")
  r = ex.range("t. mute")
  eq(r.parts[1], t.id, "t. the cursor's part")
  r = ex.range("t2 1,2d")
  eq(r.parts[1] .. " " .. r.from .. "-" .. r.to, drums.id .. " 0-8", "parts then time: that time on those parts")
  local _, _, err = ex.range("t5 mute")
  eq(err:find("`t5`: there are 2 parts", 1, true) ~= nil, true, err)
  _, _, err = ex.range("t/Bass/ mute")
  eq(err:find("no part's name holds `Bass`", 1, true) ~= nil, true, err)
end)

test("ex: d empties a range, and each line is one undo step named after it", function()
  local t, drums = song()
  keys(":2d")
  keys("<CR>")
  eq(T.layout(t), "a@0+4 c@8+4", ":2d empties bar 2 of every part")
  eq(T.layout(drums), "d@0+4", "the drum clip is cut there")
  eq(T.undo_label(), ":2d", "one undo step, named after the line")
  eq(paw.keymap.getreg().kind, "range", "what was there is in the register")
  paw.undo()
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "undone at once")
  run("t2 2d")
  eq(T.layout(t) .. " | " .. T.layout(drums), "a@0+4 b@4+4 c@8+4 | d@0+4", ":t2 2d only on part 2")
  paw.undo()
  run("t2d")
  eq(#paw.parts(), 1, ":t2d deletes the part itself")
  eq(paw.keymap.getreg().kind, "parts", "into the register as a part")
end)

test("ex: co copies and m moves a range of bars over what is there", function()
  local t = song()
  run("t1 1co 3")
  eq(T.layout(t), "a@0+4 b@4+4 a@8+4", ":1co 3 copies bar 1 over bar 3")
  paw.undo()
  run("t1 1m 4")
  eq(T.layout(t), "b@4+4 c@8+4 a@12+4", ":1m 4 moves it")
  fails(function() paw.commands.exec("1co") end, "needs a place")
end)

--- The notes of a clip as "pitch/velocity/length", in their order.
local function fields(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[#out + 1] = n.pitch .. "/" .. n.velocity .. "/" .. n.length
  end
  return table.concat(out, " ")
end

--- Rows of `:s`: the line, what to read (`a` the pitches of clip a, `d`
--- the notes of the drums, `name` the name of the second clip), and what
--- it reads after the line. `extra` adds a second C4 to bar 1, `gdefault`
--- sets the option. Each line is one undo step, named after the line.
local SUBSTITUTE = {
  { "%s/c4/d4/", "a", "62 61 62 63" },
  { "1s/c4/d4/", "a", "62 61 62 60 63", extra = true },
  { "1s/c4/d4/g", "a", "62 61 62 62 63", extra = true },
  { "1s/c4/d4/", "a", "62 61 62 62 63", extra = true, gdefault = true },
  { "%s/c/e/g", "a", "64 61 62 64 63", extra = true },
  { "%s/c4|d4/+12/g", "a", "72 61 74 72 63", extra = true },
  { "%s/vel>100/vel=90/g", "d", "36/100/1 38/30/1 36/90/1 38/100/1" },
  { "%s/vel<40/vel+20 len*2/g", "d", "36/100/1 38/50/2 36/120/1 38/100/1" },
  { "%s/vel<40//g", "d", "36/100/1 36/120/1 38/100/1" },
  { "%s#len>=1 vel<40#len=1/8#g", "d", "36/100/1 38/30/0.5 36/120/1 38/100/1" },
  { "%s/name:verse/name:Chorus/g", "name", "Chorus 2" },
  { "%s/name:verse/name=Bridge/g", "name", "Bridge" },
}

test("ex: :s changes the notes or the clips that match, as its fields and flags say, one undo step each", function()
  for _, row in ipairs(SUBSTITUTE) do
    local t, drums = song()
    local a = t:clips()[1]
    t:clips()[2].name = "Verse 2"
    if row.extra then a:add_note({ pitch = 60, start = 2.5, length = 0.5 }) end
    api.undo_checkpoint()
    paw.opt.gdefault = row.gdefault or false
    local readers = {
      a = function() return pitches(a) end,
      d = function() return fields(drums:clips()[1]) end,
      name = function() return t:clips()[2].name end,
    }
    local read = readers[row[2]]
    local was = read()
    run(row[1])
    eq(read(), row[3], row[1])
    eq(T.undo_label(), ":" .. row[1], row[1] .. " is an undo step named after the line")
    paw.undo()
    eq(read(), was, row[1] .. ", then undo")
  end
  for _, case in ipairs({
    { "%s/vel>>3/vel=1/", "vel>>3" },
    { "%s/velo>3/vel=1/", "velo>3" },
    { "%s/c4/name:x/", "sets clips, but the pattern matches notes" },
  }) do
    fails(function() paw.commands.exec(case[1]) end, case[2], case[1])
  end
end)

test("ex: :g runs a command on every match, :v on the others, and with none fills the quickfix list", function()
  local t, drums = song()
  local d = drums:clips()[1]
  run("g/vel<40/d")
  eq(#d:notes(), 3, ":g/vel<40/d deletes the quiet note")
  eq(T.undo_label(), ":g/vel<40/d", "one undo step")
  paw.undo()
  run("t2 v/c2/d")
  eq(pitches(d), "36 36", ":v deletes what does not match")
  paw.undo()
  run("g/name:b/mute")
  eq(T.layout(t), "a@0+4 b@4+4m c@8+4", ":g/name:b/mute mutes the clip")
  paw.undo()
  run("g/c4/")
  local list = paw.qf.current()
  eq(#list.entries, 3, "three C4s in the quickfix list")
  eq(list.title, ":g/c4/", "titled by the line")
  run("cdo s/*/vel=10/")
  local low = 0
  for _, c in ipairs(t:clips()) do
    for _, n in ipairs(c:notes()) do
      if n.velocity == 10 then low = low + 1 end
    end
  end
  eq(low, 3, ":cdo runs an Ex line on each entry")
end)

test("ex: part commands take ranges of parts", function()
  local t, drums = song()
  run("t* volume -=3")
  eq(t.volume .. " " .. drums.volume, "-3 -3", ":t* volume -=3 steps every part down")
  run("t2 volume -12")
  eq(drums.volume, -12, "a number sets it")
  run("t2 volume =-11")
  eq(drums.volume, -11, "= sets it too")
  run("t/dru/ solo")
  eq(drums.solo, true, "solo by name")
  run("t1,t2 mute")
  eq(tostring(t.mute) .. tostring(drums.mute), "truetrue", "mute both")
  run("t* mute!")
  eq(tostring(t.mute), "false", "mute! switches")
  run("t2 pan =-0.5")
  eq(drums.pan, -0.5, "pan")
  eq(T.message(), "Drums pan L50", "and says the name and the value")
  run("t2 pan -80")
  eq(drums.pan, -0.8, "a pan past 1 is in percent")
  run("t* volume -6")
  eq(T.message(), "volume -6.0 dB on 2 parts", "a value that the parts share")
  run("2 mute")
  eq(T.layout(t), "a@0+4 b@4+4m c@8+4", "a stretch of time mutes the clips in it")
  fails(function() paw.commands.exec("2volume -3") end, "takes parts")
end)

test("ex: transpose, quantize, > and j work on ranges", function()
  local t = song()
  run("1transpose 12")
  eq(pitches(t:clips()[1]), "72 73 74 75", "bar 1 an octave up")
  eq(pitches(t:clips()[2]), "60 61 62 63", "bar 2 as it was")
  local a = t:clips()[1]
  a:set_note(1, { start = 0.1 })
  api.undo_checkpoint()
  run("%quantize")
  eq(a:notes()[1].start, 0, "back on the grid")
  run("t1 2>")
  eq(T.layout(t), "a@0+4 b@5+4 c@8+4", ":2> moves the clip a grid step later")
  run("t1 2<<")
  eq(T.layout(t), "a@0+4 b@3+4 c@8+4", "<< two earlier")
  paw.undo()
  paw.undo()
  run("t1 1,3j")
  eq(#t:clips(), 1, ":1,3j joins them")
end)

test("ex: :quantize moves the notes that play in its bars, and says so when they are on the grid", function()
  local t = song()
  local a, c = t:clips()[1], t:clips()[3]
  -- Clip a plays bar 1 only: a trim of it hides a note at a time of bar 3.
  a:add_note({ pitch = 72, start = 8.3, length = 0.5 })
  api.undo_checkpoint()
  local function hidden() return a:notes()[#a:notes()].start end
  local steps = #api.undo_tree().states

  keys(":3quantize 1/4<CR>")
  local said = paw.ui.messages()[#paw.ui.messages()].text
  eq(said, "4 notes on the grid of 1 beat already", "nothing moves")
  eq(#api.undo_tree().states, steps, "and nothing is an undo step")

  c:set_note(2, { start = 1.3 })
  api.undo_checkpoint()
  keys(":3quantize 1/4<CR>")
  eq(c:notes()[2].start, 1, "the note of bar 3 off the grid is on it")
  eq(hidden(), 8.3, "the note that clip a hides is not in bar 3")
  keys("u")
  eq(c:notes()[2].start, 1.3, "u gives it back")
end)

test("ex: :%quantize moves the notes of several clips, and one u gives them all back", function()
  local t = song()
  local a, b = t:clips()[1], t:clips()[2]
  a:set_note(2, { start = 1.1 })
  b:set_note(4, { start = 3.2 })
  api.undo_checkpoint()
  keys(":%quantize 1/16<CR>")
  eq(a:notes()[2].start, 1, "the note of clip a is on the grid")
  eq(b:notes()[4].start, 3.25, "and the note of clip b")
  keys("u")
  eq(a:notes()[2].start, 1.1, "u gives back the note of clip a")
  eq(b:notes()[4].start, 3.2, "and the note of clip b")
end)

test("ex: :%quantize of thousands of notes makes no Lua table for each note", function()
  local t = T.start({ parts = { { name = "Q" } } })[1]
  for c = 0, 99 do
    local notes = {}
    for i = 1, 40 do
      notes[i] = { 60 + i % 12, (i - 1) * 0.25 + 0.1, 0.2 }
    end
    t:add_clip({ start = c * 10, length = 10, notes = notes })
  end
  api.undo_checkpoint()
  paw.flush()
  local kb = require("paw.collector").measure(function()
    paw.commands.exec("%quantize 1/16")
    paw.flush()
  end)
  eq(t:clips()[100]:notes()[40].start, 9.75, "the last note is on the grid")
  eq(kb < 500, true, string.format("4000 notes snap in %.0f kB of Lua, not a table for each", kb))
end)

test("ex: the notes of a range come in the order of the song: by time, then pitch, then part", function()
  local _, drums = song()
  -- A note of the drums at the time and pitch of one of part T.
  drums:clips()[1]:add_note({ pitch = 62, start = 2, length = 1 })
  local got = {}
  for _, item in ipairs(ex.items(ex.range("1,2"), "note")) do
    got[#got + 1] = string.format("%s:%d@%g", paw.api.part_get(item.part).name, item.note.pitch, item.at)
  end
  eq(
    table.concat(got, " "),
    "Drums:36@0 T:60@0 Drums:38@1 T:61@1 T:62@2 Drums:62@2 T:63@3 "
      .. "Drums:36@4 T:60@4 Drums:38@5 T:61@5 T:62@6 T:63@7",
    "in order across parts and clips"
  )
end)

test("paw.notes.snap gives the start that paw.notes.quantize gives a note, on the lines of a grid of time", function()
  local function lines(setting, swing) return paw.timegrid.new({ setting = setting, swing = swing }) end
  -- { start, options, the start on the grid }
  local cases = {
    { 1.1, { time_grid = lines(0.25) }, 1 },
    { 0.9, { time_grid = lines(0.25), offset = 0.1 }, 0.9 },
    { 1.1, { time_grid = lines(0.25), strength = 0.5 }, 1.05 },
    { 0.45, { time_grid = lines(0.5, 75) }, 0.75 },
    { 3.95, { time_grid = lines(0.25), within = 4 }, 3.75 },
    { -0.3, { time_grid = lines(0.25) }, 0 },
    { 4.4, { time_grid = lines("1/4"), offset = 0.3 }, 4.7 },
  }
  for _, case in ipairs(cases) do
    local start, opts, want = case[1], case[2], case[3]
    local what = paw.inspect(opts.offset or 0) .. " from " .. start
    T.near(paw.notes.snap(start, opts), want, 1e-9, what)
    local moved = paw.notes.quantize({ { pitch = 60, start = start, length = 0.1, velocity = 100 } }, opts)
    T.near(moved[1].start, want, 1e-9, "quantize, " .. what)
  end
end)

test("ex: normal runs keys at each bar, part or match", function()
  song()
  local seen = {}
  paw.keymap.set(
    "Q",
    function() seen[#seen + 1] = paw.cursor.part().name .. "@" .. paw.cursor.beat end,
    { view = "arrange" }
  )
  run("t1 1,3normal Q")
  eq(table.concat(seen, " "), "T@0 T@4 T@8", "at the start of each bar")
  seen = {}
  run("t* normal Q")
  eq(#seen, 2, "at each part")
  eq(seen[2]:match("^Drums") ~= nil, true, "the cursor on each")
  seen = {}
  run("g/name:a|name:c/normal Q")
  eq(table.concat(seen, " "), "T@0 T@8", "at each clip that matches")
  paw.keymap.del("Q", { view = "arrange" })
end)

test("ex: in the piano roll a range is of its clip's notes, and '<,'> of the notes selected", function()
  local t, drums = song()
  paw.cursor.set_part(t)
  paw.cursor.set_beat(4)
  keys("<CR>")
  eq(paw.ui.focused, "pianoroll", "the roll is open on clip b")
  run("%s/c4/d4/g")
  eq(pitches(t:clips()[2]), "62 61 62 63", "its C4 changed")
  eq(pitches(t:clips()[1]), "60 61 62 63", "the others' did not")
  eq(pitches(drums:clips()[1]), "36 38 36 38", "nor another part's")
  paw.undo()
  run(".d")
  eq(#t:clips()[2]:notes(), 0, ":.d deletes the notes of the cursor's bar")
  eq(paw.keymap.getreg().kind, "notes", "into the register as notes")
  paw.undo()
  run("mute")
  eq(api.part_get(t.id).mute, true, ":mute mutes the part of the clip it edits")
  paw.undo()
  paw.ui.views:get("pianoroll"):set(61, 1)
  keys("<C-v>k5l<Esc>")
  run("'<,'>d")
  eq(pitches(t:clips()[2]), "60 63", "'<,'> takes the pitches and beats selected")
  keys("<Esc>")
end)

test("ex: typing a line shows what it matches and would make, and Escape changes nothing", function()
  local t = song()
  local cmdline = require("paw.views.cmdline")
  keys(":%s/c4/d4/g")
  local state = cmdline.state()
  eq(state.note, "3 notes match", "the count on the command line")
  local shown = ex.shown()
  eq(#shown.matches, 3, "the views are told the matches")
  local first = shown.notes[t:clips()[1].id]
  local change
  for _, m in pairs(first) do
    change = m.change
  end
  eq(change.pitch, 62, "and what each becomes")
  keys("<Esc>")
  eq(ex.shown(), nil, "Escape takes it away")
  eq(pitches(t:clips()[1]), "60 61 62 63", "and nothing changed")
  keys(":2,1d")
  eq(cmdline.state().note_level, "error", "a bad range is said while typing")
  eq(cmdline.state().note:find("`2,1`", 1, true) ~= nil, true, cmdline.state().note)
  keys("<Esc>:t1,")
  eq(cmdline.state().note, nil, "a range typed up to its comma says nothing yet")
  keys("t2")
  eq(cmdline.state().note_level ~= "error", true, "and is a range once finished")
  keys("<Esc>:5,")
  eq(cmdline.state().note, nil, "nor does a range of bars")
  keys("<Esc>:t2 1,2")
  eq(cmdline.state().note, "bars 1–2 on Drums", "a range says what it covers")
  local lines = api.ui_snapshot(100, 30)
  eq(lines[#lines]:find("bars 1–2 on Drums", 1, true) ~= nil, true, "on the bottom row: " .. lines[#lines])
  keys("<Esc>")
end)

test("ex: :s with c asks about each match, and what was said yes to is one undo step", function()
  local t = song()
  keys(":%s/c4/d4/gc<CR>")
  local cmdline = require("paw.views.cmdline")
  eq(cmdline.state().prompt:find("1 of 3", 1, true) ~= nil, true, "asks about the first: " .. cmdline.state().prompt)
  eq(ex.shown().current ~= nil, true, "which the views show")
  keys("y")
  keys("n")
  keys("y")
  eq(
    pitches(t:clips()[1]) .. "|" .. pitches(t:clips()[2]) .. "|" .. pitches(t:clips()[3]),
    "62 61 62 63|60 61 62 63|62 61 62 63",
    "yes, no, yes"
  )
  eq(T.undo_label(), ":%s/c4/d4/gc", "as one step")
  paw.undo()
  eq(pitches(t:clips()[3]), "60 61 62 63", "undone together")
  keys(":%s/c4/d4/gc<CR>")
  keys("<Esc>")
  eq(pitches(t:clips()[1]), "60 61 62 63", "Escape at once changes nothing")
  keys(":%s/c4/d4/gc<CR>")
  keys("a")
  eq(pitches(t:clips()[3]), "62 61 62 63", "a: this and all the rest")
end)

test("ex: completion offers marks, parts and pattern fields", function()
  song()
  paw.cursor.set_beat(4)
  keys("ma")
  local labels = {}
  for _, c in ipairs(paw.commands.complete("'")) do
    labels[#labels + 1] = c.label
  end
  eq(
    table.concat(labels, " "):match("^'<,'> 'a") ~= nil,
    true,
    "the selection and the marks after ': " .. table.concat(labels, " ")
  )
  local c = paw.commands.complete("t/dr")
  eq(c[1] and c[1].text, "t/Drums/ ", "parts after t/")
  c = paw.commands.complete("%s/ve")
  eq(c[1] and c[1].text, "%s/vel", "fields in a pattern")
  local found
  for _, entry in ipairs(paw.commands.complete("%tra")) do
    if entry.text == "%transpose" then found = true end
  end
  eq(found, true, "a command after a range")
end)

test("ex: an extension adds a pattern field and a command that takes a range", function()
  local t = song()
  ex.field("lyric", {
    level = "note",
    type = "text",
    get = function(item) return item.note.lyric end,
    set = function(_, value, change) change.lyric = value end,
  })
  run("1s/c4/lyric=la/")
  eq(t:clips()[1]:notes()[1].lyric, "la", "a field of its own, set")
  run("g/lyric:la/transpose 1")
  eq(t:clips()[1]:notes()[1].pitch, 61, "and matched")
  local counted
  paw.command("test.count", function(ctx) counted = #ex.items(ctx.range, "note") end, { range = true })
  run("t1 2,3test.count")
  eq(counted, 8, "a command with a range finds the notes in it")
  ex.fields:remove("lyric")
end)

test("ex: a clip whatever an extension keeps with it is MIDI, edited as any other", function()
  local t = song()
  -- A clip an older notation kept a score with: its notes are still the clip's.
  local clip = t:clips()[1]
  clip.meta = { score = { measures = {} } }
  local before, c4 = #clip:notes(), 0
  for _, n in ipairs(clip:notes()) do
    if n.pitch == 60 then c4 = c4 + 1 end
  end
  eq(c4 > 0, true, "the clip has C4s")
  paw.commands.exec("%s/c4/d4/g")
  c4 = 0
  for _, n in ipairs(clip:notes()) do
    if n.pitch == 60 then c4 = c4 + 1 end
  end
  eq(c4, 0, "every C4 is a D4 now")
  eq(#clip:notes(), before, "and no note is lost")
end)

test("ex: in a text buffer a line's ranges are lines, as the buffer reads them", function()
  local t = song()
  local L = paw.layout
  local before = L.capture()
  T.after(function()
    for _, buf in ipairs(L.buffers_list()) do
      if buf.type == "textbuf" then L.buf_delete(buf) end
    end
    L.restore(before)
  end)
  keys(":e paw://parts<CR>")
  local tb = require("paw.textbuf")
  keys(":2d<CR>")
  eq(#tb.buf().state.text.lines, 1, ":2d deletes the second line of the buffer")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "not bar 2 of the song")
  keys(":%s/Drums/Kit/<CR>")
  eq(api.part_get(api.part_list()[2]).name, "Drums", "and :s edits the text, not the notes, until :w")
end)

test(":messages keeps every message and lists the newest last", function()
  T.start({ engine = true, hide = { "pianoroll", "mixer", "devices" } })
  local before = #paw.ui.messages()
  paw.notify("added Synth to Part 1")
  local long = "one two three four five six seven eight nine ten " .. ("long "):rep(30) .. "end"
  paw.notify(long)
  eq(#paw.ui.messages(), math.min(500, before + 2), "both are kept")
  eq(paw.ui.messages()[#paw.ui.messages() - 1].text, "added Synth to Part 1", "the one a picker made too")
  paw.commands.run("messages")
  local pager = paw.ui.views:get("pager")
  eq(pager.lines[#pager.lines - 1].text, "added Synth to Part 1", "the page lists them, the newest last")
  paw.ui.close()
end)

test(":messages shows a message with a long path", function()
  T.start({ reset = T.restore_layout })
  paw.notify("saved /" .. string.rep("long-directory-name/", 12) .. "song.json")
  paw.cmd("messages")
  eq(T.screen(160, 48):find("song.json", 1, true) ~= nil, true, "the end of the path is on the screen")
  paw.ui.close()
end)

test(":edit and :e show a known buffer by name even when there is unsaved work", function()
  T.start({ reset = T.restore_layout })
  paw.add_part({ name = "Keys" })
  paw.ui.show("mixer")
  paw.commands.exec("e mixer")
  eq(paw.layout.buf_of(paw.layout.current()).name, "mixer", "`:e` shows the mixer here")
  paw.commands.exec("edit arrange")
  eq(
    paw.layout.buf_of(paw.layout.current()).name,
    "arrange",
    "`:edit` shows the arrange view here, not the project guard"
  )
  eq(api.project_get().path, nil, "no file was read")
  paw.commands.exec("edit paw://parts")
  eq(paw.layout.buf_of(paw.layout.current()).type, "textbuf", "an address opens its text buffer")
  eq(#api.part_list(), 1, "the work is still there")
end)

test("ex: a command on a range that holds nothing says so, and changes nothing", function()
  local t = song()
  local before = T.melody(t:clips()[1])
  for _, row in ipairs({
    { "t1 20,21transpose -24", "no notes in bars 20–21 on T" },
    { "20,21quantize", "no notes in bars 20–21" },
    { "20,21>", "nothing starts in bars 20–21" },
    { "20,21<", "nothing starts in bars 20–21" },
    { "20,21j", "nothing to join" },
    { "20,21 mute", "no clips in bars 20–21" },
    { "20,21s/c4/d4/", "no notes match `c4` in bars 20–21" },
  }) do
    keys(":" .. row[1] .. "<CR>")
    eq(T.message(), row[2], ":" .. row[1])
    eq(paw.ui.message.level ~= "error", true, ":" .. row[1] .. " is no error")
  end
  eq(T.melody(t:clips()[1]), before, "and nothing changed")
end)

test("ex: :t with a name goes to that part as :t2 goes to the second", function()
  local t, drums = song()
  paw.add_part({ name = "Drum Bus" })
  for _, row in ipairs({
    { "t drums", drums.id, nil, "the whole name, in any case" },
    { "t 1", t.id, nil, "a number is the part with that number" },
    { "t Drum", t.id, "“Drum” names 2 parts: Drums, Drum Bus; give the whole name", "two parts never guess" },
    { "t Choir", t.id, "no part named “Choir”", "no such part says so" },
  }) do
    paw.cursor.set_part(t)
    if row[3] then T.expect_error(row[3]:gsub("%p", "%%%0")) end
    keys(":" .. row[1] .. "<CR>")
    eq(paw.cursor.part().id, row[2], ":" .. row[1] .. ": " .. row[4])
    if row[3] then eq(T.message(), row[3], ":" .. row[1] .. " says why") end
  end
end)

test("^ and $ hold a name to its start and end in /, :t/.../ and name:, and \\ takes them as they are", function()
  T.start()
  local parts = {}
  for _, name in ipairs({ "Bass", "Sub Bass", "Bass DI", "^hi", "10$" }) do
    parts[#parts + 1] = paw.add_part({ name = name })
  end
  for i, name in ipairs({ "Verse", "Verse 2", "Pre Verse" }) do
    parts[1]:add_clip({ name = name, start = (i - 1) * 4, length = 4 })
  end
  paw.flush()
  paw.ui.focus("arrange")
  local function marked(field)
    local names = {}
    for _, part in ipairs(parts) do
      if part[field] then names[#names + 1] = part.name end
    end
    return table.concat(names, ", ")
  end
  --- The places that `/` and `n` go to for `pattern`, from the first part.
  local function found(pattern)
    paw.cursor.set_part(parts[#parts].id)
    paw.cursor.set_beat(0)
    T.keys("<Esc>/" .. pattern .. "<CR>")
    local places, seen = {}, {}
    while true do
      local place = paw.part(paw.cursor.part_id()).name .. "@" .. paw.cursor.beat
      if seen[place] then break end
      seen[place], places[#places + 1] = true, place
      T.keys("n")
    end
    table.sort(places)
    return table.concat(places, ", ")
  end
  for _, row in ipairs({
    { "Bass", "Bass, Sub Bass, Bass DI" },
    { "^bass", "Bass, Bass DI" },
    { "Bass$", "Bass, Sub Bass" },
    { "^Bass$", "Bass" },
    { "^\\^", "^hi" },
    { "\\$$", "10$" },
  }) do
    T.keys("<Esc>:t/" .. row[1] .. "/ solo<CR>")
    eq(marked("solo"), row[2], ":t/" .. row[1] .. "/")
    T.keys("<Esc>:t* unsolo<CR>")
  end
  T.keys("<Esc>:t/10<Tab>solo<CR>")
  eq(marked("solo"), "10$", "the name that <Tab> completes finds its part")
  T.keys("<Esc>:t* unsolo<CR>")
  eq({ paw.util.find_name("a$", "\255a") }, { 2, 2 }, "a line that is not UTF-8 is read as bytes")
  T.keys("<Esc>:t/Ba<Tab>solo<CR>")
  eq(marked("solo"), "Bass", "<Tab> gives the pattern of one part when the plain name finds more")
  T.keys("<Esc>:t* unsolo<CR>")
  for _, row in ipairs({
    { "^bass", "Bass DI@0, Bass@0" },
    { "bass$", "Bass@0, Sub Bass@0" },
    { "^verse$", "Bass@0" },
    { "verse$", "Bass@0, Bass@8" },
    { "\\$$", "10$@0" },
  }) do
    eq(found(row[1]), row[2], "/" .. row[1])
  end
  T.keys("<Esc>:%g/name:^Verse$/mute<CR>")
  local muted = {}
  for _, clip in ipairs(parts[1]:clips()) do
    if clip.muted then muted[#muted + 1] = clip.name end
  end
  eq(muted, { "Verse" }, ":g/name:^Verse$/")
  T.keys("<Esc>:%s/name:Verse$/name:Chorus/g<CR>")
  local names = {}
  for _, clip in ipairs(parts[1]:clips()) do
    names[#names + 1] = clip.name
  end
  eq(names, { "Chorus", "Verse 2", "Pre Chorus" }, ":s replaces the end that $ found")
end)
