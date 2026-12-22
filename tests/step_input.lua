-- Tests of step input in the piano roll (`I`, paw/step.tl and
-- paw/roll_draw.tl): keys of a MIDI controller, sent with paw.midi.inject
-- from test ports of the null backend. Loaded by tests/suite.lua.
local T = ...
local meter = T.meter
local eq, fresh, melody = T.eq, T.fresh, T.melody
local api = paw.api
local draw = paw.roll_draw
local roll = paw.ui.views:get("pianoroll")

local function test(name, fn)
  T.test(name, function()
    local ok, err = xpcall(fn, debug.traceback)
    paw.keymap.feed("<Esc><Esc>")
    while paw.ui.float do
      paw.ui.close()
    end
    paw.keymap.feed("<Esc>")
    paw.step.learn_cancel()
    for _, b in ipairs(paw.step.bindings()) do
      if not b.saved then paw.step.unbind(b.source) end
    end
    paw.step.use()
    api.midi_test_ports({})
    roll:set_step(nil)
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
    if not ok then error(err, 0) end
  end)
end

--- A part with an empty clip, open in the piano roll on C4 at its start,
--- and a controller on the port "Test Keys" (and pads on "Test Pads").
local function empty(device)
  fresh()
  paw.ui.focus("arrange")
  paw.opt.note_grid, paw.opt.velocity = 0.25, 100
  api.midi_test_ports({ "Test Keys", "Test Pads" })
  local part = paw.add_part({ name = "Lead" })
  part:add_device(device or "synth")
  local clip = part:add_clip({ name = "tune", start = 0, length = 4 })
  api.undo_checkpoint()
  paw.ui.show("pianoroll")
  paw.ui.focus("pianoroll")
  roll:edit(clip)
  roll:set(60, 0)
  roll:set_step(nil)
  return clip, part
end

local function down(pitch, velocity, port)
  paw.midi.inject({ type = "note_on", pitch = pitch, velocity = velocity or 100, port = port or "Test Keys" })
end
local function up(pitch, port) paw.midi.inject({ type = "note_off", pitch = pitch, port = port or "Test Keys" }) end
--- A key played and released.
local function play(pitch, velocity, port)
  down(pitch, velocity, port)
  up(pitch, port)
  paw.flush()
end

local function velocities(clip)
  local out = {}
  for i, n in ipairs(clip:notes()) do
    out[i] = n.pitch .. ":" .. n.velocity
  end
  return table.concat(out, " ")
end

