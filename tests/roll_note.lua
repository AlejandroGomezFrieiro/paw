--- The data of one note in the piano roll, by real keys: the note lanes
--- (the note's own pitch bend in cents, its pressure, its controllers),
--- the note line and `:note.set`, `gX`, the line of the bent pitch over the
--- rows, and every operator of notes taking a note's own controllers, its
--- attribute and its lyric with it. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local roll = paw.ui.views:get("pianoroll")

local PIZZICATO = paw.attr.m2("11.A")

--- A melody of C4, E4 and G4 in a clip of two bars at the start of the
--- song. The E4 (beat 1, a beat long) sings "ku" pizzicato and bends up
--- 100 cents from its middle; the G4 (beat 2) has a pressure of its own.
--- The roll is open on it, the cursor on the E4. Gives the clip.
local function melody()
  T.start()
  paw.opt.note_grid, paw.opt.note_zoom = "1/8", 4
  local part = paw.add_part({ name = "Lead" })
  local clip = part:add_clip({
    name = "line",
    start = 0,
    length = 8,
    notes = {
      { pitch = 60, start = 0, length = 1, velocity = 90 },
      { pitch = 64, start = 1, length = 1, velocity = 80, lyric = "ku", attr = PIZZICATO },
      { pitch = 67, start = 2, length = 2, velocity = 100 },
    },
  })
  clip:set_controls({
    { start = 1, type = "bend", key = 64, value = 0 },
    { start = 1.5, type = "bend", key = 64, value = 100 / 4800 },
    { start = 2.5, type = "pressure", key = 67, value = 0.5 },
  })
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  T.keys("<CR>")
  T.settle()
  roll:set(64, 1)
  return clip
end

--- The notes of `clip` as "pitch@start+length", with the lyric and the
--- attribute when a note has them.
local function notes_of(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[#out + 1] = string.format("%d@%g+%g", n.pitch, n.start, n.length)
      .. (n.lyric and " " .. n.lyric or "")
      .. (n.attr and " pizz" or "")
  end
  return table.concat(out, ", ")
end

--- The moves of `clip` that belong to one note, as "type key@start=value",
--- a bend in cents.
local function own_moves(clip)
  local out = {}
  for _, c in ipairs(clip:controls()) do
    if c.key then
      local value = c.type == "bend" and string.format("%+d", math.floor(c.value * 4800 + 0.5))
        or tostring(math.floor(c.value * 127 + 0.5))
      out[#out + 1] = string.format("%s %d@%g=%s", c.type, c.key, c.start, value)
    end
  end
  return table.concat(out, ", ")
end

local BEFORE = "bend 64@1=+0, bend 64@1.5=+100, pressure 67@2.5=64"

test("roll note: gX focuses the pitch bend lane of the note under the cursor, and warns on no note", function()
  melody()
  T.keys("gX")
  eq(T.lanes_text(roll), "velocity >pitch", "the lane of the note's pitch bend, with the keys")
  eq(paw.ui.message.text, "lane added: Pitch bend of the note", "it says so")
  T.keys("<C-w>k<C-w>k")
  roll:set(62, 0)
  T.keys("gX")
  eq(T.lanes_text(roll), "velocity pitch", "on no note the focus stays")
  eq(paw.ui.message.text, "no note under the cursor: `gX` shows the pitch bend of a note", "and it says why")
end)

test("roll note: w and b in a note lane go from move to move and cross to the next note", function()
  melody()
  T.keys("gX")
  T.keys("w")
  eq({ roll.pitch, roll:beat() }, { 64, 1.5 }, "w: the next move of the E4")
  T.keys("w")
  eq({ roll.pitch, roll:beat() }, { 67, 2 }, "w after the last move: the next note, which has no bend")
  T.keys("b")
  eq({ roll.pitch, roll:beat() }, { 64, 1.5 }, "b: the last move of the note before")
  T.keys("b")
  eq({ roll.pitch, roll:beat() }, { 64, 1 }, "b: the move before")
end)

test("roll note: h and l in a note lane take grid steps and stay inside the note", function()
  melody()
  T.keys("gXl")
  eq(roll:beat(), 1.5, "l: a step of 1/8")
  T.keys("l")
  eq(roll:beat(), 1.5, "the step past the end is refused")
  eq(paw.ui.message.text, "the end of the note: `w` goes to the next note", "and it says why")
  T.keys("hh")
  eq(roll:beat(), 1, "h: back to the start, and no further")
end)

test(
  "roll note: + in the pitch lane raises the move at the cursor by 10 cents, c types cents, one u puts it back",
  function()
    local clip = melody()
    T.keys("gXw")
    T.keys("3+")
    eq(own_moves(clip), "bend 64@1=+0, bend 64@1.5=+130, pressure 67@2.5=64", "3+: 30 cents up")
    T.keys("c")
    T.keys("-50<CR>")
    eq(own_moves(clip), "bend 64@1=+0, bend 64@1.5=-50, pressure 67@2.5=64", "c: a value in cents")
    T.keys("uu")
    eq(own_moves(clip), BEFORE, "two u put both back")
  end
)

test(
  "roll note: the pitch lane shows the note's curve under its edges, and the bent pitch is a line over the rows",
  function()
    melody()
    T.keys("gXw")
    T.expect_screen("pitch-lane-80", 80, 24)
  end
)

test("roll note: the curve of a triplet note holds the move at its start, and a write replaces it", function()
  local clip = melody()
  clip:set_notes({ { pitch = 64, start = 2 / 3, length = 1 / 3 } })
  clip:set_controls({ { start = 2 / 3, type = "bend", key = 64, value = 0 } })
  api.undo_checkpoint()
  roll:set(64, 2 / 3)
  T.keys("gX")
  local target = paw.curves.target(roll:curve_window().uri)
  eq(#target.points(), 1, "the move at 2/3 is a point of the curve")
  T.keys("+")
  eq(own_moves(clip), "bend 64@0.666667=+10", "+ raises it and adds no second move")
end)

test("note data: S splits a clip and each half keeps the own moves of its notes", function()
  local clip = melody()
  T.keys("<C-w>p")
  paw.ui.focus("arrange")
  paw.cursor.set_beat(2)
  T.keys("S")
  local right
  for _, c in ipairs(api.clip_list(clip:get().part)) do
    if c.id ~= clip.id then right = paw.clip(c.id) end
  end
  eq(own_moves(clip), "bend 64@1=+0, bend 64@1.5=+100", "the left half keeps the bend of E4")
  eq(own_moves(right), "pressure 67@0.5=64", "the right half keeps the pressure of G4")
end)

test("note data: a trim of the start edge and a slip keep the own moves with their notes", function()
  local clip = melody()
  local act = paw.frontend.act
  act.select_clip(clip.id, 0, "only")
  api.undo_checkpoint()
  act.trim_clips(clip.id, "start", 1, false, false)
  eq(notes_of(clip), "60@-1+1, 64@0+1 ku pizz, 67@1+2", "the notes stay where they were in time")
  eq(own_moves(clip), "bend 64@0=+0, bend 64@0.5=+100, pressure 67@1.5=64", "and their moves with them")
  act.trim_clips(clip.id, "start", 0.5, false, true)
  eq(notes_of(clip), "60@-0.5+1, 64@0.5+1 ku pizz, 67@1.5+2", "Alt moves what plays inside")
  eq(own_moves(clip), "bend 64@0.5=+0, bend 64@1=+100, pressure 67@2=64", "the moves go as far as their notes")
end)

test("note data: a looped clip slipped keeps the own moves with their notes", function()
  local clip = melody()
  paw.stretch.loop(clip.id, true)
  api.undo_checkpoint()
  paw.stretch.move_content(clip.id, 1)
  local e4 = clip:notes()[2]
  eq(
    own_moves(clip):find("bend 64@" .. string.format("%g", e4.start) .. "=+0", 1, true) ~= nil,
    true,
    "the bend starts with E4: " .. own_moves(clip)
  )
end)

test("note data: vic Ctrl-a in the arrange view transposes the notes with their own moves", function()
  local clip = melody()
  T.keys("<C-w>p")
  paw.ui.focus("arrange")
  paw.cursor.set_beat(1)
  T.keys("vic<C-a>")
  eq(own_moves(clip), "bend 65@1=+0, bend 65@1.5=+100, pressure 68@2.5=64", "each move on the key of its note")
end)

test("roll note: a move of notes carries their own controllers, attribute and lyric (L, +)", function()
  local clip = melody()
  T.keys("L")
  T.keys("+")
  eq(notes_of(clip), "60@0+1, 65@1.5+1 ku pizz, 67@2+2", "L then +: an eighth later, a semitone up")
  eq(own_moves(clip), "bend 65@1.5=+0, bend 65@2=+100, pressure 67@2.5=64", "the bend goes with it")
  T.keys("uu")
  eq(own_moves(clip), BEFORE, "two u put it back")
end)

test("roll note: a copy or a paste to another pitch carries the note's own controllers, attribute and lyric", function()
  for _, case in ipairs({
    { yank = "yin", pitch = 64, beat = 4, notes = "64@4+1 ku pizz", moves = "bend 64@4=+0, bend 64@4.5=+100" },
    { yank = "<C-v>ly", pitch = 72, beat = 5, notes = "72@5+1 ku pizz", moves = "bend 72@5=+0, bend 72@5.5=+100" },
  }) do
    local clip = melody()
    T.keys(case.yank)
    roll:set(case.pitch, case.beat)
    T.keys("P")
    eq(notes_of(clip), "60@0+1, 64@1+1 ku pizz, 67@2+2, " .. case.notes, case.yank .. " P: the note and its lyric")
    eq(own_moves(clip), BEFORE .. ", " .. case.moves, case.yank .. " P: the bend on the key it was pasted to")
    T.keys("u")
    eq(own_moves(clip), BEFORE, case.yank .. " P: one u takes the paste and its bend away")
  end
end)

test("roll note: of two notes on one key, a move belongs to the note that started last, also in a paste", function()
  local clip = melody()
  clip:set_notes({
    { pitch = 60, start = 0, length = 2 },
    { pitch = 60, start = 1, length = 2 },
  })
  clip:set_controls({
    { start = 0.5, type = "bend", key = 60, value = 50 / 4800 },
    { start = 1.5, type = "bend", key = 60, value = 100 / 4800 },
  })
  api.undo_checkpoint()
  roll:set(60, 0)
  T.keys("gXK")
  eq(T.hover_text():find("1 move on the note", 1, true) ~= nil, true, "the lane of the first note: one move")
  T.keys("<Esc><C-w>k<C-w>k")
  T.keys("v$y")
  roll:set(60, 4)
  T.keys("P")
  eq(
    own_moves(clip),
    "bend 60@0.5=+50, bend 60@1.5=+100, bend 60@4.5=+50, bend 60@5.5=+100",
    "each pasted move once, with the note that owned it"
  )
end)

test("roll note: = carries a note's own controllers to the grid", function()
  local clip = melody()
  clip:set_note(2, { start = 1.05 })
  clip:set_controls({
    { start = 1.05, type = "bend", key = 64, value = 0 },
    { start = 1.55, type = "bend", key = 64, value = 100 / 4800 },
  })
  api.undo_checkpoint()
  roll:set(64, 1.05)
  T.keys("=in")
  eq(notes_of(clip), "60@0+1, 64@1+1 ku pizz, 67@2+2", "on the line at beat 1")
  eq(own_moves(clip), "bend 64@1=+0, bend 64@1.5=+100", "the bend moves as much")
end)

test("roll note: a delete takes a note's own controllers away, and p puts them back", function()
  local clip = melody()
  T.keys("din")
  eq(notes_of(clip), "60@0+1, 67@2+2", "the E4 is gone")
  eq(own_moves(clip), "pressure 67@2.5=64", "and its bend")
  T.keys("P")
  eq(notes_of(clip), "60@0+1, 64@1+1 ku pizz, 67@2+2", "P puts the note back")
  eq(own_moves(clip), BEFORE, "with its bend")
end)

test("roll note: the note line shows the fields, h l choose one, + - change it and c types it", function()
  local clip = melody()
  T.keys("\\lnote line<CR>")
  eq(T.lanes_text(roll), "velocity >note", "the note line, with the keys")
  local line = T.screen(80, 30):match("\nnote[^\n]*")
  eq(line:find("E4 · 1.2.00 · 1 beat · v80 · ku", 1, true) ~= nil, true, "the fields of the E4: " .. line)
  eq(line:find("pitch bend +100 cents at its end", 1, true) ~= nil, true, "and its pitch bend: " .. line)
  T.keys("l")
  T.keys("+")
  eq(notes_of(clip), "60@0+1, 64@1.5+1 ku pizz, 67@2+2", "l then +: the start an eighth later")
  eq(own_moves(clip), "bend 64@1.5=+0, bend 64@2=+100, pressure 67@2.5=64", "its bend goes with it")
  eq(paw.ui.message.text, "start 1.2.50", "it says the new start")
  T.keys("hlll")
  T.keys("c")
  T.keys("90<CR>")
  eq(clip:notes()[2].velocity, 90, "c types the velocity")
  T.keys("u")
  eq(clip:notes()[2].velocity, 80, "one u undoes it")
end)

test(":note.set sets fields of the note at the cursor or of the chosen notes, and completes the keys", function()
  local clip = melody()
  T.keys(":note.set velocity=70 lyric=la<CR>")
  eq(clip:notes()[2].velocity .. " " .. clip:notes()[2].lyric, "70 la", "the note at the cursor")
  eq(paw.ui.message.text, "set velocity and lyric of 1 note", "it says what it set")
  T.keys("u")
  eq(clip:notes()[2].velocity, 80, "one u undoes it")
  T.keys("0v$")
  T.keys(":note.set velocity=50<CR>")
  local all = {}
  for _, n in ipairs(clip:notes()) do
    all[#all + 1] = n.velocity
  end
  eq(table.concat(all, " "), "50 50 50", "every chosen note")
  roll:set(64, 1)
  T.keys(":note.set colour=red<CR>")
  eq(paw.ui.message.text:find("a note has no field `colour`", 1, true), 1, "a key of no field")
  T.keys(":note.set velocity=200<CR>")
  eq(paw.ui.message.text, "velocity: a velocity is a whole number from 1 to 127", "a value out of range")
  local keys = {}
  for _, e in ipairs(paw.commands.complete("note.set ")) do
    keys[#keys + 1] = e.text:gsub("^note%.set ", "")
  end
  eq(table.concat(keys, " "), "pitch= start= length= velocity= lyric=", "the keys of the schema")
end)

test("roll note: K, the note line, the pitch lane and the event list give one note in the same units", function()
  local clip = melody()
  T.keys("K")
  local said = T.hover_text()
  T.keys("<Esc>")
  eq(said:find("starts at 1.2.00", 1, true) ~= nil, true, "K: the start in bars")
  eq(said:find("1 beat long, velocity 80", 1, true) ~= nil, true, "K: the length in beats")
  eq(said:find("pitch bend +100 cents at its end", 1, true) ~= nil, true, "K: the bend in cents")
  T.keys("\\lnote line<CR>")
  local line = T.screen(80, 30):match("\nnote[^\n]*")
  eq(line:find("1.2.00 · 1 beat · v80", 1, true) ~= nil, true, "the note line: bars, beats, velocity")
  eq(line:find("pitch bend +100 cents", 1, true) ~= nil, true, "the note line: cents")
  T.keys("<C-w>k<C-w>kgXw")
  local lane = T.screen(80, 30):match("\npit[^\n]*")
  eq(lane:find("+100 cents", 1, true) ~= nil, true, "the pitch lane: cents at the cursor")
  local cells = {}
  for _, row in ipairs(paw.controls.rows(clip.id)) do
    local c = paw.controls.cells(clip.id, row)
    cells[#cells + 1] = table.concat({ c.time, c.kind, c.which, c.value, c.length }, "|")
  end
  eq(cells[2], "1.2.00|note|E4|80|1", "the event list: the note in bars and beats")
  eq(cells[4], "1.2.50|bend|E4|+100 cents|", "the event list: the bend in cents")
end)

--- Each move of `list` as "type key@start=value".
local function moves_text(list)
  local out = {}
  for i, c in ipairs(list) do
    out[i] = string.format("%s %s@%g=%g", c.type, tostring(c.key or c.number), c.start, c.value)
  end
  return table.concat(out, ", ")
end

--- The owner of each move of `list` in `owners`, 0 for none.
local function owners_text(list, owners)
  local out = {}
  for i, c in ipairs(list) do
    out[i] = owners[c] or 0
  end
  return table.concat(out, " ")
end

local function is_own_bend(c) return c.type == "bend" and c.key ~= nil end

--- The moves that the roll keeps of `clip` are the moves and owners that a
--- full read gives, and so is the subset of the bends of single notes.
local function kept_matches(moves, clip, what)
  local fresh = clip:controls()
  eq(moves_text(moves.list), moves_text(fresh), what .. ": the moves")
  eq(owners_text(moves.list, moves.owners), table.concat(api.clip_control_owners(clip.id), " "), what .. ": the owners")
  local bends, want = {}, {}
  for _, p in ipairs(require("paw.clip_moves").subset(moves, "own bends", is_own_bend)) do
    bends[#bends + 1] = p.place .. ":" .. moves_text({ p.c })
  end
  for place, c in ipairs(fresh) do
    if is_own_bend(c) then want[#want + 1] = place .. ":" .. moves_text({ c }) end
  end
  eq(table.concat(bends, ", "), table.concat(want, ", "), what .. ": the subset of own bends")
  local used, seen, kinds = {}, {}, {}
  for _, u in ipairs(require("paw.clip_moves").used(moves)) do
    used[#used + 1] = u.type .. u.number
  end
  for _, c in ipairs(fresh) do
    local id = c.type .. (c.type == "cc" and c.number or 0)
    if c.key == nil and not seen[id] then
      seen[id] = true
      kinds[#kinds + 1] = id
    end
  end
  eq(table.concat(used, " "), table.concat(kinds, " "), what .. ": the kinds of move of the channel")
end

test(
  "roll note: the moves that the roll keeps change in place with each kind of edit, undo, redo and take step",
  function()
    local clip = melody()
    local clip_moves = require("paw.clip_moves")
    clip:set_controls({
      { start = 0, type = "cc", number = 1, value = 0.25 },
      { start = 1, type = "bend", key = 64, value = 0 },
      { start = 1.5, type = "bend", key = 64, value = 100 / 4800 },
      { start = 2.5, type = "pressure", key = 67, value = 0.5 },
      { start = 3, type = "cc", number = 1, value = 0.5 },
      { start = 3.5, type = "bend", key = 67, value = 0.125 },
    })
    api.undo_checkpoint()
    local moves = clip_moves.of(clip)
    local list = moves.list
    kept_matches(moves, clip, "the first read")
    local steps = {
      { "L+", "a move of the E4 an eighth later and a semitone up" },
      { "u", "an undo" },
      { "<C-r>", "a redo" },
      { function() clip:set_note(2, { start = 1.05 }) end, "a move by the API" },
      {
        function() api.clip_note_add(clip.id, { pitch = 65, start = 1.25, length = 0.5, velocity = 90 }) end,
        "a note by the API that takes a move that does not change",
      },
      { "=in", "a quantize" },
      { "din", "a delete" },
      { "P", "a paste" },
      {
        function()
          paw.takes.new(clip.id)
          clip:set_controls({ { start = 0.5, type = "cc", number = 1, value = 1 } })
          api.undo_checkpoint()
        end,
        "a new take with other moves",
      },
      { "[t", "a take step" },
      { "]t", "a take step back" },
      { "gXw+", "an edit of a move in the pitch lane of the note" },
    }
    for _, step in ipairs(steps) do
      local keys, what = step[1], step[2]
      if type(keys) == "function" then
        keys()
      else
        for _, n in ipairs(clip:notes()) do
          if n.lyric == "ku" then roll:set(n.pitch, n.start) end
        end
        T.keys(keys)
      end
      T.screen(80, 24)
      local now = clip_moves.of(clip)
      eq(now.list == list, true, what .. ": the same list, changed in place")
      kept_matches(now, clip, what)
    end
  end
)

test(
  "roll note: the bends of a note are found among the bends with a key, also in a span full of other moves",
  function()
    T.start()
    local part = paw.add_part({ name = "Lead" })
    local clip = part:add_clip({
      name = "dense",
      start = 0,
      length = 8,
      notes = {
        { pitch = 64, start = 1, length = 2, velocity = 80 },
        { pitch = 64, start = 2, length = 1, velocity = 80 },
        { pitch = 67, start = 1, length = 2, velocity = 80 },
      },
    })
    local controls = {
      { start = 1.25, type = "bend", key = 64, value = 0.01 },
      { start = 1.5, type = "bend", key = 64, value = 0.02 },
      { start = 2.5, type = "bend", key = 64, value = 0.03 },
      { start = 1.5, type = "bend", key = 67, value = 0.04 },
      { start = 1.5, type = "bend", value = 0.05 },
      { start = 1.5, type = "pressure", key = 64, value = 0.06 },
    }
    for step = 0, 8 * 64 - 1 do
      controls[#controls + 1] = { start = step / 64, type = "cc", number = 1, value = (step % 128) / 128 }
    end
    table.sort(controls, function(a, b) return a.start < b.start end)
    clip:set_controls(controls)
    paw.flush()
    local moves = require("paw.clip_moves").of(clip)
    local function bends(pitch, start)
      local out = {}
      for _, n in ipairs(clip:notes()) do
        if n.pitch == pitch and n.start == start then
          for _, c in ipairs(require("paw.clip_moves").own_bends(moves, n)) do
            out[#out + 1] = c.start .. "=" .. c.value
          end
        end
      end
      return table.concat(out, " ")
    end
    eq(bends(64, 1), "1.25=0.01 1.5=0.02", "the first note on the key keeps the bends before the second starts")
    eq(bends(64, 2), "2.5=0.03", "the note that started last owns the bends while it sounds")
    eq(bends(67, 1), "1.5=0.04", "a note on another key keeps its own bend")
    eq(
      require("paw.note_data").bend_text(require("paw.clip_moves").own_bends(moves, clip:notes()[1])),
      "+96 cents at its end, 2 moves",
      "the text of the bend"
    )
  end
)

test("roll note: more clips than the kernel keeps copies of read their moves right", function()
  T.start()
  local part = paw.add_part({ name = "Many" })
  local clip_moves = require("paw.clip_moves")
  local made = {}
  for i = 1, 20 do
    local clip = part:add_clip({
      name = "c" .. i,
      start = (i - 1) * 4,
      length = 4,
      notes = { { pitch = 60, start = 0, length = 1, velocity = 90 } },
    })
    clip:set_controls({
      { start = 0.5, type = "cc", number = i, value = 0.5 },
      { start = 0.5, type = "bend", key = 60, value = 0.25 },
    })
    made[i] = clip
  end
  paw.flush()
  for round = 1, 2 do
    for i, clip in ipairs(made) do
      kept_matches(clip_moves.of(clip), clip, "clip " .. i .. " of round " .. round)
    end
  end
end)

test("roll note: with a clip of controllers only beside it, a clip keeps its bends from frame to frame", function()
  local clip = melody()
  local other = paw.part(clip:get().part):add_clip({
    name = "cc",
    start = 8,
    length = 4,
    notes = { { pitch = 60, start = 0, length = 1 } },
  })
  other:set_controls({ { start = 0, type = "cc", number = 1, value = 0.5 } })
  api.undo_checkpoint()
  paw.roll_clips.open({ clip.id, other.id }, clip.id)
  roll:set(64, 1)
  T.screen(120, 40)
  T.screen(120, 40)
  local said = T.screen(120, 40)
  eq(said:find("↗", 1, true) ~= nil, true, "the bend of E4 is drawn in the third frame")
  T.keys("K")
  eq(T.hover_text():find("pitch bend +100 cents at its end", 1, true) ~= nil, true, "K says it")
  T.keys("<Esc>")
  paw.roll_clips.only()
end)

test("roll note: a change of the note under the cursor reads the note once", function()
  local clip = melody()
  local reads = 0
  local read = api.clip_note_at
  api.clip_note_at = function(...)
    reads = reads + 1
    return read(...)
  end
  T.after(function() api.clip_note_at = read end)
  eq(roll:change(function(n) n.velocity = 33 end), true, "there is a note under the cursor")
  api.clip_note_at = read
  eq(reads, 1, "reads of the note")
  eq(clip:note_at(64, 1).velocity, 33, "the velocity")
end)

test("} and { on a selection of notes act at once, as in normal mode", function()
  T.start({ read_errors = true })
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

test("the piano roll names the rows of a part with the drums device: kick, snare, closed hat", function()
  T.start({ read_errors = true })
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
