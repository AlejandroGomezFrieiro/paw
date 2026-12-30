local T = ...
local test, eq, keys, layout = T.test, T.eq, T.keys, T.layout
local paw = require("paw")
local api = paw.api

--- Two parts in 4/4: A holds a clip at bar 1 and one at bar 4 and a volume
--- lane, B a clip at bar 4. The cursor is on A at bar 2.
local function song(mode)
  local parts = T.start({
    opts = { ripple = mode, grid = 1 },
    parts = {
      { name = "A", clips = { { name = "a", start = 0, length = 4 }, { name = "b", start = 12, length = 4 } } },
      { name = "B", clips = { { name = "c", start = 12, length = 4 } } },
    },
    cursor = { part = 1, beat = 4 },
  })
  local lane =
    api.lane_add(parts[1].id, { target = "volume", points = { { 2, -3 }, { 6, -9 }, { 14, 0 }, { 20, -12 } } })
  paw.flush()
  api.undo_checkpoint()
  return parts[1], parts[2], lane
end

local function points(lane)
  local out = {}
  for _, p in ipairs(api.lane_points(lane)) do
    out[#out + 1] = string.format("%g:%g", p[1], p[2])
  end
  return table.concat(out, " ")
end

--- The marks, the regions and the tempo and signature changes after beat 0.
local function timeline()
  local out = {}
  for _, m in ipairs(paw.marks.list()) do
    out[#out + 1] = string.format("mark %s@%g", m.name, m.beat)
  end
  for _, r in ipairs(paw.regions.list()) do
    out[#out + 1] = string.format("region %s@%g+%g", r.name, r.beat, r.length)
  end
  for _, p in ipairs(api.tempo_points().tempos) do
    if p.beat > 0 then out[#out + 1] = string.format("tempo %g@%g", p.bpm, p.beat) end
  end
  for _, p in ipairs(api.tempo_points().signatures) do
    if p.beat > 0 then out[#out + 1] = string.format("sig %d/%d@%g", p.num, p.den, p.beat) end
  end
  return table.concat(out, " ")
end

test("with ripple on the parts, d2ib moves the automation after it, and u puts all back", function()
  local a, b, lane = song("parts")
  keys("d2ib")
  eq(layout(a) .. " | " .. layout(b), "a@0+4 b@4+4 | c@12+4", "the clips of the part move, and the other part stays")
  eq(
    points(lane),
    "2:-3 4:-9 6:0 12:-12",
    "the points after the cut move back two bars, and the last in it goes to its start"
  )
  keys("u")
  eq(layout(a) .. " | " .. points(lane), "a@0+4 b@12+4 | 2:-3 6:-9 14:0 20:-12", "one undo step")
end)

test("with ripple on the parts, d2ib moves the points of a send level lane and of a mute lane", function()
  local a, b = song("parts")
  api.part_set(a.id, "sends", { { target = b.id, level = -6 } })
  local node
  for _, n in ipairs(api.part_get(a.id).graph.nodes) do
    if n.level then node = n.id end
  end
  local send = api.lane_add(a.id, { target = "send", node = node, points = { { 14, -20 } } })
  local mute = api.lane_add(a.id, { target = "mute", points = { { 2, 1 }, { 14, 0 } } })
  api.undo_checkpoint()
  keys("d2ib")
  eq(points(send) .. " | " .. points(mute), "6:-20 | 2:1 6:0", "the points after the cut move back two bars")
  keys("u")
  eq(points(send) .. " | " .. points(mute), "14:-20 | 2:1 14:0", "one undo step")
end)

test(
  "with ripple on all, a delete of time on one part moves every part, the marks, the regions and the tempo",
  function()
    local a, b = song("all")
    paw.marks.add(14, { name = "drop" })
    paw.regions.add(12, 4, "Chorus")
    api.tempo_set(16, 90)
    api.signature_set(12, 3, 4)
    paw.flush()
    api.undo_checkpoint()
    local before = timeline()
    keys("d2ib")
    eq(layout(a) .. " | " .. layout(b), "a@0+4 b@4+4 | c@4+4", "every part closes the gap")
    eq(timeline(), "mark drop@6 region Chorus@4+4 tempo 90@8 sig 3/4@4", "the timeline moves with them")
    keys("u")
    eq(layout(b) .. " " .. timeline(), "c@12+4 " .. before, "one undo step")
  end
)

--- A song of A, B and C with a different value in bars 3 and 4 (beats 8 to
--- 12) of each kind of thing in time: the volume of A, the tempo, the
--- meter, the key, a mark and a region. The clip of A
--- in these bars and the clip of B, which is as long as the song, have
--- data of an extension.
local function song_in_time()
  local parts = T.start({
    opts = { ripple = "off", grid = 1 },
    parts = {
      { name = "A", clips = { { name = "a", start = 0, length = 8 }, { name = "b", start = 8, length = 4 } } },
      { name = "B", clips = { { name = "long", start = 0, length = 16 } } },
      { name = "C" },
    },
    cursor = { part = 1, beat = 0 },
  })
  api.lane_add(parts[1].id, { target = "volume", points = { { 0, 0 }, { 8, 0 }, { 8, -9 }, { 12, -9 }, { 12, 0 } } })
  paw.tempo.set(8, 60)
  paw.tempo.set(12, 120)
  api.signature_set(8, 2, 4)
  api.signature_set(12, 4, 4)
  paw.harmony.set_key("C major", 0)
  paw.harmony.set_key("A minor", 8)
  paw.harmony.set_key("C major", 12)
  paw.marks.add(9, { name = "riff" })
  paw.regions.add(8, 4, "Bridge")
  for _, clip in ipairs({ parts[1]:clips()[2], parts[2]:clips()[1] }) do
    api.clip_set(clip.id, "meta", { score = { marks = 1 } })
  end
  paw.flush()
  api.undo_checkpoint()
  return parts
end

--- The clips of A and of B, the volume of A, and the time of the song.
local function in_time(parts)
  local out = { layout(parts[1]), layout(parts[2]), points(api.lane_list(parts[1].id)[1].id), timeline() }
  local changes = {}
  for _, k in ipairs(paw.harmony.key_changes()) do
    changes[#changes + 1] = string.format("%s@%g", k.key, k.beat)
  end
  out[#out + 1] = table.concat(changes, " ")
  return table.concat(out, " | ")
end

--- Each row: the keys, the song after them and the message. `left` is true
--- when the clip of B is cut, which the end of the message says.
local LEFT = ". What extensions store on 1 clip, such as the marks of a score, did not go to the pieces cut from it"
local BANG = {
  {
    ":3,4m! 6<CR>",
    "a@0+8 b@12+4 | long@0+8 long@8+4 long@12+4 | 0:0 12:0 12:-9 16:-9 16:0 | mark riff@13 region Bridge@12+4 tempo 60@12 tempo 120@16 sig 2/4@12 sig 4/4@16 | C major@0 A minor@12 C major@16",
    "moved bars 3–4, now bars 4–5: 2 clips on 2 parts, 1 mark and 1 region, with 60 bpm, 2/4 and A minor",
    left = true,
  },
  {
    "8lv2j3l:m! 6<CR>",
    "a@0+8 b@12+4 | long@0+8 long@8+4 long@12+4 | 0:0 12:0 12:-9 16:-9 16:0 | mark riff@13 region Bridge@12+4 tempo 60@12 tempo 120@16 sig 2/4@12 sig 4/4@16 | C major@0 A minor@12 C major@16",
    "moved bars 3–4 on 3 parts, now bars 4–5: 2 clips on 2 parts, 1 mark and 1 region, with 60 bpm, 2/4 and A minor",
    left = true,
  },
  {
    ":3,4m! 2<CR>",
    "a@0+4 b@4+4 a@8+4 | long@0+4 long@4+4 long@8+4 long@12+4 | 0:0 4:0 4:-9 8:-9 8:0 | mark riff@5 region Bridge@4+4 tempo 60@4 tempo 120@8 sig 2/4@4 sig 4/4@8 | C major@0 A minor@4 C major@8",
    "moved bars 3–4, now bars 2–3: 2 clips on 2 parts, 1 mark and 1 region, with 60 bpm, 2/4 and A minor",
    left = true,
  },
  {
    ":3,4co! 6<CR>",
    "a@0+8 b@8+4 b@16+4 | long@0+16 long@16+4 | 0:0 8:0 8:-9 12:-9 12:0 16:0 16:-9 20:-9 20:0 | mark riff@9 mark riff@17 region Bridge@8+4 region Bridge@16+4 tempo 60@8 tempo 120@12 tempo 60@16 tempo 120@20 sig 2/4@8 sig 4/4@12 sig 2/4@16 sig 4/4@20 | C major@0 A minor@8 C major@12 A minor@16 C major@20",
    "copied bars 3–4, now bars 6–7: 2 clips on 2 parts, 1 mark and 1 region, with 60 bpm, 2/4 and A minor",
    left = true,
  },
  {
    ":3,4d!<CR>",
    "a@0+8 | long@0+8 long@8+4 | 0:0 8:-9 8:0 | tempo 120@8 sig 4/4@8 | C major@0 C major@8",
    "took out bars 3–4",
    left = true,
  },
  {
    ":t1 3,4m! 6<CR>",
    "a@0+8 b@12+4 | long@0+16 | 0:0 12:0 12:-9 16:-9 16:0 | mark riff@9 region Bridge@8+4 tempo 60@8 tempo 120@12 sig 2/4@8 sig 4/4@12 | C major@0 A minor@8 C major@12",
    "moved bars 3–4 on A, now bar 5: 1 clip on 1 part. The tempo, meter, key, marks and regions do not move",
  },
  {
    ":t* 3,4m! 2<CR>",
    "a@0+4 b@4+4 a@8+4 | long@0+4 long@4+4 long@8+4 long@12+4 | 0:0 4:0 4:-9 8:-9 8:0 | mark riff@9 region Bridge@8+4 tempo 60@8 tempo 120@12 sig 2/4@8 sig 4/4@12 | C major@0 A minor@8 C major@12",
    "moved bars 3–4 on 3 parts, now bar 2: 2 clips on 2 parts. The tempo, meter, key, marks and regions do not move",
    left = true,
  },
  {
    ":t1 3,4co! 6<CR>",
    "a@0+8 b@8+4 b@16+4 | long@0+16 | 0:0 8:0 8:-9 12:-9 12:0 16:0 16:-9 20:-9 20:0 | mark riff@9 region Bridge@8+4 tempo 60@8 tempo 120@12 sig 2/4@8 sig 4/4@12 | C major@0 A minor@8 C major@12",
    "copied bars 3–4 on A, now bar 6: 1 clip on 1 part. The tempo, meter, key, marks and regions do not move",
  },
  {
    ":t1 3,4co! 2<CR>",
    "a@0+4 b@4+4 a@8+4 b@12+4 | long@0+4 long@8+12 | 0:0 4:0 4:-9 8:-9 8:0 12:0 12:-9 16:-9 16:0 | mark riff@13 region Bridge@12+4 tempo 60@12 tempo 120@16 sig 2/4@12 sig 4/4@16 | C major@0 A minor@12 C major@16",
    "copied bars 3–4 on A, now bar 2: 1 clip on 1 part. The rest of the song made room",
    left = true,
    ripple = "all",
  },
  {
    ":t1 3,4d!<CR>",
    "a@0+8 | long@0+8 long@8+4 | 0:0 8:-9 8:0 | tempo 120@8 sig 4/4@8 | C major@0 C major@8",
    "took out bars 3–4 on A",
    ripple = "all",
    left = true,
  },
  {
    ":t* 3,4d!<CR>",
    "a@0+8 | long@0+8 long@8+4 | 0:0 8:-9 8:0 | mark riff@9 region Bridge@8+4 tempo 60@8 tempo 120@12 sig 2/4@8 sig 4/4@12 | C major@0 A minor@8 C major@12",
    "took out bars 3–4 on 3 parts. The tempo, meter, key, marks and regions do not move",
    left = true,
  },
}

for _, row in ipairs(BANG) do
  local mode = row.ripple and "with ripple on " .. row.ripple .. ", " or ""
  test(mode .. row[1] .. " takes all of its time with it or says what stays, in one undo step", function()
    local parts = song_in_time()
    paw.opt.ripple = row.ripple or "off"
    local before = in_time(parts)
    keys(row[1])
    eq(in_time(parts), row[2], "the song")
    eq(paw.ui.message.text, row[3] .. (row.left and LEFT or ""), "the message")
    keys("u")
    eq(in_time(parts), before, "one u puts it all back")
  end)
end

test(":m! to the edge of its own bars changes nothing and says why", function()
  local parts = song_in_time()
  local before = in_time(parts)
  keys(":3,4m! 5<CR>")
  eq(paw.ui.message.text, "nothing moved: the place is at the edge of bars 3–4", "the message")
  eq(in_time(parts), before, "the song")
end)

test("! on bars makes a region shorter or longer, takes one that it holds, and the message names the change", function()
  for _, row in ipairs({
    { ":3,4m! 9", "Intro@0+8 Verse@8+16 Hook@16+4", "Intro is 2 bars now" },
    { ":7,8m! 3", "Intro@0+24 Verse@24+8 Hook@8+4", "Intro is 6 bars and Verse is 2 bars now" },
    { ":7m! 6", "Intro@0+16 Verse@16+16 Hook@20+4" },
    { ":7,8co! 2", "Intro@0+24 Verse@24+16 Hook@4+4 Hook@32+4", "Intro is 6 bars now" },
    { ":4,5d!", "Intro@0+12 Verse@12+12 Hook@16+4", "Intro is 3 bars and Verse is 3 bars now" },
    {
      ":t1 7,8co! 2",
      "Intro@0+24 Verse@24+16 Hook@32+4",
      "The rest of the song made room. Intro is 6 bars now",
      ripple = "all",
    },
    { ":t* 3,4m! 9", "Intro@0+16 Verse@16+16 Hook@24+4", "The tempo, meter, key, marks and regions do not move" },
  }) do
    T.start({
      opts = { ripple = row.ripple or "off" },
      parts = { { name = "A", clips = { { start = 0, length = 32 } } } },
    })
    paw.regions.add(0, 16, "Intro")
    paw.regions.add(16, 16, "Verse")
    paw.regions.add(24, 4, "Hook")
    keys(row[1] .. "<CR>")
    local regions = {}
    for _, name in ipairs({ "Intro", "Verse", "Hook" }) do
      for _, r in ipairs(paw.regions.list()) do
        if r.name == name then regions[#regions + 1] = string.format("%s@%g+%g", name, r.beat, r.length) end
      end
    end
    eq(table.concat(regions, " "), row[2], row[1])
    eq(paw.ui.message.text:match("%. (.*)"), row[3], row[1] .. " says")
  end
end)

test(":m! of a bar of a frozen part does not count the clip of the freeze", function()
  local note = { pitch = 60, start = 0, length = 1 }
  local parts = T.start({ parts = { { name = "A", clips = { { start = 0, length = 16, notes = { note } } } } } })
  parts[1]:add_device("synth")
  paw.freeze.freeze(parts[1], { wait = true })
  keys(":2m! 4<CR>")
  local said = {}
  for _, message in ipairs(paw.ui.messages()) do
    if message.text:find("^moved") then said[#said + 1] = message.text end
  end
  eq(said, { "moved bar 2, now bar 3: 1 clip on 1 part" }, "the message")
end)

test("a listener of edit.ripple gets the cut and the shift of each part and of the timeline", function()
  local a, b = song("all")
  local heard = {}
  local handle = paw.on(
    "edit.ripple",
    function(e)
      heard[#heard + 1] = string.format(
        "%s %g %g",
        e.part == a.id and "A" or e.part == b.id and "B" or e.part and "master" or "song",
        e.from,
        e.by
      )
    end
  )
  T.after(function() paw.off(handle) end)
  keys("d2ib")
  paw.flush()
  eq(
    table.concat(heard, ", "),
    "A 12 -8, B 12 -8, master 12 -8, song 12 -8",
    "one event for each part and one for the song"
  )
end)

--- The song of `song`, with 90 bpm from beat 8 and the regions Intro and
--- Verse on the two halves of beats 0 to 16; a plan that swaps them; and
--- the state of the clips, the tempo and the timeline as text.
local function swap_song()
  local a, b = song("off")
  paw.tempo.set(8, 90)
  paw.regions.add(0, 8, "Intro")
  paw.regions.add(8, 8, "Verse")
  api.undo_checkpoint()
  local plan = { from = 0, to = 16, pieces = { { from = 8, to = 16 }, { from = 0, to = 8 } }, label = "swap" }
  return plan, function() return layout(a) .. " | " .. layout(b) .. " | " .. paw.project.tempo .. " " .. timeline() end
end

test("paw.time.rearrange swaps two spans with their clips, regions and tempo, in one undo step", function()
  local plan, state = swap_song()
  local heard = {}
  local handle = paw.on(
    "edit.rearrange",
    function(e) heard[#heard + 1] = string.format("%g %g %d", e.from, e.to, #e.pieces) end
  )
  T.after(function() paw.off(handle) end)
  local before = state()
  local report, why = paw.time.rearrange(plan)
  eq(why, nil, "no refusal")
  eq(
    state(),
    "b@4+4 a@8+4 | c@4+4 | 90 region Verse@0+8 region Intro@8+8 tempo 120@8 tempo 90@16",
    "each span takes its clips, its region and its tempo to its new place"
  )
  eq(
    report.pieces[1].words .. "; " .. report.pieces[2].words,
    "2 clips on 2 parts and 1 region, with 90 bpm; 1 clip on 1 part and 1 region, with 120 bpm",
    "the words of each piece"
  )
  paw.flush()
  eq(table.concat(heard, ", "), "0 16 2", "one edit.rearrange")
  keys("u")
  eq(state(), before, "one u puts it all back")
end)

test("paw.time.rearrange changes nothing when a piece edge cuts a region, and names it", function()
  local plan, state = swap_song()
  paw.regions.add(6, 4, "Cross")
  api.undo_checkpoint()
  local before = state()
  local report, why = paw.time.rearrange(plan)
  eq(why, "the region Cross (bars 2 to 3) crosses the edge at 3.1.00", "the message")
  eq(report.refused.name .. " " .. #report.pieces, "Cross 0", "the report names it")
  eq(state(), before, "nothing changes")
end)

test("paw.time.rearrange of some parts refuses the time of the song, and a part that is not on the timeline", function()
  local plan, state = swap_song()
  local before = state()
  plan.parts = { paw.parts()[1].id }
  T.fails(function() paw.time.rearrange(plan) end, "a rearrange of some parts cannot carry the time", "carry all")
  plan.carry, plan.parts = "parts", { 999 }
  T.fails(function() paw.time.rearrange(plan) end, "no part 999 on this timeline", "a part of another place")
  eq(state(), before, "nothing changes")
end)

test("\\r goes through the ripple modes off, parts and all, and the status line shows the mode", function()
  song("off")
  local function status()
    local lines = {}
    for line in T.screen(120, 40):gmatch("[^\n]+") do
      lines[#lines + 1] = line
    end
    return lines[#lines - 1]:match("ripple all") or lines[#lines - 1]:match("ripple") or "none"
  end
  local seen = {}
  for _ = 1, 3 do
    keys("\\r")
    seen[#seen + 1] = paw.opt.ripple .. " " .. status()
  end
  eq(table.concat(seen, ", "), "parts ripple, all ripple all, off none", "each press goes to the next mode")
  local broken = {}
  for _, line in ipairs(paw.keyrule.broken()) do
    if line:find("ripple", 1, true) then broken[#broken + 1] = line end
  end
  eq(broken, {}, "the key obeys the key rule")
end)
