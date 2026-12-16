--- @internal
-- Timers: run a function later (`paw.defer`), or again and again
-- (`paw.every`), and stop it (`paw.cancel`). The kernel keeps the clock
-- and fires each timer between keys. This module keeps the timers that
-- wait, so that `paw.ext.unload` stops those of an extension.
--
-- It is in a low layer (tools/lint/layers.txt), so that each module can start
-- a timer. A timer runs against the budget of a callback (paw/limit.tl).
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local limit = require("paw.limit")
local registry = require("paw.registry")

--- `paw.try`, read when it runs, so that a wrapper of it (the test
--- runner) sees the errors of the functions of `paw.after_turn`.
local record Global
  try: function(fn: function()): boolean
end

local record M
  --- The timers that wait, by handle (as text): the function that each
  --- runs, with the extension whose files made the function. A timer that
  --- goes from it stops, so the timers of an extension stop when it is
  --- unloaded.
  waiting: registry.Registry<function()>
  wait: function(ms: number)
end

M.waiting = registry.new(
  "timers",
  "timers",
  {
    label = function(): string return "timer" end,
    made = true,
    changed = function(handle: string, fn: function())
      if not fn then
        api.timer_stop(math.tointeger(tonumber(handle)))
      end
    end,
  }
)

--- Run `fn` once, after `ms` milliseconds (or when the current turn ends).
--- While the Lua heap is full, `fn` waits until the heap is under its cap.
function M.defer(fn: function(), ms?: number): integer
  local handle: integer
  handle = api.timer_start(ms or 0, false, function() M.waiting:remove(tostring(handle)); limit.timed(nil, fn) end)
  M.waiting:put(tostring(handle), fn)
  return handle
end

local after: {function()} = {}
local wake: integer

--- The most rounds of `paw.after_turn` in one end of a turn: a function
--- that asks again in each round stops after this many.
local AFTER_ROUNDS = 8

--- Run `fn` once at the end of this turn: after the events of the turn
--- are delivered and the hooks of its end ran, before the scenes go out.
--- What `fn` changes is in the scenes of the same turn. A call while no
--- turn is open (a view draws) runs at the end of the next turn, which
--- starts at once. The functions run in the order of the calls, each with
--- its own error message.
function M.after_turn(fn: function())
  after[#after + 1] = fn
  if not wake then
    wake = api.timer_start(0, false, function() wake = nil end)
  end
end

--- The end of a turn (`close_turn`) runs the functions of
--- `paw.after_turn`. `flush` sends the events of what they changed, so
--- that a function of a later round sees them.
function M.run_after_turn(flush: function())
  for _ = 1, AFTER_ROUNDS do
    if #after == 0 then
      break
    end
    local now = after
    after = {}
    for _, fn in ipairs(now) do
      (_G as {string: Global}).paw.try(function() limit.named("a function of paw.after_turn", fn) end)
    end
    flush()
  end
  if wake and #after == 0 then
    api.timer_stop(wake)
    wake = nil
  end
end

--- Run `fn` every `ms` milliseconds. Returns a handle for `paw.cancel`.
function M.every(ms: number, fn: function()): integer
  local handle = api.timer_start(ms, true, function() limit.timed(nil, fn) end)
  M.waiting:put(tostring(handle), fn)
  return handle
end

--- Stop a timer: `handle` is what `paw.defer` or `paw.every` returned.
function M.cancel(handle: integer)
  if handle == nil then
    return
  end
  -- A timer that waits stops as it goes from `waiting`. One that
  -- `paw.api.timer_start` started stops here.
  if not M.waiting:remove(tostring(handle)) then
    api.timer_stop(handle)
  end
end

--- Let `ms` milliseconds pass while timers fire and events are delivered, as
--- they do between key presses. A script run with `-l` is one long turn in
--- which neither happens unless it waits like this. The wait does not count
--- against the budget of the callback that waits (`paw.opt.budget_ms`).
function M.wait(ms: number)
  limit.unhurried(api.wait, ms)
end

return M
