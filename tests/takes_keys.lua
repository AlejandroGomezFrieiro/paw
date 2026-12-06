local T = ...
local api = paw.api
local eq = T.eq

local TPQ = paw.timegrid.TPQ

--- Notes a beat apart from `pitch`, one beat long, over eight beats.
local function beats(pitch)
  local notes = {}
  for i = 0, 7 do
    notes[i + 1] = { pitch = pitch, start = i, length = 1 }
  end
  return notes
end

--- A part "Lead" with a clip of eight beats with two takes: take 1 an
--- octave under take 2, which plays. A part "Bass" under it.
local function two_takes()
  T.start()
  paw.opt.zoom, paw.opt.grid = 1, 1
  local lead = paw.add_part({ name = "Lead" })
  local clip = lead:add_clip({ name = "Lead", start = 0, length = 8, notes = beats(60) })
  paw.takes.new(clip.id)
  clip:set_notes(beats(72))
  paw.add_part({ name = "Bass" })
  paw.ui.focus("arrange")
  paw.cursor.set_part(lead)
  paw.cursor.set_tick(0)
  api.undo_checkpoint()
  return lead
end

local function pitches(part)
  local out = {}
  for _, c in ipairs(part:clips()) do
    out[#out + 1] = c.start .. ":" .. c:notes()[1].pitch
  end
  return table.concat(out, " ")
end

local function message() return paw.ui.messages[#paw.ui.messages].text end

T.test(
  "] [ and <localleader>c choose the take of a piece or a selection, each one undo step, and :take.comp off a lane says where to go",
  function()
    local start_options = paw.option.snapshot()
    do
      local lead = two_takes()
      T.keys("zaj")
      T.keys("]")
      eq(pitches(lead), "0:60", "] gives the next take, round to take 1")
      eq(message():match("^take %d of %d plays"), "take 1 of 2 plays", "and says which take plays")
      T.keys("[")
      eq(pitches(lead), "0:72", "[ gives the take before")
      T.keys("u")
      eq(pitches(lead), "0:60", "one u undoes one step")
    end
    do
      paw.option.restore(start_options)
      local lead = two_takes()
      paw.takes.comp(lead.id, 1, 2, 4)
      api.undo_checkpoint()
      T.keys("zaj")
      paw.cursor.set_tick(3 * TPQ)
      T.keys("]")
      eq(pitches(lead), "0:72 2:72 4:72", "] gives the piece the take of its neighbors, and the three pieces stay")
      T.keys("u")
      eq(pitches(lead), "0:72 2:60 4:72", "one u undoes the step")
    end
    do
      paw.option.restore(start_options)
      local lead = two_takes()
      T.keys("zaj")
      paw.cursor.set_tick(2 * TPQ)
      T.keys("vll")
      local sel = paw.selection.extent()
      local from, to = sel.c0, sel.c1
      T.keys("<localleader>c")
      eq(paw.keymap.mode, "n", "back in normal mode")
      eq(pitches(lead), "0:72 " .. from .. ":60 " .. to .. ":72", "take 1 plays over the selection alone")
      eq(
        message(),
        string.format("take 1 plays from %s to %s", paw.time.format(from), paw.time.format(to)),
        "and the message says where"
      )
      T.keys("u")
      eq(pitches(lead), "0:72", "one u undoes the comp")
    end
    do
      paw.option.restore(start_options)
      local lead = two_takes()
      paw.takes.comp(lead.id, 1, 2, 4)
      api.undo_checkpoint()
      T.keys("zajj")
      paw.cursor.set_tick(5 * TPQ)
      T.keys("<localleader>c")
      eq(pitches(lead), "0:72 2:60 4:72", "take 2 already plays there: nothing changes")
      paw.cursor.set_tick(3 * TPQ)
      T.keys("<localleader>c")
      eq(pitches(lead), "0:72", "take 2 in the piece of take 1 joins the pieces back")
      eq(
        message(),
        string.format("take 2 plays from %s to %s", paw.time.format(2), paw.time.format(4)),
        "and says where"
      )
      T.keys("u")
      eq(pitches(lead), "0:72 2:60 4:72", "one u undoes it")
    end
    do
      paw.option.restore(start_options)
      two_takes()
      T.keys(":take.comp<CR>")
      eq(message():find("comps on a take lane", 1, true) ~= nil, true, "the message says where it works")
    end
  end
)

--- Where each note of a part ends on the timeline as the part plays it,
--- clip by clip: "72:3 | 60:3 | 74:8".
local function played_ends(part)
  local clips = part:clips()
  table.sort(clips, function(a, b) return a.start < b.start end)
  local out = {}
  for i, clip in ipairs(clips) do
    local c = clip:get()
    local ends = {}
    for _, n in ipairs(paw.notes.as_played(clip:notes(), c)) do
      ends[#ends + 1] = n.pitch .. ":" .. (c.start + n.start + n.length)
    end
    out[i] = table.concat(ends, " ")
  end
  return table.concat(out, " | ")
end

--- A part "Lead" with a clip of eight beats and two takes: take 1 has
--- `notes`, take 2, which plays, a note from 0 to 1. The arrange view has
--- the cursor on the part.
local function comp_of(notes)
  T.start()
  paw.opt.zoom, paw.opt.grid = 1, 1
  local lead = paw.add_part({ name = "Lead" })
  local clip = lead:add_clip({ name = "Lead", start = 0, length = 8, notes = notes })
  paw.takes.new(clip.id)
  clip:set_notes({ { pitch = 72, start = 0, length = 1 } })
  paw.ui.focus("arrange")
  paw.cursor.set_part(lead)
  api.undo_checkpoint()
  return lead
end

T.test(
  "a MIDI note across a comp edge plays whole to the end of the touching pieces, is cut at an outer end, and exports so",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      local part = paw.add_part({ name = "Lead" })
      local clip = part:add_clip({ start = 0, length = 8, notes = { { pitch = 60, start = 1, length = 2 } } })
      paw.takes.new(clip.id)
      clip:set_notes({ { pitch = 72, start = 0, length = 8 } })
      paw.takes.comp(part.id, 1, 0, 2)
      local clips = part:clips()
      eq(#clips, 2, "two pieces")
      local first = clips[1]:notes()
      eq(#first .. " " .. first[1].pitch .. " " .. first[1].length, "1 60 2", "take 1's note goes on past beat 2")
      local comp = clips[1]:get().comp
      eq(comp ~= nil and comp == clips[2]:get().comp, true, "the pieces are one comp")
      eq(#clips[2]:notes(), 0, "take 2's note started before the boundary: the second piece does not play it")
      local back = paw.takes.comp(part.id, 2, 0, 8)
      eq(back > 0 and #part:clips(), 1, "a comp of take 2 over all joins the pieces")
      eq(part:clips()[1]:notes()[1].length, 8, "and take 2's note is whole again")
    end
    do
      paw.option.restore(start_options)
      T.start()
      paw.opt.zoom, paw.opt.grid = 1, 1
      local lead = paw.add_part({ name = "Lead" })
      local clip =
        lead:add_clip({ name = "Lead", start = 0, length = 8, notes = { { pitch = 60, start = 2, length = 1 } } })
      paw.takes.new(clip.id)
      clip:set_notes({ { pitch = 72, start = 0, length = 3 }, { pitch = 74, start = 5, length = 3 } })
      paw.ui.focus("arrange")
      paw.cursor.set_part(lead)
      api.undo_checkpoint()
      T.keys("zaj")
      paw.cursor.set_tick(2 * TPQ)
      T.keys("vl<localleader>c")
      eq(pitches(lead), "0:72 2:60 4:74", "take 1 plays from beat 2 to 4")
      eq(played_ends(lead), "72:3 | 60:3 | 74:8", "the note over the inner edge at beat 2 plays whole")
      T.keys("za")
      paw.cursor.set_tick(7 * TPQ)
      T.keys("2<A-h>")
      eq(played_ends(lead), "72:3 | 60:3 | 74:6", "a trim of the outer end stops the note at the new end")
      T.keys("u")
      eq(played_ends(lead), "72:3 | 60:3 | 74:8", "one u undoes the trim")
      paw.cursor.set_tick(1 * TPQ)
      T.keys("<A-h>")
      eq(played_ends(lead), "72:1 | 60:3 | 74:8", "a trim of an inner edge cuts there too")
    end
    do
      paw.option.restore(start_options)
      local lead = comp_of({ { pitch = 60, start = 3, length = 5 } })
      T.keys("zaj")
      paw.cursor.set_tick(2 * TPQ)
      T.keys("vl<localleader>cza")
      eq(played_ends(lead), "72:1 | 60:8 | ", "the note from beat 3 plays whole to 8")
      paw.cursor.set_tick(7 * TPQ)
      T.keys("2<A-h>")
      eq(played_ends(lead), "72:1 | 60:6 | ", "a trim of the last piece to 6 stops the note at 6")
      T.keys("u")
      paw.cursor.set_tick(5 * TPQ)
      T.keys("L")
      eq(played_ends(lead), "72:1 | 60:4 | ", "a gap after its piece stops it at the end of the piece")
      T.keys("u")
      eq(played_ends(lead), "72:1 | 60:8 | ", "one u undoes the move")
    end
    do
      paw.option.restore(start_options)
      local lead = comp_of({ { pitch = 60, start = 1, length = 2 } })
      paw.takes.comp(lead.id, 1, 0, 2)
      api.undo_checkpoint()
      paw.cursor.set_tick(4 * TPQ)
      T.keys("x")
      eq(played_ends(lead), "60:2", "the note does not play on into empty time")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local part = paw.add_part({ name = "Lead" })
      local clip = part:add_clip({ start = 0, length = 8, notes = { { pitch = 60, start = 1, length = 2 } } })
      paw.takes.new(clip.id)
      clip:set_notes({ { pitch = 72, start = 0, length = 8 } })
      paw.takes.comp(part.id, 1, 0, 2)
      local path = T.scratch .. "/comp.mid"
      paw.midifile.export(path)
      local file = assert(paw.midifile.read(path))
      local found = {}
      for _, chunk in ipairs(file.tracks) do
        for _, n in ipairs(chunk.notes) do
          found[#found + 1] = n.pitch .. ":" .. (n.tick / file.ppq) .. "+" .. (n.length / file.ppq)
        end
      end
      eq(table.concat(found, " "), "60:1+2", "take 1's note from beat 1 to 3, and nothing of take 2")
    end
  end
)

T.test("the head of a take lane and K name the take and pieces, and joined pieces keep the user's name", function()
  local start_options = paw.option.snapshot()
  do
    local lead = two_takes()
    paw.takes.comp(lead.id, 1, 2, 4)
    T.keys("za")
    paw.cursor.set_tick(3 * TPQ)
    T.settle()
    local screen = T.screen(80, 24)
    eq(
      screen:find(paw.draw.g.play .. " take 1", 1, true) ~= nil,
      true,
      "the take that plays under the cursor is marked"
    )
    eq(screen:find(paw.draw.g.play .. " take 2", 1, true), nil, "and the other take is not")
    eq(screen:find("1 of 3 pieces", 1, true) ~= nil, true, "take 1 plays in one of its three pieces")
    eq(screen:find("2 of 3 pieces", 1, true) ~= nil, true, "take 2 plays in two")
    paw.cursor.set_tick(0)
    T.settle()
    screen = T.screen(80, 24)
    eq(screen:find(paw.draw.g.play .. " take 2", 1, true) ~= nil, true, "the mark follows the cursor to another piece")
  end
  do
    paw.option.restore(start_options)
    local lead = two_takes()
    paw.takes.comp(lead.id, 1, 2, 4)
    paw.cursor.set_tick(3 * TPQ)
    T.keys("K")
    local text = T.hover_text()
    eq(text:find("take 1 of 2 plays: Lead 1", 1, true) ~= nil, true, "the take that plays")
    eq(text:find("no seed: a recorded take", 1, true) ~= nil, true, "and its seed")
    eq(text:find("a comp of 3 pieces", 1, true) ~= nil, true, "the pieces of the comp")
    local here = string.format("%s to %s  take 1  (here)", paw.time.format(2), paw.time.format(4))
    eq(text:find(here, 1, true) ~= nil, true, "with the one under the cursor")
  end
  do
    paw.option.restore(start_options)
    local lead = two_takes()
    paw.takes.comp(lead.id, 1, 2, 4)
    local clips = lead:clips()
    paw.takes.select(clips[2].id, 2)
    api.clip_set(clips[2].id, { name = "Lead" })
    eq(#lead:clips(), 3, "three pieces: the middle one has the name of the user")
    eq(paw.takes.join_pieces(lead.id, 0, 8), 2, "the join takes two steps")
    eq(#lead:clips(), 1, "one piece is left")
    eq(lead:clips()[1].name, "Lead", "it keeps the name of the user, not the name of take 2")
  end
end)

T.test("w, b and e stop at the edges of the pieces of a comp", function()
  local lead = two_takes()
  paw.takes.comp(lead.id, 1, 2, 4)
  api.undo_checkpoint()
  T.keys("w")
  eq(paw.cursor.tick, 2 * TPQ, "w goes to the start of the comped piece")
  T.keys("w")
  eq(paw.cursor.tick, 4 * TPQ, "and to the start of the next")
  T.keys("b")
  eq(paw.cursor.tick, 2 * TPQ, "b goes back")
  T.keys("e")
  eq(paw.cursor.tick, 3 * TPQ, "e goes to the last step of the comped piece")
end)

T.test(
  "za shows and folds take lanes, also in a region, zt takes the cursor off them, and the lanes show the cursor",
  function()
    local start_options = paw.option.snapshot()
    do
      local lead = two_takes()
      T.keys("za")
      eq(paw.takes.lanes_shown(lead.id), true, "za shows the take lanes")
      eq(message():find("2 take lanes", 1, true) ~= nil, true, "and says what to do there")
      T.keys("j")
      eq(paw.cursor.part_id() .. " " .. tostring(paw.cursor.take()), lead.id .. " 1", "j goes onto take lane 1")
      T.keys("j")
      eq(paw.cursor.take(), 2, "and onto take lane 2")
      T.keys("j")
      eq(paw.cursor.part(), paw.part("Bass"), "then on to the next part")
      T.keys("kk")
      eq(paw.cursor.take(), 1, "k goes back up")
      T.keys("za")
      eq(paw.takes.lanes_shown(lead.id), false, "za on a take lane folds them")
      eq(paw.cursor.part_id() .. " " .. tostring(paw.cursor.take()), lead.id .. " nil", "back on the part's row")
    end
    do
      paw.option.restore(start_options)
      local lead = two_takes()
      paw.regions.add(0, 8, "Verse")
      paw.cursor.set_tick(TPQ)
      T.keys("za")
      eq(paw.takes.lanes_shown(lead.id), false, "the take lanes stay hidden")
      eq(message():match("^folded") ~= nil, true, "and the region folds: " .. message())
    end
    do
      paw.option.restore(start_options)
      local lead = two_takes()
      T.keys("zaj")
      eq(paw.cursor.take(), 1, "on take lane 1")
      T.keys("zt")
      eq(paw.cursor.part_id() .. " " .. tostring(paw.cursor.take()), lead.id .. " nil", "on the part's row")
      T.keys("zt")
      eq(paw.cursor.take(), nil, "still on the part's row when the lanes show again")
    end
    do
      paw.option.restore(start_options)
      two_takes()
      T.keys("zaj")
      T.settle()
      T.expect_screen("cursor_on_take_lane", 80, 24, { rows = { 3, 10 }, cols = { 1, 50 } })
    end
  end
)

T.test(
  "the pieces of a comp, their take lanes and a selection on a lane draw as the golden screens have them",
  function()
    local lead = two_takes()
    paw.takes.comp(lead.id, 1, 2, 4)
    T.settle()
    T.expect_screen("comp_take_lanes_folded", 80, 24, { rows = { 3, 10 }, cols = { 1, 50 } })
    T.keys("zaj")
    T.settle()
    T.expect_screen("comp_take_lanes_shown", 80, 24, { rows = { 3, 10 }, cols = { 1, 50 } })
    paw.cursor.set_tick(4 * TPQ)
    T.keys("vl")
    T.settle()
    T.expect_screen("comp_selection_on_take_lane", 80, 24, { rows = { 3, 10 }, cols = { 1, 50 } })
    T.keys("<Esc>")
  end
)

T.test("S on a piece of a comp gives both halves the comp and every take, as one undo step", function()
  local lead = two_takes()
  paw.takes.comp(lead.id, 1, 2, 4)
  api.undo_checkpoint()
  paw.cursor.set_tick(6 * TPQ)
  T.keys("S")
  local clips = lead:clips()
  eq(pitches(lead), "0:72 2:60 4:72 6:72", "the last piece is cut at beat 6")
  local left, right = clips[3]:get(), clips[4]:get()
  eq(right.comp ~= nil and right.comp == left.comp, true, "both halves are pieces of the comp")
  eq(table.concat({ paw.takes.count(right) }, " "), "2 2", "the right half has both takes")
  eq(paw.takes.content(right, 1).notes[1].start, 0, "take 1 lined up from the start of the half")
  paw.takes.select(right.id, 1)
  eq(pitches(lead), "0:72 2:60 4:72 6:60", "the right half plays take 1")
  T.keys("uu")
  eq(pitches(lead), "0:72 2:60 4:72", "two u undo the choice and the cut")
end)

T.test(
  "takes of subproject blocks and of custom kinds swap their data as one undo step, and takes that break the rules are refused",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      local row = paw.add_part({ name = "Row" })
      local verse = api.nest_add({ name = "Verse", length = 8 })
      local chorus = api.nest_add({ name = "Chorus", length = 8 })
      local block = api.clip_add(row.id, { nest = verse, start = 0 })
      local other = api.clip_add(row.id, { nest = chorus, start = 16 })
      paw.takes.new(other)
      local chorus_take = api.clip_take(other, 1).content
      api.clip_remove(other)
      api.clip_takes_set(
        block,
        { active = 1, list = { { name = "Verse" }, { name = "Chorus", content = chorus_take } } }
      )
      api.undo_checkpoint()
      eq(paw.takes.step(block, 1), "Chorus", "the next take")
      eq(api.clip_get(block).nest, chorus, "the block plays the chorus")
      T.keys("u")
      eq(api.clip_get(block).nest, verse, "one u gives the verse back")
    end
    do
      paw.option.restore(start_options)
      T.start()
      api.kinds_put("clip", "film", { title = "Film clip", gives = "midi" }, "film")
      T.after(function() api.kinds_put("clip", "film", nil) end)
      local t = paw.add_part({ name = "Film" })
      local id = api.clip_add(t.id, { kind = "film", data = { json = { cut = "first" } }, length = 4 })
      paw.takes.new(id)
      api.clip_set_custom(id, { data = { json = { cut = "second" } } })
      api.undo_checkpoint()
      paw.takes.step(id, 1)
      eq(api.clip_custom(id).data.json.cut, "first", "take 1 plays its own data")
      T.keys("u")
      eq(api.clip_custom(id).data.json.cut, "second", "one u gives take 2 back")
    end
    do
      paw.option.restore(start_options)
      local lead = two_takes()
      local id = lead:clips()[1].id
      local undo = api.undo_current()
      T.fails(
        function() api.clip_takes_set(id, { active = 1, list = { { name = "a", from = 1 } } }) end,
        "two or more",
        "one take only"
      )
      T.fails(
        function()
          api.clip_takes_set(id, {
            active = 2,
            list = {
              { name = "a", from = 1 },
              { name = "b", content = { kind = "audio", file = "x.wav", offset = 0, gain = 0 } },
            },
          })
        end,
        "cannot have a take of the kind audio",
        "a sound take on a MIDI clip"
      )
      eq(pitches(lead), "0:72", "the clip plays what it played")
      eq(table.concat({ paw.takes.count(id) }, " "), "2 2", "with its takes")
      eq(api.undo_current(), undo, "and no undo step")
    end
  end
)
