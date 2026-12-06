local T = ...
local test, eq, near = T.test, T.eq, T.near

--- An empty folder of the user's templates for the test.
local function user_folder()
  local dir = T.scratch .. "/linked-" .. tostring(T.scratch_id)
  os.execute("rm -rf '" .. dir .. "'")
  paw.opt.templates_dir = dir
  T.after(function()
    paw.opt.templates_dir = ""
    os.execute("rm -rf '" .. dir .. "'")
  end)
  return dir
end

local function message() return paw.ui.message.text end

local function kinds_of(part)
  local out = {}
  for i, d in ipairs(part:devices()) do
    out[i] = d.kind
  end
  return table.concat(out, " ")
end

--- The device of the kind `kind` of the part.
local function device(part, kind)
  for _, d in ipairs(part:devices()) do
    if d.kind == kind then return d end
  end
end

--- Write the rack template "Glue" of the user: a gain at `gain` dB and an eq.
local function glue(dir, gain)
  paw.api.fs_mkdir(dir .. "/rack")
  T.write_file(dir .. "/rack/Glue.chain", 'chain 1 "Glue"\ngain gain=' .. gain .. "dB\neq\n")
end

--- Two parts that play a tone, each with a linked instance of "Glue" at
--- -3 dB, made with \Tl.
local function two_instances(dir)
  glue(dir, -3)
  local a = T.tone("Drums", 1)
  local b = T.tone("Bass", 1)
  paw.ui.focus("arrange")
  for _, part in ipairs({ a, b }) do
    paw.cursor.set_part(part)
    paw.api.undo_checkpoint()
    T.keys("\\Tl")
    T.keys("Glue<CR>")
  end
  paw.api.undo_checkpoint()
  return a, b
end

local function gain_of(part) return device(part, "gain").params.gain end

--- The peak of the left side of a render of the song.
local function peak()
  local left = T.channel_peaks(T.render({ tail = 0, bits = 16, ["end"] = 1 }))
  return left
end

