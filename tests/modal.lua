-- Modal editing tests.
local T = ...
local test, eq, fresh, tone = T.test, T.eq, T.fresh, T.tone
local scratch, three_clips, layout, melody, keys = T.scratch, T.three_clips, T.layout, T.melody, T.keys
local paw = require("paw")
local api = paw.api

test("an operator takes a motion, a text object or a count", function()
  local t = three_clips()
  keys("dw")
  eq(layout(t), "b@4+4 c@8+4", "dw deletes up to the next clip")
  paw.undo()
  keys("ld2l")
  eq(layout(t), "a@0+1 a@3+1 b@4+4 c@8+4", "d2l cuts two beats out of a clip")
  eq(melody(t:clips()[1]) .. " | " .. melody(t:clips()[2]), "60@0+1 | 63@0+1", "the notes stay with their halves")
  eq(paw.cursor.beat, 1, "the cursor is where the gap starts")
  paw.undo()
  keys("d2ib")
  eq(layout(t), "c@8+4", "d2ib deletes two bars")
  paw.undo()
  keys("wd$")
  eq(layout(t), "a@0+4", "d$ deletes to the end of the part")
  paw.undo()
  keys("0dic")
  eq(layout(t), "b@4+4 c@8+4", "dic deletes the clip")
  keys("P")
  eq(layout(t), "a@0+4 b@4+4 c@8+4", "P puts it back at the cursor")
  eq(melody(t:clips()[1]), "60@0+1 61@1+1 62@2+1 63@3+1", "with its notes")
  keys("d3d")
  eq(#paw.parts(), 0, "d3d takes whole parts, as many as there are")
  paw.undo()
  keys("dx")
  eq(paw.keymap.mode .. layout(t), "na@0+4 b@4+4 c@8+4", "a key that is no motion calls the operator off")
  keys("d<Esc>l")
  eq(paw.cursor.beat, 1, "and so does Escape")
end)

test("yank and paste work on clips, stretches of time and whole parts", function()
  local t = three_clips()
  keys("yicp")
  eq(layout(t), "a@0+4 a@4+4 c@8+4", "p puts the yanked clip after the one under the cursor, over what was there")
  eq(paw.cursor.beat, 4, "and the cursor on it")
  keys("p")
  eq(layout(t), "a@0+4 a@4+4 a@8+4", "p again carries on")
  keys("2p")
  eq(layout(t), "a@0+4 a@4+4 a@8+4 a@12+4 a@16+4", "a count pastes that many times")
  eq(paw.cursor.beat, 16, "the cursor is on the last copy")
  paw.undo()
  paw.undo()
  paw.undo()
  eq(layout(t), "a@0+4 b@4+4 c@8+4", "each paste is one undo step")

  -- A named register is not disturbed by what is deleted later.
  paw.cursor.set_beat(0)
  keys('"qyicwdic')
  eq(layout(t), "a@0+4 c@8+4", "b is gone")
  keys('"qP')
  eq(layout(t), "a@0+4 a@4+4 c@8+4", 'and "q still held a')
  keys('"_dicP')
  eq(layout(t), "a@0+4 b@4+4 c@8+4", 'deleting into "_ leaves the unnamed register alone')

  -- Whole parts, with their devices, clips and automation.
  t:automate("volume"):set_points({ { 0, -12 }, { 4, 0 } })
  api.undo_checkpoint()
  keys("yyp")
  eq(#paw.parts(), 2, "yyp duplicates the part")
  local copy = paw.cursor.part()
  eq(paw.cursor.index(), 2, "below, with the cursor on it")
  eq(layout(copy), layout(t), "with its clips")
  eq(copy:devices()[1].params.cutoff, 900, "its devices as they were set")
  eq(#copy:lane("volume"):points(), 2, "and its automation")
  keys("dd")
  eq(#paw.parts(), 1, "dd removes it")
  keys("P")
  eq(paw.parts()[1].id ~= t.id and layout(paw.parts()[1]), layout(t), "P puts it back above")

  -- A stretch of time across parts.
  paw.cursor.set_part(paw.parts()[1])
  paw.cursor.set_beat(4)
  keys("vjEy")
  local value = paw.keymap.getreg()
  eq(value.kind .. value.length .. #value.rows, "range42", "v with j selects the same stretch on two parts")
  keys("3Wk")
  keys("p")
  eq(
    layout(paw.parts()[1]) .. " | " .. layout(paw.parts()[2]),
    "a@0+4 b@4+4 c@8+4 b@16+4 | a@0+4 b@4+4 c@8+4 b@16+4",
    "and it is pasted on both"
  )

  paw.opt.ripple = "parts"
  paw.cursor.set_beat(0)
  keys("dic")
  eq(layout(paw.parts()[1]), "b@0+4 c@4+4 b@12+4", "with ripple, deleting closes the gap")
  keys("P")
  eq(layout(paw.parts()[1]), "a@0+4 b@4+4 c@8+4 b@16+4", "and pasting makes room")
  paw.opt.ripple = "off"
end)

test("visual mode selects time, parts, and what a text object names", function()
  local t = three_clips()
  local other = paw.add_part({ name = "U" })
  other:add_clip({ name = "u", start = 0, length = 12 })
  api.undo_checkpoint()
  keys("v")
  local sel = paw.selection.extent()
  eq(paw.keymap.mode .. sel.c0 .. "-" .. sel.c1, "x0-1", "v starts with one grid step")
  keys("WWh")
  sel = paw.selection.extent()
  eq(
    sel.c0 .. "-" .. sel.c1 .. " rows " .. sel.r0 .. "-" .. sel.r1,
    "0-8 rows 1-1",
    "motions stretch it, and the cell of the cursor is in"
  )
  keys("j")
  eq(paw.selection.extent().r1, 2, "onto other parts too")
  keys("o")
  eq(paw.cursor.index() .. "@" .. paw.cursor.beat, "1@0", "o goes to the other end")
  keys("d")
  eq(paw.keymap.mode, "n", "an operator ends visual mode")
  eq(layout(t) .. " | " .. layout(other), "c@8+4 | u@8+4", "and acts on the selection")
  paw.undo()

  keys("gv")
  eq(paw.selection.extent().c1, 8, "gv selects it again")
  keys("<Esc>wvic")
  sel = paw.selection.extent()
  eq(sel.c0 .. "-" .. sel.c1, "4-8", "a text object becomes the selection")
  keys("~")
  eq(layout(t), "a@0+4 b@4+4m c@8+4", "~ mutes the selected clips")
  keys("gv~")
  eq(layout(t), "a@0+4 b@4+4 c@8+4", "and unmutes them")

  keys("0Vjgc")
  eq(tostring(t.mute) .. tostring(other.mute), "truetrue", "V selects whole parts; gc mutes them")
  keys("gcc")
  eq(tostring(t.mute) .. tostring(other.mute), "falsetrue", "gcc is one part")
  keys("jgcck")

  keys("vee<C-a>")
  eq(
    melody(t:clips()[1]):sub(1, 6) .. melody(t:clips()[3]):sub(1, 6),
    "61@0+160@0+1",
    "<C-a> transposes the selected clips"
  )
  keys("0veJ")
  eq(layout(t), "a@0+4 b@4+4 c@8+4", "J needs two clips")
  keys("veeeJ")
  eq(layout(t), "a@0+12", "J joins the selected clips")
  eq(#t:clips()[1]:notes(), 12, "with all their notes")
  keys("v")
  paw.ui.focus("mixer")
  eq(paw.keymap.mode, "n", "moving to another view ends visual mode")
  paw.ui.hide("mixer")
  paw.ui.focus("arrange")
end)

test("a transposition in the arrange view moves the notes of the selection only, and says what it moved", function()
  fresh()
  -- Two parts with a clip of three bars each: C C# D D# in each bar.
  local function riff(name, low)
    local part = paw.add_part({ name = name })
    local notes = {}
    for beat = 0, 11 do
      notes[#notes + 1] = { pitch = low + beat % 4, start = beat, length = 1 }
    end
    return part:add_clip({ name = name, start = 0, length = 12, notes = notes })
  end
  local keys_clip, bass_clip = riff("Keys", 60), riff("Bass", 36)
  api.undo_checkpoint()
  local function message() return paw.ui.messages()[#paw.ui.messages()].text end
  local bar1, bar3 = "60@0+1 61@1+1 62@2+1 63@3+1", "60@8+1 61@9+1 62@10+1 63@11+1"
  local untouched = bar1 .. " 60@4+1 61@5+1 62@6+1 63@7+1 " .. bar3
  local bass = "36@0+1 37@1+1 38@2+1 39@3+1 36@4+1 37@5+1 38@6+1 39@7+1 36@8+1 37@9+1 38@10+1 39@11+1"
  -- What each case types, from the Keys part at beat 4, and what it gives.
  local cases = {
    {
      typed = "vib12<C-a>",
      keys = bar1 .. " 72@4+1 73@5+1 74@6+1 75@7+1 " .. bar3,
      said = "moved 4 notes up 12 semitones in Keys",
      -- The clip draws the second bar an octave over the others, and the message line says it.
      screen = "transpose_a_bar",
    },
    {
      typed = "vib-",
      keys = bar1 .. " 59@4+1 60@5+1 61@6+1 62@7+1 " .. bar3,
      said = "moved 4 notes down 1 semitone in Keys",
    },
    {
      typed = "vibj+",
      keys = bar1 .. " 61@4+1 62@5+1 63@6+1 64@7+1 " .. bar3,
      said = "moved 8 notes up 1 semitone in Keys and Bass",
    },
    {
      typed = "vl3<C-x>",
      keys = bar1 .. " 57@4+1 58@5+1 62@6+1 63@7+1 " .. bar3,
      said = "moved 2 notes down 3 semitones in Keys",
    },
  }
  for _, case in ipairs(cases) do
    paw.cursor.set_part(paw.parts()[1])
    paw.cursor.set_beat(4)
    keys("<Esc>" .. case.typed)
    eq(melody(keys_clip), case.keys, case.typed .. ": the notes of the selection only")
    eq(message(), case.said, case.typed .. ": the message")
    if case.screen then T.expect_screen(case.screen, 80, 18) end
    keys("u")
    eq(melody(keys_clip) .. " | " .. melody(bass_clip), untouched .. " | " .. bass, case.typed .. ": one u")
  end

  -- A selection with no notes in it says so.
  paw.cursor.set_beat(16)
  keys("vib<C-a>")
  eq(message(), "no notes to move there", "a selection past the clips")

  -- A looped clip plays one bar three times: a note moves when one of its repeats starts in the selection.
  local loop = paw.add_part({ name = "Loop" }):add_clip({
    name = "Loop",
    start = 0,
    length = 12,
    loop = true,
    loop_length = 4,
    notes = { { pitch = 48, start = 0, length = 1 }, { pitch = 50, start = 2, length = 1 } },
  })
  paw.cursor.set_part(paw.parts()[3])
  paw.cursor.set_beat(6)
  keys("<Esc>vl<C-a>")
  eq(melody(loop), "48@0+1 51@2+1", "the repeat of the second note at beat 6 moves it")

  -- Without a selection, the classic keys transpose the whole clip at the cursor.
  local keys_option = paw.opt.keys
  T.after(function() paw.opt.keys = keys_option end)
  paw.opt.keys = "classic"
  paw.cursor.set_part(paw.parts()[1])
  paw.cursor.set_beat(4)
  keys("<Esc><C-a>")
  eq(melody(keys_clip):sub(1, 13), "61@0+1 62@1+1", "classic <C-a>: the whole clip a semitone up")
  eq(message(), "moved 12 notes up 1 semitone in Keys", "and says so")
  keys("12<C-a>")
  eq(melody(keys_clip):sub(1, 13), "73@0+1 74@1+1", "a count moves it by that many")
  eq(message(), "moved 12 notes up 12 semitones in Keys", "and says so")
  eq(melody(bass_clip), bass, "the other part's clip stays")
end)

test("the other operators shift, quantize, loop and change", function()
  local t = three_clips()
  keys(">ic")
  eq(
    layout(t) .. " cursor " .. paw.cursor.beat,
    "a@1+4 b@4+4 c@8+4 cursor 1",
    "> moves the clip a grid step, and the cursor with it"
  )
  keys("u")
  keys("3>>")
  eq(layout(t), "a@1+4 b@5+4 c@9+4", ">> moves every clip of the part")
  keys("<lt><lt>")
  eq(layout(t), "a@0+4 b@4+4 c@8+4", "<< moves them back")
  t:clips()[2].start = 4.4
  t:clips()[2]:set_notes({ { pitch = 60, start = 0.1, length = 0.5 } })
  api.undo_checkpoint()
  keys("==")
  eq(
    layout(t) .. " " .. melody(t:clips()[2]),
    "a@0+4 b@4+4 c@8+4 60@0+0.5",
    "== snaps clips and their notes to the grid"
  )
  keys("wglic")
  eq(
    paw.transport.loop_start .. "-" .. paw.transport.loop_end .. tostring(paw.transport.loop_enabled),
    "4-8true",
    "gl loops what the motion covers"
  )
  paw.transport.loop_enabled = false
  keys("cic")
  eq(paw.ui.focused .. paw.keymap.mode, "pianorolli", "c opens a fresh clip for entering notes")
  eq(layout(t), "a@0+4 b@4+4 c@8+4", "in place of the old one, under its name")
  eq(#t:clips()[2]:notes(), 0, "and empty")
  keys("<Esc>")
  paw.ui.focus("arrange")
  paw.cursor.set_beat(0)
  keys("J")
  eq(layout(t), "a@0+8 c@8+4", "J joins the clip with the next")
  keys("S")
  eq(layout(t), "a@0+8 c@8+4", "S at the start of a clip does nothing")
  keys("2lS")
  eq(layout(t), "a@0+2 a@2+6 c@8+4", "S splits at the cursor")
end)

test("the dot, macros, marks, jumps and search repeat and find things", function()
  local t = three_clips()
  keys("x")
  keys("w.")
  eq(layout(t), "c@8+4", ". repeats the last change")
  paw.undo()
  paw.undo()
  keys("0L")
  keys("3.")
  eq(layout(t), "a@4+4 b@4+4 c@8+4", "a count on . replaces the one it had")
  paw.undo()
  paw.undo()
  paw.cursor.set_beat(0)
  keys("jk.")
  eq(layout(t), "a@1+4 b@4+4 c@8+4", "moving the cursor is not a change: . still repeats the one before")
  paw.undo()

  keys("0qqxwq")
  eq(layout(t) .. paw.keymap.getreg("q").keys, "b@4+4 c@8+4xw", "q records keys into a register")
  keys("2@q")
  eq(layout(t), "", "@ plays them, with a count")
  keys("@@")
  eq(layout(t) .. paw.keymap.mode, "n", "@@ plays the last one again, here with nothing left to delete")
  paw.undo()
  paw.undo()
  eq(layout(t), "a@0+4 b@4+4 c@8+4", "a macro is undone in one step")
  keys(":part.volume by=-2<CR>")
  keys("@:")
  eq(t.volume, -4, "@: runs the last command line again")

  paw.cursor.set_beat(0)
  local other = paw.add_part({ name = "Other" })
  other:add_clip({ name = "chorus", start = 16, length = 4 })
  api.undo_checkpoint()
  keys("WmaG$")
  eq(paw.cursor.index() .. "@" .. paw.cursor.beat, "2@20", "G and $ move")
  keys("'a")
  eq(paw.cursor.index() .. "@" .. paw.cursor.beat, "2@4", "'a returns to the mark's beat on the same part")
  keys("G$`a")
  eq(paw.cursor.index() .. "@" .. paw.cursor.beat, "1@4", "`a returns to the mark's part too")
  keys("''")
  eq(paw.cursor.index() .. "@" .. paw.cursor.beat, "2@20", "'' goes back")
  keys("gg0")
  keys("d'a")
  eq(layout(t), "b@4+4 c@8+4", "a mark is a motion for an operator")
  paw.undo()
  keys("/chor<CR>")
  eq(paw.cursor.index() .. "@" .. paw.cursor.beat, "2@16", "/ finds a clip by name")
  keys("<C-o>")
  eq(paw.cursor.index() .. "@" .. paw.cursor.beat, "1@0", "<C-o> goes back to where the search began")
  keys("/other<CR>")
  eq(paw.cursor.index(), 2, "/ finds a part by name")
  keys("9|")
  eq(paw.cursor.beat, 32, "N| goes to a bar")
  keys(":3<CR>")
  eq(paw.cursor.beat, 8, "and so does a number on the command line")
end)

test("half-typed commands show what can follow, and are counted right", function()
  three_clips()
  paw.opt.hint_delay = 0
  paw.keymap.feed("2d3")
  eq(paw.keymap.pending(), "2d3", "what was typed so far")
  eq(paw.keymap.mode, "o", "an operator is waiting")
  local hints, title = paw.keymap.hints()
  local found = {}
  for _, hint in ipairs(hints) do
    found[hint.key] = hint.desc
  end
  eq(found.w, "Start of the next clip", "motions are offered")
  eq(found.i, "+7 more", "and the start of text objects")
  eq(title, "Delete …", "under the operator's name")
  local screen = table.concat(api.ui_snapshot(100, 30), "\n")
  eq(screen:find("Delete …", 1, true) ~= nil and screen:find("PENDING", 1, true) ~= nil, true, "on screen")
  paw.keymap.feed("l")
  eq(paw.keymap.pending() .. paw.keymap.mode, "n", "done")
  eq(layout(paw.parts()[1]), "b@6+2 c@8+4", "2d3l deleted six beats")
  paw.keymap.feed("g")
  hints = paw.keymap.hints()
  eq(hints ~= nil and #hints > 5, true, "a prefix lists its continuations")
  paw.keymap.feed("<Esc>")
  eq(paw.keymap.hints(), nil, "Escape clears them")
  paw.opt.hint_delay = 500
  -- An operator that fails leaves normal mode behind.
  T.expect_error("boom")
  paw.keymap.operator("gz", function() error("boom") end, { view = "arrange", desc = "Fails" })
  local before = paw.ui.messages()[#paw.ui.messages()]
  paw.keymap.feed("gzl")
  eq(paw.keymap.mode .. paw.keymap.pending(), "n", "back to normal after an error")
  local said = paw.ui.messages()[#paw.ui.messages()]
  eq(said ~= before and said.text:find("boom") ~= nil, true, "which is reported")
  paw.keymap.del("gz", { view = "arrange" })
  paw.keymap.del("gz", { view = "arrange", mode = "x" })
end)

-- A clip in the piano roll as a fixture (tests/suite.lua): six notes, and
-- the roll's cursor at `cursor` ("@0" is the arrange view's). Each change is a
-- note that goes ("-60 0+0.5") or comes ("+64 1+0.5").
local RIFF = { "60 0+0.5", "64 0.5+0.5", "67 1+1", "72 1+1", "60 2+0.5", "62 3.1+0.3" }
local function riff(cursor, changes, length)
  local gone, lines = {}, {}
  for _, change in ipairs(changes or {}) do
    if change:sub(1, 1) == "-" then gone[change:sub(2)] = true end
  end
  for _, note in ipairs(RIFF) do
    if not gone[note] then lines[#lines + 1] = note end
  end
  for _, change in ipairs(changes or {}) do
    if change:sub(1, 1) == "+" then lines[#lines + 1] = change:sub(2) end
  end
  return string.format("part T\n clip a 0+%g\n %s\n cursor %s", length or 4, table.concat(lines, "\n "), cursor)
end

test("the piano roll has the same grammar for notes", function()
  paw.opt.grid, paw.opt.note_grid, paw.opt.ripple = 1, 0.25, "off"
  T.check_keys(riff("@0"), "<CR>", riff("60@0"), "<CR> opens the roll on the first note")
  local bar_later = { "+60 4+0.5", "+64 4.5+0.5", "+67 5+1", "+72 5+1", "+60 6+0.5", "+62 7.1+0.3" }
  for _, case in ipairs({
    { "60@0", "w", riff("64@0.5"), "w goes to the next note, whatever its pitch" },
    { "64@0.5", "e", riff("64@0.75"), "e to the last cell of the note" },
    { "64@1", "b", riff("64@0.5"), "b back to where it starts" },
    { "64@0", "dw", riff("64@0", { "-60 0+0.5" }), "dw deletes up to the next note" },
    { "64@0", "dwu", riff("64@0"), "u undoes it in one step" },
    { "60@0", "d4l", riff("60@0", { "-60 0+0.5", "-64 0.5+0.5" }), "a stretch of time takes every pitch in it" },
    { "64@0.5", "yinp", riff("64@1", { "+64 1+0.5" }), "yin and p repeat the note after itself" },
    { "64@0.5", "yinpu", riff("64@1"), "the cursor stays on the note that was repeated" },
    { "64@0", "<C-v>4kWd", riff("68@0", { "-64 0.5+0.5", "-67 1+1" }), "a block takes the pitches it spans" },
    { "60@0", "Vd", riff("60@0", { "-60 0+0.5", "-60 2+0.5" }), "V and d take whole pitches" },
    { "60@0", "$", riff("60@4"), "$ is the end of the clip" },
    { "60@0", "=ie", riff("60@0", { "-62 3.1+0.3", "+62 3+0.5" }), "= snaps notes to the grid" },
    { "60@0", "yibWP", riff("60@4", bar_later, 8), "a bar pasted at the next bar, in a clip that grew" },
    { "60@0", "ggvee<C-a>", riff("72@0", { "-60 0+0.5", "-64 0.5+0.5", "+61 0+0.5", "+65 0.5+0.5" }), "<C-a>" },
    { "60@0", "/c5<CR>", riff("72@1"), "/ finds a note by its name" },
  }) do
    T.check_keys(riff(case[1]), case[2], case[3], case[4])
  end
  local chord, chosen = { "-67 1+1", "-72 1+1" }, { "-67 1+1", "-72 1+1", "+67 1+1 *", "+72 1+1 *" }
  T.check_keys(
    riff("60@0", chosen),
    "x",
    riff("67@1", chord),
    "x deletes the chosen notes, not the note at the cursor, and the cursor goes to where they started"
  )
  local all = {}
  for _, note in ipairs(RIFF) do
    all[#all + 1] = "-" .. note
    all[#all + 1] = "+" .. note .. " *"
  end
  T.check_keys(riff("60@0"), "gA", riff("60@0", all) .. "\nmode x", "gA chooses every note, in visual mode")
  keys("<Esc>")
  keys("glib")
  eq(paw.transport.loop_start .. "-" .. paw.transport.loop_end, "0-4", "gl loops the bar")
  paw.transport.loop_enabled = false
  keys("<C-w>c")
  eq(paw.ui.focused, "arrange", "<C-w>c closes the roll")
end)

test("devices are cut, yanked and pasted in the device panel", function()
  local t = three_clips()
  t:add_device("delay", { mix = 0.7 })
  local other = paw.add_part({ name = "U" })
  api.undo_checkpoint()
  paw.ui.focus("inspector")
  local panel = paw.ui.views:get("inspector")
  panel.row = 1
  keys("yy")
  eq(paw.keymap.getreg().device.kind, "synth", "yy takes the device under the cursor")
  keys("p")
  local kinds = {}
  for i, d in ipairs(t:devices()) do
    kinds[i] = d.kind
  end
  eq(table.concat(kinds, " "), "synth synth delay", "p puts a copy after it")
  eq(t:devices()[2].params.cutoff, 900, "with its settings")
  keys("dd")
  eq(#t:devices(), 2, "dd cuts it")
  paw.cursor.set_part(other)
  keys("p")
  eq(other:devices()[1].params.cutoff, 900, "and p puts it on another part")
  paw.ui.hide("devices")
  paw.ui.focus("arrange")
end)

test("views draw without errors at several sizes, and the screen draws what the project holds", function()
  fresh()
  local t = tone("tone", 4)
  t:add_device("delay")
  for _, name in ipairs({ "mixer", "devices", "pianoroll" }) do
    paw.ui.show(name)
  end
  paw.ui.views:get("pianoroll"):edit(t:clips()[1])
  for _, size in ipairs({ { 120, 40 }, { 80, 24 }, { 30, 8 }, { 4, 2 } }) do
    local rects = paw.ui.arrange(size[1], size[2])
    local total = 0
    for _, r in ipairs(rects) do
      eq(r.x >= 0 and r.y >= 0 and r.x + r.w <= size[1] and r.y + r.h <= size[2], true, r.name .. " fits the screen")
      -- A panel drawn over the others on a narrow screen is meant to overlap.
      if r.after ~= "box" then total = total + r.w * r.h end
    end
    eq(total <= size[1] * size[2], true, "views do not overlap")
  end
  for _, name in ipairs({ "mixer", "devices", "pianoroll" }) do
    paw.ui.hide(name)
  end
  paw.ui.focus("arrange")
  t.name = "Lead Synth"
  paw.cursor.set_part(t)
  local function screen(width, height) return table.concat(api.ui_snapshot(width, height), "\n") end
  local text = screen(100, 30)
  eq(text:find("Lead Synth", 1, true) ~= nil, true, "part name is on screen")
  eq(text:find("Master", 1, true) ~= nil, true, "master part is on screen")
  eq(text:find("120 bpm", 1, true) ~= nil, true, "status line shows the tempo")
  eq(text:find("render failed", 1, true), nil, "no view failed to draw")
  paw.ui.show("devices")
  paw.ui.show("mixer")
  paw.ui.views:get("pianoroll"):edit(t:clips()[1])
  text = screen(140, 50)
  eq(text:find("wave saw", 1, true) ~= nil, true, "the devices view lists each device with its main value")
  eq(text:find("A3", 1, true) ~= nil, true, "piano roll shows note names")
  eq(text:find("cannot draw", 1, true), nil, "no view raised an error")
  -- Tiny screens must not raise either, and drawing garbage is collected safely.
  for _ = 1, 50 do
    screen(12, 4)
  end
  collectgarbage()
  collectgarbage()
  -- A broken view shows its error in place and leaves the others alone.
  paw.ui.view("status", { render = function() error("status is broken") end })
  text = screen(100, 30)
  eq(text:find("status is broken", 1, true) ~= nil, true, "the error is shown")
  eq(text:find("Lead Synth", 1, true) ~= nil, true, "other views still draw")
  package.loaded["paw.views.status"] = nil
  require("paw.views.status")
  for _, name in ipairs({ "mixer", "devices", "pianoroll" }) do
    paw.ui.hide(name)
  end
  paw.ui.focus("arrange")
end)

test("extensions load from a directory", function()
  local dir = scratch .. "/extensions"
  os.execute("mkdir -p '" .. dir .. "/hello/lua'")
  local function write(path, text)
    local f = assert(io.open(path, "w"))
    f:write(text)
    f:close()
  end
  write(dir .. "/hello/lua/hello_lib.lua", "return { greeting = 'hi' }")
  write(dir .. "/hello/init.lua", "paw.command('hello', function() return require('hello_lib').greeting end)")
  write(dir .. "/single.lua", "paw.command('single', function() return 'one file' end)")
  write(dir .. "/broken.lua", "error('boom')")
  paw.ext.load_dir(dir)
  eq(paw.cmd("hello"), "hi", "directory extension with a module")
  eq(paw.cmd("single"), "one file", "single-file extension")
  eq(paw.ext.loaded.broken.ok, false, "a failing extension is recorded")
  eq(paw.ext.loaded.hello.ok, true, "and does not stop the others")
end)

for _, case in ipairs({
  { where = "normal mode", before = "" },
  { where = "visual mode", before = "v" },
  { where = "insert mode", before = "i" },
  { where = "an operator that waits", before = "d" },
  { where = "a count", before = "3" },
  { where = "a mapping that waits", before = "g" },
  { where = "a register that waits for its name", before = '"' },
  { where = "a macro that waits for its name", before = "q" },
  { where = "a mark that waits for its name", before = "m" },
  { where = "a prompt with text", before = ":part.add" },
  { where = "a picker", before = "<leader>ft" },
  { where = "the list of the keys", before = "?" },
}) do
  test("Escape, : and a command that a terminal sends in one burst run the command from " .. case.where, function()
    T.start({ parts = { { name = "A", clips = { { start = 0, length = 4 } } } } })
    rawset(_G, "burst_ran", nil)
    T.after(function() rawset(_G, "burst_ran", nil) end)
    T.input(case.before)
    T.input("<A-:>lua burst_ran = true<CR>", { one_turn = true })
    eq(rawget(_G, "burst_ran"), true, "the command ran")
    eq(paw.keymap.mode, "n", "normal mode")
    eq(paw.keymap.pending(), "", "no key waits")
    eq(paw.ui.float, nil, "no float")
    eq(
      { #paw.parts(), #paw.parts()[1]:clips(), paw.parts()[1].arm or false },
      { 1, 1, false },
      "no letter acted on the song"
    )
  end)
end

for _, case in ipairs({
  {
    where = "a prompt",
    open = ":",
    text = function() return (paw.ui.prompt() or {}).before end,
  },
  {
    where = "a picker",
    open = "<leader>ft",
    text = function() return (api.pick_state() or {}).query end,
  },
}) do
  test("Alt-Backspace deletes the word before the cursor in " .. case.where, function()
    local listener
    T.after(function() paw.off(listener) end)
    for _, reader in ipairs({ "the kernel", "Lua" }) do
      if reader == "Lua" then listener = paw.on("key.pre", function() end) end
      T.start()
      T.input(case.open)
      T.input("one two")
      T.input("<A-BS>")
      eq(case.text(), "one ", "the last word is deleted when the key goes to " .. reader)
      T.input("<A-BS>")
      T.input("<A-BS>")
      eq(case.text(), "", "with no text it stays open")
      T.input("<Esc>")
    end
  end)
end

test("a view of an extension gets the Alt keys that it takes, and Escape and the key for another one", function()
  local got = {}
  local function take(_, key)
    got[#got + 1] = key
    return true
  end
  local function takes(_, key) return key == "<A-d>" end
  paw.ui.view("probe_alt", { modal = true, on_key = take, takes_alt = takes, render = function() end })
  paw.buftype("probealt", {
    create = function() return {} end,
    render = function() end,
    on_key = take,
    takes_alt = takes,
  })
  for _, case in ipairs({
    { open = function() paw.ui.open("probe_alt") end, want = { "<A-d>", "<Esc>", "%" } },
    { open = function() T.keys(":vs probealt://x<CR>") end, want = { "<A-d>", "%" } },
  }) do
    T.start()
    case.open()
    got = {}
    T.input("<A-d>")
    T.input("<A-%>")
    eq(got, case.want, "the keys that the view of " .. paw.ui.focused .. " gets")
  end
end)

test("Escape and u typed fast in insert mode end the insert, then undo it as one step", function()
  local part = T.start({ parts = { { name = "A" } } })[1]
  T.input("imm")
  eq(#part:clips(), 2, "two clips inserted")
  T.input("<A-u>")
  eq({ #part:clips(), paw.keymap.mode }, { 0, "n" }, "the insert is undone")
end)

test(
  "a sequence that matches nothing says so and drops what follows it, and a mapping that ends it still runs",
  function()
    T.start()
    local ran = {}
    paw.keymap.set("<leader>yz", function() ran.mapped = true end, { desc = "test" })
    paw.keymap.set("Q", function() ran.last = (ran.last or 0) + 1 end, { desc = "test" })
    paw.keymap.feed("<leader>yQ")
    eq(ran.last, nil, "the last key did not run alone")
    eq(ran.mapped, nil, "nor the mapping it was heading for")
    eq(paw.keymap.pending(), "", "nothing is left half typed")
    eq(paw.ui.message and paw.ui.message.text, "<Space>yQ is not mapped", "the message says what was typed")
    paw.keymap.set("wm", function() ran.wm = (ran.wm or 0) + 1 end, { desc = "test" })
    paw.keymap.set("wmm", function() ran.wmm = true end, { desc = "test" })
    paw.keymap.feed("wmQ")
    eq(ran.wm, 1, "a complete mapping that is also a prefix runs")
    eq(ran.last, 1, "and the key after it is a new command")
    eq(ran.wmm, nil, "not the longer one")
    paw.keymap.del("<leader>yz")
    paw.keymap.del("Q")
    paw.keymap.del("wm")
    paw.keymap.del("wmm")
  end
)
