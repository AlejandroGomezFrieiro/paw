local T = ...
local test, eq, near, fresh = T.test, T.eq, T.near, T.fresh

--- An empty folder of the user's templates for the test. It is in the data
--- folder, on the mount of the trash: a template goes to the trash by a
--- rename, which does not cross mounts, and the agent sandbox has $TMPDIR
--- and the checkout on two.
local function user_folder()
  local dir = os.getenv("XDG_DATA_HOME") .. "/templates-tests-" .. tostring(T.scratch_id)
  os.execute("rm -rf '" .. dir .. "'")
  paw.opt.templates_dir = dir
  T.after(function()
    paw.opt.templates_dir = ""
    os.execute("rm -rf '" .. dir .. "'")
  end)
  return dir
end

local function order()
  local out = {}
  for i, part in ipairs(paw.parts()) do
    out[i] = string.rep(">", paw.groups.depth(part.id)) .. part.name
  end
  return table.concat(out, " ")
end

local function kinds_of(part)
  local out = {}
  for i, d in ipairs(part:devices()) do
    out[i] = d.kind
  end
  return table.concat(out, " ")
end

local function message() return paw.ui.message.text end

test("templates: a rack is the devices of a part as a chain, added after the devices of another", function()
  fresh()
  user_folder()
  local a = paw.add_part({ name = "Vocal" })
  a:add_device("gain", { gain = -3 })
  a:add_device("delay", { time = 0.25 })
  paw.cursor.set_part(a)
  paw.ui.focus("arrange")
  T.keys("\\TrVocal rack<CR>")
  local file = T.read_file(paw.opt.templates_dir .. "/rack/Vocal rack.chain")
  eq(file:match("^chain 1") ~= nil and file:find("#", 1, true) == nil, true, "a chain text with no ids: " .. file)
  local b = paw.add_part({ name = "Other" })
  b:add_device("limiter")
  paw.cursor.set_part(b)
  paw.api.undo_checkpoint()
  T.keys(":template.insert kind=rack Vocal rack<CR>")
  eq(kinds_of(b), "limiter gain delay", "the rack goes after what the part has")
  eq(b:devices()[2].params.gain, -3, "with its settings")
  eq(message(), "rack “Vocal rack” added to “Other”: 2 devices", "the message")
  T.keys("u")
  eq(kinds_of(b), "limiter", "one u takes it back")
  paw.cursor.set_part(paw.add_part({ name = "Empty" }))
  T.keys(":template.save kind=rack Nothing<CR>")
  eq(message(), "the part has no devices to save", "a rack of nothing")
end)

test("templates: the message of a rack with a split counts its devices, not its lines", function()
  fresh()
  user_folder()
  local a = paw.add_part({ name = "Wide" })
  local ids = { a:add_device("eq").id, a:add_device("compressor").id }
  local handle = paw.chain.of({ part = a.id })
  paw.chain.wrap(handle, ids, "layer")
  paw.templates.save("rack", "Layered", { at = { part = a.id } })
  local b = paw.add_part({ name = "Other" })
  paw.cursor.set_part(b)
  paw.ui.focus("arrange")
  T.keys(":template.insert kind=rack Layered<CR>")
  eq(message(), "rack “Layered” added to “Other”: 2 devices", "the message")
end)

test("templates: paw's racks are in the bundled layer, and each one can be added", function()
  fresh()
  local racks = paw.templates.list("rack")
  local names = {}
  for i, e in ipairs(racks) do
    names[i] = e.name .. "@" .. e.origin
  end
  eq(
    table.concat(names, " "),
    "Bass split@paw Drum bus smash@paw Metal guitar bus@paw Parallel crush@paw Scream vocal@paw drum-bus@paw master-safety@paw vocal@paw",
    "the racks of paw"
  )
  local part = paw.add_part({ name = "Vox" })
  paw.cursor.set_part(part)
  paw.templates.insert(paw.templates.find("rack", "vocal"))
  eq(kinds_of(part), "eq compressor limiter", "the devices of the rack")
end)

