--- Racks in the devices view (paw/views/devices_racks.tl): rack templates
--- saved from the cursor and added after it, as a copy or linked, the
--- picker of `a` with its preview, the keys that a template fills, and
--- the copy and the link of a rack to another part. Each with the real
--- keys and one u. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- An empty folder of the user's templates for the test.
local function user_folder()
  local dir = T.scratch .. "/racks-" .. tostring(T.scratch_id)
  os.execute("rm -rf '" .. dir .. "'")
  paw.opt.templates_dir = dir
  T.after(function()
    paw.opt.templates_dir = ""
    os.execute("rm -rf '" .. dir .. "'")
  end)
  return dir
end

--- Write the rack template `name` of the user with the lines `body`.
local function user_rack(dir, name, body)
  api.fs_mkdir(dir .. "/rack")
  T.write_file(dir .. "/rack/" .. name .. ".chain", 'chain 1 "' .. name .. '"\n' .. body)
end

local function message() return tostring(paw.ui.message and paw.ui.message.text) end

--- The chain of the part `t` in short: the kinds of its devices in
--- series, and a split as `kind name(branch | branch)`.
local function shape(t)
  local chain = paw.chain.get({ part = t.id })
  if not chain then
    local out = {}
    for _, id in ipairs(api.part_get(t.id).devices) do
      out[#out + 1] = api.device_get(id).kind
    end
    return table.concat(out, " ")
  end
  local split
  local function nodes(list)
    local out = {}
    for _, n in ipairs(list) do
      out[#out + 1] = n.split and split(n.split) or api.device_get(n.device).kind
    end
    return table.concat(out, " ")
  end
  split = function(s)
    local bs = {}
    for _, b in ipairs(s.branches) do
      bs[#bs + 1] = nodes(b.nodes)
    end
    local kind = (s.kind == "chain" and #s.branches == 1) and "rack" or s.kind
    return kind
      .. ((s.name or "") ~= "" and (" " .. s.name) or "")
      .. (s.linked and "≡" or "")
      .. "("
      .. table.concat(bs, " | ")
      .. ")"
  end
  return nodes(chain.root.branches[1].nodes)
end

local function part_with(name, kinds)
  local t = paw.add_part({ name = name })
  for _, kind in ipairs(kinds) do
    t:add_device(kind)
  end
  return t
end

--- The devices view alone on the screen, on the part `t`.
local function open(t)
  paw.cursor.set_part(t)
  keys(":only<CR>")
  keys(":e devices<CR>")
  paw.ui.focus("devices")
  paw.ui.message = nil
  api.undo_checkpoint()
end

--- The first rack of the chain of the part `t`.
local function first_rack(t)
  for _, n in ipairs(paw.chain.get({ part = t.id }).root.branches[1].nodes) do
    if n.split then return n.split end
  end
end

--- Put the cursor of the devices view on the node `id`.
local function go(id) paw.ui.views:get("devices"):go(id) end

test(
  "racks: :rack.save and :rack.load and \\Rs keep a rack, its macros and keys, and a link out of the rack goes",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      local dir = user_folder()
      local t = part_with("Gtr", { "eq", "gain", "delay", "limiter" })
      local h = paw.chain.of({ part = t.id })
      local ids = api.part_get(t.id).devices
      local rack = paw.chain.wrap(h, { ids[2], ids[3] }, "chain").id
      paw.chain.set(h, rack, { name = "Glue" })
      api.device_set_param(ids[2], "gain", -4)
      open(t)
      go(rack)
      keys("\\Rs<CR>")
      eq(message():find("rack template “Glue” saved", 1, true) ~= nil, true, "the message: " .. message())
      local text = T.read_file(dir .. "/rack/Glue.chain")
      eq(text, 'chain 1 "Glue"\ngain gain=-4dB\ndelay\n', "the template holds what the rack holds, with no ids")

      local other = part_with("Bass", { "eq", "limiter" })
      open(other)
      keys(":rack.load Glue<CR>")
      eq(shape(other), "eq rack Glue(gain delay) limiter", "the copy goes after the node at the cursor")
      eq(message(), "rack “Glue” added to “Bass”: 2 devices", "the message")
      keys("u")
      eq(shape(other), "eq limiter", "one u takes it back")

      go(rack)
      open(t)
      go(rack)
      keys(":rack.save Glue<CR>")
      eq(message(), "there is a rack template Glue: `:rack.save! Glue` replaces it", "a save does not replace")
      keys(":rack.save! Glue<CR>")
      eq(message():find("rack template “Glue” saved", 1, true) ~= nil, true, "the bang replaces it")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      local t = part_with("Gtr", { "eq", "saturation", "gain" })
      local h = paw.chain.of({ part = t.id })
      local ids = api.part_get(t.id).devices
      local rack = paw.chain.wrap(h, { ids[2], ids[3] }, "chain").id
      paw.chain.set(h, rack, { name = "Glue" })
      open(t)
      go(ids[2])
      keys(":macro Drive<CR>")
      keys(":mod link drive 50<CR>")
      go(rack)
      keys("\\Rs<CR>")
      local text = T.read_file(dir .. "/rack/Glue.chain")
      eq(
        (text:gsub("#%d+", "#n")),
        'chain 1 "Glue"\nsaturation #n\ngain\nmods\n  macro "Drive" -> #n.drive +18dB\n',
        "the template keeps the macro and the id of its target only:\n" .. text
      )

      local other = part_with("Bass", { "eq" })
      open(other)
      keys(":rack.load Glue<CR>")
      eq(message(), "rack “Glue” added to “Bass”: 2 devices", "the message")
      local sat = api.part_get(other.id).devices[2]
      eq(api.device_get(sat).kind, "saturation", "the new saturation")
      local chain = api.chain_text({ part = other.id })
      eq(
        chain:find("-> #" .. sat .. ".drive +18dB", 1, true) ~= nil,
        true,
        "the macro moves the new saturation:\n" .. chain
      )
      keys("u")
      eq(shape(other), "eq", "one u takes the rack and its macro back")

      keys(":rack.link Glue<CR>")
      sat = api.part_get(other.id).devices[2]
      chain = api.chain_text({ part = other.id })
      eq(
        chain:find("-> #" .. sat .. ".drive +18dB", 1, true) ~= nil,
        true,
        "a linked rack has the macro too:\n" .. chain
      )
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      user_rack(dir, "Lost", 'gain #4\nmods\n  macro "Level" -> #4.gain -6dB, #7.gain +3dB\n')
      local t = part_with("Keys", { "eq" })
      open(t)
      keys(":rack.load Lost<CR>")
      eq(
        message(),
        "rack “Lost” added to “Keys”: 1 device; Lost: 1 macro link not kept: #7 is not in the rack",
        "the message names the link that went"
      )
      local gain = api.part_get(t.id).devices[2]
      local chain = api.chain_text({ part = t.id })
      eq(chain:find("-> #" .. gain .. ".gain -6dB", 1, true) ~= nil, true, "the link that maps stays:\n" .. chain)
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      local kick = paw.add_part({ name = "Kick" })
      local t = part_with("Bass", { "compressor", "gain" })
      local ids = api.part_get(t.id).devices
      paw.device(ids[1]):set_sidechain(kick)
      local h = paw.chain.of({ part = t.id })
      local rack = paw.chain.wrap(h, { ids[1], ids[2] }, "chain").id
      paw.chain.set(h, rack, { name = "Duck" })
      open(t)
      go(rack)
      keys("\\Rs<CR>")
      local text = T.read_file(dir .. "/rack/Duck.chain")
      eq(text, 'chain 1 "Duck"\ncompressor -- key Kick\ngain\n', "the key is a comment:\n" .. text)
    end
  end
)

test(
  "racks: the picker of a lists templates and presets, a typed rack name comes first, and the project's template wins",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      user_folder()
      local t = part_with("Snare", { "eq", "saturation" })
      open(t)
      keys("aParallel crush")
      eq(paw.pick.state().title, "Add a device", "the picker of a")
      local screen = T.screen(240, 40)
      for _, want in ipairs({
        "▣ Parallel crush",
        'layer "Crush"',
        "Macros   none",
        "Keys     none to fill",
        "Adds     3 devices",
        "Latency  at most 6ms, by its checks",
        "CPU      shown once it plays",
        "Loads    a copy; Ctrl-l adds it linked",
      }) do
        eq(screen:find(want, 1, true) ~= nil, true, "the preview shows " .. want .. "\n" .. screen)
      end
      keys("<CR>")
      eq(
        shape(t),
        "eq rack Parallel crush(layer Crush( | compressor eq saturation)) saturation",
        "Enter adds a copy after the node"
      )
      keys("u")
      eq(shape(t), "eq saturation", "one u takes it back")

      keys("aParallel crush<C-l>")
      eq(
        shape(t),
        "eq rack Parallel crush≡(layer Crush( | compressor eq saturation)) saturation",
        "Ctrl-l adds it linked"
      )
      eq(paw.templates.definition("rack", "Parallel crush").layer, "project", "the project keeps its definition")
      keys("u")
      eq(shape(t), "eq saturation", "one u takes it back")

      keys("aEQ: Vocal: high-pass<CR>")
      eq(shape(t), "eq eq saturation", "a preset adds its device after the node")
      eq(api.device_get(api.part_get(t.id).devices[2]).params.b5_freq, 3200, "with the values of the preset")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      user_rack(dir, "Comp", "compressor ratio=4\ngain\n")
      local t = part_with("Snare", { "eq" })
      open(t)
      keys("aComp<CR>")
      eq(shape(t), "eq rack Comp(compressor gain)", "Enter adds the rack, not the compressor")
      keys("u")
      eq(shape(t), "eq", "one u takes it back")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      user_rack(dir, "vocal", "gain gain=-6dB\n")
      local t = part_with("Vox", { "eq" })
      open(t)
      keys(":rack.load vocal<CR>")
      eq(shape(t), "eq rack vocal(gain)", "the user's wins over paw's")
      keys("u")
      t:add_device("delay")
      api.undo_checkpoint()
      keys("G:rack.save layer=project vocal<CR>")
      eq(message(), "rack template “vocal” saved (in the project)", "saved into the project")
      keys("gg:rack.load vocal<CR>")
      eq(shape(t), "eq rack vocal(eq delay) delay", "the project's wins over the user's")
    end
  end
)

test(
  "racks: a template fills its keys from the part names, shows the guesses, and an empty key is a diagnostic",
  function()
    T.start()
    local dir = user_folder()
    user_rack(dir, "Ducked", "compressor ratio=4 -- key Kick\ngain\ncompressor ratio=2 -- key Vox\n")
    local kick = paw.add_part({ name = "Kick" })
    local vox = paw.add_part({ name = "Lead vox" })
    local t = part_with("Gtr", { "eq" })
    open(t)
    keys(":rack.load Ducked<CR>")
    local screen = T.screen(100, 24)
    eq(screen:find("Ducked needs 2 keys", 1, true) ~= nil, true, "the form names the template\n" .. screen)
    eq(
      screen:find("Kick       ▸ Kick                 a part named Kick", 1, true) ~= nil,
      true,
      "a guess by the name"
    )
    eq(
      screen:find("Vox        ▸ Lead vox             a part named *vox*", 1, true) ~= nil,
      true,
      "a guess by a part of the name"
    )
    keys("<CR>")
    local devices = api.part_get(t.id).devices
    eq(api.device_get(devices[2]).sidechain, kick.id, "the first compressor listens to Kick")
    eq(api.device_get(devices[4]).sidechain, vox.id, "the second to Lead vox")
    eq(
      message(),
      "rack “Ducked” added to “Gtr”: 3 devices; keys Kick ▸ Kick, Vox ▸ Lead vox",
      "the message"
    )
    keys("u")

    keys(":rack.load Ducked<CR><Tab><C-n><C-n><CR>")
    devices = api.part_get(t.id).devices
    eq(api.device_get(devices[4]).sidechain, nil, "Ctrl-n after the last part leaves the key empty")
    local found = paw.diagnostic.get(nil, { namespace = "rack.keys" })
    eq(#found, 1, "one diagnostic")
    eq(found[1].message, "Compressor listens to nothing: set the key Vox (`gS`)", "it says what to set")
    paw.device(devices[4]):set_sidechain(vox)
    T.settle()
    eq(#paw.diagnostic.get(nil, { namespace = "rack.keys" }), 0, "a key set takes the diagnostic away")
    keys("uu")
    eq(#api.part_get(t.id).devices, 1, "two u take back the key and the rack")

    keys(":rack.load Ducked<CR><Esc>")
    devices = api.part_get(t.id).devices
    eq(api.device_get(devices[2]).sidechain, nil, "Esc loads with no keys")
    eq(#paw.diagnostic.get(nil, { namespace = "rack.keys" }), 2, "each empty key is a diagnostic")
  end
)

test(
  "racks: :rack.update, :rack.reset, :rack.unlink, :chain.copy and :chain.link act on the rack at the cursor",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      local dir = user_folder()
      user_rack(dir, "Glue", "gain gain=-3dB\n")
      local a = part_with("Drums", { "eq" })
      local b = part_with("Bass", { "eq" })
      for _, t in ipairs({ a, b }) do
        open(t)
        keys(":rack.link Glue<CR>")
      end
      eq(shape(b), "eq rack Glue≡(gain)", "a linked rack after the node")
      local gain_b = api.part_get(b.id).devices[2]
      api.device_set_param(gain_b, "gain", -10)
      api.undo_checkpoint()
      go(first_rack(b).id)
      user_rack(dir, "Glue", "gain gain=-6dB\n")
      keys("\\Rp")
      eq(message(), "rack “Glue” updated from user: 2 linked instances follow it", "the message of the update")
      eq(api.device_get(api.part_get(a.id).devices[2]).params.gain, -6, "the other rack follows")
      eq(api.device_get(gain_b).params.gain, -10, "the override stays")
      keys("K")
      eq(
        T.hover_text():find("Linked     rack template “Glue”: overrides gain gain", 1, true) ~= nil,
        true,
        "K names the overrides\n" .. T.hover_text()
      )
      keys("<Esc>")

      keys("\\Rr")
      eq(message(), "rack “Glue”: 1 override gone, it plays its definition", "the message of the reset")
      eq(api.device_get(api.part_get(b.id).devices[2]).params.gain, -6, "the rack plays its definition")
      keys("u")
      eq(api.device_get(api.part_get(b.id).devices[2]).params.gain, -10, "one u gives the override back")
      keys("u")
      eq(api.device_get(api.part_get(a.id).devices[2]).params.gain, -3, "one u takes the update back")

      keys("\\Ru")
      eq(shape(b), "eq rack Glue(gain)", "the rack is a plain copy")
      eq(message(), "rack “Glue” unlinked: a plain copy now", "the message of the unlink")
      keys("\\Rr")
      eq(message(), "“Glue” is a copy: it has no overrides", "a copy has no overrides")
      keys("u")
      eq(shape(b), "eq rack Glue≡(gain)", "one u links it again")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      user_rack(dir, "Glue", "gain gain=-3dB\n")
      local t = part_with("Bass", { "eq" })
      open(t)
      keys(":rack.load Glue<CR>")
      user_rack(dir, "Glue", "gain gain=-6dB\ndelay\n")
      go(first_rack(t).id)
      keys(":rack.update<CR>")
      eq(shape(t), "eq rack Glue(gain delay)", "the copy holds the new template")
      eq(message(), "rack “Glue” updated from user: 2 devices, 1 before", "the message")
      keys("u")
      eq(shape(t), "eq rack Glue(gain)", "one u takes it back")
      keys("gg:rack.update<CR>")
      eq(message(), "the cursor is in no rack", "outside a rack")
    end
    do
      paw.option.restore(start_options)
      T.start()
      user_folder()
      local a = part_with("Gtr L", { "eq", "gain" })
      local b = part_with("Gtr R", { "eq" })
      local h = paw.chain.of({ part = a.id })
      local rack = paw.chain.wrap(h, { api.part_get(a.id).devices[2] }, "chain").id
      paw.chain.set(h, rack, { name = "Amp" })
      open(a)
      go(rack)
      keys(":chain.copy Gtr R<CR>")
      eq(shape(b), "eq rack Amp(gain)", "a copy on the other part")
      eq(message(), "rack “Amp” added to “Gtr R”: 1 device", "the message")
      keys("u")
      eq(shape(b), "eq", "one u takes it back")

      keys(":chain.link Gtr R<CR>")
      eq(
        shape(a) .. " / " .. shape(b),
        "eq rack Amp≡(gain) / eq rack Amp≡(gain)",
        "both racks follow one definition"
      )
      eq(paw.templates.definition("rack", "Amp").layer, "project", "the project keeps the definition")
      keys("u")
      eq(shape(a) .. " / " .. shape(b), "eq rack Amp(gain) / eq", "one u takes the link back")
      keys(":chain.copy Nobody<CR>")
      eq(message(), "no part named Nobody", "an unknown part")
    end
  end
)

test("racks: a part template keeps its chain's shape and values, and each rack of paw loads", function()
  local start_options = paw.option.snapshot()
  do
    T.start()
    user_folder()
    local t = part_with("Bus", { "eq", "saturation", "compressor", "limiter" })
    local h = paw.chain.of({ part = t.id })
    local ids = api.part_get(t.id).devices
    local id = paw.chain.wrap(h, { ids[2], ids[3] }, "layer", { branches = 2 }).id
    local split = paw.chain.find(paw.chain.get(h), id).split
    paw.chain.move(h, ids[2], { branch = split.branches[2].id, index = 1 })
    paw.chain.move(h, ids[3], { branch = split.branches[2].id, index = 2 })
    api.device_set_param(ids[3], "ratio", 8)
    paw.templates.save("part", "Bus shape", { at = { part = t.id } })
    local made = paw.part(paw.templates.insert(paw.templates.find("part", "Bus shape"), {}).part)
    eq(shape(made), shape(t), "the copy has the same splits and devices in each branch")
    eq(api.device_get(api.part_get(made.id).devices[3]).params.ratio, 8, "and their values")
  end
  do
    paw.option.restore(start_options)
    T.start()
    user_folder()
    for name, after in pairs({
      ["Parallel crush"] = "",
      ["Metal guitar bus"] = "<Esc>",
      ["Drum bus smash"] = "",
      ["Scream vocal"] = "",
      ["Bass split"] = "",
    }) do
      local t = part_with(name .. " part", { "eq" })
      open(t)
      keys(":rack.load " .. name .. "<CR>" .. after)
      eq(message():find("rack “" .. name .. "” added", 1, true) ~= nil, true, name .. ": " .. message())
    end
  end
end)
