-- Extensions that wait for their first use (paw/lazy.tl): the triggers of a
-- manifest and of `paw.ext.use`, the stubs, the first use, the kinds, and
-- what `:extensions` and `:help` say. Loaded by tests/suite.lua.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

--- A scratch extension `name` with its manifest and its init.lua. Gives its
--- folder. The test takes it away (waiting or loaded) at its end.
local function extension(name, manifest, init)
  local root = T.scratch .. "/lazy/" .. name
  T.write_file(root .. "/manifest.lua", manifest)
  T.write_file(root .. "/init.lua", init)
  T.after(function() paw.ext.unload(name, { force = true }) end)
  return root
end

local function part_names()
  local out = {}
  for _, t in ipairs(paw.parts()) do
    out[#out + 1] = t.name
  end
  return table.concat(out, " ")
end

test("a command of an extension that waits is listed, and its first use loads it and runs as one undo step", function()
  T.start()
  local root = extension(
    "lazycmd",
    'return { cmd = { { "lz.add", desc = "Add a part named after the word" }, "lz.*" } }',
    [[
    paw.command("lz.add", function(ctx) paw.add_part({ name = ctx.args[1] }) end, { desc = "Add a part" })
    paw.command("lz.more", function() paw.add_part({ name = "More" }) end, { desc = "Add More" })
  ]]
  )
  eq(paw.ext.use(root), nil, "it waits")
  eq(paw.ext.loaded.lazycmd, nil, "and is not loaded")
  eq(
    paw.commands.get("lz.add").desc,
    "Add a part named after the word",
    "its command is listed with the words of the manifest"
  )
  eq(paw.commands.get("lz.add").ext, "lazycmd", "as its own")
  local found = false
  for _, entry in ipairs(paw.commands.complete("lz.a")) do
    if entry.text:match("lz%.add") then found = true end
  end
  eq(found, true, "completion offers it")

  T.keys(":lz.add Drums<CR>")
  eq(paw.ext.loaded.lazycmd.loaded_by, ":lz.add", "the first use loaded it, and says so")
  eq(part_names(), "Drums", "and ran the command with its argument")
  eq(paw.commands.get("lz.add").desc, "Add a part", "the real command took the place of the stub")
  T.keys("u")
  eq(part_names(), "", "one u undoes the command")

  eq(paw.ext.unload("lazycmd"), true, "it unloads")
  eq(paw.commands.get("lz.add"), nil, "with its commands, and the stubs do not come back")

  paw.ext.use(root)
  T.keys(":lz.more<CR>")
  eq(paw.ext.loaded.lazycmd.loaded_by, ":lz.more", "a command under a prefix loads it too")
  eq(part_names(), "More", "and runs")
end)

test("a key of an extension that waits loads it, and runs with its count and register as one undo step", function()
  T.start()
  local root = extension(
    "lazykey",
    'return { keys = { { "<localleader>Zk", view = "arrange", desc = "Add parts for the count" } } }',
    [[
    paw.keymap.set("<localleader>Zk", function(ctx)
      for i = 1, ctx.count or 1 do
        paw.add_part({ name = (ctx.register or "none") .. i })
      end
    end, { view = "arrange", desc = "Add parts" })
  ]]
  )
  paw.ext.use(root)
  local stub
  paw.keymap.each(function(map, _, scope)
    if map.lhs == "<localleader>Zk" and scope == "arrange" then stub = map end
  end)
  eq(stub and stub.desc .. " " .. stub.ext, "Add parts for the count lazykey", "the key is mapped, with its words")
  T.keys('"a2<localleader>Zk')
  eq(paw.ext.loaded.lazykey.loaded_by, "<localleader>Zk", "the key loaded it")
  eq(part_names(), "a1 a2", "the real key ran with the count and the register")
  T.keys("u")
  eq(part_names(), "", "one u undoes the key")
end)

test("an event or a view of an extension that waits loads it, and its handler gets the event", function()
  T.start()
  paw.events.event("lazy.ping")
  local root = extension(
    "lazywatch",
    'return { event = "lazy.ping", view = "lazyview" }',
    [[
    paw.on("lazy.ping", function(p) _G.lazy_pinged = p.n end)
    paw.ui.view("lazyview", { render = function(_, buf) buf:text(0, 0, "the real view") end })
  ]]
  )
  T.after(function() _G.lazy_pinged = nil end)
  paw.ext.use(root)
  paw.emit("lazy.ping", { n = 7 })
  eq(paw.ext.loaded.lazywatch.loaded_by, "event lazy.ping", "the event loaded it")
  eq(_G.lazy_pinged, 7, "and its handler got that event")

  paw.ext.unload("lazywatch")
  paw.ext.use(root)
  paw.ui.open("lazyview")
  T.after(function() paw.ui.close() end)
  T.screen()
  T.until_(function() return paw.ext.loaded.lazywatch end, "the view loads it")
  eq(paw.ext.loaded.lazywatch.loaded_by, "view lazyview", "and says so")
  eq(T.screen():find("the real view", 1, true) ~= nil, true, "the real view draws")
end)

test(
  "a key of `meta` in a manifest is known while the extension waits, and a note that moved in silence loads it",
  function()
    T.start()
    local root = extension(
      "lazymeta",
      [[return {
      event = "notes.unsettled",
      meta = { { "lazymeta", title = "Its place", written = {
        at = "at", by = "by", from = "from", length = "len", sounding = "sounding", held = "held",
      } } },
    }]],
      [[
    paw.on("notes.unsettled", function(p) _G.lazy_settled = p.clip end)
  ]]
    )
    T.after(function() _G.lazy_settled = nil end)
    paw.ext.use(root)
    local clip = paw.add_part({ name = "Lead" }):add_clip({
      start = 0,
      length = 4,
      notes = { { pitch = 60, start = 1, length = 1, meta = { lazymeta = { at = 1 } } } },
    })
    paw.flush()
    local note = clip:notes()[1]
    eq(paw.written.goes(note, 0.25, 1.25).lazymeta, { at = 1, by = 0.25, from = 1.25 }, "a step of the grid is told")
    eq(paw.written.settle(clip.id), false, "a note at its place needs nothing")
    eq(paw.ext.loaded.lazymeta, nil, "and it still waits")
    clip:set_note(1, { start = 1.1 })
    eq(paw.written.settle(clip.id), true, "a note that moved and said nothing")
    eq(paw.ext.loaded.lazymeta.loaded_by, "event notes.unsettled", "loads the extension that wrote it")
    eq(_G.lazy_settled, clip.id, "and its handler gets the clip")
    paw.ext.unload("lazymeta", { force = true })
    eq(paw.meta.keys:get("lazymeta"), nil, "the key goes with the extension")
  end
)

test("a window of one row that shows the view of an extension that waits loads it, and takes no key", function()
  T.start()
  local root = extension(
    "lazystrip",
    'return { view = "lazystrip" }',
    [[paw.ui.view("lazystrip", { focusable = false, render = function(_, buf) buf:text(0, 0, "the strip") end })]]
  )
  paw.ext.use(root)
  paw.ui.dock("lazystrip", { side = "top", size = 1 })
  T.screen()
  T.until_(function() return paw.ext.loaded.lazystrip end, "the window too small for the placeholder loads it")
  local screen = T.screen()
  eq(
    screen:find("the strip", 1, true) ~= nil and screen:find("needs ", 1, true) == nil,
    true,
    "the strip draws in its row"
  )
  T.keys("<C-w>k")
  eq(paw.ui.focused, "arrange", "<C-w>k does not enter the strip")
end)

test(
  "a project with a clip of a kind that waits opens and plays as it was saved, and the kind loads its extension",
  function()
    T.fresh()
    local root = extension(
      "lazyfilm",
      'return { kind = "film" }',
      [[
    paw.kinds.define("clip", "film", {
      serialize = function(d) return d end,
      deserialize = function(s) return s end,
      create = function() return { scenes = 2 } end,
      compile = function(d)
        local notes = {}
        for i = 1, d.scenes do notes[i] = { start = i - 1, length = 1, pitch = 60 + i } end
        return { sound = { kind = "midi", notes = notes }, length = d.scenes }
      end,
    })
  ]]
    )
    paw.ext.load(root)
    local clip = paw.clip_kinds.add(paw.add_part({ name = "Film" }), "film", {})
    api.undo_checkpoint()
    local function heard(sound)
      local out = {}
      for i, n in ipairs(sound.notes) do
        out[i] = string.format("%s %g+%g v%d", n.pitch, n.start, n.length, n.velocity)
      end
      return sound.kind .. ": " .. table.concat(out, ", ")
    end
    local saved = heard(api.clip_custom(clip.id).sound)
    local path = T.scratch .. "/lazy/film"
    api.project_save(path)
    paw.ext.unload("lazyfilm")

    paw.ext.use(root)
    eq(paw.ext.loaded.lazyfilm, nil, "it waits")
    api.project_load(path)
    paw.flush()
    eq(paw.ext.loaded.lazyfilm and paw.ext.loaded.lazyfilm.loaded_by, "kind film", "the clip of its kind loaded it")
    local id = api.clip_list(api.part_list()[1])[1].id
    eq(heard(api.clip_custom(id).sound), saved, "the clip plays what it saved")
    eq(api.undo_pending(), false, "opening is not an undo step")
  end
)

test("a kind trigger is any key of any registry", function()
  T.fresh()
  local root = extension(
    "lazypick",
    'return { kind = { { registry = "pickers", key = "lazypick" } } }',
    'paw.pick.sources:put("lazypick", { desc = "Things", items = function() return {} end })'
  )
  paw.ext.use(root)
  eq(paw.ext.loaded.lazypick, nil, "it waits")
  eq(paw.pick.sources:get("lazypick").desc, "Things", "asking the registry for the key loads it")
  eq(paw.ext.loaded.lazypick.loaded_by, "kind pickers lazypick", "and says so")
end)

test("a file of a format of an extension that waits loads it, and is opened, imported or written by it", function()
  T.start()
  local root = extension(
    "lazyformat",
    'return { format = { { "lazyfmt", desc = "Lazy files", extensions = { "lzf" }, import = true, export = true } } }',
    [[
    paw.formats.register({
      name = "lazyfmt",
      desc = "Files of a lazy extension",
      extensions = { "lzf" },
      import = function(path, opts)
        paw.add_part({ name = opts.args.name })
        return (opts.merge and "imported " or "opened ") .. path:match("[^/]+$")
      end,
      export = function(path) return "wrote " .. path:match("[^/]+$") end,
    })
  ]]
  )
  local file = T.scratch .. "/first.lzf"
  T.write_file(file, "a lazy file")
  for _, case in ipairs({
    { ":import " .. file .. " name=Lead<CR>", "imported first.lzf", "Lead" },
    { ":open! " .. file .. " name=Solo<CR>", "opened first.lzf", "Solo" },
    { ":export " .. T.scratch .. "/new.lzf<CR>", "wrote new.lzf" },
  }) do
    T.fresh()
    paw.ext.use(root)
    eq(paw.ext.loaded.lazyformat, nil, "it waits before " .. case[1])
    eq(paw.formats.help_text():find("Lazy files", 1, true) ~= nil, true, ":help formats lists its files")
    T.keys(case[1])
    eq(T.last_message(), case[2], case[1])
    eq(paw.ext.loaded.lazyformat.loaded_by, "format lazyfmt", "the file loaded it")
    eq(part_names(), case[3] or "", "the words after the path reach the format")
    paw.ext.unload("lazyformat")
    eq(paw.formats.get("lazyfmt"), nil, "the format goes with it")
  end
end)

--- What an extension runs that reads files with the ending `lzf`, and says `word`.
local function reader(word)
  return ('paw.formats.register({ name = "%s", extensions = { ".LZF" }, import = function() return "%s read it" end })'):format(
    word,
    word
  )
end

for _, case in ipairs({
  { "a name", '"lzf"' },
  { "a list of names", '{ "lzf" }' },
  { "an ending with a dot in capitals", '{ { "lazyone", extensions = { ".LZF" }, import = true } }' },
}) do
  test("a format trigger is " .. case[1], function()
    T.start()
    paw.ext.use(extension("lazyone", "return { format = " .. case[2] .. " }", reader("one")))
    eq(paw.ext.loaded.lazyone, nil, "it waits")
    T.write_file(T.scratch .. "/one.lzf", "a file")
    T.keys(":open! " .. T.scratch .. "/one.lzf<CR>")
    eq(T.last_message(), "one read it", "its extension opens the file")
  end)
end

test("an extension that fails to load leaves the file to another one of the same ending", function()
  T.start()
  paw.ext.use(extension("lazyafail", 'return { format = "lzf" }', 'error("broken on purpose")'))
  paw.ext.use(extension("lazygood", 'return { format = { { "zgood", extensions = { "lzf" } } } }', reader("good")))
  T.write_file(T.scratch .. "/one.lzf", "a file")
  local said = {}
  for _ = 1, 2 do
    local before = #paw.ui.messages()
    T.keys(":open! " .. T.scratch .. "/one.lzf<CR>")
    for i = before + 1, #paw.ui.messages() do
      said[#said + 1] = paw.ui.messages()[i].text:match("^extension lazyafail failed") or paw.ui.messages()[i].text
    end
  end
  eq(
    table.concat(said, " | "),
    "extension lazyafail failed | good read it | good read it",
    "the broken one says so once, and the other opens the file each time"
  )
end)

test("an extension that loads without the format that its manifest names says so", function()
  T.start()
  paw.ext.use(extension("lazynone", 'return { format = { { "nof", import = true } } }', "paw.lazy_none = nil"))
  T.write_file(T.scratch .. "/first.nof", "a file")
  T.keys(":open! " .. T.scratch .. "/first.nof<CR>")
  eq(T.last_message():find("lazynone loaded, and it has no format `nof`", 1, true) ~= nil, true, T.last_message())
end)

test("an extension that waits and fails to load says so once, and its stub stays", function()
  T.start()
  local root = extension(
    "lazybad",
    'return { cmd = "bad.go", format = { { "bad", import = true } } }',
    'error("broken on purpose")'
  )
  paw.ext.use(root)
  local file = T.scratch .. "/first.bad"
  T.write_file(file, "a file")
  for _, keys in ipairs({ ":bad.go<CR>", ":open! " .. file .. "<CR>" }) do
    local before = #paw.ui.messages()
    T.keys(keys)
    eq(paw.ext.loaded.lazybad.ok, false, "it failed")
    local said = {}
    for i = before + 1, #paw.ui.messages() do
      said[#said + 1] = paw.ui.messages()[i].text:match("^[^\n]*")
    end
    eq(#said, 1, "one message: " .. table.concat(said, " | "))
    eq(said[1]:find("extension lazybad failed: ", 1, true) ~= nil, true, "which says which extension failed")
    eq(
      paw.ext.lazy.waiting.lazybad ~= nil and paw.commands.get("bad.go") ~= nil,
      true,
      "and waits again, with its stub"
    )
    eq(paw.formats.get("bad") ~= nil, true, "and the stub of its format")
  end
end)

test(":extensions says what loaded each extension, and what the others wait for", function()
  T.start()
  -- Only these two on the page: the extensions that earlier tests left
  -- loaded go until the end of the test.
  local others = {}
  for _, e in ipairs(paw.ext.list()) do
    if paw.ext.unload(e.name, { force = true }) then others[#others + 1] = e.path end
  end
  T.after(function()
    paw.ext.unload("doctor")
    paw.ext.unload("continue")
    for _, path in ipairs(others) do
      paw.ext.load(path)
    end
  end)
  eq(paw.ext.use("doctor"), nil, "doctor waits for its first use")
  eq(paw.ext.use("continue").loaded_by, "paw.ext.use", "continue has no trigger, and loads")
  T.keys(":extensions<CR>")
  T.expect_screen("extensions", 100, 24, { rows = { 2, 16 }, styles = false })
  T.keys("<Esc>")
  T.keys(":help doctor<CR>")
  local screen = T.screen(100, 40)
  eq(screen:find("This extension loads when you first use one of these:", 1, true) ~= nil, true, ":help says it waits")
  eq(screen:find(":ext.load doctor", 1, true) ~= nil, true, "and how to load it now")
end)

test("a command of a bundled extension that is not loaded says how to load it, and :ext.load does", function()
  if paw.ext.loaded.pattern then return "pattern is loaded already" end
  local ok, err = pcall(paw.commands.exec, "pattern.open")
  eq(ok, false, "no command yet")
  eq(err:find("bundled extension that isn't loaded", 1, true) ~= nil, true, err)
  eq(err:find(":ext.load pattern", 1, true) ~= nil, true, "it names the command: " .. err)
  local names = {}
  for _, c in ipairs(paw.commands.complete("ext.load patt")) do
    names[#names + 1] = c.text
  end
  eq(names[1], "ext.load pattern", "bundled names complete: " .. table.concat(names, ","))
  paw.commands.exec("ext.load pattern")
  eq(paw.ext.loaded.pattern ~= nil and paw.ext.loaded.pattern.ok, true, "loaded")
  eq(paw.commands.get("pattern.set") ~= nil, true, "its commands exist")
  paw.commands.exec("ext.load nonesuch")
  eq(T.last_message():find("no bundled extension", 1, true) ~= nil, true, T.last_message())
end)

test(
  "an extension of paw that waits for its keys names in its manifest each key that it maps outside a view",
  function()
    T.start()
    local missing = {}
    for _, name in ipairs({ "drums", "mixdiag", "notation", "plugstate", "tutor" }) do
      local manifest = dofile("extensions/" .. name .. "/manifest.lua")
      local named = {}
      for _, key in ipairs(manifest.keys or {}) do
        named[type(key) == "table" and key[1] or key] = true
      end
      if next(named) then
        local was = paw.ext.loaded[name]
        paw.ext.load("extensions/" .. name)
        paw.keymap.each(function(map, _, scope)
          if map.ext == name and (scope == nil or scope == "global") and not named[map.lhs] then
            missing[#missing + 1] = name .. " " .. map.lhs
          end
        end)
        if not was then paw.ext.unload(name) end
      end
    end
    eq(table.concat(missing, ", "), "", "keys that load nothing while the extension waits")
  end
)

test("with no folder of bundled extensions, paw says so once and :extensions lists each as failed", function()
  T.start()
  local bundled_dir = paw.ext.bundled_dir
  paw.ext.bundled_dir = function() return nil end
  T.after(function()
    paw.ext.bundled_dir = bundled_dir
    for _, name in ipairs({ "absent_one", "absent_two" }) do
      paw.ext.unload(name, { force = true })
    end
  end)
  local from = #paw.ui.messages()
  paw.ext.use("absent_one")
  paw.ext.use("absent_two")
  local said = {}
  for i, m in ipairs(paw.ui.messages()) do
    if i > from then said[#said + 1] = m.text end
  end
  eq(
    table.concat(said, "\n"),
    "paw found no folder of bundled extensions next to the program, so none of them loads (`:extensions` lists them): set PAW_HOME to the folder that holds paw's extensions",
    "one message for both"
  )
  T.keys(":extensions<CR>")
  local screen = T.screen(200, 40)
  for _, name in ipairs({ "absent_one", "absent_two" }) do
    eq(screen:find(name .. "%s+FAILED: not found") ~= nil, true, name .. " is listed as failed:\n" .. screen)
  end
end)
