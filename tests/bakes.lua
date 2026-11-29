local T = ...
local test, eq = T.test, T.eq
local api = paw.api

--- A project folder with one clip of a tone of its own at `pitch`,
--- stretched by 1.5 and made, so that the bake cache keeps it. With
--- `changed`, the clip is stretched by 1.25 at the save, which is not made.
--- `before_save` may add to the project. Gives the folder.
local function stretched_project(name, pitch, changed, before_save)
  T.fresh()
  api.engine_restart({})
  paw.project.tempo = 120
  T.tone("source", 4, pitch)
  local file = T.render({ tail = 0, bits = 16 }).path
  T.fresh()
  paw.project.tempo = 120
  local clip = paw.add_part({ name = "audio" }):add_clip({ file = file, start = 0 })
  paw.stretch.set(clip.id, 1.5)
  T.advance_until(function() return not api.clip_get(clip.id).stretching end, "the stretch is made", 5000)
  if changed then paw.stretch.set(clip.id, 1.25) end
  if before_save then before_save() end
  local dir = T.scratch .. "/" .. name
  os.execute("mkdir -p '" .. dir .. "'")
  paw.project.save(dir)
  T.fresh()
  T.settle()
  eq(paw.bakes.list(), {}, "a new project keeps no bake")
  return dir
end

