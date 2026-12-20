-- Tests of the piano roll's insert mode drawing a note with the cursor
-- (`paw.roll_draw`). Loaded by tests/suite.lua with its helpers.
local T = ...
local eq, fresh, melody = T.eq, T.fresh, T.melody
local api = paw.api
local draw = paw.roll_draw
local roll = paw.ui.views:get("pianoroll")

-- Each test leaves the piano roll as it found it: closed, the keyboard in
-- the arrange view, in normal mode.
local test = T.test_after(T.close_roll)

--- A part with an empty clip four beats long, open in the piano roll with
--- the cursor on C4 at its start.
local function empty()
  fresh()
  paw.keymap.feed("<Esc><Esc>")
  while paw.ui.float do
    paw.ui.close()
  end
  paw.ui.focus("arrange")
  paw.opt.note_grid, paw.opt.velocity, paw.opt.note_zoom = 0.25, 100, 8
  local part = paw.add_part({ name = "Lead" })
  part:add_device("synth")
  local clip = part:add_clip({ name = "tune", start = 0, length = 4 })
  api.undo_checkpoint()
  paw.ui.show("pianoroll")
  roll:edit(clip)
  api.ui_view_snapshot("pianoroll", 100, 30)
  roll:set_note_zoom(8)
  roll:set(60, 0)
  return clip, part
end

local function at() return roll.pitch .. "@" .. roll:beat() end

test("i l l Escape on C with no note there writes a C two grid steps long", function()
  local clip = empty()
  T.typed("i")
  eq(paw.keymap.mode, "i", "i starts insert mode")
  eq(select(2, draw.text()), "60@0+0.25", "a new note has one grid step at once")
  T.typed("l")
  eq(select(2, draw.text()), "60@0+0.5", "each l makes it a grid step longer")
  eq(at(), "60@0.5", "and the cursor follows its end")
  eq(melody(clip), "", "nothing is written while it is drawn")
  T.typed("<Esc>")
  eq(melody(clip), "60@0+0.5", "Escape writes it")
  eq(clip:notes()[1].velocity, 100, "as loud as the velocity option")
  eq(paw.keymap.mode, "n", "and leaves insert mode")
end)

--- Rows of a new note on C4 with no note there: the note length of the
--- roll (nil, a grid step, until the user sets one), the cursor beat, the
--- notes before, the keys and the note written.
local NEW_LENGTH = {
  { keys = "i<Esc>", want = "60@0+0.25" },
  { keys = "il<Esc>", want = "60@0+0.5" },
  { keys = "4i<Esc>", want = "60@0+1" },
  { keys = "i4l<Esc>", want = "60@0+1.25" },
  { keys = "i12l<Esc>", want = "60@0+3.25" },
  { keys = "i32l<Esc>", want = "60@0+8.25" },
  { keys = "a<Esc>", want = "60@0.25+0.25" },
  { keys = "3a<Esc>", want = "60@0.25+0.75" },
  { length = 0.5, keys = "i<Esc>", want = "60@0+0.5" },
  { length = 0.5, keys = "3i<Esc>", want = "60@0+1.5" },
  { notes = { { pitch = 60, start = 0.5, length = 1 } }, keys = "8i<Esc>", want = "60@0+0.5 60@0.5+1" },
  { keys = "i<CR><Esc>", want = "60@0+0.25 60@0.25+0.25" },
  { keys = "i<CR>4l<Esc>", want = "60@0+0.25 60@0.25+1.25" },
  { keys = "i<Space>l<Esc>", want = "60@0+0.25 60@0.5+0.5" },
  { keys = "ix<Esc>", want = "" },
  { keys = "i<C-u><Esc>", want = "" },
  { keys = "I<Esc>", want = "" },
}

test("a new note of i and a has the note length of the roll, and a count is its steps", function()
  for i, row in ipairs(NEW_LENGTH) do
    local clip = empty()
    roll:set_step(row.length)
    for _, n in ipairs(row.notes or {}) do
      clip:add_note(n)
    end
    T.typed(row.keys)
    local what = "row " .. i .. ": " .. row.keys
    eq(melody(clip), row.want, what)
    roll:set_step(nil)
  end
end)

local VALUE_HELP = "= takes a note value: 1 2 4 8 16 32 64 128, then . for a dot or t for a triplet"

