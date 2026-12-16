-- MIDI output: a part sends what it plays to a port (crates/paw-engine/src/midi_out.rs).
-- Read back through a port of the program's own MIDI input, on the null
-- audio backend with the sequencer opened anyway.
local T = ...
local test, eq, fails, fresh = T.test, T.eq, T.fails, T.fresh
local api = paw.api

-- Our port's name, told apart by the process id from those of other
-- instances running the suite at the same time, which a route by name
-- could otherwise reach.
local ffi = require("ffi")
pcall(ffi.cdef, "int getpid(void);")
local LOOP = "Loop" .. ffi.C.getpid()

local LIVE = "MIDI goes out and comes back through the system's sequencer, in real time"

local function output_named(name)
  for _, port in ipairs(paw.midi.outputs()) do
    if port.name == name then return port end
  end
end

--- Run `fn` with the sequencer open and a port of ours, "Loop", that the
--- parts can send to and the test hears from. Nil and the reason when the
--- sequencer cannot be opened here.
local function with_loop(fn)
  -- The sequencer is shared by every process of the machine: open no port
  -- of others, so that only what our parts send to our port arrives.
  api.midi_select({})
  api.engine_restart({ midi = true })
  paw.midi.open_port(LOOP)
  local ok, err
  if pcall(T.until_, function() return output_named("paw: " .. LOOP) end, "our port", 4000) then
    ok, err = xpcall(fn, debug.traceback)
  else
    ok, err = true, "skipped: no ALSA sequencer to send MIDI through"
  end
  paw.midi.close_port(LOOP)
  api.engine_restart({})
  api.midi_select(nil)
  if not ok then error(err, 0) end
  return err
end

test("a part sends its notes to a MIDI port in order, a script hears them, and removing the part ends them", function()
  fresh()
  return with_loop(function()
    paw.project.tempo = 120
    local heard = {}
    local handler = paw.on("midi.in", function(event)
      if event.type == "note_on" then heard[#heard + 1] = event.pitch .. "@" .. tostring(event.port) end
    end)
    local t = paw.add_part({ name = "Hardware" })
    t:add_clip({
      start = 0,
      length = 16,
      notes = {
        { pitch = "C4", start = 0, length = 0.5 },
        { pitch = "E4", start = 1, length = 0.5 },
        { pitch = "G4", start = 2, length = 0.5 },
        { pitch = "C5", start = 3, length = 12 },
      },
    })
    t.midi_output = { port = "paw: " .. LOOP, channel = 3 }
    local keys = paw.add_part({ name = "Keys" })
    keys.midi_input = { port = LOOP, channel = 3 }
    keys.armed = true
    paw.transport.record_offset = 0
    paw.transport.record()
    T.until_(function() return paw.transport.position >= 5 end, "the playhead", 15000)
    t:remove()
    T.until_(function() return paw.transport.position >= 8 end, "the playhead", 15000)
    T.stop()
    paw.off(handler)
    eq(
      table.concat(heard, " "),
      ("60@%s 64@%s 67@%s 72@%s"):format(LOOP, LOOP, LOOP, LOOP),
      "a script hears each note, with the port it came in on"
    )
    local clip = keys:clips()[1]
    eq(clip ~= nil, true, "what the part sent came back on its channel")
    local notes = clip:notes()
    table.sort(notes, function(a, b) return a.start < b.start end)
    local pitches = {}
    for i, n in ipairs(notes) do
      pitches[i] = n.pitch
    end
    eq(table.concat(pitches, " "), "60 64 67 72", "the notes, in their order")
    eq(notes[4].length < 4, true, "the held note ended when its part went, not when the song stopped")
  end)
end, { live = LIVE })

test("MIDI output: a part's port and channel are checked, saved and taken away with it", function()
  fresh()
  local t = paw.add_part({ name = "Hardware" })
  fails(function() t.midi_output = { port = "x", channel = 17 } end, "1 to 16", "a channel past 16")
  fails(function() t.midi_output = { channel = 2 } end, nil, "no port")
  t.midi_output = "Some synth"
  eq(
    t.midi_output.port .. " " .. tostring(t.midi_output.channel),
    "Some synth nil",
    "a port by name, each message on its own channel"
  )
  api.undo_checkpoint()
  t.midi_output = { port = "Some synth", channel = 10 }
  api.undo_checkpoint()
  paw.undo()
  eq(t.midi_output.channel, nil, "undo takes a change of MIDI output back")
  paw.redo()
  eq(t.midi_output.channel, 10, "and redo brings it again")
  local path = T.scratch .. "/midi_out"
  paw.project.save(path)
  paw.project.load(path)
  eq(paw.part("Hardware").midi_output.channel, 10, "saved and loaded")
  local copy = paw.part("Hardware"):duplicate()
  eq(copy.midi_output.port, "Some synth", "a copy sends where the original does")
  paw.part("Hardware").midi_output = "none"
  eq(paw.part("Hardware").midi_output, nil, "none takes it away")
  paw.cursor.set_part(copy)
  paw.commands.exec("part.midi_out To synth 5")
  eq(copy.midi_output.port .. " " .. copy.midi_output.channel, "To synth 5", ":part.midi_out sets port and channel")
  eq(paw.frontend.input_menu(copy.id).midi_out[1].label, "None", "the input menu has the outputs, none first")
  paw.frontend.act.choose_input(copy.id, "midi_out", 1)
  eq(copy.midi_output, nil, "None takes it away")
  fresh()
  paw.add_part({ name = "Plain" })
  paw.project.save(path .. "-plain")
  eq(T.folder_text(path .. "-plain"):find("midi-out", 1, true), nil, "a project without it is written as before")
end)
