local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- A song of the group Drums over Kick, Bass with a compressor and a send
--- to the bus Reverb, Vocal, and the VCA Rhythm over Kick and Bass.
local function song()
  T.start()
  local p = {}
  p.kick = paw.add_part({ name = "Kick" })
  p.bass = paw.add_part({ name = "Bass" })
  p.compressor = p.bass:add_device("compressor")
  p.bass:add_clip({
    name = "line",
    start = 0,
    length = 4,
    notes = { { pitch = 36, start = 0, length = 1, velocity = 90 } },
  })
  p.vocal = paw.add_part({ name = "Vocal" })
  p.reverb = paw.add_part({ name = "Reverb" })
  api.node_set(paw.graph.head(p.reverb.id), { role = "bus" })
  p.bass:send(p.reverb, -9)
  p.drums = paw.groups.make({ p.kick }, "Drums")
  p.rhythm = paw.vca.make({ p.kick, p.bass }, "Rhythm")
  api.undo_checkpoint()
  return p
end

local function output(part) return api.part_get(part.id).output end

test("paw.graph.connect joins two parts as one undo step and says what it did", function()
  local p = song()
  eq({ paw.graph.connect("Bass", "Vocal") }, { true, "Bass: output Master to Vocal" }, "the output of Bass")
  eq(output(p.bass), p.vocal.id, "Bass plays into Vocal")
  keys("u")
  eq(output(p.bass), nil, "one u gives the default output back")
end)

test("paw.graph.connect into the key of a device makes a side-chain, and disconnect takes it away", function()
  local p = song()
  local key = string.format('@"Bass#%d.key"', p.compressor.id)
  eq({ paw.graph.connect("Kick", key) }, { true, "Bass: Compressor listens to Kick" }, "the side-chain")
  eq(api.device_get(p.compressor.id).sidechain, p.kick.id, "the compressor listens to Kick")
  eq({ paw.graph.disconnect("Kick", key) }, { true, "Bass: Compressor listens to no part" }, "no side-chain")
  eq(api.device_get(p.compressor.id).sidechain, nil, "the side-chain is gone")
end)

