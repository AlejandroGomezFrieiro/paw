local T = ...
local api = paw.api
local test, eq, keys = T.test, T.eq, T.keys
local TPQ = paw.timegrid.TPQ

local nests = dofile("tests/tools/nest_song.lua")(T)
local song, cases = nests.song, nests.cases

for _, case in ipairs(cases) do
  test("znn and zw keep the cursor at its moment of the song: " .. case.name, function()
    song(case)
    paw.cursor.set_beat(case.at[1])
    local seconds = paw.time.to_seconds(case.at[1])
    for depth = 2, #case.at do
      keys("znn")
      eq(paw.cursor.tick, case.at[depth] * TPQ, "the way in, level " .. depth - 1)
      T.near(paw.time.to_seconds(paw.cursor.beat), seconds, 1e-6, "the window's time there")
    end
    for depth = #case.at - 1, 1, -1 do
      keys("zw")
      eq(paw.cursor.tick, case.at[depth] * TPQ, "the way out, level " .. depth - 1)
    end
  end)
end

test("a cursor on any tick goes in and out of a slower subproject by a tick at most, and then stays", function()
  local blocks = song({
    song = { { 40, 97, ramp = true }, { 72, 151 } },
    nests = { { start = 16, tempo = { { 0, 73 }, { 9, 61 } } } },
  })
  local row, seed = api.clip_get(blocks[1]).part, 20
  for n = 1, 60 do
    seed = (seed * 1103515245 + 12345) % 2147483648
    local tick = 16 * TPQ + seed % (40 * TPQ)
    paw.cursor.set_part(row)
    paw.cursor.set_tick(tick)
    keys("znn")
    keys("zw")
    local back = paw.cursor.tick
    T.near(back, tick, 1.5, "position " .. n .. ", tick " .. tick)
    paw.cursor.set_part(row)
    keys("znn")
    keys("zw")
    eq(paw.cursor.tick, back, "position " .. n .. ", a second time")
  end
end)

test("a cursor outside the time of a subproject goes to its nearest edge on the way in", function()
  local blocks = song({ nests = { { start = 16, offset = 4, tempo = { { 0, 60 } } } } })
  for _, case in ipairs({ { at = 4, inside = 0, back = 8 }, { at = 100, inside = 32, back = 72 } }) do
    paw.cursor.set_beat(case.at)
    paw.scope.enter(paw.scope.of_clip(blocks[1]))
    eq(paw.cursor.tick, case.inside * TPQ, "from beat " .. case.at .. " of the song")
    keys("zw")
    eq(paw.cursor.tick, case.back * TPQ, "the beat of the song at that edge")
  end
end)

test("the mouse on the ruler of a subproject with its own tempo gives the transport moments of the song", function()
  song({ nests = { { start = 16, tempo = { { 0, 60 } } } } })
  paw.cursor.set_beat(32)
  keys("znn")
  T.screen()
  local arrange = require("paw.views.arrange")
  T.after(function() paw.transport.seek(0) end)
  --- The column of the screen of a beat of the window.
  local function x_of(beat) return arrange.geometry.hw + arrange.geometry.axis:x_of(beat) end
  local function loop()
    local t = api.transport_get()
    return { t.loop_start, t.loop_end }
  end
  T.click(x_of(4), 0)
  eq({ paw.cursor.beat, api.transport_get().position }, { 4, 24 }, "a click")
  T.screen()
  T.drag(x_of(4), 0, x_of(8), 0)
  eq(loop(), { 24, 34 }, "a drag loops the stretch, to the end of its last step")
  T.screen()
  T.drag(x_of(9) - 1, 0, x_of(12) - 1, 0)
  eq(loop(), { 24, 40 }, "a drag of the end of the loop")
end)

--- Rows: a subproject at 60 bpm in a song at 120, its block at beat 16, and
--- one inside it. Beat 8 of the first is beat 32 of the song.
local transport = {
  { what = "play starts at the cursor", type = "<Space><Space><Space><Space>", at = 32 },
  { what = "the playhead goes to the cursor", type = "gp", at = 32 },
  { what = "the playhead goes to a bar", type = ":transport.seek 2<CR>", at = 24 },
  { what = "the cursor goes to the playhead", type = ":transport.seek 2<CR>gP", at = 24, cursor = 4 },
  { what = "the loop of bars", type = ":transport.loop 2 3<CR>", loop = { 24, 40 } },
  { what = "the punch of bars", type = ":punch 2 3<CR>", punch = { 24, 40 } },
  { what = "the punch of the loop", type = ":transport.loop 2 3<CR>:punch selection<CR>", punch = { 24, 40 } },
}

test("the transport takes the times of a subproject with its own tempo as moments of the song", function()
  for _, case in ipairs(transport) do
    song({ engine = true, nests = { { start = 16, tempo = { { 0, 60 } } } } })
    paw.cursor.set_beat(32)
    keys("znn")
    eq(paw.cursor.beat, 8, "the cursor inside")
    keys(case.type)
    local t = api.transport_get()
    if case.at then T.near(t.position, case.at, 0.1, case.what) end
    if case.loop then eq({ t.loop_start, t.loop_end }, case.loop, case.what) end
    if case.punch then eq({ t.punch_start, t.punch_end }, case.punch, case.what) end
    eq(paw.cursor.beat, case.cursor or 8, case.what .. ": the cursor")
  end
end)

