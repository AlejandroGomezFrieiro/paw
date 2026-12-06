local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local MASTER = "Master needs audio with channels=6, and Lead gives channels=2, and paw has no converter"
local FILM = "Master needs audio with channels=6, and Surround gives channels=2, and paw has no converter"

--- The last message paw gave.
local function said()
  local m = paw.ui.messages[#paw.ui.messages]
  return m and m.text or ""
end

--- Lead, with an audio clip, and the bus Mono of one channel in the song;
--- the subproject Film of six channels, with the bus Surround and the
--- part Stems, which take the six channels of its master.
local function song()
  T.start()
  local p = {}
  p.lead = paw.add_part({ name = "Lead" })
  p.lead:add_clip({ start = 0, file = "tests/fixtures/tone-mono-8k.wav" })
  p.mono = paw.add_part({ name = "Mono" })
  api.node_set(paw.graph.head(p.mono.id), { role = "bus", channels = 1 })
  p.film = api.nest_add({ name = "Film" })
  p.film_master = api.nest_get(p.film).master
  api.node_set(paw.graph.head(p.film_master), { channels = 6 })
  p.surround = api.part_add({ nest = p.film, name = "Surround" })
  api.node_set(paw.graph.head(p.surround), { role = "bus" })
  p.stems = api.part_add({ nest = p.film, name = "Stems" })
  api.undo_checkpoint()
  return p
end

--- The channels of the head of the part `id`.
local function channels(id) return api.node_get(paw.graph.head(id)).channels end

--- The audio lane of `part`.
local function audio_lane(part)
  for _, lane in ipairs(api.part_get(part.id).lanes) do
    if lane.kind == "audio" then return lane end
  end
end

--- The converter of the wire of the project graph from `from` into
--- `to`: a lane or a head, by its end.
local function converter(from, to)
  for _, wire in ipairs(paw.graph.project().wires) do
    local leaves = wire.from.lane == from.lane and wire.from.node == from.node
    if leaves and wire.to.node == to.node and not wire.to.port then return wire.convert or "none" end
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

test("a part made in a subproject of six channels has six, and plays into its master and a bus of six", function()
  local p = song()
  eq({ channels(p.surround), channels(p.stems) }, { 6, 6 }, "the channels of the master of Film")
  eq(
    { api.wire_add({ node = paw.graph.head(p.stems) }, { node = paw.graph.head(p.surround) }) },
    { true },
    "Stems into Surround"
  )
  eq(api.part_get(p.stems).output, p.surround, "Stems plays into Surround")
end)

test("the wire mode of the graph view joins Lead to the mono bus with the converter, as one undo step", function()
  local p = song()
  keys("<Space>mg")
  local view = paw.ui.views:get("graph")
  view:go(paw.graph.head(p.lead.id))
  keys("<localleader>w")
  view:go(paw.graph.head(p.mono.id))
  keys("<CR>")
  eq(said(), "Lead: output Master to Mono", "the message")
  eq(converter({ node = paw.graph.head(p.lead.id) }, { node = paw.graph.head(p.mono.id) }), "mono", "the converter")
  keys("u")
  eq(api.part_get(p.lead.id).output, nil, "u gives the default output back")
  keys("<Esc><Space>mg")
end)

test(
  "a change of channels with no converter is refused through the API, the text and the graph, and changes nothing",
  function()
    local start_options = paw.option.snapshot()
    do
      local p = song()
      local ok, err = pcall(api.node_set, paw.graph.head(paw.master.id), { channels = 6 })
      eq(ok, false, "six channels for the master of the song")
      eq(tostring(err):find(MASTER, 1, true) ~= nil, true, "paw.api.node_set: " .. tostring(err))
      local text = paw.graph.export(paw.master.id)
      local wide = text:gsub("(master #%d+)", "%1 channels=6")
      eq(wide ~= text, true, text)
      local applied = paw.graph.import(paw.master.id, wide)
      eq(applied.refused, true, "paw.graph.import of the text of the master")
      eq(applied.message:find(MASTER, 1, true) ~= nil, true, applied.message)
      local stereo = paw.graph.export(p.surround):gsub("channels=6", "channels=2")
      local nested = paw.graph.import(p.surround, stereo)
      eq(nested.message:find(FILM, 1, true) ~= nil, true, "into the master of a subproject: " .. nested.message)
      local file = T.scratch .. "/surround.chain"
      T.write_file(file, stereo)
      keys(":graph.import Surround " .. file .. "<CR>")
      eq(said():find(FILM, 1, true) ~= nil, true, ":graph.import: " .. said())
      local refused, why = pcall(api.node_set, paw.graph.head(p.film_master), { channels = 2 })
      eq(refused, false, "two channels for the master of Film, which takes six")
      eq(
        tostring(why):find("Master needs audio with channels=2, and Surround gives channels=6", 1, true) ~= nil,
        true,
        tostring(why)
      )
      eq({ channels(paw.master.id), channels(p.surround), channels(p.film_master) }, { 2, 6, 6 }, "nothing changed")
    end
    do
      paw.option.restore(start_options)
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
      eq(
        tostring(wrong):find("the stream kind `audio` has no property `lyrics`", 1, true) ~= nil,
        true,
        tostring(wrong)
      )
    end
  end
)

test("the text of a mono bus writes its channels, and the chain schema has channels and the converters", function()
  local start_options = paw.option.snapshot()
  do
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
  end
  do
    paw.option.restore(start_options)
    local schema = paw.json.decode(api.chain_schema())
    local audio, converters = nil, {}
    for _, stream in ipairs(schema.streams) do
      if stream.stream == "audio" then audio = stream end
    end
    eq(audio.props[1].key, "channels", "audio has channels")
    for _, kind in ipairs(schema.producers) do
      if kind.converts then converters[#converters + 1] = kind.kind end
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
  end
end)
