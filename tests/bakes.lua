local T = ...
local test, eq = T.test, T.eq
local api = paw.api

--- A saved project with one clip stretched by 1.5, of a tone of its own
--- at `pitch`, whose stretch is made. Gives the path of the project.
local function stretched_project(name, pitch)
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
  local path = T.scratch .. "/" .. name .. ".json"
  paw.project.save(path)
  T.fresh()
  T.settle()
  eq(paw.bakes.list(), {}, "a new project keeps no bake")
  return path
end

local function states()
  local out = {}
  for _, bake in ipairs(paw.bakes.list()) do
    out[#out + 1] = bake.state .. " " .. bake.why .. " " .. bake.what:gsub("render%d+", "source")
  end
  return out
end

test("opening a project starts no bake until the first edit, and :bakes says why it waits", function()
  local path = stretched_project("held", 77)
  paw.project.load(path)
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
  paw.add_part({ name = "edit" })
  T.advance_until(
    function() return not api.clip_get(clip.id).stretching end,
    "the first edit lets the stretch start, and it is made",
    5000
  )
  eq(states(), { "ready playing stretching source.wav" }, "the bake is made, as the clip after the cursor")
end)

test("a held bake that the song plays starts at once", function()
  local path = stretched_project("played", 78)
  paw.project.load(path)
  T.settle()
  eq(states(), { "held background stretching source.wav" }, "held while the song is stopped")
  paw.transport.seek(0)
  paw.transport.play()
  T.after(paw.transport.stop)
  T.until_(function() return paw.bakes.list()[1].state ~= "held" end, "the song wants the stretch")
  eq(paw.bakes.list()[1].why, "playing", "it is wanted because the song plays it")
end)

test(":bakes run starts the held bakes and says how many, and :bakes says when nothing waits", function()
  local path = stretched_project("run", 79)
  paw.project.load(path)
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

test("the key of a bake's job is the hash that the kernel gives the same job", function()
  local job = {
    op = "stretch",
    version = 3,
    params = { warp = { { 0, 0 }, { 20, 30.5 } }, mode = "tonal", formants = false },
    inputs = { { hash = "b3:" .. string.rep("07", 32), stream = 0, from = 0, to = 960000, reverse = true } },
    output = { stream = "sound", rate = 48000 },
  }
  eq(paw.bakes.key(job), "5b857ed715d64e01e00bd80b88e59ddfadeb410d0461c27a7fe100e137503a52", "the golden key")
  job.params.mode = "percussive"
  eq(
    paw.bakes.key(job) ~= "5b857ed715d64e01e00bd80b88e59ddfadeb410d0461c27a7fe100e137503a52",
    true,
    "a new value of the job gives a new key"
  )
  T.fails(
    function() paw.bakes.key({ op = "stretch", version = 1, params = {}, inputs = {}, output = { stream = "smell" } }) end,
    "smell",
    "an output that is no stream fails with a message"
  )
end)
