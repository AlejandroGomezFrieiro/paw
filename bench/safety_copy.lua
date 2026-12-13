--- The cost of a safety copy on the turn of a key, on a large project.
---   paw --clean --no-plugins -l bench/safety_copy.lua [parts=200] [keys=300] [reps=5]
---
--- It makes a project of `parts` parts, each with clips of notes, and
--- measures these on the wall clock, in milliseconds:
---
---   sync_copy      `paw.api.project_backup`: the copy as the timer wrote it
---                  before, on the turn. A key that comes then waits for all of it.
---   queued_capture `paw.api.project_backup_queue`: the capture that the turn
---                  does now. A job encodes and writes the copy.
---   queued_plugins the part of the capture that the plugins take.
---   nav_idle, nav_copying     a turn of `j`, with no copy, and with a copy
---                             in flight on its job
---   edit_idle, edit_copying   a turn of `+` on a clip, the same way
---
--- Each prints its p50, p95 and max over the repetitions. The copies go to
--- a folder under the state folder of the run.
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local args = { parts = 200, keys = 300, reps = 5 }
for _, arg in ipairs({ ... }) do
  local key, value = arg:match("^(%w+)=(%d+)$")
  if key then args[key] = tonumber(value) end
end

local function project()
  for p = 1, args.parts do
    local part = api.part_add({ name = "Part " .. p })
    for c = 0, 7 do
      local notes = {}
      for n = 0, 31 do
        notes[#notes + 1] = { pitch = 48 + (n * 7) % 24, start = n * 0.25, length = 0.25, velocity = 90 }
      end
      api.clip_add(part, { start = c * 8, length = 8, notes = notes })
    end
  end
  paw.flush()
  api.undo_checkpoint()
end

local dir = api.env().state_dir .. "/bench-recovery"
local file = dir .. "/bench-copy.json"
local sync_file = dir .. "/bench-sync.json"
local note = { name = "bench", time = 0 }

local function timed(fn)
  local t = api.real_ms()
  fn()
  return api.real_ms() - t
end

local function key_turn(keys)
  return timed(function()
    paw.keymap.feed(keys)
    paw.flush()
    api.undo_checkpoint()
  end)
end

local function report(name, list)
  local s = B.stats(list)
  local sorted = {}
  for i, v in ipairs(list) do
    sorted[i] = v
  end
  table.sort(sorted)
  local p95 = sorted[math.max(1, math.ceil(0.95 * #sorted))] or 0
  print(
    string.format(
      '{"bench":"safety_copy","case":"%s","n":%d,"p50":%.3f,"p95":%.3f,"max":%.3f}',
      name,
      s.n,
      s.p50,
      p95,
      s.max
    )
  )
end

project()
paw.keymap.feed("<Esc><Esc>")
paw.flush()

local sync, capture, plugins = {}, {}, {}
for _ = 1, args.reps do
  sync[#sync + 1] = timed(function() api.project_backup(sync_file, note) end)
  local queued = api.project_backup_queue(file, note)
  assert(queued.queued, "the copy was not queued")
  capture[#capture + 1] = queued.capture_ms
  plugins[#plugins + 1] = queued.plugins_ms
  api.project_backup_wait()
end
report("sync_copy", sync)
report("queued_capture", capture)
report("queued_plugins", plugins)

local function keys_with(keys, copying)
  local list = {}
  for i = 1, args.keys do
    if copying then
      api.project_backup_wait()
      api.project_backup_queue(file, note)
    end
    list[i] = key_turn(i % 2 == 0 and keys[1] or keys[2])
  end
  api.project_backup_wait()
  return list
end

report("nav_idle", keys_with({ "j", "k" }, false))
report("nav_copying", keys_with({ "j", "k" }, true))
local edits = api.project_get("edits")
report("edit_idle", keys_with({ "+", "-" }, false))
report("edit_copying", keys_with({ "+", "-" }, true))
print(string.format('{"bench":"safety_copy","case":"edits","n":%d}', api.project_get("edits") - edits))
api.project_backup_forget()
os.remove(sync_file)
