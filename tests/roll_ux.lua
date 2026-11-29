--- The piano roll on the song's grid (paw/motion.tl, with the roll's grid of
--- time), by real keys: the cursor is a tick of the song, the lines start at
--- the song's bars and not at the clip, `h` `l` go to lines, `w` `b` `e` go
--- to the exact place of a note, a whole note moves and keeps its offset,
--- only `=` snaps, and `j` `k` keep the wanted tick. The song is the one of
--- the design of the roll: a verse of chords and a melody, with one G4 off
--- the grid at 2.2.40. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local TPQ = paw.timegrid.TPQ
local roll = paw.ui.views:get("pianoroll")

--- The G4 off the grid: 5.4 beats, the second beat of bar 2 and .40 more.
local G4_AT = 5.4

--- Notes as `{ pitch, start, length, velocity }`.
local function notes(list)
  local out = {}
  for i, n in ipairs(list) do
    out[i] = { pitch = n[1], start = n[2], length = n[3], velocity = n[4] }
  end
  return out
end

--- The song of the design: Keys (the verse, and a second verse that
--- starts off the grid at 16.3125) and Bass. A grid of 1/16 and four
--- columns a beat. Gives the parts and the clips by name.
local function song()
  T.start()
  paw.opt.note_grid, paw.opt.note_zoom, paw.opt.swing = "1/16", 4, 50
  local keys = paw.add_part({ name = "Keys" })
  keys:add_device("synth")
  local verse = keys:add_clip({
    name = "verse",
    start = 0,
    length = 16,
    notes = notes({
      { 48, 0, 4, 80 },
      { 52, 0, 4, 78 },
      { 55, 0, 4, 76 },
      { 45, 4, 4, 80 },
      { 48, 4, 4, 78 },
      { 52, 4, 4, 76 },
      { 41, 8, 4, 85 },
      { 45, 8, 4, 80 },
      { 48, 8, 4, 75 },
      { 43, 12, 4, 82 },
      { 47, 12, 4, 80 },
      { 50, 12, 4, 78 },
      { 72, 0, 0.5, 112 },
      { 74, 0.5, 0.5, 90 },
      { 76, 1, 0.5, 96 },
      { 79, 3, 1, 100 },
      { 76, 4, 2, 104 },
      { 72, 6, 0.5, 88 },
      { 74, 7, 0.5, 92 },
      { 77, 8, 0.5, 98 },
      { 76, 9, 0.5, 90 },
      { 74, 10, 2, 96 },
      { 71, 12, 0.5, 86 },
      { 74, 13, 0.5, 80 },
      { 79, 14, 2, 108 },
      { 67, G4_AT, 0.5, 64 },
    }),
  })
  local verse2 = keys:add_clip({
    name = "verse 2",
    start = 16.3125,
    length = 4,
    notes = notes({ { 72, 0, 1, 90 }, { 76, 1, 1, 90 } }),
  })
  local bass = paw.add_part({ name = "Bass" })
  bass:add_device("synth")
  bass:add_clip({ name = "low", start = 0, length = 16, notes = notes({ { 36, 0, 4, 90 } }) })
  paw.ui.focus("arrange")
  paw.cursor.set_part(keys)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  return { keys = keys, verse = verse, verse2 = verse2 }
end

--- Open the roll on the clip under the arrange cursor with `Enter`, alone
--- in the tab.
local function open()
  T.keys("<CR><C-w>o")
  T.settle()
end

--- The start of the note of `pitch` in `clip`, in beats of the clip.
local function start_of(clip, pitch)
  for _, n in ipairs(clip:notes()) do
    if n.pitch == pitch then return n.start end
  end
end

