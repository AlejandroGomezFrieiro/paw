--- The work of an idle paw and of a song that plays, counted on the
--- manual clock, so the load of the machine changes no number.
---   tests/tools/run.sh --clean --no-plugins --clock manual --audio step -l bench/idle.lua [seconds]
--- For each setup, it lets `seconds` (default 60) of the clock pass and
--- prints one JSON line: the Lua timers that fired, the scenes that were
--- drawn for a frontend, the messages and bytes that a frontend got, and
--- the frames of the terminal.
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local seconds = tonumber((...)) or 60
local CLIENT = 77

local counts = { fires = 0, scenes = 0, pushes = 0, bytes = 0 }

local timer_start = api.timer_start
api.timer_start = function(ms, repeat_, fn, idle)
  return timer_start(ms, repeat_, function(...)
    counts.fires = counts.fires + 1
    return fn(...)
  end, idle)
end

api.rpc_push = function(client, _, payload)
  if client == CLIENT then
    counts.pushes = counts.pushes + 1
    counts.bytes = counts.bytes + #api.json_encode(payload or {})
  end
  return true
end

local render_scene = paw.ui.render_scene
paw.ui.render_scene = function(...)
  counts.scenes = counts.scenes + 1
  return render_scene(...)
end

for i = 1, 8 do
  local id = api.part_add({ name = "Part " .. i })
  api.device_add(id, "synth", { params = { wave = 1 } })
  for c = 0, 3 do
    api.clip_add(id, { start = c * 4, length = 4, notes = B.bar_notes(0, i) })
  end
end
api.undo_checkpoint()
paw.flush()
paw.cursor.set_part(api.part_list()[1])

local function watch()
  paw.remote.methods["frontend.watch"](CLIENT, { seat = "instance", interval = 33 })
  paw.remote.methods["scene.watch"](CLIENT, { cell = { 8, 16 }, live = true })
  paw.remote.methods["scene.area"](CLIENT, "1", 1200, 700)
  require("paw.seats").enter(0)
end

local function unwatch()
  paw.remote.methods["scene.unwatch"](CLIENT)
  paw.remote.methods["frontend.unwatch"](CLIENT)
  require("paw.seats").enter(0)
end

local function run(name, setup, teardown)
  setup()
  api.wait(5000)
  api.settle()
  for k in pairs(counts) do
    counts[k] = 0
  end
  local frames = api.ui_frames()
  api.wait(seconds * 1000)
  api.settle()
  local after = api.ui_frames()
  B.emit({
    bench = "idle",
    setup = name,
    seconds = seconds,
    timer_fires = counts.fires,
    scenes = counts.scenes,
    pushes = counts.pushes,
    push_bytes = counts.bytes,
    frames = after.full + after.live - frames.full - frames.live,
    waiting_ms = api.pending().next_ms,
  })
  teardown()
end

local function nothing() end
local function play() paw.transport.play() end
local function stop() paw.transport.stop() end

run("arrange", nothing, nothing)
run("autosave 60", function() paw.opt.autosave = 60 end, function() paw.opt.autosave = 0 end)
run("frontend watches", watch, unwatch)
run("devices shown", function() paw.commands.exec("e devices") end, function() paw.commands.exec("e arrange") end)
run("files_hear on", function() paw.opt.files_hear = true end, function() paw.opt.files_hear = false end)
run("song plays", play, stop)
run("song plays, devices shown", function()
  paw.commands.exec("e devices")
  play()
end, function()
  stop()
  paw.commands.exec("e arrange")
end)
run("song plays, frontend watches", function()
  watch()
  play()
end, function()
  stop()
  unwatch()
end)
paw.quit(true)
