--- The instructions of the kernel thread for one `paw.lang.check` of a
--- small extension (extensions/comments/init.tl by default), with the
--- types of the runtime read from a cold start, and for a second check in
--- the same run. The count comes from the kernel's counter of the calling
--- thread (perf_event_open), so the load of the machine changes it little.
--- The count of the first check includes the read of the declarations.
---   tests/tools/run.sh --clean --no-plugins -l bench/profile/check.lua [file]
--- Prints one JSON line.
local paw = require("paw")
local instructions = dofile((debug.getinfo(1, "S").source:match("^@(.*/)") or "") .. "counter.lua")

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
