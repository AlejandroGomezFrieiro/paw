--- The counter of instructions in user space of the thread that reads it, from
--- the kernel (perf_event_open), so that the load of the machine does not
--- change it. The other scripts of bench/profile load it, from the top of
--- the checkout:
---   local instructions = dofile("bench/profile/counter.lua")
--- and call `instructions()` for the count so far. layers.lua runs in the
--- folder of the project (drive.py), so it loads it from its own folder.
--- With the argument "children", the count also holds the work of each
--- thread and process that the thread starts after it, when they end:
---   local instructions = loadfile("bench/profile/counter.lua")("children")
local scope = ...
local ffi = require("ffi")
local bit = require("bit")
pcall(
  ffi.cdef,
  [[
long syscall(long number, ...);
long read(int fd, void *buf, unsigned long n);
]]
)

--- The number of the system call perf_event_open on each architecture.
local PERF_EVENT_OPEN = { x64 = 298, arm64 = 241 }

local number = PERF_EVENT_OPEN[jit.arch]
assert(number, "bench/profile/counter.lua: no number of perf_event_open for " .. jit.arch)

local attr = ffi.new("uint8_t[128]")
ffi.cast("uint32_t*", attr)[1] = 128
ffi.cast("uint64_t*", attr)[1] = 1
ffi.cast("uint64_t*", attr)[5] = bit.lshift(1, 5) + bit.lshift(1, 6) + (scope == "children" and bit.lshift(1, 1) or 0)
local no = ffi.new("long", -1)
local fd = tonumber(ffi.C.syscall(number, attr, ffi.new("long", 0), no, no, ffi.new("long", 0)))
assert(fd >= 0, "perf_event_open failed: kernel.perf_event_paranoid must be 2 or less")

local buf = ffi.new("uint64_t[1]")
return function()
  ffi.C.read(fd, buf, 8)
  return tonumber(buf[0])
end
