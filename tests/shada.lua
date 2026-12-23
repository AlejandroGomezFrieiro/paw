-- Tests of what paw keeps across restarts (paw/shada.tl). Loaded by
-- tests/suite.lua with its helpers.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api
local cmdline = require("paw.views.cmdline")

local dir = T.scratch .. "/shada"
os.execute("rm -rf '" .. dir .. "' && mkdir -p '" .. dir .. "'")
local counter = 0

--- What a new start has in memory: nothing.
local function forget()
  paw.cmdline.history.set("cmdline", {})
  paw.cmdline.history.set("search", {})
  paw.keymap.search_text = nil
  for name in pairs(paw.keymap.registers) do
    paw.keymap.registers[name] = nil
  end
end

--- Keep the files in a folder of this test's own, as the program does when it
--- is not run with --clean; the state is back to the default afterwards.
--- The test starts as a new start does, with nothing in memory: not the
--- lines that an earlier test left in the histories.
local function keeping(fn)
  counter = counter + 1
  local file = string.format("%s/user-%d.json", dir, counter)
  paw.shada.use(file)
  forget()
  local ok, err = xpcall(fn, debug.traceback, file)
  paw.shada.use()
  paw.opt.shada = true
  if not ok then error(err, 0) end
end

local function here() return paw.cursor.index() .. "@" .. paw.cursor.beat end

test("shada: command and search history, and the search, come back after a restart", function()
  keeping(function()
    local t = T.three_clips()
    t:add_clip({ name = "riff", start = 16, length = 4 })
    keys(":set zoom<CR>")
    keys("gg0/riff<CR>")
    eq(here(), "1@16", "the search found it")
    paw.shada.write()
    forget()
    paw.shada.read()
    keys("gg0")
    keys(":<Up>")
    eq(cmdline.state().before, "set zoom", "<Up> gives the line of the last run")
    keys("<Esc>")
    keys("n")
    eq(here(), "1@16", "n finds the search of the last run")
    keys("/<Up>")
    eq(cmdline.state().before, "riff", "and the search history is there too")
    keys("<Esc>")
  end)
end)

test("shada: a register keeps its clip", function()
  keeping(function()
    local t = T.three_clips()
    keys('"ayic')
    paw.shada.write()
    forget()
    paw.shada.read()
    keys('w"ap')
    eq(T.layout(t), "a@0+4 b@4+4 a@8+4", '"ap puts the clip that was yanked')
  end)
end)

test("shada: a project gets its cursor back, and its marks come with the project", function()
  keeping(function()
    T.three_clips()
    local path = dir .. "/song"
    paw.project.save(path)
    paw.project.load(path)
    paw.flush()
    paw.ui.focus("arrange")
    keys("0wma")
    paw.project.save(path)
    keys("G$")
    local where = here()
    paw.project.new()
    paw.flush()
    eq(paw.marks.get("a"), nil, "another project has no mark")
    paw.project.load(path)
    paw.flush()
    eq(here(), where, "the cursor is where it was")
    keys("gg'a")
    eq(here(), "1@4", "'a goes to the mark")
  end)
end)

