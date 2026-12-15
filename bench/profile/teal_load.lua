--- The first load of a changed user Teal file: the wall time of the
--- kernel's wait, and the instructions of the kernel thread and of the tool
--- process of the Teal compiler (`paw lang`) that it starts: `instructions`
--- counts both, `kernel` the kernel thread alone. Each run
--- changes the file, so each load misses the cache and starts one process.
---   tests/tools/run.sh --clean --no-plugins -l bench/profile/teal_load.lua [runs] [file]
--- Prints one JSON line for each run.
local paw = require("paw")
local instructions = loadfile("bench/profile/counter.lua")("children")
local own = loadfile("bench/profile/counter.lua")()

local runs = tonumber((...)) or 5
local source = paw.fs.read(select(2, ...) or "config/extensions/scale.tl")
local dir = os.getenv("XDG_CACHE_HOME") .. "/teal-load"
os.execute("mkdir -p '" .. dir .. "'")

for run = 1, runs do
  local file = string.format("%s/changed%d.tl", dir, run)
  local text = source .. "-- run " .. run .. " of " .. paw.api.env().pid .. "\n"
  local processes = paw.lang.stats.processes
  local count, kernel, started = instructions(), own(), paw.api.real_ms()
  local code, err = paw.lang.compile(file, text)
  local ms, used = paw.api.real_ms() - started, instructions() - count
  kernel = own() - kernel
  assert(code, err)
  print(
    string.format(
      '{"run":%d,"wall_ms":%.1f,"instructions":%d,"kernel":%d,"processes":%d}',
      run,
      ms,
      used,
      kernel,
      paw.lang.stats.processes - processes
    )
  )
end
paw.api.quit(0)