test("the loop of a subproject in front is its time in the song", function()
  song({ nests = { { start = 16, tempo = { { 0, 60 } } }, { start = 4, offset = 2, tempo = { { 0, 30 } } } } })
  paw.cursor.set_beat(32)
  keys("znn")
  local t = api.transport_get()
  eq({ t.loop_start, t.loop_end, t.loop_enabled }, { 16, 80, true }, "32 beats at 60 bpm")
  keys("znn")
  t = api.transport_get()
  eq({ t.loop_start, t.loop_end }, { 16, 144 }, "32 beats at 30 bpm, from beat 0 inside")
end)

test("a cut in a block keeps the moment of the subproject that each piece plays", function()
  for _, case in ipairs({
    {
      what = "in the song",
      nests = { { start = 16, offset = 4, tempo = { { 0, 60 } } } },
      at = 24,
      second = { 25, 8.5 },
    },
    {
      what = "in a subproject with its own tempo",
      nests = { { start = 16, tempo = { { 0, 60 } } }, { start = 4, offset = 1, tempo = { { 0, 30 } } } },
      inside = 32,
      at = 10,
      second = { 11, 4.5 },
    },
  }) do
    song(case)
    if case.inside then
      paw.cursor.set_beat(case.inside)
      keys("znn")
    end
    paw.cursor.set_beat(case.at)
    keys("vd")
    local pieces = paw.cursor.part():clips()
    eq(#pieces, 2, case.what .. ": two pieces")
    local second = api.clip_get(pieces[2].id)
    eq({ second.start, second.offset }, case.second, case.what .. ": the second piece")
  end
end)

test("the piano roll of a clip in a subproject draws the playhead where the song plays the clip", function()
  song({ nests = { { start = 16, tempo = { { 0, 60 }, { 8, 240 } } } } })
  local part = api.part_list({ nest = api.nest_list()[1] })[1]
  api.clip_add(part, { start = 4, length = 8, notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.flush()
  T.after(function() paw.transport.seek(0) end)
  paw.cursor.set_beat(24)
  keys("znn")
  keys("<CR>")
  local roll = require("paw.views.pianoroll").view
  for _, kernel in ipairs({ true, false }) do
    roll.kernel_paints = kernel
    T.after(function() roll.kernel_paints = true end)
    for beat, column in pairs({ [28] = 24, [33] = 56 }) do
      paw.transport.seek(beat)
      local ruler = api.ui_frame_snapshot(100, 30).text[2]
      eq({ ruler:sub(9, 10), api.str_width(ruler:match("^(.-)▼") or "") }, { "[2", column }, beat)
      eq(roll.kernel_declined, nil, "the kernel draws it")
    end
  end
end)

test("a subproject entered directly inside another one has its time in the song", function()
  local blocks = song({ nests = { { start = 16, tempo = { { 0, 60 } } }, { start = 4 } } })
  paw.scope.enter(paw.scope.of_clip(blocks[2]))
  paw.cursor.set_beat(2)
  eq(paw.time.song_beat(2), 28, "beat 6 of the outer one")
  keys("zw")
  eq(paw.cursor.tick, 28 * TPQ, "and zw goes there")
end)

test("the picture of a block has the notes where the block plays them", function()
  local blocks = song({ nests = { { start = 16, offset = 4, tempo = { { 0, 60 }, { 8, 120 } } } } })
  local part = api.part_list({ nest = api.nest_list()[1] })[1]
  api.clip_add(part, {
    start = 4,
    length = 28,
    notes = {
      { pitch = 60, start = 1, length = 1 },
      { pitch = 64, start = 5, length = 1 },
      { pitch = 67, start = 27, length = 1 },
    },
  })
  paw.flush()
  local got = {}
  for i, n in ipairs(paw.nest.notes(api.clip_get(blocks[1]))) do
    got[i] = { n.start, n.length }
  end
  eq(got, { { 2, 2 }, { 9, 1 }, { 31, 1 } }, "2 beats of the song for each beat at 60, then 1")
  local rows = {}
  for i, kernel in ipairs({ true, false }) do
    paw.ui.views:get("arrange").kernel_paints = kernel
    T.after(function() paw.ui.views:get("arrange").kernel_paints = true end)
    rows[i] = api.ui_frame_snapshot(140, 30).text
  end
  eq(rows[1], rows[2], "the kernel and Lua draw one picture")
end)

test("a tempo of its own that a subproject starts to keep is the tempo that it plays at", function()
  local blocks =
    song({ song = { { 24, 90 } }, nests = { { start = 16, tempo = { { 0, 60 }, { 6, 80 } } }, { start = 4 } } })
  local inner = api.clip_get(blocks[2]).nest
  paw.scope.enter(paw.scope.of_clip(blocks[1]))
  paw.scope.enter(paw.scope.of_clip(blocks[2]))
  keys(":nest.time own<CR>")
  local points = {}
  for i, p in ipairs(api.nest_get(inner).tempo.points) do
    points[i] = { p.beat, p.bpm }
  end
  eq(points, { { 0, 60 }, { 2, 80 } }, "the points of the subproject around it")
end)

test("a redraw reads the time of a subproject once for the views and once for the status line", function()
  song({ nests = { { start = 16, tempo = { { 0, 60 } } } } })
  paw.cursor.set_beat(32)
  keys("znn")
  T.screen()
  local read, calls = api.scope_path, 0
  api.scope_path = function(levels)
    calls = calls + 1
    return read(levels)
  end
  T.after(function() api.scope_path = read end)
  paw.ui.redraw()
  T.screen()
  eq(calls, 2, "the path of blocks")
end)
