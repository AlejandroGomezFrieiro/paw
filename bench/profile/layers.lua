--- The work of the kernel thread by layer: for each bucket, the instructions
--- in user space and the kB of Lua that it uses itself (not in the buckets
--- that it calls), and its calls. The count comes from the kernel's counter
--- of the calling thread (perf_event_open), so the load of the machine does
--- not change it.
---
---   bench/profile/run.sh layers --setup "dofile('bench/profile/layers.lua')"
---
--- The buckets:
---   key       the Lua of `paw._kernel.key` that is not in a bucket below
---   dispatch  `paw.keymap.dispatch`: the lookup of the map, the counts, the modes
---   action    what a map runs (`paw.limit.named`, `paw.commands.exec`)
---   screen    `paw._kernel.render` outside the views: the tabs, the windows, the floats
---   view:<v>  the `render` of each view (the status line is a view)
---   cells     the methods of `paw.ui.Buf` that write cells: text, fill, keep, put_kept, ...
---   api:<f>   each function of `paw.api` (the model, the grid, the screen)
---   mod:<m>   the functions of the modules that the arrange view calls each frame
---   turn      `paw._kernel.close_turn`: the events, the hooks, the scenes
---   live      `paw._kernel.render_live`: a frame of what moves
---   timer     `paw._kernel.timer`
---   kernel    the thread outside each Lua callback: the turn in Rust, the
---             sync, the copy of the grid for the terminal
---
--- `__layers_start(stop_gc)` starts a count (with the collector stopped when
--- `stop_gc`), `__layers_stop()` ends it and gives the buckets as text. Each
--- probe costs a few hundred instructions: `__layers_cost()` gives the cost
--- of one wrapped call, to take away `calls * cost` from a total.
local ffi = require("ffi")
local bit = require("bit")
pcall(ffi.cdef, [[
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
local count = collectgarbage

local on = false
local names, depth = {}, 0
local instr, kb, calls = {}, {}, {}
local last_i, last_k = 0, 0

local function charge(name)
  local i, k = now(), count("count")
  instr[name] = (instr[name] or 0) + i - last_i
  kb[name] = (kb[name] or 0) + k - last_k
  last_i, last_k = i, k
end

local function enter(name)
  if not on then return 0 end
  charge(depth > 0 and names[depth] or "kernel")
  depth = depth + 1
  names[depth] = name
  calls[name] = (calls[name] or 0) + 1
  return depth
end

local function leave(d)
  if d == 0 or not on then return end
  charge(names[depth])
  depth = d - 1
end

local function through(d, ...)
  leave(d)
  return ...
end

local function wrap(fn, name)
  return function(...)
    return through(enter(name), fn(...))
  end
end

local function wrap_table(t, prefix, only)
  for k, fn in pairs(t) do
    if type(fn) == "function" and (not only or only[k]) then
      t[k] = wrap(fn, prefix and prefix .. k or only[k])
    end
  end
end

local kernel = paw._kernel
wrap_table(kernel, nil, {
  key = "key",
  render = "screen",
  render_live = "live",
  close_turn = "turn",
  timer = "timer",
  render_view = "screen",
})
paw.keymap.dispatch = wrap(paw.keymap.dispatch, "dispatch")
paw.limit.named = wrap(paw.limit.named, "action")
paw.commands.exec = wrap(paw.commands.exec, "action")
wrap_table(paw.api, "api:")
wrap_table(paw.ui.Buf, nil, {
  text = "cells",
  fill = "cells",
  keep = "cells",
  put_kept = "cells",
  mark = "cells",
  hit = "cells",
  plane = "cells",
  surface = "cells",
  strip = "cells",
})
for _, m in ipairs({ "heads", "ruler", "groups", "nest", "derived", "scope", "folds", "statusline", "cursor", "time", "draw", "layout" }) do
  local t = paw[m]
  if type(t) == "table" then wrap_table(t, "mod:" .. m .. ".") end
end
for name, view in pairs(paw.ui.views:entries()) do
  if type(view.render) == "function" then view.render = wrap(view.render, "view:" .. name) end
end

local stopped = false

--- Start a count. With `stop_gc`, the collector stops until `__layers_stop`,
--- so that the kB are what the buckets allocate.
function __layers_start(stop_gc) -- luacheck: ignore 111
  instr, kb, calls = {}, {}, {}
  if stop_gc then
    local c = require("paw.collector")
    _G.__layers_grow = c.grow
    c.grow = math.huge
    if paw.slices.job("collector") then paw.slices.stop("collector") end
    collectgarbage()
    collectgarbage("stop")
    stopped = true
  end
  depth = 0
  last_i, last_k = now(), count("count")
  on = true
end

--- End the count: one line for each bucket, "name instructions kB calls",
--- the largest first, and a line "total".
function __layers_stop() -- luacheck: ignore 111
  charge(depth > 0 and names[depth] or "kernel")
  on = false
  if stopped then
    require("paw.collector").grow = _G.__layers_grow
    collectgarbage("restart")
    stopped = false
  end
  local list = {}
  local total_i, total_k = 0, 0
  for name, i in pairs(instr) do
    list[#list + 1] = name
    total_i = total_i + i
    total_k = total_k + (kb[name] or 0)
  end
  table.sort(list, function(a, b) return instr[a] > instr[b] end)
  local out = { string.format("total %d %.1f 0", total_i, total_k) }
  for _, name in ipairs(list) do
    out[#out + 1] = string.format("%s %d %.1f %d", name, instr[name], kb[name] or 0, calls[name] or 0)
  end
  return table.concat(out, "\n")
end

--- The instructions that one wrapped call adds, measured on an empty function.
function __layers_cost() -- luacheck: ignore 111
  local empty = wrap(function() end, "probe")
  instr, kb, calls = {}, {}, {}
  depth = 0
  on = true
  last_i, last_k = now(), count("count")
  local n = 2000
  local t0 = now()
  for _ = 1, n do
    empty()
  end
  local t1 = now()
  on = false
  local t2 = now()
  for _ = 1, n do
    (function() end)()
  end
  local t3 = now()
  return ((t1 - t0) - (t3 - t2)) / n
end
