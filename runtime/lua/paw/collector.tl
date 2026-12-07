--- The Lua garbage collector runs at all times, at LuaJIT's own pace: a
--- turn that allocates pays the steps of the cycle under way, so the heap
--- stays near twice what is live (the pause, 200) whatever a turn, a script
--- or an extension allocates. paw does not move the cycles between keys:
--- on a heap of 12 MB that is live, the largest step of a cycle is about
--- 0.2 M instructions, and the steps cost about 3 M instructions for each
--- MB of garbage, in a key or between keys (bench/RESULTS.md).
---
--- The pace keeps the heap near twice the live data of the last cycle. After
--- a large tool runs (the Teal checker keeps hundreds of MB live while it
--- works), that is far more than paw needs. When a turn ends with a heap
--- over `soft_kb`, the collector takes a faster pace (pause 100, step
--- multiplier 400) until a turn ends with the heap under half of
--- `soft_kb`, and the job `collector` of `paw.slices` steps the collector
--- at idle, a fixed count of steps in each slice, until two cycles end
--- (`turn`). The work goes in slices, so no key waits for a whole cycle of
--- a large heap. When the job ends, the allocator gives its free pages
--- back to the system (`paw.api.free_pages`).
---
--- The wrapper of `collectgarbage` keeps the pace in bounds: it refuses
--- "stop", a pause over 400 (the heap grows to at most about five times
--- what is live) and a step multiplier under 100 (the collector falls
--- behind the code). It guards against a mistake, not against code that
--- goes round it on purpose: Lua in the kernel has `debug` and `ffi`. The
--- limit on the memory of Lua is in the kernel.
---
--- The cap of the heap is `paw.opt.lua_memory` in MiB (1024, 0 for no
--- cap), and `soft_kb` is half of it. The allocator of the kernel stops a
--- callback that takes the heap past the cap (paw/limit.tl), and gives the
--- heap a reserve until the end of a turn under the cap. When the reserve
--- stays at the end of a turn, the job `collector` runs. When the heap
--- stays over the cap after the job, paw says once that the Lua heap is
--- full and that the project must be saved.
---
--- The allocator of the kernel counts each byte that Lua allocates
--- (`allocated_kb`), so a benchmark counts what keys allocate with the
--- collector on. `measure(fn)` stops the collector while `fn` runs, for a
--- count of what stays on the heap, and the end of a turn ends a
--- measurement that a wait inside `fn` left open, once its heap grew by
--- more than `hold_kb`.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local events = require("paw.events")
local options = require("paw.options")
local slices = require("paw.slices")

local record M
  --- The size of the heap in kB over which the end of a turn starts the
  --- job `collector`.
  soft_kb: number
  --- The heap in kB after the last job `collector`. The next job comes
  --- only when the heap is twice as large, so data that stays live over
  --- `soft_kb` does not start a job after each turn.
  kept_kb: number
  --- How far the heap may grow in kB while a measurement of `measure` is
  --- open across turns. The end of a turn past it ends the measurement.
  hold_kb: number
  --- The jobs `collector` that ended.
  shrinks: integer
  --- True from the end of a turn over `soft_kb` to the end of a turn
  --- under half of it: the collector keeps the faster pace.
  fast: boolean
  --- True from the end of a job `collector` that left the heap over its
  --- cap to the end of a turn under the cap: paw said that the Lua heap
  --- is full, and the reserve starts no more jobs.
  full: boolean
end
M.kept_kb = 0
M.hold_kb = 256 * 1024
M.shrinks = 0
M.fast = false
M.full = false

--- The cap of the heap when `paw.opt.lua_memory` is 0, for `soft_kb`.
local DEFAULT_CAP_MIB = 1024
options.define("lua_memory", DEFAULT_CAP_MIB, {min = 0})
local opt = options.opt

--- Set the cap of the heap to `mib` MiB (0: no cap), and `soft_kb` to
--- half of it.
local function cap(mib: number)
  api.lua_heap_cap(math.floor(mib * 1024 * 1024))
  M.soft_kb = (mib > 0 and mib or DEFAULT_CAP_MIB) * 1024 / 2
end
cap(opt.lua_memory as number)
events.on(
  options.changed,
  function(e: options.Changed)
    if e.name == "lua_memory" then
      cap((opt.lua_memory as number) or DEFAULT_CAP_MIB)
    end
  end
)

--- The largest pause that the wrapper lets through.
local MAX_PAUSE = 400
--- The smallest step multiplier that the wrapper lets through.
local MIN_STEPMUL = 100
--- The steps of the collector in one slice of the job: about 6 M
--- instructions, 2 ms (a step is about 24 000 instructions on a heap of
--- garbage). A count of work, so a slice does the same work at any load.
--- The atomic step of a cycle is one step, and can take longer.
local SLICE_STEPS = 256
--- The pace of LuaJIT, and the faster pace over the soft size: the heap
--- grows to twice what is live, or to the same size again, and the
--- collector does more work for each byte that code allocates.
local record Pace
  pause: number
  stepmul: number
end
local PACE: Pace = {pause = 200, stepmul = 200}
local FAST_PACE: Pace = {pause = 100, stepmul = 400}

local record Globals
  collectgarbage: function(?string, ?number): number
