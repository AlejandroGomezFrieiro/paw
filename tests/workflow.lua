-- Tests of controller learn, markers and regions, takes and loop recording,
-- automation modes, and long files played from the disk. Loaded by
-- tests/suite.lua with its helpers.
local T = ...
local meter = T.meter
local advance = T.advance
local test, eq, near, fails, fresh, render = T.test, T.eq, T.near, T.fails, T.fresh, T.render
local api = paw.api
local until_, until_beat, next_block = T.until_, T.until_beat, T.next_block

local function start() return T.start({ engine = true }) end

local function with_input(fn)
  api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
  local ok, err = xpcall(fn, debug.traceback)
  api.engine_restart({})
  if not ok then error(err, 0) end
end

--- A controller moved to `value` (0 to 1), as a turn of its own.
local function cc(number, value, channel)
  paw.midi.inject({ type = "cc", number = number, value = value, channel = channel or 1 })
  paw.flush()
  api.undo_checkpoint()
end

local function param(device, key)
  for _, p in ipairs(api.device_get(device).param_info) do
    if p.key == key then return p end
  end
end

-- Controller learn -------------------------------------------------------------

test("a controller learns what was moved last, and then moves it", function()
  start()
  local t = paw.add_part({ name = "Lead" })
  local d = t:add_device("synth")
  local p = param(d.id, "attack")
  api.device_set_param(d.id, "attack", p.min)
  paw.flush()
  eq(paw.learn.last.param, "attack", "the parameter moved last is known")
  paw.cmd("learn")
  eq(paw.learn.learning ~= nil, true, "waiting for the controller")
  cc(74, 0.5)
  eq(paw.learn.learning, nil, "its first move binds it")
  local b = paw.learn.bindings()[1]
  eq(b.source .. " " .. b.number .. " " .. b.channel .. " " .. b.param, "cc 74 1 attack", "the binding")
  eq(paw.learn.target_name(b), "Lead › " .. d.name .. " › " .. p.name, "in words")
  cc(74, 1)
  near(api.device_get(d.id).params.attack, p.max, 1e-6, "all the way up")
  cc(74, 0)
  near(api.device_get(d.id).params.attack, p.min, 1e-6, "and down")
  cc(74, 0.5, 2)
  near(api.device_get(d.id).params.attack, p.min, 1e-6, "another channel's controller is another controller")
  cc(75, 1)
  near(api.device_get(d.id).params.attack, p.min, 1e-6, "and so is another number")
end)