--- Rows of `=` and a value typed with the real keys on an empty clip: the
--- notes written, the note value of the roll after them, and the message.
--- A row with `again` types `i<Esc>` at C4 on beat 2 after it: the next
--- insert has the value too.
local NOTE_VALUE = {
  { keys = "i=8<CR><CR><Esc>", want = "60@0+0.5 60@0.5+0.5 60@1+0.5", value = 0.5 },
  { keys = "i=8<Esc>", again = true, want = "60@0+0.5 60@2+0.5", value = 0.5 },
  {
    keys = "i=87.<Esc>",
    want = "60@0+0.5 60@0.5+0.5 60@1+0.5 60@1.5+0.5 60@2+0.5 60@2.5+0.5 60@3+0.5 60@3.5+0.5",
    value = 0.5,
  },
  { keys = "i=16<Esc>", want = "60@0+0.25", value = 0.25 },
  { keys = "i=12.<Esc>", want = "60@0+4 60@4+4 60@8+4", value = 4 },
  { keys = "i=8.<CR><Esc>", want = "60@0+0.75 60@0.75+0.75", value = 0.75 },
  { keys = "i=7<CR><Esc>", want = "60@0+0.25 60@0.25+0.25", said = VALUE_HELP },
  { keys = "i4<CR><Esc>", want = "60@0+0.25 60@0.25+0.25 60@0.5+0.25 60@0.75+0.25 60@1+0.25" },
}

test("= sets the note value of the roll, and the keys after the value do their own work", function()
  T.after(function() roll:set_step(nil) end)
  for i, row in ipairs(NOTE_VALUE) do
    local clip = empty()
    roll:set_step(nil)
    T.input(row.keys)
    if row.again then
      roll:set(60, 2)
      T.input("i<Esc>")
    end
    local what = "row " .. i .. ": " .. row.keys
    eq(melody(clip), row.want, what)
    eq(roll.length, row.value, what .. ": the note value of the roll")
    if row.said then eq(T.said(row.said), true, what .. ": the message") end
  end
end)

local ONE = { { pitch = 60, start = 0, length = 1 } }
local LATER = { { pitch = 64, start = 2, length = 1 } }
local TWO_C = { { pitch = 60, start = 0, length = 0.5 }, { pitch = 60, start = 0.5, length = 0.5 } }

--- Rows of drawing: the notes in the clip first, the cursor (pitch and
--- beat, else C4 at 0), keys typed before, the keys of the row, and the
--- notes of the clip after them. A row that writes a change is one undo
--- step that `u` takes back, with the growth of the clip, and `Ctrl-r`
--- gives back. A row with `same` changes no note.
local DRAWN = {
  { keys = "i3lh<Right><Right><Left><Esc>", want = "60@0+1" },
  { keys = "i11l<Esc>", want = "60@0+3" },
  { keys = "i3l20h<Esc>", want = "", same = true },
  { keys = "i2l<Esc>", want = "60@0+1.5", grid = 0.5 },
  { keys = "il3+<Esc>", want = "63@0+0.5" },
  { keys = "ilJ<Esc>", want = "48@0+0.5" },
  { keys = "ilK<C-x><Esc>", want = "71@0+0.5" },
  { keys = "ilrarf#<Esc>", want = "54@0+0.5" },
  { keys = "il}<Esc>", want = "60@0+0.5", velocity = 110 },
  { keys = "il<CR>2+l<Space>2+3l<Esc>", want = "60@0+0.5 62@0.5+0.5 64@1.25+1" },
  { at = { 72, 3 }, keys = "$il<CR>2+<BS>l<Esc>", want = "72@4+0.75", length = 8 },
  { at = { 60, 3 }, keys = "il<CR>2+3l<Space>+l<Esc>", want = "60@3+0.5 62@3.5+1 63@4.75+0.5", length = 8 },
  { notes = ONE, keys = "il<Esc>", want = "60@0.25+0.75" },
  { notes = ONE, keys = "ah<Esc>", want = "60@0+0.75" },
  { notes = ONE, keys = "ehh<Esc>", want = "60@0+1", same = true },
  { notes = ONE, keys = "eah<Esc>", want = "60@0+0.75" },
  { notes = ONE, keys = "0ioh<Esc>", want = "60@0+0.75" },
  { notes = ONE, keys = "0i2h<Esc>", want = "60@0+1", same = true },
  { notes = TWO_C, keys = "i<CR>l<Esc>", want = "60@0+0.5 60@0.75+0.25" },
  { notes = TWO_C, keys = "a4lx<Esc>", want = "60@0.5+0.5" },
  {
    before = "il<CR>4+l<Esc>",
    at = { 67, 2 },
    keys = ".",
    want = "60@0+0.5 64@0.5+0.5 67@2+0.5 71@2.5+0.5",
  },
  { notes = { { pitch = 60, start = 0, length = 0.5 } }, keys = "a2l<Esc>", want = "60@0+1" },
  { at = { 72, 2 }, keys = "a<Esc>", want = "72@2.25+0.25" },
  { keys = "icCmaj7<CR>l<Esc>", want = "60@0+0.5 64@0+0.5 67@0+0.5 71@0+0.5" },
  { keys = "i4c<CR>3l<CR>l<Esc>", want = "60@0+1 64@0+1 67@0+1 71@0+1 60@1+0.5" },
  { keys = "iCC<CR>3l<Esc>", want = "60@0+1 64@0.0625+0.9375 67@0.125+0.875" },
  { keys = "i2CC<CR>3l<Esc>", want = "67@0+1 64@0.125+0.875 60@0.25+0.75", strum_dir = "down" },
  { keys = "iCC down @2<CR>3l<Esc>", want = "67@0+1 64@0.125+0.875 60@0.25+0.75" },
  { keys = "iCC updown<CR>3l<Esc>", want = "60@0+1 67@0.0625+0.9375 64@0.125+0.875" },
  { notes = LATER, keys = "i~<Esc>", want = "60@0+2 64@2+1" },
  { notes = LATER, at = { 60, 3 }, keys = "i~<Esc>", want = "64@2+1 60@3+0.25" },
}

