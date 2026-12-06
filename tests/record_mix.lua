-- Recording, mixing, the master, sends, rendering and the engine, driven
-- with the real keys and commands. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local keys, until_, until_beat = T.keys, T.until_, T.until_beat

local start = T.start

--- The last message paw gave.
local function said()
  local m = paw.ui.messages[#paw.ui.messages]
  return m and m.text or ""
end

local function screen(w, h) return table.concat(api.ui_snapshot(w or 120, h or 30), "\n") end

test("the cursor reaches the master: j after the last part, $ and l in the mixer, /master", function()
  start()
  local a, b = paw.add_part({ name = "Drums" }), paw.add_part({ name = "Bass" })
  paw.cursor.set_part(a)
  keys("G")
  eq(paw.cursor.part_id(), b.id, "G goes to the last part")
  keys("j")
  eq(paw.cursor.part_id(), 0, "j from the last part goes to the master")
  eq(paw.cursor.on_master(), true, "the cursor is on the master")
  keys("j")
  eq(paw.cursor.part_id(), 0, "and stays there")
  keys("aLimiter<CR>")
  eq(paw.master:devices()[1] and paw.master:devices()[1].kind, "limiter", "a adds a device to the master")
  keys("3-")
  eq(paw.master.volume, -3, "- lowers the master's fader")
  T.expect_error("^the master part has no clips")
  keys(":clip.add length=4<CR>")
  eq(#paw.master:clips(), 0, "the master takes no clips")
  eq(said():find("master part has no clips") ~= nil, true, "and says so: " .. said())
  keys("dd")
  eq(#paw.parts(), 2, "dd does not remove the master")
  eq(said():find("master") ~= nil, true, "and says why: " .. said())
  keys("k")
  eq(paw.cursor.part_id(), b.id, "k from the master goes back to the last part")
  keys("gg/mast<CR>")
  eq(paw.cursor.part_id(), 0, "/ finds the master by name")
  keys("k")
  -- With a count, j stops on the master too; an operator keeps to the parts.
  keys("gg5j")
  eq(paw.cursor.part_id(), 0, "5j goes no further than the master")
  keys("ggVj")
  eq(paw.selection.extent().r1, 2, "a selection keeps to the parts")
  keys("<Esc>")

  -- In the mixer the master is the last strip.
  paw.cursor.set_part(a)
  keys("<leader>mm")
  eq(paw.ui.focused, "mixer", "Space mm shows the mixer")
  keys("$")
  eq(paw.cursor.part_id(), 0, "$ goes to the master's strip")
  keys("h")
  eq(paw.cursor.part_id(), b.id, "h goes back to the last part's")
  keys("l")
  eq(paw.cursor.part_id(), 0, "l from the last strip goes to the master's")
  keys("+")
  eq(paw.master.volume, -2, "+ raises the master's fader")
  eq(screen():find("volume %-2") ~= nil, true, "the title bar names the master's fader")
  keys("0/master<CR>")
  eq(paw.cursor.part_id(), 0, "/ finds the master's strip")
  keys("0V$")
  local sel = paw.selection.extent()
  eq(sel.r0 .. "-" .. sel.r1, "1-2", "V$ selects the parts' strips, not the master's")
  keys("<Esc>")
  keys("$dd")
  eq(#paw.parts() .. " " .. paw.cursor.part_id(), "2 0", "dd on the master's strip removes nothing")
  eq(said():find("master", 1, true) ~= nil, true, "and says so: " .. said())
  keys("<A-j>")
  eq(said():find("master part stays", 1, true) ~= nil, true, "Alt-j does not move the master: " .. said())
  keys("<Esc>")
  paw.ui.focus("arrange")
  keys("Gyyj")
  keys("p")
  eq(#paw.parts(), 3, "p on the master pastes the part")
  eq(paw.parts()[3].name, "Bass", "after the last part")
end)

test(
  "R records from the cursor, the stop key and Esc end a take that one u removes, and the classic keys keep the roll",
  function()
    local start_options = paw.option.snapshot()
    do
      start()
      api.engine_restart({
        test_input = { frequency = 440, level = -12, channels = 2 },
        test_midi = { "Keys A" },
      })
      T.after(function() api.engine_restart({}) end)
      T.after(function() paw.opt.count_in = 0 end)
      paw.opt.count_in = 0
      paw.project.save(T.scratch .. "/rfromcursor.json")
      local gtr = paw.add_part({ name = "Guitar" })
      paw.cursor.set_part(gtr)
      keys("Isignal 1<CR>")
      keys("r")
      paw.transport.seek(0)
      keys("3|")
      eq(paw.cursor.beat, 8, "3| puts the cursor at bar 3")
      keys("R")
      until_(function() return paw.transport.recording and paw.transport.playing end, "the recording")
      until_beat(8.6)
      keys("<leader><Space>")
      T.until_recorded()
      local clips = gtr:clips()
      eq(#clips, 1, "the take is a clip")
      eq(
        math.abs(clips[1].start - 8) < 0.01,
        true,
        "it starts at the cursor, not at the playhead (" .. clips[1].start .. ")"
      )
    end
    do
      paw.option.restore(start_options)
      start()
      api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
      T.after(function() api.engine_restart({}) end)
      T.after(function() paw.opt.count_in = 0 end)
      paw.opt.count_in = 0
      local gtr = paw.add_part({ name = "Guitar" })
      paw.cursor.set_part(gtr)
      keys("Isignal 1<CR>")
      keys("r")
      keys("R")
      until_(function() return paw.transport.take ~= nil and paw.transport.playing end, "the take")
      local take = paw.transport.take
      until_beat(paw.transport.position + 0.6)
      local recorded
      local listener = paw.once("transport.recorded", function(e) recorded = e.take end)
      T.after(function() paw.off(listener) end)
      keys("<leader><Space>")
      -- The key returned before the engine let go of the take: no clip yet.
      eq(paw.transport.playing, false, "the song stopped")
      eq(paw.transport.take, nil, "and the take ended")
      eq(api.transport_get().closing .. " " .. #gtr:clips(), "1 0", "its clip is not made in the key")
      until_(function() return recorded ~= nil end, "the event of the take")
      eq(recorded, take, "the event names the take")
      local clips = gtr:clips()
      eq(#clips .. " " .. clips[1].kind, "1 audio", "the take is a clip")
      eq(api.transport_get().closing, 0, "and no take closes")
      keys("u")
      eq(#gtr:clips(), 0, "one u removes the take")
      eq(#paw.parts(), 1, "and nothing more")
    end
    do
      paw.option.restore(start_options)
      start()
      -- Back to the backend that ran before: the next test plays on it.
      local backend = api.engine_get().backend
      api.engine_restart({ backend = "null", test_input = { frequency = 440, level = -12, channels = 2 } })
      T.after(function() api.engine_restart({ backend = backend }) end)
      T.after(function() paw.opt.count_in = 0 end)
      paw.opt.count_in = 0
      local gtr = paw.add_part({ name = "Guitar" })
      paw.cursor.set_part(gtr)
      keys("Isignal 1<CR>")
      keys("r")
      local function record()
        keys("R")
        until_(function() return paw.transport.take ~= nil and paw.transport.playing end, "the take")
        until_beat(paw.transport.position + 0.6)
        return paw.transport.take
      end
      for _, view in ipairs({ "arrange", "pianoroll", "mixer" }) do
        paw.ui.focus(view)
        local take = record()
        local before = #gtr:clips()
        keys("<Esc>")
        eq(
          paw.transport.playing or paw.transport.recording,
          false,
          "Esc in the " .. view .. " stops the song and record mode"
        )
        eq(said(), "recording stopped: take " .. take .. " kept (u removes it)", "and names the take")
        T.until_recorded()
        eq(#gtr:clips(), before + 1, "the take is a clip")
        keys("u")
        eq(#gtr:clips(), before, "one u removes it")
      end

      -- A selection goes first; the take goes on until the next Esc.
      paw.ui.focus("arrange")
      record()
      keys("v")
      keys("<Esc>")
      eq(paw.keymap.mode .. " " .. tostring(paw.transport.recording), "n true", "the first Esc only ends the selection")
      keys("<Esc>")
      eq(paw.transport.playing, false, "the second one stops the take")
      T.until_recorded()

      -- With nothing recording, Esc leaves the song playing.
      keys("<leader><Space>")
      until_(function() return paw.transport.playing end, "the song")
      keys("<Esc>")
      eq(paw.transport.playing, true, "Esc does not stop the song")
      paw.transport.stop()
    end
    do
      paw.option.restore(start_options)
      start()
      api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
      T.after(function() api.engine_restart({}) end)
      T.after(function()
        paw.opt.count_in, paw.opt.keys = 0, "default"
      end)
      paw.opt.count_in, paw.opt.keys = 0, "classic"
      local gtr = paw.add_part({ name = "Guitar" })
      paw.cursor.set_part(gtr)
      keys("Isignal 1<CR>")
      keys("r")
      paw.ui.focus("pianoroll")
      keys("R")
      until_(function() return paw.transport.take ~= nil and paw.transport.playing end, "the take")
      until_beat(paw.transport.position + 0.6)
      local take = paw.transport.take
      keys("<Esc>")
      eq(paw.transport.recording, false, "Esc ends the take")
      eq(paw.ui.focused, "pianoroll", "and the piano roll keeps the keys")
      eq(said(), "recording stopped: take " .. take .. " kept (u removes it)", "and names the take")
      T.until_recorded()
      keys("<Esc>")
      eq(paw.ui.focused ~= "pianoroll", true, "the next Esc leaves the piano roll")
    end
  end
)

test("<Space><Space> plays from the cursor, and a playhead put by hand does not hold in the next project", function()
  local start_options = paw.option.snapshot()
  do
    start()
    T.after(function() paw.opt.play_from = "cursor" end)
    paw.transport.seek(0)
    paw.flush()
    keys("201|")
    eq(paw.cursor.beat, 800, "the cursor is 200 bars ahead")
    keys("<leader><Space>")
    T.until_recorded()
    eq(paw.transport.playing, true, "plays")
    eq(paw.transport.position >= 800, true, "from the cursor, not from the playhead at 0 ")
    keys("<leader><Space>")
    T.until_recorded()
    eq(paw.transport.playing, false, "stops")
    eq(paw.cursor.beat, 800, "the cursor did not move by itself")
    eq(paw.transport.position >= 800, true, "the playhead stays where it stopped")
    keys("gs")
    paw.flush()
    eq(paw.transport.position, 0, "gs puts the playhead at the start")
    keys("<leader><Space>")
    T.until_recorded()
    eq(paw.transport.position < 10, true, "a playhead put by hand is where play starts")
    keys("<leader><Space>")
    T.until_recorded()
    keys("l")
    keys("<leader><Space>")
    T.until_recorded()
    eq(paw.transport.position >= 800, true, "the cursor moved: play starts there again")
    keys("<leader><Space>")
    T.until_recorded()
    paw.transport.seek(0)
    keys("<S-CR>")
    paw.flush()
    eq(paw.transport.position < 10, true, "Shift-Enter plays from the playhead")
    keys("<leader><Space>")
    T.until_recorded()
    paw.opt.play_from = "playhead"
    paw.transport.seek(0)
    keys("<leader><Space>")
    T.until_recorded()
    eq(paw.transport.position < 10, true, "play_from=playhead: from the playhead")
    keys("<leader><Space>")
    T.until_recorded()
    keys("<S-CR>")
    paw.flush()
    eq(paw.transport.position >= 800, true, "play_from=playhead: Shift-Enter plays from the cursor")
    keys("<leader><Space>")
    T.until_recorded()
    paw.opt.play_from = "cursor"
  end
  do
    paw.option.restore(start_options)
    start()
    keys("201|")
    keys("gs")
    paw.flush()
    start()
    keys("201|")
    keys("<leader><Space>")
    T.until_recorded()
    eq(paw.transport.position >= 800, true, "play starts from the cursor")
    keys("<leader><Space>")
    T.until_recorded()
  end
end)

test("the fader: - on a part above +6 dB goes down a dB, not to +6", function()
  start()
  local t = paw.add_part({ name = "Loud" })
  paw.cursor.set_part(t)
  keys("grv=12<CR>")
  eq(t.volume, 12, "grv types a level above the fader's travel")
  keys("-")
  eq(t.volume, 11, "- in the arrange view goes down one dB")
  keys("+")
  eq(t.volume, 11, "+ does not raise it, above the fader's travel")
  keys("<leader>mm-")
  eq(t.volume, 10, "- in the mixer goes down one dB")
  keys("<Esc>")
  t.volume = 5
  keys("3+")
  eq(t.volume, 6, "+ stops at the top of the travel, +6 dB")
  keys("grv=30<CR>")
  eq(t.volume, 24, "a typed level stops at the engine's limit, +24 dB")
end)

test("K on a MIDI part with no instrument says it has none, and how to add one", function()
  start()
  local t = paw.add_part({ name = "Keys" })
  t:add_clip({ start = 0, length = 4, notes = { { pitch = "C4", start = 0, length = 1 } } })
  paw.cursor.set_part(t)
  keys("K")
  local text = screen()
  paw.ui.close()
  eq(text:find("no instrument", 1, true) ~= nil, true, "K says the part has no instrument")
  eq(text:find("Press `a`", 1, true) ~= nil, true, "and how to add one")
  t:add_device("synth")
  keys("K")
  text = screen()
  paw.ui.close()
  eq(text:find("no instrument", 1, true), nil, "with a synth it says nothing of the kind")
end)

--- A null engine with a MIDI port `Keys A`, put back when the test ends.
local function keyboard()
  api.engine_restart({ test_midi = { "Keys A" } })
  T.after(function() api.engine_restart({}) end)
end

--- Whether the part sounds when a key is played on the keyboard.
local function plays(part)
  -- What it played before dies away first.
  until_(function() return T.meter(part) <= 0.005 end, "what " .. part.name .. " played before to die away")
  paw.midi.inject({ type = "note_on", pitch = 60, velocity = 110, port = "Keys A", channel = 1 })
  -- Heard within 50 blocks of the engine (about half a second of sound),
  -- however slowly the machine runs them.
  local heard = false
  for _ = 1, 50 do
    T.next_block(1)
    if T.meter(part) > 0.02 then
      heard = true
      break
    end
  end
  paw.midi.inject({ type = "note_off", pitch = 60, port = "Keys A", channel = 1 })
  T.next_block(5)
  return heard
end

test(
  "the selected instrument part plays the keyboard without arming, and step input's part while another is armed",
  function()
    local start_options = paw.option.snapshot()
    do
      start()
      keyboard()
      local was = paw.opt.midi_follows_selection
      T.after(function() paw.opt.midi_follows_selection = was end)
      local piano, bass = paw.add_part({ name = "Piano" }), paw.add_part({ name = "Bass" })
      paw.cursor.set_part(piano)
      keys("aSynth<CR>")
      eq(piano:devices()[1].kind, "synth", "a adds an instrument")
      eq(piano.armed or piano.monitor, false, "the part is not armed or monitored")
      eq(plays(piano), true, "the selected part plays the keyboard")
      bass:add_device("synth")
      keys("j")
      eq(plays(piano), false, "j to another part: the piano no longer plays")
      eq(plays(bass), true, "the bass does")
      keys("k")
      bass.armed = true
      paw.flush()
      eq(plays(piano), false, "with a part armed, only the armed part plays")
      bass.armed = false
      keys(":set midi_follows_selection false<CR>")
      eq(paw.opt.midi_follows_selection, false, ":set turns it off")
      eq(plays(piano), false, "and the selected part no longer plays")
      keys("<A-i>")
      eq(piano.monitor, true, "Alt-i monitors the input")
      eq(plays(piano), true, "and a monitored part plays the keyboard")
      eq(#piano:clips(), 0, "it records nothing")
    end
    do
      paw.option.restore(start_options)
      start()
      keyboard()
      local piano, bass = paw.add_part({ name = "Piano" }), paw.add_part({ name = "Bass" })
      piano:add_device("synth")
      bass:add_device("synth")
      bass.armed = true
      T.after(function()
        paw.keymap.feed("<Esc><Esc>")
        paw.ui.hide("pianoroll")
        api.engine_midi_filter("test", nil)
      end)
      local clip = piano:add_clip({ start = 0, length = 4 })
      paw.ui.show("pianoroll")
      paw.ui.focus("pianoroll")
      paw.ui.views:get("pianoroll"):edit(clip)
      keys("I")
      paw.flush()
      eq(plays(piano), true, "with step input on (I), the clip's part plays although the bass is armed")
      local heard = {}
      local handler = paw.on("midi.in", function(e) heard[#heard + 1] = e end)
      T.after(function() paw.off(handler) end)
      api.engine_midi_filter("test", { { port = "Keys A", note = 60 } })
      eq(plays(piano), false, "a filtered key does not sound")
      eq(plays(bass), false, "not on the armed part either")
      eq(heard[1] and heard[1].filtered, true, "scripts still hear it, marked filtered")
      api.engine_midi_filter("test", nil)
      eq(plays(piano), true, "without the filter it sounds again")
      keys("<Esc>")
      paw.flush()
      eq(plays(piano), false, "after Esc, the armed part has the keyboard again")
    end
  end
)

test(":send, :bus.new, :loudness and :click set what they say, each one undo step", function()
  local start_options = paw.option.snapshot()
  do
    start()
    local a, b, c = paw.add_part({ name = "Vox" }), paw.add_part({ name = "Gtr" }), paw.add_part({ name = "Reverb" })
    paw.cursor.set_part(a)
    keys(":send Reverb -9<CR>")
    eq(a.sends[1].level, -9, ":send adds the send")
    keys(":send Reverb<CR>")
    eq(a.sends[1].level, -9, ":send again with no level leaves it")
    eq(said(), "Vox already sends to Reverb at -9 dB: unchanged", "and says so")
    keys(":send Reverb -4<CR>")
    eq(#a.sends .. " " .. a.sends[1].level, "1 -4", ":send with a level sets the send's level")
    eq(said(), "Vox ↗ Reverb now at -4 dB (was -9)", "and says what it was")
    -- A selection of parts: each one sends.
    keys("ggVj:send Reverb -12<CR>")
    eq(a.sends[1].level .. " " .. b.sends[1].level, "-12 -12", ":send on a selection acts on each part")
    eq(said():find("^2 parts") ~= nil, true, "and names each: " .. said())
    keys("<Esc><leader>mm0Vl:send Reverb -3<CR>")
    eq(a.sends[1].level .. " " .. b.sends[1].level, "-3 -3", "on a selection of strips in the mixer too")
    keys("<Esc>")
    eq(#c.sends, 0, "the return sends nowhere")
  end
  do
    paw.option.restore(start_options)
    start()
    local vox = paw.add_part({ name = "Vox" })
    paw.add_part({ name = "Gtr" })
    paw.cursor.set_part(vox)
    api.undo_checkpoint()
    keys(":bus.new<CR>")
    eq(said(), "name the bus: `bus.new Hall`", "with no name it asks for one")
    keys(":bus.new Hall<CR>")
    local rows = paw.groups.rows()
    local hall = rows[2]
    eq(api.part_get(hall, "name"), "Hall", "the new part is below the cursor part")
    eq(paw.graph.role(hall), "bus", "its head is a bus")
    eq(said(), "added the bus Hall: `:send Hall` sends to it", "and says so")
    eq(paw.cursor.part_id(), hall, "the cursor goes to it")
    paw.cursor.set_part(vox)
    keys(":send Hall -6<CR>")
    eq(vox.sends[1].level, -6, ":send plays into it")
    keys("uu")
    eq(#paw.groups.rows(), 2, "u takes the send away, and a second u the bus")
  end
  do
    paw.option.restore(start_options)
    start()
    local synth = T.tone("Synth", 4)
    paw.cursor.set_part(synth)
    keys(":loudness<CR>")
    eq(paw.cursor.part_id(), 0, "the cursor goes to the master")
    local meter = paw.master:device("meter")
    eq(meter ~= nil, true, "a meter on the master")
    local device = paw.ui.views:get("inspector"):selected()
    eq(device and device.id, meter.id, "the device panel shows the master's meter")
    eq(screen():find("Master") ~= nil, true, "and names the master")
    paw.ui.close()
  end
  do
    paw.option.restore(start_options)
    start()
    local saved = { paw.opt.click_level, paw.opt.click_accent, paw.opt.click_output }
    T.after(function()
      paw.opt.click_level, paw.opt.click_accent, paw.opt.click_output = saved[1], saved[2], saved[3]
    end)
    keys(":click<CR>")
    eq(said(), "click at +0 dB, the first beat higher, with the song", ":click alone says what it is")
    keys(":click level=-12 accent=off<CR>")
    eq(said(), "click at -12 dB, every beat the same, with the song", "a level and no accent")
    local t = api.transport_get()
    eq(t.click_level .. " " .. tostring(t.click_accent), "-12 false", "the engine is told")
    keys(":click output=3<CR>")
    eq(said(), "click at -12 dB, every beat the same, on outputs 3/4", "an output pair of its own")
    eq(api.transport_get().click_output, 3, "the engine is told")
    keys(":click output=song<CR>")
    eq(api.transport_get().click_output, 0, "and back with the song")
    keys(":click level=40<CR>")
    eq(paw.opt.click_level, -12, "a level out of range is refused")
    eq(said():find("click_level", 1, true) ~= nil, true, "with a message: " .. said())
  end
end)

test(":export expands ~, :engine threads=2 reports its count, and :plugins.offline covers Lua devices", function()
  local start_options = paw.option.snapshot()
  do
    start()
    local home = T.home()
    local render = require("paw.render")
    local real, got = render.render, nil
    T.after(function() render.render = real end)
    render.render = function(path)
      got = path
      return { peak = 0, length = 0, seconds = 0, path = path, sample_rate = 48000 }
    end
    -- wait=true: the fake gives no event at the end, so a render in the
    -- background would never end.
    keys(":export ~/paw-mix.wav wait=true<CR>")
    render.render = real
    eq(got, home .. "/paw-mix.wav", ":export ~/ names a file in the home folder")
    eq(paw.util.expand_path("~"), home, "~ alone is the home folder")
    eq(paw.util.expand_path("~x/a.wav"), "~x/a.wav", "~ before a name stays as it is")
    eq(paw.util.expand_path("a/~/b"), "a/~/b", "and ~ after the start")
  end
  do
    paw.option.restore(start_options)
    start()
    local before = paw.opt.threads
    T.after(function() paw.opt.threads = before end)
    -- The count that runs is said at once only once the engine has it: the
    -- command does not wait for the audio thread.
    keys(":engine threads=1<CR>")
    T.next_block()
    keys(":engine<CR>")
    eq(said():find("1 thread,", 1, true) ~= nil, true, "one thread: " .. said())
    keys(":engine threads=2<CR>")
    eq(said():find("(2 asked)", 1, true) ~= nil, true, "two threads asked, not yet taken: " .. said())
    T.next_block()
    keys(":engine<CR>")
    eq(said():find("2 threads", 1, true) ~= nil, true, "two threads: " .. said())
    keys(":engine threads=many<CR>")
    eq(said():find("a number", 1, true) ~= nil, true, "a word that is no number is refused: " .. said())
  end
  do
    paw.option.restore(start_options)
    start()
    local dir = T.scratch .. "/lua-offline"
    os.execute("mkdir -p '" .. dir .. "'")
    T.write_file(
      dir .. "/offline_fx.lua",
      "local dev = require('paw.dsp').device { name = 'Offline FX' }\n" .. "function dev.process(b) end\nreturn dev\n"
    )
    paw.luadev.add_dir(dir)
    local lead = T.tone("Lead", 4)
    paw.cursor.set_part(lead)
    keys("aOffline FX<CR>")
    local fx = lead:devices()[2]
    eq(fx.kind, "lua:offline_fx", "the Lua device is on the part")
    keys(":plugins.offline<CR>")
    eq(fx:get().offline, true, ":plugins.offline sets the Lua device offline")
    eq(lead:devices()[1]:get().offline, false, "the synth that comes with paw stays online")
    eq(said(), "1 plugin offline", "and counts it")
    keys(":plugins.online<CR>")
    eq(fx:get().offline, false, ":plugins.online brings it up")
    keys(":w " .. dir .. "/song<CR>")
    keys(":edit " .. dir .. "/song offline<CR>")
    local again = paw.part("Lead"):devices()[2]
    eq(again:get().offline, true, ":edit offline opens it offline too")
  end
end)

test("J joins clips over each other, and with midi_record merge a take joins the clip under it", function()
  local start_options = paw.option.snapshot()
  do
    start()
    local t = paw.add_part({ name = "Keys" })
    t:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
    t:add_clip({ start = 1, length = 2, notes = { { pitch = 64, start = 0, length = 1 } } })
    t:add_clip({ start = 8, length = 4, notes = { { pitch = 67, start = 0, length = 1 } } })
    paw.cursor.set_part(t)
    paw.cursor.set_beat(0)
    keys("J")
    eq(#t:clips(), 2, "J joins the clip with the one over it")
    local c = t:clip_at(0)
    eq(c.start .. "+" .. c.length .. " " .. #c:notes(), "0+4 2", "into one clip with the notes of both")
    eq(said(), "joined the clips over each other", "and says so")
    keys("J")
    eq(#t:clips(), 1, "with none over it, J joins the next one")
    keys("u")
    eq(#t:clips(), 2, "u takes that back")
  end
  do
    paw.option.restore(start_options)
    start()
    keyboard()
    local was = { paw.opt.midi_record, paw.opt.count_in }
    T.after(function()
      paw.opt.midi_record, paw.opt.count_in = was[1], was[2]
    end)
    paw.opt.count_in = 0
    paw.project.save(T.scratch .. "/overdub.json")
    local t = paw.add_part({ name = "Keys" })
    paw.cursor.set_part(t)
    keys("aSynth<CR>")
    keys("IKeys A<CR>")
    keys("r")
    local function take(pitch)
      keys("3|")
      keys("R")
      until_(function() return paw.transport.recording and paw.transport.playing end, "the recording")
      until_beat(8.3)
      paw.midi.inject({ type = "note_on", pitch = pitch, velocity = 100, port = "Keys A", channel = 1 })
      until_beat(8.8)
      paw.midi.inject({ type = "note_off", pitch = pitch, port = "Keys A", channel = 1 })
      until_beat(9.1)
      keys("<leader><Space>")
      T.until_recorded()
    end
    take(60)
    eq(#t:clips(), 1, "the first take is a clip")
    keys(":set midi_record merge<CR>")
    eq(paw.opt.midi_record, "merge", ":set midi_record merge")
    take(64)
    eq(#t:clips(), 1, "the second take joins the clip under it")
    eq(#t:clips()[1]:notes(), 2, "with the notes of both")
    keys("u")
    eq(#t:clips() .. " " .. #t:clips()[1]:notes(), "1 1", "u takes the take and the merge back in one step")
    keys(":set midi_record new<CR>")
    take(67)
    eq(#t:clips(), 2, "with midi_record new, a take is a clip of its own again")
  end
end)
