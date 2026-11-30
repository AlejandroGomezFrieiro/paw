-- The grammar of the devices view (paw/views/devices_keys.tl): operators,
-- text objects, insert mode at a caret, visual mode, the Ex commands and
-- the states that change what you hear, each with the real keys. Golden
-- screens show the title and the status line of each mode. Loaded by
-- tests/suite.lua with its helpers.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- The chain of the part `t` as text: the kinds of its devices in series,
--- a split as `kind(branch | branch)`, and `~` after a bypassed device.
local function shape(t)
  local chain = paw.chain.get({ part = t.id })
  local function dev(id)
    local d = api.device_get(id)
    return d.kind .. (d.bypass and "~" or "")
  end
  local split
  local function nodes(list)
    local out = {}
    for _, n in ipairs(list) do
      out[#out + 1] = n.split and split(n.split) or dev(n.device)
    end
    return table.concat(out, " ")
  end
  split = function(s)
    local bs = {}
    for _, b in ipairs(s.branches) do
      bs[#bs + 1] = nodes(b.nodes)
    end
    return s.kind .. "(" .. table.concat(bs, " | ") .. ")"
  end
  if not chain then
    local out = {}
    for _, id in ipairs(api.part_get(t.id).devices) do
      out[#out + 1] = dev(id)
    end
    return table.concat(out, " ")
  end
  return nodes(chain.root.branches[1].nodes)
end

--- A part named `name` with devices of the kinds `kinds` in series.
local function part_with(name, kinds)
  local t = paw.add_part({ name = name })
  for _, kind in ipairs(kinds) do
    t:add_device(kind)
  end
  return t
end

--- A part with an EQ, a layer of a dry branch and a branch with a
--- saturation and a compressor, and a limiter.
local function with_layer()
  local t = part_with("Bus", { "eq", "saturation", "compressor", "limiter" })
  local h = paw.chain.of({ part = t.id })
  local ids = api.part_get(t.id).devices
  local id = paw.chain.wrap(h, { ids[2], ids[3] }, "layer", { branches = 2 }).id
  local split = paw.chain.find(paw.chain.get(h), id).split
  paw.chain.move(h, ids[2], { branch = split.branches[2].id, index = 1 })
  paw.chain.move(h, ids[3], { branch = split.branches[2].id, index = 2 })
  return t
end

--- The devices view alone on the screen, on the part `t`, with the keys.
local function open(t)
  paw.cursor.set_part(t)
  keys(":only<CR>")
  keys(":e devices<CR>")
  paw.ui.focus("devices")
  paw.ui.message = nil
  api.ui_snapshot(100, 24)
end

local function message() return tostring(paw.ui.message and paw.ui.message.text) end

local function cursor_name() return paw.ui.views:get("devices"):node().node.name end

test("dd cuts a node and p pastes it after the cursor, each one undo step", function()
  T.start()
  local t = part_with("Lead", { "eq", "compressor", "saturation", "limiter" })
  open(t)
  keys("ldd")
  eq(shape(t), "eq saturation limiter", "dd cuts the compressor")
  eq(message(), "cut Compressor", "and says what it cut")
  keys("p")
  eq(shape(t), "eq saturation compressor limiter", "p pastes it after the cursor")
  keys("u")
  eq(shape(t), "eq saturation limiter", "one u takes back the paste")
  keys("u")
  eq(shape(t), "eq compressor saturation limiter", "one u takes back the cut")
  keys("gg2dd")
  eq(shape(t), "saturation limiter", "2dd cuts two nodes in series")
  keys("P")
  eq(shape(t), "eq compressor saturation limiter", "P pastes both before the cursor")
end)

test(">> and << move a node in the order of the signal, and out of a split at its end", function()
  T.start()
  local t = with_layer()
  open(t)
  keys(">>")
  eq(shape(t), "layer( | saturation compressor) eq limiter", ">> moves the EQ after the layer")
  keys("u")
  keys("ggzRlllll")
  eq(cursor_name(), "Compressor", "the cursor is on the last node of the branch")
  keys(">>")
  eq(shape(t), "eq layer( | saturation) compressor limiter", "at the end of a branch, >> goes out of the split")
  keys("2<lt><lt>")
  eq(shape(t), "compressor eq layer( | saturation) limiter", "2<< moves it two places earlier")
end)

test("the text objects of the graph take a branch, its nodes, a split and the chain", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("zRllll")
  keys("dib")
  eq(shape(t), "eq layer( | ) limiter", "dib empties the branch")
  keys("u")
  keys("zRllll")
  keys("dab")
  eq(shape(t), "eq layer() limiter", "dab removes the branch")
  keys("u")
  keys("zRllll")
  keys("yasG")
  keys("p")
  eq(
    shape(t),
    "eq layer( | saturation compressor) limiter layer( | saturation compressor)",
    "yas then p copies the split"
  )
  keys("u")
  keys("ggdie")
  eq(shape(t), "", "die cuts the entire chain")
end)

test("gs wraps in a split of a kind letter, cs changes the kind and ds unwraps", function()
  T.start()
  local t = part_with("Gtr", { "eq", "compressor", "limiter" })
  open(t)
  keys("lgsinl")
  eq(shape(t), "eq layer(compressor | ) limiter", "gsinl wraps the node in a layer")
  keys("csb")
  eq(shape(t), "eq band(compressor | ) limiter", "csb makes it a band split")
  keys("zoll")
  eq(cursor_name(), "Compressor", "on the device in the first band")
  keys("ds")
  eq(shape(t), "eq compressor limiter", "ds keeps the branch of the cursor")
  keys("ggvlgs3b")
  eq(
    shape(t),
    "band(eq compressor |  | ) limiter",
    "in visual mode gs takes the kind, and a count before it the branches"
  )
end)

test("gc bypasses devices and mutes branches; ~ bypasses the node", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("gcc")
  eq(shape(t), "eq~ layer( | saturation compressor) limiter", "gcc bypasses the node")
  keys("~")
  eq(shape(t), "eq layer( | saturation compressor) limiter", "~ lets it play again")
  keys("zRlll")
  keys("gcab")
  local branch = paw.chain.get({ part = t.id }).root.branches[1].nodes[2].split.branches[2]
  eq(branch.mute, true, "gcab mutes the branch")
end)

test("i inserts at a caret, each key one node, and all of one insert is one undo step", function()
  T.start()
  local t = part_with("Vox", { "eq", "limiter" })
  open(t)
  keys("li")
  eq(paw.keymap.mode, "i", "insert mode")
  keys("ces")
  eq(shape(t), "eq compressor eq saturation limiter", "c e s insert three devices before the limiter")
  keys("<BS>")
  eq(shape(t), "eq compressor eq limiter", "<BS> takes back the last one")
  keys("<Esc>")
  eq(message(), "inserted 2 devices", "Esc says what it inserted")
  keys("u")
  eq(shape(t), "eq limiter", "one u takes back the whole insert")
  keys("ggi3B")
  eq(shape(t), "band( |  | ) eq limiter", "3B inserts a band split with three bands")
  keys("c<Esc>")
  eq(shape(t), "band(compressor |  | ) eq limiter", "the caret went into its first band")
end)

test("R in insert mode asks for the name of the rack on the command line, and the insert goes on in it", function()
  T.start()
  local t = part_with("Vox", { "eq" })
  open(t)
  local said = {}
  local notify = paw.notify
  paw.notify = function(text, ...)
    said[#said + 1] = text
    return notify(text, ...)
  end
  T.after(function() paw.notify = notify end)
  keys("iR")
  local prompt = paw.ui.prompt()
  eq({ prompt.prompt, prompt.before .. prompt.after }, { "Rack name: ", "Rack 1" }, "R asks for a name")
  keys("Drms<Left><Left>u<End>x<BS><CR>")
  eq(said, { "inserted Drums" }, "the prompt says what it inserted once")
  eq(paw.keymap.mode, "i", "insert mode goes on")
  keys("c<Esc>")
  local rack = paw.chain.get({ part = t.id }).root.branches[1].nodes[1].split
  eq(rack.name, "Drums", "the rack has the name typed, with the cursor keys")
  eq(shape(t), "chain(compressor) eq", "the compressor went into the rack")
  eq(message(), "inserted 1 device, 1 container", "the insert ends once, with Esc")
  keys("u")
  eq(shape(t), "eq", "one u takes back the rack, its name and its device")
  said = {}
  keys("iR<Esc>")
  eq(said, { "inserted Rack 1" }, "Esc says it once too")
  eq(paw.keymap.mode, "i", "Esc cancels the prompt and stays in insert mode")
  keys("<Esc>")
  eq(paw.chain.get({ part = t.id }).root.branches[1].nodes[1].split.name, "Rack 1", "Esc keeps the first name")
  keys("u")
  eq(shape(t), "eq", "one u takes back the rack")
end)

test("Ctrl-o in insert mode does one command of normal mode, then inserts again at the cursor", function()
  T.start()
  local t = part_with("Vox", { "eq", "limiter" })
  open(t)
  keys("i<C-o>")
  eq(paw.keymap.mode, "n", "normal mode for one command")
  keys("l")
  eq(paw.keymap.mode, "i", "insert mode again after it")
  keys("c<Esc>")
  eq(shape(t), "eq compressor limiter", "the caret is before the node of the cursor")
  keys("u")
  eq(shape(t), "eq limiter", "one u takes back the insert")
end)

test("Esc after Ctrl-o in insert mode cancels only the command, and the insert goes on", function()
  T.start()
  local t = part_with("Vox", { "eq", "limiter" })
  open(t)
  local edges = {}
  local handler = paw.on(paw.keymap.mode_changed, function(e) edges[#edges + 1] = e.insert or "-" end)
  T.after(function() paw.off(handler) end)
  keys("ic<C-o><Esc>")
  eq(paw.keymap.mode, "i", "insert mode again")
  keys("c<Esc>")
  eq(shape(t), "compressor compressor eq limiter", "both nodes went in")
  eq(edges, { "begin", "hold", "resume", "end" }, "one insert")
  keys("u")
  eq(shape(t), "eq limiter", "one u takes back both nodes")
end)

test("J joins the branches that V selects into one series", function()
  T.start()
  local t = with_layer()
  local h = paw.chain.of({ part = t.id })
  local layer = paw.chain.get(h).root.branches[1].nodes[2].split
  paw.chain.move(h, api.part_get(t.id).devices[4], { branch = layer.branches[1].id, index = 1 })
  open(t)
  eq(shape(t), "eq layer(limiter | saturation compressor)", "two branches")
  paw.ui.views:get("devices").cursor = layer.branches[1].id
  keys("VjJ")
  eq(shape(t), "eq layer(limiter saturation compressor)", "one branch with the nodes of both in series")
  eq(message(), "joined 2 branches into one series", "J says what it did")
  keys("u")
  eq(shape(t), "eq layer(limiter | saturation compressor)", "one u")
  keys("VJ")
  eq(message(), "`J` joins two or more branches of one split: select them with `V`", "one branch is not enough")
end)

test("o adds a branch below and starts insert mode in it; out of a split it makes a layer", function()
  T.start()
  local t = part_with("Keys", { "eq", "compressor" })
  open(t)
  keys("lo")
  eq(paw.keymap.mode, "i", "insert mode in the new branch")
  keys("r<Esc>")
  eq(shape(t), "eq layer(compressor | reverb)", "the compressor went into a layer, the reverb into branch 2")
  keys("u")
  eq(shape(t), "eq compressor", "one u")
end)

test("paw.insert.add with view = devices adds a key to the insert mode of the graph", function()
  T.start()
  local t = part_with("Pad", { "eq" })
  T.after(function()
    paw.insert.remove("C", "devices")
    paw.opt.graph_insertkeys = { "c", "e", "s", "g", "l", "d", "r", "u", "m", "R", "L", "B", "M", "S" }
  end)
  paw.insert.add("C", { view = "devices", device = "chorus", desc = "A chorus" })
  paw.opt.graph_insertkeys = { "c", "C" }
  open(t)
  keys("iCe<Esc>")
  eq(shape(t), "chorus eq", "C inserts a chorus, and e is no insert key any more")
end)

test("v, V and Ctrl-v select nodes, branches and a block; an operator acts on all of it", function()
  T.start()
  local t = part_with("Drums", { "eq", "compressor", "saturation", "limiter" })
  open(t)
  keys("vld")
  eq(shape(t), "saturation limiter", "vld cuts two nodes")
  keys("u")
  local h = paw.chain.of({ part = t.id })
  local ids = api.part_get(t.id).devices
  paw.chain.wrap(h, { ids[2], ids[3] }, "layer", { branches = 2 })
  paw.chain.move(h, ids[3], { branch = paw.chain.get(h).root.branches[1].nodes[2].split.branches[2].id, index = 1 })
  keys("zRggllljk")
  eq(cursor_name(), "Compressor", "on the device of the first band")
  keys("<C-v>jj")
  keys("gc")
  eq(shape(t), "eq layer(compressor~ | saturation~) limiter", "a block bypasses the device of each branch")
  keys("jVd")
  eq(shape(t), "eq layer(compressor~) limiter", "V takes the whole branch")
end)

test("the value keys change the wet mix of a device and the gain of a branch", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("3-")
  eq(api.device_get(api.part_get(t.id).devices[1]).params.fx_wet, 85, "3- lowers the wet mix 15 %")
  keys("]")
  eq(api.device_get(api.part_get(t.id).devices[1]).params.fx_gain, 1, "] raises the output gain 1 dB")
  keys("zRllj+")
  local branch = paw.chain.get({ part = t.id }).root.branches[1].nodes[2].split.branches[2]
  eq(branch.gain, 1, "+ on a branch raises its gain 1 dB")
end)

test("\\s solos a branch alone, \\b bypasses the chain and brings each device back, \\a flips variants", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("zRlll")
  keys("\\s")
  local split = paw.chain.get({ part = t.id }).root.branches[1].nodes[2].split
  eq({ split.branches[1].solo or false, split.branches[2].solo }, { false, true }, "the branch plays alone")
  keys("\\s")
  split = paw.chain.get({ part = t.id }).root.branches[1].nodes[2].split
  eq(split.branches[2].solo or false, false, "again: no solo")
  keys("gggcc")
  keys("\\b")
  eq(shape(t), "eq~ layer( | saturation~ compressor~) limiter~", "\\b bypasses every device")
  keys("\\b")
  eq(shape(t), "eq~ layer( | saturation compressor) limiter", "again: each device as it was")
  keys(":chain.ab.store<CR>")
  keys("~")
  keys("\\a")
  eq(shape(t), "eq~ layer( | saturation compressor) limiter", "\\a plays the stored variant")
  T.expect_screen("variant_b", 100, 24, { rows = { 1, 2 } })
  keys("\\a")
  eq(shape(t), "eq layer( | saturation compressor) limiter", "\\a again: the first")
end)

test("the Ex commands of the graph wrap, unwrap and add branches", function()
  T.start()
  local t = part_with("Bass", { "eq", "compressor" })
  open(t)
  keys(":wrap band 120 2k<CR>")
  eq(shape(t), "band(eq |  | ) compressor", ":wrap band with two crossovers makes three bands")
  local split = paw.chain.get({ part = t.id }).root.branches[1].nodes[1].split
  eq(split.values.xover, { 120, 2000 }, "at 120 Hz and 2 kHz")
  keys(":xover 100 3k<CR>")
  split = paw.chain.get({ part = t.id }).root.branches[1].nodes[1].split
  eq(split.values.xover, { 100, 3000 }, ":xover sets them")
  keys(":branch add Air<CR>")
  eq(shape(t), "band(eq |  |  | ) compressor", ":branch add adds a branch")
  keys(":unwrap all<CR>")
  eq(shape(t), "eq compressor", ":unwrap all puts the branches in series")
end)

-- The title and the status line show each mode.
test("each mode shows in the title and the status line of the devices view", function()
  T.start()
  local t = with_layer()
  open(t)
  T.expect_screen("mode_normal", 100, 24)
  keys("li")
  T.expect_screen("mode_insert", 100, 24)
  keys("<Esc>vl")
  T.expect_screen("mode_visual", 100, 24)
  keys("<Esc>ggzRllV")
  T.expect_screen("mode_visual_line", 100, 24)
  keys("<Esc>d")
  T.expect_screen("mode_pending", 100, 24, { rows = { 1, 2 } })
  keys("<Esc>")
end)

--- The split at the place `i` of the top level of the chain of `t`.
local function top_split(t, i) return paw.chain.get({ part = t.id }).root.branches[1].nodes[i].split end

test("a split that the kernel refuses leaves no stand-in device in the chain or in the undo step", function()
  T.start()
  local t = part_with("Keys", { "eq", "limiter" })
  open(t)
  keys("lie3M")
  eq(shape(t), "eq eq limiter", "a mid/side split has two branches, so 3M is refused and no Utility stays")
  keys("<Esc>u")
  eq(shape(t), "eq limiter", "one u takes back the insert")
  keys("<C-r>")
  eq(shape(t), "eq eq limiter", "redo brings back the EQ alone")
end)

test("p of a split whose kind no loaded extension defines is refused, and leaves no stand-in device", function()
  T.start()
  local dir = T.scratch .. "/graph-keys/drums"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/init.lua", 'paw.chain.define_kind("drums.transient", { min = 2, max = 2, first = 2 })')
  T.after(function()
    if paw.ext.loaded.drums then paw.ext.unload("drums") end
  end)
  eq(paw.ext.load(dir).ok, true, "the extension of the kind loads")
  local t = part_with("Kit", { "eq", "compressor", "limiter" })
  paw.chain.wrap(paw.chain.of({ part = t.id }), { api.part_get(t.id).devices[2] }, "drums.transient", { branches = 2 })
  open(t)
  keys("lyin")
  paw.ext.unload("drums")
  keys("Gp")
  eq(shape(t), "eq drums.transient(compressor | ) limiter", "the paste is refused, and no Utility stays")
end)

test("c cuts the nodes and opens the picker at their place in insert mode, and one u takes all of it back", function()
  T.start()
  local t = part_with("Lead", { "eq", "compressor", "limiter" })
  open(t)
  keys("lcin")
  eq(shape(t), "eq limiter", "c cut the compressor")
  eq(paw.keymap.mode, "i", "insert mode")
  eq(paw.pick.state() and paw.pick.state().title, "Add a device", "the picker of devices is open")
  keys("reverb<CR>")
  eq(shape(t), "eq reverb limiter", "the device chosen goes at the place of the cut")
  keys("<Esc>u")
  eq(shape(t), "eq compressor limiter", "one u takes back the change")
end)

test("cc on a device opens its presets, and on a split asks for a name", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("cc")
  eq(paw.pick.state() ~= nil, true, "a picker of presets is open")
  keys("<Esc>lcc<C-u>Wide<CR>")
  eq(top_split(t, 2).name, "Wide", "the split has the name typed")
  keys("u")
  eq(top_split(t, 2).name ~= "Wide", true, "one u takes the name back")
end)

test("a adds a device after the node from the picker; a picker closed with Esc keeps no place", function()
  T.start()
  local t = part_with("Gtr", { "eq", "limiter" })
  open(t)
  keys("areverb<CR>")
  eq(shape(t), "eq reverb limiter", "a puts the device after the node")
  keys("u")
  keys("a<Esc>")
  paw.fx.add(t, "delay")
  eq(shape(t), "eq limiter delay", "a device that another view adds goes at the end, not at the old place")
end)

test("the picker that Ctrl-t or Ctrl-f opens again keeps the place of a; Esc there keeps no place", function()
  T.start()
  local t = part_with("Gtr", { "eq", "limiter" })
  open(t)
  keys("a<C-t><C-t><C-t>reverb<CR>")
  eq(shape(t), "eq reverb limiter", "after Ctrl-t, the device chosen still goes after the node")
  keys("u")
  local want = "eq limiter"
  for _, key in ipairs({ "<C-t>", "<C-f>" }) do
    keys("azzz" .. key .. "<Esc>")
    eq(paw.pick.state(), nil, key .. " then Esc closes the picker")
    paw.fx.add(t, "delay")
    want = want .. " delay"
    eq(shape(t), want, key .. " then Esc: a device that another view adds goes at the end")
  end
end)

test("= matches the output gain of a device to its input, from what played", function()
  T.start()
  local t = T.tone("Tone", 8)
  t:add_device("eq")
  t:add_device("eq")
  local last = api.part_get(t.id).devices[3]
  api.device_set_param(last, "fx_gain", 6)
  open(t)
  keys("G==")
  eq(
    message(),
    "play the song first: `=` sets the output gain from the last 3 seconds that played",
    "nothing played yet"
  )
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  T.next_block(40)
  keys("==")
  T.near(api.device_get(last).params.fx_gain, 0, 0.01, "6 dB louder out than in: = takes the 6 dB off")
  eq(
    message():match("^matched the loudness of 1 device over the 0%.%d s that played since the window opened$") ~= nil,
    true,
    "less than 3 s played: the message gives the time it matched on, " .. message()
  )
  keys("u")
  eq(api.device_get(last).params.fx_gain, 6, "one u")
  -- The meters of the tests after this one must start at rest.
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test("= after more than 3 seconds of play matches on the whole window", function()
  T.start()
  local t = T.tone("Tone", 32)
  t:add_device("eq")
  local eq_id = api.part_get(t.id).devices[2]
  api.device_set_param(eq_id, "fx_gain", 6)
  open(t)
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  T.advance(3500)
  keys("G==")
  T.near(api.device_get(eq_id).params.fx_gain, 0, 0.05, "= takes the 6 dB off")
  eq(message(), "matched the loudness of 1 device", "a full window: the message gives no time")
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test("two devices windows on two parts each keep the loudness of their part", function()
  T.start()
  local a, b = T.tone("Alpha", 8), T.tone("Beta", 8)
  open(a)
  keys(":devices.pin Alpha<CR>")
  keys(":vs<CR>")
  keys(":devices.pin Beta<CR>")
  api.ui_snapshot(100, 24)
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  T.next_block(20)
  for _, t in ipairs({ a, b }) do
    local meters = paw.chain.meters({ part = t.id })
    eq({ meters.measured, meters.loudness_out > -70 }, { true, true }, t.name .. " is measured")
  end
  keys(":close<CR>")
  eq(paw.chain.meters({ part = b.id }).measured, false, "the window of Beta closed: Beta is not measured")
  eq(paw.chain.meters({ part = a.id }).measured, true, "Alpha still is")
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test("a meter watch ends when its part is deleted", function()
  T.start()
  local t = T.tone("Tone", 8)
  api.meter_watch_set("test:1", t.id)
  api.meter_watch_set("test:1", t.id)
  eq(paw.chain.meters({ part = t.id }).measured, true, "the watch measures the part")
  api.part_remove(t.id)
  paw.flush()
  eq(api.meter_watches()["test:1"], nil, "the kernel ended the watch with its part")
end)

--- Type `typed` in the seat `seat`, one key a turn, as the kernel does.
local function keys_in(seat, typed)
  local K = paw._kernel
  for _, key in ipairs(paw.keymap.parse(typed)) do
    K.seat(seat)
    local ok, err = pcall(K.key, key)
    K.seat(0)
    eq(ok, true, tostring(err))
  end
end

--- The watchers whose names start with `prefix`.
local function watchers(prefix)
  local found = {}
  for who in pairs(api.meter_watches()) do
    if who:sub(1, #prefix) == prefix then found[#found + 1] = who end
  end
  return found
end

test("a project opened again measures the parts of the devices windows of each seat, and == matches", function()
  T.start()
  local t = T.tone("Tone", 32)
  t:add_device("eq")
  api.device_set_param(api.part_get(t.id).devices[2], "fx_gain", 6)
  local song = T.scratch .. "/graph-keys/reopen"
  open(t)
  keys(":set noproject_screen<CR>")
  T.after(function() paw.opt.project_screen = true end)
  keys(":w " .. song .. "<CR>")
  local K = paw._kernel
  K.seat_open(7, "terminal")
  T.after(function() K.seat_close(7, "terminal") end)
  keys_in(7, ":e devices<CR>")
  eq(#watchers("devices:7:"), 1, "the window of seat 7 watches the part")
  api.project_new()
  paw.flush()
  eq(next(api.meter_watches()), nil, "a new project has no watch")
  api.project_load(song)
  paw.flush()
  api.ui_snapshot(100, 24)
  local part = api.part_list()[1]
  local eq_id = api.part_get(part).devices[2]
  eq(#watchers("devices:0:"), 1, "the window of this seat watches the part again")
  eq(#watchers("devices:7:"), 1, "and so does the window of seat 7, whose turn it is not")
  eq(paw.chain.meters({ part = part }).measured, true, "the part of the project opened is measured")
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  T.advance(3500)
  keys("G==")
  T.near(api.device_get(eq_id).params.fx_gain, 0, 0.05, "= takes the 6 dB off")
  eq(message(), "matched the loudness of 1 device")
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test("a project that opens with a stored variant measures its part with no devices window", function()
  T.start()
  local t = T.tone("Tone", 8)
  t:add_device("eq")
  open(t)
  keys(":chain.ab.store<CR>")
  local song = T.scratch .. "/graph-keys/variant"
  keys(":w " .. song .. "<CR>")
  keys(":e mixer<CR>")
  api.project_new()
  paw.flush()
  eq(next(api.meter_watches()), nil, "a new project has no watch")
  api.project_load(song)
  paw.flush()
  local part = api.part_list()[1]
  eq(api.meter_watches()["ab:" .. part], part, "the stored variant has its watch")
  api.project_load(song)
  paw.flush()
  eq(api.meter_watches()["ab:" .. part], part, "and again when the same project opens again, with the same part ids")
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  T.next_block(20)
  eq(paw.chain.meters({ part = part }).loudness_out > -70, true, "so `\\a` has a level to match")
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test("a seat that closes ends the meter watches of its devices windows", function()
  T.start()
  local t = T.tone("Tone", 8)
  local K = paw._kernel
  paw.cursor.set_part(t)
  K.seat_open(7, "terminal")
  keys_in(7, ":e devices<CR>")
  eq(#watchers("devices:7:"), 1, "the window of seat 7 watches its part")
  K.seat_close(7, "terminal")
  eq(#watchers("devices:7:"), 0, "no watch of seat 7 stays")
end)

test("= names each device it leaves as it was, and why", function()
  T.start()
  local t = T.tone("Tone", 32)
  t:add_device("eq")
  open(t)
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  T.advance(3500)
  keys("gg=G")
  local synth = api.device_get(api.part_get(t.id).devices[1]).name
  eq(message(), "matched the loudness of 1 device; skipped " .. synth .. " (no input measured)")
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test("the loudness is measured only for the part that the devices window shows", function()
  T.start()
  local shown, other = T.tone("Shown", 8), T.tone("Other", 8)
  shown:add_device("eq")
  other:add_device("eq")
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  local frames = api.engine_get().loudness_frames
  T.next_block(10)
  eq(api.engine_get().loudness_frames, frames, "no window shows a chain: no loudness work")
  eq(paw.chain.meters({ part = shown.id }).loudness_out, -70, "and no loudness")
  open(shown)
  eq(paw.chain.meters({ part = shown.id }).measured, true, "the shown part is measured")
  eq(paw.chain.meters({ part = other.id }).measured, false, "the other part is not")
  T.next_block(10)
  eq(api.engine_get().loudness_frames > frames, true, "the engine measures while the window shows it")
  eq(paw.chain.meters({ part = shown.id }).loudness_out > -70, true, "the output of the shown part has a loudness")
  eq(paw.chain.meters({ part = other.id }).loudness_out, -70, "the part that no window shows has none")
  paw.cursor.set_part(other)
  api.ui_snapshot(100, 24)
  eq(paw.chain.meters({ part = shown.id }).measured, false, "the window follows the cursor: the first part stops")
  eq(paw.chain.meters({ part = other.id }).measured, true, "and the part it shows now is measured")
  keys(":e mixer<CR>")
  eq(paw.chain.meters({ part = other.id }).measured, false, "the window shows another view: nothing is measured")
  frames = api.engine_get().loudness_frames
  T.next_block(10)
  eq(api.engine_get().loudness_frames, frames, "and the engine does no loudness work")
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test("gm and gM link the devices to a macro of their container, each one undo step", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("zRlllll")
  eq(cursor_name(), "Compressor", "on the compressor in the layer")
  keys("gmib")
  local s = top_split(t, 2)
  eq(#s.macros, 1, "gm adds a macro")
  eq(#s.links, 2, "and links the main parameter of both devices of the branch")
  eq(s.links[1].depth, 0.25, "at 25 %")
  keys("u")
  eq(#(top_split(t, 2).macros or {}), 0, "one u takes the macro and the links back")
  keys("gMin")
  s = top_split(t, 2)
  eq({ #s.macros, #s.links, s.links[1].depth }, { 1, 1, 1 }, "gM makes a macro of the parameter, linked in full")
end)

test("zf folds the containers of a motion; znn enters one and zW shows the whole chain again", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("zRggzfG")
  eq(message(), "folded 1 container", "zfG folds the layer")
  keys("lznn")
  local v = paw.ui.views:get("devices")
  eq(v.scope, top_split(t, 2).id, "znn enters the layer")
  -- The rows above the meters of the devices: the path and the lane of the
  -- first branch, with no node of the chain outside the layer.
  T.expect_screen("scope_layer", 100, 24)
  keys("zW")
  eq(v.scope, nil, "zW shows the whole chain")
end)

test("\\S makes the solo follow the cursor across the branches; again, it stays", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("zRlll")
  keys("\\S")
  local function solos()
    local s = top_split(t, 2)
    return { s.branches[1].solo or false, s.branches[2].solo or false }
  end
  eq(solos(), { false, true }, "the branch of the cursor plays alone")
  keys("k")
  eq(solos(), { true, false }, "the solo follows to the branch above")
  keys("j")
  keys("k")
  keys("u")
  eq(solos(), { false, false }, "one u takes back \\S and each move of its solo")
  keys("<C-r>")
  eq(solos(), { true, false }, "Ctrl-r gives them back")
  keys("\\S")
  keys("j")
  eq(solos(), { true, false }, "after \\S again it stays")
end)

test("\\S keeps an edit made between its moves as a step of its own", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("zRlll")
  keys("\\S")
  local function solos()
    local s = top_split(t, 2)
    return { s.branches[1].solo or false, s.branches[2].solo or false }
  end
  keys(":t* volume -6<CR>")
  keys("k")
  eq(solos(), { true, false }, "the solo followed")
  keys("u")
  eq({ solos(), api.part_get(t.id).volume }, { { false, true }, -6 }, "u takes back the move, not the volume")
  keys("u")
  eq({ solos(), api.part_get(t.id).volume }, { { false, true }, 0 }, "the next u takes back the volume")
  keys("u")
  eq(solos(), { false, false }, "and the next one \\S")
end)

test("\\S on one part, then on another: each part's solo moves are one undo step", function()
  T.start()
  local a, b = with_layer(), with_layer()
  local function solos(t)
    local s = top_split(t, 2)
    return { s.branches[1].solo or false, s.branches[2].solo or false }
  end
  open(a)
  keys("zRlll")
  keys("\\S")
  keys("k")
  open(b)
  keys("zRlll")
  keys("\\S")
  keys("k")
  eq({ solos(a), solos(b) }, { { true, false }, { true, false } }, "each solo followed its cursor")
  keys("u")
  eq(
    { solos(a), solos(b) },
    { { true, false }, { false, false } },
    "one u takes back \\S on the second part and its move"
  )
  keys("u")
  eq(solos(a), { false, false }, "the next u takes back the first part's")
end)

test("\\S, then the devices view closes: another tool can open an undo group", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("zRlll")
  keys("\\S")
  keys(":e mixer<CR>")
  local ok, group = pcall(api.undo_group_open)
  eq(ok, true, tostring(group))
  api.undo_group_close(group)
end)

test("\\b keeps an effect before the instrument on, and names the instrument it matched to", function()
  T.start()
  local t = T.tone("Tone", 32)
  local synth = api.part_get(t.id).devices[1]
  t:add_device("eq")
  t:add_device("synth")
  t:add_device("eq")
  local ids = api.part_get(t.id).devices
  local before, second, after = ids[2], ids[3], ids[4]
  paw.chain.move(paw.chain.of({ part = t.id }), before, { before = synth })
  eq(api.part_get(t.id).devices[1], before, "the first eq plays before the first synth")
  api.device_set_param(after, "fx_gain", 6)
  open(t)
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  T.advance(3500)
  keys("\\b")
  eq(
    { api.device_get(before).bypass or false, api.device_get(synth).bypass or false, api.device_get(after).bypass },
    { false, false, true },
    "only the effect after the instruments is bypassed"
  )
  local name = api.device_get(second).name
  eq(message():find("(level matched to " .. name .. ", ", 1, true) ~= nil, true, message())
  keys("\\b")
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test("\\b after u bypasses the chain again", function()
  T.start()
  local t = part_with("Bus", { "eq", "limiter" })
  open(t)
  keys("\\b")
  eq(shape(t), "eq~ limiter~", "\\b bypasses every device")
  local held = api.part_get(t.id).meta.chain_ab.held
  eq(
    { held[tostring(api.part_get(t.id).devices[1])], #api.part_get(t.id).devices },
    { false, 2 },
    "the project keeps each state"
  )
  keys("u")
  eq(shape(t), "eq limiter", "u lets them play")
  eq(api.part_get(t.id).meta.chain_ab, nil, "and takes the kept states back")
  keys("\\b")
  eq(shape(t), "eq~ limiter~", "\\b bypasses them again")
  keys("\\b")
  eq(shape(t), "eq limiter", "\\b again lets them play")
end)

test("\\b on a part with an instrument bypasses the effects, keeps the instrument and matches its level", function()
  T.start()
  local t = T.tone("Tone", 32)
  t:add_device("eq")
  local synth_id, eq_id = api.part_get(t.id).devices[1], api.part_get(t.id).devices[2]
  api.device_set_param(eq_id, "fx_gain", 6)
  open(t)
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  T.advance(3500)
  keys("\\b")
  eq(
    { api.device_get(synth_id).bypass or false, api.device_get(eq_id).bypass },
    { false, true },
    "the synth plays alone"
  )
  T.near(api.part_get(t.id).volume, 6, 0.05, "the effects made it 6 dB louder: the volume goes up 6 dB")
  eq(
    message():match("^bypassed the effects, the instrument plays %(level matched, %+6%.%d dB%)") ~= nil,
    true,
    message()
  )
  keys("\\b")
  eq(api.device_get(eq_id).bypass, false, "the eq plays again")
  T.near(api.part_get(t.id).volume, 0, 0.001, "and the volume is as it was")
  paw.transport.stop()
  T.until_meters_at_rest()
  local only = T.tone("Alone", 4)
  open(only)
  keys("\\b")
  eq(message(), "the part has no effect to bypass", "an instrument alone has nothing to bypass")
end)

test("\\a with ab_match keeps the variant that plays as loud as the one before", function()
  T.start()
  local t = T.tone("Tone", 32)
  t:add_device("eq")
  local eq_id = api.part_get(t.id).devices[2]
  open(t)
  T.after(function() paw.transport.stop() end)
  paw.transport.seek(0)
  paw.transport.play()
  keys(":chain.ab.store<CR>")
  eq(api.part_get(t.id).meta.chain_ab.other.params[tostring(eq_id)].fx_gain, 0, "the project keeps the variant")
  api.device_set_param(eq_id, "fx_gain", 6)
  T.advance(3500)
  keys("\\a")
  eq(api.device_get(eq_id).params.fx_gain, 0, "variant B plays")
  eq(api.part_get(t.id).volume, 0, "B has not played yet: no level to match")
  T.advance(3500)
  keys("\\a")
  eq(api.device_get(eq_id).params.fx_gain, 6, "variant A plays")
  T.near(api.part_get(t.id).volume, -6, 0.01, "A is 6 dB louder: the volume goes down 6 dB")
  T.advance(3500)
  keys("\\a")
  T.near(api.part_get(t.id).volume, 0, 0.01, "B again: the volume as it was")
  keys(":chain.ab.clear<CR>")
  eq(api.part_get(t.id).meta.chain_ab, nil, ":chain.ab.clear forgets the variant")
  keys("u")
  eq(api.part_get(t.id).meta.chain_ab.b, true, "one u brings it back")
  paw.opt.ab_match = false
  T.advance(3500)
  keys("\\a")
  eq(api.part_get(t.id).volume, 0, "with ab_match off the volume stays")
  paw.transport.stop()
  T.until_meters_at_rest()
end)

test(
  "a stored variant keeps the loudness of its part measured while no window shows it, until it is forgotten",
  function()
    T.start()
    local t = T.tone("Tone", 8)
    t:add_device("eq")
    local function measured() return paw.chain.meters({ part = t.id }).measured end
    open(t)
    keys(":chain.ab.store<CR>")
    keys(":e mixer<CR>")
    eq(measured(), true, "`\\a` will match the level of what plays")
    keys(":e devices<CR>")
    keys(":chain.ab.clear<CR>")
    keys(":e mixer<CR>")
    eq(measured(), false, "the variant is forgotten: nothing is measured")
  end
)

test(
  "in insert mode | adds a branch, Tab picks, Ctrl-r pastes, Ctrl-u takes back and Enter goes to the inspector",
  function()
    T.start()
    local t = part_with("Pad", { "eq" })
    open(t)
    keys("yyiL")
    eq(shape(t), "layer( | ) eq", "L inserts a layer, and the caret goes into its first branch")
    keys("c|r")
    eq(shape(t), "layer(compressor |  | reverb) eq", "| adds a branch and the caret goes into it")
    keys('<C-r>"')
    eq(shape(t), "layer(compressor |  | reverb eq) eq", "Ctrl-r pastes the register at the caret")
    keys("<Tab>delay<CR>")
    eq(shape(t), "layer(compressor |  | reverb eq delay) eq", "Tab chooses a device at the caret")
    keys("<C-u>")
    eq(shape(t), "eq", "Ctrl-u takes back all of the insert")
    keys("g<CR>")
    eq(paw.keymap.mode, "n", "Enter ends insert mode")
    eq(paw.ui.focused, "inspector", "and goes to the inspector")
  end
)

test("paw.insert.add with view refuses a key that inserts nothing, and gives a default description", function()
  T.start()
  T.fails(
    function() paw.insert.add("Q", { view = "devices" }) end,
    "has a `device` or a `split`",
    "no device and no split"
  )
  T.after(function() paw.insert.remove("Q", "devices") end)
  eq(paw.insert.add("Q", { view = "devices", device = "chorus" }).desc, "A chorus", "the default description")
end)

--- The root split of the chain of the part `t`, or nil.
local function root_of(t)
  local chain = paw.chain.get({ part = t.id })
  return chain and chain.root
end

--- The first parameter of the device `id` that is its own.
local function own_param(id)
  for _, p in ipairs(api.device_get(id).param_info) do
    if p.key ~= "fx_wet" and p.key ~= "fx_gain" then return p end
  end
end

test("gm at the top level makes a macro of the chain and links the device, one undo step", function()
  T.start()
  local t = part_with("Lead", { "saturation" })
  open(t)
  keys("gmin")
  eq(message(), "linked 1 device to the macro of the chain at 25 %", "gm says what it linked")
  local root = root_of(t)
  eq(
    { #root.macros, #root.links, root.links[1].depth },
    { 1, 1, 0.25 },
    "a macro of the chain moves the device at 25 %"
  )
  keys("u")
  eq(#((root_of(t) or {}).macros or {}), 0, "one u takes the macro and the link back")
end)

test(":mod adds an LFO, gm links it, ] in the inspector deepens the link, and :mod.bake writes it to a lane", function()
  T.start()
  local t = part_with("Pad", { "saturation" })
  open(t)
  keys(":mod lfo 1/4<CR>")
  local lfo = root_of(t).modulators[1]
  eq({ lfo.kind, lfo.values.sync }, { "lfo", "1/4" }, ":mod lfo 1/4 adds an LFO on a quarter note")
  eq(message(), "added the modulator lfo to the chain", ":mod says what it added")
  keys("gmin")
  eq(root_of(t).links[1].source, lfo.id, "with one source, gm links it at once")
  local device = api.part_get(t.id).devices[1]
  local p = own_param(device)
  paw.ui.focus("inspector")
  keys("ggj")
  keys("]")
  T.near(root_of(t).links[1].depth, 0.30, 1e-9, "] on the row of the parameter deepens its one link by 5 %")
  keys("u")
  T.near(root_of(t).links[1].depth, 0.25, 1e-9, "one u takes the depth back")
  paw.ui.focus("devices")
  keys(":mod.bake 0 4<CR>")
  eq(message(), "baked 1 link of Saturation into lanes", ":mod.bake says what it wrote")
  eq(#(root_of(t).links or {}), 0, "the bake removes the link")
  local lanes = api.lane_list(t.id)
  eq({ #lanes, lanes[1].target, lanes[1].param }, { 1, "param", p.key }, "one lane of the parameter")
  local points = api.lane_points(lanes[1].id)
  eq(#points, 257, "64 points a beat over 4 beats")
  local base = api.device_get(device).params[p.key]
  T.near(points[1][2], base, 1e-6, "a sine starts at the base")
  local top = math.min(p.max, base + 0.25 * (p.max - p.min))
  T.near(points[17][2], top, 1e-6, "and a quarter of a beat later it is at the top of its depth")
  keys("u")
  eq({ #root_of(t).links, #api.lane_list(t.id) }, { 1, 0 }, "one u brings the link back and takes the lane")
end)

test(":mod with no words lists the sources, and a choice edits the values of one, one undo step", function()
  T.start()
  local t = part_with("Keys", { "saturation" })
  open(t)
  keys(":mod lfo 1/4<CR>")
  keys(":mod<CR>")
  keys("<CR>")
  keys("<C-u>rate=2 shape=saw<CR>")
  local values = root_of(t).modulators[1].values
  eq({ values.rate, values.shape, values.sync }, { 2, "saw", "1/4" }, "the words set the values, and the others stay")
  keys("u")
  eq(root_of(t).modulators[1].values.rate, nil, "one u takes the values back")
end)

test(":mod refuses a word it does not know, and :mod.bake refuses a follower", function()
  T.start()
  local t = part_with("Drums", { "saturation" })
  open(t)
  keys(":mod wobble<CR>")
  eq(message():match("^usage: :mod") ~= nil, true, "an unknown word gives the usage")
  keys(":mod follower<CR>")
  keys("gmin")
  keys(":mod.bake 0 4<CR>")
  eq(message(), "a follower moves with what plays: it has no lane to write", "a follower has no lane to write")
  eq(#root_of(t).links, 1, "and the link stays")
end)

test("A on a macro in the inspector gives it a lane, and the lane goes with its macro", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("zRl")
  keys(":macro Drive<CR>")
  local macro = top_split(t, 2).macros[1]
  paw.ui.focus("inspector")
  keys("ggjA")
  local lanes = api.lane_list(t.id)
  eq({ #lanes, lanes[1].target, lanes[1].node }, { 1, "macro", macro.id }, "a lane of the macro")
  eq(api.lane_points(lanes[1].id), { { 0, 0 } }, "with a point at the value of the macro at the cursor")
  keys("u")
  eq(#api.lane_list(t.id), 0, "one u takes the lane back")
  keys("<C-r>")
  paw.chain.remove({ part = t.id }, macro.id)
  eq(#api.lane_list(t.id), 0, "removing the macro removes its lane")
end)

test("the devices view shows the sources of the chain in the lane of mods, and the mixer the macros", function()
  T.start()
  local t = part_with("Bass", { "saturation" })
  open(t)
  keys(":mod lfo 1/4<CR>")
  keys(":macro Drive<CR>")
  local screen = T.screen(100, 24)
  eq(screen:find("~ mods  Drive 0 % · lfo 1/4", 1, true) ~= nil, true, "the lane of mods names each source")
  keys(":e mixer<CR>")
  eq(T.screen(100, 24):find("Drive 0%", 1, true) ~= nil, true, "the strip of the part shows its macro")
end)

test("gM on a parameter in the inspector makes it a macro of the chain, linked in full, one undo step", function()
  T.start()
  local t = part_with("Lead", { "saturation" })
  open(t)
  local p = own_param(api.part_get(t.id).devices[1])
  paw.ui.focus("inspector")
  keys("ggjgM")
  local root = root_of(t)
  eq(
    { root.macros[1].name, root.links[1].param, root.links[1].depth },
    { p.name, p.key, 1 },
    "a macro of the parameter"
  )
  keys("u")
  eq(#((root_of(t) or {}).macros or {}), 0, "one u takes the macro and its link back")
end)

--- A part with a saturation whose drive (0 to 36 dB) is 6 dB, an LFO on a
--- quarter note in its chain, and the ids: the part, the device, the LFO.
local function drive_with_lfo(name)
  local t = part_with(name, { "saturation" })
  local h = { part = t.id }
  local device = api.part_get(t.id).devices[1]
  api.device_set_param(device, "drive", 6)
  local lfo = api.chain_modulator_add(h, nil, "lfo", { values = { sync = "1/4" } })
  return t, device, lfo
end

--- The values of the lane `lane` at the beats `beats`, at 64 points a beat.
local function lane_at(lane, beats)
  local out = {}
  for i, beat in ipairs(beats) do
    out[i] = math.floor(api.lane_value_at(lane, beat) * 1000 + 0.5) / 1000
  end
  return out
end

test(":mod.bake adds the link to what the lane of the parameter plays, as the song does", function()
  T.start()
  local t, device, lfo = drive_with_lfo("Lead")
  api.lane_add(t.id, { target = "param", device = device, param = "drive", points = { { 0, 6 }, { 8, 22 } } })
  api.chain_link({ part = t.id }, lfo, device, "drive", 0.25)
  open(t)
  keys(":mod.bake 0 4<CR>")
  local lane = api.lane_list(t.id)[1].id
  eq(
    lane_at(lane, { 0.25, 0.75, 1.25, 4 }),
    { 15.5, 0, 17.5, 14 },
    "the lane, 2 dB a beat up from 6 dB, plus 9 dB of LFO"
  )
  T.near(api.lane_points(lane)[#api.lane_points(lane)][2], 22, 1e-9, "and its last point stays")
end)

test(":mod.bake of two sources on one parameter writes their sum, and one u takes back a bake of two links", function()
  T.start()
  local t, device, lfo = drive_with_lfo("Pad")
  local h = { part = t.id }
  local macro = api.chain_macro_add(h, nil, "Drive")
  api.chain_set(h, macro, { value = 0.5 })
  api.chain_link(h, macro, device, "drive", 0.2)
  api.chain_link(h, lfo, device, "drive", 0.25)
  open(t)
  keys(":mod.bake 0 4<CR>")
  eq(message(), "baked 2 links of Saturation into lanes", ":mod.bake says what it wrote")
  local lane = api.lane_list(t.id)[1].id
  eq(lane_at(lane, { 0, 0.25, 0.5 }), { 9.6, 18.6, 9.6 }, "6 dB, plus 3.6 dB of the macro, plus 9 dB of LFO at its top")
  keys("u")
  eq(
    { #root_of(t).links, #api.lane_list(t.id), api.device_get(device).params.drive },
    { 2, 0, 6 },
    "one u brings both links back"
  )
end)

test(":mod.bake leaves a smooth or a held lane as it played outside the stretch", function()
  for _, shape in ipairs({ "smooth", "hold" }) do
    T.start()
    local t, device, lfo = drive_with_lfo("Lead " .. shape)
    local lane = api.lane_add(t.id, {
      target = "param",
      device = device,
      param = "drive",
      points = { { 0, 0 }, { 5, 18 }, { 8, 36 } },
    })
    api.lane_set_shapes(lane, { { beat = 0, shape = shape, tension = 0 }, { beat = 5, shape = shape, tension = 0 } })
    api.chain_link({ part = t.id }, lfo, device, "drive", 0.25)
    local outside = { 1, 2, 3, 3.9, 6.1, 7, 7.9 }
    local before = {}
    for i, beat in ipairs(outside) do
      before[i] = api.lane_value_at(lane, beat)
    end
    open(t)
    keys(":mod.bake 4 6<CR>")
    for i, beat in ipairs(outside) do
      T.near(api.lane_value_at(lane, beat), before[i], 1e-9, "a " .. shape .. " lane at beat " .. beat)
    end
  end
end)

test(":mod.bake sums the links of a parameter before it keeps the sum in its range, as the song plays", function()
  T.start()
  local t = part_with("Bass", { "saturation" })
  local h = { part = t.id }
  local device = api.part_get(t.id).devices[1]
  api.lane_add(t.id, { target = "param", device = device, param = "drive", points = { { 0, 35 }, { 8, 35 } } })
  for _, depth in ipairs({ 5 / 36, -5 / 36 }) do
    local macro = api.chain_macro_add(h, nil, "Macro")
    api.chain_set(h, macro, { value = 1 })
    api.chain_link(h, macro, device, "drive", depth)
  end
  open(t)
  keys(":mod.bake 0 4<CR>")
  local lane = api.lane_list(t.id)[1].id
  for _, beat in ipairs({ 0, 2, 4 }) do
    T.near(api.lane_value_at(lane, beat), 35, 1e-9, "35 dB, plus 5 dB, less 5 dB at beat " .. beat)
  end
end)

test(":mod.bake refuses a lane that is off, and says why", function()
  T.start()
  local t, device, lfo = drive_with_lfo("Keys")
  local lane = api.lane_add(t.id, { target = "param", device = device, param = "drive", points = { { 0, 6 } } })
  api.lane_set(lane, { enabled = false })
  api.chain_link({ part = t.id }, lfo, device, "drive", 0.25)
  open(t)
  keys(":mod.bake 0 4<CR>")
  eq(message(), "the lane of `drive` is off: turn it on or remove it, then bake", "the message says what to do")
  eq(#root_of(t).links, 1, "and the link stays")
end)

test("below 24 rows the graph keeps the rows, Enter floats the inspector over it, and Esc closes the float", function()
  T.start()
  local t = with_layer()
  open(t)
  local size = paw.ui.size
  T.after(function() paw.ui.size = size end)
  paw.ui.size = function() return 80, 20 end
  eq(paw.ui.visible("inspector"), false, "at 20 rows the inspector has no window")
  keys("<CR>")
  eq(paw.ui.float and paw.ui.float.name, "inspector", "Enter floats the inspector")
  eq(paw.ui.focused, "inspector", "the float has the keys")
  T.expect_screen("inspector_float", 80, 20)
  keys("<Esc>")
  eq(paw.ui.float, nil, "Esc closes the float")
  eq(paw.ui.focused, "devices", "the graph has the keys again")
  paw.ui.size = size
  eq(paw.ui.visible("inspector"), true, "at 24 rows the inspector is a window under the graph")
  keys("<CR>")
  eq(paw.ui.float, nil, "Enter goes to the window of the inspector")
  eq(paw.ui.focused, "inspector", "which has the keys")
end)

test("\\i floats the inspector over all of the screen at any height, and \\i again closes it", function()
  T.start()
  local t = with_layer()
  open(t)
  keys("\\i")
  local f = paw.ui.float
  eq(f and { f.name, f.width, f.height }, { "inspector", 78, 22 }, "\\i floats the inspector over the 80 by 24 screen")
  keys("j\\i")
  eq(paw.ui.float, nil, "\\i in the float closes it")
end)

test("with two devices windows on two parts, the inspector shows the node of the one with the keys", function()
  T.start()
  part_with("A", { "eq", "compressor" })
  local b = part_with("B", { "reverb" })
  paw.cursor.set_part(b)
  keys(":only<CR>:e devices://A<CR>:vs devices://B<CR>")
  paw.ui.focus("devices")
  local text = T.screen(120, 40)
  eq(text:find("Inspector  Reverb", 1, true) ~= nil, true, "the inspector shows the node of the window B")
end)

test("cin keeps the macro links and the lanes of the parameters that the new device has", function()
  T.start()
  local t = with_layer()
  local h = paw.chain.of({ part = t.id })
  local ids = api.part_get(t.id).devices
  local split = paw.chain.get(h).root.branches[1].nodes[2].split
  local macro = api.chain_macro_add(h, split.id, "Crush")
  api.chain_link(h, macro, ids[2], "drive", 0.5)
  api.lane_add(t.id, { target = "param", device = ids[2], param = "drive", points = { { 0, 3 }, { 4, 9 } } })
  open(t)
  paw.ui.views:get("devices"):go(ids[2])
  keys("cinsaturation<CR>")
  eq(message(), "added Saturation to Bus; kept 1 link and 1 lane", "the message says what the new device kept")
  local now = paw.chain.get(h).root.branches[1].nodes[2].split
  local new = now.branches[2].nodes[1].device
  eq({ #now.links, now.links[1].device, now.links[1].param }, { 1, new, "drive" }, "the link moves to it")
  local lanes = api.lane_list(t.id)
  eq({ #lanes, lanes[1].device, api.lane_points(lanes[1].id) }, { 1, new, { { 0, 3 }, { 4, 9 } } }, "the lane too")
  keys("<Esc>u")
  eq(api.lane_list(t.id)[1].device, ids[2], "one u brings back the device with its lane")
end)

test(
  "the CPU in the header of the devices view is measured each second while the song plays, not at each draw",
  function()
    T.start()
    local t = with_layer()
    open(t)
    local function header() return T.screen(120, 40):match("cpu %d+ %%") end
    paw.transport.play()
    T.after(function() paw.transport.stop() end)
    eq(header(), nil, "no figure before a second passed")
    T.advance(1000)
    local figure = header()
    eq(figure ~= nil, true, "a figure after a second")
    eq(header(), figure, "another draw in the same second shows the same figure")
    paw.transport.stop()
    T.settle()
    eq(header(), nil, "no figure once the song stops")
  end
)
