-- Tests of the sampler extension; tests/suite.lua runs them. Those that
-- play need the plugin built and on the plugin path, as
-- extensions/sampler/native/test.sh runs them; elsewhere they are skipped.
local T = ...
local test, eq, near, fresh = T.test, T.eq, T.near, T.fresh
local api = paw.api

local sampler
local function load()
  if not sampler then
    paw.ext.load("extensions/sampler")
    sampler = require("sampler")
  end
  return sampler
end

-- The fixture instruments (sines of known pitches), written by the
-- plugin's own command; nil when it is not built.
local fixtures
local function fixture_dir()
  if fixtures == nil then
    local loaded = paw.ext.loaded.sampler
    local cli = loaded and (loaded.path .. "/bin/paw-sampler")
    local dir = T.scratch .. "/sampler-fixtures"
    fixtures = cli and os.execute("'" .. cli .. "' fixtures '" .. dir .. "' 2>/dev/null") == true and dir or false
  end
  return fixtures or nil
end

--- Wait for a device to be running again (a project opened, a state put back).
local function running(device)
  T.until_(function() return api.device_get(device).status == "running" end, "the device to run again")
  return device
end

--- A sampler part with one of the fixtures loaded, or a reason to skip.
local function sampler_part(instrument)
  local s = load()
  if not s.available() then return nil, "the sampler plugin is not on the plugin path" end
  local dir = fixture_dir()
  if not dir then return nil, "extensions/sampler/bin/paw-sampler is not built" end
  fresh()
  local part = paw.add_part({ name = "Strings" })
  paw.part_kinds.set(part, "sampler", { path = dir .. "/" .. instrument, ask = false })
  api.undo_checkpoint()
  return part, s.device_of(part.id)
end

-- Without the plugin -------------------------------------------------------------