test("a bound controller takes hold of a fader only when it reaches it", function()
  start()
  local t = paw.add_part({ name = "Bass" })
  paw.learn.bind({ cc = 7, channel = 1 }, { part = t.id, target = "volume" })
  t.volume = -27 -- the middle of the fader's travel
  paw.flush()
  cc(7, 0.9)
  eq(t.volume, -27, "far from the fader, it does not move it")
  cc(7, 0.8)
  eq(t.volume, -27, "nor on the way")
  cc(7, 0.4)
  near(t.volume, -60 + 66 * 0.4, 1e-6, "once it has passed the fader it has hold of it")
  cc(7, 0.2)
  near(t.volume, -60 + 66 * 0.2, 1e-6, "and moves it")
  cc(7, 0)
  eq(t.volume, -120, "the bottom is silence")
  t.volume = 0
  paw.flush()
  cc(7, 0.1)
  eq(t.volume, 0, "moved by hand since, the fader has to be caught again")
  paw.opt.learn_pickup = false
  cc(7, 0.5)
  near(t.volume, -27, 1e-6, "without pickup the fader jumps to the control")
  paw.opt.learn_pickup = true
  -- Pan, by a word; one binding per target.
  paw.cursor.set_part(t)
  paw.cmd("learn", { "pan" })
  cc(10, 0.5)
  cc(10, 1)
  eq(t.pan, 1, "pan hard right")
  cc(10, 64 / 127)
  eq(t.pan, 0, "the middle of a knob is the middle")
  paw.cmd("learn", { "pan" })
  cc(11, 0.3)
  eq(#paw.learn.bindings(), 2, "learning a target again replaces what moved it")
  paw.cmd("learn.remove", { "pan" })
  eq(#paw.learn.bindings(), 1, "a binding is taken away by what it moves")
  fails(
    function() paw.learn.bind({ cc = 200 }, { part = t.id, target = "volume" }) end,
    "0 to 127",
    "a bad controller number"
  )
end)

test("a sweep of a control is one undo step, and bindings are saved with the project", function()
  start()
  local t = paw.add_part({ name = "Pad" })
  t.volume = -27
  api.undo_checkpoint()
  paw.learn.bind({ cc = 7 }, { part = t.id, target = "volume" })
  api.undo_checkpoint()
  for _, v in ipairs({ 0.5, 0.55, 0.6, 0.65, 0.7 }) do
    cc(7, v)
  end
  near(t.volume, -60 + 66 * 0.7, 1e-6, "swept up")
  paw.undo()
  eq(t.volume, -27, "one undo takes the whole sweep back")
  eq(#paw.learn.bindings(), 1, "and leaves the binding")
  paw.redo()
  near(t.volume, -60 + 66 * 0.7, 1e-6, "one redo brings it back")
  -- Two commands on the same fader are two steps.
  paw.cursor.set_part(t)
  paw.cmd("part.volume", { -3 })
  api.undo_checkpoint()
  paw.cmd("part.volume", { -9 })
  api.undo_checkpoint()
  paw.undo()
  eq(t.volume, -3, "commands are undone one at a time")
  local path = T.scratch .. "/learn"
  paw.project.save(path)
  paw.project.new()
  eq(#paw.learn.bindings(), 0, "a new project has none")
  paw.project.load(path)
  eq(#paw.learn.bindings(), 1, "they come back with the project")
  paw.cmd("learn.clear")
  eq(#paw.learn.bindings(), 0, "cleared")
end)

local PAD_DOWN, PAD_UP = 0x20903c60, 0x20803c00

--- A pad of note 60 on channel 1 pressed (`PAD_DOWN`) or let go (`PAD_UP`), as a turn of its own.
local function pad(word)
  paw.midi.inject_ump({ word })
  paw.flush()
  api.undo_checkpoint()
end

test("a pad learned with :learn command runs the command once for each press", function()
  start()
  T.keys(":learn command transport.toggle<CR>")
  pad(PAD_DOWN)
  eq(paw.learn.learning, nil, "the press binds the pad")
  eq(
    paw.ui.messages()[#paw.ui.messages()].text,
    "note 60 ch 1 now runs :transport.toggle",
    "the message says what the pad does"
  )
  eq(paw.transport.playing, false, "the press that teaches the pad runs nothing")
  pad(PAD_UP)
  pad(PAD_DOWN)
  eq(paw.transport.playing, true, "a press plays")
  pad(PAD_DOWN)
  eq(paw.transport.playing, true, "a pad held down runs the command once")
  pad(PAD_UP)
  eq(paw.transport.playing, true, "letting go runs nothing")
  pad(PAD_DOWN)
  eq(paw.transport.playing, false, "the next press stops")
end)

test("a binding to a command belongs to the project: the project saves it, undo takes it away", function()
  start()
  T.keys(':learn command mark "Verse 1"<CR>')
  pad(PAD_DOWN)
  eq(paw.learn.target_name(paw.learn.bindings()[1]), ':mark "Verse 1"', "the command line as typed")
  paw.undo()
  eq(#paw.learn.bindings(), 0, "one undo takes the binding away")
  paw.redo()
  local path = T.scratch .. "/learn-command"
  paw.project.save(path)
  paw.project.new()
  paw.project.load(path)
  local b = paw.learn.bindings()[1]
  eq(
    b and (b.source .. " " .. b.number .. " " .. b.command),
    'note 60 mark "Verse 1"',
    "it comes back with the project"
  )
end)

test("a press runs its command as an undo step of its own", function()
  start()
  local t = paw.add_part({ name = "Keys" })
  t.volume = -27
  api.undo_checkpoint()
  paw.learn.bind({ cc = 7 }, { part = t.id, target = "volume" })
  paw.learn.bind({ note = 60, channel = 1 }, { target = "command", command = 'mark "Verse 1"' })
  api.undo_checkpoint()
  paw.midi.inject({ type = "cc", number = 7, value = 0.52, channel = 1 })
  paw.midi.inject_ump({ PAD_DOWN })
  paw.flush()
  api.undo_checkpoint()
  eq(paw.marks.get("Verse 1") ~= nil, true, "the press puts the mark")
  paw.undo()
  eq(paw.marks.get("Verse 1"), nil, "one undo takes the mark away")
  near(t.volume, -60 + 66 * 0.52, 1e-6, "and leaves the fader move of the same turn")
end)

test("a press that runs a command draws the whole frame", function()
  start()
  local ran = 0
  paw.command("workflow.private", function() ran = ran + 1 end)
  T.after(function() paw.commands.remove("workflow.private") end)
  paw.learn.bind({ note = 60, channel = 1 }, { target = "command", command = "workflow.private" })
  pad(PAD_UP)
  local asks = api.ui_redraws()
  pad(PAD_DOWN)
  eq({ ran, api.ui_redraws() - asks }, { 1, 1 }, "the command ran, and the press asked for one frame")
  eq(api.ui_whole_asked(), true, "a whole frame")
end)

test("a command that is not there gives a message, not a stack trace", function()
  start()
  T.expect_error("^no command `transport.togle`")
  T.keys(":learn command transport.togle<CR>")
  eq(paw.learn.learning, nil, ":learn refuses a command that is not there")
  paw.learn.bind({ note = 60, channel = 1 }, { target = "command", command = "nosuch.cmd 3" })
  eq(
    paw.learn.target_name(paw.learn.bindings()[1]),
    ":nosuch.cmd 3 (no such command now)",
    ":learn.list shows that it is missing"
  )
  pad(PAD_DOWN)
  eq(
    paw.ui.messages()[#paw.ui.messages()].text,
    "learn: note 60 ch 1 runs `:nosuch.cmd 3`: no command `nosuch.cmd`: `<Space>f:` or `:` and <Tab> find one",
    "the press names the pad, the command line and the reason"
  )
end)

-- Marks and regions ------------------------------------------------------------

test("marks are placed, found, moved and undone, and saved with the project", function()
  start()
  local marks = paw.marks
  eq(#marks.list(), 0, "none to begin with")
  local chorus = marks.add(16, { name = "Chorus" })
  local intro = marks.add(0, { name = "Intro", letter = "i" })
  marks.add(8, {})
  api.undo_checkpoint()
  local names = {}
  for i, m in ipairs(marks.list()) do
    names[i] = marks.label(m) .. "@" .. m.beat
  end
  eq(table.concat(names, " "), "i Intro@0 mark " .. marks.list()[2].id .. "@8 Chorus@16", "in order of time")
  eq(marks.get("chorus").id, chorus.id, "found by name, whatever the case")
  eq(marks.get("Cho").id, chorus.id, "by the start of a name")
  eq(marks.get("i").id, intro.id, "by its letter")
  eq(marks.get("c"), nil, "a letter finds only the mark of that letter")
  eq(marks.next(0).beat .. " " .. marks.prev(16).beat, "8 8", "the next and the one before")
  marks.move(chorus.id, 24)
  marks.update(chorus.id, { name = "Chorus 1" })
  eq(marks.get("Chorus 1").beat, 24, "moved and renamed")
  api.undo_checkpoint()
  paw.undo()
  eq(marks.get("Chorus").beat, 16, "undo puts it back")
  marks.remove(chorus.id)
  eq(#marks.list(), 2, "removed")
  fails(function() marks.add(-1, {}) end, "from 0 up", "a mark before the start")
  local path = T.scratch .. "/marks"
  paw.project.save(path)
  paw.project.new()
  eq(#marks.list(), 0, "a new project has none")
  paw.project.load(path)
  eq(#marks.list(), 2, "they are saved with the project")
end)

test("a mark and a region are drawn on the ruler, and a region over the loop loops by name", function()
  start()
  local t = paw.add_part({ name = "T" })
  t:add_clip({ start = 0, length = 32 })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(8)
  T.keys(":mark Verse<CR>")
  paw.transport.loop_start, paw.transport.loop_end = 4, 12
  paw.cmd("region", { "Bridge" })
  local bridge = paw.regions.find("Bridge")
  eq(bridge.beat .. "+" .. bridge.length, "4+8", "a region over the loop")
  paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 0, 4, false
  paw.cmd("region.loop", { "Bridge" })
  eq(
    paw.transport.loop_start .. " " .. paw.transport.loop_end .. " " .. tostring(paw.transport.loop_enabled),
    "4 12 true",
    "looped"
  )
  paw.transport.loop_enabled = false
  local text = table.concat(api.ui_snapshot(120, 20), "\n")
  eq(text:find("▼Verse", 1, true) ~= nil, true, "a mark's name is on the ruler")
  eq(text:find("▏Bridge", 1, true) ~= nil, true, "and a region's")
  T.keys(":mark.remove<CR>")
  eq(paw.marks.get("Verse"), nil, "removed at the cursor")
end)

test("a region is a range to render", function()
  fresh()
  T.tone("tone", 16)
  paw.project.tempo = 120
  paw.regions.add(2, 2, "A")
  paw.regions.add(8, 4, "B")
  local info = render({ range = "A", tail = 0 })
  near(info.seconds, 1, 0.01, "two beats at 120 are one second")
  fails(function() render({ range = "nowhere" }) end, "no range", "a range that is not there")
end)

-- Takes and loop recording ---------------------------------------------------------

test("recording with the loop on goes round it and keeps every time round as a take", function()
  with_input(function()
    fresh()
    paw.project.tempo = 120
    paw.project.save(T.scratch .. "/takes")
    local mic = paw.add_part({ name = "mic" })
    mic.input, mic.armed = "1", true
    paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 4, 6, true
    paw.transport.seek(4)
    api.undo_checkpoint()
    paw.transport.record()
    until_beat(5.5, 2) -- twice round the second-long loop, and three quarters of a third time
    T.stop()
    paw.flush()
    eq(paw.transport.position >= 4 and paw.transport.position < 6, true, "the song went round the loop")
    local clips = mic:clips()
    eq(#clips, 1, "one clip")
    local c = clips[1]:get()
    eq(c.start .. "+" .. c.length, "4+2", "over the loop")
    local n, active = paw.takes.count(c.id)
    eq(n .. " " .. active, "3 3", "three takes, the last one playing")
    local list = {}
    for i, entry in ipairs(paw.takes.of(c).list) do
      list[i] = paw.takes.content(c, i)
      list[i].name = entry.name
    end
    near(list[1].offset, 0, 0.02, "the first take is the start of the file")
    near(list[2].offset - list[1].offset, 1, 0.02, "the second a loop later")
    near(c.offset - list[2].offset, 1, 0.02, "and the one playing a loop after that")
    eq(list[1].file, c.file, "all in the one file")
    eq(#api.media_list(), 1, "which the project lists once")
    local zoom = paw.opt.zoom
    paw.opt.zoom = 16
    paw.ui.focus("arrange")
    local text = table.concat(api.ui_snapshot(160, 20), "\n")
    paw.opt.zoom = zoom
    eq(text:find("‹3/3›", 1, true) ~= nil, true, "the clip says which take plays")

    -- Choosing takes.
    local playing = c.offset
    eq(paw.takes.select(c.id, 1), list[1].name, "the first take by number")
    near(clips[1].offset, list[1].offset, 1e-9, "plays from where it was recorded")
    paw.cursor.set_part(mic)
    paw.cursor.set_beat(4.5)
    paw.cmd("take", { "next" })
    near(clips[1].offset, list[2].offset, 1e-9, "the next")
    paw.cmd("take", { "prev" })
    paw.cmd("take", { "prev" })
    near(clips[1].offset, playing, 1e-9, "round to the last")
    near(render({ start = 4, ["end"] = 6, tail = 0 }).peak, 10 ^ (-12 / 20), 0.02, "and it plays")

    -- Comping: a cut keeps the takes on both sides, lined up.
    paw.cursor.set_beat(5)
    paw.cmd("clip.split")
    clips = mic:clips()
    eq(#clips, 2, "cut in two")
    eq(paw.takes.count(clips[2].id), 3, "the right half has the takes too")
    paw.takes.select(clips[2].id, 1)
    near(clips[2].offset, list[1].offset + 0.5, 1e-6, "and its first take starts half a second in")
    near(clips[1].offset, playing, 1e-9, "while the left half plays what it played")
    -- Trimming a start moves every take with it.
    paw.frontend.act.trim_clips(clips[1].id, "start", 0.5, true)
    paw.takes.select(clips[1].id, 2)
    near(clips[1].offset, list[2].offset + 0.25, 1e-6, "a trimmed clip's takes are trimmed alike")

    -- Throwing takes away, and putting them on parts.
    paw.takes.remove(clips[1].id)
    eq(table.concat({ paw.takes.count(clips[1].id) }, " "), "2 1", "the playing take removed, the one before plays")
    paw.takes.keep(clips[1].id)
    eq(paw.takes.of(clips[1].id), nil, "kept alone, the clip is a clip again")
    local parts = paw.takes.explode(clips[2].id)
    eq(#parts, 2, "the other takes on parts of their own")
    eq(#parts[1]:clips(), 1, "a clip each")
    near(parts[2]:clips()[1].offset, playing + 0.5, 1e-6, "from where they were lined up")
  end)
end)

test("a take that never went round the loop is one clip, and a lead-in is a clip before the loop", function()
  with_input(function()
    fresh()
    paw.project.tempo = 120
    paw.project.save(T.scratch .. "/takes2")
    local mic = paw.add_part({ name = "mic" })
    mic.input, mic.armed = "1", true
    paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 4, 8, true
    paw.transport.seek(4)
    paw.transport.record()
    until_beat(5.4)
    T.stop()
    paw.flush()
    local clips = mic:clips()
    eq(#clips, 1, "one clip")
    eq(paw.takes.of(clips[1].id), nil, "without takes")
    clips[1]:remove()
    -- Starting a beat before the loop.
    paw.transport.loop_start, paw.transport.loop_end = 4, 6
    paw.transport.seek(3)
    paw.transport.record()
    until_beat(5.5, 1) -- the lead-in, once round, and three quarters of a second time
    T.stop()
    paw.flush()
    clips = mic:clips()
    eq(#clips, 2, "a clip before the loop and one over it")
    local lead, loop = clips[1]:get(), clips[2]:get()
    eq(lead.start .. "+" .. lead.length, "3+1", "the lead-in up to the loop")
    eq(loop.start .. "+" .. loop.length, "4+2", "the loop")
    eq(paw.takes.count(loop.id), 2, "two takes")
    near(paw.takes.content(loop, 1).offset, 0.5, 0.02, "the first begins where the lead-in ends")
  end)
end)

--- A part "mic" that records input 1, which a cable brings back from the
--- output one block late, with the metronome on at 120 beats a minute.
local function cable()
  api.engine_restart({ test_input = { loopback = true, channels = 1 } })
  T.after(function()
    api.engine_restart({})
    paw.transport.metronome = false
  end)
  paw.project.tempo = 120
  paw.transport.metronome, paw.transport.record_offset = true, 0
  local mic = paw.add_part({ name = "mic" })
  mic.input, mic.armed, mic.mute = "1", true, true
  return mic
end

--- The sample, from 0 to 480, at which the click of `beat` starts in a
--- recorded clip, with a point for each sample from 240 samples before it.
local function click_at(clip, beat)
  local peaks = api.clip_peaks(clip.id, 480, beat - clip.start - 0.01, beat - clip.start + 0.01)
  for i, p in ipairs(peaks) do
    if math.max(p[2], -p[1]) > 1e-3 then return i - 1 end
  end
end

test("a click recorded through a cable from the output to the input lands on its beat", function()
  fresh()
  local mic = cable()
  paw.add_part({ name = "bus" }):add_device("compressor", { lookahead = 5 })
  T.next_block(2)
  eq(api.engine_get().latency > 0 and api.engine_get().output_latency > 0, true, "the devices and the cable are late")
  paw.transport.seek(0)
  paw.transport.record()
  until_beat(3.5)
  T.stop()
  paw.flush()
  local clip = mic:clips()[1]:get()
  for _, beat in ipairs({ 1, 2, 3 }) do
    local at = click_at(clip, beat)
    eq(
      at ~= nil and math.abs(at - 240) <= 1,
      true,
      "the click of beat " .. beat .. " at sample " .. tostring(at) .. " of 480"
    )
  end
end)

test("a device added while a take records leaves what was recorded before it on its beat", function()
  fresh()
  local mic = cable()
  T.next_block(2)
  paw.transport.seek(0)
  paw.transport.record()
  until_beat(1.5)
  paw.add_part({ name = "bus" }):add_device("compressor", { lookahead = 5 })
  until_beat(2.5)
  T.stop()
  paw.flush()
  local at = click_at(mic:clips()[1]:get(), 1)
  eq(at ~= nil and math.abs(at - 240) <= 1, true, "the click of beat 1 at sample " .. tostring(at) .. " of 480")
end)

test("notes recorded round the loop are takes too", function()
  with_input(function()
    fresh()
    paw.project.tempo = 120
    local keys = paw.add_part({ name = "keys" })
    keys:add_device("synth", { attack = 0.001, release = 0.01 })
    keys.armed = true
    paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 4, 6, true
    paw.transport.seek(4)
    paw.transport.record()
    until_beat(4.4)
    paw.midi.inject({ type = "note_on", pitch = 60, velocity = 100 })
    until_beat(4.8)
    paw.midi.inject({ type = "note_off", pitch = 60 })
    until_beat(4.6, 1) -- into the second time round
    paw.midi.inject({ type = "note_on", pitch = 64, velocity = 90 })
    until_beat(5)
    paw.midi.inject({ type = "note_off", pitch = 64 })
    until_beat(5.3)
    T.stop()
    paw.flush()
    local clips = keys:clips()
    eq(#clips, 1, "one clip")
    local c = clips[1]:get()
    eq(c.kind .. " " .. c.start .. "+" .. c.length, "midi 4+2", "over the loop")
    eq(table.concat({ paw.takes.count(c.id) }, " "), "2 2", "two takes, the second playing")
    eq(clips[1]:notes()[1].pitch, 64, "the second time round's note plays")
    near(clips[1]:notes()[1].start, 0.6, 0.25, "where it was played in the loop")
    paw.takes.select(c.id, 1)
    eq(clips[1]:notes()[1].pitch, 60, "the first take has the first note")
    near(clips[1]:notes()[1].start, 0.4, 0.25, "where it was played")
    -- A copy to change, with what was there kept.
    local n = paw.takes.new(c.id)
    eq(n, 3, "a third take")
    local list = clips[1]:notes()
    list[1].pitch = 72
    clips[1]:set_notes(list)
    paw.takes.step(c.id, -1)
    eq(clips[1]:notes()[1].pitch, 64, "the take before is as it was")
    paw.takes.step(c.id, 1)
    eq(clips[1]:notes()[1].pitch, 72, "and the copy holds the change")
    -- A cut gives each side the notes of its stretch, in every take.
    paw.cursor.set_part(keys)
    paw.cursor.set_beat(4.5)
    paw.cmd("clip.split")
    clips = keys:clips()
    paw.takes.select(clips[2].id, 1)
    eq(#clips[2]:notes(), 0, "take 1's note was before the cut")
    paw.takes.select(clips[2].id, 2)
    eq(clips[2]:notes()[1].pitch, 64, "take 2's is after it")
    near(clips[2]:notes()[1].start, 0.1, 0.25, "counted from the cut")
  end)
end)

-- Counting in and punching in ----------------------------------------------------

test("a count-in counts a bar before the take, which starts on the beat where the playhead was", function()
  with_input(function()
    fresh()
    paw.project.tempo = 120
    paw.project.save(T.scratch .. "/countin")
    local mic = paw.add_part({ name = "mic" })
    mic.input, mic.armed = "1", true
    paw.cmd("countin", { "1" })
    eq(paw.opt.count_in .. " " .. paw.transport.count_in, "1 1", "the option, and the kernel told of it")
    paw.transport.seek(4)
    paw.transport.record()
    eq(api.transport_get().counting, 4, "a bar of four beats to count")
    eq(paw.frontend.state(paw.frontend.revision).counting, 4, "the window is told")
    local t = until_(function()
      local now = api.transport_get()
      return now.counting <= 3 and now
    end, "the count to go down")
    eq(t.counting >= 1, true, "counting down: " .. t.counting)
    eq(t.position, 4, "the playhead waits where it was")
    eq(t.playing, true, "the transport is busy")
    paw.ui.focus("arrange")
    local text = table.concat(api.ui_snapshot(160, 20), "\n")
    eq(text:find("count %d") ~= nil, true, "the status line counts")
    t = until_(function()
      local now = api.transport_get()
      return now.counting == 0 and now.position > 4 and now
    end, "the count to end and the song to play")
    T.stop()
    paw.flush()
    local played = paw.transport.position - 4
    local clips = mic:clips()
    eq(#clips, 1, "a take")
    local c = clips[1]:get()
    eq(c.start, 4, "on the beat where the playhead was")
    eq(c.offset, 0, "from the start of its file, as without a count")
    near(c.length, played, 0.05, "holding what was played after the count and nothing of it")
    -- Stopping, or Esc, while it counts calls the take off.
    paw.transport.seek(12)
    api.undo_checkpoint()
    local edits = paw.project.get().edits
    paw.transport.record()
    next_block(5)
    T.stop()
    paw.flush()
    eq(#mic:clips(), 1, "stopped during the count: no take")
    eq(paw.transport.recording, false, "and record mode is off")
    eq(paw.transport.position, 12, "the playhead stays")
    paw.transport.record()
    next_block(5)
    paw.keymap.feed("<Esc>")
    paw.flush()
    eq(paw.transport.playing, false, "Esc calls the count off")
    eq(#mic:clips(), 1, "with nothing recorded")
    eq(paw.project.get().edits, edits, "and nothing changed")
    -- Punching in by hand while playing is not counted.
    paw.transport.play()
    advance(50)
    paw.transport.recording = true
    eq(api.transport_get().counting, 0, "punched in by hand: no count")
    T.stop()
    paw.cmd("countin", { "off" })
    eq(paw.transport.count_in, 0, "off")
    paw.cmd("countin")
    eq(paw.opt.count_in, 1, "toggled back to the last count")
    paw.opt.count_in = 0
  end)
end)

test("a punched take records from the punch in to the punch out while the song plays on", function()
  with_input(function()
    fresh()
    paw.project.tempo = 120
    local path = T.scratch .. "/punch"
    paw.project.save(path)
    local mic = paw.add_part({ name = "mic" })
    mic.input, mic.armed = "1", true
    paw.cmd("punch", { "2", "2" })
    local t = api.transport_get()
    eq(
      t.punch_start .. " " .. t.punch_end .. " " .. tostring(t.punch_enabled),
      "4 8 true",
      "bar 2, as the loop counts bars"
    )
    paw.transport.seek(2)
    paw.transport.record()
    until_beat(9.2) -- from beat 2 to past beat 9
    eq(paw.transport.playing and paw.transport.position > 8, true, "the song plays on past the punch out")
    T.stop()
    paw.flush()
    local clips = mic:clips()
    eq(#clips, 1, "one clip")
    local c = clips[1]:get()
    eq(c.start .. "+" .. c.length, "4+4", "over the punch range exactly")
    eq(c.offset, 0, "from the start of its file")
    near(api.clip_source_length(c.id), 4, 0.001, "whose file holds the range and no more")
    near(render({ start = 4, ["end"] = 8, tail = 0 }).peak, 10 ^ (-12 / 20), 0.02, "it sounds over the range")
    eq(render({ start = 0, ["end"] = 4, tail = 0 }).peak < 1e-6, true, "and not before it")
    -- Punched again: a take of the clip, which keeps the first as a take.
    paw.transport.seek(2)
    paw.transport.record()
    until_beat(8.4)
    T.stop()
    paw.flush()
    clips = mic:clips()
    eq(#clips .. " " .. table.concat({ paw.takes.count(clips[1].id) }, " "), "1 2 2", "one clip, the new take playing")
    near(render({ start = 4, ["end"] = 8, tail = 0 }).peak, 10 ^ (-12 / 20), 0.02, "one take sounds")
    -- Started inside the range: at once, up to the punch out.
    clips[1]:remove()
    paw.transport.seek(6)
    paw.transport.record()
    until_beat(8.8)
    T.stop()
    paw.flush()
    c = mic:clips()[1]:get()
    eq(c.start .. "+" .. c.length, "6+2", "from the playhead to the punch out")
    -- Started after it: nothing, and it says so.
    mic:clips()[1]:remove()
    paw.transport.seek(9)
    paw.transport.record()
    paw.flush()
    eq(tostring(paw.ui.message and paw.ui.message.text):find("past the punch out") ~= nil, true, "it says so")
    next_block(10)
    T.stop()
    paw.flush()
    eq(#mic:clips(), 0, "and records nothing")
    -- Kept with the project, as the loop is.
    paw.project.save(path)
    paw.project.new()
    eq(paw.transport.punch_enabled, false, "a new project has none")
    paw.project.load(path)
    t = api.transport_get()
    eq(t.punch_start .. " " .. t.punch_end .. " " .. tostring(t.punch_enabled), "4 8 true", "loaded again")
    local s = paw.frontend.state(-1)
    eq(
      s.project.punch_start .. " " .. s.project.punch_end .. " " .. tostring(s.project.punch_enabled),
      "4 8 true",
      "and the window is told"
    )
    -- Toggled, and drawn on the ruler.
    paw.cmd("punch")
    eq(paw.transport.punch_enabled, false, "toggled off")
    paw.cmd("punch")
    eq(paw.transport.punch_enabled, true, "and on")
    paw.ui.focus("arrange")
    local text = table.concat(api.ui_snapshot(160, 20), "\n")
    eq(text:find("punch 2", 1, true) ~= nil, true, "the status line says where")
    paw.frontend.act.set_punch_edge("end", 12.3)
    eq(paw.transport.punch_end, 12, "an edge dragged lands on the grid")
    paw.frontend.act.set_punch(16, 9.9)
    eq(paw.transport.punch_start .. " " .. paw.transport.punch_end, "10 16", "a range drawn")
    paw.transport.punch_enabled = false
  end)
end)

test("notes punched in are kept inside the range and cut at the punch out", function()
  start()
  paw.project.tempo = 120
  local keys = paw.add_part({ name = "keys" })
  keys:add_device("synth", { attack = 0.001, release = 0.01 })
  keys.armed = true
  paw.transport.punch_start, paw.transport.punch_end, paw.transport.punch_enabled = 4, 6, true
  paw.transport.seek(3)
  paw.transport.record()
  until_beat(3.4) -- before the punch in
  paw.midi.inject({ type = "note_on", pitch = 60, velocity = 100 })
  until_beat(3.8)
  paw.midi.inject({ type = "note_off", pitch = 60 })
  until_beat(4.6) -- inside
  paw.midi.inject({ type = "note_on", pitch = 64, velocity = 90 })
  until_beat(6.8) -- past the punch out, still held
  paw.midi.inject({ type = "note_off", pitch = 64 })
  until_beat(7.2)
  T.stop()
  paw.flush()
  local clips = keys:clips()
  eq(#clips, 1, "one clip")
  local c = clips[1]:get()
  eq(c.kind .. " " .. c.start .. "+" .. c.length, "midi 4+2", "over the punch range")
  local notes = clips[1]:notes()
  eq(#notes, 1, "the note before the punch in is left out")
  eq(notes[1].pitch, 64, "the one inside is kept")
  near(notes[1].start, 0.6, 0.25, "where it was played")
  near(notes[1].start + notes[1].length, 2, 1e-9, "and cut at the punch out")
  paw.transport.punch_enabled = false
end)

test("punching with the loop on keeps every time through the punch range as a take", function()
  with_input(function()
    fresh()
    paw.project.tempo = 120
    paw.project.save(T.scratch .. "/punchloop")
    local mic = paw.add_part({ name = "mic" })
    mic.input, mic.armed = "1", true
    paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 0, 4, true
    paw.transport.punch_start, paw.transport.punch_end, paw.transport.punch_enabled = 1, 3, true
    paw.transport.seek(0)
    paw.transport.record()
    until_beat(3.5, 2) -- twice round the two-second loop, and through the range a third time
    T.stop()
    paw.flush()
    local clips = mic:clips()
    eq(#clips, 1, "one clip")
    local c = clips[1]:get()
    eq(c.start .. "+" .. c.length, "1+2", "over the punch range")
    eq(table.concat({ paw.takes.count(c.id) }, " "), "3 3", "a take each time through it, the last playing")
    local list = { paw.takes.content(c, 1), paw.takes.content(c, 2) }
    near(list[1].offset, 0, 1e-6, "the first from the start of the file")
    near(list[2].offset, 1, 1e-4, "the second right after it: only the range was captured")
    near(c.offset, 2, 1e-4, "and the one playing after that")
    near(api.clip_source_length(c.id), 2, 0.001, "where the file ends")
    -- One step from comping: the takes as lanes.
    paw.cursor.set_part(mic)
    paw.cmd("take.lanes")
    eq(paw.takes.lane_count(mic.id), 3, "every pass shows at once")
    paw.takes.show_lanes(mic.id, false)
    paw.transport.loop_enabled, paw.transport.punch_enabled = false, false
  end)
end)

-- Take lanes and comping ------------------------------------------------------------

--- A part with an audio clip of eight beats whose three takes are three
--- stretches of one file, the third playing.
local function three_takes()
  local source = T.tone("source", 32)
  paw.project.tempo = 120
  local wav = render({ tail = 0, bits = 32 })
  source:remove()
  local t = paw.add_part({ name = "vox" })
  local clip = t:add_clip({ file = wav.path, start = 0, length = 8, offset = 8 })
  api.clip_takes_set(clip.id, {
    active = 3,
    list = {
      { name = "vox.1", content = { kind = "audio", file = wav.path, offset = 0, gain = 0 } },
      { name = "vox.2", content = { kind = "audio", file = wav.path, offset = 4, gain = -6 } },
      { name = "vox.3" },
    },
  })
  return t, clip, wav
end

test("a drag across a take lane makes that take play over the stretch, as one undo step", function()
  start()
  local t, clip = three_takes()
  local act = paw.frontend.act
  eq(act.take_lanes(t.id), true, "the take lanes are shown")
  paw.flush()
  local s = paw.frontend.state(-1)
  eq(s.parts[1].take_rows, 3, "three lanes under the clips")
  eq(s.clips[1].take_rows[2].name, "vox.2", "each take by name")
  api.undo_checkpoint()
  eq(act.comp(t.id, 1, 2.2, 5.9, false), 1, "one piece given take 1")
  api.undo_checkpoint()
  local clips = t:clips()
  local shape = {}
  for i, c in ipairs(clips) do
    shape[i] = c.start .. "+" .. c.length .. ":" .. select(2, paw.takes.count(c.id))
  end
  eq(table.concat(shape, " "), "0+2:3 2+4:1 6+2:3", "cut on the grid at both ends, take 1 between")
  near(clips[2].offset, 1, 1e-9, "take 1 lined up: two beats into its stretch of the file")
  near(clips[3].offset, 8 + 3, 1e-9, "while take 3 plays on after it")
  paw.undo()
  eq(#t:clips(), 1, "one undo step undoes it all")
  paw.redo()
  -- Swiping back joins the pieces again.
  eq(act.comp(t.id, 3, 2, 6, false), 1, "take 3 back over the stretch")
  clips = t:clips()
  eq(#clips, 1, "the pieces are one clip again")
  eq(clips[1].start .. "+" .. clips[1].length .. " " .. clips[1].offset, "0+8 8", "the clip as it was")
  eq(paw.takes.count(clips[1].id), 3, "with every take")
  -- Two takes side by side, then one over both.
  act.comp(t.id, 1, 0, 4)
  act.comp(t.id, 2, 4, 8)
  eq(#t:clips(), 2, "two pieces")
  near(t:clips()[2].offset, 4 + 2, 1e-9, "take 2 lined up after the cut")
  act.comp(t.id, 2, 0, 8)
  eq(#t:clips(), 1, "one take over both: one clip")
  eq(select(2, paw.takes.count(t:clips()[1].id)), 2, "playing take 2")
  near(t:clips()[1].gain, -6, 1e-9, "with its gain")
  -- A click chooses the take of the piece under the pointer.
  act.comp(t.id, 3, 4, 8)
  eq(act.take_click(t.id, 3, 1) ~= nil, true, "a click on lane 3")
  eq(#t:clips(), 1, "which then carries straight on into its neighbour")
  eq(act.comp(t.id, 1, 3.3, 3.31, false), 1, "too short a drag is a click")
  eq(#t:clips(), 1, "the whole piece under it gets the take")
  eq(select(2, paw.takes.count(t:clips()[1].id)), 1, "take 1")
  -- Off the grid with Shift.
  act.comp(t.id, 2, 1.3, 2.7, true)
  local starts = {}
  for i, c in ipairs(t:clips()) do
    starts[i] = c.start
  end
  eq(table.concat(starts, " "), "0 1.3 2.7", "exactly where it was dragged")
  -- Clips without takes are left alone.
  local plain = t:add_clip({ file = clip.file, start = 10, length = 4 })
  eq(act.comp(t.id, 2, 9, 13), 0, "a clip without takes is not comped")
  eq(plain.start .. "+" .. plain.length, "10+4", "nor cut")
end)

test("the window draws other takes from their own files, and the terminal shows the lanes", function()
  start()
  local t, clip, wav = three_takes()
  local peaks = api.media_peaks(wav.path, 0, 1, 16)
  eq(#peaks, 16, "a waveform of a stretch of any file")
  eq(peaks[8][2] > 0.1, true, "with the sound in it")
  eq(#api.media_peaks(wav.path, 0, 0, 16), 0, "nothing of no time")
  fails(function() api.media_peaks(wav.path, 0, 1, 1e9) end, "at most", "too many points")
  -- What take 2 would play is what the clip plays once it is chosen.
  local preview = paw.frontend.take_preview(clip.id, 2, 64)
  eq(#preview, 64 * 3, "a point for each")
  paw.takes.select(clip.id, 2)
  local own = paw.frontend.peaks(clip.id, 64)
  local same = true
  for i = 1, #own do
    same = same and math.abs(own[i] - preview[i]) < 1e-6
  end
  eq(same, true, "a take's picture is its sound, gain and all")
  -- MIDI takes give their notes.
  local keys = paw.add_part({ name = "keys" })
  local m = keys:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 1, length = 1 } } })
  paw.takes.new(m.id)
  m:set_notes({ { pitch = 72, start = 0, length = 2 } })
  local flat = paw.frontend.take_preview(m.id, 1, 0)
  eq(table.concat(flat, " "), "1 1 60", "take 1's notes")
  -- The terminal: a row for each take under the part, the one that plays lit.
  paw.cursor.set_part(t)
  paw.keymap.feed("zt")
  eq(paw.takes.lanes_shown(t.id), true, "zt shows them")
  paw.ui.focus("arrange")
  local text = table.concat(api.ui_snapshot(160, 30), "\n")
  eq(text:find("take 3", 1, true) ~= nil, true, "a row for each take")
  eq(text:find("vox.1", 1, true) ~= nil, true, "named")
  paw.keymap.feed("zt")
  eq(paw.takes.lanes_shown(t.id), false, "and hides them")
end)

test("comping notes joins the pieces back exactly when the same take plays across them", function()
  start()
  local t = paw.add_part({ name = "comp" })
  local function beats(pitch)
    local notes = {}
    for i = 0, 7 do
      notes[i + 1] = { pitch = pitch, start = i, length = 1 }
    end
    return notes
  end
  local clip = t:add_clip({ start = 0, length = 8, notes = beats(60) })
  paw.takes.new(clip.id)
  clip:set_notes(beats(72))
  eq(paw.takes.comp(t.id, 1, 2, 4), 1, "take 1 over two beats")
  eq(#t:clips(), 3, "three pieces")
  eq(paw.takes.comp(t.id, 2, 0, 8), 3, "take 2 over the lot")
  local clips = t:clips()
  eq(#clips, 1, "one clip again")
  eq(#clips[1]:notes(), 8, "with every note")
  eq(clips[1]:notes()[3].pitch .. " " .. clips[1]:notes()[3].start, "72 2", "in its place")
  paw.takes.select(clips[1].id, 1)
  local notes = clips[1]:notes()
  eq(#notes .. " " .. notes[8].pitch .. " " .. notes[8].start, "8 60 7", "and the other take whole too")
end)

-- Automation modes --------------------------------------------------------------

test("a part's automation mode says what moving a control writes", function()
  fresh()
  api.engine_restart({})
  local t = T.tone("tone", 64)
  eq(t.automation, "read", "parts read to begin with")
  fails(function() t.automation = "sideways" end, "automation", "a mode that is not one")
  -- Read: a move writes nothing.
  paw.transport.seek(0)
  paw.transport.play()
  until_beat(0.1)
  t.volume = -6
  until_beat(0.3)
  T.stop()
  eq(t:lane("volume"), nil, "in read mode a move writes nothing")
  -- Latch: from the first move until the song stops.
  t.automation = "latch"
  paw.transport.seek(0)
  paw.transport.play()
  until_beat(0.2)
  t.volume = -12
  until_beat(2)
  local late = paw.transport.position
  until_beat(late + 0.1)
  T.stop()
  paw.flush()
  local lane = t:lane("volume")
  eq(lane ~= nil, true, "in latch mode a move makes a lane")
  near(lane:value_at(late), -12, 0.001, "and holds until the song stops, long after the move")
  -- Touch: while it is moved, then the lane takes over again.
  lane:set_points({ { 0, -20 }, { 64, -20 } })
  t.automation = "touch"
  paw.transport.seek(0)
  paw.transport.play()
  until_beat(0.2)
  local touched = paw.transport.position
  t.volume = -3
  -- A control in touch mode is let go 600 ms after its last move.
  advance(250)
  local during = paw.transport.position
  advance(1100) -- let go: no move for longer than the release time
  local after = paw.transport.position
  T.stop()
  paw.flush()
  near(lane:value_at(touched + 0.1), -3, 0.001, "written while it was touched")
  near(lane:value_at(during - 0.05), -3, 0.001, "held")
  near(lane:value_at(after), -20, 0.001, "and back on the lane once it was let go")
  near(lane:value_at(60), -20, 0.001, "the rest of the lane is as it was")
  -- Held by hand, it writes for as long as it is held.
  lane:set_points({ { 0, -20 }, { 64, -20 } })
  paw.transport.seek(0)
  paw.transport.play()
  until_beat(0.1)
  api.automation_hold(t.id, "volume", nil, nil, true)
  t.volume = -9
  advance(1100) -- held for longer than the release time
  local held = paw.transport.position
  until_beat(held + 0.1)
  api.automation_hold(t.id, "volume", nil, nil, false)
  until_beat(held + 0.7)
  local released = paw.transport.position
  T.stop()
  paw.flush()
  near(lane:value_at(held), -9, 0.001, "held under the hand, it keeps writing without a move")
  near(lane:value_at(released), -20, 0.001, "and is let go when the hand is")
  -- Write: everything the lanes move, moved or not.
  lane:set_points({ { 0, -20 }, { 2, -40 }, { 64, -20 } })
  t.volume = -1
  t.automation = "write"
  paw.transport.seek(0)
  paw.transport.play()
  until_beat(2.6)
  local written = paw.transport.position
  T.stop()
  paw.flush()
  near(lane:value_at(written - 0.2), -1, 0.001, "write mode writes the fader over the lane without a move")
  -- Off: the lanes stay and do not play.
  t.automation = "read"
  lane:set_points({ { 0, -60 }, { 64, -60 } })
  t.volume = 0
  local quiet = render({ tail = 0, start = 0, ["end"] = 4 }).peak
  t.automation = "off"
  local loud = render({ tail = 0, start = 0, ["end"] = 4 }).peak
  eq(loud > quiet * 100, true, "with automation off the fader is what counts")
  eq(#lane:points(), 2, "and the lane is kept")
  -- The command steps through the modes, and the header says which.
  paw.cursor.set_part(t)
  paw.cmd("automation", { "touch" })
  eq(t.automation, "touch", "set by command")
  paw.cmd("automation")
  eq(t.automation, "latch", "without a word, the next in turn")
  paw.cmd("automation", { "read", "all" })
  eq(t.automation, "read", "on every part")
  local path = T.scratch .. "/modes"
  t.automation = "touch"
  paw.project.save(path)
  paw.project.load(path)
  eq(paw.parts()[1].automation, "touch", "the mode is saved with the project")
end)

-- Long files played from the disk ---------------------------------------------------

test("a long file is played from the disk, sample for sample as from memory", function()
  fresh()
  api.engine_restart({})
  -- Twelve seconds of a tone: more than a megabyte decoded.
  T.tone("source", 24)
  paw.project.tempo = 120
  local wav = render({ tail = 0, bits = 16 })
  local was = api.media_store()
  local function song()
    paw.project.new()
    paw.project.tempo = 120
    local t = paw.add_part({ name = "long" })
    local clip = t:add_clip({ file = wav.path, start = 0 })
    return t, clip
  end
  api.media_store(0)
  local _, in_memory = song()
  local length = in_memory.length
  eq(api.media_list()[1].on_disk, false, "held in memory when the limit is off")
  local a = render({ tail = 0, bits = 16 })
  api.media_store(1)
  local t, clip = song()
  eq(api.media_list()[1].on_disk, true, "past the limit it is played from the disk")
  near(clip.length, length, 1e-6, "as long as ever")
  local b = render({ tail = 0, bits = 16 })
  eq(T.read_file(b.path) == T.read_file(a.path), true, "and renders the same bytes")
  eq(#clip:peaks(64), 64, "its waveform is drawn as any other's")
  -- It plays in real time, from the middle too.
  paw.transport.seek(12)
  paw.transport.play()
  until_(function() return meter(t) > 0.05 end, "the long file to be heard while playing")
  T.stop()
  -- Kept between runs: the next time it is not decoded again.
  local _, dir = api.media_store()
  local kept = 0
  for _, entry in ipairs(api.read_dir(dir)) do
    if entry.name:match("%.meta$") then kept = kept + 1 end
  end
  eq(kept >= 1, true, "the decoded sound is in the cache directory")
  api.media_store(0)
  api.media_store(1)
  song()
  eq(api.media_list()[1].on_disk, true, "and is found there again")
  -- At another rate than the engine's, the converted sound is kept the same way.
  api.engine_restart({ sample_rate = 44100 })
  local _, other = song()
  eq(api.media_list()[1].on_disk, true, "still from the disk at another rate")
  local c = render({ tail = 0, bits = 16 })
  near(c.peak, a.peak, 0.01, "and as loud")
  near(other.length, length, 0.01, "and as long")
  api.engine_restart({})
  api.media_store(was)
end)

-- What the window is told, and what it asks for ---------------------------------------

test("the window is told of takes, automation modes and lanes shown as rows", function()
  start()
  local t = paw.add_part({ name = "T" })
  local clip = t:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.takes.new(clip.id)
  t.automation = "latch"
  eq(paw.frontend.act.lane_rows(t.id), true, "the lanes are shown as rows")
  paw.flush()
  local s = paw.frontend.state(-1)
  eq(s.parts[1].automation, "latch", "the part's automation mode")
  eq(#s.parts[1].lane_rows, 1, "a part with no lanes got one for its fader, shown as a row")
  eq(s.clips[1].takes .. "/" .. s.clips[1].take, "2/2", "a clip's takes, and which plays")
  paw.frontend.act.hide_lane_rows(s.parts[1].lane_rows[1])
  paw.flush()
  local again = paw.frontend.state(s.revision)
  eq(again.project ~= nil, true, "hiding the rows is news to the window")
  eq(#again.parts[1].lane_rows, 0, "hidden")
  -- A control held under the pointer, as the window says it.
  t.automation = "touch"
  paw.transport.play()
  until_beat(0.1)
  paw.frontend.act.hold(t.id, "volume", 0, "", true)
  advance(900) -- held for longer than the release time
  local held = paw.transport.position
  paw.frontend.act.hold(t.id, "volume", 0, "", false)
  until_beat(held + 0.4)
  T.stop()
  paw.flush()
  near(t:lane("volume"):value_at(held - 0.2), t.volume, 0.001, "held, the fader is written without a move")
  paw.learn.start({ part = t.id, target = "pan" })
  eq(paw.frontend.state(paw.frontend.revision).modal.learning, "T › pan", "what is waiting for a controller")
  paw.learn.cancel()
end)

test("the window's render dialog renders a region, and leaving saves first when asked", function()
  fresh()
  api.engine_restart({})
  T.tone("tone", 16)
  paw.project.tempo = 120
  local region = paw.regions.add(4, 4, "Hook")
  paw.transport.loop_start, paw.transport.loop_end = 0, 8
  local d = paw.frontend.render_dialog()
  local names = {}
  for i, r in ipairs(d.ranges) do
    names[i] = r.name
  end
  eq(table.concat(names, " "), "song loop region:" .. region.id, "what can be rendered")
  eq(d.path:match("[^/]+$"), "untitled.wav", "to a file named after the project")
  local out = T.scratch .. "/dialog"
  paw.frontend.act.render({ path = out .. ".wav", range = "region:" .. region.id, format = "flac", bits = 32, tail = 0 })
  until_(function() return not paw.render.status() end, "the render to finish", 60000)
  eq(
    #T.read_file(out .. ".flac") > 1000,
    true,
    "the region was rendered, as the format chosen and not as the path was typed"
  )
  fails(function() paw.frontend.act.render({ path = "", range = "song" }) end, "name a file", "no file named")
  -- Leaving: a project with a file is saved, and then left.
  local path = T.scratch .. "/leave"
  paw.project.save(path)
  paw.add_part({ name = "more" })
  paw.flush()
  api.undo_checkpoint()
  eq(paw.frontend.closing().modified, true, "there are changes to save")
  paw.frontend.act.leave("save", "new")
  eq(#paw.parts(), 0, "a new project")
  paw.project.load(path)
  eq(#paw.parts(), 2, "and the changes were saved first")
end)

test("a take chosen over a selected stretch plays there alone", function()
  start()
  local t = paw.add_part({ name = "comp" })
  local function beats(pitch)
    local notes = {}
    for i = 0, 7 do
      notes[i + 1] = { pitch = pitch, start = i, length = 1 }
    end
    return notes
  end
  local clip = t:add_clip({ start = 0, length = 8, notes = beats(60) })
  paw.takes.new(clip.id)
  clip:set_notes(beats(72)) -- the second take, the one playing, is an octave up
  paw.cursor.set_part(t)
  paw.cursor.set_beat(2)
  api.undo_checkpoint()
  T.keys("vll")
  local sel = paw.selection.extent()
  paw.cmd("take", { "1" })
  api.undo_checkpoint()
  eq(paw.keymap.mode, "n", "back in normal mode")
  local clips = t:clips()
  eq(#clips, 3, "the clip is cut at both ends of the stretch")
  local function pitches(c)
    local out = {}
    for i, n in ipairs(c:notes()) do
      out[i] = n.pitch
    end
    return table.concat(out, " ")
  end
  eq(
    clips[2].start .. " " .. clips[2].start + clips[2].length,
    sel.c0 .. " " .. sel.c1,
    "the middle piece is the stretch"
  )
  eq(pitches(clips[2]):find("72") == nil and #clips[2]:notes() > 0, true, "which plays the first take")
  eq(
    pitches(clips[1]):find("60") == nil and pitches(clips[3]):find("60") == nil,
    true,
    "while what is around it plays on as it did"
  )
  eq(paw.takes.count(clips[1].id) .. " " .. paw.takes.count(clips[3].id), "2 2", "and every piece keeps both takes")
  paw.takes.select(clips[3].id, 1)
  eq(#clips[3]:notes(), clips[3].length, "lined up: the last piece's first take has a note a beat")
  api.undo_checkpoint()
  paw.undo()
  paw.undo()
  eq(#t:clips(), 1, "one undo for the choice of take, one for the cut and the comp")
end)

test("saving names a project after its file, and what is edited after it is not saved", function()
  fresh()
  eq(paw.project.name, "untitled", "a new project has no name of its own")
  paw.add_part({ name = "one" })
  local path = T.scratch .. "/My song"
  paw.project.save(path)
  eq(paw.project.name, "My song", "saved, it is called what its file is")
  eq(paw.project.modified, false, "and has nothing unsaved")
  -- In the same turn as the save: this is not in the file.
  paw.add_part({ name = "two" })
  eq(paw.project.modified, true, "an edit after the save is a change to save")
  api.undo_checkpoint()
  paw.undo()
  eq(#paw.parts() .. " " .. paw.project.name, "1 My song", "undoing it goes back to what was saved, name and all")
  eq(paw.project.modified, false, "which has nothing unsaved")
  paw.project.name = "Renamed"
  paw.project.save(T.scratch .. "/another file")
  eq(paw.project.name, "Renamed", "a name given by hand is kept")
  paw.project.load(path)
  eq(paw.project.name .. " " .. #paw.parts(), "My song 1", "the file holds the name and what was saved")
end)