test("each row of keys of insert mode draws its notes as one undo step, and leaves insert mode", function()
  for i, row in ipairs(DRAWN) do
    local clip = empty()
    if row.grid then paw.opt.note_grid = row.grid end
    paw.opt.strum_dir = row.strum_dir or "up"
    if row.notes then
      clip:add_notes(row.notes)
      api.undo_checkpoint()
    end
    if row.before then T.typed(row.before) end
    local was, length = melody(clip), clip.length
    roll:set(row.at and row.at[1] or 60, row.at and row.at[2] or 0)
    T.typed(row.keys)
    local what = "row " .. i .. ": " .. row.keys
    eq(melody(clip), row.want, what)
    eq(paw.keymap.mode, "n", what .. " ends in normal mode")
    if row.length then eq(clip.length, row.length, what .. ": the clip grew") end
    if row.velocity then eq(clip:notes()[1].velocity, row.velocity, what .. ": the velocity") end
    if not row.same then
      T.typed("u")
      eq({ melody(clip), clip.length }, { was, length }, what .. ": one u takes it back")
      T.typed("<C-r>")
      eq(melody(clip), row.want, what .. ": Ctrl-r gives it back")
    end
  end
  paw.opt.velocity, paw.opt.strum_dir = 100, "up"
end)

--- The clip's own moves of one kind on a key, as "start:semitones".
local function bends(clip, key)
  local out = {}
  for _, c in ipairs(clip:controls()) do
    if c.type == "bend" and c.key == key then out[#out + 1] = string.format("%g:%g", c.start, c.value * 48) end
  end
  return table.concat(out, " ")
end

test("pencil: Alt-j and Alt-k bend the note at its end: its own pitch bend, shown and described", function()
  local clip = empty()
  T.typed("i3l<A-k><A-k>")
  eq(draw.describe(), "C4 · end · 4 steps · 1 beat · bend +2", "two semitones up at its end")
  T.typed("<Esc>")
  eq(melody(clip), "60@0+1", "the note")
  eq(
    bends(clip, 60),
    "0.5:0.125 0.53125:0.25 0.5625:0.375 0.59375:0.5 0.625:0.625 0.65625:0.75 0.6875:0.875 "
      .. "0.71875:1 0.75:1.125 0.78125:1.25 0.8125:1.375 0.84375:1.5 0.875:1.625 0.90625:1.75 0.9375:1.875 0.96875:2",
    "a ramp of its own pitch bend from its middle"
  )
  roll:set(60, 0)
  local said = {}
  for _, line in ipairs(roll:describe()) do
    said[#said + 1] = type(line) == "table" and line.text or line
  end
  eq(table.concat(said, "\n"):find("pitch bend +200 cents at its end, 16 moves", 1, true) ~= nil, true, "K says it")
  local mark
  for _, n in ipairs(T.roll_notes()) do
    if n.props.bend then mark = n end
  end
  eq(mark and mark.props.bend .. " " .. mark.props.bend_at, "2 0.5", "the roll shows it")
  T.typed("i<A-j><Esc>")
  eq(select(2, bends(clip, 60):gsub("%S+", "")), 16, "taken up, the note bends again from its bend")
  eq(bends(clip, 60):match("%S+$"), "0.96875:1", "a semitone less")
  T.typed("i+<Esc>")
  eq(bends(clip, 60) .. "|" .. bends(clip, 61):match("%S+$"), "|0.96875:1", "its bend goes with its pitch")
end)

test("pencil: the length in note values, the note in time, again with dot, and Ctrl-u takes back all", function()
  local clip = empty()
  T.typed("i=8.")
  eq(select(2, draw.text()), "60@0+0.75", "=8. a dotted eighth")
  T.typed("=4t")
  eq(select(2, draw.text()), "60@0+0.666667", "=4t a triplet quarter")
  T.typed("=16>")
  eq(select(2, draw.text()), "60@0.25+0.25", "> a step later")
  T.typed("2.")
  eq(draw.text(), "60@0.25+0.25 60@0.5+0.25", "2. the note twice again after it")
  T.typed("<C-u>")
  eq(draw.text() .. "|" .. select(2, draw.text()), "|60@0+0", "Ctrl-u takes back all")
  T.typed("<Esc>")
  eq(melody(clip), "", "and nothing is written")
end)

test("i m Enter in the arrange view: the clip that m makes and the notes drawn into it are one undo step", function()
  local _, part = empty()
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(8)
  T.typed("im<CR>4l<Esc>")
  local clips = part:clips()
  eq(#clips, 2, "m made a clip")
  eq(melody(clips[2]), "60@0+1", "with the note drawn")
  T.typed("u")
  eq(#part:clips(), 1, "one u takes back the clip with its notes")
  T.typed("<C-r>")
  eq(melody(part:clips()[2]), "60@0+1", "Ctrl-r puts both back")
end)

test("with several clips edited, what is drawn goes into the active one", function()
  fresh()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  paw.opt.note_grid = 0.25
  local a = paw.add_part({ name = "A" }):add_clip({ name = "a", start = 0, length = 4 })
  local b = paw.add_part({ name = "B" }):add_clip({ name = "b", start = 0, length = 4 })
  api.undo_checkpoint()
  paw.ui.show("pianoroll")
  roll:edit(a)
  paw.roll_clips.open({ a.id, b.id }, b.id)
  roll:set(65, 1)
  T.typed("i3l<Esc>")
  eq(melody(a) .. "|" .. melody(b), "|65@1+1", "into b, the active clip, where both are")
  paw.roll_clips.activate(a.id)
  roll:set(67, 2)
  T.typed("i3l<Esc>")
  eq(melody(a) .. "|" .. melody(b), "67@2+1|65@1+1", "and into a once it is the active one")
end)

test("a suggestion's keys come before the drawing ones: Escape dismisses it, and drawing goes on", function()
  local clip = empty()
  local complete = paw.complete
  local source = {
    name = "drawinsert",
    priority = 0,
    complete = function(_, done) done({ { label = "fifth", notes = { { pitch = 67, start = 1, length = 1 } } } }) end,
  }
  local auto = paw.opt.complete_auto
  paw.opt.complete_auto = false
  complete.register(source)
  local ok, err = xpcall(function()
    T.typed("il<C-Space>")
    eq(complete.current() ~= nil, true, "a suggestion shows while a note is drawn")
    T.typed("<Esc>")
    eq(complete.current(), nil, "the first Escape dismisses it")
    eq(draw.active(), true, "and the note is still being drawn")
    eq(melody(clip), "", "nothing written yet")
    T.typed("l<Esc>")
    eq(melody(clip), "60@0+0.75", "the second Escape writes it")
  end, debug.traceback)
  complete.unregister(source.name)
  complete.dismiss()
  paw.opt.complete_auto = auto
  if not ok then error(err, 0) end
end)

-- The terminal's piano roll as cells: what is at a beat and pitch of the
-- roll, with its colours, from the view drawn by itself.
local function cell(beat, pitch)
  local shot = api.ui_view_snapshot("pianoroll", 100, 30)
  -- The rows above the notes (title, chord row, ruler) as the view counted them.
  local g = roll.geometry
  local x = g.keys + math.floor((beat - roll.scroll) * g.zoom + 0.5)
  local y = g.head + roll.top - pitch
  for _, run in ipairs(shot.rows[y + 1] or {}) do
    if x >= run.x and x < run.x + run.w then
      local chars = {}
      for ch in run.text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
        chars[#chars + 1] = ch
      end
      return { ch = chars[x - run.x + 1] or " ", fg = run.fg, bg = run.bg }
    end
  end
end

test(
  "the note being drawn is drawn in insert mode's colour, its pitch and length in the title and on the key line",
  function()
    local clip = empty()
    local palette = require("paw.theme").palette
    T.typed("i2+3l")
    local note = cell(0.5, 62)
    eq(note.fg, palette.insert, "the note being drawn has the insert colour")
    eq(note.bg, paw.draw.mix(palette.bg, palette.insert, 0.3), "on a faint shade of it")
    eq(cell(1, 62).bg, palette.insert, "the cursor is at its end")
    local screen = table.concat(api.ui_snapshot(120, 40), "\n")
    eq(
      screen:find("DRAW D4 end  4 steps · 1 beat  vel 100", 1, true) ~= nil,
      true,
      "the title says what is being drawn"
    )
    local line = paw.ui.keybar.entries()
    eq(line[1][1] .. " " .. line[1][2], "D4 end · 4 steps · 1 beat", "the key line starts with it")
    eq(line[2][1] .. " " .. line[2][2], "l longer", "then the keys that draw")
    eq(#paw.ui.keybar.check(), 0, "every key it shows is mapped")
    local drawn
    for _, n in ipairs(T.roll_notes()) do
      if n.props.pending then drawn = n end
    end
    eq(
      drawn and api.json_encode(drawn.r),
      "[0,62,1,1]",
      "a window is sent it as a note being drawn, to paint where it is"
    )
    T.typed("<CR>")
    local kept = cell(0.5, 62)
    eq(kept.fg ~= palette.insert and kept.bg ~= note.bg, true, "a note kept no longer looks like the one being drawn")
    T.typed("<Esc>")
    eq(melody(clip), "62@0+1 62@1+0.25", "it is written")
    eq(cell(0.5, 62).bg, kept.bg, "and looks as it did when kept: what was seen is what is written")
  end
)

test("pencil: chord symbols, absolute and in the key, read into pitches", function()
  local function pitches(symbol, key)
    local v, why = paw.chords.parse(symbol, key and paw.harmony.parse_key(key), 60)
    if not v then return "nil: " .. tostring(why) end
    return table.concat(v.pitches, " ")
  end
  local cases = {
    { "C", "60 64 67" },
    { "Cmaj7", "60 64 67 71" },
    { "C3maj7", "48 52 55 59" },
    { "Csus4", "60 65 67" },
    { "Am7b5", "57 60 63 67" },
    { "F#m9/C#", "61 66 69 76 80" },
    { "C(add9)", "60 64 67 74" },
    { "V7", "55 59 62 65" },
    { "ii7", "62 65 69 72" },
    { "bVII", "58 62 65" },
    { "V64", "62 67 71" },
    { "V6/4", "62 67 71" },
    { "I6", "64 67 72" },
    { "viio7", "59 62 65 68" },
    { "iiø7", "62 65 68 72" },
    { "V/ii", "57 61 64" },
    { "V7/V", "62 66 69 72" },
    { "viio7/V", "66 69 72 75" },
    { "N6", "65 68 73" },
    { "Ger6", "56 60 63 66" },
    { "V7", "64 68 71 74", "A minor" },
    { "iv", "62 65 69", "A minor" },
    { "VI", "65 69 72", "A minor" },
    { "bVII", "55 59 62", "A minor" },
  }
  for _, c in ipairs(cases) do
    eq(pitches(c[1], c[3]), c[2], c[1] .. (c[3] and " in " .. c[3] or ""))
  end
  eq(paw.chords.parse("V7").name, "G7", "a chord in the key has its name")
  eq(paw.chords.parse("Dm7").roman, "ii7", "and its numeral")
  local offered = {}
  for i, v in ipairs(paw.chords.offer(paw.harmony.parse_key("A minor"), 57)) do
    if i <= 7 then offered[i] = v.roman end
  end
  eq(
    table.concat(offered, " "),
    "i iio bIII iv v bVI bVII",
    "the picker names the chords of a minor key as paw.harmony does"
  )
end)

test("pencil: the chord picker's chords are the key's, spelled with its letters", function()
  local minor = paw.harmony.parse_key("A minor")
  local function spelled(v) return v.roman .. " " .. table.concat(paw.chords.spell(v), " ") end
  local offered = paw.chords.offer(minor, 57)
  local sevenths = {}
  for i = 8, 14 do
    sevenths[#sevenths + 1] = spelled(offered[i])
  end
  eq(sevenths, {
    "i7 A3 C4 E4 G4",
    "iiø7 B3 D4 F4 A4",
    "bIII7 C4 E4 G4 B4",
    "iv7 D4 F4 A4 C5",
    "v7 E3 G3 B3 D4",
    "bVI7 F3 A3 C4 E4",
    "bVII7 G3 B3 D4 F4",
  }, "the sevenths of A minor are in the key")
  eq(offered[10].name .. " " .. offered[13].name, "Cmaj7 Fmaj7", "bIII7 and bVI7 are major sevenths")
  local named = {}
  for _, v in ipairs(offered) do
    named[v.symbol] = table.concat(paw.chords.spell(v), " ")
  end
  eq(named.Adim, "A3 C4 Eb4", "a diminished fifth is a fifth, so a flat")
  eq(paw.chords.diatonic(57, 4, minor).symbol, "A3 C4 E4 G4", "the notes in thirds")
  for _, row in ipairs({
    { "bVII", "C major", "Bb Bb3 D4 F4" },
    { "V7/V", "C major", "D7 D4 F#4 A4 C5" },
    { "V7", "A minor", "E7 E4 G#4 B4 D5", "the V7 of harmonic minor" },
    { "IV", "Gb major", "Cb Cb4 Eb4 Gb4", "a key of six flats" },
    { "vii°", "Gb major", "Fdim F4 Ab4 Cb5" },
    { "bVII7", "Gb major", "Fb7 Fb4 Ab4 Cb5 Ebb5", "the letters of the chord, a double flat too" },
    { "i", "G# minor", "G#m G#3 B3 D#4", "a key of five sharps" },
    { "V7", "G# minor", "D#7 D#4 F##4 A#4 C#5" },
  }) do
    local v = paw.chords.parse(row[1], paw.harmony.parse_key(row[2]), 60)
    eq(
      v.name .. " " .. table.concat(paw.chords.spell(v), " "),
      row[3],
      row[1] .. " in " .. row[2] .. ": " .. (row[4] or "")
    )
  end
  local wrong_letter = { root = 60, pitches = { 60, 63, 66, 70 }, letter = 2 }
  eq(
    table.concat(paw.chords.spell(wrong_letter), " "),
    "C4 Eb4 Gb4 Bb4",
    "a root that its letter cannot write takes its plainest letter, and the chord keeps that spelling"
  )
end)

test(
  "pencil: m puts marks of the song at the pencil: a tempo, a key change for the chords, a signature, a marker",
  function()
    local clip = empty()
    T.typed("i3lmt96<CR>")
    eq(paw.tempo.at(0), 96, "mt: the tempo from the pencil")
    T.typed("<CR>mkD minor<CR>")
    eq(paw.harmony.key_changes()[1].key, "D minor", "mk: a key change from the pencil")
    T.typed("rgc<CR>")
    eq(select(2, draw.text()), "55@1+0.25 58@1+0.25 62@1+0.25", "the chords after it are of that key: G minor on G")
    T.typed("3lms6/8<CR>m'Verse<CR>")
    eq(
      select(1, paw.tempo.signature_at(4)) .. "/" .. select(2, paw.tempo.signature_at(4)),
      "6/8",
      "ms: from the next bar"
    )
    eq(paw.marks.list()[1] and paw.marks.list()[1].name, "Verse", "m': a mark")
    T.typed("<Esc>")
    eq(melody(clip), "60@0+1 55@1+1 58@1+1 62@1+1", "the notes")
    T.typed("u")
    local back = #paw.marks.list() + #paw.harmony.key_changes()
    eq(melody(clip) .. "|" .. paw.tempo.at(0) .. "|" .. back, "|120|0", "one undo step takes all back")
  end
)

test("pencil: Ctrl-r and a register put its notes at the pencil, count times", function()
  local clip = empty()
  T.typed("il<Esc>")
  roll:set(60, 0)
  T.typed('"ayy')
  roll:set(60, 1)
  T.typed("ix2<C-r>a<Esc>")
  eq(melody(clip), "60@0+0.5 60@1+0.5 60@1.5+0.5", "two copies one after the other")
  T.typed("i<C-r>z")
  eq(draw.active(), true, "an empty register leaves the pencil as it was")
  T.typed("<Esc>")
end)

test("pencil: Tab chooses a snippet and writes it at the pencil", function()
  local clip = empty()
  paw.snippet.add({
    name = "drawinsertwalk",
    desc = "a note a beat",
    expand = function(ctx) return { notes = { { pitch = ctx.pitch + 2, start = ctx.at, length = 1 } } } end,
  })
  local ok, err = xpcall(function()
    T.typed("ix<Tab>drawinsertwalk<CR>")
    T.typed("<Esc><Esc>")
    eq(melody(clip), "62@0+1", "the snippet's note is in the clip")
  end, debug.traceback)
  paw.snippet.remove("drawinsertwalk")
  if not ok then error(err, 0) end
end)

test("pencil: Ctrl-n and Ctrl-p suggest what comes next in place, Enter takes it, Ctrl-e puts back", function()
  local clip = empty()
  T.typed("i3l<CR><C-n>")
  eq(select(2, draw.text()), "62@1+0.25", "after a note, the next note of the key")
  T.typed("<C-n><C-p>")
  eq(select(2, draw.text()), "62@1+0.25", "Ctrl-p the suggestion before")
  T.typed("<C-e>")
  eq(select(2, draw.text()), "60@1+0.25", "Ctrl-e puts back what was there")
  T.typed("<C-n><CR>")
  eq(select(2, draw.text()), "62@1+0.25", "Enter takes it, and stays")
  T.typed("3l<CR>c<CR>3l<CR><C-n>")
  eq(select(2, draw.text()), "67@3+0.25 71@3+0.25 74@3+0.25", "after a chord, the chord that often follows: V after ii")
  T.typed("3l<Esc>")
  eq(melody(clip), "60@0+1 62@1+1 62@2+1 65@2+1 69@2+1 67@3+1 71@3+1 74@3+1", "written")
end)

test("pencil: a region and controller points, as one undo step", function()
  local clip = empty()
  T.typed("i3lmrVerse<CR>")
  local region = paw.regions.list()[1]
  eq(region and region.name .. " " .. region.length, "Verse 1", "mr: a region from the pencil to the end of its note")
  T.typed("100em")
  local cc = clip:controls()[1]
  eq(cc and cc.number .. " " .. math.floor(cc.value * 127 + 0.5), "1 100", "100em: the modulation wheel at 100 here")
  T.typed("ee64<CR>")
  eq(#clip:controls(), 2, "ee asks the value of expression")
  eq(paw.keymap.mode, "i", "the prompt goes back to insert mode")
  T.typed("ee<Esc>")
  eq(paw.keymap.mode .. " " .. #clip:controls(), "i 2", "Esc cancels the prompt and keeps insert mode")
  T.typed("<Esc>")
  T.typed("u")
  eq(#clip:controls() .. " " .. #paw.regions.list(), "0 0", "one undo step")
end)

test("Ctrl-o in insert mode runs one command of normal mode and the drawing goes on, as one undo step", function()
  local clip = empty()
  T.typed("i")
  T.typed("l")
  T.typed("<C-o>")
  eq(paw.keymap.mode, "n", "normal mode for one command")
  eq(paw.keymap.inserting(), true, "the insert is held")
  eq(melody(clip), "", "nothing is written yet")
  T.typed("<Esc>")
  eq(paw.keymap.mode, "i", "Esc cancels the command and the insert goes on")
  T.typed("l")
  eq(select(2, draw.text()), "60@0+0.75", "the drawing grew")
  T.typed("<Esc>")
  eq(melody(clip), "60@0+0.75", "one note")
  T.typed("u")
  eq(melody(clip), "", "one u takes it back")
end)

test("Ctrl-o in insert mode then a motion keeps the notes that were kept", function()
  local clip = empty()
  T.typed("i")
  T.typed("ll")
  T.typed("<CR>")
  T.typed("<C-o>")
  T.typed("k")
  eq(paw.keymap.mode, "i", "insert mode after the motion")
  T.typed("<Esc>")
  eq(#clip:notes(), 1, "the note that Enter kept is written")
  T.typed("u")
  eq(#clip:notes(), 0, "one u takes it back")
end)
