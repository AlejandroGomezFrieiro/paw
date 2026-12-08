--- Takes and comps in the piano roll, by real keys: `)t` `(t` change the
--- take, `\t` shows a take as ghosts, `\c` comps it into a selection or a
--- bar as one undo step, a note across an edge of the comp plays whole with
--- its own bend, the edges are objects of `w` `b` `e`, and a derived take is
--- read-only, with `\s` and `:lane.render`. The golden screens of the design
--- of the roll: `takes-80`, `takes-120` and `derived-80`. Loaded by
--- tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local TPQ = paw.timegrid.TPQ
local roll = paw.ui.views:get("pianoroll")

--- Notes as `{ pitch, start, length, velocity }`.
local function notes(list)
  local out = {}
  for i, n in ipairs(list) do
    out[i] = { pitch = n[1], start = n[2], length = n[3], velocity = n[4] or 90 }
  end
  return out
end

--- The chords of the verse, the same in both takes: C at bar 1, Am at
--- bar 3.
local CHORDS = {
  { 48, 0, 8, 80 },
  { 52, 0, 8, 78 },
  { 55, 0, 8, 76 },
  { 45, 8, 8, 80 },
  { 48, 8, 8, 78 },
  { 52, 8, 8, 76 },
}

--- Take 1 and take 2 of the melody. In take 1, D5 at 6.5 is two beats long
--- and goes across the end of bar 2.
local MELODY = {
  { { 72, 0.5, 0.5, 100 }, { 76, 1.5, 0.5 }, { 79, 2.5, 1 }, { 74, 6.5, 2 }, { 72, 12.5, 1 } },
  { { 74, 0.25, 0.5, 96 }, { 77, 2, 0.5 }, { 79, 5, 0.5 }, { 76, 7, 2 }, { 71, 13, 1 } },
}

