--- The instructions of the kernel thread in each part of a live frame while
--- the song plays: the instructions in user space that the thread ran in
--- `render_live`, in the timers and in the end of the turn, and in each call
--- of `paw.api` made there. The count comes from the kernel's counter
--- (perf_event_open on the calling thread), so the load of the machine does
--- not change it.
---   bench/profile/run.sh play --setup "dofile('bench/profile/live.lua')"
--- It writes the global `PAW_LIVE_OUT`, or the variable of that name (default
--- `$TMPDIR/live.txt`), every 300 frames:
--- per frame, the instructions and the calls of the groups and the 25
--- `paw.api` functions that cost the most. The first frames after the start
--- draw the screen whole, so give the run 30 s or more.
local ffi = require("ffi")
ffi.cdef([[
long syscall(long number, ...);
long read(int fd, void *buf, unsigned long n);
]])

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
local function now()
  ffi.C.read(fd, buf, 8)
  return tonumber(buf[0])
end

local acc, cnt = {}, {}
local function add(key, since)
  acc[key] = (acc[key] or 0) + now() - since
  cnt[key] = (cnt[key] or 0) + 1
end

local api = paw.api
for name, fn in pairs(api) do
  if type(fn) == "function" then
    local key = "api." .. name
    api[name] = function(...)
      local t0 = now()
      local a, b, c, d = fn(...)
      add(key, t0)
      return a, b, c, d
    end
  end
end

local kernel = paw._kernel
local frames = 0
for _, name in ipairs({ "close_turn", "timer", "render_live" }) do
  local fn = kernel[name]
  kernel[name] = function(...)
    local t0 = now()
    local r = fn(...)
    add("kernel." .. name, t0)
    return r
  end
end

local out = rawget(_G, "PAW_LIVE_OUT") or os.getenv("PAW_LIVE_OUT") or ((os.getenv("TMPDIR") or "/tmp") .. "/live.txt")
local render_live = kernel.render_live
kernel.render_live = function(...)
  frames = frames + 1
  if frames % 300 == 0 then
    local names = {}
    for k in pairs(acc) do
      names[#names + 1] = k
    end
    table.sort(names, function(a, b) return acc[a] > acc[b] end)
    local f = io.open(out, "w")
    f:write("frames ", frames, "\n")
    local shown = 0
    for _, k in ipairs(names) do
      if k:sub(1, 7) == "kernel." or shown < 25 then
        f:write(
          string.format("%-28s calls/frame=%6.2f instructions/frame=%9.0f\n", k, cnt[k] / frames, acc[k] / frames)
        )
        shown = shown + (k:sub(1, 7) == "kernel." and 0 or 1)
      end
    end
    f:close()
  end
  return render_live(...)
end