test("shada: a bad automatic mark in the file is left out and the others come back", function()
  T.fresh()
  paw.keymap.shada_set_project({
    auto = {
      song = {
        ["["] = { beat = 4 },
        ["?"] = { beat = 8 },
        ["]"] = { part = 1 },
        ["<"] = { beat = 2, part = 1.5 },
      },
      nest = { [">"] = { beat = 2 } },
      ["2.5"] = { ["^"] = { beat = 3 } },
    },
  })
  local names = {}
  for _, mark in ipairs(api.marks_auto()) do
    names[#names + 1] = mark.name .. "@" .. mark.beat
  end
  eq(table.concat(names, " "), "[@4", "only the mark with a good name and a beat")
end)

test("shada: the jump list comes with the project", function()
  keeping(function()
    T.three_clips()
    paw.add_part({ name = "U" })
    local path = dir .. "/jumps"
    paw.project.save(path)
    paw.project.load(path)
    paw.flush()
    paw.ui.focus("arrange")
    keys("wG0")
    paw.project.save(path)
    paw.project.new()
    paw.flush()
    eq(#paw.keymap.jumps("arrange"), 0, "another project has no jump")
    paw.project.load(path)
    paw.flush()
    keys("<C-o>")
    eq(here(), "1@4", "<C-o> goes back to where G jumped from")
  end)
end)

test("shada: a bad place of a jump list in the file is left out and the others come back", function()
  T.fresh()
  paw.keymap.shada_set_project({
    jumps = {
      arrange = { { beat = "x" }, { beat = 4, part = 1.5 }, { levels = { { kind = "nothing" } } }, {}, { beat = 2 } },
      mixer = 5,
      pianoroll = { a = { beat = 1 } },
    },
  })
  local beats = {}
  for _, place in ipairs(paw.keymap.jumps("arrange")) do
    beats[#beats + 1] = tostring(place.beat)
  end
  eq(
    { beats, #paw.keymap.jumps("mixer"), #paw.keymap.jumps("pianoroll") },
    { { "2" }, 0, 0 },
    "only the place with a good beat, and no list that is no list"
  )
end)

test("shada: a place on a part that is gone does not bring back its view", function()
  keeping(function()
    T.start()
    paw.open(dir .. "/thrown-away")
    paw.flush()
    keys("oi<CR><Esc>")
    eq(paw.ui.focused, "pianoroll", "paw stops in the piano roll")
    paw.shada.write()
    paw.ui.focus("arrange")
    keys("dd")
    paw.shada.read()
    eq(paw.ui.focused, "arrange", "the new project has no clip to go back to")
  end)
end)

test("shada: a project gets its cursor back after moves in time only", function()
  keeping(function()
    T.three_clips()
    local path = dir .. "/time-only"
    paw.project.save(path)
    paw.project.load(path)
    paw.flush()
    paw.ui.focus("arrange")
    keys("ww")
    local where = here()
    eq(where, "1@8", "w moved the cursor in time on the first part")
    paw.project.new()
    paw.flush()
    paw.project.load(path)
    paw.flush()
    eq(here(), where, "the cursor is where it was")
  end)
end)

test("shada: two writers keep the history of both", function()
  keeping(function(file)
    paw.cmdline.history.set("cmdline", { "mine" })
    paw.shada.write()
    -- Another paw writes its line in the meantime.
    local data = api.json_decode(io.open(file, "rb"):read("*a"))
    table.insert(data.histories.cmdline, { t = "theirs", time = os.time() + 5 })
    local out = io.open(file, "wb")
    out:write(api.json_encode(data))
    out:close()
    paw.cmdline.history.remember("cmdline", "later")
    paw.shada.write()
    local text = {}
    for _, row in ipairs(api.json_decode(io.open(file, "rb"):read("*a")).histories.cmdline) do
      text[#text + 1] = row.t
    end
    eq(table.concat(text, " "), "mine later theirs", "all three, by time")
    eq(table.concat(paw.cmdline.history.all().cmdline, " "), "mine later theirs", "and this paw has them")
  end)
end)

test("shada: --clean and shada = false read and write nothing", function()
  local file = api.env().state_dir .. "/shada.json"
  os.remove(file)
  paw.cmdline.history.set("cmdline", { "x" })
  paw.shada.write()
  eq(api.fs_exists(file), false, "under --clean there is no file")
  keeping(function(own)
    paw.opt.shada = false
    paw.shada.write()
    eq(api.fs_exists(own), false, "with shada = false there is no file")
    paw.opt.shada = true
    paw.shada.write()
    eq(api.fs_exists(own), true, "and with it there is")
    paw.opt.shada = false
    paw.cmdline.history.set("cmdline", {})
    paw.shada.read()
    eq(#paw.cmdline.history.all().cmdline, 0, "nothing is read when it is off")
  end)
end)
