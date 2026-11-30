local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local REFUSED = "Surround needs audio with channels=6, and Lead gives channels=2, and paw has no converter"

--- The last message paw gave.
local function said()
  local m = paw.ui.messages[#paw.ui.messages]
  return m and m.text or ""
end

--- Lead, with an audio clip, the bus Mono of one channel and the bus
--- Surround of six.
local function song()
  T.start()
  local p = {}
  p.lead = paw.add_part({ name = "Lead" })
  p.lead:add_clip({ start = 0, file = "tests/fixtures/tone-mono-8k.wav" })
  p.mono = paw.add_part({ name = "Mono" })
  api.node_set(paw.graph.head(p.mono.id), { role = "bus", channels = 1 })
  p.surround = paw.add_part({ name = "Surround" })
  api.node_set(paw.graph.head(p.surround.id), { role = "bus", channels = 6 })
  api.undo_checkpoint()
  return p
end

--- The audio lane of `part`.
local function audio_lane(part)
  for _, lane in ipairs(api.part_get(part.id).lanes) do
    if lane.kind == "audio" then
      return lane
    end
  end
end

--- The converter of the wire of the project graph from `from` into
--- `to`: a lane or a head, by its end.
local function converter(from, to)
  for _, wire in ipairs(paw.graph.project().wires) do
    local leaves = wire.from.lane == from.lane and wire.from.node == from.node
    if leaves and wire.to.node == to.node and not wire.to.port then
      return wire.convert or "none"
    end
  end
end

test("a stereo lane into a mono bus takes the converter mono, and a mono bus into the master takes stereo", function()
  local p = song()
  local lane = audio_lane(p.lead)
  eq(api.node_get(paw.graph.head(p.mono.id)).channels, 1, "the bus has one channel")
  eq(paw.graph.connect("Lead", "Mono"), true, "a converter joins them")
  local head = { node = paw.graph.head(p.mono.id) }
  eq(converter({ node = paw.graph.head(p.lead.id) }, head), "mono", "on the output of Lead")
  eq(converter(head, { node = paw.graph.head(paw.master.id) }), "stereo", "on the output of Mono")
  api.node_set(paw.graph.head(p.lead.id), { channels = 1 })
  eq(converter({ lane = lane.id }, { node = paw.graph.head(p.lead.id) }), "mono", "on the stereo lane into Lead")
  eq(converter({ node = paw.graph.head(p.lead.id) }, head), "none", "one channel into one channel")
end)

test("the refusal of a wire with no converter is the same for paw.graph, the keys, the text and an import", function()
  local p = song()
  eq({ paw.graph.connect("Lead", "Surround") }, { false, REFUSED }, "paw.graph.connect")
  keys("<Space>mg")
  local view = paw.ui.views:get("graph")
  view:go(paw.graph.head(p.lead.id))
  keys("<localleader>w")
  view:go(paw.graph.head(p.surround.id))
  keys("<CR>")
  eq(said(), REFUSED .. "; nothing changed", "Enter in the wire mode of the graph view")
  keys("<Esc><Space>mg")
  local text = paw.graph.export(p.lead):gsub('@"Master"', '@"Surround"')
  eq(text:find('@"Surround"', 1, true) ~= nil, true, text)
  local applied = paw.graph.import(p.lead, text)
  eq(applied.refused, true, "an import of the text")
  eq(applied.message:find(REFUSED, 1, true) ~= nil, true, applied.message)
  local file = T.scratch .. "/lead.chain"
  T.write_file(file, text)
  T.keys(":graph.import Lead " .. file .. "<CR>")
  eq(said():find(REFUSED, 1, true) ~= nil, true, ":graph.import: " .. said())
  eq(api.part_get(p.lead.id).output, nil, "Lead still plays into the master")
end)

test("the text of a mono bus writes its channels, and an apply of it changes nothing", function()
  local p = song()
  paw.graph.connect("Lead", "Mono")
  local text = paw.graph.export(p.mono)
  eq(text:find("bus #%d+ channels=1") ~= nil, true, text)
  local applied = paw.graph.import(p.mono, text)
  eq({ applied.refused or false, #applied.changes }, { false, 0 }, "the same text")
  eq(paw.graph.export(p.mono), text, "the text round trips")
  local stereo = text:gsub(" channels=1", "")
  local back = paw.graph.import(p.mono, stereo)
  eq(back.changes, { "channels 1 to 2" }, "a text with no channels gives the bus two")
  keys("u")
  eq(api.node_get(paw.graph.head(p.mono.id)).channels, 1, "one u gives the bus one channel again")
end)

test("a change of channels or of the properties of a lane with no converter is refused and changes nothing", function()
  local p = song()
  local ok, err = pcall(api.node_set, paw.graph.head(p.lead.id), { channels = 6 })
  eq(ok, false, "six channels for Lead")
  eq(tostring(err):find('Lead needs audio with channels=6, and "', 1, true) ~= nil, true, tostring(err))
  eq(api.node_get(paw.graph.head(p.lead.id)).channels, 2, "Lead keeps two")
  local lane = audio_lane(p.lead)
  local refused, why = pcall(api.lane_set, lane.id, "props", { channels = 6 })
  eq(refused, false, "a lane of six channels into Lead")
  eq(tostring(why):find("Lead needs audio with channels=2", 1, true) ~= nil, true, tostring(why))
  api.lane_set(lane.id, "props", { channels = 1 })
  eq(audio_lane(p.lead).props, { channels = 1 }, "a mono lane takes the converter stereo")
  local wrong = select(2, pcall(api.lane_set, lane.id, "props", { lyrics = true }))
  eq(tostring(wrong):find("the stream kind `audio` has no property `lyrics`", 1, true) ~= nil, true, tostring(wrong))
end)

test("the chain schema has the property channels of audio and the converters mono and stereo", function()
  local schema = paw.json.decode(api.chain_schema())
  local audio, converters = nil, {}
  for _, stream in ipairs(schema.streams) do
    if stream.stream == "audio" then
      audio = stream
    end
  end
  eq(audio.props[1].key, "channels", "audio has channels")
  for _, kind in ipairs(schema.producers) do
    if kind.converts then
      converters[#converters + 1] = kind.kind
    end
  end
  eq(converters, { "mono", "stereo" }, "the built-in converters")
  local ok, err = pcall(paw.kinds.define, "producer", "mono", { tier = "live" })
  eq({ ok, tostring(err):find("built-in converter", 1, true) ~= nil }, { false, true }, tostring(err))
  local live, why = pcall(paw.kinds.define, "producer", "fold", {
    tier = "live",
    converts = true,
    ports = { { port = "in", type = "audio" }, { port = "out", type = "audio", out = true } },
  })
  eq(live, false, "an extension's converter of tier live")
  eq(tostring(why):find("is of tier bake", 1, true) ~= nil, true, tostring(why))
end)
