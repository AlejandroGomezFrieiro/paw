--- The cost of the Lua collector on a project: the instructions of one
--- whole cycle and of its largest step (the atomic step and the start of
--- the sweep), and, for each key of a list, the instructions of the kernel
--- thread (the key, the end of its turn, a whole frame and the steps of the
--- collector that they pay) and the heap after it. `whole_M` counts the
--- whole run: the keys, then the idle job `collector` to its end, then one
--- full cycle, so that each way to run the collector pays for all of its
--- garbage. The count comes from the kernel's counter of the calling
--- thread (perf_event_open), so the load of the machine changes it little.
--- Timers on the wall clock still fire in different keys from run to run:
--- runs differ by up to 10 %, so compare three runs or more.
---   tests/tools/run.sh --clean --no-plugins -l bench/profile/gc.lua <project> [rounds] [pause]
--- `pause` (200, LuaJIT's own) sets `collectgarbage("setpause")` for the
--- run. Prints one JSON line.
local paw = require("paw")
local api = paw.api
local ffi = require("ffi")
pcall(
  ffi.cdef,
  [[
long syscall(long number, ...);
long read(int fd, void *buf, unsigned long n);
]]
)

local function open_counter()
  local attr = ffi.new("uint8_t[128]")
  ffi.cast("uint32_t*", attr)[1] = 128
  ffi.cast("uint64_t*", attr)[1] = 1
  ffi.cast("uint64_t*", attr)[5] = bit.lshift(1, 5) + bit.lshift(1, 6)
  local no = ffi.new("long", -1)
  local fd = tonumber(ffi.C.syscall(298, attr, ffi.new("long", 0), no, no, ffi.new("long", 0)))
  assert(fd >= 0, "perf_event_open failed: kernel.perf_event_paranoid must be 2 or less")
  return fd
end
local fd = open_counter()
local buf = ffi.new("uint64_t[1]")
local function instructions()
  ffi.C.read(fd, buf, 8)
  return tonumber(buf[0])
end

local dir, rounds, pause = ...
assert(dir, "usage: gc.lua <project> [rounds] [pause]")
rounds = tonumber(rounds) or 4
pause = tonumber(pause) or 200
collectgarbage("setpause", pause)
local collector = require("paw.collector")
local W, H = 187, 56

paw.open(dir)
paw.flush()
api.ui_snapshot(W, H)
for _ = 1, 20 do
  paw.keymap.feed("j")
  api.step()
  api.ui_snapshot(W, H)
end
collectgarbage("collect")
local live_kb = collectgarbage("count")

--- One whole cycle from a heap with the garbage of `keys` moves: its
--- instructions, its largest step and its steps.
local function cycle(keys)
  local heap, steps, largest, total = 0, 0, 0, 0
  collector.measure(function()
    for _ = 1, keys do
      paw.keymap.feed("j")
      api.ui_snapshot(W, H)
    end
    heap = collectgarbage("count")
    repeat
      local i0 = instructions()
      local done = collectgarbage("step", 0)
      local spent = instructions() - i0
      steps, total = steps + 1, total + spent
      if spent > largest then largest = spent end
    until done
  end)
  return { heap = heap, total = total, largest = largest, steps = steps }
end
local small, large = cycle(5), cycle(40)

local keys = { "j", "j", "k", "w", "b", "l", "h", "G", "gg", "\4", "\21", "+", "-", "x", "u", "j", "k" }
local per_key = {}
local max_heap = 0
for _ = 1, rounds do
  for _, key in ipairs(keys) do
    local i0 = instructions()
    paw.keymap.feed(key)
    api.step()
    api.ui_snapshot(W, H)
    per_key[#per_key + 1] = instructions() - i0
    max_heap = math.max(max_heap, collectgarbage("count"))
  end
end
local d0, turns = instructions(), 0
while require("paw.slices").job("collector") and turns < 100000 do
  api.step()
  turns = turns + 1
end
local drain = instructions() - d0
local f0 = instructions()
collectgarbage("collect")
local final = instructions() - f0
table.sort(per_key)
local sum = 0
for _, v in ipairs(per_key) do
  sum = sum + v
end

print(
  string.format(
    '{"pause":%d,"live_kb":%d,"cycle_M":%.1f,"largest_step_M":%.2f,"cycle_heap_kb":%d,'
      .. '"cycle40_M":%.1f,"largest_step40_M":%.2f,"cycle40_heap_kb":%d,'
      .. '"keys":%d,"key_p50_M":%.1f,"key_p95_M":%.1f,"key_max_M":%.1f,"keys_M":%.0f,"whole_M":%.0f,"max_heap_kb":%d}',
    pause,
    live_kb,
    small.total / 1e6,
    small.largest / 1e6,
    small.heap,
    large.total / 1e6,
    large.largest / 1e6,
    large.heap,
    #per_key,
    per_key[math.ceil(#per_key / 2)] / 1e6,
    per_key[math.ceil(#per_key * 0.95)] / 1e6,
    per_key[#per_key] / 1e6,
    sum / 1e6,
    (sum + drain + final) / 1e6,
    max_heap
  )
)
api.quit(0)