--- The rows of a screen of 120 by 40, each a list of its characters, one
--- for each column, from 1.
local function rows()
  local out = {}
  for line in (T.screen(120, 40) .. "\n"):gmatch("([^\n]*)\n") do
    local row = {}
    for ch in line:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
      row[#row + 1] = ch
    end
    out[#out + 1] = row
  end
  return out
end

--- The row `n` rows above the status line.
local function above_status(n)
  local all = rows()
  for i, row in ipairs(all) do
    if table.concat(row):find("NORMAL", 1, true) then return all[i - n] end
  end
end

--- The row of the roll whose keyboard names `name`.
local function row_named(name)
  for _, row in ipairs(rows()) do
    if table.concat(row):sub(1, #name + 1) == name .. " " then return row end
  end
end

--- The column of the screen, from 0, that holds the roll's beat `beat`.
local function column_of(beat)
  T.screen(120, 40)
  return roll.geometry.keys + roll.geometry.axis:x_of(beat)
end

test("roll grid: in a clip that starts off the grid, l goes to the song's line, not a step from the clip", function()
  local s = song()
  paw.cursor.set_tick(paw.timegrid.tick(16.3125))
  open()
  eq(roll.clip_id, s.verse2.id, "Enter opens the clip under the cursor")
  eq(roll.tick, paw.timegrid.tick(16.3125), "the cursor starts at the clip's start, off the grid")
  T.keys("l")
  eq(roll.tick, paw.timegrid.tick(16.5), "l: 5.1.50, the song's next line")
  T.keys("l")
  eq(roll.tick, paw.timegrid.tick(16.75), "l again: the line after it")
  T.keys("h")
  eq(roll.tick, paw.timegrid.tick(16.5), "h: back one line")
end)

test("roll grid: w goes to the exact start of a note off the grid, then l and h go to the lines next to it", function()
  song()
  open()
  T.keys("20l")
  eq(roll.tick, 5 * TPQ, "20l: twenty lines of 1/16")
  T.keys("w")
  eq(roll.tick, paw.timegrid.tick(G4_AT), "w: the exact start of the G4")
  eq(roll.pitch, 67, "on the G4's row")
  T.keys("l")
  eq(roll.tick, paw.timegrid.tick(5.5), "l from off the grid: the next line")
  T.keys("b")
  eq(roll.tick, paw.timegrid.tick(G4_AT), "b: the exact start again")
  T.keys("h")
  eq(roll.tick, paw.timegrid.tick(5.25), "h from off the grid: the line before")
  T.keys("w")
  eq(roll.tick, paw.timegrid.tick(G4_AT), "w from the line before: the G4")
  T.keys("e")
  eq(roll.tick, paw.timegrid.tick(G4_AT + 0.5), "e: the exact end of the G4")
end)

test("roll grid: L moves the note a step and keeps its offset, and = puts it on the nearest line", function()
  local s = song()
  open()
  T.keys("20lw")
  T.keys("L")
  eq(start_of(s.verse, 67), 5.65, "L: 2.2.65, one step on with the same offset")
  eq(roll.tick, paw.timegrid.tick(5.65), "the cursor goes with the note")
  T.keys("H")
  eq(start_of(s.verse, 67), G4_AT, "H: back to 2.2.40")
  T.keys("L")
  T.keys("=in")
  eq(start_of(s.verse, 67), 5.75, "=: 2.2.75, the nearest line")
  T.keys("u")
  eq(start_of(s.verse, 67), 5.65, "one u undoes =")
end)

test(
  "roll grid: Alt-l puts the end of a note on the next line, and > moves a selection by steps with its offset",
  function()
    local s = song()
    open()
    T.keys("20lw")
    T.keys("<A-l>")
    local n
    for _, note in ipairs(s.verse:notes()) do
      if note.pitch == 67 then n = note end
    end
    eq(n.start + n.length, 6.0, "Alt-l: the end goes from 5.9 to the next line, 6")
    T.keys("<A-h>")
    for _, note in ipairs(s.verse:notes()) do
      if note.pitch == 67 then n = note end
    end
    eq(n.start + n.length, 5.75, "Alt-h: the end goes to the line before")
    T.keys(">in")
    eq(start_of(s.verse, 67), 5.65, ">: one step later, the offset kept")
  end
)

test("roll grid: 999l then 999h on a triplet grid with swing comes back to the same tick, each tick whole", function()
  T.start()
  paw.opt.note_grid, paw.opt.swing = "1/8t", 60
  T.fixture("part Long\n clip long 0+400\n  60 0+1\n  cursor 60@0")
  T.keys("999l")
  local far = roll.tick
  eq(far > 300 * TPQ and far == math.floor(far), true, "999l: far on, on a whole tick")
  T.keys("999h")
  eq(roll.tick, 0, "999h: back at the start")
  local whole = true
  for _ = 1, 12 do
    T.keys("l")
    whole = whole and roll.tick == math.floor(roll.tick)
  end
  eq(whole, true, "each step is a whole tick")
end)

test("roll grid: j and k keep the tick, and a clamp at the clip's end keeps the wanted tick", function()
  local s = song()
  open()
  T.keys("20lw")
  T.keys("j")
  eq(roll.tick, paw.timegrid.tick(G4_AT), "j keeps the tick off the grid")
  eq(roll.pitch, 66, "a semitone down")
  T.keys("2k")
  eq(roll.tick, paw.timegrid.tick(G4_AT), "k keeps it too")
  T.keys("$l")
  eq(roll.tick, 16 * TPQ, "l at the end of the clip: the cursor stays at the end")
  T.keys("j")
  eq(roll.tick, 16 * TPQ, "j: still the end")
  s.verse.length = 20
  T.keys("k")
  eq(roll.tick, paw.timegrid.tick(16.25), "with room, k goes to the tick that l asked for")
end)

test(
  "roll grid: off the grid the cursor is one column, the header gives 2.2.40 and the status line the offset",
  function()
    song()
    open()
    T.keys("20lw")
    T.settle()
    T.expect_screen("offgrid-80", 80, 24)
    local wide = T.screen(120, 30)
    eq(wide:find("G4  2.2.40", 1, true) ~= nil, true, "the header: the pitch and the exact place")
    eq(wide:find("grid 1/16 · +.15", 1, true) ~= nil, true, "the status line: the grid and the offset")
  end
)

test("roll grid: after l the cursor is a block on the next line and the note stays", function()
  local s = song()
  open()
  T.keys("20lwl")
  T.settle()
  T.expect_screen("offgrid-after-l-80", 80, 24)
  eq(start_of(s.verse, 67), G4_AT, "l moves only the cursor")
  local wide = T.screen(120, 30)
  eq(wide:find("G4  2.2.50", 1, true) ~= nil, true, "the header: on the line")
  eq(wide:find("+.", 1, true) == nil, true, "no offset on the line")
end)

test("roll grid: a note that starts in the second half of its cell starts with a half block", function()
  song()
  open()
  T.keys("20lw")
  for _, case in ipairs({ { 4, "▐" }, { 2, "▐" }, { 8, "▏" } }) do
    paw.opt.note_zoom = case[1]
    local x = column_of(G4_AT)
    eq(row_named("G4")[x + 1], case[2], case[1] .. " columns a beat: the mark at the G4's start")
  end
end)

test("roll grid: K gives the time in bars, the offset from the grid and the length as a note value", function()
  song()
  open()
  T.keys("20lw")
  T.keys("K")
  local text = T.hover_text()
  eq(text:find("starts at 2.2.40, +.15 beat after 2.2.25", 1, true) ~= nil, true, "the start and its offset")
  eq(text:find("1/8 note, 0.5 beats long, velocity 64", 1, true) ~= nil, true, "the length and the velocity")
  T.keys("<Esc>0wK")
  text = T.hover_text()
  eq(text:find("on the grid", 1, true) ~= nil, true, "a note on a line")
end)

test(
  "roll grid: the velocity bar and a controller point are in the column of their note's start, at three zooms",
  function()
    local s = song()
    s.verse:set_controls({ { start = G4_AT, type = "bend", value = 0.5 } })
    open()
    local strip_view = require("paw.views.pianoroll_strip")
    strip_view.show("bend")
    T.after(function() strip_view.show(nil) end)
    T.keys("20lw")
    for _, zoom in ipairs({ 2, 4, 8 }) do
      paw.opt.note_zoom = zoom
      roll.scroll = 0
      local x = column_of(G4_AT)
      eq(above_status(4)[x + 1], "▆", zoom .. " columns a beat: the bend point starts in the G4's column")
      eq(above_status(4)[x], " ", zoom .. " columns a beat: and not before it")
    end
    strip_view.show(nil)
    for _, zoom in ipairs({ 2, 4, 8 }) do
      paw.opt.note_zoom = zoom
      roll.scroll = 0
      local x = column_of(G4_AT)
      eq(above_status(1)[x + 1] ~= " ", true, zoom .. " columns a beat: the G4's velocity bar is in its column")
      eq(above_status(1)[x], " ", zoom .. " columns a beat: and no bar before it")
    end
  end
)

test(
  "roll grid: 5w with only two notes after the cursor stops on the last note",
  function()
    T.check_keys(
      "part T\n clip a 0+4\n 60 0+0.5\n 62 1+0.5\n 64 2+0.5\n cursor 60@0",
      "5w",
      "part T\n clip a 0+4\n 60 0+0.5\n 62 1+0.5\n 64 2+0.5\n cursor 64@2",
      "5w goes as far as the notes go"
    )
  end
)