test(
  "templates: \\Tp, :template.update and \\Tu move a definition to its instances or cut a link, and say when there is none",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      local dir = user_folder()
      local a, b = two_instances(dir)
      local before = peak()
      glue(dir, -23)
      paw.cursor.set_part(a)
      T.keys("\\Tp")
      eq(message(), "rack template “Glue” pulled from user: 2 linked instances follow it", "the message")
      eq(gain_of(a) .. " " .. gain_of(b), "-23 -23", "both instances follow")
      near(peak() / before, 0.1, 1e-3, "and play 20 dB lower")
      eq(
        paw.api.section_get("templates/rack/Glue.chain"):find("gain=-23dB", 1, true) ~= nil,
        true,
        "the project's copy"
      )

      device(b, "gain"):set("gain", -10)
      paw.api.undo_checkpoint()
      glue(dir, -6)
      T.keys(":template.pull Glue<CR>")
      eq(gain_of(a) .. " " .. gain_of(b), "-6 -10", "the instance that changed its gain keeps it")
      T.keys("u")
      eq(gain_of(a) .. " " .. gain_of(b), "-23 -10", "one u takes the pull back")
      T.keys("<C-r>")
      paw.cursor.set_part(b)
      T.keys("K")
      eq(
        T.hover_text():find(
          "linked  rack template “Glue”: the definition is in the project, from user; overrides gain gain",
          1,
          true
        ) ~= nil,
        true,
        "K names the definition, its layer and the override: " .. T.hover_text()
      )
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      local a, b = two_instances(dir)
      device(a, "gain"):set("gain", -1)
      paw.cursor.set_part(a)
      paw.api.undo_checkpoint()
      T.keys(":template.update<CR>")
      eq(
        message(),
        "rack template “Glue” is now as in “Drums”: its other linked instances follow",
        "the message"
      )
      eq(gain_of(b), -1, "the other instance follows")
      eq(paw.api.section_get("templates/rack/Glue.chain"):find("gain=-1dB", 1, true) ~= nil, true, "the project's copy")
      eq(T.read_file(dir .. "/rack/Glue.chain"):find("gain=-3dB", 1, true) ~= nil, true, "the user's stays")
      T.keys("u")
      eq(gain_of(a) .. " " .. gain_of(b), "-1 -3", "one u takes the update back")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      local a, b = two_instances(dir)
      paw.cursor.set_part(b)
      T.keys("\\Tu")
      eq(message(), "rack template “Glue” unlinked: a plain copy now", "the message")
      eq(#paw.templates.instances({ part = b.id }) .. " " .. kinds_of(b), "0 synth gain eq", "it keeps its devices")
      paw.cmd("template.pull", { "Glue" })
      eq(#paw.templates.instances({ part = a.id }), 1, "the other stays linked")
      T.keys("u")
      T.keys("u")
      eq(#paw.templates.instances({ part = b.id }), 1, "u links it again")
      paw.cursor.set_part(paw.add_part({ name = "Keys" }))
      T.keys("\\Tu")
      eq(message(), "“Keys” has no linked template: it is a plain copy already", "a part with none")
    end
  end
)

test(
  "templates: a template that cannot be made, a lost one and a part template are refused or written again by \\Tl",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      local dir = user_folder()
      paw.api.fs_mkdir(dir .. "/rack")
      T.write_file(dir .. "/rack/Broken.chain", 'chain 1 "Broken"\ngain\nnosuchdevice\n')
      local part = T.tone("Lead", 1)
      paw.cursor.set_part(part)
      paw.ui.focus("arrange")
      T.keys(":template.link Broken<CR>")
      eq(message(), "the rack template Broken: line 3: no kind `nosuchdevice`", "the message")
      eq(kinds_of(part) .. " " .. #paw.chain.racks(), "synth 0", "no rack")
      eq(paw.templates.definition("rack", "Broken"), nil, "and no template in the project")

      local a = two_instances(dir)
      T.write_file(dir .. "/rack/Glue.chain", 'chain 1 "Glue"\ngain gain=-20dB\nnosuchdevice\n')
      paw.cursor.set_part(a)
      T.keys("\\Tp")
      eq(message(), "line 3: no kind `nosuchdevice`", "the message of a pull")
      eq(gain_of(a), -3, "the instances stay")
      eq(
        paw.api.section_get("templates/rack/Glue.chain"):find("gain=-3dB", 1, true) ~= nil,
        true,
        "and the definition of the project"
      )
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      local a, b = two_instances(dir)
      local split = paw.api.chain_get({ part = b.id }).root.branches[1].nodes[2].split
      paw.api.chain_set({ part = b.id }, split.id, "name", "Bus glue")
      paw.templates.delete(paw.templates.definition("rack", "Glue"))
      eq(paw.templates.definition("rack", "Glue"), nil, "the project has no template of it")
      paw.cursor.set_part(a)
      T.keys("K")
      eq(
        T.hover_text()
          :find("linked  rack template “Glue”: the project has no template of it; no overrides", 1, true)
          ~= nil,
        true,
        "K says so: " .. T.hover_text()
      )
      T.keys("<Esc>")
      paw.cursor.set_part(b)
      T.keys("\\Tu")
      eq(message(), "rack template “Glue” unlinked: a plain copy now", "a renamed instance unlinks")
      paw.cursor.set_part(paw.add_part({ name = "Keys" }))
      glue(dir, -12)
      T.keys(":template.link Glue<CR>")
      eq(
        message(),
        "linked rack “Glue” added to “Keys”: 2 devices, 2 instances; it uses the definition in the project",
        "the song's rack, not the user's template"
      )
      eq(gain_of(paw.part("Keys")) .. " " .. #paw.chain.racks(), "-3 1", "one definition")
      eq(
        paw.api.section_get("templates/rack/Glue.chain"):find("gain=-3dB", 1, true) ~= nil,
        true,
        "the template of the project is back"
      )
    end
    do
      paw.option.restore(start_options)
      T.start()
      user_folder()
      local part = paw.add_part({ name = "Pad" })
      paw.cursor.set_part(part)
      paw.ui.focus("arrange")
      T.keys(":template.save Pad<CR>")
      T.keys(":template.link Pad<CR>")
      eq(message(), "a part template is inserted as a copy: it has no linked form", "the message")
    end
  end
)

test(
  "templates: \\Tl adds a linked rack in one u, the song plays without the user's template, and the devices view marks it",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      local dir = user_folder()
      local a, b = two_instances(dir)
      eq(
        message(),
        "linked rack “Glue” added to “Bass”: 2 devices, 2 instances; it uses the definition in the project",
        "the message"
      )
      eq(kinds_of(a) .. " / " .. kinds_of(b), "synth gain eq / synth gain eq", "each part has the devices of the rack")
      eq(gain_of(b), -3, "with their values")
      eq(#paw.chain.racks(), 1, "one definition for both")
      eq(paw.templates.definition("rack", "Glue").layer, "project", "the project keeps the template")
      T.keys("u")
      eq(kinds_of(b), "synth", "u takes the second instance back")
      eq(message(), "undid :template.link Glue", "and names it")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      local song = T.scratch .. "/linked-song"
      two_instances(dir)
      local before = peak()
      paw.cmd("w", { song })
      os.execute("rm -rf '" .. dir .. "'")
      T.fresh()
      paw.cmd("e", { song })
      eq(kinds_of(paw.part("Bass")), "synth gain eq", "the devices are in the song")
      eq(#paw.chain.racks(), 1, "and the definition")
      eq(paw.templates.list("rack")[1].layer, "project", "the template is in the project")
      eq(#paw.templates.instances({ part = paw.part("Bass").id }), 1, "the instance still follows it")
      near(peak(), before, 1e-4, "it plays as before")
    end
    do
      paw.option.restore(start_options)
      T.start()
      local dir = user_folder()
      local _, b = two_instances(dir)
      paw.cursor.set_part(b)
      T.keys(":only<CR>")
      T.keys(":e devices<CR>")
      paw.ui.focus("devices")
      paw.ui.message = nil
      T.settle()
      T.expect_screen("linked_rack_80", 80, 24, { rows = { 1, 8 } })
      T.expect_screen("linked_rack_120", 120, 40, { rows = { 1, 8 } })
    end
  end
)

test(
  "templates: project and lane templates keep what they hold, a group insert is one u, and the song's choice is said",
  function()
    local start_options = paw.option.snapshot()
    do
      T.start()
      user_folder()
      paw.api.project_set({ tempo = 96, sig_num = 3, sig_den = 4 })
      local drums = paw.add_part({ name = "Drums" })
      drums:add_device("compressor")
      drums:add_clip({ start = 0, length = 4, notes = { { pitch = 36, start = 0, length = 1 } } })
      paw.groups.make({ paw.add_part({ name = "Violins" }) }, "Strings")
      paw.ui.focus("arrange")
      T.keys(":template.save kind=project Band<CR>")
      T.keys(":template.save kind=project content=yes Band song<CR>")
      T.fresh()
      T.keys(":template.insert kind=project Band<CR>")
      local project = paw.api.project_get()
      eq(
        project.tempo .. " " .. project.sig_num .. "/" .. project.sig_den,
        "96 3/4",
        "the tempo and the time signature"
      )
      local names = {}
      for i, part in ipairs(paw.parts()) do
        names[i] = string.rep(">", paw.groups.depth(part.id)) .. part.name
      end
      eq(table.concat(names, " "), "Drums Strings >Violins", "the parts and the group")
      eq(kinds_of(paw.part("Drums")) .. " " .. #paw.part("Drums"):clips(), "compressor 0", "the shape only")
      T.keys("u")
      eq(#paw.parts(), 0, "one u takes it back")
      T.keys(":template.insert kind=project Band song<CR>")
      eq(#paw.part("Drums"):clips(), 1, "content=yes keeps the clips")
      T.keys(":template.insert kind=project Band<CR>")
      eq(message(), "a project template starts an empty song: `:new` first, then insert it", "not in a song with parts")
      T.keys(":template<CR>")
      eq(message():find("project  Band                     user", 1, true) ~= nil, true, "listed: " .. message())
    end
    do
      paw.option.restore(start_options)
      T.start()
      user_folder()
      local vocal = paw.add_part({ name = "Vocal" })
      local comp = vocal:add_device("compressor")
      local lane = comp:automate("ratio")
      lane:set_points({ { 0, 2 }, { 4, 6 } })
      paw.lanes.open(vocal)
      T.after(function() paw.lanes.open(vocal, false) end)
      paw.cursor.set_part(vocal, lane.id)
      paw.ui.focus("arrange")
      T.keys(":template.save kind=lane Ratio ride<CR>")
      T.keys(":template.save kind=lane content=yes Ratio ride points<CR>")
      local other = paw.add_part({ name = "Choir" })
      paw.cursor.set_part(other)
      T.keys(":template.insert kind=lane Ratio ride<CR>")
      eq(message(), "“Choir” has no compressor for the lane to move", "a part without the device")
      other:add_device("compressor")
      paw.api.undo_checkpoint()
      T.keys(":template.insert kind=lane Ratio ride<CR>")
      eq(message(), "lane of compressor ratio added to “Choir”", "the message")
      local made = other:lanes()[1]
      eq(made.param .. " " .. #made:points(), "ratio 0", "the shape only")
      T.keys("u")
      eq(#other:lanes(), 0, "one u takes it back")
      T.keys(":template.insert kind=lane Ratio ride points<CR>")
      eq(other:lanes()[1]:points(), { { 0, 2 }, { 4, 6 } }, "content=yes keeps the points")
      paw.cursor.set_part(other)
      T.keys(":template.save kind=lane No lane<CR>")
      eq(message(), "no automation lane at the cursor: move to the row of a lane", "a part row has no lane")
    end
    do
      paw.option.restore(start_options)
      T.start()
      user_folder()
      paw.groups.make({ paw.add_part({ name = "Violins" }), paw.add_part({ name = "Cellos" }) }, "Strings")
      paw.cursor.set_part(paw.part("Strings"))
      paw.ui.focus("arrange")
      T.keys(":template.save Strings<CR>")
      T.fresh()
      paw.api.undo_checkpoint()
      T.keys(":template.insert Strings<CR>")
      eq(#paw.parts(), 3, "the group and its parts")
      T.keys("u")
      eq(#paw.parts(), 0, "one u takes all of them back")
      T.keys(":template.delete Str<CR>")
      eq(message(), "no template `Str`: give its whole name to delete it", "a part of a name deletes nothing")
      eq(paw.templates.find("part", "Strings").layer, "user", "the template stays")
    end
    do
      paw.option.restore(start_options)
      T.start()
      user_folder()
      paw.cursor.set_part(paw.add_part({ name = "Bass" }))
      paw.ui.focus("arrange")
      T.keys(":template.save layer=project Bass<CR>")
      T.keys(":template.save Bass<CR>")
      eq(
        message():find("; the project's template of that name comes first in this song", 1, true) ~= nil,
        true,
        message()
      )
    end
  end
)