test(
  "step input: I, keys and chords from the controller, = the step, Space, Backspace, Escape one undo step",
  function()
    local clip = empty()
    T.typed("I")
    eq(draw.stepping(), true, "I in normal mode starts step input")
    eq(draw.label():match("^STEP"), "STEP", "the title says STEP: " .. draw.label())
    play(60, 90)
    eq(select(2, draw.text()), "60@0+0.25", "a key enters a note one step long, at the caret")
    down(64, 80)
    down(67, 70)
    paw.flush()
    eq(draw.label(), "STEP holding E4 G4", "the title names the keys held")
    up(64)
    up(67)
    paw.flush()
    eq(
      table.concat({ draw.text() }, " | "),
      "60@0+0.25 | 64@0.25+0.25 67@0.25+0.25",
      "keys held together are one chord"
    )
    T.typed("<A-=>8")
    eq(select(2, draw.text()), "64@0.25+0.5 67@0.25+0.5", "<A-=> sets the length of the chord")
    play(72)
    eq(select(2, draw.text()), "72@0.75+0.5", "and of the notes that follow")
    T.typed("<Space>2")
    play(74)
    eq(
      table.concat({ draw.text() }, " | "):match("72.*$"),
      "72@0.75+0.5 74@1.75+0.5 | 74@2.25+0.5",
      "Space rests one step; a count enters the key that many times"
    )
    T.typed("<BS>")
    eq(select(2, draw.text()), "74@1.75+0.5", "Backspace takes back the note entered last")
    T.typed("<Esc>")
    eq(paw.ui.message.text, "added 5 notes to tune", "Escape writes them")
    eq(melody(clip), "60@0+0.25 64@0.25+0.5 67@0.25+0.5 72@0.75+0.5 74@1.75+0.5", "all the notes")
    eq(velocities(clip):match("^60:90 64:80 67:70"), "60:90 64:80 67:70", "with the velocity of each key")
    T.typed("u")
    eq(#clip:notes(), 0, "one undo step")
  end
)

test("step input: k j move the pitch of the note entered last, and Alt-k bends it", function()
  local clip = empty()
  T.typed("I")
  play(64)
  T.typed("2k<A-k>")
  eq(paw.statusline.mode_name(), "STEP", "the pill says STEP")
  T.typed("<Esc>")
  eq(melody(clip), "66@0+0.25", "k moves the note a semitone up")
  local bend
  for _, c in ipairs(clip:controls()) do
    if c.type == "bend" then bend = c.value * 48 end
  end
  eq(bend, 1, "Alt-k bends it at its end")
end)

test("step input: I in the pencil, the part's port only, and nothing while playing", function()
  local clip, part = empty()
  part.midi_input = { port = "Test Keys" }
  T.typed("il")
  T.typed("I")
  play(64, 100, "Test Pads")
  eq(select(2, draw.text()), "60@0+0.5", "I in the pencil keeps the pen; a key of another port does not enter")
  play(64)
  eq(table.concat({ draw.text() }, " | "), "60@0+0.5 | 64@0.5+0.25", "a key of the part's port enters after the pen")
  paw.transport.play()
  paw.flush()
  eq(draw.label(), "STEP (paused: playing)", "while the song plays, the keys only sound")
  play(65)
  paw.transport.stop()
  paw.flush()
  eq(select(2, draw.text()), "64@0.5+0.25", "and enter nothing")
  T.typed("I")
  eq(draw.stepping(), false, "I again turns step input off")
  play(65)
  eq(select(2, draw.text()), "64@0.5+0.25", "and the keys enter nothing")
  T.typed("<Esc>")
  eq(melody(clip), "60@0+0.5 64@0.5+0.25", "the notes drawn and played")
end)

test("step input: with no MIDI input, I starts it, names the letter keys and opens no list", function()
  empty()
  api.midi_test_ports({})
  T.input("I")
  eq(T.last_message(), "step input: type c d e f g a b, or play a MIDI key. Esc writes the notes", "the message")
  eq(paw.ui.float, nil, "no list opens")
  eq(draw.stepping(), true, "step input is on")
  play(62)
  eq(select(2, draw.text()), "62@0+0.25", "and a key that arrives later enters")
end)

-- Step input by name: letters, capitals, intervals ---------------------------

--- Each row types its keys from `I` in an empty clip of a part named
--- Bass, in D minor: the roll opens it on F2, the middle of a bass.
local BY_NAME = {
  { keys = "I=84d2f2a<Esc>", want = "38@0+0.5 38@0.5+0.5 38@1+0.5 38@1.5+0.5 41@2+0.5 41@2.5+0.5 45@3+0.5 45@3.5+0.5" },
  { keys = "I=4dFA<Esc>", want = "38@0+1 41@0+1 45@0+1" },
  { keys = "I=4d<A-3><A-5>2.<Esc>", want = "38@0+1 41@0+1 45@0+1 38@1+1 41@1+1 45@1+1 38@2+1 41@2+1 45@2+1" },
  { keys = "I=4b<Esc>", want = "46@0+1", why = "b in D minor is B flat, three letters above F2" },
  { keys = "I=4d#e,<Esc>", want = "39@0+1 28@1+1" },
  { keys = "I=4dFA#<Esc>", want = "38@0+1 41@0+1 46@0+1", why = "# raises the note added last, not the chord" },
  { keys = "I=4dFA'<Esc>", want = "38@0+1 41@0+1 57@0+1", why = "' raises the note added last, not the chord" },
  { keys = "I=4d=2f<Esc>", want = "38@0+1 41@1+2", why = "= sets the value of the next notes, as a score editor" },
  { keys = "I=4d<A-=>2f<Esc>", want = "38@0+2 41@2+2", why = "<A-=> sets the value of the last note and the next" },
  { keys = "I=4D<Esc>", want = "", said = "a capital or Alt and a digit adds to the last note: type its letter first" },
  { keys = "I=4c'''''''C<Esc>", want = "120@0+1", said = "no C fits above C9: G9 is the highest note" },
  { keys = "I=4c'''''''<A-8><Esc>", want = "120@0+1", said = "no interval of 8 fits above C9: G9 is the highest note" },
  { keys = "I=16300c<Esc>", count = 256, said = "a count of the pencil is at most 256: 300 is cut to 256" },
}

test("step input: letters enter notes by name in the key, capitals and Alt digits add to the chord", function()
  for i, row in ipairs(BY_NAME) do
    fresh()
    paw.ui.focus("arrange")
    paw.harmony.set_key("D minor")
    local part = paw.add_part({ name = "Bass" })
    local clip = part:add_clip({ name = "riff", start = 0, length = 4 })
    api.undo_checkpoint()
    paw.ui.show("pianoroll")
    paw.ui.focus("pianoroll")
    roll:edit(clip)
    roll:set_step(nil)
    eq(roll.pitch, 41, "row " .. i .. ": an empty clip of a bass opens on F2")
    T.input(row.keys)
    if row.count then
      eq(#clip:notes(), row.count, "row " .. i .. ": " .. row.keys)
    else
      eq(melody(clip), row.want, "row " .. i .. ": " .. row.keys .. (row.why and (": " .. row.why) or ""))
    end
    if row.said then
      eq(T.said(row.said), true, "row " .. i .. ": the message")
    else
      T.input("u")
      eq(melody(clip), "", "row " .. i .. ": one u takes the notes back")
    end
  end
  local high = paw.add_part({ name = "Odd" })
  high.meta = { range = { low = 72, high = 96 } }
  roll:edit(high:add_clip({ name = "high", start = 0, length = 4 }))
  eq(roll.pitch, 84, "an empty clip of a part whose own range has no C4 opens in its middle, C6")
  T.input("I")
  eq(
    draw.label():match("· D minor · vel %w+ · from the keys$") ~= nil,
    true,
    "the title names the key and the source: " .. draw.label()
  )
end)

-- Controls of the controller (paw.step.bind, :step.learn, :step.controls) ------

local function pedal(pressed, port)
  paw.midi.inject({ type = "cc", number = 64, value = pressed and 1 or 0, port = port or "Test Keys" })
  paw.flush()
end

-- An instrument that sounds from its first note on.
local NOTED = [[
local dsp = require("paw.dsp")
local dev = dsp.device { category = "instrument" }
local level = 0
function dev.process(b)
  for i = 0, b.nevents - 1 do
    if b.events[i].type == dsp.NOTE_ON then level = 0.5 end
  end
  for i = 0, b.frames - 1 do b.left[i], b.right[i] = level, level end
end
return dev
]]

local function bound(action)
  for _, b in ipairs(paw.step.bindings()) do
    if b.action == action then return b end
  end
end

test("step input: :step.learn keeps the control in the file; --clean reads and writes none", function()
  local file = T.scratch .. "/step-controls.json"
  paw.step.use(file)
  empty()
  T.typed(":step.learn back<CR>")
  play(37, 100, "Test Pads")
  eq(api.json_decode(T.read_file(file)).bindings[2].action, "back", "written to the file")
  paw.step.unbind(bound("back").source)
  paw.step.load()
  eq(bound("back").source.note, 37, "read from the file again")
  eq(api.env().clean, true, "the suite runs with --clean")
  paw.step.use()
  eq(paw.step.file, nil, "with --clean there is no file")
  eq(bound("back"), nil, "and nothing is read")
  T.typed(":step.learn back<CR>")
  play(37, 100, "Test Pads")
  eq(bound("back").saved, true, "a control learned")
  eq(io.open(api.env().state_dir .. "/step-controls.json"), nil, "is written nowhere")
end)

test("step input: :step.controls lists the controls, and Alt-d removes one from the file", function()
  local file = T.scratch .. "/step-controls-list.json"
  paw.step.use(file)
  empty()
  T.typed(":step.learn rest<CR>")
  play(36, 100, "Test Pads")
  T.typed(":step.controls<CR>")
  local state = paw.pick.state()
  eq(state.title, "Step input controls", "the list opens")
  local lines = table.concat(state.matches, "\n")
  eq(lines:find("cc 64 (pedal)", 1, true) ~= nil, true, "with the pedal: " .. lines)
  eq(lines:find("C2 (note 36)", 1, true) ~= nil, true, "and the pad learned")
  paw.keymap.feed("note 36")
  paw.keymap.feed("<A-d>")
  paw.keymap.feed("<Esc>")
  local saved = api.json_decode(T.read_file(file)).bindings
  eq(#saved, 1, "the file keeps one control")
  eq(saved[1].cc, 64, "the pedal")
end)

test("step input: the pedal rests with no key held, and ties the keys held", function()
  local clip = empty()
  T.typed("I")
  pedal(true)
  pedal(false)
  eq(draw.label():match("^STEP rest"), "STEP rest", "the title says what the pedal did: " .. draw.label())
  down(60)
  paw.flush()
  pedal(true)
  pedal(false)
  up(60)
  paw.flush()
  eq(select(2, draw.text()), "60@0.25+0.5", "a rest of one step, then the pedal held with C4 makes it a step longer")
  T.typed("<Esc>")
  eq(melody(clip), "60@0.25+0.5", "Escape writes it")
  T.typed("u")
  eq(#clip:notes(), 0, "one undo step")
end)

test("step input: :step.learn binds a pad, which then rests and reaches no part", function()
  local dir = T.scratch .. "/step-noted"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/step_noted.lua", NOTED)
  paw.luadev.add_dir(dir)
  local clip, part = empty("lua:step_noted")
  T.typed(":step.learn tie<CR><Esc>")
  eq(paw.step.learning, nil, "Esc stops the wait")
  T.typed(":step.learn rest<CR>")
  play(36, 100, "Test Pads")
  eq(
    paw.ui.message.text,
    "Test Pads ch 1 C2 (note 36) now does rest in step input",
    "learned by port, channel and note"
  )
  T.typed("I")
  play(36, 100, "Test Pads")
  eq(draw.label():match("^STEP rest"), "STEP rest", "the pad rests: " .. draw.label())
  T.next_block(20)
  eq(meter(part) <= 0.005, true, "the Lua device on the part got no note")
  play(36, 100, "Test Keys")
  T.until_(function() return meter(part) > 0.02 end, "the key of the other port to sound")
  T.typed("<Esc>")
  eq(melody(clip), "36@0.25+0.25", "a rest, then C2 from the keyboard")
end)

test("step input: a control that types keys sets the step to an eighth triplet", function()
  empty()
  paw.step.bind({ port = "Test Pads", note = 40 }, { keys = "=8t" })
  T.typed("I")
  play(40, 100, "Test Pads")
  eq(draw.label():find("(=8t)", 1, true) ~= nil, true, "the STEP title shows it: " .. draw.label())
end)

test("step input: an action that the target does not have says so", function()
  empty()
  paw.step.target("bare", {
    active = function() return true end,
    note = function() end,
    release = function() end,
    actions = {},
  })
  T.after(function()
    paw.step.untarget("bare")
    paw.step.refresh()
  end)
  paw.step.refresh()
  paw.step.bind({ port = "Test Pads", note = 50 }, "legato")
  play(50, 100, "Test Pads")
  eq(paw.ui.message.text, "not here: legato", "the control says it")
end)
