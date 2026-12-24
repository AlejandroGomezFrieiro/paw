-- Recording in a subproject: a take and a pass of automation land on the
-- beats of the subproject that played when they were made. Loaded by
-- tests/suite.lua.
local T = ...
local api = paw.api
local test, eq, near, keys = T.test, T.eq, T.near, T.keys
local nests = dofile("tests/tools/nest_song.lua")(T)
local cases = nests.cases

--- The longest time between a message of the keyboard and the block that
--- takes it, in seconds.
local BLOCK = 0.03

--- The song of `case` with a keyboard and a sound input, in front the
--- subproject at the end of its blocks with the cursor on its last part,
--- which is armed: for the keyboard with a synth, or with `sound` for the
--- input. Gives the blocks and the part.
local function studio(case, sound)
  local blocks = nests.song({
    song = case.song,
    nests = case.nests,
    engine = { test_input = { frequency = 440, level = -12, channels = 2 }, test_midi = { "Keys A" } },
  })
  T.after(function() paw.transport.seek(0) end)
  paw.project.save(T.scratch .. "/nest-record")
  paw.cursor.set_beat(case.at[1])
  for _ = 2, #case.at do
    keys("znn")
  end
  eq(paw.cursor.beat, case.at[#case.at], "the cursor in the subproject")
  local part = paw.cursor.part()
  if not sound then part:add_device("synth", { attack = 0.001, release = 0.01 }) end
  keys(sound and "Isignal 1<CR>" or "IKeys A<CR>")
  keys("r")
  return blocks, part
end

--- Play a note on the keyboard from the beat `from` of the song for
--- `length` beats. Gives the beat of the song at which it sounded.
local function press(from, length)
  T.until_beat(from)
  local at = paw.transport.position
  paw.midi.inject({ type = "note_on", pitch = 60, velocity = 100, port = "Keys A", channel = 1 })
  T.until_beat(from + length)
  paw.midi.inject({ type = "note_off", pitch = 60, port = "Keys A", channel = 1 })
  return at
end

local function stop()
  keys("<leader><Space>")
  T.until_recorded()
end

--- The seconds from the beat `from` of the song at which a sound begins in
--- a render from there to the beat `to`.
local function onsets(from, to)
  local info = T.render({ start = from, ["end"] = to, tail = 0, bits = 16 })
  local out, silent = {}, 1000
  for i, v in ipairs(T.samples(info)) do
    if math.abs(v) < 0.001 then
      silent = silent + 1
    else
      if silent >= 1000 then out[#out + 1] = (i - 1) / info.sample_rate end
      silent = 0
    end
  end
  return out
end

for _, case in ipairs(cases) do
  test("R in a subproject records each note where the song played it: " .. case.name, function()
    local _, part = studio(case)
    local from = case.at[1]
    keys("R")
    local played = { press(from + 0.5, 0.5), press(from + 3, 0.5) }
    T.until_beat(from + 4)
    stop()
    local clips = part:clips()
    eq(#clips, 1, "one take")
    near(clips[1].start, case.at[#case.at], 1e-6, "from the cursor")
    local heard = onsets(from, from + 5)
    eq(#heard, 2, "two notes in the render")
    for i, at in ipairs(played) do
      near(heard[i], api.tempo_seconds(at) - api.tempo_seconds(from), BLOCK, "note " .. i)
    end
  end)
end

--- One subproject at 60 bpm from beat 16 of the song, at 120 bpm, with
--- the cursor on its beat 3 (beat 22 of the song).
local function slow(at) return { nests = { { start = 16, tempo = { { 0, 60 } } } }, at = at or { 22, 3 } } end

--- The place of each clip of `part`: its start and length to a hundredth
--- of a beat, and its number of takes.
local function placed(part)
  local out = {}
  for i, c in ipairs(part:clips()) do
    local function round(beat) return math.floor(beat * 100 + 0.5) / 100 end
    out[i] = { round(c.start), round(c.length), (paw.takes.count(c.id)) }
  end
  return out
end

for _, case in ipairs({ cases[2], cases[3], cases[8] }) do
  test("a sound recorded in a subproject plays from where it was recorded to where it ended: " .. case.name, function()
    local _, part = studio(case, true)
    local from = case.at[1]
    keys("R")
    T.until_beat(from + 6)
    stop()
    local ended = paw.transport.position
    eq(#part:clips(), 1, "one take")
    near(part:clips()[1].start, case.at[#case.at], 1e-6, "from the cursor")
    local info = T.render({ start = from - 1, ["end"] = from + 8, tail = 0, bits = 16 })
    local first, last
    for i, v in ipairs(T.samples(info)) do
      if math.abs(v) > 0.001 then
        first, last = first or i / info.sample_rate, i / info.sample_rate
      end
    end
    local function after(beat) return api.tempo_seconds(beat) - api.tempo_seconds(from - 1) end
    near(first, after(from), 0.01, "the first sound")
    near(last, after(ended), BLOCK, "the last sound")
  end)
end

test("the edges of a take in a subproject are beats of the subproject", function()
  local rows = {
    { what = "a punch", keys = ":punch 2 3<CR>R", till = 40.5, want = { { 4, 8, 1 } } },
    { what = "a count-in", keys = ":countin 1<CR>R", till = 26, want = { { 3, 2, 1 } } },
    { what = "a loop", keys = ":transport.loop 2 2<CR>2|R", till = 28, rounds = 1, want = { { 4, 4, 2 } } },
    {
      what = "a move while it records",
      keys = "R",
      till = 26,
      seek = 32,
      on = 36,
      want = { { 3, 2, 1 }, { 8, 2, 1 } },
    },
  }
  for _, row in ipairs(rows) do
    local _, part = studio(slow(), true)
    T.after(function()
      paw.cmd("punch", { "off" })
      paw.opt.count_in = 0
    end)
    keys(row.keys)
    T.until_beat(row.till, row.rounds)
    if row.seek then
      paw.transport.seek(row.seek)
      T.until_beat(row.on)
    end
    stop()
    local got = placed(part)
    eq(#got, #row.want, row.what .. ": clips")
    for i, want in ipairs(row.want) do
      near(got[i][1], want[1], 0.02, row.what .. ": the start of clip " .. i)
      near(got[i][2], want[2], 0.05, row.what .. ": the length of clip " .. i)
      eq(got[i][3], want[3], row.what .. ": the takes of clip " .. i)
    end
    paw.cmd("punch", { "off" })
    paw.opt.count_in = 0
  end
end)

test("a take keeps the time of the subproject that it started in", function()
  local changes = {
    { what = "the window leaves the subproject", change = function() keys("zw") end },
    { what = "the block moves", change = function(blocks) api.clip_set(blocks[1], "start", 24) end },
    { what = "the block goes", change = function(blocks) api.clip_remove(blocks[1]) end },
  }
  for _, row in ipairs(changes) do
    local blocks, part = studio(slow())
    keys("R")
    press(23, 1)
    row.change(blocks)
    press(25, 1)
    stop()
    local clip = part:clips()[1]
    near(clip.start, 3, 1e-6, row.what .. ": the start")
    local notes = clip:notes()
    eq(#notes, 2, row.what .. ": the notes")
    near(notes[1].start, 0.5, BLOCK, row.what .. ": the first note")
    near(notes[2].start, 1.5, BLOCK, row.what .. ": the second note")
  end
end)

test("a take that starts before the subproject begins at its beat 0, and says what it leaves out", function()
  local _, part = studio(slow({ 16, 0 }))
  paw.transport.seek(12)
  paw.transport.record()
  press(13, 1)
  local at = press(18, 1)
  stop()
  eq(placed(part)[1][1], 0, "from beat 0")
  T.ok(T.said("its first 2.0 s were played before"), "the message")
  local heard = onsets(12, 20)
  eq(#heard, 1, "one note in the render")
  near(heard[1], api.tempo_seconds(at) - api.tempo_seconds(12), BLOCK, "where it was played")
end)

test("a take outside the time of the subproject is kept, and a message tells where", function()
  for _, sound in ipairs({ false, true }) do
    for _, row in ipairs({
      { from = 8, start = 0, says = "before Sub 1 starts" },
      { from = 84, start = 34, says = "after Sub 1 ends" },
    }) do
      local what = (sound and "a sound " or "notes ") .. row.says
      local _, part = studio(slow({ 16, 0 }), sound)
      local mark = T.message_mark()
      paw.transport.seek(row.from)
      paw.transport.record()
      if sound then
        T.until_beat(row.from + 3)
      else
        press(row.from + 1, 1)
      end
      stop()
      near(part:clips()[1].start, row.start, 0.02, what .. ": the clip")
      if not sound then near(part:clips()[1]:notes()[1].start, 0.5, BLOCK, what .. ": its note") end
      local said = {}
      for i, m in ipairs(T.messages_since(mark)) do
        said[i] = m.text
      end
      T.contains(table.concat(said, "\n"), row.says, what .. ": the message")
    end
  end
end)

test("a take over a clip of a subproject joins it, also when the window left the subproject", function()
  T.after(function() paw.opt.midi_record = "new" end)
  for _, leave in ipairs({ "", "zw" }) do
    local _, part = studio(slow())
    paw.opt.midi_record = "merge"
    part:add_clip({ start = 2, length = 4, notes = { { pitch = 48, start = 0, length = 1 } } })
    keys("R")
    press(23, 1)
    keys(leave)
    stop()
    eq(#part:clips(), 1, "one clip after R " .. leave)
    local notes = part:clips()[1]:notes()
    eq({ part:clips()[1].start, #notes }, { 2, 2 }, "with both notes")
    near(notes[2].start, 1.5, BLOCK, "where it was played")
  end
end)

test("a sound over a sound of a subproject is a take of it, also when the window left the subproject", function()
  for _, leave in ipairs({ "", "zw" }) do
    local _, part = studio(slow(), true)
    keys("R")
    T.until_beat(30)
    stop()
    paw.cursor.set_beat(4)
    keys("R")
    T.until_beat(26)
    keys(leave)
    stop()
    local clips = part:clips()
    eq(#clips, 3, "three pieces after R " .. leave)
    for i, want in ipairs({ { 3, 0, 1 }, { 4, 0, 2 }, { 5, 2, 1 } }) do
      near(clips[i].start, want[1], 0.02, "the start of piece " .. i)
      near(clips[i]:get().offset, want[2], 0.02, "the seconds of its file before piece " .. i)
      eq(paw.takes.count(clips[i].id) > 1, want[3] > 1, "the takes of piece " .. i)
    end
  end
end)

test("a take of a subproject in two blocks that overlap goes to the one that was entered", function()
  for _, row in ipairs({ { entered = 1, at = 4 }, { entered = 2, at = 2 } }) do
    local blocks, part = studio(slow())
    keys("zw")
    local other = paw.add_part({ name = "Again" }).id
    blocks[2] = api.clip_add(other, { nest = api.clip_get(blocks[1]).nest, start = 20 })
    paw.flush()
    paw.scope.enter(paw.scope.of_clip(blocks[row.entered]))
    paw.transport.seek(24)
    paw.transport.play()
    T.until_beat(24.1)
    keys("R")
    press(25, 1)
    stop()
    near(part:clips()[1].start, row.at, 0.1, "through block " .. row.entered)
  end
end)

test("a take that starts a little before the block that was entered is in that block", function()
  local blocks = studio(slow({ 16, 0 }))
  api.clip_set(blocks[1], "length", 16)
  keys("zw")
  local again = api.clip_add(api.part_add({ name = "Again" }), { nest = api.clip_get(blocks[1]).nest, start = 32 })
  paw.flush()
  paw.scope.enter(paw.scope.of_clip(again))
  paw.transport.seek(30)
  paw.transport.record()
  local at = press(34, 1)
  stop()
  local heard = onsets(32, 40)
  eq(#heard, 1, "one note in the render of the second block")
  near(heard[1], api.tempo_seconds(at) - api.tempo_seconds(32), BLOCK, "where it was played")
end)

test("a pass of automation in a subproject writes on the beats that played", function()
  for _, mode in ipairs({ "touch", "latch", "write" }) do
    local _, part = studio(slow({ 24, 4 }))
    keys(":nest.meter 3/4<CR>")
    part.automation = mode
    local lane = part:automate("volume")
    lane:set_points({ { 0, -20 }, { 32, -20 } })
    local pass
    local handle = paw.on("automation.pass", function(e) pass = e end)
    T.after(function() paw.off(handle) end)
    paw.transport.seek(24)
    paw.transport.play()
    T.until_beat(26)
    part.volume = -3
    T.until_beat(28)
    T.stop()
    paw.flush()
    eq(
      { pass and #pass.path, T.said(mode .. " pass on Inner 1: volume, 2." .. (mode == "write" and 2 or 3)) },
      { 1, true },
      mode .. ": the pass, and its message"
    )
    near(pass.from, mode == "write" and 4 or 5, 0.1, mode .. ": from")
    if mode ~= "touch" then near(pass.to, 6, 0.1, mode .. ": to") end
    near(api.lane_value_at(lane.id, 4.9), mode == "write" and 0 or -20, 0.5, mode .. ": before the change")
    near(api.lane_value_at(lane.id, 5.2), -3, 0.5, mode .. ": after the change")
  end
end)

--- Let the song go on after the end of the block of `slow` at beat 80: the
--- window of a subproject loops its block.
local function onward() api.transport_set("loop_enabled", false) end

test("a take in a subproject comes back from the safety copy as a stop leaves it", function()
  for _, row in ipairs({
    { what = "inside", from = 22, to = 26 },
    { what = "inside a block that moved", from = 22, to = 26, move = 40 },
    { what = "from before the subproject", from = 12, to = 20 },
    { what = "all before the subproject", from = 2, to = 8 },
    { what = "past the end of the subproject", from = 76, to = 84 },
    { what = "all after the subproject", from = 84, to = 88 },
    { what = "notes inside", from = 22, to = 26, notes = true },
    { what = "notes inside a block that moved", from = 22, to = 26, move = 40, notes = true },
    { what = "notes from before the subproject", from = 12, to = 20, notes = true },
    { what = "notes all before the subproject", from = 2, to = 8, notes = true },
  }) do
    local blocks, part = studio(slow({ 16, 0 }), not row.notes)
    onward()
    paw.transport.seek(row.from)
    paw.transport.record()
    if row.notes then press(row.to - 2, 1) end
    T.until_beat(row.to)
    local copy = T.scratch .. "/nest-take.json"
    if row.move then api.clip_set(blocks[1], "start", row.move) end
    api.project_backup(copy, { path = paw.project.path, time = 100, pid = 999999999 })
    stop()
    local function clips(of)
      local out = {}
      for i, c in ipairs(of:clips()) do
        out[i] = c:get()
      end
      return out
    end
    local want, id = clips(part), part.id
    local notes = row.notes and api.clip_notes(want[1].id)
    paw.project.new()
    api.project_recover(copy)
    local got = clips(paw.part(id))
    eq({ #want, #got }, { 1, 1 }, row.what .. ": the clips of the stop and of the copy")
    if row.notes then
      near(got[1].start, want[1].start, 1e-6, row.what .. ": start")
      eq(#notes, 1, row.what .. ": the note")
      eq(api.clip_notes(got[1].id), notes, row.what .. ": the notes")
    else
      for _, field in ipairs({ "start", "offset", "source_tempo" }) do
        near(got[1][field], want[1][field], 1e-6, row.what .. ": " .. field)
      end
    end
    near(got[1].length, want[1].length, 0.2, row.what .. ": what the file holds")
    eq({ got[1].name, got[1].lane }, { want[1].name, want[1].lane }, row.what .. ": its name and lane")
  end
end)

test("each piece of a take that is cut tells the take and where it was played", function()
  local _, part = studio(slow(), true)
  keys("R")
  T.until_beat(30)
  stop()
  local take = api.take_clip(part:clips()[1].id)
  keys("zw")
  api.arrange_clear(part.id, 4, 5)
  local pieces = part:clips()
  eq(#pieces, 2, "two pieces")
  eq(api.take_clip(pieces[2].id), take, "the take of the second")
  near(api.take_beat(pieces[2].id, pieces[2].start), 26, 1e-6, "beat 5 of the subproject, in the song")
end)

test("a take that goes past the end of the subproject says how much of it makes no sound", function()
  studio(slow({ 16, 0 }))
  onward()
  paw.transport.seek(76)
  paw.transport.record()
  press(77, 1)
  T.until_beat(84)
  stop()
  T.ok(T.said("s were played after Sub 1 ends, and do not sound there"), "the message")
end)

test("a take that ended before the subproject joins no clip at its start", function()
  T.after(function() paw.opt.midi_record = "new" end)
  local _, part = studio(slow({ 16, 0 }))
  paw.opt.midi_record = "merge"
  part:add_clip({ start = 0, length = 4, notes = { { pitch = 48, start = 0, length = 1 } } })
  paw.transport.seek(8)
  paw.transport.record()
  press(9, 1)
  stop()
  eq({ #part:clips(), #part:clips()[1]:notes(), #part:clips()[2]:notes() }, { 2, 1, 1 }, "a clip of its own")
end)

--- A pass on the volume of `part` in `mode`: the song plays from `from` to
--- `to`, after `rounds` times round the loop, and each of `moves` is a beat of the song and
--- the value of the volume there. The lane holds -20 dB up to beat 32.
--- Gives its value at each beat of `at`.
local function pass(part, mode, from, to, moves, at, rounds)
  part.automation = mode
  local lane = part:automate("volume")
  lane:set_points({ { 0, -20 }, { 32, -20 } })
  paw.transport.seek(from)
  paw.transport.play()
  for _, move in ipairs(moves) do
    T.until_beat(move[1])
    part.volume = move[2]
  end
  T.until_beat(to, rounds)
  T.stop()
  paw.flush()
  local out = {}
  for i, beat in ipairs(at) do
    out[i] = math.floor(api.lane_value_at(lane.id, beat) + 0.5)
  end
  return out
end

--- The song of `slow` with its block 16 beats long, and with `again` a
--- second block of the same subproject there. Gives the part inside.
local function verses(again)
  local blocks, part = studio(slow({ 16, 0 }))
  api.clip_set(blocks[1], "length", 16)
  if again then
    api.clip_add(api.part_add({ name = "Again" }), { nest = api.clip_get(blocks[1]).nest, start = again })
  end
  onward()
  return part
end

test("a pass that starts where no block plays writes in the next block, or says that it wrote nothing", function()
  eq(pass(verses(60), "latch", 50, 64, { { 51, -3 } }, { 1, 32 }), { -3, -20 }, "a latch pass before the second block")
  eq(pass(verses(60), "write", 40, 64, {}, { 1, 32 }), { 0, -20 }, "a write pass before the second block")
  local round = verses()
  api.transport_set({ loop_enabled = true, loop_start = 8, loop_end = 40 })
  eq(
    pass(round, "latch", 33, 20, { { 34, -3 } }, { 1, 32 }, 1),
    { -3, -20 },
    "a latch pass before the loop comes round"
  )
  for _, mode in ipairs({ "touch", "latch", "write" }) do
    local part = verses()
    local mark = T.message_mark()
    eq(pass(part, mode, 50, 54, { { 51, -3 } }, { 1, 32 }), { -20, -20 }, mode .. ": no block comes")
    local said = 0
    for _, m in ipairs(T.messages_since(mark)) do
      if m.text:find("the " .. mode .. " pass on Inner 1 wrote nothing", 1, true) then said = said + 1 end
    end
    eq(said, 1, mode .. ": one message")
  end
end)

test(
  "a pass that goes past the end of its block keeps the last value inside",
  function()
    eq(pass(verses(), "latch", 24, 38, { { 26, -3 }, { 34, -10 } }, { 4, 6, 7.9, 8 }), { -20, -3, -3, -3 }, "the lane")
  end
)

test("a touch after the end of the block says that the block has ended", function()
  local part = verses()
  local mark = T.message_mark()
  pass(part, "touch", 24, 42, { { 26, -3 }, { 38, -10 } }, { 8 })
  local said = {}
  for i, m in ipairs(T.messages_since(mark)) do
    said[i] = m.text
  end
  T.contains(table.concat(said, "\n"), "wrote nothing: the block of Sub 1 has ended", "the message")
end)
