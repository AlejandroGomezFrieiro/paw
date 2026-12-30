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
  view.value, view.dot = 1, false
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
