-- Tests of note entry on a grand staff (notation/init.lua, notation/keys.lua):
-- notes go on the staff of the cursor, whatever their pitch, and take
-- nothing from the other staff. Driven with real keys. Loaded by
-- tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

--- Lines of the staff: C3 on the lower staff, C5 on the upper.
local C3, C5 = 28, 42

--- A piano: C5 D5 E5 F5 | G5 for the right hand, C3 | E3 for the left.
local function piano()
  T.fresh()
  local view = T.extension("notation")
  local part = paw.add_part({ name = "Piano" })
  part:add_device("synth")
  local notes = { T.note(48, 0, 4), T.note(52, 4, 4), T.note(79, 4, 4) }
  for k, pitch in ipairs({ 72, 74, 76, 77 }) do
    notes[#notes + 1] = T.note(pitch, k - 1, 1)
  end
  local clip = part:add_clip({ start = 0, length = 8, name = "piano", notes = notes })
  paw.flush()
  view:edit(clip)
  paw.cmd("notation.clef", { "grand" })
  view.value, view.dots = 1, 0
  api.undo_checkpoint()
  return view, clip
end

local function staff(view, index) return require("notation.model").text(view:layout(), index) end

local UPPER, LOWER = "q C5 q D5 q E5 q F5 | w G5", "w C3 | w E3"

--- Each row: the line the cursor starts on, the keys, the upper staff and
--- the lower staff after (as they were when nil), and what the row shows.
for _, row in ipairs({
  { C3, "i=1c''<Esc>", nil, "w C5 | w E3", "octaves up on the lower staff" },
  { C5, "ic,,g<Esc>", "q C3 q G2 q E5 q F5 | w G5", nil, "octaves down on the upper staff" },
  { C5, "i<C-j>=1a<Esc>", nil, "w A2 | w E3", "Ctrl-j to the lower staff" },
  {
    C3,
    "ib<C-k>d<C-j>b<Esc>",
    "q C5 q D5 q E5 q F5 | w G5",
    "q B2 qr q B2 qr | w E3",
    "Ctrl-k and Ctrl-j, one staff each",
  },
  { C5, ":1<CR><C-j>i=1g<Esc>", nil, "w G2 | w E3", "Ctrl-j, then i" },
  { C3, "I=1g''<Esc>", "q C5 q D5 q E5 q F5 | w G5 | R", "w G4 | w C3 | w E3", "a note that pushes the lower staff" },
  { C5, "Rgdbf<Esc>", "q G4 q D4 q B3 q F3 | w G5", nil, "new pitches for the upper staff" },
  { C5, "ic,,/g<Esc>", "q C3 q [G2]D5 q E5 q F5 | w G5", nil, "a low grace note on the upper staff" },
  { C5, "ic,,r<Esc>", "q C3 qr q E5 q F5 | w G5", nil, "a rest after a low note on the upper staff" },
  { C5, "ic,,<BS><Esc>", "qr q D5 q E5 q F5 | w G5", nil, "Backspace over a low note on the upper staff" },
  { C5, "ic,,.<Esc>", "q C3 q C3 q E5 q F5 | w G5", nil, "a low note entered again on the upper staff" },
  { C3, "i=1c'<A-8><Esc>", nil, "w <C4 C5> | w E3", "an octave added on the lower staff" },
  { C3, "cih=1g''<Esc>", nil, "w G4 | w E3", "a chord of the lower staff changed" },
}) do
  test("notation entry: the staff of the cursor takes the notes: " .. row[5], function()
    local view = piano()
    view:set(row[1], 0)
    keys(row[2])
    eq(staff(view, 1), row[3] or UPPER, "the upper staff")
    eq(staff(view, 2), row[4] or LOWER, "the lower staff")
    keys("u")
    eq(staff(view, 1) .. " / " .. staff(view, 2), UPPER .. " / " .. LOWER, "one u takes the insert back")
  end)
end

test("notation entry: the cursor goes on from a low note on the staff it is on", function()
  local view = piano()
  view:set(C5, 0)
  keys("ic,,<Esc>")
  eq(view:cursor_staff(), 1, "after Esc, on the upper staff")
  keys("0x")
  eq(staff(view, 1), "qr q D5 q E5 q F5 | w G5", "x takes the C3 of the upper staff")
  eq(staff(view, 2), LOWER, "and not the C3 of the lower staff")
end)

test("notation entry: the arrows move the line of the cursor", function()
  local view = piano()
  view:set(C5, 0)
  keys("i<Down><Down><Up>")
  eq(view.step, C5 - 1, "two lines down and one up")
end)

--- A clip with a triplet C D E and a quarter F, the cursor on the C.
local function triplet()
  T.fresh()
  local view = T.extension("notation")
  local clip = paw.add_part({ name = "Lead" }):add_clip({ start = 0, length = 8, name = "tune", notes = {} })
  paw.flush()
  view:edit(clip)
  view:set(35, 0)
  keys("i=8tcde=4f<Esc>0")
  api.undo_checkpoint()
  return view, clip
end

for _, row in ipairs({
  {
    "I=8g<Esc>",
    "67@0+0.5 60@0.5+0.333333 62@0.833333+0.333333 64@1.16667+0.333333 65@1.5+1",
    "a plain value before it moves it by that value",
  },
  { "I=8tgab<Esc>", "3{e G4 e A4 e B4} 3{e C4 e D4 e E4} q F4 qr | R", "a triplet before it moves it by a triplet" },
  { "wI=4g<Esc>", "3{e C4 q G4} 3{er e D4 e E4} q F4 qr | R", "in the middle, the rest of it goes on a beat later" },
  { "wI=8ga<Esc>", "3{e C4 e G4 e A4} 3{er e D4 e E4} q F4 qr | R", "the rests that this leaves are filled" },
  {
    "I=8gggg<Esc>",
    "67@0+0.5 67@0.5+0.5 67@1+0.5 67@1.5+0.5 60@2+0.333333 62@2.33333+0.333333 64@2.66667+0.333333 65@3+1",
    "plain values one after another stay as long as they are",
  },
  {
    "wwI=4g<Esc>",
    "60@0+0.333333 62@0.333333+0.333333 67@0.666667+1 64@1.66667+0.333333 65@2+1",
    "a value longer than the rest of it is tied over",
  },
  {
    "wwI=4tg<Esc>",
    "60@0+0.333333 62@0.333333+0.333333 67@0.666667+0.666667 64@1.33333+0.333333 65@1.66667+1",
    "a triplet's value longer than the rest of it",
  },
  {
    "I=4.gg<Esc>",
    "67@0+1.5 67@1.5+1.5 60@3+0.333333 62@3.33333+0.333333 64@3.66667+0.333333 65@4+1",
    "two dotted values",
  },
  { "wI=8r<Esc>", "3{e C4 qr} 3{er e D4 e E4} q F4 qr | R", "a rest in the middle" },
  { "wI=8g~<Esc>", "3{e C4 q G4} 3{er e D4 e E4} q F4 qr | R", "a note held on in the middle" },
}) do
  test("notation entry: I in a triplet pushes its notes along: " .. row[3], function()
    local view, clip = triplet()
    keys(row[1])
    eq(row[2]:find("@") and T.notes_text(clip) or staff(view), row[2], "the notes")
    keys("u")
    eq(staff(view), "3{e C4 e D4 e E4} q F4 hr | R", "one u takes the insert back")
  end)
end

test("notation entry: a note that I moves off the beat, and on it again, is still one note", function()
  local view, clip = triplet()
  view:set(35, 2)
  keys("i=4ga<Esc>0I=4.gg<Esc>")
  eq(
    T.notes_text(clip),
    "55@0+1.5 55@1.5+1.5 60@3+0.333333 62@3.33333+0.333333 64@3.66667+0.333333 65@4+1 55@5+1 57@6+1",
    "each note as long as before"
  )
end)

test("notation entry: a triplet can begin with a rest", function()
  local view = triplet()
  view:set(35, 2)
  keys("i=8trcd<Esc>")
  eq(staff(view), "3{e C4 e D4 e E4} q F4 3{er e C4 e D4} qr | R", "one triplet with its rest")
end)

test("notation entry: I takes no note away, and each note is as long as it was typed", function()
  local KEYS = { "c", "e", "r", "~", "R", ".", "G", "=4", "=8", "=16", "=8t", "=4.", "t", "<Left>", "<Right>" }
  local seed = 1047
  local function random(n)
    seed = seed * 16807 % 2147483647
    return seed % n + 1
  end
  for round = 1, 12 do
    local view, clip = triplet()
    keys("i<Esc>$a=16tefg=8.c=16d<Esc>")
    for i in ipairs(clip:notes()) do
      api.clip_note_set(clip.id, i, { velocity = 25 })
    end
    paw.flush()
    local want = #clip:notes()
    view:set(35, (random(24) - 1) / 6)
    local typed = "I"
    keys(typed)
    for _ = 1, 12 do
      local key = KEYS[random(#KEYS)]
      local from, value, alone = view.beat, view:written_length(), not view.chord
      local triplet_value = value * 2 / 3
      typed = typed .. key
      keys(key)
      local length = view.beat - from
      if alone and (key == "c" or key == "e") and length > 0 then
        local in_triplet = view:chosen_tuplet() or from * 64 % 1 > 1e-6
        T.near(length, in_triplet and length < value - 1e-3 and triplet_value or value, 1e-3, typed)
        local found = false
        for _, n in ipairs(clip:notes()) do
          found = found or n.velocity ~= 25 and math.abs(n.start - from) < 1e-3 and math.abs(n.length - length) < 1e-3
        end
        T.ok(found, "a note of " .. length .. " at " .. from .. ", round " .. round .. ", " .. typed)
      end
    end
    keys("<Esc>")
    local left = 0
    for _, n in ipairs(clip:notes()) do
      if n.velocity == 25 then left = left + 1 end
    end
    eq(left, want, "the notes that were there, round " .. round .. ", " .. typed)
  end
end)

--- Each row: the part, its notes, the keys, the line of the cursor and a
--- note that is near the staff as the page shows it.
for _, row in ipairs({
  { "Violoncello", 48, ":2<CR><localleader>Ctreble<CR>", 42, "i=1c<Esc>", "a treble clef in force on a cello" },
  { "Horn in F", 65, ":part Horn in F<CR>:2<CR>", 30, "i=1b<Esc>", "a horn part, written a fifth up" },
}) do
  test("notation entry: a note near the staff makes no grand staff: " .. row[6], function()
    T.fresh()
    local view = T.extension("notation")
    local clip = paw.add_part({ name = row[1] }):add_clip({ start = 0, length = 8, notes = { T.note(row[2], 0, 4) } })
    paw.flush()
    view:edit(clip)
    T.after(function() view.parts = nil end)
    keys(row[3])
    view:set(row[4], 4)
    keys(row[5])
    eq(#clip:notes(), 2, "the note is entered")
    eq(#view.score_of(clip:get()).staves, 1, "on the one staff")
  end)
end
