local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- The last message paw gave.
local function said()
  local m = paw.ui.messages()[#paw.ui.messages()]
  return m and m.text or ""
end

--- The song of the screens of the design: Kick and Snare in the group
--- Drums, Bass with a synth and a compressor that listens to Kick and a
--- send to the bus Reverb, Vocal with a send to Reverb, Pad, and the VCA
--- Rhythm over Kick, Snare and Bass. The cursor is on Bass.
local function song()
  T.start()
  local burned = paw.add_part({ name = "ids" })
  while paw.graph.head(burned.id) < 1000 do
    burned = paw.add_part({ name = "ids" })
  end
  T.fresh()
  paw.ui.focus("arrange")
  local p = {}
  p.kick = paw.add_part({ name = "Kick" })
  p.snare = paw.add_part({ name = "Snare" })
  p.bass = paw.add_part({ name = "Bass" })
  p.bass:add_device("synth")
  p.compressor = p.bass:add_device("compressor")
  p.bass:add_clip({
    name = "line",
    start = 0,
    length = 4,
    notes = { { pitch = 36, start = 0, length = 1, velocity = 90 } },
  })
  p.vocal = paw.add_part({ name = "Vocal" })
  p.pad = paw.add_part({ name = "Pad" })
  p.reverb = paw.add_part({ name = "Reverb" })
  api.node_set(paw.graph.head(p.reverb.id), { role = "bus" })
  p.bass:send(p.reverb, -9)
  p.vocal:send(p.reverb, -12)
  p.drums = paw.groups.make({ p.kick, p.snare }, "Drums")
  p.rhythm = paw.vca.make({ p.kick, p.snare, p.bass }, "Rhythm")
  p.compressor:set_sidechain(p.kick)
  api.undo_checkpoint()
  T.settle()
  paw.cursor.set_part(p.bass)
  keys("<Esc>")
  return p
end

local function gain(part) return api.node_get(paw.graph.head(part.id)).gain end

test("<Space>mg shows the project graph over the windows, and <Space>mg again gives them back", function()
  song()
  keys("<Space>mg")
  eq(paw.layout.current().view, "graph", "the graph has the window")
  T.expect_screen("project_80", 80, 24, { mask_ids = true, styles = false })
  T.expect_screen("project_120", 120, 40, { mask_ids = true, styles = false })
  keys("<Space>mg")
  eq(paw.layout.current().view, "arrange", "the arrange view is back")
end)

test(":graph Bass shows the part graph of Bass, with its text at 120 columns", function()
  song()
  keys(":graph Bass<CR>")
  T.expect_screen("part_80", 80, 24, { mask_ids = true, styles = false })
  T.expect_screen("part_120", 120, 40, { mask_ids = true, styles = false })
  keys("zw")
  eq(paw.ui.views:get("graph").scope, nil, "zw gives the project graph")
end)

test("+ and - change the gain of the node by 1 dB as one undo step, and say what they did", function()
  local p = song()
  keys("<Space>mg")
  keys("+")
  eq(gain(p.bass), 1, "the gain of Bass")
  eq(said(), "Bass: gain 0.0 dB to 1.0 dB", "the message")
  keys("3-")
  eq(gain(p.bass), -2, "three steps down")
  keys("u")
  eq(gain(p.bass), 1, "one u undoes one change")
  keys("]")
  T.advance(1100)
  eq(api.node_get(paw.graph.head(p.bass.id)).pan, 0.1, "] pans to the right")
end)

test("the motions only move: j k along the column, l h along the signal, $ to the master", function()
  local p = song()
  keys("<Space>mg")
  local view = paw.ui.views:get("graph")
  local function at() return view:item().name end
  local before = paw.graph.project().revision
  local cases = {
    { "", "Bass", "the cursor starts on Bass" },
    { "l", "Master", "l follows the output of Bass" },
    { "h", "Vocal", "h goes back to the node that feeds it on the nearest row" },
    { "k", "Bass", "k is the node above in the column" },
    { "j", "Vocal", "j is the next node in the column" },
    { "gg", "Kick", "gg is the first node" },
    { "j", "Snare", "j in the first column" },
    { "w", "Bass", "w is the next node in the order of reading" },
    { "w", "s1", "the send of Bass is a stop after it" },
    { "b", "Bass", "b goes back" },
    { "e", "Bass", "e is the last node of the path before the master" },
    { "^", "Bass", "^ is the start of the path" },
    { "$", "Master", "$ is the master" },
    { "0", "Kick", "0 is the first column" },
  }
  for _, case in ipairs(cases) do
    if case[1] ~= "" then keys(case[1]) end
    eq(at(), case[2], case[3])
  end
  eq(paw.graph.project().revision, before, "the motions change nothing")
  eq(gain(p.bass), 0, "the gain of Bass stays")
end)

test("e and ^ walk the whole path along the signal, across a send, and stop before the master", function()
  local p = song()
  keys("<Space>mg")
  local view = paw.ui.views:get("graph")
  local rows = {
    { "kick", "", "e", "Drums", "e goes up to the group, the node before the master" },
    { "drums", "", "^", "Kick", "^ goes back to the node that feeds the group" },
    { "reverb", "", "^", "Vocal", "^ goes back across the send of Vocal: three stops, two steps" },
    { "reverb", "", "e", "Reverb", "e at the end of the path stays: the master is not a stop" },
    { "vocal", "w", "e", "Reverb", "e from the send label of Vocal goes to the bus" },
    { "vocal", "w", "^", "Vocal", "^ from the send label goes back to Vocal" },
    { "pad", "", "e", "Pad", "e on a node that feeds only the master stays" },
  }
  for _, row in ipairs(rows) do
    view:go(paw.graph.head(p[row[1]].id))
    keys(row[2] .. row[3])
    eq(view:item().name, row[4], row[5])
  end
end)

test("]w then dd on the wire of a send removes the send, and u gives it back", function()
  local p = song()
  keys("<Space>mg")
  local view = paw.ui.views:get("graph")
  keys(")w")
  eq(view:line() ~= nil, true, "the cursor is on a wire")
  for _ = 1, 3 do
    if view:line() and view:line().send then break end
    keys(")w")
  end
  eq(view:line() and view:line().send ~= nil, true, "a wire of Bass is its send")
  T.expect_screen("wire_80", 80, 24, { rows = { 1, 3 }, styles = false })
  keys("dd")
  eq(said(), "Bass: removed send s1 to Reverb", "the message")
  eq(#api.part_get(p.bass.id).sends, 0, "the send is gone")
  keys("u")
  eq(#api.part_get(p.bass.id).sends, 1, "u gives it back")
end)

test(
  "the wire mode marks the nodes that refuse with ×, Enter on one says why, Esc cancels, and Enter joins Vocal to Drums as one undo step",
  function()
    local p = song()
    keys("<Space>mg")
    local view = paw.ui.views:get("graph")
    view:go(paw.graph.head(p.reverb.id))
    keys("<localleader>w")
    view:go(paw.graph.head(p.bass.id))
    T.expect_screen("refused_80", 80, 24, { styles = false })
    keys("<CR>")
    eq(said(), "Reverb into Bass makes a loop: Bass, Reverb, Bass; nothing changed", "the refusal")
    eq(view.mode ~= nil, true, "the wire mode stays")
    keys("<Esc>")
    eq(view.mode, nil, "Esc leaves the wire mode")
    eq(paw.layout.current().view, "graph", "Esc does not close the view")
    view:go(paw.graph.head(p.vocal.id))
    keys("<localleader>w")
    view:go(paw.graph.head(p.drums.id))
    keys("<CR>")
    eq(said(), "Vocal: output Master to Drums", "the message")
    eq(api.part_get(p.vocal.id).output, p.drums.id, "Vocal plays into Drums")
    keys("u")
    eq(api.part_get(p.vocal.id).output, nil, "u gives the default output back")
    eq(said(), "undid Vocal: output Master to Drums", "u names the wire")
  end
)

test("K on a node tells its role, inserts, output, send and VCA", function()
  song()
  keys("<Space>mg")
  keys("K")
  T.expect_screen("describe_80", 80, 24, { mask_ids = true, styles = false })
  keys("<Esc>")
end)

test("\\c draws the control wires of the VCA in the margin, and \\c again hides them", function()
  song()
  keys("<Space>mg")
  keys("<localleader>c")
  T.expect_screen("control_80", 80, 24, { mask_ids = true, rows = { 1, 16 }, styles = false })
  keys("<localleader>c")
  eq(paw.ui.views:get("graph").control, false, "the lines are hidden again")
end)

test("a rename, a new lane and another project show in the graph at once", function()
  local p = song()
  keys(":graph Bass<CR>")
  T.screen(80, 24)
  keys(":part.rename Bass2<CR>")
  eq(T.screen(80, 24):find("▌Bass2", 1, true) ~= nil, true, "the card has the new name")
  local before = #paw.lanes.clip_lanes(p.bass.id)
  api.clip_add(p.bass.id, { file = "tests/fixtures/shape.wav", start = 8, name = "di" })
  local lanes = #paw.lanes.clip_lanes(p.bass.id)
  eq(lanes, before + 1, "the audio clip made a lane")
  local shown = 0
  for _, item in pairs(paw.ui.views:get("graph"):build(80).items) do
    shown = shown + (item.kind == "lane" and 1 or 0)
  end
  eq(shown, lanes, "each lane of the part shows")
  keys("zw")
  T.fresh()
  local other = paw.add_part({ name = "Solo" })
  keys("<Space>mg")
  eq(paw.ui.views:get("graph"):item().name, "Solo", "the graph of the new project")
  eq(other.id ~= nil, true, "a part")
end)

test("a curve lane shows in the part graph as a control line to its parameter, and not in the project graph", function()
  local p = song()
  api.lane_add(p.bass.id, { target = "volume", points = { { 0, -6 }, { 4, 0 } } })
  api.lane_add(p.bass.id, { target = "param", device = p.compressor.id, param = "threshold" })
  keys("<Space>mg")
  local view = paw.ui.views:get("graph")
  for _, item in pairs(view:build(80).items) do
    eq(
      item.kind ~= "lane" and item.name ~= "?",
      true,
      "the project graph has no lane and no unknown VCA: " .. item.name
    )
  end
  eq(view:build(80).moved_by[paw.graph.head(p.bass.id)], { "Rhythm" }, "only the VCA moves the gain of Bass")
  keys(":graph Bass<CR>")
  local curves = {}
  for _, line in ipairs(view:build(80).lines) do
    local from = view.model.items[line.from]
    if line.kind == "control" and from and from.kind == "lane" then curves[from.name] = line.port end
  end
  eq(
    curves,
    { ["⌇ Volume"] = 3, ["⌇ Compressor › Threshold"] = 2 },
    "each curve lane goes to the row of its parameter"
  )
  T.expect_screen("curve_80", 80, 24, { mask_ids = true, styles = false })
end)

test(
  "a producer shows in the part graph between the lane it reads and the lane it keeps, and not in the project graph",
  function()
    local p = song()
    paw.producers.define("test.up", {
      tier = "kernel",
      ports = { { port = "in", type = "midi" }, { port = "out", out = true, type = "midi" } },
      run = function() return { notes = {} } end,
    })
    T.after(function() paw.producers.remove("test.up") end)
    p.pad:add_clip({ name = "A", start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
    paw.flush()
    local applied =
      paw.graph.import("Pad", paw.graph.export(p.pad) .. 'producer test.up #p1\n"Notes" -> #p1\n#p1 => "Voicing"\n')
    eq(applied.refused, false, applied.message)
    keys("<Space>mg<localleader>a")
    local view = paw.ui.views:get("graph")
    for _, item in pairs(view:build(80).items) do
      eq(item.name:find("test.up", 1, true), nil, "the project graph has no producer")
    end
    keys(":graph Pad<CR>")
    local model = view:build(80)
    local chain = {}
    for _, line in ipairs(model.lines) do
      chain[#chain + 1] = model.items[line.from].name .. " > " .. model.items[line.to].name
    end
    table.sort(chain)
    local producer
    for _, item in pairs(model.items) do
      if item.name:find("test.up", 1, true) then producer = item.name end
    end
    eq(producer, "⚙ test.up", "the card of the producer")
    eq(chain, {
      "Pad > @Master",
      "♩ Notes > Pad",
      "♩ Notes > ⚙ test.up",
      "♩ Voicing > Pad",
      "⚙ test.up > ♩ Voicing",
    }, "Notes feeds the producer, its store wire feeds Voicing, and both lanes play into Pad")
    T.expect_screen("producer_80", 80, 24, { mask_ids = true, styles = false })
  end
)