test("sampler: instruments are found in the library folders, by name, format and folder", function()
  local s = load()
  local root = T.scratch .. "/sampler-library"
  os.execute("mkdir -p '" .. root .. "/Strings/Violins' '" .. root .. "/.hidden'")
  T.write_file(root .. "/Strings/Violins/Violins KS.sfz", "<region> sample=*sine\n")
  T.write_file(root .. "/Strings/Cello.dspreset", "<DecentSampler/>\n")
  T.write_file(root .. "/Strings/notes.txt", "")
  T.write_file(root .. "/.hidden/Secret.sfz", "")
  local found = s.instruments({ root })
  eq(#found, 2, "two instruments")
  eq(found[1].name .. "|" .. found[1].format .. "|" .. found[1].folder, "Cello|dspreset|Strings", "the first")
  eq(found[2].name .. "|" .. found[2].folder, "Violins KS|Strings/Violins", "the second")
end)

test("sampler: an instrument is summed up by name, format and articulations", function()
  local s = load()
  eq(
    s.summary({ name = "Violins", format = "sfz", articulations = { {}, {}, {} } }),
    "Violins · SFZ · 3 articulations",
    "with articulations"
  )
  eq(s.summary({ name = "Piano", format = "dspreset", articulations = {} }), "Piano · Decent Sampler", "without")
  eq(s.summary({ name = "", path = "", articulations = {} }), "no instrument yet", "empty")
  eq(s.summary({ path = "/x.sfz", error = "missing" }), "cannot read /x.sfz", "missing")
end)

test("sampler: a file in the home folder shows as ~ in the preview and in the error", function()
  local s = load()
  local file = T.home() .. "/lib/Piano.sfz"
  eq(s.preview("none", { name = "Piano", path = file })[2], "~/lib/Piano.sfz", "the preview")
  eq(s.summary({ path = file, error = "missing" }), "cannot read ~/lib/Piano.sfz", "the error")
end)

test("sampler: the phrase a picker plays stays inside the instrument's range", function()
  local s = load()
  for _, range in ipairs({ { 55, 105 }, { 36, 40 }, { 60, 60 } }) do
    for _, n in ipairs(s.phrase({ range = range })) do
      assert(n.pitch >= range[1] and n.pitch <= range[2], n.pitch .. " outside " .. range[1] .. "-" .. range[2])
    end
  end
end)

test("sampler: a sampler part is a kind of part, S in the header", function()
  load()
  local kind = paw.part_kinds.kinds:get("sampler")
  eq(kind and kind.letter, "S", "the letter")
  eq(kind.title, "Sampler part", "the title")
end)

-- With the plugin ----------------------------------------------------------------

test("sampler: a sampler part plays an SFZ instrument at the keys' pitches", function()
  local part, why = sampler_part("basic.sfz")
  if not part then return why end
  part:add_clip({
    start = 0,
    length = 4,
    notes = {
      { pitch = 57, start = 0, length = 1, velocity = 127 },
      { pitch = 69, start = 2, length = 1, velocity = 127 },
    },
  })
  local info = T.render({ bits = 16, tail = 0, ["end"] = 4 })
  near(T.frequency(info, 0.05, 0.45), 220, 6, "A3")
  near(T.frequency(info, 1.05, 1.45), 440, 8, "A4")
end)

test("sampler: describe gives keyswitches and articulations with their M2-123 codes, and K says so", function()
  local part, device = sampler_part("ks.sfz")
  if not part then return device end
  local d = sampler.describe(device)
  eq(d.format, "sfz", "format")
  eq(d.range[1] .. "-" .. d.range[2], "48-96", "range")
  eq(#d.keyswitches, 2, "keyswitches")
  eq(
    d.articulations[2].name .. " " .. d.articulations[2].m2 .. " " .. d.articulations[2].keyswitch,
    "Staccato 11.0 25",
    "staccato"
  )
  eq(paw.part_kinds.describe(part.id), "Sampler part · ks · SFZ · 2 articulations", "what K and the header say")
end)

test("sampler: a keyswitch note chooses the articulation in a render", function()
  local part = sampler_part("ks.sfz")
  if not part then return "the sampler is not built" end
  part:add_clip({
    start = 0,
    length = 8,
    notes = {
      { pitch = 69, start = 0, length = 1, velocity = 100 },
      { pitch = 25, start = 2, length = 0.25, velocity = 100 },
      { pitch = 69, start = 2, length = 1, velocity = 100 },
      { pitch = 69, start = 4, length = 1, velocity = 100 },
    },
  })
  local info = T.render({ bits = 16, tail = 0, ["end"] = 6 })
  near(T.frequency(info, 0.05, 0.45), 440, 8, "sustain by default")
  near(T.frequency(info, 1.05, 1.45), 660, 10, "staccato after its keyswitch")
  near(T.frequency(info, 2.05, 2.45), 660, 10, "and it sticks")
end)

test("sampler: loading an instrument is one undo step, kept with the project", function()
  local part, device = sampler_part("basic.sfz")
  if not part then return device end
  sampler.load(device, fixture_dir() .. "/rr.sfz")
  eq(sampler.describe(device).name, "rr", "loaded")
  eq(api.device_get(device).meta.preset, "rr", "named as the device's preset")
  paw.cmd("undo")
  paw.flush()
  eq(sampler.describe(running(device)).name, "basic", "undo takes the load back")
  local path = T.scratch .. "/sampler-project"
  paw.project.save(path)
  paw.open(path)
  local again = running(sampler.device_of(paw.parts()[1].id))
  eq(sampler.describe(again).name, "basic", "the project brings it back")
end)

test("sampler: a file that is not there, or not an instrument, is said so in a line with no stack trace", function()
  local part, device = sampler_part("basic.sfz")
  if not part then return device end
  paw.cursor.set_part(part)
  paw.ui.focus("arrange")
  local from = T.message_mark()
  paw.commands.exec("sampler.load " .. T.scratch .. "/nonexistent.sfz")
  eq(
    paw.ui.message and paw.ui.message.text,
    "sampler: no such file: " .. T.scratch .. "/nonexistent.sfz",
    "a missing file is said so"
  )
  local bytes = {}
  for i = 0, 255 do
    bytes[#bytes + 1] = string.char((i * 37) % 256)
  end
  for name, body in pairs({
    junk = "\0\1\2 this is <not> an sfz {{{ <region> sample=\n\255\254",
    binary = table.concat(bytes),
    empty = "",
    missing = "<region> sample=nowhere/at/all.wav lokey=0 hikey=127\n",
    preset = "<?xml version='1.0'?><DecentSampler><groups><group><sample path='nope.wav'/></group></groups></DecentSampler>",
  }) do
    local path = T.scratch .. "/" .. name .. (name == "preset" and ".dspreset" or ".sfz")
    T.write_file(path, body)
    paw.commands.exec("sampler.load " .. path)
    paw.commands.exec("sampler.part " .. path)
  end
  paw.commands.exec("sampler.part " .. T.scratch .. "/nonexistent.sfz")
  eq(
    paw.ui.message and paw.ui.message.text,
    "sampler: no such file: " .. T.scratch .. "/nonexistent.sfz",
    "and when making a part"
  )
  local said = {}
  for _, m in ipairs(T.messages_since(from)) do
    said[#said + 1] = m.text
  end
  local text = table.concat(said, "\n")
  eq(text:find("cannot draw", 1, true), nil, "no stack trace: " .. text)
  eq(text:find("junk", 1, true) ~= nil, true, "the file is named: " .. text)
end)

test("sampler: amplitude=0 with a controller lets the controller set the level", function()
  local part, device = sampler_part("basic.sfz")
  if not part then return device end
  local function load_level(cc)
    local path = T.scratch .. "/level.sfz"
    T.write_file(path, "<control> set_cc11=" .. cc .. "\n<region> sample=*sine amplitude=0 amplitude_oncc11=100\n")
    paw.cursor.set_part(part)
    paw.ui.focus("arrange")
    T.keys(":sampler.load " .. path .. "<CR>")
    T.settle()
  end
  local function peak_at(cc)
    load_level(cc)
    local texts = {}
    for i, e in ipairs(paw.qf.fed("sampler")) do
      texts[i] = e.text
    end
    eq(table.concat(texts, "\n"), "", "no warning: the controller sets the level")
    local clip = part:add_clip({
      start = 0,
      length = 2,
      notes = { { pitch = 60, start = 0, length = 1, velocity = 127 } },
    })
    local info = T.render({ bits = 16, tail = 0, ["end"] = 2 })
    clip:remove()
    return info.peak
  end
  local up = peak_at(127)
  eq(up > 0.1, true, "at CC 11 = 127 the region sounds: peak " .. up)
  local down = peak_at(0)
  eq(down < 0.01, true, "at CC 11 = 0 it is silent: peak " .. down)
end)

test("sampler: a load tells what the instrument does not play, with its file and line", function()
  local part, device = sampler_part("basic.sfz")
  if not part then return device end
  local path = T.scratch .. "/muted.sfz"
  T.write_file(path, "<global> amplitude=0\n<region> sample=*sine\n<region> sample=*sine frobnicate=1\n")
  paw.cursor.set_part(part)
  paw.ui.focus("arrange")
  local before = #paw.ui.messages()
  T.keys(":sampler.load " .. path .. "<CR>")
  T.settle()
  local silent = {}
  for i = before + 1, #paw.ui.messages() do
    local text = paw.ui.messages()[i].text
    if text:find("makes no sound", 1, true) then silent[#silent + 1] = text end
  end
  eq(#silent, 1, "one message tells it: " .. table.concat(silent, " | "))
  eq(
    paw.ui.message and paw.ui.message.text,
    "sampler: muted makes no sound: every region plays at amplitude 0, and no controller can raise it (:copen shows where)",
    "the load says so"
  )
  local texts = {}
  for i, e in ipairs(paw.qf.fed("sampler")) do
    texts[i] = e.text
  end
  eq(
    table.concat(texts, "\n"),
    table.concat({
      "Strings: muted makes no sound: every region plays at amplitude 0, and no controller can raise it",
      "Strings: muted.sfz:3: unknown opcode `frobnicate`",
      "Strings: muted.sfz:1: `amplitude=0` mutes 2 of 2 regions",
    }, "\n"),
    "the problems list"
  )
end)

test("sampler: :sampler.info names the controllers that the instrument follows", function()
  local part, device = sampler_part("basic.sfz")
  if not part then return device end
  paw.cursor.set_part(part)
  paw.ui.focus("arrange")
  local rows = {
    {
      file = "<region> sample=*sine\n",
      said = "follows only CC 7 volume, CC 10 pan, CC 11 expression and CC 64 sustain: the file sets no controller of its own",
    },
    {
      file = "<region> sample=*sine cutoff=500 cutoff_oncc1=1200 amplitude_oncc11=100\n",
      said = "follows CC 1 (cutoff), CC 11 (amplitude), and CC 7 volume, CC 10 pan, CC 11 expression and CC 64 sustain",
    },
  }
  for i, row in ipairs(rows) do
    local path = T.scratch .. "/follows" .. i .. ".sfz"
    T.write_file(path, row.file)
    sampler.load(device, path)
    T.keys(":sampler.info<CR>")
    local text = paw.ui.message and paw.ui.message.text or ""
    eq(text:find(row.said, 1, true) ~= nil, true, "the line of the controllers in:\n" .. text)
  end
end)

--- Run `fn(dir, add)` with samplers that load apart, or give the reason to
--- skip. `add(file)` runs `:sampler.part` with a fixture, in a step of its
--- own, and holds the sampler before it starts to load: its device. `asked`
--- runs then, for what a load takes only before it starts.
local function held(fn)
  local s = load()
  if not s.available() then return "the sampler plugin is not on the plugin path" end
  local dir = fixture_dir()
  if not dir then return "extensions/sampler/bin/paw-sampler is not built" end
  fresh()
  local apart = api.load_apart(true)
  T.after(function() api.load_apart(apart) end)
  local probe = paw.add_part({ name = "Probe" }):add_device(s.KIND)
  if api.device_get(probe.id).status ~= "loading" then
    return "plugins load in paw's own process in this run: use suite.sh plugins"
  end
  fresh()
  return fn(dir, function(file, asked)
    api.undo_checkpoint()
    paw.commands.exec("sampler.part " .. dir .. "/" .. file)
    api.undo_checkpoint()
    local device = s.device_of(paw.parts()[#paw.parts()].id)
    api.device_call(device, "sandbox.hold")
    if asked then asked(device) end
    T.settle()
    return device
  end)
end

--- Let a held sampler load, and give the name of its instrument.
local function released(device)
  api.device_call(device, "sandbox.release")
  running(device)
  return require("sampler").describe(device).name
end

test("sampler: :sampler.part with a file loads it once the sampler is ready, as one step", function()
  return held(function(_, add)
    local parts = #paw.parts()
    local device = add("basic.sfz")
    eq(api.device_get(device).status, "loading", "not ready when the command ends")
    eq(released(device), "basic", "it loads the file")
    T.keys("u")
    eq(#paw.parts(), parts, "one undo takes back the part and its instrument")
  end)
end)

test("sampler: a sampler that fails to load keeps the file it was given", function()
  return held(function(_, add)
    local device = add("basic.sfz", function(device)
      api.device_call(device, "sandbox.hang")
      api.device_call(device, "sandbox.deadline", "1")
    end)
    api.device_call(device, "sandbox.release")
    T.until_(function() return api.device_get(device).status == "failed" end, "the load fails")
    local project = T.scratch .. "/failed-sampler"
    paw.project.save(project)
    local devices = api.project_read(project).parts[#paw.parts()].devices
    local saved = paw.json.decode(paw.bytes.unbase64(devices[1].state or "e30="))
    eq((saved.instrument or ""):match("[^/]*$"), "basic.sfz", "the saved project names the file")
  end)
end)

test("sampler: a file that waits for a sampler stays out of the next project", function()
  return held(function(dir)
    local device = paw.add_part({ name = "Keys" }):add_device(require("sampler").KIND).id
    api.device_call(device, "sandbox.hold")
    local path = T.scratch .. "/no-instrument"
    paw.project.save(path)
    paw.cursor.set_part(paw.parts()[#paw.parts()])
    paw.commands.exec("sampler.load " .. dir .. "/basic.sfz")
    paw.project.new()
    paw.open(path)
    local again = require("sampler").device_of(paw.parts()[#paw.parts()].id)
    eq(again, device, "the project that opens has the same device id")
    running(again)
    eq(require("sampler").describe(again).name, "", "it has no instrument")
  end)
end)

test("sampler: a part removed before its sampler is ready comes back with its file, and redo stays", function()
  return held(function(_, add)
    local parts = #paw.parts()
    local device = add("basic.sfz")
    paw.parts()[#paw.parts()]:remove()
    api.undo_checkpoint()
    T.keys("u")
    eq(released(device), "basic", "the file is there")
    T.keys("<C-r>")
    eq(#paw.parts(), parts, "redo removes the part again")
  end)
end)

test("sampler: each of two :sampler.part commands before either is ready is one undo step", function()
  return held(function(_, add)
    local parts = #paw.parts()
    local first, second = add("basic.sfz"), add("vel.sfz")
    eq(released(first), "basic", "the first")
    eq(released(second), "vel", "the second")
    T.keys("u")
    eq(#paw.parts(), parts + 1, "one undo removes the second part")
    eq(require("sampler").describe(running(first)).name, "basic", "and the first keeps its file")
    T.keys("u")
    eq(#paw.parts(), parts, "and one the first")
  end)
end)

test("sampler: a sampler that is ready after an undo leaves the redo", function()
  return held(function(_, add)
    local device = add("basic.sfz")
    paw.add_part({ name = "Later" })
    api.undo_checkpoint()
    local parts = #paw.parts()
    T.keys("u")
    eq(released(device), "basic", "it loads the file")
    T.keys("<C-r>")
    eq(#paw.parts(), parts, "redo brings the later part back")
  end)
end)

test("sampler: an instrument file that is gone at open fails the device until it is back", function()
  local part, device = sampler_part("basic.sfz")
  if not part then return device end
  local apart = api.load_apart(true)
  T.after(function() api.load_apart(apart) end)
  local rows = { ":device.restart<CR>", ":sampler.load %s<CR>" }
  for i, restart in ipairs(rows) do
    local path = T.scratch .. "/gone" .. i .. ".sfz"
    T.write_file(path, "<region> sample=*sine\n")
    sampler.load(device, path)
    local project = T.scratch .. "/gone-project" .. i
    paw.project.save(project)
    assert(os.remove(path))
    paw.project.new()
    paw.open(project)
    local again = sampler.device_of(paw.parts()[1].id)
    T.until_(function() return api.device_get(again).status == "failed" end, "the device fails")
    local why = tostring(api.device_get(again).why)
    eq(why:find(path, 1, true) ~= nil, true, "the reason names the file: " .. why)
    local plugins = paw.qf.fed("plugins")
    eq(#plugins, 1, "the problems list has it")
    T.write_file(path, "<region> sample=*sine\n")
    paw.cursor.set_part(paw.parts()[1])
    paw.ui.focus("arrange")
    T.keys(restart:format(path))
    running(again)
    eq(sampler.describe(again).name, "gone" .. i, "it loads again with " .. restart)
    eq(#paw.qf.fed("plugins"), 0, "the problems list is empty again")
    device = again
  end
end)

test("sampler: an instrument heard in a trial is taken back without a trace", function()
  local part, device = sampler_part("basic.sfz")
  if not part then return device end
  local d = paw.audition.try(function() return sampler.load(device, fixture_dir() .. "/vel.sfz") end)
  eq(d.name, "vel", "heard")
  paw.audition.stop()
  paw.flush()
  eq(sampler.describe(running(device)).name, "basic", "put back")
end)

test(
  "sampler: the picker lists the library, hears the instrument under the selection, and Escape puts the old one back",
  function()
    local part, device = sampler_part("basic.sfz")
    if not part then return device end
    local before = paw.opt.sampler_libraries
    T.after(function()
      paw.opt.sampler_libraries = before
      paw.keymap.feed("<Esc><Esc>")
    end)
    paw.opt.sampler_libraries = fixture_dir()
    paw.cmd("sampler.load")
    local screen = table.concat(api.ui_snapshot(120, 30), "\n")
    assert(screen:find("Instruments", 1, true), "the picker is open:\n" .. screen)
    assert(screen:find("ks%s+DS") and screen:find("ks%s+SFZ"), "it lists the fixtures in both formats:\n" .. screen)
    paw.keymap.feed("vel")
    T.advance_until(function() return sampler.known(device).name == "vel" end, "heard: loaded as a trial", 5000)
    screen = table.concat(api.ui_snapshot(120, 30), "\n")
    assert(screen:find("vel · SFZ", 1, true), "the pane says what plays:\n" .. screen)
    paw.keymap.feed("<Esc>")
    paw.flush()
    eq(sampler.describe(running(device)).name, "basic", "Escape puts the old one back")
  end
)
