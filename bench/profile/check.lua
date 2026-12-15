--- The instructions of the kernel thread for one `paw.lang.check` of a
--- small extension (extensions/comments/init.tl by default), with the
--- types of the runtime read from a cold start, and for a second check in
--- the same run. The count comes from the kernel's counter of the calling
--- thread (perf_event_open), so the load of the machine changes it little.
--- The check runs in the tool process of the Teal compiler (`paw lang`),
--- so the count is the work of the kernel thread only: the request, the
--- start of the process and the wait. bench/profile/teal_load.lua counts
--- the tool process.
---   tests/tools/run.sh --clean --no-plugins -l bench/profile/check.lua [file]
--- Prints one JSON line.
local paw = require("paw")
local instructions = dofile("bench/profile/counter.lua")

local file = ... or "extensions/comments/init.tl"
local function measure()
  local before = instructions()
  local problems = paw.lang.check({ file })
  return instructions() - before, #problems
end

local first, problems = measure()
local second = measure()
print(string.format('{"file":"%s","first":%d,"second":%d,"problems":%d}', file, first, second, problems))
paw.api.quit(0)
