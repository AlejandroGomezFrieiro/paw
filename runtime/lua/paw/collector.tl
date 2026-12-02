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
--- works), that is far more than paw needs: when a turn ends with a heap
--- over `soft_kb`, the job `collector` of `paw.slices` steps the collector
--- at idle, a fixed count of steps in each slice, until two cycles end
--- (`turn`). The work goes in slices, so no key waits for a whole cycle of
--- a large heap.
---
--- The wrapper of `collectgarbage` keeps the pace in bounds: it refuses
--- "stop", a pause over 400 (the heap grows to at most about five times
--- what is live) and a step multiplier under 100 (the collector falls
--- behind the code). It guards against a mistake, not against code that
--- goes round it on purpose: Lua in the kernel has `debug` and `ffi`. The
--- limit on the memory of Lua is in the kernel.
---
--- To count what code allocates, `measure(fn)` stops the collector while
--- `fn` runs. A benchmark that sends keys from outside the kernel uses
--- `begin` and `finish`, and the end of a turn ends a measurement whose
--- heap grew by more than `hold_kb`.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local slices = require("paw.slices")

local record M
  --- The size of the heap in kB over which the end of a turn starts the
  --- job `collector`.
  soft_kb: number
  --- The heap in kB after the last job `collector`. The next job comes
  --- only when the heap is twice as large, so data that stays live over
  --- `soft_kb` does not start a job after each turn.
  kept_kb: number
  --- How far the heap may grow in kB while a measurement of `begin` is
  --- open. The end of a turn past it ends the measurement.
  hold_kb: number
  --- The jobs `collector` that ended.
  shrinks: integer
end
M.soft_kb = 512 * 1024
M.kept_kb = 0
M.hold_kb = 256 * 1024
M.shrinks = 0

--- The largest pause that the wrapper lets through.
local MAX_PAUSE = 400
--- The smallest step multiplier that the wrapper lets through.
local MIN_STEPMUL = 100
--- The steps of the collector in one slice of the job: about 6 M
--- instructions, 2 ms (a step is about 24 000 instructions on a heap of
--- garbage). A count of work, so a slice does the same work at any load.
--- The atomic step of a cycle is one step, and can take longer.
local SLICE_STEPS = 256

local record Globals
  collectgarbage: function(?string, ?number): number
end
local globals = _G as Globals
local builtin = globals.collectgarbage

--- The heap in kB when the open measurement began, or nil.
local measuring: number
--- The cycles that the job under way ended.
local ends = 0

--- Why paw refuses this call of `collectgarbage`, or nil.
local function refused(what?: string, value?: number): string
  if what == "stop" and not measuring then
    return "paw keeps the Lua collector running: count what code allocates with require(\"paw.collector\").measure(fn)"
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

--- Stop the collector after a full cycle, to count what keys that come
--- from outside the kernel allocate. Gives the size of the heap in kB.
--- `finish` ends the measurement. One measurement at a time: a second
--- `begin`, or a `measure`, while one is open is an error.
function M.begin(): number
  if measuring then
    error("a measurement of the Lua heap is open: finish it first", 2)
  end
  builtin("collect")
  measuring = builtin("count")
  builtin("stop")
  return measuring
end

--- The end of a measurement: the collector runs again. Gives the kB that
--- Lua allocated since `begin`, or nil when no measurement was open.
function M.finish(): number
  if not measuring then
    return nil
  end
  local kb = builtin("count") - measuring
  measuring = nil
  builtin("restart")
  return kb
end

--- Run `fn` with the collector stopped, after a full cycle, and give the
--- kB that it allocated. An error of `fn` comes back after the collector
--- runs again.
function M.measure(fn: function()): number
  if measuring then
    error("a measurement of the Lua heap is open: finish it first", 2)
  end
  M.begin()
  local ok, err = pcall(fn) as (boolean, string)
  local kb = M.finish()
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

--- The end of a turn: end a measurement that grew past `hold_kb`, and
--- start the job `collector` when the heap is over `soft_kb` and over twice
--- `kept_kb`.
function M.turn()
  local heap = builtin("count")
  if measuring then
    if heap - measuring > M.hold_kb then
      M.finish()
      paw.notify(
        string.format(
          "a measurement of the Lua heap grew by %.0f MB and ended: the collector runs again", M.hold_kb / 1024
        ),
        "warn"
      )
    end
    return
  end
  if heap > M.soft_kb and heap > 2 * M.kept_kb and not slices.job("collector") then
    ends = 0
    slices.run("collector", shrink, {idle = true})
  end
end

return M
