--- Grab mode of the piano roll (paw/roll_draw.tl): `i` `a` on a note, a
--- count, and visual `I` `A` hold notes that are there, by real keys.
--- Loaded by tests/suite.lua with its helpers.
local T = ...
local eq = T.eq
local api = paw.api

--- The notes of the clip as "60 0+1, 62 1+1", by start, the lower first.
local function notes_of(clip)
  local list = clip:notes()
  table.sort(list, function(a, b)
    if a.start ~= b.start then return a.start < b.start end
    return a.pitch < b.pitch
  end)
  local out = {}
  for i, n in ipairs(list) do
    out[i] = string.format("%d %g+%g", n.pitch, n.start, n.length)
  end
  return table.concat(out, ", ")
end

--- A clip of four beats with `notes` ("60 0+1, 62 1+1"), open in the roll
--- with the cursor `at` ("60@0"), on a grid of a sixteenth.
local function clip_with(notes, at)
  T.start()
  paw.opt.note_grid, paw.opt.velocity = 0.25, 100
  local lines = { "part P", "clip a 0+4" }
  for note in (notes or ""):gmatch("[^,]+") do
    lines[#lines + 1] = note
  end
  lines[#lines + 1] = "cursor " .. (at or "60@0")
  local parts = T.fixture(table.concat(lines, "\n"))
  paw.ui.focus("pianoroll")
  return parts.P:clips()[1]
end

--- The velocities of the notes of the clip, by start, as "100, 110".
local function velocities_of(clip)
  local list = clip:notes()
  table.sort(list, function(a, b) return a.start < b.start end)
  local out = {}
  for i, n in ipairs(list) do
    out[i] = tostring(n.velocity)
  end
  return table.concat(out, ", ")
end

local function said() return paw.ui.message and paw.ui.message.text or "" end

local ONE = "60 0+1"
local TWO = "60 0+1, 62 1+1"
local FOUR = "60 0+1, 62 1+1, 64 2+1, 65 3+1"
local CHORD = "60 0+1, 64 0+1, 64 1.5+1"

--- Rows of grab mode: the notes of the clip, the cursor, keys typed before
--- (`before`), the keys of the row, the pill after them, the message after
--- them, and the notes after `<Esc>` (nil: no note changed, and no undo
--- step), and the velocities after it (`vel`). A row that changes notes is
--- one undo step that `u` takes back and `<C-r>` gives again.
local ROWS = {
  { notes = ONE, keys = "i", pill = "GRAB", said = "holding the start of C4" },
  { notes = ONE, keys = "il<Esc>", said = "changed 1 note: start +1 step", want = "60 0.25+0.75" },
  { notes = ONE, keys = "a2l<Esc>", said = "changed 1 note: end +2 steps", want = "60 0+1.5" },
  { notes = "60 1+1", at = "60@1", keys = "aoh<Esc>", said = "start -1 step", want = "60 0.75+1.25" },
  { notes = ONE, keys = "a9h", said = "C4 is as short as the grid lets it be", want = "60 0+0.25" },
  { notes = "60 0+0.125", keys = "ah", said = "C4 is as short as the grid lets it be" },
  { notes = "60 0+1, 60 1.5+1", keys = "a4l", said = "C4 stops at the next C4", want = "60 0+1.5, 60 1.5+1" },
  {
    notes = FOUR,
    keys = "3al<Esc>",
    said = "changed 3 notes: end +1 step",
    want = "60 0+1.25, 62 1+1.25, 64 2+1.25, 65 3+1",
  },
  {
    notes = CHORD,
    at = "64@0",
    keys = "v4jA4l",
    pill = "GRAB",
    said = "E4 stops at the next E4: notes of one pitch do not overlap, and the held notes stop with it",
    want = "60 0+1.5, 64 0+1.5, 64 1.5+1",
  },
  {
    notes = CHORD,
    at = "64@0",
    keys = "v4jIl<Esc>",
    said = "changed 2 notes: start +1 step",
    want = "60 0.25+0.75, 64 0.25+0.75, 64 1.5+1",
  },
  { notes = ONE, at = "72@3", keys = "vA", said = "no note starts in the selection" },
  { notes = ONE, keys = "a2k<Esc>", said = "changed 1 note: pitch +2", want = "62 0+1" },
  { notes = "60 0+1, 62 0.5+1", keys = "a2k", said = "D4 has a note there: nothing moved" },
  { notes = ONE, keys = "a><Esc>", said = "changed 1 note: moved +1 step", want = "60 0.25+1" },
  { notes = ONE, keys = "a}<Esc>", said = "changed 1 note: velocity +10", want = ONE, vel = "110" },
  { notes = ONE, keys = "alh<BS><Esc>", said = "changed 1 note: end +1 step", want = "60 0+1.25" },
  { notes = ONE, keys = "a3lk<C-u>", pill = "GRAB", said = "put back: the held notes are as they were" },
  { notes = ONE, keys = "a3lk<C-u>l<Esc>", said = "changed 1 note: end +1 step", want = "60 0+1.25" },
  { notes = ONE, keys = "a<Esc>", said = "grab: nothing changed" },
  { notes = TWO, keys = "2ax<Esc>", said = "removed 2 notes", want = "" },
  { notes = ONE, keys = "al<CR>", pill = "INSERT", want = "60 0+1.25, 60 1.25+0.25" },
  { notes = TWO, keys = "a<C-o>wl<Esc>", said = "end +1 step", want = "60 0+1.25, 62 1+1" },
  { notes = "60 0+1, 62 2+1", before = "all<Esc>w", keys = ".", said = "end +2 steps", want = "60 0+1.5, 62 2+1.5" },
  {
    notes = "60 0+1, 64 0+1, 60 2+1, 64 2+1",
    at = "64@0",
    before = "v4jAl<Esc>w",
    keys = ".",
    said = "changed 2 notes: end +1 step",
    want = "60 0+1.25, 64 0+1.25, 60 2+1.25, 64 2+1.25",
  },
  { notes = ONE, keys = "az[l<Esc>", said = "end +1 step", want = "60 0+1.125" },
  { notes = "60 0+1, 62 2+1", keys = "aw<Esc>", want = "60 0+2, 62 2+1" },
  { notes = ONE, keys = "aW<Esc>", want = "60 0+4" },
  { notes = "60 0+1, 62 2+1", at = "62@2", keys = "ib<Esc>", want = "60 0+1, 62 0+3" },
  { notes = ONE, keys = "a:+1/16<CR><Esc>", want = "60 0+1.25" },
  { notes = ONE, keys = "i:1.1.50<CR><Esc>", want = "60 0.5+0.5" },
}

T.test("each row of grab mode holds notes, moves them, and writes one undo step at Esc", function()
  for i, row in ipairs(ROWS) do
    local what = "row " .. i .. ": " .. (row.before or "") .. row.keys
    local clip = clip_with(row.notes, row.at)
    if row.before then T.keys(row.before) end
    local was, step, loud = notes_of(clip), api.undo_current(), velocities_of(clip)
    T.keys(row.keys)
    if row.pill then eq(paw.statusline.mode_name(), row.pill, what .. ": the pill") end
    if row.said then eq(said():find(row.said, 1, true) ~= nil, true, what .. ": the message is " .. said()) end
    T.keys("<Esc><Esc>")
    eq(paw.keymap.mode, "n", what .. ": Esc leaves")
    eq(paw.opt.velocity, 100, what .. ": the velocity of new notes")
    if row.want then
      eq(notes_of(clip), row.want, what)
      if row.vel then eq(velocities_of(clip), row.vel, what .. ": the velocities") end
      T.keys("u")
      eq(notes_of(clip), was, what .. ": one u takes it back")
      eq(velocities_of(clip), loud, what .. ": u takes the velocities back")
      T.keys("<C-r>")
      eq(notes_of(clip), row.want, what .. ": Ctrl-r gives the grab again")
      if row.vel then eq(velocities_of(clip), row.vel, what .. ": Ctrl-r gives the velocities again") end
    else
      eq(notes_of(clip), was, what .. ": no note changed")
      eq(api.undo_current(), step, what .. ": no undo step")
    end
  end
end)

--- Rows of the keys of pitch and bend in the variants of the pencil, each
--- from an empty clip or one note: the keys, the notes after, and the bend
--- at the end of the note. tests/drawinsert.lua guards the bend of a new
--- note, and tests/step_input.lua the keys in step input.
local PITCH = {
  { keys = "ik<Esc>", want = "61 0+0.25" },
  { keys = "i2j<Esc>", want = "58 0+0.25" },
  { notes = ONE, keys = "a<A-k><Esc>", want = "60 0+1", bends = 1 },
}

T.test("the keys of pitch move a note, and the keys of bend bend it, in each variant of the pencil", function()
  for i, row in ipairs(PITCH) do
    local what = "row " .. i .. ": " .. row.keys
    local clip = clip_with(row.notes)
    T.keys(row.keys)
    eq(notes_of(clip), row.want, what)
    local last
    for _, c in ipairs(clip:controls()) do
      if c.type == "bend" then last = c.value * 48 end
    end
    eq(last, row.bends, what .. ": the bend at the end of the note")
  end
end)

T.test("grab mode shows the held notes in the title, with their keys in the key bar", function()
  clip_with(FOUR)
  T.keys("3a")
  eq(paw.roll_draw.label(), "GRAB C4 and 2 more end  4 steps · 1 beat  3 notes  vel 100", "the title")
  local keys = {}
  for _, entry in ipairs(paw.ui.keybar.entries()) do
    keys[#keys + 1] = entry[1]
  end
  eq(table.concat(keys, " ", 2), "l h o k <A-k> > <BS> <C-u> <CR> <Esc>", "the key bar")
  eq(#paw.ui.keybar.check(), 0, "every key it shows is mapped")
  T.keys("<Esc>")
end)
