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

--- The song of the design: Keys (the verse with a modulation that rises,
--- and a second verse that starts off the grid at 16.3125) and Bass. A grid of 1/16 and four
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
  verse:set_controls({
    { start = 0, type = "cc", number = 1, value = 0.1 },
    { start = 4, type = "cc", number = 1, value = 0.35 },
    { start = 8, type = "cc", number = 1, value = 0.6 },
    { start = 12, type = "cc", number = 1, value = 0.85 },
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

--- Open the roll on the clip under the arrange cursor with `Enter`, in
--- the arrange view's window.
local function open()
  T.keys("<CR>")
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

test("roll search: /g4 finds the note, and /d2 with no D2 goes to the row of D2 at the beat of the cursor", function()
  song()
  open()
  T.keys("/g4<CR>")
  eq({ roll.pitch, roll.tick }, { 67, paw.timegrid.tick(G4_AT) }, "/g4 goes to the G4")
  T.keys("/d2<CR>")
  eq({ roll.pitch, roll.tick }, { 38, paw.timegrid.tick(G4_AT) }, "/d2 goes to the row of D2 and keeps the beat")
  eq(api.message_shown().text, "no note is D2: the cursor goes to its row", "and says so")
  T.keys("/^g4$<CR>")
  eq({ roll.pitch, roll.tick }, { 67, paw.timegrid.tick(G4_AT) }, "/^g4$ finds the G4")
  T.keys("/^d2$<CR>")
  eq(roll.pitch, 38, "/^d2$ goes to the row of D2, as /d2 does")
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
  eq(roll.tick, paw.timegrid.tick(5.75), "e: the last cell of the G4, the line before its end")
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

local model_keys = dofile("tests/tools/model_keys.lua")(T)

test("roll grid: 200 keys from a fixed seed: each motion keeps the notes, each edit is one undo step", function()
  local s
  model_keys({
    what = "the piano roll",
    seed = 7,
    open = function()
      s = song()
      open()
    end,
    state = function()
      local out = {}
      for _, n in ipairs(s.verse:notes()) do
        out[#out + 1] = string.format("%d@%.17g+%.17g:%d", n.pitch, n.start, n.length, n.velocity)
      end
      table.sort(out)
      return table.concat(out, " ")
    end,
    motions = { "h", "l", "j", "k", "w", "b", "e", "0", "$", "5l", "3j", "7k" },
    changes = { "x", "+", "-", "L", "H", "<A-l>", "<A-h>", ">in", "<lt>in", "=in", "<CR>" },
  })
end)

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

test(
  "roll grid: off the grid the cursor is one column, the header gives 2.2.40 and the status line the offset",
  function()
    song()
    open()
    T.keys("20lw")
    T.settle()
    T.expect_screen("offgrid-80", 80, 24)
    local wide = T.screen(120, 30)
    eq(
      wide:find("G4 2.2.40 v64 · 1/16", 1, true) ~= nil,
      true,
      "the header: the pitch, the place, the velocity, the grid"
    )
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
  eq(wide:find("G4 2.2.50 v64", 1, true) ~= nil, true, "the header: on the line")
  eq(wide:find("+.", 1, true) == nil, true, "no offset on the line")
end)

test("roll grid: a note that starts in the second half of its cell starts with a half block", function()
  song()
  open()
  T.keys("20lw")
  for _, case in ipairs({ { 4, "▐" }, { 2, "▐" }, { 8, "▏" } }) do
    roll:set_note_zoom(case[1])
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
    local lanes = roll:lanes(roll:clip())
    lanes.list, lanes.custom = { { kind = "bend" } }, true
    T.keys("20lw")
    for _, zoom in ipairs({ 2, 4, 8 }) do
      roll:set_note_zoom(zoom)
      roll.scroll = 0
      local x = column_of(G4_AT)
      eq(above_status(4)[x + 1], "▆", zoom .. " columns a beat: the bend point starts in the G4's column")
      eq(above_status(4)[x], " ", zoom .. " columns a beat: and not before it")
    end
    lanes.list = { { kind = "velocity" } }
    for _, zoom in ipairs({ 2, 4, 8 }) do
      roll:set_note_zoom(zoom)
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

--- The mode of the folds of the roll's window, nil when every row shows.
local function folds()
  local win = paw.vzoom.window("pianoroll")
  local f = win and require("paw.roll_window").folds(win)
  return f and f.mode
end

test(
  "roll frame: Enter opens the roll in the arrange view's window, Ctrl-^ gives back its cursor and scroll",
  function()
    local s = song()
    local arrange = paw.ui.views:get("arrange")
    paw.cursor.set_beat(8)
    T.screen(80, 24)
    arrange.scroll = 4
    T.screen(80, 24)
    T.keys("<CR>")
    eq(paw.ui.focused, "pianoroll", "the roll has the keys")
    eq(#paw.layout.focusable_windows(), 1, "in the same window: no split")
    eq(roll:clip().id, s.verse.id, "on the clip under the cursor")
    T.keys("<C-^>")
    T.screen(80, 24)
    eq(paw.ui.focused, "arrange", "Ctrl-^ shows the arrange view again")
    eq(#paw.layout.focusable_windows(), 1, "still one window")
    eq(paw.cursor.tick, 8 * TPQ, "the cursor of the arrange view is where it was")
    eq(arrange.scroll, 4, "and its scroll")
  end
)

--- The views of the tab's windows, and the one with the keys.
local function shown()
  local out = {}
  for _, w in ipairs(paw.layout.focusable_windows()) do
    out[#out + 1] = w.view
  end
  return table.concat(out, " ") .. " · " .. tostring(paw.ui.focused)
end

test(
  "roll frame: after Enter and Ctrl-^ twice, Ctrl-w p still leaves the roll, and Ctrl-w p in the arrange view stays",
  function()
    song()
    open()
    T.keys("<C-^>")
    eq(shown(), "arrange · arrange", "Ctrl-^ shows the arrange view")
    T.keys("<C-w>p")
    eq(shown(), "arrange · arrange", "Ctrl-w p in the arrange view does not open the roll")
    T.keys("<C-^>")
    eq(shown(), "pianoroll · pianoroll", "Ctrl-^ again: the roll")
    T.keys("<C-w>p")
    eq(shown(), "arrange · arrange", "Ctrl-w p leaves it")
  end
)

test("roll frame: Ctrl-w c, :q and :view.close on the only window leave the roll for the arrange view", function()
  song()
  for _, keys in ipairs({ "<C-w>c", ":q<CR>", ":view.close<CR>" }) do
    open()
    T.keys("<C-^><C-^>")
    eq(shown(), "pianoroll · pianoroll", keys .. ": in the roll after Ctrl-^ twice")
    T.keys(keys)
    eq(shown(), "arrange · arrange", keys .. " leaves it")
  end
end)

test(
  "roll frame: <leader>vp hides the roll that opened in place, and with editor_open split leaves the arrange view",
  function()
    song()
    open()
    T.keys("<leader>vp")
    eq(shown(), "arrange · arrange", "<leader>vp: the arrange view again")
    paw.opt.editor_open = "split"
    open()
    eq(shown(), "arrange pianoroll · pianoroll", "split: the roll under the arrange view")
    T.keys("<C-w>p")
    eq(shown(), "arrange pianoroll · arrange", "Ctrl-w p goes to the arrange view, and the roll stays")
  end
)

test("roll frame: a note added in a folded run of rows shows its row", function()
  local s = song()
  open()
  T.keys("zM")
  T.screen(80, 24)
  eq(roll.geometry.map.rows.list[roll.geometry.map.rows.index[60]].count > 1, true, "C4 is in a gap row")
  s.verse:add_note({ pitch = 60, start = 8, length = 1, velocity = 90 })
  T.screen(80, 24)
  eq(roll.geometry.map.rows.list[roll.geometry.map.rows.index[60]].count, 1, "C4 has a row of its own")
end)

test(
  "roll grid: with the grid auto, l and :quantize step by the grid of the window's fitted zoom, not the option's",
  function()
    local s = song()
    paw.opt.note_zoom, paw.opt.note_grid = 16, "auto"
    open()
    T.screen(80, 24)
    eq(roll:note_zoom(), 4, "fitted at four columns a beat, the option at sixteen")
    local function first_line(zoom)
      local g = paw.timegrid.window({ note = true, bare = true, zoom = zoom })
      return paw.timegrid.beat(g:ceil(1))
    end
    local step = first_line(4)
    eq(step > first_line(16), true, "the grid on screen is wider than the option's")
    eq(paw.editor.step(), step, "the step of the note grid is the window's")
    T.keys("0l")
    eq(roll:beat(), step, "l steps by the grid on screen")
    s.verse:add_note({ pitch = 60, start = 0.6 * step, length = step, velocity = 90 })
    T.keys(":quantize<CR>")
    eq(start_of(s.verse, 60), step, "quantize puts the note on the grid on screen")
  end
)

test("roll frame: the roll opens fitted to the clip, and zx fits again", function()
  song()
  paw.opt.note_zoom = 16
  open()
  T.screen(80, 24)
  eq(folds(), "fit", "fitted at open")
  eq(roll:note_zoom(), 4, "sixteen beats in the window: four columns a beat")
  eq(paw.opt.note_zoom, 16, "the option stays as the user set it")
  T.keys("zR")
  T.screen(80, 24)
  eq(folds(), nil, "zR opens every row")
  T.keys("zx")
  T.screen(80, 24)
  eq(folds(), "fit", "zx fits again")
  T.keys("<C-^>")
  paw.cursor.set_beat(17)
  T.keys("<CR>")
  T.screen(80, 24)
  eq(roll:clip().name, "verse 2", "the short clip")
  eq(roll:note_zoom(), 16, "four beats: the fit zooms in")
end)

--- A part Keys with one clip of 8 beats, `notes_of_clip` in it, and the
--- roll open on it.
local function one_clip(notes_of_clip)
  T.start()
  local part = paw.add_part({ name = "Keys" })
  local clip = part:add_clip({ name = "blank", start = 0, length = 8, notes = notes_of_clip })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  open()
  T.screen(80, 24)
  return clip
end

test("roll frame: zM in an empty clip says that it has no notes, and j still moves a row", function()
  one_clip({})
  T.keys("zM")
  eq(paw.ui.message.text, "zM hides the empty rows, and this clip has no notes", "zM says why it does nothing")
  T.keys("j")
  T.screen(80, 24)
  eq(roll.pitch, 59, "j moves a row down from C4")
end)

test("roll frame: after zM and a delete of every note, j, k and Enter work on the rows that show", function()
  one_clip(notes({ { 64, 0, 1, 90 }, { 67, 0, 1, 90 } }))
  T.keys("zMxkx")
  T.screen(80, 24)
  eq(#roll:clip():notes(), 0, "x deleted both notes")
  T.keys("jk")
  T.screen(80, 24)
  eq(roll.geometry.map.rows.index[roll.pitch] ~= nil, true, "the cursor is on a row that shows")
  T.keys("<CR>")
  T.screen(80, 24)
  eq(#roll:clip():notes(), 1, "Enter draws a note at the cursor")
end)

test("roll frame: za on a run of two empty rows does not fold it, and says that a run needs three", function()
  one_clip(notes({ { 64, 0, 1, 90 }, { 61, 1, 1, 90 } }))
  T.keys("zR")
  roll:set(62)
  T.keys("za")
  eq(paw.ui.message.text, "za folds a run of 3 empty rows or more, and this run has 2", "za says why not")
  eq(folds(), nil, "every row still shows")
end)

test("roll frame: zx brings the fitted clip back on screen after a scroll", function()
  one_clip(notes({ { 64, 0, 1, 90 } }))
  roll.scroll = 40
  T.keys("zx")
  T.screen(80, 24)
  eq(roll.scroll, 0, "the clip starts at the left edge")
end)

test("roll frame: :roll.rulerrows sets the rows of the ruler of one window, and no names give them back", function()
  song()
  open()
  T.screen(80, 24)
  local head = roll.geometry.head
  T.keys(":roll.rulerrows bars chords<CR>")
  T.screen(80, 24)
  eq(paw.ui.message.text, "the ruler of this window shows bars, chords", "it says what the ruler shows")
  eq(roll.geometry.head, head + 1, "a row more in the ruler")
  T.keys(":roll.rulerrows<CR>")
  T.screen(80, 24)
  eq(roll.geometry.head, head, "the rows for its height again")
  T.keys(":roll.rulerrows bars nothing<CR>")
  eq(paw.ui.message.text, "the ruler has no row `nothing`", "a name that is not a row")
end)

test("roll frame: zM zR za zK fold the rows of the window, never an undo step, and say what they did", function()
  song()
  open()
  T.screen(80, 24)
  local edits = api.project_get().edits
  T.keys("zM")
  eq(folds(), "zM", "zM hides the empty rows")
  eq(paw.ui.message.text, "hid every empty row", "zM says so")
  eq(T.screen(80, 24):find("zM", 1, true) ~= nil, true, "the header names the fold")
  T.keys("zR")
  eq(folds(), nil, "zR opens them")
  roll:set(48)
  T.keys("12k")
  eq(roll.pitch, 60, "on C4, in the run of empty rows between G3 and G4")
  T.keys("za")
  eq(paw.ui.message.text, "folded 11 empty rows", "za folds the run at the cursor")
  T.keys("za")
  eq(paw.ui.message.text, "opened 11 rows", "za again opens it")
  T.keys("zK")
  eq(folds(), "zK", "zK shows the rows of the key")
  eq(api.project_get().edits, edits, "no edit of the project: no undo step")
end)

test("roll frame: the folds are the window's, and the project's screen keeps them", function()
  song()
  open()
  T.keys("zM")
  local path = T.scratch .. "/roll-folds"
  T.keys(":w " .. path .. "<CR>")
  T.keys("zR")
  T.keys(":e " .. path .. "<CR>")
  eq(folds(), "zM", "the fold comes back with the project")
end)

test("roll frame: \\T shows the row of tools in the terminal, and again hides it", function()
  song()
  open()
  T.screen(80, 24)
  local head = roll.geometry.head
  T.keys("<localleader>T")
  T.screen(80, 24)
  eq(roll.geometry.head, head + 1, "a row more over the grid")
  T.keys("<localleader>T")
  T.screen(80, 24)
  eq(roll.geometry.head, head, "and gone again")
end)

test("roll frame: a message of the roll goes at the next key", function()
  song()
  open()
  T.keys("z+")
  eq(paw.ui.message.text, "piano roll: 2 rows per key", "z+ says what it did")
  T.keys("l")
  eq(paw.ui.message, nil, "the next key takes it away")
end)

test("roll frame: the screens of the roll at 80 by 24 and 120 by 40, in visual mode, empty and small", function()
  song()
  open()
  T.expect_screen("open-80", 80, 24)
  T.expect_screen("open-120", 120, 40)
  T.keys("v8l")
  T.expect_screen("visual-80", 80, 24)
  T.keys("<Esc><C-w>v<C-w>s<C-w>s")
  T.expect_screen("small-40", 80, 24)
  T.start()
  local part = paw.add_part({ name = "Keys" })
  part:add_clip({ name = "blank", start = 0, length = 8 })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  open()
  T.expect_screen("empty-80", 80, 24)
end)

test(
  "roll lanes: a new window shows the velocity and each controller the clip has, a short one the first lane",
  function()
    song()
    open()
    eq(T.lanes_text(roll), "velocity cc1", "the velocities, and the modulation of the verse")
    T.screen(120, 40)
    eq(#roll.geometry.lanes, 2, "a tall window shows both")
    T.screen(80, 24)
    eq(#roll.geometry.lanes, 1, "a short one the first")
    T.keys("<C-w>j<C-w>j")
    T.screen(80, 24)
    eq(roll.geometry.lanes[1].lane.kind .. roll.geometry.lanes[1].index, "cc2", "and the lane with the keys")
  end
)

test(
  "roll lanes: Ctrl-w j and Ctrl-w k move the focus through the lanes, j and k in them, the window below after the last",
  function()
    song()
    T.keys("<C-w>s<C-w>k")
    open()
    T.keys("<C-w>j")
    eq(T.lanes_text(roll), ">velocity cc1", "Ctrl-w j: the first lane")
    eq(paw.ui.message.text, "lane Velocity", "and it says so")
    T.keys("j")
    eq(T.lanes_text(roll), "velocity >cc1", "j: the lane below")
    T.keys("k")
    eq(T.lanes_text(roll), ">velocity cc1", "k: the lane above")
    T.keys("k")
    eq(T.lanes_text(roll), "velocity cc1", "k on the first lane: the notes")
    T.keys("2<C-w>j<C-w>k")
    eq(T.lanes_text(roll), ">velocity cc1", "Ctrl-w k: the lane above")
    T.keys("<C-w>k")
    eq(T.lanes_text(roll), "velocity cc1", "and the notes")
    T.keys("<C-w>j<C-w>j")
    eq(T.lanes_text(roll), "velocity >cc1", "the last lane")
    T.keys("<C-w>j")
    eq(paw.ui.focused, "arrange", "after the last lane, the window below")
  end
)

test("roll lanes: h and l in the velocity lane go note by note, far away and past a long note too", function()
  T.start()
  paw.opt.note_grid, paw.opt.note_zoom = "1/16", 4
  local part = paw.add_part({ name = "Keys" })
  part:add_clip({
    name = "far",
    start = 0,
    length = 100,
    notes = notes({
      { 60, 0, 1, 90 },
      { 64, 0, 1, 90 },
      { 67, 1, 1, 90 },
      { 72, 50, 1, 90 },
      { 48, 52, 40, 90 },
      { 70, 54, 1, 90 },
      { 60, 95, 1, 90 },
    }),
  })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  open()
  roll:set(60, 0)
  T.keys("<C-w>j")
  local function here() return roll.pitch .. "@" .. roll:beat() end
  local steps = {
    { "l", "64@0", "the next note of the chord" },
    { "l", "67@1", "the next note" },
    { "l", "72@50", "a note 49 beats on" },
    { "l", "48@52", "the long note" },
    { "l", "70@54", "the note after the long note in order" },
    { "l", "60@95", "a note 41 beats on" },
    { "h", "70@54", "back" },
    { "2h", "72@50", "two notes back" },
    { "3h", "60@0", "three notes back, across the gap" },
    { "h", "60@0", "no note before the first" },
    { function() roll:set(48, 90) end, "48@90", "the cursor deep in the long note" },
    { "l", "70@54", "the note after the long note in order" },
  }
  for _, step in ipairs(steps) do
    if type(step[1]) == "function" then
      step[1]()
    else
      T.keys(step[1])
    end
    eq(here(), step[2], step[3])
  end
end)

test("roll lanes: a split shows the lanes of its window, and each keeps its own focus", function()
  song()
  open()
  T.keys("<C-w>j<C-w>s")
  eq(T.lanes_text(roll), ">velocity cc1", "the new window has the same lanes")
  T.keys("j")
  eq(T.lanes_text(roll), "velocity >cc1", "j moves the focus in it")
  T.keys("<C-w>p")
  eq(T.lanes_text(roll), ">velocity cc1", "and not in the other window")
end)

test("roll lanes: \\l adds a lane by its name or number and removes it, and lists every kind of lane", function()
  song()
  open()
  local labels = {}
  for _, lane in ipairs(paw.editor.lanes.choices()) do
    labels[#labels + 1] = paw.editor.lanes.label(lane)
  end
  local all = table.concat(labels, "|")
  for _, want in ipairs({
    "Velocity",
    "CC 0 Bank select",
    "CC 74 Cutoff",
    "CC 127 Poly",
    "Pitch bend",
    "Channel pressure",
    "Program",
    "Takes",
    "Pitch bend of the note",
    "Pressure of the note",
    "CC 74 of the note",
    "Note line",
  }) do
    eq(all:find(want, 1, true) ~= nil, true, "the picker lists " .. want)
  end
  eq(
    #labels,
    128 + 5 + 2 + 128 + 1,
    "velocity, 128 controllers, bend, pressure, program, takes; the note's bend, pressure, 128 controllers and line"
  )
  T.keys("\\lcutoff<CR>")
  eq(T.lanes_text(roll), "velocity cc1 >cc74", "the lane of CC 74 at the end, with the keys")
  eq(paw.ui.message.text, "lane added: CC 74 Cutoff", "it says so")
  T.keys("\\lcc74<CR>")
  eq(T.lanes_text(roll), "velocity >cc1", "chosen again, it goes")
  T.keys("u")
  eq(T.lanes_text(roll), "velocity >cc1", "the set of lanes is no undo step")
end)

test(
  "roll lanes: in a controller's lane the keys of the curve editor add, raise and remove a point at the roll's time",
  function()
    local s = song()
    open()
    T.keys("8l<C-w>j<C-w>j")
    eq(
      roll:curve_window().uri,
      paw.address.clip(s.verse.id) .. "/control/cc/1",
      "the lane gives the curve editor its curve"
    )
    eq(roll:curve_window().state.tick, 2 * TPQ, "at the roll's cursor, eight sixteenths on")
    T.keys("o")
    local function moves()
      local out = {}
      for _, q in ipairs(paw.curves.target(roll:curve_window().uri).points()) do
        out[#out + 1] = string.format("%g:%d", q.beat, math.floor(q.value * 127 + 0.5))
      end
      return table.concat(out, " ")
    end
    local at_cursor = moves():match("2:%d+")
    eq(at_cursor, "2:13", "o adds a point at the cursor, at the value of the curve there")
    T.keys("5+")
    eq(moves():match("2:%d+"), "2:18", "5+ raises it five steps")
    T.keys("uu")
    eq(moves(), "0:13 4:44 8:76 12:108", "one u for each")
    T.keys("8l")
    eq(roll:curve_window().state.tick, 4 * TPQ, "l moves the roll's cursor a step of its grid")
    T.keys("x")
    eq(moves(), "0:13 8:76 12:108", "x removes the point at the cursor")
    T.keys("u")
    eq(moves(), "0:13 4:44 8:76 12:108", "one u puts back what x took")
    T.keys("w")
    eq(roll:curve_window().state.tick, 8 * TPQ, "w goes to the next point")
    eq(roll:beat(), 8, "and the roll's cursor with it")
  end
)

test("roll lanes: i in a controller's lane draws the curve, and Esc writes it as one undo step", function()
  local s = song()
  open()
  T.keys("<C-w>j<C-w>j")
  local function points() return #paw.curves.target(roll:curve_window().uri).points() end
  local before = #s.verse:controls()
  T.keys("ill<Esc>")
  eq(points() > 4, true, "the drawing adds points")
  T.keys("u")
  eq(#s.verse:controls(), before, "one u takes the drawing back")
  eq(paw.ui.focused, "pianoroll", "the roll keeps the keys")
end)

test("roll lanes: gC focuses the lane of the controller at the cursor or adds it, Ctrl-w f opens its curve", function()
  local s = song()
  s.verse:set_controls({ { start = 0, type = "bend", value = 0.25 } })
  open()
  eq(T.lanes_text(roll), "velocity bend", "the lanes of the clip")
  T.keys("gC")
  eq(T.lanes_text(roll), "velocity >bend", "gC: the lane of the pitch wheel at the cursor")
  T.keys("<C-w>k<C-w>k")
  s.verse:set_controls({})
  T.keys("gC")
  eq(T.lanes_text(roll), "velocity bend >cc1", "with no controller at the cursor, modulation, added")
  eq(paw.ui.message.text, "lane added: CC 1 Modulation", "it says so")
  T.keys("<C-w>f")
  eq(paw.layout.current().view, "curve", "Ctrl-w f: the curve in a window of its own")
  eq(paw.buf.current().name, paw.address.clip(s.verse.id) .. "/control/cc/1", "the lane's curve")
end)

test("roll lanes: the set of lanes and their heights are window state, kept in the screen and never undone", function()
  song()
  open()
  T.screen(120, 40)
  T.keys("<C-w>j<C-w>jz+z+")
  eq(paw.ui.message.text, "lane CC 1 Modulation: 7 rows", "z+ makes the lane taller")
  T.screen(120, 40)
  eq(roll.geometry.lanes[2].rows, 7, "and it draws so")
  T.keys("u")
  eq(roll:lanes(roll:clip()).list[2].height, 7, "no undo step")
  local saved = paw.layout.capture(true)
  local node
  local function find(n)
    if type(n) ~= "table" then return end
    if n.lanes then node = n end
    for _, child in ipairs(n.children or n) do
      find(child)
    end
    for _, tab in ipairs(n.tabs or {}) do
      find(tab.layout)
    end
  end
  find(saved)
  eq(node ~= nil and node.lanes.list[2].height, 7, "the screen keeps the lanes and their heights")
  eq(node.lanes.custom, true, "as changed by the user")
end)

test(
  "roll lanes: the velocity lane steps through each note of a chord, K lists the chord, + plays one note harder",
  function()
    local s = song()
    open()
    T.keys("<C-w>j")
    T.keys("l")
    eq(roll.pitch, 52, "l: the next note of the chord, E3")
    T.keys("K")
    local text = T.hover_text()
    eq(text:find("E3 plays at 78 of 127", 1, true) ~= nil, true, "K names the note and how hard it plays:\n" .. text)
    eq(text:find("a chord of 4 notes", 1, true) ~= nil, true, "and its chord:\n" .. text)
    T.keys("<Esc>3+")
    local function velocity(pitch, start)
      for _, n in ipairs(s.verse:notes()) do
        if n.pitch == pitch and n.start == start then return n.velocity end
      end
    end
    eq(velocity(52, 0), 81, "3+ plays it 3 harder")
    eq(velocity(48, 0), 80, "and not the others of the chord")
    T.keys("u")
    eq(velocity(52, 0), 78, "one u puts it back")
    T.keys("w")
    eq(roll:beat(), 0.5, "w: the note that starts next")
  end
)

test("roll lanes: the screen of two lanes with the keys in the second", function()
  song()
  open()
  T.keys("<C-w>j<C-w>j")
  T.expect_screen("lanes-120", 120, 40)
end)

test(
  "roll lanes: a selection of the notes stays when the velocity lane takes the keys, and + plays each chosen note harder",
  function()
    local s = song()
    open()
    T.keys("v<C-w>j3+")
    local out = {}
    for _, n in ipairs(s.verse:notes({ from = 0, to = 0.01 })) do
      out[#out + 1] = n.pitch .. ":" .. n.velocity
    end
    table.sort(out)
    eq(table.concat(out, " "), "48:83 52:81 55:79 72:115", "3+ on each chosen note")
    T.keys("u")
    eq(s.verse:notes({ from = 0, to = 0.01 })[1].velocity, 80, "one u puts them back")
  end
)

--- The values of the modulation of `clip` in steps of 127, at each beat
--- of the clip that has a point.
local function modulation(clip)
  local out = {}
  for _, q in ipairs(paw.curves.target(paw.address.clip(clip.id) .. "/control/cc/1").points()) do
    out[#out + 1] = string.format("%g:%d", q.beat - clip.start, math.floor(q.value * 127 + 0.5))
  end
  return table.concat(out, " ")
end

--- The song with a modulation in the second verse, which starts at
--- 16.3125, and the roll open on it.
local function second_verse()
  local s = song()
  s.verse2:set_controls({
    { start = 0, type = "cc", number = 1, value = 20 / 127 },
    { start = 1, type = "cc", number = 1, value = 20 / 127 },
    { start = 2, type = "cc", number = 1, value = 20 / 127 },
    { start = 3, type = "cc", number = 1, value = 20 / 127 },
  })
  api.undo_checkpoint()
  paw.cursor.set_beat(17)
  open()
  eq(roll:clip().id, s.verse2.id, "the roll shows the second verse")
  return s
end

test(
  "roll lanes: on a clip that starts off beat 0, a selection made on the notes and ended in a lane chooses the points of its own beats",
  function()
    local s = second_verse()
    T.keys("w")
    eq(roll:beat(), 1, "on the note at beat 1 of the clip")
    T.keys("v<C-w>j<C-w>j+")
    eq(modulation(s.verse2), "0:20 1:21 2:20 3:20", "+ raises only the point at beat 1")
    T.keys("u")
    eq(modulation(s.verse2), "0:20 1:20 2:20 3:20", "one u puts it back")
  end
)

test(
  "roll lanes: on a clip that starts off beat 0, the marks of a selection that ends in a lane are in beats of the song",
  function()
    local s = second_verse()
    T.keys("wv<C-w>j<C-w>jw<Esc>")
    local marks = require("paw.keymap.marks")
    eq(marks.auto("<").beat, s.verse2.start + 1, "'< at the note where it started")
    eq(marks.auto(">").beat, s.verse2.start + 2, "'> at the point where it ended")
  end
)

test("roll lanes: on a clip that starts off beat 0, > in a lane moves the point at the cursor and no other", function()
  local s = second_verse()
  T.keys("<C-w>j<C-w>jw")
  eq(roll:beat(), 1, "w goes to the point at beat 1 of the clip")
  T.keys("v>")
  eq(modulation(s.verse2), "0:20 1.25:20 2:20 3:20", "> moves the point at beat 1 a step later")
end)

test(
  "roll lanes: a count of Ctrl-w j past the last lane stops on it, and a lane that cannot show gives the keys back to the notes",
  function()
    song()
    open()
    T.keys("3<C-w>j")
    eq(T.lanes_text(roll), "velocity >cc1", "3 Ctrl-w j with two lanes: the last lane")
    eq(paw.ui.focused, "pianoroll", "in the roll")
    T.keys("<C-w>s<C-w>s")
    T.screen(120, 40)
    eq(roll.geometry ~= nil and #roll.geometry.lanes, 0, "a window under 16 rows shows no lane")
    eq(T.lanes_text(roll), "velocity cc1", "and the keys are on the notes")
  end
)

test("roll lanes: in visual mode the velocity lane names the range of the chosen notes", function()
  song()
  open()
  T.keys("v4l")
  local text = T.screen(120, 40)
  eq(text:find("v76-112", 1, true) ~= nil, true, "the range of the chord and the melody:\n" .. text)
end)

test("roll lanes: the lanes of a window come back when the screen is saved and opened", function()
  song()
  open()
  T.keys("\\lcutoff<CR>")
  T.screen()
  T.keys("z-")
  local saved = paw.layout.capture(true)
  paw.layout.restore(saved)
  T.settle()
  local win = paw.vzoom.window("pianoroll")
  local list = {}
  for i, lane in ipairs(win.lanes.list) do
    list[i] = lane.kind .. (lane.number or "") .. (lane.height and ("/" .. lane.height) or "")
  end
  eq(table.concat(list, " "), "velocity cc1 cc74/4", "the set and the heights")
  eq(win.lanes.custom, true, "as changed by the user")
  eq(win.lanes.focus, 0, "the keys on the notes")
end)

--- The roll and the event list side by side on "verse", the roll on the
--- left with the keys, both cursors on the E5 at 2.1.00.
local function second_editor()
  song()
  open()
  roll:set(76, 4)
  T.keys("<C-w>v<C-w>l<leader>veventlist<CR><C-w>h")
  T.settle()
end

test("second editor: the roll and the event list side by side, with one cursor, at 80 by 24 and 120 by 40", function()
  second_editor()
  eq(paw.ui.focused, "pianoroll", "the roll has the keys")
  local list = paw.ui.instance_of(paw.layout.find(paw.ui.layout, "eventlist"))
  eq(list.pitch .. " " .. list.tick, "76 " .. 4 * TPQ, "the list's cursor on the E5 at 2.1.00")
  T.expect_screen("second-editor-120", 120, 40)
  T.expect_screen("second-editor-80", 80, 24)
end)

local define_singer = dofile("tests/fixtures/stub_singer.lua")

--- The part Words with the clip Lyrics on its lane Notes, which the stub
--- singer `voice` reads and keeps in the lane Voice. The notes are
--- "ku mo ga na ri", the first an E5 at 2.1.00. With `absent`, the stub
--- is removed after the wires are made: the producer is not loaded.
local function singer_song(absent)
  T.start()
  paw.opt.note_grid, paw.opt.note_zoom = "1/16", 4
  local remove = define_singer()
  T.after(remove)
  local part = paw.add_part({ name = "Words" })
  local list =
    notes({ { 76, 4, 0.5, 90 }, { 74, 4.5, 0.5, 90 }, { 72, 5, 1, 90 }, { 74, 6, 0.5, 90 }, { 76, 6.5, 1.5, 90 } })
  for i, w in ipairs({ "ku", "mo", "ga", "na", "ri" }) do
    list[i].lyric = w
  end
  local clip = part:add_clip({ name = "Lyrics", start = 0, length = 8, notes = list })
  paw.flush()
  local applied = api.part_graph_apply(
    part.id,
    api.part_graph_text(part.id) .. 'producer voice #p1\n"Notes" -> #p1\n#p1 => "Voice"\n'
  )
  eq(applied.refused, false, "the singer applies: " .. applied.message)
  if absent then remove() end
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  open()
  roll:set(76, 4)
  T.settle()
  return part, clip
end

--- The lyrics of the notes of `clip`, in order of their start.
local function lyrics(clip)
  local list = clip:notes()
  table.sort(list, function(a, b) return a.start < b.start end)
  local out = {}
  for i, n in ipairs(list) do
    out[i] = n.lyric or "-"
  end
  return table.concat(out, " ")
end

--- The data that the notes of `clip` keep for the singer, of the note at `start`.
local function sung(clip, start)
  for _, n in ipairs(clip:notes()) do
    if n.start == start then return n.meta and n.meta.voice or {} end
  end
end

test(
  "singer: the roll names the singer and shows the lyrics, the phonemes and its fields, at 120 by 40 and 80 by 24",
  function()
    singer_song()
    T.expect_screen("singer-120", 120, 40)
    T.expect_screen("singer-80", 80, 24)
    local text = T.screen(120, 40)
    eq(text:find("Words › Lyrics · singer: voice", 1, true) ~= nil, true, "the header names the singer")
    eq(text:find("ku E5 2.1.00", 1, true) ~= nil, true, "the header says the lyric at the cursor")
    eq(text:find("ph k u (k 42 ms early)", 1, true) ~= nil, true, "the note line has the phonemes")
    eq(T.lanes_text(roll), "phonemes velocity note producer1 producer2", "the lanes of a sung clip")
  end
)

test("singer: \\w types the lyrics from the note at the cursor on, Tab goes on, as one undo step", function()
  local _, clip = singer_song()
  T.keys("\\wla<Tab>li<CR>")
  eq(lyrics(clip), "la li ga na ri", "two lyrics")
  eq(paw.ui.message.text, "2 lyrics typed", "it says how many")
  eq(roll:beat(), 4.5, "Tab took the cursor to the next note")
  T.keys("\\wa b c<CR>")
  eq(lyrics(clip), "la a b c ri", "words apart by spaces fill the notes in order from the cursor")
  T.keys("u")
  eq(lyrics(clip), "la li ga na ri", "one undo step takes the three words back")
  T.keys("u")
  eq(lyrics(clip), "ku mo ga na ri", "and one more the first two")
  T.keys("gg0w")
  eq(roll:beat(), 4, "on the first note")
  T.keys("\\wxx<Tab>yy<Esc>")
  eq(lyrics(clip), "xx mo ga na ri", "Esc drops the lyric being typed")
end)

test("singer: \\w keeps its note when another edit adds a note to the clip while the prompt is open", function()
  local _, clip = singer_song()
  T.keys("\\wla<Tab>")
  clip:edit_notes({ add = { { pitch = 60, start = 0, length = 1, velocity = 90 } } })
  api.undo_checkpoint()
  T.keys("li<CR>")
  eq(lyrics(clip), "- la li ga na ri", "the lyrics go to the notes of the prompt, not to the new note")
  T.keys("u")
  eq(lyrics(clip), "- la mo ga na ri", "the other edit closed the undo step: u takes back the lyric after it")
end)

test("singer: :note.set sets the lyric and the fields of the singer", function()
  local _, clip = singer_song()
  T.keys(":note.set lyric=sa gender=-20<CR>")
  eq(lyrics(clip), "sa mo ga na ri", "the lyric")
  eq(sung(clip, 4).gender, -20, "the gender")
  T.keys(":note.set gender=x<CR>")
  eq(paw.ui.message.text, "gender: gender is a number", "a bad value says why")
end)

test("singer: the phoneme row moves, types and gives back a phoneme with ]p [p + - c x", function()
  local _, clip = singer_song()
  T.keys("<C-w>j")
  eq(T.lanes_text(roll), ">phonemes velocity note producer1 producer2", "the phoneme row has the keys")
  T.keys("]p+")
  eq(paw.ui.message.text, "phoneme u +5 ms", "+ moves the vowel 5/480 of a beat later")
  eq(sung(clip, 4).phonemes[2].tick, paw.timegrid.TPQ / 96, "the note keeps it")
  T.keys("[p--")
  eq(paw.ui.message.text, "phoneme k -52 ms", "[p goes back, - moves the consonant earlier")
  T.keys("cg<CR>")
  eq(paw.ui.message.text, "phonemes ph g u (g 52 ms early, u 5 ms late)", "c types the phoneme")
  T.keys("x")
  eq(paw.ui.message.text, "phoneme k as voice sings it", "x gives back the producer's phoneme")
  T.keys("]px")
  eq(sung(clip, 4).phonemes, nil, "the note keeps nothing when it is as the producer sings it")
  T.keys("]p]p")
  eq(paw.ui.message, nil, "]p after the last phoneme of a note goes to the next note")
  eq(roll:beat(), 4.5, "on the note mo")
end)

test("singer: the note line switches the vibrato with ~ and steps the gender with +", function()
  local _, clip = singer_song()
  T.keys("<C-w>j<C-w>j<C-w>j")
  eq(T.lanes_text(roll), "phonemes velocity >note producer1 producer2", "the note line has the keys")
  T.keys("6l")
  eq(paw.ui.message.text, "field vib", "l goes to the vibrato")
  T.keys("~")
  eq(paw.ui.message.text, "vib on", "~ switches it on")
  eq(sung(clip, 4).vib.on, true, "the note keeps it")
  T.keys("l+")
  T.keys("+")
  eq(paw.ui.message.text, "gender 10", "+ steps the gender by 5")
  T.keys("u")
  eq(sung(clip, 4).gender, 5, "each step is an undo step")
end)

test("singer: gR sings the clip again into the lane of its store wire", function()
  local part = singer_song()
  T.keys("gR")
  eq(paw.ui.message.text, "voice sings Voice again", "it says what it does")
  T.settle()
  local voice
  for _, l in ipairs(paw.lanes.clip_lanes(part)) do
    if l.name == "Voice" then voice = l.id end
  end
  eq(#paw.lane_derive.clips(part.id, voice), 1, "the lane Voice has the sung clip")
end)

test("singer: an absent singer shows its data read-only, and K says why", function()
  local _, clip = singer_song(true)
  T.keys(":note.set lyric=ka<CR>")
  T.keys("<C-w>j+")
  eq(
    paw.ui.message.text,
    "absent: the producer voice is not loaded, and its data on the notes does not change",
    "a change is refused"
  )
  eq(lyrics(clip), "ka mo ga na ri", "the lyric is core data, and changes")
  T.keys("K")
  eq(T.screen(120, 40):find("absent: the producer voice", 1, true) ~= nil, true, "K says it is absent")
  eq(T.screen(120, 40):find("singer: voice, absent", 1, true) ~= nil, true, "the header says it")
  T.keys("gR")
  eq(
    paw.ui.message.text,
    "absent: the producer voice is not loaded, and its data on the notes does not change",
    "gR is refused"
  )
end)

local stack_looks = require("paw.views.pianoroll_stack")

--- The init.lua of an extension that defines the modifier kind `echo`:
--- each note at `from` or higher plays again `after` beats later, at 60 %
--- of its velocity.
local ECHO = [[
paw.kinds.define("modifier", "echo", {
  title = "Echo",
  main = "after",
  schema = {
    after = { type = "number", minimum = 0, maximum = 4, default = 0.5 },
    from = { type = "integer", minimum = 0, maximum = 127, default = 60 },
  },
  run = function(notes, params)
    local count = #notes.pitch
    notes.from = notes.from or {}
    for i = 1, count do
      notes.from[i] = notes.from[i] or i
    end
    for i = 1, count do
      if notes.pitch[i] >= params.from then
        local k = #notes.pitch + 1
        notes.start[k] = notes.start[i] + params.after
        notes.length[k] = notes.length[i]
        notes.pitch[k] = notes.pitch[i]
        notes.velocity[k] = math.max(1, math.floor(notes.velocity[i] * 0.6))
        notes.from[k] = notes.from[i]
      end
    end
    return notes
  end,
  short = function() return "echo" end,
  describe = function(params) return "echo " .. params.after .. " beats later" end,
})
]]

--- Load the extension of the kind `echo` from the scratch folder, and
--- unload it after the test.
local function echo_kind()
  local dir = T.scratch .. "/roll-stack/echo"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/init.lua", ECHO)
  T.after(function()
    paw.project.new()
    paw.ext.unload("echo")
  end)
  eq(paw.ext.load(dir).ok, true, "the extension of the kind echo loads")
end

--- The song of the design with the stack of the verse: a quantize to 1/8
--- and an echo of the melody. The roll is open on the verse.
local function stacked()
  echo_kind()
  local s = song()
  api.clip_set(s.verse.id, {
    modifiers = {
      { kind = "quantize", params = { grid = 0.5, strength = 1 } },
      { kind = "echo", params = { after = 0.5, from = 60 } },
    },
  })
  paw.flush()
  api.undo_checkpoint()
  T.settle()
  open()
  return s
end

--- The velocities and the pitches of the notes of a clip, as `76/104`.
local function stored(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[#out + 1] = n.pitch .. "/" .. n.velocity
  end
  return table.concat(out, " ")
end

test("roll stack: the ghosts of a quantize and an echo at 80 by 24 and 120 by 40", function()
  stacked()
  eq(stack_looks.look(roll), "notes+played", "a stack past the ink shows the notes and what plays")
  roll:set(76, 1.5)
  T.expect_screen("stack-80", 80, 24)
  T.expect_screen("stack-120", 120, 40)
end)

test("roll stack: \\m steps the looks, and the look played refuses each edit with the message", function()
  local s = stacked()
  roll:set(76, 1)
  local before = stored(s.verse)
  T.keys("\\m")
  eq(paw.ui.message.text, "look: what plays, not edited: \\m to edit the notes", "\\m says the look")
  eq(stack_looks.look(roll), "played", "the look played")
  local refusal = "the roll shows what plays: \\m to edit the notes"
  T.expect_error(refusal)
  for _, key in ipairs({ "+", "}", "dd", "x", "il<Esc>", "<C-w>j+" }) do
    paw.ui.message.text = ""
    T.keys(key)
    eq(stored(s.verse), before, key .. " changes no note")
    eq(paw.ui.message.text:find(refusal, 1, true) ~= nil, true, key .. " says why")
  end
  T.keys("<Esc><C-w>k\\m")
  eq(paw.ui.message.text, "look: the notes", "\\m again: the notes alone")
  T.keys("\\m")
  eq(paw.ui.message.text, "look: the notes, and what plays as ░", "and round to the notes and what plays")
  T.keys("+")
  eq(stored(s.verse) ~= before, true, "+ edits the notes again")
  T.keys("u")
  eq(stored(s.verse), before, "one u undoes it, and the looks were no undo step")
end)

test("roll stack: K on a ghost names the entry and its note, and K on the ink adds what it plays", function()
  stacked()
  roll:set(76, 1.5)
  T.screen()
  T.keys("K")
  local ghost = T.hover_text()
  eq(ghost:find("Plays  E5", 1, true) ~= nil, true, "K on a ghost: " .. ghost)
  eq(ghost:find("made by echo from E5 at 1.2.00", 1, true) ~= nil, true, "the entry and the source note")
  T.keys("<Esc>")
  roll:set(76, 1)
  T.keys("K")
  local ink = T.hover_text()
  eq(ink:find("Note  E5", 1, true) ~= nil, true, "K on the ink: " .. ink)
  eq(ink:find("plays E5 v96 at 1.2.00 and 1 more (echo)", 1, true) ~= nil, true, "and what it plays")
  T.keys("<Esc>")
  roll:set(67, 5.9)
  T.keys("K")
  local moved = T.hover_text()
  eq(moved:find("moved by quantize from G4 at 2.2.40", 1, true) ~= nil, true, "K on the moved G4: " .. moved)
end)

test("roll stack: a clip with only a transpose shows its notes as before, with no ghost and no legend", function()
  local s = song()
  api.clip_set(s.verse.id, { modifiers = { { kind = "transpose", params = { semitones = 2 } } } })
  paw.flush()
  open()
  eq(stack_looks.look(roll), "notes", "the ink holds the whole stack")
  local screen = T.screen(120, 40)
  eq(screen:find("░", 1, true), nil, "no ghost")
  eq(screen:find("what plays", 1, true), nil, "no legend")
  eq(screen:find("≡ +2 · notes", 1, true) ~= nil, true, "the header names the stack and the look")
  api.clip_set(s.verse.id, { modifiers = {} })
  paw.flush()
  T.keys("\\m")
  eq(paw.ui.message.text, "the clip plays its notes as they are: <Space>ca adds a modifier", "\\m without a stack")
end)

test("roll stack: dd then P on a clip with a transpose act at the pitches the notes play", function()
  local s = song()
  api.clip_set(s.verse.id, { modifiers = { { kind = "transpose", params = { semitones = 2 } } } })
  paw.flush()
  api.undo_checkpoint()
  open()
  local function on(pitch)
    local starts = {}
    for _, n in ipairs(s.verse:notes()) do
      if n.pitch == pitch then starts[#starts + 1] = n.start end
    end
    return table.concat(starts, " ")
  end
  roll:set(81, 14)
  T.keys("dd")
  eq({ on(79), on(81) }, { "", "" }, "dd on the row of A5 takes the two G5 that play there")
  T.keys("P")
  eq(on(79), "3 14", "P puts them back at their beats")
  T.keys("u")
  eq(on(79), "", "one u takes the paste back")
end)

test("roll stack: the fold keeps the rows of what plays, and a dropped note ends with a cross", function()
  local s = song()
  local lane = paw.lanes.clip_lanes(s.keys.id)[1]
  api.lane_set(lane.id, { modifiers = { { kind = "transpose", params = { semitones = 12 } } } })
  api.clip_set(s.verse.id, { modifiers = { { kind = "range", params = { low = 42, high = 80, mode = "drop" } } } })
  paw.flush()
  open()
  T.keys("zM")
  local screen = T.screen(120, 40)
  eq(roll.geometry.map:line(91) ~= nil, true, "the row of G6, where the G5 plays an octave up, stays")
  eq(roll.geometry.map:line(90), nil, "the empty row of F#6 folds")
  eq(screen:find("✕", 1, true) ~= nil, true, "the range drops the F2, and its note ends with a cross")
  eq(screen:find("lane +12", 1, true) ~= nil, true, "the header names the stack of the lane")
end)

test("roll stack: the legend shows the first three times, after \\m, and never with roll_legend never", function()
  local s = stacked()
  local function legend() return T.screen(80, 24):find("C4 you edit", 1, true) ~= nil end
  eq(legend(), true, "the first open shows the legend")
  for i = 2, 4 do
    T.keys("<C-^>")
    paw.cursor.set_part(s.keys)
    paw.cursor.set_beat(0)
    open()
    eq(legend(), i <= 3, "open " .. i)
  end
  T.keys("\\m")
  eq(legend(), true, "\\m shows it")
  T.keys("\\m\\m")
  eq(stack_looks.look(roll), "notes+played", "round to the notes and what plays")
  paw.opt.roll_legend = "never"
  eq(legend(), false, "roll_legend never hides it")
end)

test("paw.edit.roll.inside_each answers from the kernel for each shape of region and selection of notes", function()
  local c4 = { id = 7, pitch = 60, start = 1 }
  local e4 = { id = 9, pitch = 64, start = 2 }
  local function region(kind, r0, r1, c0, c1) return { kind = kind, r0 = r0, r1 = r1, c0 = c0, c1 = c1 } end
  local rows = {
    { "char holds the notes that start in its time", c4, region("char", 0, 0, 1, 2), nil, nil, true },
    { "char leaves out a note at its end beat", e4, region("char", 0, 0, 1, 2), nil, nil, false },
    { "char ignores the pitches", c4, region("char", 70, 71, 0, 4), nil, nil, true },
    { "line holds the pitches at any time", e4, region("line", 64, 64, 0, 0), nil, nil, true },
    { "line leaves out another pitch", c4, region("line", 64, 64, 0, 0), nil, nil, false },
    { "block needs the time and the pitch", c4, region("block", 60, 64, 1, 2), nil, nil, true },
    { "block leaves out a pitch outside", c4, region("block", 61, 64, 1, 2), nil, nil, false },
    { "block leaves out a time outside", e4, region("block", 60, 64, 0, 2), nil, nil, false },
    { "a chosen note of the clip", c4, region("char", 0, 0, 0, 4), 3, { [3] = { [7] = true } }, true },
    { "a note that is not chosen", e4, region("char", 0, 0, 0, 4), 3, { [3] = { [7] = true } }, false },
    { "a chosen id of another clip", c4, region("char", 0, 0, 0, 4), 3, { [4] = { [7] = true } }, false },
    { "without a clip, the id of any clip", c4, region("char", 0, 0, 0, 4), nil, { [4] = { [7] = true } }, true },
    { "an empty selection chooses nothing", c4, region("char", 0, 0, 0, 4), 3, {}, false },
  }
  for _, row in ipairs(rows) do
    eq(paw.edit.roll.inside_each({ row[2] }, row[3], row[4], row[5])[1], row[6], row[1])
  end
end)

test("paw.edit.roll.inside_each answers for every note of a list in one call, in its order", function()
  local notes = {
    { id = 1, pitch = 60, start = 0 },
    { id = 2, pitch = 62, start = 3 },
    { id = 3, pitch = 64, start = 1 },
  }
  local region = { kind = "char", r0 = 0, r1 = 0, c0 = 0, c1 = 2 }
  T.eq(
    paw.edit.roll.inside_each(notes, region, 5, { [5] = { [1] = true, [2] = true } }),
    { true, false, false },
    "the chosen notes inside"
  )
  T.eq(paw.edit.roll.inside_each(notes, region), { true, false, true }, "every note inside")
  T.eq(paw.edit.roll.inside_each({}, region), {}, "no notes")
end)

test("roll frame: the key of the song on the edge of the chords row has a label and is not a lone letter", function()
  song()
  open()
  T.keys(":roll.rulerrows bars chords<CR>")
  local text = T.screen(120, 40)
  eq(text:find("key %u#?m?%s") ~= nil, true, "the key comes with the word key:\n" .. text)
  T.expect_screen("key_label-120", 120, 40, { rows = { 1, 6 } })
  T.keys(":roll.rulerrows<CR>")
end)

test("roll bars: :3 and 2| move the cursor of the roll, and the status line shows that cursor", function()
  song()
  open()
  for _, case in ipairs({
    { keys = ":3<CR>", tick = 8 * TPQ, shown = "cur 3.1.00" },
    { keys = "2|", tick = 4 * TPQ, shown = "cur 2.1.00" },
    { keys = "4|", tick = 12 * TPQ, shown = "cur 4.1.00" },
    { keys = "|", tick = 0, shown = "cur 1.1.00" },
  }) do
    T.keys(case.keys)
    eq(roll.tick, case.tick, case.keys .. " moves the cursor of the roll")
    eq(T.screen(120, 40):find(case.shown, 1, true) ~= nil, true, case.keys .. ": the status line shows " .. case.shown)
  end
end)

test("a bar outside the clip stops at the end of the clip and says so, typed with | or after :", function()
  song()
  open()
  for _, keys in ipairs({ "30|", ":33<CR>" }) do
    T.keys("gg0")
    T.keys(keys)
    local bar = keys:match("%d+")
    eq(T.message(), "bar " .. bar .. " is past the end of the clip: the cursor stops at its end", keys)
  end
  local mark = T.message_mark()
  T.keys("2|")
  eq(#T.messages_since(mark), 0, "a bar inside the clip says nothing")
end)

--- An empty clip on a part with no name to guess a range from, with the
--- compass `sources`, taken away when the test ends.
local function empty_clip(sources)
  T.start()
  local part = paw.add_part({ name = "Lead" })
  local clip = part:add_clip({ start = 0, length = 4, notes = {} })
  for name, source in pairs(sources) do
    paw.harmony.compasses:put(name, source)
    T.after(function() paw.harmony.compasses:remove(name) end)
  end
  return part, clip
end

local function opened(clip)
  paw.ui.show("pianoroll")
  paw.ui.focus("pianoroll")
  roll:edit(clip)
  T.screen(80, 24)
  return roll.pitch
end

test("an empty clip passes over a compass source that gives no range, and the range set on the part wins", function()
  local rows = {
    {
      "a source that gives {} and one that fails",
      { a = function() return {} end, b = function() error("no map") end, c = function() return { 72, 96 } end },
      nil,
      84,
    },
    { "two sources", { b = function() return { 72, 96 } end, a = function() return { 24, 48 } end }, nil, 36 },
    { "a range on the part", { a = function() return { 21, 108 } end }, { low = 36, high = 48 }, 42 },
  }
  for _, row in ipairs(rows) do
    local what, sources, range, want = row[1], row[2], row[3], row[4]
    local part, clip = empty_clip(sources)
    part.meta = { range = range }
    eq(opened(clip), want, what)
  end
end)

test("a range that comes after an empty clip opened moves only a roll that is where it opened", function()
  local wheel = { { kind = "scroll_down", x = 40, y = 10 } }
  for _, row in ipairs({ { "", 84 }, { "l", 60 }, { "5l", 60 }, { "k", 61 }, { wheel, 60, "the wheel" } }) do
    local typed, want, name = row[1], row[2], row[3] or row[1]
    local range
    local _, clip = empty_clip({ late = function() return range end })
    eq(opened(clip), 60, "nothing knows the instrument yet")
    if typed ~= "" then T.input(typed) end
    range = { 72, 96 }
    T.screen(80, 24)
    eq(roll.pitch == 84, false, "no frame asks the sources again")
    paw.emit("harmony.compass_changed", {})
    T.screen(80, 24)
    eq(roll.pitch, want, "after " .. (name == "" and "no key" or name))
  end
end)