end
local globals = _G as Globals
local builtin = globals.collectgarbage

--- The heap in kB when the open measurement began, or nil.
local measuring: number
--- The cycles that the job under way ended.
local ends = 0
--- The job under way counts its two cycles from the first turn that ended
--- with the reserve of a stop: at its end, a heap still over the cap is
--- full.
local checking = false

--- Why paw refuses this call of `collectgarbage`, or nil.
local function refused(what?: string, value?: number): string
  if what == "stop" and not measuring then
    return "paw keeps the Lua collector running: count what code allocates with require(\"paw.collector\").allocated_kb()"
  elseif what == "setpause" and (value or 0) > MAX_PAUSE then
    return string.format("paw keeps the pause of the Lua collector at %d or less", MAX_PAUSE)
  elseif what == "setstepmul" and (value or 0) < MIN_STEPMUL then
    return string.format("paw keeps the step multiplier of the Lua collector at %d or more", MIN_STEPMUL)
  end
  return nil
end

globals.collectgarbage = function(what?: string, value?: number): number
  local why = refused(what, value)
  if why then
    error(why, 2)
  end
  return builtin(what, value)
end

--- The kB that Lua allocated since the Lua state started, also what the
--- collector freed later. A reload of the Lua state starts the count
--- again. The difference of two reads is what the code between them
--- allocated, with the collector on.
function M.allocated_kb(): number
  local _, allocated = api.lua_heap()
  return allocated / 1024
end

--- Stop the collector after a full cycle, and keep the size of the heap.
local function begin()
  builtin("collect")
  measuring = builtin("count")
  builtin("stop")
end

--- The end of a measurement: the collector runs again. Gives the kB that
--- the heap grew since `begin`, or nil when no measurement is open.
local function finish(): number
  if not measuring then
    return nil
  end
  local kb = builtin("count") - measuring
  measuring = nil
  builtin("restart")
  return kb
end

--- Run `fn` with the collector stopped, after a full cycle, and give the
--- kB that the heap grew. An error of `fn` comes back after the collector
--- runs again. One measurement at a time: a `measure` inside another is
--- an error. When the end of a turn ended the measurement (`hold_kb`),
--- gives nil.
function M.measure(fn: function()): number
  if measuring then
    error("a measurement of the Lua heap is open: measure one thing at a time", 2)
  end
  begin()
  local ok, err = pcall(fn) as (boolean, string)
  local kb = finish()
  if not ok then
    error(err, 0)
  end
  return kb
end

--- One slice of the job `collector`: `SLICE_STEPS` steps of the
--- collector, and true when the second cycle since the job started ends.
--- The first can be a cycle that began before the garbage was made.
local function shrink(_: number): boolean
  for _ = 1, SLICE_STEPS do
    if builtin("step", 0) as boolean then
      ends = ends + 1
      if ends >= 2 then
        M.kept_kb = builtin("count")
        M.shrinks = M.shrinks + 1
        api.free_pages()
        if checking and api.lua_heap_release() then
          M.full = true
          paw.notify(
            string.format(
              "the Lua heap is full, over the %g MiB of paw.opt.lua_memory: save the project now",
              opt.lua_memory as number
            ),
            "warn"
          )
        end
        checking = false
        return true
      end
    end
  end
  return false
end

--- End the job `collector` now, when it runs: its steps until its two
--- cycles end. The runner of the tests calls it after each test, so that
--- the heap after a test does not depend on the idle time that the job got.
function M.settle()
  if slices.job("collector") then
    while not shrink(0) do
    end
    slices.stop("collector")
  end
end

--- Set the pace of the collector.
local function pace(to: Pace)
  builtin("setpause", to.pause)
  builtin("setstepmul", to.stepmul)
end

--- The faster pace over `soft_kb`, LuaJIT's own pace under half of it.
local function keep_pace(heap: number)
  if not M.fast and heap > M.soft_kb then
    M.fast = true
    pace(FAST_PACE)
  elseif M.fast and heap < M.soft_kb / 2 then
    M.fast = false
    pace(PACE)
  end
end

--- The end of a turn: end a measurement that grew past `hold_kb`, set the
--- pace, give back the reserve of a stop when the heap is under its cap,
--- and start the job `collector` when the heap is over `soft_kb` and over
--- twice `kept_kb`. When the reserve stays and paw did not say yet that the
--- heap is full, the job counts its two cycles from this turn, so that the
--- garbage of the stopped callback is gone at its end.
function M.turn()
  local heap = builtin("count")
  if measuring then
    if heap - measuring > M.hold_kb then
      finish()
      paw.notify(
        string.format(
          "a measurement of the Lua heap grew by %.0f MB and ended: the collector runs again", M.hold_kb / 1024
        ),
        "warn"
      )
    end
    return
  end
  keep_pace(heap)
  local reserved = api.lua_heap_release()
  if not reserved then
    M.full = false
  end
  local check = reserved and not M.full and not checking
  if check then
    checking, ends = true, 0
  end
  local due = heap > M.soft_kb and heap > 2 * M.kept_kb
  if (check or due) and not slices.job("collector") then
    ends = 0
    slices.run("collector", shrink, {idle = true})
  end
end

return M