local function take(k)
  local all = {}
  for _, n in ipairs(CHORDS) do
    all[#all + 1] = n
  end
  for _, n in ipairs(MELODY[k]) do
    all[#all + 1] = n
  end
  return notes(all)
end

--- A part Keys with the clip "verse" of four bars and two takes; take 2
--- plays. D5 of take 1 has its own bend in bar 3. A part Bass under it.
--- The roll is open on the verse, with the cursor at its start.
local function verse()
  T.start()
  paw.opt.note_grid, paw.opt.note_zoom = "1/16", 4
  local keys = paw.add_part({ name = "Keys" })
  local clip = keys:add_clip({ name = "verse", start = 0, length = 16, notes = take(1) })
  clip:set_controls({ { start = 8.25, type = "bend", key = 74, value = 0.25 } })
  paw.takes.new(clip.id)
  clip:set_notes(take(2))
  clip:set_controls({})
  local bass = paw.add_part({ name = "Bass" })
  bass:add_clip({ name = "low", start = 0, length = 16, notes = notes({ { 36, 0, 8 } }) })
  paw.ui.focus("arrange")
  paw.cursor.set_part(keys)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  T.keys("<CR>")
  T.settle()
  return clip
end

--- The melody that a clip plays: each note above B3 as pitch@start+length.
local function melody(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    if n.pitch >= 60 then out[#out + 1] = string.format("%d@%g+%g", n.pitch, n.start, n.length) end
  end
  return table.concat(out, " ")
end

--- The pieces of the Keys part as start+length:take, in time order.
local function pieces()
  local list = api.clip_list(paw.part("Keys").id)
  table.sort(list, function(a, b) return a.start < b.start end)
  local out = {}
  for _, c in ipairs(list) do
    local _, active = paw.takes.count(c)
    out[#out + 1] = string.format("%g+%g:%d", c.start, c.length, active)
  end
  return table.concat(out, " ")
end

local function message() return paw.ui.message.text end

--- The text of the header row of a screen of 80 by 24.
local function header() return (T.screen(80, 24):match("^[^\n]*")) end

--- Put the cursor on `pitch` at `beat` of the song.
local function at(pitch, beat)
  roll.pitch = pitch
  roll:set_tick(math.floor(beat * TPQ + 0.5))
end

test("roll takes: )t and (t change the take of the clip, each as one undo step, with a message", function()
  local clip = verse()
  local two = melody(clip)
  T.keys(")t")
  eq(melody(clip), "72@0.5+0.5 76@1.5+0.5 79@2.5+1 74@6.5+2 72@12.5+1", ")t plays take 1")
  eq(message(), "take 1 of 2 plays: verse 1", "and says which take plays")
  eq(header():find("take 1 of 2", 1, true) ~= nil, true, "the header names the take")
  T.keys("(t")
  eq(melody(clip), two, "(t gives the take before, round")
  T.keys("u")
  eq(melody(clip), "72@0.5+0.5 76@1.5+0.5 79@2.5+1 74@6.5+2 72@12.5+1", "one u undoes one step")
end)

test("roll takes: Tab steps the parts, and the classic keys keep )t on the parts", function()
  local clip = verse()
  T.keys("<Tab>")
  eq(api.part_get(roll:clip():get().part).name, "Bass", "Tab makes the next part shown the one edited")
  T.keys("<S-Tab>")
  eq(roll:clip().id, clip.id, "Shift-Tab the part before")
  local keys_option = paw.opt.keys
  T.after(function() paw.opt.keys = keys_option end)
  paw.opt.keys = "classic"
  local two = melody(clip)
  T.keys(")t")
  eq(api.part_get(roll:clip():get().part).name, "Bass", "classic )t: the next part")
  eq(melody(clip), two, "and the take stays")
end)

test("roll takes: \\t shows a take as ghosts behind the notes, and again hides them", function()
  local clip = verse()
  T.keys("1\\t")
  eq(roll.ghost_take, 1, "a count chooses the take")
  eq(message(), "take 1 shows as ghosts: verse 1", "and says so")
  eq(header():find("┄ take 1", 1, true) ~= nil, true, "the header names the take of the ghosts")
  roll:set(74, 6.5)
  local screen = T.screen(80, 24)
  eq(screen:find("┄┄", 1, true) ~= nil, true, "D5 of take 1 shows as ghosts")
  T.keys("1\\t")
  eq(roll.ghost_take, nil, "the same take again hides them")
  T.keys("\\t")
  eq(
    tostring(paw.pick.state().matches[1]):find("verse 1", 1, true) ~= nil,
    true,
    "without a count, a list of the takes"
  )
  T.keys("<CR>")
  eq(roll.ghost_take, 1, "Enter chooses the first")
  eq(#clip:notes(), 11, "ghosts are no notes of the clip")
end)

test("roll takes: \\c in visual mode comps the take of the ghosts into the selection, as one undo step", function()
  local clip = verse()
  T.keys("1\\t")
  roll:set(72, 4)
  T.keys("v4l")
  local sel = paw.selection.extent()
  eq(sel.c0 .. " " .. sel.c1, "4 5.25", "the selection from 2.1 into the second beat")
  T.keys("\\c")
  eq(pieces(), "0+4:2 4+1.25:1 5.25+10.75:2", "take 1 plays over the selection, take 2 around it")
  eq(paw.keymap.mode, "n", "back in normal mode")
  eq(message(), "comp: 2.1.00 to 2.2.25 from take 1", "it says what it did")
  eq(header():find("comp 2│1│2", 1, true) ~= nil, true, "the header names the comp")
  eq(#paw.roll_clips.ids(), 3, "the roll edits every piece of the comp")
  T.keys("u")
  eq(pieces(), "0+16:2", "one u undoes the comp")
  eq(clip:exists(), true, "and the verse is whole again")
end)

test(
  "roll takes: \\c in normal mode comps the bar at the cursor, and )t then changes the take of that piece",
  function()
    verse()
    T.keys("1\\t")
    roll:set(72, 5)
    T.keys("\\c")
    eq(pieces(), "0+4:2 4+4:1 8+8:2", "the bar at the cursor plays take 1")
    eq(message(), "comp: 2.1.00 to 3.1.00 from take 1", "and says so")
    T.keys(")t")
    eq(pieces(), "0+16:2", ")t in the piece: take 2 again, and the pieces that play it join")
    eq(message(), "take 2 of 2 plays: verse 2", "and says so")
    eq(#paw.roll_clips.ids(), 1, "the roll edits the piece that is left")
  end
)

test(
  "roll takes: a note of the comp that crosses an edge plays whole from the take where it starts, with its own bend",
  function()
    verse()
    T.keys("1\\t")
    roll:set(72, 5)
    T.keys("\\c")
    local list = api.clip_list(paw.part("Keys").id)
    table.sort(list, function(a, b) return a.start < b.start end)
    local second, third = list[2], list[3]
    local d5
    for _, n in ipairs(api.clip_notes(second.id)) do
      if n.pitch == 74 then d5 = n end
    end
    eq(string.format("%g+%g", d5.start, d5.length), "2.5+2", "D5 of take 1 starts in its piece and keeps its length")
    local played = paw.notes.as_played(api.clip_notes(second.id), second)
    local plays
    for _, n in ipairs(played) do
      if n.pitch == 74 then plays = n.length end
    end
    eq(plays, 2, "it plays to its end, across the edge into the next piece of the comp")
    local moves = {}
    for _, c in ipairs(api.clip_controls(second.id)) do
      moves[#moves + 1] = string.format("%s %d@%g", c.type, c.key, c.start)
    end
    eq(table.concat(moves, ", "), "bend 74@4.25", "its own bend after the edge stays with it, in its piece")
    eq(#api.clip_controls(third.id), 0, "the next piece gets no move of it")
    local e5
    for _, n in ipairs(api.clip_notes(list[1].id)) do
      if n.pitch == 77 then e5 = n end
    end
    eq(e5 and e5.length, 0.5, "a note of take 2 before the edge stays in its piece")
    local c5 = 0
    for _, n in ipairs(api.clip_notes(third.id)) do
      if n.pitch == 76 then c5 = c5 + 1 end
    end
    eq(c5, 0, "E5 of take 2, which starts in the comped bar, does not play")
  end
)

test("roll takes: the edges of the pieces of a comp are objects of w, b and e", function()
  verse()
  T.keys("1\\t")
  roll:set(72, 5)
  T.keys("\\c")
  at(72, 3.5)
  T.keys("w")
  eq(roll.tick, 4 * TPQ, "w stops at the edge at 2.1, where no note starts")
  T.keys("w")
  eq(roll.tick, 6.5 * TPQ, "then the next note, D5 of take 1")
  T.keys("b")
  eq(roll.tick, 4 * TPQ, "b back to the edge")
  at(72, 7)
  T.keys("e")
  eq(roll.tick, 31 * TPQ / 4, "e goes to the last cell before the edge at 3.1")
end)

--- A part Words with a clip "Lyrics", and a part Pitch with a clip
--- "melody" whose second take, s1, diffsinger made from Lyrics with the
--- seed 7, and plays. The roll is open on the melody.
local function derived()
  T.start()
  paw.opt.note_grid, paw.opt.note_zoom = "1/16", 4
  local words = paw.add_part({ name = "Words" })
  local lyrics = words:add_clip({ name = "Lyrics", start = 0, length = 16, notes = take(2) })
  local pitch = paw.add_part({ name = "Pitch" })
  local clip = pitch:add_clip({ name = "melody", start = 0, length = 16, notes = notes(MELODY[1]) })
  paw.producers.define("diffsinger", {
    tier = "kernel",
    run = function() return { notes = notes(MELODY[2]) } end,
  })
  T.after(function() paw.producers.remove("diffsinger") end)
  paw.takes.derive(clip, "diffsinger", nil, { from = lyrics.id, seed = 7, name = "s1" })
  T.settle()
  local s1 = api.clip_get(clip.id).takes.list[2]
  api.clip_takes_set(
    clip.id,
    { active = 2, list = { { name = "sung", from = 1 }, { name = "s1", provenance = s1.provenance, from = 2 } } }
  )
  paw.ui.focus("arrange")
  paw.cursor.set_part(pitch)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  T.keys("<CR>")
  T.settle()
  return clip, lyrics
end

test("roll takes: a derived take is read-only, \\s goes to its source and :lane.render makes a source take", function()
  local clip, lyrics = derived()
  eq(header():find("take s1 (derived) · read-only", 1, true) ~= nil, true, "the header says it is read-only")
  roll:set(79, 5)
  T.expect_error("s1 is a derived take: it is kept, not edited")
  T.keys("+")
  eq(melody(clip), "74@0.25+0.5 77@2+0.5 79@5+0.5 76@7+2 71@13+1", "+ changes no note")
  T.keys("K")
  eq(T.hover_text():find("made from Lyrics by diffsinger, seed 7", 1, true) ~= nil, true, "K tells what made the take")
  T.keys("<Esc>\\s")
  eq(roll:clip().id, lyrics.id, "\\s opens the source")
  paw.roll_clips.open({ clip.id })
  T.keys(":lane.render<CR>")
  eq(paw.takes.count(clip), 3, "a third take")
  eq(paw.takes.provenance(clip), nil, "which is a source take")
  eq(paw.takes.provenance(clip, 2).producer, "diffsinger", "the derived take stays")
  roll:set(79, 5)
  T.keys("+")
  eq(melody(clip), "74@0.25+0.5 77@2+0.5 80@5+0.5 76@7+2 71@13+1", "the source take is edited")
  T.keys("uu")
  eq(paw.takes.provenance(clip).producer, "diffsinger", "two u undo the edit and the render")
end)

test("roll takes: the operators and the lanes refuse an edit of a derived take with the message", function()
  local clip = derived()
  local before = melody(clip)
  local refusal = "s1 is a derived take: it is kept, not edited"
  T.expect_error(refusal)
  at(79, 5)
  T.keys("dd")
  eq(melody(clip), before, "dd changes no note")
  eq(message():find(refusal, 1, true) ~= nil, true, "dd says why")
  T.keys("v4l>")
  eq(melody(clip), before, "> over a selection changes no note")
  T.keys("<Esc>")
  paw.ui.message.text = ""
  T.keys("<C-w>j")
  T.keys("+")
  local velocities = {}
  for _, n in ipairs(clip:notes()) do
    velocities[#velocities + 1] = n.velocity
  end
  eq(table.concat(velocities, " "), "96 90 90 90 90", "+ in the velocity lane changes no velocity")
  eq(message():find(refusal, 1, true) ~= nil, true, "and says why")
end)

test("roll takes: dd through the kernel on a derived take goes to Lua, which says why", function()
  local clip = derived()
  local before = melody(clip)
  local refusal = "s1 is a derived take: it is kept, not edited"
  T.expect_error(refusal)
  at(79, 5)
  eq(T.input("dd").key, 1, "the one key that Lua takes")
  eq(melody(clip), before, "dd changes no note")
  eq(message():find(refusal, 1, true) ~= nil, true, "dd says why")
end)

test("roll takes: K on a derived take says when its source changed since", function()
  local clip, lyrics = derived()
  lyrics:set_notes(notes({ { 60, 0, 1 } }))
  roll:set(79, 5)
  T.keys("K")
  eq(T.hover_text():find("stale: its source changed since it was made", 1, true) ~= nil, true, "the take is stale")
  eq(#clip:notes(), 5, "and it plays what it kept")
end)

test("roll takes: the screens of a comp at 80 by 24 and 120 by 40, and of a derived take", function()
  verse()
  T.keys("1\\t")
  roll:set(72, 5)
  T.keys("\\c")
  at(74, 6.5)
  T.expect_screen("takes-80", 80, 24)
  T.keys("\\ltakes<CR>")
  T.expect_screen("takes-120", 120, 40)
  derived()
  roll:set(79, 5)
  T.expect_screen("derived-80", 80, 24)
end)

test(
  "roll takes: a read of a clip gives its new value after a rename, an undo, a redo and the load of a project",
  function()
    T.start()
    local part = paw.add_part({ name = "Keys" })
    local first = part:add_clip({ name = "first", start = 0, length = 4, notes = notes({ { 60, 0, 1 } }) })
    paw.flush()
    api.undo_checkpoint()
    local dir = T.scratch .. "/clip-reads"
    T.keys(":w " .. dir .. "<CR>")
    eq(first:get().name, "first", "the first read")
    first.name = "renamed"
    paw.flush()
    api.undo_checkpoint()
    eq(first:get().name, "renamed", "a read after a rename")
    paw.ui.focus("arrange")
    T.keys("u")
    eq(first:get().name, "first", "a read after u")
    T.keys("<C-r>")
    eq(first:get().name, "renamed", "a read after Ctrl-r")
    api.project_load(dir)
    paw.flush()
    eq(paw.clip(first.id):get().name, "first", "a read of the same id in the project loaded")
  end
)
