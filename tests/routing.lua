-- Routes between parts besides outputs and sends: side-chains, which a
-- device on one part takes from another (runtime/lua/paw/routes.lua).
local T = ...
local test, eq, near, fails, fresh, render = T.test, T.eq, T.near, T.fails, T.fresh, T.render
local api = paw.api

--- A pad holding one note for eight beats, and a kick hitting on beats 0,
--- 2, 4 and 6 for a quarter of a beat each, at 120 BPM: a beat is half a
--- second, so the kick sounds from 0 to 0.125 s, 1 to 1.125 s and so on.
local function pad_and_kick()
  fresh()
  paw.project.tempo = 120
  local pad = paw.add_part({ name = "Pad" })
  pad:add_device("synth", { attack = 0.001, release = 0.01, wave = 0 })
  pad:add_clip({ start = 0, length = 8, notes = { { pitch = "A3", start = 0, length = 8 } } })
  local kick = paw.add_part({ name = "Kick" })
  kick:add_device("synth", { attack = 0.0005, release = 0.005, wave = 1, gain = 6 })
  local hits = {}
  for beat = 0, 6, 2 do
    hits[#hits + 1] = { pitch = "A2", start = beat, length = 0.25, velocity = 127 }
  end
  kick:add_clip({ start = 0, length = 8, notes = hits })
  return pad, kick
end

--- The pad's level while the kick hits and between the hits, from a render
--- where the kick is muted: it keys from before its fader, so it is not
--- heard but still drives the side-chain.
local function levels()
  local info = render({ tail = 0, bits = 16 })
  local during = T.channel_peaks(info, 1.03, 1.11)
  local between = T.channel_peaks(info, 1.6, 1.9)
  return during, between
end

test("a compressor ducks a pad under a kick through its side-chain", function()
  local pad, kick = pad_and_kick()
  local comp = pad:add_device("compressor", { threshold = -10, ratio = 20, attack = 0.1, release = 20, knee = 0 })
  kick.mute = true
  local during, between = levels()
  eq(between > 0.05, true, "the pad sounds")
  near(during / between, 1, 0.1, "listening to its own quiet input the compressor leaves the pad alone")

  comp:set_sidechain(kick, { pre = true })
  comp:set({ threshold = -30, ratio = 50 })
  eq(comp.sidechain, kick.id, "the device names the part it listens to")
  eq(comp.sidechain_pre, true, "and that it takes it before the fader")
  during, between = levels()
  eq(during < between * 0.1, true, string.format("the pad ducks under the kick: %.3f against %.3f", during, between))

  comp:set("listen", 1)
  during, between = levels()
  eq(
    during > 0.05 and between < 0.002,
    true,
    string.format("listening plays the key alone: %.3f, then %.4f", during, between)
  )

  comp:set("listen", 0)
  comp.sidechain_pre = false
  during, between = levels()
  near(during / between, 1, 0.1, "after the fader, a muted kick keys nothing")
  kick.mute = false
  kick.volume = -120
  during, between = levels()
  near(during / between, 1, 0.1, "nor does one faded out")
end)

test("soloing the part a compressor ducks does not cut its key", function()
  local pad, kick = pad_and_kick()
  local comp = pad:add_device("compressor", { threshold = -30, ratio = 50, attack = 0.1, release = 20, knee = 0 })
  comp:set_sidechain(kick)
  pad.solo = true
  local during, between = levels()
  eq(between > 0.05, true, "the soloed pad sounds")
  eq(
    during < between * 0.1,
    true,
    string.format("and still ducks under the kick it does not hear: %.3f against %.3f", during, between)
  )
  pad.solo = false
  kick.mute = true
  during, between = levels()
  near(during / between, 1, 0.1, "while muting the kick still cuts a key taken after its fader")
end)

test("a gate opens for the key, not for what it gates", function()
  local pad, kick = pad_and_kick()
  local gate = pad:add_device("gate", { threshold = -30, range = -80, attack = 0.1, hold = 0, release = 10 })
  kick.mute = true
  gate:set_sidechain(kick, { pre = true })
  local during, between = levels()
  eq(
    during > 0.05 and between < 0.002,
    true,
    string.format("open on the kick, shut between: %.3f, %.4f", during, between)
  )
end)

test(
  "side-chains, output pairs, VCA automation, a stretched clip and the threads that process parts: the same file, byte for byte",
  function()
    fresh()
    local bus = paw.add_part({ name = "bus" })
    bus:add_device("compressor", { threshold = -30, ratio = 8, attack = 1, release = 40, lookahead = 2 })
    local keys = {}
    for i = 1, 12 do
      local t = paw.add_part({ name = "voice " .. i, pan = (i - 6) / 8 })
      t:add_device("synth", { wave = i % 4, attack = 0.002, release = 0.05 })
      if i % 3 == 0 then t:add_device("limiter") end
      local notes = {}
      for step = 0, 15 do
        notes[#notes + 1] = { pitch = 36 + (i * 7 + step * 5) % 36, start = step * 0.5, length = 0.3 }
      end
      t:add_clip({ start = 0, length = 8, notes = notes })
      if i % 2 == 0 then t.output = bus end
      if i % 4 == 1 then t:send(bus, -6, { pre = true }) end
      keys[i] = t
    end
    -- Each odd voice ducks under the next one up, and the bus under voice 3.
    for i = 1, 11, 2 do
      local comp = keys[i]:add_device("compressor", { threshold = -30, ratio = 6, attack = 0.5, release = 30 })
      comp:set_sidechain(keys[i + 1], { pre = i % 4 == 1 })
    end
    bus:devices()[1]:set_sidechain(keys[3])
    -- And a kit whose kick plays into the bus and whose hats into a voice.
    local drums = paw.add_part({ name = "kit" })
    local kit = drums:add_device("drums")
    drums:add_device("limiter")
    local beats = {}
    for step = 0, 15 do
      beats[#beats + 1] = { pitch = ({ 36, 42, 38, 42 })[step % 4 + 1], start = step * 0.5, length = 0.25 }
    end
    drums:add_clip({ start = 0, length = 8, notes = beats })
    kit:set_output(2, bus)
    kit:set_output(4, keys[5])
    local vca = paw.vca.make({ keys[1], keys[2] }, "Voices")
    vca:automate("volume"):set_points({ { 0, 0 }, { 4, -20 }, { 8, -3 } })
    keys[2]:automate("volume"):set_points({ { 0, -2 }, { 6, 0 } })
    local audio = paw.add_part({ name = "audio" })
    local stretched = audio:add_clip({ file = T.steady_wav(T.scratch .. "/routing-steady.wav", 2, 0.25), start = 0 })
    paw.stretch.set(stretched.id, 1.3)
    stretched.pitch = 2
    paw.flush()
    local alone = render({ tail = 0.5, threads = 1 })
    eq(alone.peak > 0.05, true, "something sounds")
    local want = T.read_file(alone.path)
    for _, threads in ipairs({ 2, 3, 5, 7, 16 }) do
      local info = render({ tail = 0.5, threads = threads })
      eq(T.read_file(info.path) == want, true, "on " .. threads .. " threads the same file")
    end
  end
)

-- Plugins with a side-chain input, in each format.
for _, format in ipairs({ "clap", "lv2", "vst3" }) do
  test(format .. " side-chain plugins hear the key", function()
    local kind = T.plugin_kind(format, "Sidechain Compressor Stereo$")
    if not kind then return "skipped: test plugins not found" end
    local pad, kick = pad_and_kick()
    local comp = pad:add_device(kind)
    eq(comp.ports.sidechain, true, "the plugin says it takes a side-chain")
    comp:set("Sidechain listen", 1)
    kick.mute = true
    comp:set_sidechain(kick, { pre = true })
    local during, between = levels()
    eq(
      during > 0.02 and between < 0.01,
      true,
      string.format("listening, it plays the kick: %.3f, then %.4f", during, between)
    )
    comp.sidechain = nil
    during = levels()
    eq(during < 0.01, true, string.format("without a key it hears nothing: %.4f", during))
  end)
end

-- Devices with more than one output pair -----------------------------------------

--- A kit on its own part with a kick on beat 0 and a snare on beat 2, at
--- 120 BPM: the kick sounds from 0 s, the snare from 1 s.
local function kit_and_kick()
  fresh()
  paw.project.tempo = 120
  local drums = paw.add_part({ name = "Drums" })
  local kit = drums:add_device("drums")
  drums:add_clip({
    start = 0,
    length = 4,
    notes = { { pitch = 36, start = 0, length = 0.5 }, { pitch = 38, start = 2, length = 0.5 } },
  })
  local kick = paw.add_part({ name = "Kick" })
  return drums, kit, kick
end

--- Peaks while the kick sounds and while the snare does.
local function kick_and_snare()
  local info = render({ tail = 0, bits = 16 })
  return T.channel_peaks(info, 0.01, 0.2), T.channel_peaks(info, 1.01, 1.2)
end

test("a kit's routed pair plays on the part it is routed to, and leaves the kit's own", function()
  local drums, kit, kick = kit_and_kick()
  eq(table.concat(kit.ports.outputs, " "), "Kit Kick Snare Hats Toms Cymbals Percussion", "the kit names its pairs")
  kit:set_output(2, kick)
  eq(kit.outputs["2"], kick.id, "the device says where its second pair plays")
  drums.volume = -120
  local k, s = kick_and_snare()
  eq(
    k > 0.05 and s < 0.001,
    true,
    string.format("the kick plays through its own part, not the kit's fader: %.3f, %.4f", k, s)
  )
  drums.volume = 0
  kick.volume = -120
  k, s = kick_and_snare()
  eq(k < 0.001 and s > 0.05, true, string.format("and is no longer on the kit's pair: %.4f, %.3f", k, s))
  kit:set_output(2, nil)
  eq(next(kit.outputs), nil, "a pair taken away plays nowhere")
  k = kick_and_snare()
  eq(k > 0.05, true, "and the kit has its kick back")
end)

test("a side-chain lines up with what the device hears, through latency on either side", function()
  fresh()
  paw.project.tempo = 120
  -- The pad's part plays the kick upside down, through a gate that
  -- listens to the kick: if the two meet at the master at the same time
  -- they cancel. The kick is late through a look-ahead limiter, and the
  -- devices before the gate are late through a compressor's look-ahead.
  local pad = paw.add_part({ name = "Pad" })
  pad:add_device("compressor", { lookahead = 3, threshold = 0 })
  local gate = pad:add_device("gate", { listen = 1 })
  pad:add_device("utility", { invert_l = 1, invert_r = 1 })
  local kick = paw.add_part({ name = "Kick" })
  kick:add_device("synth", { attack = 0.0005, release = 0.005, wave = 1 })
  kick:add_device("limiter", { ceiling = -3 })
  kick:add_clip({ start = 0, length = 4, notes = { { pitch = "A2", start = 1, length = 0.5 } } })
  gate:set_sidechain(kick)
  local info = render({ tail = 0.2, bits = 16 })
  eq(T.channel_peaks(info, 0, 2.2) < 1e-4, true, "the kick and its upside-down key cancel")
  gate.sidechain = nil
  info = render({ tail = 0.2, bits = 16 })
  eq(T.channel_peaks(info, 0.5, 1) > 0.05, true, "without the key the kick is heard")
end)

test("a pair routed elsewhere is lined up with the rest through latency on either side", function()
  fresh()
  paw.project.tempo = 120
  local notes = { { pitch = 36, start = 1, length = 0.5 } }
  -- One kit plays the kick on its own part through a look-ahead; another
  -- plays it on its kick pair, which leaves before a longer look-ahead and
  -- is turned upside down on the part it plays into: they cancel.
  local a = paw.add_part({ name = "A" })
  a:add_device("drums")
  a:add_device("compressor", { lookahead = 3, ratio = 1 })
  a:add_clip({ start = 0, length = 4, notes = notes })
  local b = paw.add_part({ name = "B" })
  local kit = b:add_device("drums")
  b:add_device("compressor", { lookahead = 5, ratio = 1 })
  b:add_clip({ start = 0, length = 4, notes = notes })
  local flip = paw.add_part({ name = "Flip" })
  flip:add_device("utility", { invert_l = 1, invert_r = 1 })
  kit:set_output(2, flip)
  local info = render({ tail = 0.2, bits = 16 })
  eq(T.channel_peaks(info, 0, 2.2) < 1e-4, true, "the two kicks cancel")
  kit:set_output(2, nil)
  info = render({ tail = 0.2, bits = 16 })
  eq(T.channel_peaks(info, 0.5, 1) > 0.05, true, "and without the pair they do not")
end)

test("a side-chain that would make a loop is refused, in every combination with outputs and sends", function()
  fresh()
  local a, b, c = paw.add_part({ name = "A" }), paw.add_part({ name = "B" }), paw.add_part({ name = "C" })
  local on_a = a:add_device("compressor")
  local on_b = b:add_device("compressor")
  local on_c = c:add_device("gate")
  fails(function() on_a:set_sidechain(a) end, "its own part", "a device on its own part")
  fails(function() on_a.sidechain = 0 end, "master", "the master")
  fails(function() on_a.sidechain = 999 end, "no part", "a part that is not there")

  a.output = b
  fails(function() on_a:set_sidechain(b) end, "loop", "from the part its own plays into")
  a.output = nil
  a:send(b, -6)
  fails(function() on_a:set_sidechain(b) end, "loop", "from the part its own sends to")
  paw.frontend.act.remove_send(a.id, 1)

  on_b:set_sidechain(a)
  fails(function() b.output = a end, "loop", "an output into the part it listens to")
  fails(function() b:send(a, 0) end, "loop", "a send into the part it listens to")
  fails(function() on_a:set_sidechain(b) end, "loop", "listening back the other way")
  on_c:set_sidechain(b)
  fails(function() on_a:set_sidechain(c) end, "loop", "round three parts")
  fails(function() c.output = a end, "loop", "an output round three parts")
  fails(function() api.device_move(on_b.id, a.id, 1) end, "loop", "moving the device onto the part it listens to")
  eq(on_b:part().id, b.id, "which stays where it was")

  -- What the frontends offer leaves out what would be refused.
  local names = {}
  for _, source in ipairs(paw.routes.sidechain_sources(on_a.id)) do
    names[#names + 1] = source.name
  end
  eq(table.concat(names, " "), "", "A can listen to nothing: B and C both hear it")
  names = {}
  for _, target in ipairs(paw.frontend.routing(a.id).targets) do
    names[#names + 1] = target.name
  end
  eq(table.concat(names, " "), "Master B C", "but it can play into them")
  names = {}
  for _, source in ipairs(paw.routes.sidechain_sources(on_c.id)) do
    names[#names + 1] = source.name
  end
  eq(table.concat(names, " "), "A B", "C can listen to the others")
end)

test("output pairs that would make a loop are refused, with outputs, sends and side-chains", function()
  local drums, kit, kick = kit_and_kick()
  fails(function() kit:set_output(2, drums) end, "own part", "into the kit's own part")
  fails(function() kit:set_output(1, kick) end, "from 2", "the first pair, which plays on the kit's part")
  fails(function() kit:set_output(2, 999) end, "no part", "into a part that is not there")
  local on_master = paw.master:add_device("drums")
  fails(function() on_master:set_output(2, kick) end, "master", "from the master")
  kit:set_output(2, kick)
  fails(function() kick.output = drums end, "loop", "the kick part playing back into the kit's")
  fails(function() kick:send(drums, 0) end, "loop", "sending back")
  local comp = drums:add_device("compressor")
  fails(function() comp:set_sidechain(kick) end, "loop", "the kit's part listening to the kick part")
  local other = paw.add_part({ name = "Other" })
  other:add_device("compressor"):set_sidechain(kick)
  local second = other:add_device("drums")
  fails(function() second:set_output(2, drums) end, "loop", "round three parts, through a side-chain")
  local names = {}
  for _, entry in ipairs(paw.frontend.outputs_menu(kit.id)[1].choices) do
    names[#names + 1] = entry.label
  end
  eq(table.concat(names, "|"), "Nowhere: not heard|Kick|Other", "the window offers the parts it can play into")
end)

test("removing the part a device listens to takes the side-chain away, and undo brings it back", function()
  fresh()
  local pad, kick = paw.add_part({ name = "Pad" }), paw.add_part({ name = "Kick" })
  local comp = pad:add_device("compressor")
  local on_master = paw.master:add_device("compressor")
  comp:set_sidechain(kick, { pre = true })
  on_master:set_sidechain(kick)
  eq(api.part_get(pad.id).listens[1], kick.id, "the part says what it listens to")
  api.undo_checkpoint()
  kick:remove()
  eq(comp.sidechain, nil, "the device listens to its own input again")
  eq(comp.sidechain_pre, false, "and forgets where it took it")
  eq(on_master.sidechain, nil, "so does one on the master")
  paw.undo()
  eq(comp.sidechain, kick.id, "undo puts the side-chain back")
  eq(comp.sidechain_pre, true, "as it was")
end)

test("removing the part a pair plays into takes the route away, and undo brings it back", function()
  local _, kit, kick = kit_and_kick()
  kit:set_output(3, kick)
  api.undo_checkpoint()
  kick:remove()
  eq(next(kit.outputs), nil, "the pair plays nowhere")
  paw.undo()
  eq(kit.outputs["3"], kick.id, "undo routes it again")
end)

test("side-chains are saved, loaded, copied with a part, and left out of templates", function()
  fresh()
  local pad, kick = paw.add_part({ name = "Pad" }), paw.add_part({ name = "Kick" })
  local comp = pad:add_device("compressor")
  pad:add_device("delay")
  comp:set_sidechain(kick, { pre = true })
  local path = T.scratch .. "/sidechain"
  paw.project.save(path)
  local text = T.folder_text(path)
  eq(select(2, text:gsub(" key=@", "")), 1, "the one side-chain is written")
  paw.project.load(path)
  local loaded = paw.part("Pad"):devices()[1]
  eq(loaded.sidechain, paw.part("Kick").id, "and read back")
  eq(loaded.sidechain_pre, true, "with where it is taken")

  local copy = paw.part("Pad"):duplicate()
  eq(copy:devices()[1].sidechain, paw.part("Kick").id, "a copy of the part listens to the same part")
  local snap = paw.part("Pad"):snapshot()
  paw.part("Kick"):remove()
  local restored = paw.restore_part(snap)
  eq(restored:devices()[1].sidechain, nil, "a part restored after its key is gone listens to its own input")

  fresh()
  local plain = paw.add_part({ name = "Plain" })
  plain:add_device("compressor")
  paw.project.save(path .. "-plain")
  eq(T.folder_text(path .. "-plain"):find(" key=", 1, true), nil, "a project without side-chains is written as before")
end)

test("routed pairs are saved and loaded, left out of copies and templates", function()
  local _, kit, kick = kit_and_kick()
  kit:set_output(2, kick)
  local path = T.scratch .. "/pairs"
  paw.project.save(path)
  paw.project.load(path)
  local loaded = paw.part("Drums"):devices()[1]
  eq(loaded.outputs["2"], paw.part("Kick").id, "the pair is read back")
  local copy = paw.part("Drums"):duplicate()
  eq(next(copy:devices()[1].outputs), nil, "a copy of the part plays its pairs nowhere")
  local snap = paw.part("Drums"):snapshot()
  paw.part("Kick"):remove()
  local restored = paw.restore_part(snap)
  eq(next(restored:devices()[1].outputs), nil, "restored after the part is gone, the pair plays nowhere")
end)

test("spreading a kit's outputs makes a part for each pair, grouped with the kit's", function()
  local drums, kit = kit_and_kick()
  paw.part("Kick"):remove()
  local made = paw.routes.spread(kit.id)
  local names = {}
  for i, t in ipairs(made) do
    names[i] = t.name
  end
  eq(table.concat(names, " "), "Kick Snare Hats Toms Cymbals Percussion", "named after the pairs")
  eq(kit.outputs["2"], made[1].id, "each pair plays on its part")
  eq(kit.outputs["7"], made[6].id, "the last too")
  local group = paw.groups.of(drums)
  eq(group ~= nil and api.part_get(group).name, "Drums outputs", "the kit's part and the new ones are in a group")
  eq(paw.groups.of(made[3]), group, "all of them")
  eq(#paw.routes.spread(kit.id), 0, "spreading again makes nothing more")
  eq(kick_and_snare() > 0.05, true, "the kick sounds through its new part")
end)

test("the device panel and the window choose a device's side-chain", function()
  fresh()
  local pad, kick = paw.add_part({ name = "Pad" }), paw.add_part({ name = "Kick" })
  local _ = paw.add_part({ name = "Hats" })
  local comp = pad:add_device("compressor")
  pad:add_device("delay")
  paw.cursor.set_part(pad)
  paw.ui.focus("inspector")
  paw.ui.views:get("inspector").row = 1
  paw.commands.exec("device.sidechain Kick pre=1")
  eq(comp.sidechain .. " " .. tostring(comp.sidechain_pre), kick.id .. " true", ":device.sidechain sets it")
  paw.flush()
  local text = table.concat(api.ui_snapshot(140, 30), "\n")
  eq(text:find("key Kick pre", 1, true) ~= nil, true, "the device panel shows it:\n" .. text)
  paw.commands.exec("device.sidechain none")
  eq(comp.sidechain, nil, ":device.sidechain none takes it away")
  paw.keymap.feed("gS")
  eq(paw.ui.float ~= nil, true, "gS chooses from a list")
  while paw.ui.float do
    paw.ui.close()
  end
  paw.ui.focus("arrange")

  local state = paw.frontend.state(-1)
  local card = state.devices[1]
  eq(card.keyed, true, "the window knows the compressor can listen to a side-chain")
  eq(state.devices[2].keyed, false, "and the delay cannot")
  eq(card.sidechain, "", "it listens to nothing yet")
  local menu = paw.frontend.sidechain_menu(comp.id)
  local labels = {}
  for i, entry in ipairs(menu) do
    labels[i] = entry.label
  end
  eq(
    table.concat(labels, "|"),
    "None: its own input|Kick|Hats|Before the fader",
    "its menu lists the parts it can hear"
  )
  paw.frontend.act.choose_sidechain(comp.id, 3)
  eq(comp.sidechain, paw.part("Hats").id, "choosing one sets it")
  paw.frontend.act.choose_sidechain(comp.id, 4)
  eq(comp.sidechain_pre, true, "the last entry takes it before the fader")
  eq(paw.frontend.state(-1).devices[1].sidechain, "Hats pre", "which the card shows")
  eq(paw.frontend.sidechain_menu(comp.id)[3].checked, true, "and the menu ticks")
  paw.frontend.act.choose_sidechain(comp.id, 1)
  eq(comp.sidechain, nil, "None takes it away")
end)

test("the window and the device panel route a kit's pairs", function()
  local drums, kit, kick = kit_and_kick()
  paw.add_part({ name = "Snare" })
  paw.cursor.set_part(drums)
  local card = paw.frontend.state(-1).devices[1]
  eq(card.pairs .. " " .. card.routed, "7 0", "the card knows the kit has seven pairs, none routed")
  local menu = paw.frontend.outputs_menu(kit.id)
  eq(#menu, 6, "the menu has the six further pairs")
  eq(menu[1].label, "2 Kick → not heard", "each says where it plays")
  paw.frontend.act.route_pair(kit.id, 2, 2)
  eq(kit.outputs["2"], kick.id, "choosing a part routes the pair")
  eq(paw.frontend.outputs_menu(kit.id)[1].choices[2].checked, true, "which the menu ticks")
  paw.frontend.act.route_pair(kit.id, 2, 1)
  eq(next(kit.outputs), nil, "and Nowhere takes it away")

  paw.ui.focus("inspector")
  paw.ui.views:get("inspector").row = 1
  paw.commands.exec("device.output 3 Snare")
  eq(kit.outputs["3"], paw.part("Snare").id, ":device.output routes a pair by number")
  paw.flush()
  local text = table.concat(api.ui_snapshot(140, 30), "\n")
  eq(text:find("outs 1/6", 1, true) ~= nil, true, "the device panel counts the routed pairs")
  paw.commands.exec("device.output 3 none")
  eq(next(kit.outputs), nil, ":device.output 3 none takes it away")
  paw.commands.exec("device.spread")
  eq(kit.outputs["2"] ~= nil, true, ":device.spread spreads them")
  paw.ui.focus("arrange")
end)

-- Plugins with several output pairs, in each format.
for _, case in ipairs({
  { "clap", "^Surge XT$" },
  { "clap", "Multi%-Sampler x12 DirectOut" },
  { "lv2", "Multi%-Sampler x12 DirectOut" },
  { "vst3", "Multi%-Sampler x12 DirectOut" },
}) do
  local format, pattern = case[1], case[2]
  test(format .. " " .. pattern:gsub("[%^%$%%]", "") .. " names its output pairs, and one is routed", function()
    local kind = T.plugin_kind(format, pattern)
    if not kind then return "skipped: test plugins not found" end
    fresh()
    local inst = paw.add_part({ name = "Inst" })
    local d = inst:add_device(kind)
    local outputs = d.ports.outputs
    eq(#outputs > 1, true, "it has several pairs: " .. table.concat(outputs, ", "))
    local out = paw.add_part({ name = "Out" })
    d:set_output(2, out)
    eq(d.outputs["2"], out.id, "a pair is routed")
    local info = render({ tail = 0, bits = 16, start = 0, ["end"] = 2 })
    eq(info.frames > 0, true, "and the project renders with it")
  end)
end

test("a compressor keyed by a tap of the synth hears the signal before a gain", function()
  fresh()
  paw.project.tempo = 120
  local pad = paw.add_part({ name = "Pad" })
  local synth = pad:add_device("synth", { attack = 0.001, release = 0.01, wave = 0 })
  pad:add_clip({ start = 0, length = 8, notes = { { pitch = "A3", start = 0, length = 8 } } })
  pad:add_device("gain", { gain = -40 })
  local comp = pad:add_device("compressor", { threshold = -30, ratio = 50, attack = 0.1, release = 20, knee = 0 })
  local function level() return T.channel_peaks(render({ tail = 0, bits = 16 }), 1.6, 1.9) end
  local alone = level()
  eq(alone > 0.001, true, "the pad sounds through the gain")
  paw.chain.tap(paw.chain.of({ part = pad.id }), comp.id, synth.id)
  local keyed = level()
  eq(
    keyed < alone * 0.5,
    true,
    string.format("the tap of the loud synth drives the compressor: %.4f against %.4f", keyed, alone)
  )
end)

--- Select the row of the device panel that holds the device `id`.
local function select_device(id)
  local panel = paw.ui.views:get("inspector")
  for i, row in ipairs(panel:rows()) do
    if row.device and row.device.id == id and not row.param then
      panel.row = i
      return
    end
  end
  error("no row of device " .. id)
end

local function close_floats()
  while paw.ui.float do
    paw.ui.close()
  end
end

test(":device.sidechain @ takes a key from a node of the chain, and :keys lists each key", function()
  T.start()
  local bus, kick = paw.add_part({ name = "Bus" }), paw.add_part({ name = "Kick" })
  local first = bus:add_device("eq")
  local comp = bus:add_device("compressor")
  local gate = bus:add_device("gate")
  paw.cursor.set_part(bus)
  paw.ui.focus("inspector")
  select_device(comp.id)
  local function key() return paw.routes.sidechain_text(api.device_get(comp.id)) end
  local function message() return tostring(paw.ui.message and paw.ui.message.text) end
  api.undo_checkpoint()

  T.keys(":device.sidechain @in<CR>")
  eq(key(), "@in", "@in keys the compressor with the input of the chain")
  eq(message(), "Compressor takes its key from the input", "and says so")
  T.keys(":device.sidechain @" .. first.id .. "<CR>")
  eq(key(), "@" .. first.id .. " EQ", "@<id> keys it with the output of the EQ")
  T.keys(":device.sidechain @" .. gate.id .. "<CR>")
  eq(
    message(),
    "Compressor cannot take its key from @" .. gate.id .. " Gate: it comes later in the signal, or holds the device",
    "a tap of a later node is refused, with the names"
  )
  eq(key(), "@" .. first.id .. " EQ", "and changes nothing")
  T.keys("u")
  eq(key(), "@in", "one u takes back one tap")

  T.keys(":device.sidechain Kick<CR>")
  eq(key(), "Kick", "a side-chain from a part takes the place of the tap")
  eq(paw.chain.get({ part = bus.id }).taps, nil, "no tap is left")
  T.keys(":device.sidechain @in<CR>")
  eq(api.device_get(comp.id).sidechain, nil, "and a tap takes the place of the side-chain")
  T.keys(":device.sidechain none<CR>")
  eq(key(), nil, "none takes the tap away")
  eq(message(), "Compressor listens to its own input", "and says so")

  T.keys(":device.sidechain @" .. first.id .. "<CR>")
  gate:set_sidechain(kick)
  T.keys(":keys<CR>")
  eq(paw.ui.float and paw.ui.float.title, "Keys of Bus", ":keys opens a page")
  local text = T.screen()
  eq(
    text:find("Compressor%s+← @" .. first.id .. " EQ%s+the chain") ~= nil,
    true,
    "the tap of the compressor:\n" .. text
  )
  eq(text:find("Gate%s+← Kick%s+a part") ~= nil, true, "and the side-chain of the gate:\n" .. text)
  close_floats()
end)

test(":keys reaches the master chain, and :device.sidechain @ gives it a key from a node", function()
  T.start()
  local first = paw.master:add_device("eq")
  local comp = paw.master:add_device("compressor")
  paw.cursor.set_part(paw.master)
  paw.ui.focus("inspector")
  select_device(comp.id)
  T.keys(":device.sidechain @" .. first.id .. "<CR>")
  eq(paw.routes.sidechain_text(api.device_get(comp.id)), "@" .. first.id .. " EQ", "the master compressor takes a tap")
  T.keys(":keys<CR>")
  eq(
    paw.ui.float and paw.ui.float.title,
    "Keys of " .. api.part_get(paw.master.id).name,
    ":keys opens a page of the master"
  )
  local text = T.screen()
  eq(text:find("Compressor%s+← @" .. first.id .. " EQ%s+the chain") ~= nil, true, "the tap of the master:\n" .. text)
  close_floats()
end)

test(":keys says how to choose a key when no device listens to one, and gS lists the taps", function()
  T.start()
  local bus = paw.add_part({ name = "Bus" })
  local first = bus:add_device("eq")
  local comp = bus:add_device("compressor")
  paw.cursor.set_part(bus)
  T.keys(":keys<CR>")
  local empty = "No device of Bus listens to a key. `gS` on a device chooses one."
  eq(T.screen():find(empty, 1, true) ~= nil, true, "the empty page")
  close_floats()
  paw.ui.focus("inspector")
  select_device(comp.id)
  T.keys("gS")
  local text = T.screen()
  local wants = { "Key of Compressor", "None: its own input", "@in  the input of the chain", "@" .. first.id .. " EQ" }
  for _, want in ipairs(wants) do
    eq(text:find(want, 1, true) ~= nil, true, "gS lists " .. want .. ":\n" .. text)
  end
  close_floats()
end)

test("the send picker lists returns before parts that play an instrument, and a new send starts at -12 dB", function()
  T.start({ engine = true, hide = { "pianoroll", "mixer", "devices" } })
  local source = paw.add_part({ name = "Source" })
  local synth = paw.add_part({ name = "Synth" })
  synth:add_device("synth")
  local verb = paw.add_part({ name = "Verb" })
  verb:add_device("reverb")
  paw.cursor.set_part(source)
  local seen
  local pick = paw.pick
  paw.pick = setmetatable({}, { __index = pick, __call = function(_, spec) seen = spec end })
  paw.commands.run("send")
  paw.pick = pick
  eq(seen.items[1].name, "Verb", "the return is first")
  eq(seen.items[2].name, "Synth", "the instrument after it")
  paw.commands.run("send", { "Verb" })
  eq(source:get().sends[1].level, -12, "a send starts at -12 dB")
  paw.opt.send_level = -3
  paw.commands.run("send", { "Synth" })
  eq(source:get().sends[2].level, -3, "or at what `send_level` says")
  paw.opt.send_level = -12
end)

test(
  "a part's name needs no quotes in :send and paw://part/<name>, and a name that fits two parts is refused",
  function()
    T.start({ hide = { "pianoroll", "mixer", "devices" } })
    local dbl = paw.add_part({ name = "Lead Dbl" })
    paw.add_part({ name = "Lead Vox" })
    paw.add_part({ name = "Vox Plate" })
    paw.cursor.set_part(dbl)
    local function sends()
      local out = {}
      for i, send in ipairs(dbl:get().sends) do
        out[i] = api.part_get(send.target).name .. " " .. send.level
      end
      return table.concat(out, ", ")
    end
    local rows = {
      { ":send Vox Plate -10<CR>", "Vox Plate -10", "Lead Dbl ↗ Vox Plate at -10 dB" },
      { ':send "Vox Plate" -6<CR>', "Vox Plate -6", "Lead Dbl ↗ Vox Plate now at -6 dB (was -10)" },
      { ":send vox plate<CR>", "Vox Plate -6", "Lead Dbl already sends to Vox Plate at -6 dB: unchanged" },
      { ":send Vox -3<CR>", "Vox Plate -6", "“Vox” names 2 parts: Lead Vox, Vox Plate; give the whole name" },
      { ":send Choir -3<CR>", "Vox Plate -6", "no part named “Choir”" },
      {
        ":send Plate -3 loud<CR>",
        "Vox Plate -6",
        "after the name of the part, `send` takes a level in dB: `send Vox Plate -9`",
      },
    }
    for _, row in ipairs(rows) do
      T.keys(row[1])
      eq(sends() .. " | " .. T.message(), row[2] .. " | " .. row[3], row[1])
    end
    T.keys(":e paw://part/Lead Vox/devices<CR>")
    eq(T.buffer_lines()[1]:match('^chain 2 "Lead Vox"') ~= nil, true, "an address takes a name with a space")
  end
)

test(
  ":send.remove, :part.into and :vca take a name by the rule of a part's name, and refuse a name that fits two",
  function()
    T.start({ hide = { "pianoroll", "mixer", "devices" } })
    local lead = paw.add_part({ name = "Lead" })
    local plate, room = paw.add_part({ name = "Vox Plate" }), paw.add_part({ name = "Vox Room" })
    lead:send(plate)
    lead:send(room)
    paw.groups.make({ paw.add_part({ name = "Keys" }) }, "Keys A")
    paw.groups.make({ paw.add_part({ name = "Pad" }) }, "Keys B")
    paw.cursor.set_part(lead)
    local function state()
      local out = {}
      for i, send in ipairs(lead:get().sends) do
        out[i] = api.part_get(send.target).name
      end
      local group = paw.groups.of(lead.id)
      return table.concat(out, ", ") .. " in " .. (group and api.part_get(group).name or "no group")
    end
    for _, row in ipairs({
      {
        ":send.remove Vox<CR>",
        "Vox Plate, Vox Room in no group",
        "“Vox” names 2 sends: Vox Plate, Vox Room; give the whole name",
      },
      { ":send.remove Vox Room<CR>", "Vox Plate in no group", "Lead no longer sends to Vox Room" },
      {
        ":part.into Keys<CR>",
        "Vox Plate in no group",
        "“Keys” names 2 groups: Keys A, Keys B; give the whole name",
      },
      { ":part.into keys b<CR>", "Vox Plate in Keys B", nil },
    }) do
      T.keys(row[1])
      eq(state(), row[2], row[1])
      if row[3] then eq(T.message(), row[3], row[1] .. ": the message") end
    end
  end
)
