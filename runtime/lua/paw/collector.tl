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
--- works), that is far more than paw needs: the end of a turn with a heap
--- over `soft_kb` runs one full cycle (`turn`).
---
--- `collectgarbage("stop")` is refused: a collector that is stopped lets
--- the heap grow without a limit. To count what a piece of code allocates,
--- a benchmark stops it with `measure` and starts it with `done`.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local record M
  --- True while `measure` holds the collector stopped.
  measuring: boolean
  --- The size of the heap in kB over which the end of a turn runs a full
  --- cycle.
  soft_kb: number
  --- The heap in kB after the last full cycle of `turn`. The next cycle
  --- comes only when the heap is twice as large, so data that stays live
  --- over `soft_kb` does not make each turn run a full cycle.
  kept_kb: number
end
M.measuring = false
M.soft_kb = 512 * 1024
M.kept_kb = 0

local record Globals
  collectgarbage: function(?string, ?number): number
end
local globals = _G as Globals
local builtin = globals.collectgarbage

globals.collectgarbage = function(what?: string, value?: number): number
  if what == "stop" and not M.measuring then
    error("paw keeps the Lua collector running: count what code allocates with paw.collector.measure", 2)
  end
  return builtin(what, value)
end

--- Stop the collector for a measurement of what the program allocates (the
--- benchmarks of `bench/profile`), after a full cycle. `done()` starts it
--- again. Returns the size of the heap in kB after the cycle.
function M.measure(): number
  builtin("collect")
  M.measuring = true
  builtin("stop")
  return builtin("count")
end

--- The end of a measurement: the collector runs again.
function M.done()
  M.measuring = false
  builtin("restart")
end

--- The end of a turn: one full cycle when the heap is over `soft_kb` and
--- over twice `kept_kb`.
function M.turn()
  local heap = builtin("count")
  if not M.measuring and heap > M.soft_kb and heap > 2 * M.kept_kb then
    builtin("collect")
    M.kept_kb = builtin("count")
  end
end

return M