test(
  "templates: a part and a group come back with devices and settings, content=yes keeps clips, and \\Ts \\Ti save and copy",
  function()
    local start_options = paw.option.snapshot()
    do
      fresh()
      user_folder()
      local bus = paw.add_part({ name = "Bus" })
      local part = paw.add_part({ name = "Lead", volume = -7, pan = 0.25 })
      part:add_device("synth", { cutoff = 900 })
      part:add_device("delay", { mix = 0.4 })
      part.output = bus
      part:send(bus, -12)
      part:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
      part:devices()[1]:automate("cutoff"):set_points({ { 0, 500 }, { 4, 1500 } })
      local saved = paw.templates.save("part", "Lead sound", { at = { part = part.id } })
      eq(saved.path, paw.opt.templates_dir .. "/part/Lead sound.json", "the template is a file under its name")
      eq(paw.templates.list("part")[1].name, "Lead sound", "and is listed")

      fresh()
      paw.add_part({ name = "First" })
      paw.cursor.set_part(paw.parts()[1])
      local made = paw.templates.insert(paw.templates.find("part", "Lead sound"))
      local new = paw.part(made.part)
      eq(new.name .. " " .. new.volume .. " " .. new.pan, "Lead -7 0.25", "the part is made again with its settings")
      eq(order(), "First Lead", "below the cursor part")
      eq(kinds_of(new) .. " " .. new:devices()[1].params.cutoff, "synth delay 900", "with its devices as they were set")
      near(new:devices()[2].params.mix, 0.4, 1e-6, "each of them")
      eq(#new:clips() .. " " .. #new:lanes(), "0 1", "its automation, and not its clips")
      eq(tostring(new.output) .. " " .. #new.sends, "nil 0", "nor where it played into")
      eq(made.message, "part “Lead” made from a template", "the message")
    end
    do
      paw.option.restore(start_options)
      fresh()
      user_folder()
      local part = paw.add_part({ name = "Riff" })
      part:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
      paw.cursor.set_part(part)
      paw.ui.focus("arrange")
      T.keys(":template.save content=yes Song starter<CR>")
      T.keys(":template.save Shape only<CR>")
      fresh()
      paw.add_part({ name = "Top" })
      paw.cursor.set_part(paw.parts()[1])
      T.keys(":template.insert Song starter<CR>")
      eq(#paw.parts()[2]:clips(), 1, "the clips come with the content")
      T.keys(":template.insert Shape only<CR>")
      eq(#paw.parts()[3]:clips(), 0, "and not with the shape, below the part made before")
      T.keys("u")
      eq(#paw.parts(), 2, "u takes the insert back in one step")
    end
    do
      paw.option.restore(start_options)
      T.start()
      user_folder()
      local part = paw.add_part({ name = "Keys" })
      part:add_device("synth")
      paw.cursor.set_part(part)
      paw.ui.focus("arrange")
      T.keys("\\Ts")
      T.keys("Soft keys<CR>")
      eq(message():find("part template “Soft keys” saved", 1, true) ~= nil, true, "saved: " .. message())
      paw.add_part({ name = "Other" })
      paw.cursor.set_part(paw.parts()[2])
      T.keys("\\Ti")
      T.keys("soft<CR>")
      eq(order(), "Keys Other Keys", "the copy goes below the cursor part")
      eq(paw.cursor.part_id(), paw.parts()[3].id, "and the cursor goes to it")
      eq(kinds_of(paw.parts()[3]), "synth", "with its devices")
      T.keys("u")
      eq(order(), "Keys Other", "one u takes it back")
      eq(message(), "undid :template.insert Soft keys", "and names it")
    end
    do
      paw.option.restore(start_options)
      fresh()
      user_folder()
      local members = {}
      for i, name in ipairs({ "Violins", "Violas", "Cellos" }) do
        members[i] = paw.add_part({ name = name })
        members[i]:add_device("synth")
      end
      local strings = paw.groups.make(members, "Strings")
      strings:add_device("limiter")
      paw.groups.make({ members[1] }, "Firsts")
      paw.cursor.set_part(strings)
      paw.ui.focus("arrange")
      T.keys(":template.save String section<CR>")

      fresh()
      paw.add_part({ name = "Piano" })
      paw.cursor.set_part(paw.parts()[1])
      T.keys(":template.insert String section<CR>")
      eq(order(), "Piano Strings >Firsts >>Violins >Violas >Cellos", "the whole group, under the cursor part")
      local made = paw.part("Strings")
      eq(kinds_of(made), "limiter", "the group's own devices with it")
      eq(paw.part("Violas").output, made.id, "and its parts play into it")
      eq(message(), "group “Strings” made from a template", "the message")
    end
  end
)

test(
  "templates: saving over one asks first, an empty name saves nothing, its path is said from ~, and :template lists and removes",
  function()
    local start_options = paw.option.snapshot()
    do
      fresh()
      user_folder()
      local part = paw.add_part({ name = "Pad", volume = -3 })
      paw.cursor.set_part(part)
      paw.ui.focus("arrange")
      T.keys(":template.save Keep me<CR>")
      part.volume = -9
      T.keys(":template.save Keep me<CR>n<CR>")
      eq(message(), "nothing saved: the template “Keep me” stays as it was", "n keeps the old one")
      T.keys(":template.save Keep me<CR>y<CR>")
      fresh()
      paw.templates.insert(paw.templates.find("part", "Keep me"))
      eq(paw.parts()[1].volume, -9, "y replaces it")
      paw.cursor.set_part(paw.parts()[1])
      T.keys(":template.save<CR><C-u><CR>")
      eq(message(), "no name given: nothing saved", "an empty name")
      T.keys(":template.save Bass/Sub<CR>")
      eq(
        message():find("“Bass_Sub” saved", 1, true) ~= nil and message():find("cannot hold", 1, true) ~= nil,
        true,
        message()
      )
    end
    do
      paw.option.restore(start_options)
      fresh()
      local home = T.home()
      paw.opt.templates_dir = home .. "/templates"
      T.after(function() paw.opt.templates_dir = "" end)
      paw.cursor.set_part(paw.add_part({ name = "Pad" }))
      paw.ui.focus("arrange")
      T.keys(":template.save Home path<CR>")
      eq(message(), "part template “Home path” saved (~/templates/part/Home path.json)", "the message")
    end
    do
      paw.option.restore(start_options)
      fresh()
      user_folder()
      paw.cursor.set_part(paw.add_part({ name = "Bass" }))
      paw.ui.focus("arrange")
      T.keys(":template.save Bass<CR>")
      T.keys(":template.save layer=project Bass<CR>")
      local list = paw.templates.list("part")
      eq(list[1].layer .. " " .. list[2].layer, "project user", "the project's comes first")
      T.keys(":template<CR>")
      local text = message()
      eq(text:find("part     Bass                     project", 1, true) ~= nil, true, text)
      eq(text:find("export   stems                    paw", 1, true) ~= nil, true, "paw's export presets: " .. text)
      eq(text:find("rack     vocal                    paw", 1, true) ~= nil, true, "and racks")
      T.keys("u")
      eq(#paw.templates.list("part"), 1, "u takes the save into the project back")
      T.keys(":template.delete Bass<CR>")
      eq(#paw.templates.list("part"), 0, "the user's is deleted")
      T.keys(":template.delete kind=export stems<CR>")
      eq(message(), "the template stems is paw's: paw does not delete it", "paw's stay")
    end
  end
)

test(
  "templates: kinds in Lua save, migrate and generate templates, and an absent kind's template is listed but not made",
  function()
    local start_options = paw.option.snapshot()
    do
      fresh()
      local dir = user_folder()
      paw.templates.define("test.tempo", {
        title = "tempo",
        capture = function() return { bpm = 120 } end,
        make = function(data) return { message = "tempo " .. data.bpm } end,
      })
      T.after(function() paw.kinds.remove("template", "test.tempo") end)
      local kinds = {}
      for _, k in ipairs(paw.kinds.list("template")) do
        kinds[#kinds + 1] = k.name .. ":" .. k.ending
      end
      eq(
        table.concat(kinds, " "),
        "export:json lane:json part:json project:json rack:chain test.tempo:json",
        "the kernel lists the kinds"
      )
      paw.templates.save("test.tempo", "Slow")
      eq(paw.json.decode(T.read_file(dir .. "/test.tempo/Slow.json")).version, 1, "paw's form, with its version")
      eq(paw.templates.insert(paw.templates.find("test.tempo", "Slow")).message, "tempo 120", "made again")

      paw.templates.define("test.text", {
        title = "text",
        ending = "txt",
        version = 2,
        capture = function() return { words = "hello" } end,
        encode = function(data, version) return "v" .. version .. " " .. data.words end,
        decode = function(text)
          local version, words = text:match("^v(%d+) (.*)$")
          return { words = words }, tonumber(version)
        end,
        migrate = function(data, from) return { words = data.words .. " from " .. from } end,
        make = function(data) return { message = data.words } end,
      })
      T.after(function() paw.kinds.remove("template", "test.text") end)
      paw.api.fs_mkdir(dir .. "/test.text")
      T.write_file(dir .. "/test.text/old.txt", "v1 hi")
      eq(paw.templates.insert(paw.templates.find("test.text", "old")).message, "hi from 1", "an older file migrates")
      paw.templates.save("test.text", "new")
      eq(T.read_file(dir .. "/test.text/new.txt"), "v2 hello", "the kind writes its own form")
      T.write_file(dir .. "/test.text/next.txt", "v3 later")
      T.fails(
        function() paw.templates.insert(paw.templates.find("test.text", "next")) end,
        "newer than its kind",
        "a newer file"
      )
    end
    do
      paw.option.restore(start_options)
      fresh()
      local dir = user_folder()
      paw.api.fs_mkdir(dir .. "/drums.kit")
      T.write_file(dir .. "/drums.kit/Rock.kit", "kick snare")
      local e = paw.templates.find("drums.kit", "Rock")
      eq(e.state .. " " .. e.by, "absent drums", "listed with the extension that defines it")
      T.keys(":template<CR>")
      eq(message():find("Rock                     user  (needs the extension drums)", 1, true) ~= nil, true, message())
      T.fails(function() paw.templates.insert(e) end, "`:ext.load drums` makes it usable", "not made")
      T.fails(function() paw.templates.delete(e) end, "not loaded", "not deleted")
      T.fails(function() paw.templates.keep(e, "project") end, "not loaded", "not copied")
      eq(T.read_file(dir .. "/drums.kit/Rock.kit"), "kick snare", "the file stays as it was")
      paw.templates.define("drums.kit", {
        ending = "kit",
        encode = function(text) return text end,
        decode = function(text) return text, 1 end,
        make = function(text) return { message = "kit " .. text } end,
      })
      T.after(function() paw.kinds.remove("template", "drums.kit") end)
      eq(paw.templates.insert(paw.templates.find("drums.kit", "Rock")).message, "kit kick snare", "usable once defined")
    end
    do
      paw.option.restore(start_options)
      fresh()
      local dir = user_folder()
      paw.templates.define("test.gen", {
        generate = function(at) return { { name = "For " .. paw.part(at.part).name, data = { n = 1 } } } end,
        make = function(data) return { message = "made " .. data.n } end,
      })
      T.after(function() paw.kinds.remove("template", "test.gen") end)
      paw.cursor.set_part(paw.add_part({ name = "Bass" }))
      local e = paw.templates.find("test.gen", "For Bass")
      eq(e.layer .. " " .. tostring(e.generated ~= nil), "extension true", "generated for the part at the cursor")
      T.keys(":template.keep For Bass<CR>")
      eq(paw.json.decode(T.read_file(dir .. "/test.gen/For Bass.json")).data.n, 1, "kept as a file of the user")
      eq(paw.templates.find("test.gen", "For Bass").layer, "user", "which comes first now")
    end
  end
)

test("templates: a song made from a template opens and plays without the template", function()
  fresh()
  local dir = user_folder()
  local part = paw.add_part({ name = "Lead" })
  part:add_device("synth")
  paw.templates.save("part", "Lead", { at = { part = part.id } })
  fresh()
  paw.templates.insert(paw.templates.find("part", "Lead"), {})
  local song = T.scratch .. "/from-template"
  paw.cmd("w", { song })
  os.execute("rm -rf '" .. dir .. "'")
  fresh()
  paw.cmd("e", { song })
  eq(order() .. " " .. kinds_of(paw.parts()[1]), "Lead synth", "the part and its devices are in the song")
end)

test(
  "templates: a part whose chain links a rack comes back with its devices in their rack, and no link to a rack the song lacks",
  function()
    fresh()
    user_folder()
    local part = paw.add_part({ name = "Amp" })
    part:add_device("synth")
    local gain = part:add_device("gain").id
    local handle = paw.chain.of({ part = part.id })
    paw.chain.link_rack(handle, paw.chain.wrap(handle, { gain }, "chain").id, "Glue")
    paw.templates.save("part", "Amped", { at = { part = part.id } })

    fresh()
    local made = paw.part(paw.templates.insert(paw.templates.find("part", "Amped"), {}).part)
    eq(kinds_of(made), "synth gain", "the devices come back, the one in the rack too, in their order")
    eq(#paw.chain.racks(), 0, "the song has no rack")
    local rack = paw.chain.get(paw.chain.of({ part = made.id })).root.branches[1].nodes[2].split
    eq(rack.name .. " " .. tostring(rack.linked), "Glue nil", "the rack keeps its place and name, and links nothing")
  end
)