local function states()
  local out = {}
  for _, bake in ipairs(paw.bakes.list()) do
    out[#out + 1] = bake.state .. " " .. bake.why .. " " .. bake.what:gsub("render%d+", "source")
  end
  return out
end

test("opening a project starts no bake until the first edit, and :bakes says why it waits", function()
  local dir = stretched_project("held", 77, true)
  paw.project.load(dir)
  T.advance(1000)
  eq(states(), { "held background stretching source.wav" }, "the stretch is held after the open")
  local clip = paw.parts()[1]:clips()[1]
  eq(clip.preview, true, "the clip plays its rough preview, not an old version")
  T.keys("<Esc>:bakes<CR>")
  eq(
    T.screen():find("held  stretching render%d+%.wav: waits for the first edit, or :bakes run") ~= nil,
    true,
    ":bakes shows the held bake and why it waits"
  )
  T.keys("q")
  T.keys(":t1 mute<CR>")
  eq(paw.parts()[1].mute, true, "the first edit, by its keys")
  T.advance_until(
    function() return not api.clip_get(clip.id).stretching end,
    "the first edit lets the stretch start, and it is made",
    5000
  )
  eq(paw.bakes.list()[1].state, "ready", "the bake is made")
end)

test("an edit of the user in the same turn as the open lets the bakes start", function()
  local dir = stretched_project("same", 83, true)
  paw.project.load(dir)
  paw.parts()[1].name = "renamed"
  paw.flush()
  T.settle()
  eq(paw.bakes.list()[1].state ~= "held", true, "the edit is the user's, so the stretch may start")
end)

test("a held bake that the song plays starts at once", function()
  local dir = stretched_project("played", 78, true)
  paw.project.load(dir)
  T.settle()
  eq(states(), { "held background stretching source.wav" }, "held while the song is stopped")
  paw.transport.seek(0)
  paw.transport.play()
  T.after(paw.transport.stop)
  T.until_(function() return paw.bakes.list()[1].state ~= "held" end, "the song wants the stretch")
  eq(paw.bakes.list()[1].why, "playing", "it is wanted because the song plays it")
end)

test(":bakes run starts the held bakes and says how many, and :bakes says when nothing waits", function()
  local dir = stretched_project("run", 79, true)
  paw.project.load(dir)
  T.settle()
  T.keys("<Esc>:bakes run<CR>")
  eq(paw.ui.messages[#paw.ui.messages].text, "1 held bake start now", "the message counts them")
  T.advance_until(function() return paw.bakes.list()[1].state == "ready" end, "the stretch is made", 5000)
  T.keys(":bakes<CR>")
  eq(paw.ui.messages[#paw.ui.messages].text, "no bake runs or waits (1 bake made)", "nothing runs or waits")
  T.keys(":bakes run<CR>")
  eq(paw.ui.messages[#paw.ui.messages].text, "no bake waits for the first edit", "a second run has none")
  T.keys(":bakes now<CR>")
  eq(paw.ui.messages[#paw.ui.messages].text, "usage: bakes, bakes run or bakes retry", "a wrong word says the usage")
end)

test("a stretch that the cache keeps plays at once after the open, with no preview and no bake", function()
  local dir = stretched_project("kept", 80)
  paw.project.load(dir)
  T.until_(
    function() return paw.bakes.list()[1] and paw.bakes.list()[1].state == "ready" end,
    "the kept stretch is found"
  )
  local bake = paw.bakes.list()[1]
  eq({ bake.state, bake.kept, bake.stale }, { "ready", true, false }, "found kept in the cache, not made")
  local clip = api.clip_get(paw.parts()[1]:clips()[1].id)
  eq({ clip.preview, clip.stretching }, { nil, nil }, "the clip plays the kept stretch, not the preview")
end)

test("a stretch kept from other bytes of its file shows as stale and waits for the first edit", function()
  local dir = stretched_project("stale", 81)
  paw.project.load(dir)
  local file = paw.parts()[1]:clips()[1].file
  T.fresh()
  T.tone("other", 3, 60)
  local other = T.read_file(T.render({ tail = 0, bits = 16 }).path)
  T.fresh()
  local out = assert(io.open(file, "wb"))
  out:write(other)
  out:close()
  paw.project.load(dir)
  T.until_(function() return paw.bakes.list()[1] ~= nil end, "the new bytes of the file are hashed")
  T.settle()
  local bake = paw.bakes.list()[1]
  eq({ bake.state, bake.stale }, { "held", true }, "the kept stretch is stale, and the new one is held")
  local clip = paw.parts()[1]:clips()[1]
  eq({ api.clip_get(clip.id).stale, api.clip_get(clip.id).preview }, { true, true }, "the clip shows it")
  T.keys("<Esc>:bakes<CR>")
  eq(T.screen():find("stale, its file changed", 1, true) ~= nil, true, ":bakes says why it is stale")
  T.keys("q")
  paw.add_part({ name = "edit" })
  T.advance_until(function() return not api.clip_get(clip.id).stretching end, "the first edit makes it again", 5000)
  eq({ paw.bakes.list()[1].stale, api.clip_get(clip.id).stale }, { false, nil }, "made again, it is not stale")
end)

test("an edit that a handler makes as the project loads does not let the bakes start", function()
  local dir = stretched_project("fixed", 82, true)
  local id = paw.on("project.loaded", function() paw.parts()[1].name = "fixed" end)
  T.after(function() paw.off(id) end)
  paw.project.load(dir)
  T.settle()
  T.advance(1000)
  eq(paw.parts()[1].name, "fixed", "the handler fixed the project as it loaded")
  eq(states(), { "held background stretching source.wav" }, "the fix is not an edit of the user")
end)

test("a handler that settles as the project loads counts its fixes once, and the bakes stay held", function()
  local dir = stretched_project("nested", 86, true)
  local id = paw.on("project.loaded", function()
    paw.parts()[1].name = "fixed"
    api.settle()
    paw.parts()[1].name = "fixed again"
  end)
  T.after(function() paw.off(id) end)
  paw.project.load(dir)
  T.settle()
  T.advance(1000)
  eq(paw.parts()[1].name, "fixed again", "the handler fixed the project twice, with a turn between")
  eq(states(), { "held background stretching source.wav" }, "the fixes are not edits of the user")
end)

--- A kind of clip whose data gained `scenes` in its version 2: a project
--- saved with version 1 migrates as it opens.
local function film(version)
  return {
    version = version,
    serialize = function(data) return data end,
    deserialize = function(stored, from)
      if from < 2 and (version or 1) >= 2 then return { file = stored.file, scenes = 2 } end
      return stored
    end,
    create = function(args) return { file = args[1], scenes = 1 } end,
    compile = function(data)
      return { sound = { kind = "midi", notes = { { start = 0, length = 1, pitch = 60 } } }, length = data.scenes }
    end,
  }
end

test("a project opened and flushed at once, as a subproject opens, migrates its clips and holds its bakes", function()
  T.after(function() paw.kinds.remove("clip", "film") end)
  paw.kinds.define("clip", "film", film())
  local dir = stretched_project(
    "migrated",
    87,
    true,
    function() paw.clip_kinds.add(paw.add_part({ name = "Film" }), "film", { "a.mp4" }) end
  )
  paw.kinds.define("clip", "film", film(2))
  paw.loading.open(dir)
  paw.flush()
  local film_clip = paw.parts()[2]:clips()[1]
  eq(api.clip_custom(film_clip.id).version, 2, "the film clip migrated as the project opened")
  T.settle()
  T.advance(1000)
  eq(states(), { "held background stretching source.wav" }, "the migration is not an edit of the user")
end)

test("recovering a safety copy does not let the bakes start", function()
  local dir = stretched_project("recover", 84, true)
  paw.project.load(dir)
  local copy = T.scratch .. "/recover-copy.json"
  api.project_backup(copy, { path = dir .. "/project.toml", time = 1, pid = 999999999 })
  T.fresh()
  T.settle()
  api.project_recover(copy)
  T.settle()
  T.advance(1000)
  eq(states(), { "held background stretching source.wav" }, "a recovered copy opens as a project does")
end)

test("a project put aside and brought back keeps its open gate", function()
  local dir = stretched_project("shelved", 85, true)
  paw.project.load(dir)
  T.settle()
  eq(paw.bakes.run(), 1, "the held stretch may start")
  api.project_shelve()
  api.project_unshelve()
  eq(paw.bakes.list()[1].state, "waiting", "the gate is open again, so the stretch is not held")
end)

test("the key of a bake's job is the hash that the kernel gives the same job", function()
  local golden = "765f75d4e2cd73eb42a8b17026510ba6913b024dcec1d413eb5ca46ddaf7bc41"
  local job = {
    op = "stretch",
    version = 3,
    params = { warp = { 0, 1, 20, 3 }, pitch = 0, mode = "tonal", formants = false, edits = { { kind = "reverse" } } },
    inputs = { { hash = "b3:" .. string.rep("07", 32), stream = 0, from = 0, to = 960000, reverse = true } },
    output = { stream = "sound", rate = 48000 },
  }
  eq(paw.bakes.key(job), golden, "the golden key")
  job.params.mode = "percussive"
  eq(paw.bakes.key(job) ~= golden, true, "a new value of the job gives a new key")
  job.params.speed = 2
  T.fails(function() paw.bakes.key(job) end, "speed", "a value that the operation does not have fails")
  T.fails(
    function()
      paw.bakes.key({ op = "peaks", version = 1, params = { block = 256 }, inputs = {}, output = { stream = "smell" } })
    end,
    "smell",
    "an output that is no stream fails with a message"
  )
end)
