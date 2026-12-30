local T = ...
local api = paw.api
local test, eq, keys, near = T.test, T.eq, T.keys, T.near

local nests = dofile("tests/tools/nest_song.lua")(T)
local song, cases = nests.song, nests.cases

local function said() return paw.ui.message.text end

--- Make the song of `case`, and go with the keys into its innermost
--- subproject, with the cursor at the moment `case.at`. Gives the part
--- there, and the beat of the cursor.
local function inside(case)
  song(case)
  paw.cursor.set_beat(case.at[1])
  for _ = 2, #case.at do
    keys("znn")
  end
  paw.opt.grid = 1
  eq(paw.cursor.beat, case.at[#case.at], "the moment of the case")
  return paw.scope.parts()[1], paw.cursor.beat
end

--- The same case, with the engine for a render.
local function heard(case)
  return { name = case.name, song = case.song, nests = case.nests, at = case.at, engine = true }
end

--- A clip of eight bars with a short note of its own pitch on each beat.
local function melody(part)
  local notes = {}
  for beat = 0, 31 do
    notes[beat + 1] = { pitch = 48 + beat, start = beat, length = 0.5 }
  end
  api.clip_add(part, { start = 0, length = 32, notes = notes })
  paw.part(part):add_device("synth", { attack = 0.001, release = 0.01 })
  paw.flush()
end

local function sound(from, to) return T.wav_data(T.render({ start = from, ["end"] = to, tail = 0, bits = 16 })) end

--- A device whose left side gives its tempo and whose right side its beat.
local PLACE_LEVEL = [[
  local dev = require("paw.dsp").device {}
  function dev.process(b)
    local l, r = b.tempo * 0.001, b.beat * 0.01
    for i = 0, b.frames - 1 do b.left[i], b.right[i] = l, r end
  end
  return dev
]]

for _, case in ipairs(cases) do
  test("a render of a selection in a subproject is that stretch of the song: " .. case.name, function()
    local part, beat = inside(heard(case))
    melody(part)
    local from, to = case.at[1], paw.time.song_beat(beat + 2)
    local want = sound(from, to)
    keys("vl")
    local got = T.render({ range = "selection", tail = 0, bits = 16 })
    eq(T.channel_peaks(got) > 0.01, true, "the notes of the selection sound")
    eq(T.wav_data(got) == want, true, "sample for sample as the song plays them")
    local path = T.scratch .. "/selection.wav"
    os.remove(path)
    keys(":export " .. path .. " bits=16 tail=0<CR>")
    T.settle()
    eq(T.wav_data({ path = path }) == want, true, ":export of the selection")
  end)

  test("the commands of regions in a subproject work at the moment of the song: " .. case.name, function()
    local _, beat = inside(case)
    local at = { case.at[1], paw.time.song_beat(beat + 2) }
    keys("vl:region Verse<CR>")
    local r = paw.regions.list()[1]
    near(r.beat, at[1], 1e-6, "its start")
    near(r.beat + r.length, at[2], 1e-6, "its end")
    keys("0:region.goto Verse<CR>")
    near(paw.cursor.beat, beat, 1e-6, ":region.goto goes to it")
    keys("0]r")
    near(paw.cursor.beat, beat, 1e-6, "]r goes to it")
    keys("var")
    local sel = paw.selection.extent()
    near(sel.c0, beat, 1e-6, "ar starts with it")
    near(sel.c1, beat + 2, 1e-6, "ar ends with it")
    keys("<Esc>:region.rename Chorus<CR>")
    eq(paw.regions.list()[1].name, "Chorus", "the region at the cursor")
    keys(":narrow Chorus<CR>")
    local from, to = paw.scope.span()
    near(from, beat, 1e-6, "a scope of it starts with it")
    near(to, beat + 2, 1e-6, "a scope of it ends with it")
    keys("uu")
    eq(#paw.regions.list(), 0, "u takes the region back")
  end)

  test("a tempo typed in a subproject is the tempo that plays there, in one map: " .. case.name, function()
    local _, beat = inside(case)
    local seconds = paw.time.to_seconds(beat)
    keys(":tempo 90 here<CR>")
    near(paw.time.tempo_at(beat), 90, 1e-6, "the window's tempo at the cursor")
    near(paw.time.to_seconds(beat), seconds, 1e-6, "what is before it plays as before")
    local owner
    for i = #case.nests, 1, -1 do
      owner = owner or case.nests[i].tempo and i
    end
    eq(#api.tempo_points().tempos, #(case.song or {}) + (owner and 1 or 2), "the changes in the song's map")
    for i, n in ipairs(case.nests) do
      local tempo = api.nest_get(api.nest_list()[i]).tempo
      if n.tempo then eq(#tempo.points, #n.tempo + (i == owner and 1 or 0), "the changes in the map of Sub " .. i) end
    end
    keys("u")
    eq(paw.time.tempo_at(beat) ~= 90, true, "u takes it back")
  end)

  test("a device in a subproject sees the time of its place: " .. case.name, function()
    local part, beat = inside(heard(case))
    local dir = T.scratch .. "/devices"
    os.execute("mkdir -p '" .. dir .. "'")
    T.write_file(dir .. "/place_level.lua", PLACE_LEVEL)
    paw.luadev.add_dir(dir)
    paw.part(part):add_device("lua:place_level")
    local from = case.at[1]
    local tempo, position = T.channel_peaks(T.render({ start = from, ["end"] = from + 0.01, tail = 0, bits = 16 }))
    near(tempo * 1000, paw.time.tempo_at(beat), 0.05, "the tempo")
    near(position * 100, beat, 0.05, "the beat")
  end)
end

test(":tempo in a subproject names the place whose tempo it changed", function()
  local follows = { { start = 16, tempo = { { 0, 60 } } }, { start = 4 } }
  for _, row in ipairs({
    { nests = { { start = 16 } }, at = { 24, 8 }, said = "90 bpm: the song's tempo at bar 7" },
    { nests = follows, at = { 24, 4, 0 }, said = "90 bpm: Sub 1's tempo at bar 2" },
    { nests = follows, at = { 28, 6, 2 }, said = "90 bpm: Sub 1's tempo at 2.3" },
  }) do
    inside(row)
    keys(":tempo 90 here<CR>")
    eq(said(), row.said)
  end
end)

test("the points of the tempo row of a subproject leave what plays before its block", function()
  inside({ nests = { { start = 16, tempo = { { 0, 60 }, { 2, 80 } } }, { start = 4 } }, at = { 23, 4, 0 } })
  paw.tempolane.set_points({ { beat = 0, bpm = 100 }, { beat = 4, bpm = 50 } })
  local points = {}
  for i, p in ipairs(api.nest_get(api.nest_list()[1]).tempo.points) do
    points[i] = { p.beat, p.bpm }
  end
  eq(points, { { 0, 60 }, { 2, 80 }, { 4, 100 }, { 8, 50 } }, "the map of Sub 1")
  eq(#api.tempo_points().tempos, 1, "the song's map")
end)

test("a subproject made inside one with its own tempo starts with the time that plays there", function()
  inside(cases[1])
  keys(":nest.new Deep 1 6/8 tempo=own<CR>")
  local ids = api.nest_list()
  eq(api.nest_get(ids[#ids]).tempo.points[1].bpm, 60, "the tempo that plays there")
  eq(#api.tempo_points().signatures, 1, "the song keeps its bars")
end)

for _, row in ipairs({
  { "in one with its own tempo", tempo = { { 0, 60 } }, length = 16 },
  { "in one that follows the song", length = 32 },
}) do
  test("a block in a subproject keeps what it plays when its tempo changes: " .. row[1], function()
    inside(heard({ nests = { { start = 16, tempo = row.tempo } }, at = { 16, 0 } }))
    keys(":nest.new Deep 2 tempo=own<CR>")
    local block = paw.scope.blocks()[2]
    eq(api.clip_get(block).length, 8, "a new block")
    local part = paw.scope.parts()[1]
    api.clip_add(part, { start = 0, length = 8, notes = { { pitch = 60, start = 6, length = 0.5 } } })
    paw.part(part):add_device("synth", { attack = 0.001, release = 0.01 })
    keys(":tempo 30<CR>")
    near(api.clip_get(block).length, row.length, 1e-6, "the block at the new tempo")
    local info = T.render({ start = 16, ["end"] = 64, tail = 0, bits = 16 })
    eq(T.channel_peaks(info, 12, 12.9) > 0.01, true, "its last note, 12 s in, still sounds")
    keys("u")
    eq(api.clip_get(block).length, 8, "u")
  end)
end

test("a sound in a subproject keeps its seconds when a tempo around it changes", function()
  local part = inside(heard({ nests = { { start = 16, tempo = { { 0, 60 } } } }, at = { 16, 0 } }))
  local file = T.scratch .. "/two-seconds.wav"
  T.tone("tone", 4, "A3")
  paw.render(file, { start = 0, ["end"] = 4, tail = 0 })
  local clip = api.clip_add(part, { file = file, start = 0 })
  near(api.clip_get(clip).length, 2, 1e-6, "two seconds at 60 bpm")
  keys(":tempo 120<CR>")
  near(api.clip_get(clip).length, 4, 1e-6, "and at 120 bpm")
  keys("zw:tempo 60<CR>")
  near(api.clip_get(clip).length, 4, 1e-6, "the tempo of the song is not its tempo")
end)

test("a bounce of bars in a subproject plays as the bars did", function()
  local part = inside(heard({ nests = { { start = 16, tempo = { { 0, 60 } } } }, at = { 24, 4 } }))
  melody(part)
  keys(":2,2bounce<CR>")
  local bounced
  for _, id in ipairs(paw.scope.parts()) do
    for _, c in ipairs(api.clip_list(id)) do
      if c.kind == "audio" then bounced = c end
    end
  end
  near(bounced.start, 4, 1e-6, "the clip starts at its bar")
  near(bounced.length, 4 + 2, 1e-3, "a bar and the tail of two seconds at 60 bpm")
  local info = T.render({ start = 16, ["end"] = 48, tail = 0, bits = 16 })
  local silent = {}
  for beat = 0, 15 do
    if T.channel_peaks(info, beat + 0.05, beat + 0.45) < 0.01 then silent[#silent + 1] = beat end
  end
  eq(silent, {}, "each note of the bars before, in and after the bounce sounds")
end)

--- Put the subproject that the block `block` plays in the song again, at
--- the beat `start`.
local function again(block, start, length)
  local clip = api.clip_get(block)
  local id = api.clip_add(clip.part, { nest = clip.nest, start = start })
  api.clip_set(id, "length", length)
  paw.flush()
  return id
end

--- A new subproject of 16 beats with its own tempo, 60 bpm.
local function deep()
  local tempo = { mode = "own", points = { { beat = 0, bpm = 60 } } }
  return api.nest_add({ name = "Deep", length = 16, tempo = tempo })
end

--- The beats from `from` to `to` of the song at which nothing sounds.
local function silent_beats(from, to)
  local info, silent = T.render({ start = from, ["end"] = to, tail = 0, bits = 16 }), {}
  for beat = 0, to - from - 1 do
    local at = paw.time.to_seconds(from + beat) - paw.time.to_seconds(from)
    if T.channel_peaks(info, at + 0.02, at + 0.2) < 0.01 then silent[#silent + 1] = from + beat end
  end
  return silent
end

test("a tempo in the first place of a subproject leaves a nested block, and the sound of the second place", function()
  local nested = { { start = 0 }, { start = 0, tempo = { { 0, 60 } } } }
  local blocks, part = song({ engine = true, song = { { 32, 120 } }, nests = nested })
  melody(part)
  api.clip_set(blocks[2], "length", 16)
  again(blocks[1], 64, 32)
  paw.cursor.set_beat(0)
  local before = sound(64, 80)
  keys(":tempo 60<CR>")
  eq({ paw.time.tempo_at(0), paw.time.tempo_at(64) }, { 60, 120 }, "the tempo of each place")
  eq(api.clip_get(blocks[2]).length, 16, "the block")
  eq(sound(64, 80) == before, true, "the second place, sample for sample")
  keys("u")
  eq(paw.time.tempo_at(0), 120, "u")
end)

--- Drag the first change of the tempo lane from 120 bpm down to 100 and
--- back, two bpm at a time.
local function drag_tempo()
  local function to(bpm)
    paw.frontend.act.tempo_point_move(0, 0, paw.tempolane.fraction(bpm))
    near(paw.time.tempo_at(0), bpm, 1e-6, "the drag")
  end
  paw.tempolane.show(true)
  for bpm = 118, 100, -2 do
    to(bpm)
  end
  for bpm = 102, 120, 2 do
    to(bpm)
  end
  paw.tempolane.show(false)
end

local function slow_each_place()
  for _ = 1, 5 do
    for _, beat in ipairs({ 0, 32 }) do
      paw.cursor.set_beat(beat)
      keys(":tempo 60 here<CR>")
      eq(paw.time.tempo_at(beat), 60, "the tempo from beat " .. beat)
    end
    paw.tempolane.set_points({ { beat = 0, bpm = 120 }, { beat = 32, bpm = 120 } })
  end
end

for _, row in ipairs({
  { ":tempo 60 and :tempo 120, five times", edit = function() keys((":tempo 60<CR>:tempo 120<CR>"):rep(5)) end },
  { ":tempo 121 and :tempo 120, twenty times", edit = function() keys((":tempo 121<CR>:tempo 120<CR>"):rep(20)) end },
  { "a drag of the tempo lane", edit = drag_tempo },
  { "one place after the other to 60, and all back, five times", edit = slow_each_place },
}) do
  for places = 2, 3 do
    test(("clips in a subproject in %d places keep their lengths over %s"):format(places, row[1]), function()
      local blocks, part = song({ engine = true, song = { { 32, 120 } }, nests = { { start = 0 } } })
      local file = T.scratch .. "/four-beats.wav"
      T.tone("tone", 16, "A3")
      paw.render(file, { start = 0, ["end"] = 16, tail = 0 })
      local clips = {
        api.clip_add(part, { file = file, start = 0, length = 4 }),
        api.clip_add(part, { file = file, start = 4, length = 4 }),
        api.clip_add(part, { nest = deep(), start = 8, length = 5 }),
      }
      for place = 2, places do
        again(blocks[1], 64 * (place - 1), 32)
      end
      paw.cursor.set_beat(0)
      row.edit()
      near(paw.time.tempo_at(0), 120, 1e-6, "the tempo is back")
      for i, length in ipairs({ 4, 4, 5 }) do
        near(api.clip_get(clips[i]).length, length, 1e-6, "clip " .. i)
      end
    end)
  end
end

test("a block that is pasted in a subproject keeps its length", function()
  local part = inside({ nests = { { start = 16 } }, at = { 16, 0 } })
  api.clip_add(part, { nest = deep(), start = 0, length = 5 })
  paw.flush()
  keys("yicp")
  local lengths = {}
  for i, clip in ipairs(api.clip_list(part)) do
    lengths[i] = clip.length
  end
  eq(lengths, { 5, 5 })
end)

test("a bounce in the shorter place of a subproject sounds to the end of the longer one", function()
  local blocks, part = song({ engine = true, nests = { { start = 0 } } })
  local block = blocks[1]
  melody(part)
  api.clip_set(block, "length", 8)
  again(block, 64, 32)
  eq(silent_beats(64, 96), {}, "each note before the bounce")
  paw.cursor.set_beat(0)
  keys("znn:bounce<CR>")
  T.settle()
  eq(api.part_get(part).mute, true, "the bounce is made")
  eq(silent_beats(64, 96), {}, "each note after the bounce")
end)

test("an export of the parts of a subproject has each place where it plays", function()
  local blocks, part = song({ engine = true, nests = { { start = 16 } } })
  local block = blocks[1]
  melody(part)
  api.clip_set(block, "length", 8)
  again(block, 32, 8)
  local want = sound(0, 40)
  paw.cursor.set_beat(34)
  keys("znn")
  local path = T.scratch .. "/Inner 1.wav"
  os.remove(path)
  keys(":export " .. T.scratch .. "/{part}.wav each=part tap=post in=song bits=16 tail=0<CR>")
  T.settle()
  eq(T.wav_data({ path = path }) == want, true, "sample for sample as the song plays it")
end)

test("a part of a subproject rendered with its return row sounds once, through the devices of the row", function()
  local blocks, part = song({ engine = true, nests = { { start = 0 } } })
  melody(part)
  local row = api.clip_get(blocks[1]).part
  api.part_set(row, { volume = -6 })
  paw.flush()
  local want = sound(0, 8)
  local got = T.render({ parts = { row, part }, tap = "post", start = 0, ["end"] = 8, tail = 0, bits = 16 })
  eq(T.wav_data(got) == want, true, "sample for sample as the song plays it")
end)

for _, row in ipairs({
  {
    "a block",
    add = function(part)
      local nest =
        api.nest_add({ name = "Deep", length = 16, tempo = { mode = "own", points = { { beat = 0, bpm = 60 } } } })
      return api.clip_add(part, { nest = nest, start = 0 })
    end,
    length = 64,
  },
  {
    "an audio clip",
    add = function(part)
      local file = T.scratch .. "/four-seconds.wav"
      T.tone("tone", 8, "A3")
      paw.render(file, { start = 0, ["end"] = 8, tail = 0 })
      return api.clip_add(part, { file = file, start = 0 })
    end,
    length = 16,
  },
}) do
  test("what is new in a subproject lasts to its end in the faster place too: " .. row[1], function()
    local blocks, part = song({ engine = true, song = { { 64, 240 } }, nests = { { start = 0 } } })
    again(blocks[1], 64, 64)
    near(api.clip_get(row.add(part)).length, row.length, 1e-6, "its length at 240 bpm")
  end)
end