test("paw.graph.disconnect of a send wire removes the send, and of a default output says why not", function()
  local p = song()
  eq({ paw.graph.disconnect('@"Bass#s1"', "Reverb") }, { true, "Bass: removed send s1 to Reverb" }, "the send")
  eq(#api.part_get(p.bass.id).sends, 0, "Bass has no send")
  keys("u")
  eq(#api.part_get(p.bass.id).sends, 1, "one u gives the send back")
  eq(
    { paw.graph.disconnect("Vocal", "master") },
    { false, "Vocal plays into Master by default: connect it to another part to change that" },
    "the default output"
  )
end)

test(
  "a change of a device field makes a printed text stale, and the lint still shows the loop of a stale text",
  function()
    local p = song()
    local reverb_text = paw.graph.export(p.reverb)
    local bass_text = paw.graph.export(p.bass)
    eq(api.part_graph_apply(p.bass.id, bass_text, { dry_run = true }).stale, false, "a print is not stale")
    api.device_set(p.compressor.id, "bypass", true)
    paw.flush()
    local stale = api.part_graph_apply(p.bass.id, bass_text, { dry_run = true })
    eq({ stale.stale, stale.refused }, { true, true }, "a bypass change makes the text stale")
    api.node_set(paw.graph.head(p.reverb.id), { gain = -3 })
    paw.flush()
    local looped = reverb_text:gsub('@"Master"', '@"Bass"')
    local loop = false
    for _, d in ipairs(paw.chain.lint.run(looped, p.reverb.id)) do
      loop = loop or d.message:find("makes a loop", 1, true) ~= nil
    end
    eq(loop, true, "the loop shows in the lint of a text that is not the part now")
  end
)

test("each refusal of paw.graph.connect changes nothing and says why, by the names of the parts", function()
  local p = song()
  local before = paw.graph.project().revision
  local cases = {
    { "Reverb", "Bass", "Reverb into Bass makes a loop: Bass, Reverb, Bass" },
    { "Kick", "Drums", "Kick plays into Drums already" },
    { "Rhythm", "Vocal", "Rhythm is a VCA, and a VCA plays no sound: it has no output" },
    { "Vocal", "Rhythm", "Vocal -> Rhythm: Rhythm is a VCA, and a VCA takes no sound" },
    {
      "Kick",
      string.format('@"Bass#%d.key"', p.compressor.id + 1000),
      "Bass has no node #" .. (p.compressor.id + 1000),
    },
    { "Kick", "Nobody", 'no part "Nobody"' },
  }
  for _, case in ipairs(cases) do
    eq({ paw.graph.connect(case[1], case[2]) }, { false, case[3] }, case[1] .. " into " .. case[2])
  end
  eq(paw.graph.project().revision, before, "no wire came or went")
end)

test("paw.graph.connect with send adds a send node at its level", function()
  local p = song()
  eq(
    { paw.graph.connect("Vocal", "Reverb", { send = true, level = -12 }) },
    { true, "Vocal: send s1 to Reverb at -12.0 dB" },
    "the new send"
  )
  eq(api.part_get(p.vocal.id).sends[1].level, -12, "its level")
end)

test("an export and an import of the part graph keep a side-chain, and an error names the file and the line", function()
  local p = song()
  p.compressor:set_sidechain(p.kick)
  local file = T.scratch .. "/bass.chain"
  local text = paw.graph.export(p.bass, file)
  T.read_file(file)
  eq(T.read_file(file), text, "the file holds the text")
  eq(text:find(string.format('compressor #%d key=@"Kick"', p.compressor.id), 1, true) ~= nil, true, text)
  p.compressor:set_sidechain(nil)
  local stale = paw.graph.import("Bass", file, { file = true })
  eq(stale.stale, true, "the part changed after the print")
  eq(api.device_get(p.compressor.id).sidechain, nil, "a stale import changes nothing")
  local applied = paw.graph.import("Bass", file, { file = true, force = true })
  eq(applied.message, string.format("Bass: #%d listens to Kick", p.compressor.id), "the forced import")
  eq(api.device_get(p.compressor.id).sidechain, p.kick.id, "the side-chain is back")
  T.write_file(file, text:gsub('@"Master"', '@"Drumz"'))
  local refused = paw.graph.import("Bass", file, { file = true })
  eq(refused.message, 'bass.chain:9: no part or lane "Drumz"; nothing changed', "the error")
end)

test("paw.graph.project with the filter mix leaves out the lanes, and gives the default outputs", function()
  local p = song()
  local all, mix = paw.graph.project(), paw.graph.project({ filter = "mix" })
  local lanes = 0
  for _, wire in ipairs(all.wires) do
    lanes = lanes + (wire.from.lane and 1 or 0)
  end
  eq(lanes > 0, true, "the whole graph has the lanes")
  local found
  for _, wire in ipairs(mix.wires) do
    eq(wire.from.lane, nil, "no lane in the mix")
    if wire.from.node == paw.graph.head(p.vocal.id) then found = wire end
  end
  eq(found and { found.default, found.to.node }, { true, paw.graph.head(paw.master.id) }, "Vocal into the master")
end)

test("paw.graph.import is one undo step, and a file that is not there is a refusal", function()
  local p = song()
  local file = T.scratch .. "/bass2.chain"
  paw.graph.export(p.bass, file)
  T.write_file(file, T.read_file(file):gsub("level=%-9dB", "level=-6dB"))
  local applied = paw.graph.import("Bass", file, { file = true })
  eq(applied.applied, true, applied.message)
  eq(api.part_get(p.bass.id).sends[1].level, -6, "the new level")
  T.keys("u")
  eq(api.part_get(p.bass.id).sends[1].level, -9, "u gives the level back")
  local missing = paw.graph.import("Bass", T.scratch .. "/none.chain", { file = true })
  eq(
    { missing.refused, missing.message },
    { true, "cannot read " .. T.scratch .. "/none.chain: no such file; nothing changed" },
    "the refusal"
  )
  T.keys(":graph.import Bass " .. T.scratch .. "/none.chain<CR>")
  eq(
    paw.ui.messages[#paw.ui.messages].text,
    "cannot read " .. T.scratch .. "/none.chain: no such file; nothing changed",
    "the message of the command"
  )
end)

test("paw.graph.connect from an output pair of a device plays it into a part, and disconnect takes it away", function()
  local p = song()
  local kit = p.vocal:add_device("drums")
  api.undo_checkpoint()
  local port = string.format('@"Vocal#%d.out2"', kit.id)
  eq({ paw.graph.connect(port, "Reverb") }, { true, "Vocal: Drums out2 plays into Reverb" }, "the pair")
  eq(api.device_get(kit.id).outputs["2"], p.reverb.id, "the second pair plays into Reverb")
  eq({ paw.graph.connect(port, "Reverb") }, { false, "Drums out2 plays into Reverb already" }, "the same wire twice")
  keys("u")
  eq(api.device_get(kit.id).outputs["2"], nil, "one u takes the pair away")
  paw.graph.connect(port, "Reverb")
  eq({ paw.graph.disconnect(port, "Reverb") }, { true, "Vocal: Drums out2 plays into no part" }, "the removal")
  eq(next(api.device_get(kit.id).outputs), nil, "no pair is routed")
  eq({ paw.graph.disconnect(port, "Reverb") }, { false, "no wire from Drums out2 to Reverb" }, "nothing to remove")
end)

test("paw.graph.connect refuses an output pair that the device does not have", function()
  local p = song()
  local ok, why = paw.graph.connect(string.format('@"Bass#%d.out2"', p.compressor.id), "Reverb")
  eq(ok, false, "a compressor has one pair")
  eq(why, "compressor has 1 pair; out2 is not one", "the message")
  eq(api.device_get(p.compressor.id).outputs, {}, "nothing changed")
end)
