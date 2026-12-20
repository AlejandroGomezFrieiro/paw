-- Rules of the command line that the user guide found broken: `:e!` as in
-- Vim, a failure is one clear line and never a stack traceback, value
-- prompts, relative paths and `:cd`, `:set` on a list option.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local function start() return T.start({ read_errors = true }) end

local function no_trace(what)
  eq(T.message():find("traceback", 1, true), nil, what .. ": no stack traceback in " .. T.message())
  eq(T.message():find("\n", 1, true), nil, what .. ": one line: " .. T.message())
end

test("an unknown or failing Ex command says so in one line, never with a stack traceback", function()
  start()
  T.expect_error("^no command `nosuchcommand`")
  T.expect_error("^attempt to index local 't'")
  T.expect_error("^the clip is too short$")
  keys(":nosuchcommand<CR>")
  no_trace("an unknown command")
  eq(T.message():find("no command `nosuchcommand`", 1, true) ~= nil, true, "names it: " .. T.message())
  paw.command("test.broken", function()
    local t = nil
    return t.field
  end, { desc = "test" })
  keys(":test.broken<CR>")
  no_trace("a command that breaks")
  eq(T.message():find("attempt to index", 1, true) ~= nil, true, "says what went wrong: " .. T.message())
  eq(T.message():find("cmdline_rules.lua:", 1, true) ~= nil, true, "and where, at the end: " .. T.message())
  paw.command("test.refuses", function() error("the clip is too short", 2) end, { desc = "test" })
  keys(":test.refuses<CR>")
  eq(T.message(), "the clip is too short", "a reason given on purpose is the whole message")
  paw.commands.specs:remove("test.broken")
  paw.commands.specs:remove("test.refuses")
end)

