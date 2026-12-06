--- The instructions of the kernel thread for one `paw.lang.check` of a
--- small extension (extensions/comments/init.tl by default), with the
--- types of the runtime read from a cold start, and for a second check in
--- the same run. The count comes from the kernel's counter of the calling
--- thread (perf_event_open), so the load of the machine changes it little.
--- The count of the first check includes the read of the declarations.
---   tests/tools/run.sh --clean --no-plugins -l bench/profile/check.lua [file]
--- Prints one JSON line.
local paw = require("paw")
local ffi = require("ffi")
pcall(
  ffi.cdef,
  [[
long syscall(long number, ...);
long read(int fd, void *buf, unsigned long n);
]]
)

local attr = ffi.new("uint8_t[128]")
ffi.cast("uint32_t*", attr)[1] = 128
ffi.cast("uint64_t*", attr)[1] = 1
ffi.cast("uint64_t*", attr)[5] = bit.lshift(1, 5) + bit.lshift(1, 6)
local no = ffi.new("long", -1)
local fd = tonumber(ffi.C.syscall(298, attr, ffi.new("long", 0), no, no, ffi.new("long", 0)))
assert(fd >= 0, "perf_event_open failed: kernel.perf_event_paranoid must be 2 or less")
local buf = ffi.new("uint64_t[1]")
local function instructions()
  ffi.C.read(fd, buf, 8)
  return tonumber(buf[0])
end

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