test("command names complete as the commands are now: made, aliased or removed after the last completion", function()
  start()
  local function completed(line)
    local out = {}
    for _, c in ipairs(paw.commands.complete(line)) do
      out[#out + 1] = c.text
    end
    return table.concat(out, " ")
  end
  T.after(function()
    paw.commands.specs:remove("test.zzmade")
    paw.commands.specs:remove("test.zzalias")
  end)
  eq(completed("test.zz"), "", "none yet")
  paw.command("test.zzmade", function() end, { desc = "test" })
  eq(completed("test.zz"), "test.zzmade", "a command made since")
  paw.commands.alias("test.zzalias", "test.zzmade")
  eq(completed("test.zz"), "test.zzalias test.zzmade", "an alias, in the order of the names")
  paw.commands.specs:remove("test.zzmade")
  eq(completed("test.zz"), "test.zzalias", "a command removed is gone")
end)

test(":e! goes back to the saved project, and :cd takes a name relative to the folder now", function()
  start()
  local path = T.scratch .. "/edit-bang"
  paw.add_part({ name = "Kept" })
  keys(":w " .. path .. "<CR>")
  paw.add_part({ name = "Thrown away" })
  api.undo_checkpoint()
  keys(":e<CR>")
  eq(#paw.parts(), 2, ":e alone keeps unsaved work")
  local said = T.message()
  eq(said:find("unsaved work", 1, true) ~= nil, true, "says why: " .. said)
  for name in said:gmatch("`:([^`%s]+)") do
    eq(paw.commands.get(name) ~= nil, true, "the message names :" .. name .. ", which exists")
  end
  keys(":e!<CR>")
  no_trace(":e!")
  eq(#paw.parts(), 1, ":e! opens the saved project again")
  eq(paw.parts()[1].name, "Kept", "as it was saved")
  eq(api.project_get().modified, false, "with nothing unsaved")
  -- `:e! other` opens another project without asking.
  paw.add_part({ name = "Again" })
  api.undo_checkpoint()
  keys(":e! " .. path .. "<CR>")
  eq(#paw.parts(), 1, ":e! with a name opens it, the changes thrown away")
  start()
  keys(":e!<CR>")
  no_trace(":e! without a file")
  eq(T.message():find("no file yet", 1, true) ~= nil, true, "a project without a file says so: " .. T.message())
  -- A name after :cd is relative to the folder that :cd set.
  start()
  T.after(function() paw.files.cd(false) end)
  local song = T.scratch .. "/relative/song"
  local other = T.scratch .. "/relative/other"
  os.execute("mkdir -p '" .. song .. "' '" .. other .. "'")
  keys(":cd " .. other .. "<CR>")
  keys(":cd ../song<CR>")
  eq(paw.files.here(), song, ":cd takes a name relative to the folder now")
  keys(":cd -<CR>")
  keys(":cd nosuchfolder<CR>")
  eq(paw.files.here(), other, "a folder that is not there changes nothing")
  eq(T.message():find("not a folder", 1, true) ~= nil, true, "and says so: " .. T.message())
end)

test(":set sets a list option: a,b, += and -=, and shows it as a list", function()
  start()
  paw.option.define("test_plugins", {})
  T.after(function() paw.opt.test_plugins = {} end)
  for _, row in ipairs({
    { "=Surge,Vital", "Surge|Vital", "test_plugins = Surge,Vital", "a list with commas, shown as a list" },
    { "+=Dexed", "Surge|Vital|Dexed", nil, "+= adds" },
    { "-=Surge", "Vital|Dexed", nil, "-= takes away" },
    { "?", "Vital|Dexed", "test_plugins = Vital,Dexed", "? shows it" },
    { "=Dexed", "Dexed", nil, "one item is a list of one" },
    { "=", "", nil, "nothing is an empty list" },
  }) do
    keys(":set test_plugins" .. row[1] .. "<CR>")
    eq(table.concat(paw.opt.test_plugins, "|"), row[2], row[4])
    if row[3] then eq(T.message(), row[3], row[4]) end
  end
  local was = paw.opt.roll_context
  T.after(function() paw.opt.roll_context = was end)
  keys(":set roll_context=3,5<CR>")
  eq(paw.inspect(paw.opt.roll_context), paw.inspect({ 3, 5 }), "numbers in a list are numbers")
  keys(":set roll_context=group<CR>")
  eq(paw.opt.roll_context, "group", "and a word is still a word")
  keys(":set zoom+=2<CR>")
  eq(
    T.message():find("not a list option", 1, true) ~= nil,
    true,
    "+= on an option that is no list says so: " .. T.message()
  )
end)

test(
  ":set sets and shows an option that an extension defined with no default, and refuses a value of another type",
  function()
    start()
    T.fails(
      function() paw.option.define("test_untyped", nil) end,
      "test_untyped has no default, so its spec needs a type",
      "no default and no type"
    )
    paw.option.define("test_arp_step", nil, { type = "number", min = 0 })
    T.after(function() paw.opt.test_arp_step = nil end)
    keys(":set test_arp_step=0.25<CR>")
    eq(paw.opt.test_arp_step, 0.25, "set")
    eq(T.message(), "test_arp_step = 0.25", "and said")
    keys(":set test_arp_step=banana<CR>")
    eq(paw.opt.test_arp_step, 0.25, "a word is refused")
    eq(T.message(), 'test_arp_step takes a number from 0 up, not "banana"', "and said")
  end
)

test(":set on a true or false option and on a number, as in Vim, and an unknown option is an error", function()
  start()
  local follow, zoom = paw.opt.follow, paw.opt.zoom
  T.after(function()
    paw.opt.follow, paw.opt.zoom = follow, zoom
  end)
  local shown = "zoom = " .. tostring(zoom)
  for _, row in ipairs({
    { "nofollow", false, "follow = false", "no sets it false, and says so" },
    { "follow", true, nil, "the name alone sets it true" },
    { "follow!", false, nil, "! flips it" },
    { "invfollow", true, nil, "inv flips it" },
    { "follow?", true, "follow = true", "? shows it and does not set it" },
    { "nozoom", true, "zoom is not a true/false option", "no on a number" },
    { "zoom", true, shown, "a number's name alone shows it" },
    { "zoom?", true, shown, "? shows a number" },
    { "master?", true, "E518: Unknown option: master", "an unknown option" },
    { "nosuch 3", true, "E518: Unknown option: nosuch", "to set one is the same error" },
  }) do
    keys(":set " .. row[1] .. "<CR>")
    eq(paw.opt.follow, row[2], ":set " .. row[1] .. ": " .. row[4])
    if row[3] then eq(T.last_message(), row[3], ":set " .. row[1] .. ": " .. row[4]) end
  end
  eq(paw.ui.messages()[#paw.ui.messages()].level, "error", "the unknown option is an error")
end)

test(":example opens an example or a practice project that comes with paw, with completion", function()
  start()
  local names = {}
  for _, c in ipairs(paw.commands.complete("example ")) do
    names[#names + 1] = c.text or c
  end
  local all = table.concat(names, " ")
  eq(all:find("demo-song", 1, true) ~= nil, true, "the names complete: " .. all)
  eq(all:find("make-music/2-midi-keyboard", 1, true) ~= nil, true, "the practice projects too: " .. all)
  keys(":example make-music/1-first-song<CR>")
  eq(#paw.parts() > 0, true, ":example make-music/1-first-song opens it")
  eq(paw.project.path, nil, "with no file of its own")
  eq(
    T.message():find("opened the example make-music/1-first-song", 1, true) ~= nil,
    true,
    "it says so: " .. T.message()
  )
  keys("u")
  eq(#paw.parts() > 0, true, "u does not take the example apart")
  keys(":example 3-guitar<CR>")
  eq(paw.part("Lead"), nil, "the example is unsaved work: another does not replace it")
  keys(":example! 3-guitar<CR>")
  eq(paw.part("Lead") ~= nil, true, ":example! opens the other one, a part of its name enough")
  keys(":example<CR>")
  eq(T.message():find("which example?", 1, true) ~= nil, true, "alone, it lists them: " .. T.message())
end)

test("a file name completes from the start typed, a hidden file only after a dot", function()
  start()
  local dir = T.scratch .. "/complete-files"
  os.execute("mkdir -p '" .. dir .. "/Songs'")
  for _, name in ipairs({ "Song.wav", "solo.mid", "Take.wav", ".hidden.wav" }) do
    T.write_file(dir .. "/" .. name, "")
  end
  os.execute("cd '" .. dir .. "' && ln -s Songs linked && ln -s Take.wav linkfile.wav && ln -s nowhere linkbroken.wav")
  local rows = {
    { typed = "so", want = "Song.wav Songs/ solo.mid" },
    { typed = "", want = "Song.wav Songs/ Take.wav linkbroken.wav linked/ linkfile.wav solo.mid" },
    { typed = ".h", want = ".hidden.wav" },
    { typed = "x", want = "" },
    { typed = "link", want = "linkbroken.wav linked/ linkfile.wav" },
  }
  for _, row in ipairs(rows) do
    local names = {}
    for _, c in ipairs(paw.commands.complete("e " .. dir .. "/" .. row.typed)) do
      names[#names + 1] = c.text:match("[^/]+/?$")
    end
    table.sort(names)
    eq(table.concat(names, " "), row.want, "the files for " .. row.typed)
  end
end)

local function listed()
  local names = {}
  for _, match in ipairs(api.cmdline_state().matches or {}) do
    names[#names + 1] = match.text
  end
  return table.concat(names, " ")
end

test(
  "a path typed key by key in the : line lists what the typed name starts, also for a file made while the line is open",
  function()
    start()
    local dir = T.scratch .. "/typed-path"
    os.execute("mkdir -p '" .. dir .. "/Songs'")
    T.write_file(dir .. "/Songs/solo.mid", "")
    T.after(function() paw.files.cd(false) end)
    paw.files.cd(dir)
    keys(":e Songs/so")
    eq(listed(), "e Songs/solo.mid", "the list has the file")
    T.write_file(dir .. "/Songs/solo2.mid", "")
    keys("l")
    eq(listed(), "e Songs/solo.mid e Songs/solo2.mid", "a file made while the line is open is listed")
    keys("o2")
    eq(listed(), "e Songs/solo2.mid", "a longer name keeps what it starts")
    keys("<BS><BS>")
    eq(listed(), "e Songs/solo.mid e Songs/solo2.mid", "a shorter name lists again what it starts")
    keys("<Esc>")
    eq(api.cmdline_state(), nil, "Esc closes the prompt")
    T.settle()
    T.advance(1000)
    eq(api.cmdline_state(), nil, "and nothing opens the list again")
  end
)

test("a key typed in the : line asks for no whole frame, unless a range is on the views", function()
  start()
  paw.add_part({ name = "Lead" })
  keys(":")
  local function whole() return api.ui_redraws() - api.ui_line_redraws() end
  local before = whole()
  keys("he")
  eq(whole(), before, "the letters of a command name draw the line and the list only")
  eq(require("paw.views.cmdline").state().before, "he", "and the line has them")
  keys("<BS><BS>1,")
  keys("3")
  eq(whole() > before, true, "a range on the views is a whole frame")
  keys("<Esc>")
end)

test("typing a path in a folder of 10000 entries allocates under 4 MiB of Lua heap for each key", function()
  start()
  local dir = T.scratch .. "/ten-thousand"
  os.execute("mkdir -p '" .. dir .. "'")
  local names = {}
  for i = 1, 10000 do
    names[i] = string.format("take-%05d.wav", i)
  end
  T.write_file(dir .. "/files.txt", table.concat(names, "\n"))
  os.execute("cd '" .. dir .. "' && xargs touch < files.txt && rm files.txt")
  local collector = require("paw.collector")
  keys(":e " .. dir)
  for _, key in ipairs({ "/", "t", "a", "k", "e", "-", "0", "0", "9" }) do
    local kb = collector.measure(function() keys(key) end)
    eq(kb < 4096, true, string.format("key %s allocated %.0f kB", key, kb))
  end
  local first_ten = {}
  for i = 900, 909 do
    first_ten[#first_ten + 1] = string.format("e %s/take-%05d.wav", dir, i)
  end
  eq(listed(), table.concat(first_ten, " "), "the list starts with the first of the 100 names that start with take-009")
  keys("<Tab>")
  eq(api.cmdline_text(), "e " .. dir .. "/take-00900.wav", "Tab reaches the first of them")
  keys("<Esc>")
end)

test("a command that names a path completer that does not exist is refused with the names that do", function()
  start()
  for _, name in ipairs({ "openabel", "", "Files" }) do
    T.fails(
      function()
        paw.command("test.paths", function() end, { paths = name })
      end,
      'paths = "'
        .. name
        .. '" is not a path completer %(files, audio_files, importable, exportable, projects, dirs, openable%)',
      "paths = " .. name
    )
    eq(paw.commands.get("test.paths"), nil, "and the command is not made")
  end
end)

test("a prompt with text comes with the text selected, so that typing replaces it", function()
  T.start({ reset = T.restore_layout })
  local got
  paw.ui.input({ prompt = "Name: ", text = "Part 1" }, function(text) got = text end)
  eq(require("paw.views.cmdline").state().selected, true, "selected")
  paw.keymap.feed("Lead<CR>")
  eq(got, "Lead", "typing replaced it")
  paw.ui.input({ prompt = "Name: ", text = "Part 1" }, function(text) got = text end)
  paw.keymap.feed("<CR>")
  eq(got, "Part 1", "Enter keeps it")
  paw.ui.input({ prompt = "Name: ", text = "Part 1" }, function(text) got = text end)
  paw.keymap.feed("<Right>s<CR>")
  eq(got, "Part 1s", "a motion key takes the selection off, and typing adds")
  paw.ui.input({ prompt = "Name: ", text = "Part 1" }, function(text) got = text end)
  paw.keymap.feed("<C-u>x<CR>")
  eq(got, "x", "Ctrl-u clears it")
  paw.ui.input({ prompt = "Name: ", text = "Part 1" }, function(text) got = text end)
  paw.keymap.feed("<BS>y<CR>")
  eq(got, "y", "backspace clears it")
  paw.ui.input({ prompt = ":", text = "set " }, function(text) got = text end)
  paw.keymap.feed("zoom<CR>")
  eq(got, "set zoom", "the command line's text is not selected")
end)

test("`grn` asks for the name with the old one selected", function()
  T.start({ reset = T.restore_layout })
  paw.add_part({ name = "Part 1" })
  paw.keymap.feed("grn")
  paw.keymap.feed("Lead<CR>")
  eq(paw.parts()[1].name, "Lead", "the name was replaced")
end)
