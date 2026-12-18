-- A time limit on Lua that runs away. A key handler, a command, an event
-- handler, a timer, a view or a request on the control socket that runs for more than `paw.opt.lua_limit`
-- milliseconds (2000) without returning is stopped with an error naming it,
-- instead of freezing the program.
--
-- How: while the kernel is in Lua for a key, a timer, events or drawing, it
-- knows when that call must have returned. Nothing looks at the clock while
-- the call runs. A thread in the kernel does, and only when the time is up
-- does it set a hook from outside, which the kernel's LuaJIT is built to
-- notice inside compiled loops as well (`crates/paw-core/src/watchdog.rs`).
-- So everything is compiled, extensions included, and the limit costs
-- nothing until it is needed.
--
-- The time is the processor time of the kernel's thread (`paw.api.cpu_ms`),
-- not the time on the wall: a wait of the kernel (a render, a measure of the
-- mix, a helper process) costs a callback nothing, and other programs on the
-- machine change it much less. Work of the kernel inside a callback (a job
-- that it waits for, a turn that it asks for, a plugin being made, a project
-- being read) does not count either: the kernel holds the deadline back
-- while it works, and keeps the only copy of it (`paw.api.limit_deadline`).
--
-- A kernel built against a LuaJIT without that (`paw.api.limit_async` is
-- false) does it the old way: a count hook looks at the clock every few
-- thousand instructions, and since LuaJIT does not call hooks from compiled
-- code, code that is not the runtime's own (extensions, the user's
-- `init.lua` and modules, `:lua`) is kept out of the compiler.
--
-- `-l` scripts and `paw.wait` run outside any limit; `:lua` gets a minute.
--
-- A callback that waits in the kernel (a plugin or a process that does not
-- answer) uses no processor time, and no limit stops it. After
-- `paw.opt.stall_ms` (10 s) of such a wait the kernel names it once in the
-- log, with the function of `paw.api` it waits in, and the message line
-- shows it when the callback returns.
--
-- The cap of the Lua heap (`paw.opt.lua_memory`, paw/collector.tl) stops
-- a callback in the same way, also with `paw.opt.lua_limit = 0`. An
-- allocation past the cap sets the hook at once, and the error names the
-- callback and the cap. The kernel writes that message, and takes the
-- deadline and the hook off when the call of the kernel into Lua ends, by
-- an error or not. While the heap is over the cap, it has a reserve that
-- ends a little over the heap at the first stop. The kernel decides before
-- each of its calls into Lua whether the call may start, by the kind of
-- the call (`paw.api.kernel_entries`). When the heap stays over the cap
-- after the collector ran, it is full: the kernel draws the screen with no
-- Lua, only the command line runs, with the commands of `reserve` (`:w`,
-- `:wa`, `:wq`, `:x`, `:q`, `:q!`), and each refused key shows the message
-- of a full heap again. A refused timer waits until the heap is under its
-- cap.
--
-- The budget (`paw.opt.budget_ms`, 0: off) is a far shorter time that a
-- callback should take: a key handler, an event handler, a timer, a
-- command, drawing. A callback over it is named once in `:messages`
-- (`slow: the key j 12 ms (budget 5 ms)`). It costs two looks at the wall clock (`paw.api.real_ms`)
-- for each callback, and nothing when it is off. A slow callback inside
-- another is named, not the one around it. Time spent waiting in the kernel
-- (`unhurried`) does not count.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua. The
-- functions that call another (`run`, `named`, `unhurried`) pass
-- on arguments of one type: give a closure for more.
local api = require("paw.api")
local events = require("paw.events")
local options = require("paw.options")
local messages = require("paw.messages")

--- A value this module passes on and never reads.
local record Value
end

--- Results as `{ f(...) }` keeps them.
local type Results = {Value}

-- Lua 5.1's and LuaJIT's functions that Teal's library leaves out.
local record Lua51
  unpack: function<T>({T}, ? integer, ? integer): T...
end
local record LuaTable
  maxn: function<T>({T}): integer
end
local record Jit
  off: function(function, boolean)
end
local record Globals
  jit: Jit
end
local lua51 = _G as Lua51
local maxn = (table as LuaTable).maxn
local jit = (_G as Globals).jit

local type Fn = function(...: Value): Value...

-- `paw.try` (paw/messages.tl), read at each call: the test runner puts a
-- wrapper of it in `paw`, to see each error that it reports.
local type Body<A> = function(A...): (Value...)
local type Call<A> = function(Body<A>, A...): (Value...)

local record M
  --- A callback that took longer than `paw.opt.budget_ms`: its name, how
  --- many milliseconds it took the first time (`ms`) and the last time
  --- (`last`), and how many times it went over the budget.
  record Slow
    name: string
    ms: number
    last: number
    times: integer
  end
  wrapped: boolean
  --- The error of a callback that the cap of the Lua heap stopped, and of
  --- one that it did not let start. The kernel says what happened on the
  --- message row, so `paw.try` reports neither.
  STOPPED: string
  REFUSED: string
  --- How many full cycles of the collector the kernel ran before the
  --- starts of callbacks since paw started (`paw.api.lua_heap_cycles`).
  cycles: integer
  --- Each callback that went over the budget, once for each name, in the
  --- order of the first time (`paw.opt.budget_ms`).
  slow: {Slow}
end
M.slow = {}

local fields: metatable<M> = {
  __index = function(_: M, key: string): integer
    if key == "cycles" then return api.lua_heap_cycles() end
  end,
}
setmetatable(M, fields)


local CHECK_EVERY = 100000  -- instructions between looks at the clock

local what: {string} = {}  -- a stack of what is running, for the error
local budget: number       -- the milliseconds of a shorter limit (`within`), or nil

options.define("lua_limit", 2000, { min = 0 })
local opt = options.opt

options.define("stall_ms", 10000, { min = 0 })
api.limit_stall(opt.stall_ms as number)

local async = api.limit_async == true

-- The budget of a callback, `paw.opt.budget_ms`, kept here so that a
-- callback reads no option: 0 is off.
options.define("budget_ms", 0, { min = 0 })
local slow_ms: number = 0
local inner_slow = false  -- a call inside the running one went over the budget
local paused = 0.0        -- the milliseconds spent waiting in the kernel, in all
local warned: {string: M.Slow} = {}

events.on(
  options.changed,
  function(e: options.Changed)
    if e.name == "budget_ms" then
      slow_ms = (opt.budget_ms as number) or 0
    elseif e.name == "stall_ms" then
      api.limit_stall((opt.stall_ms as number) or 0)
    end
  end,
  {names = {"budget_ms", "stall_ms"}}
)

--- Name a callback that went over the budget, once, and count it each
--- time. A timer has no name: the place of its function in the code names it.
local function report(name: string, fn: function, ms: number)
  if not name then
    local info = debug.getinfo(fn, "S")
    name = string.format("a timer (%s:%d)", info.short_src:match("[^/]*/?[^/]*$"), info.linedefined)
  end
  local seen = warned[name]
  if seen then
    seen.last, seen.times = ms, seen.times + 1
    return
  end
  seen = { name = name, ms = ms, last = ms, times = 1 }
  warned[name] = seen
  M.slow[#M.slow + 1] = seen
  messages.notify(string.format("slow: %s %d ms (budget %g ms)", name, math.floor(ms + 0.5), slow_ms), "warn")
end

--- The end of a call timed against the budget: what it returned, passed on.
local function finish<R>(name: string, fn: function, saved: boolean, t0: number, p0: number, ...: R): R...
  local ms = api.real_ms() - t0 - (paused - p0)
  local slow = slow_ms > 0 and ms > slow_ms
  if slow and not inner_slow then
    report(name, fn, ms)
  end
  inner_slow = saved or slow
  return ...
end

--- Time spent waiting in the kernel, which the budget does not count.
local function resume<R>(before: number, ...: R): R...
  paused = paused + (api.real_ms() - before)
  return ...
end

--- Set when the running call must have returned (nil: it has). A `name`
--- starts a new callback, for the stall report.
local function set(to: number, name?: string)
  api.limit_watch(to, name)
end

--- When the running call must have returned, or nil.
local function current(): number
  return api.limit_deadline()
end

--- The commands that run while the Lua heap is full (`reserve`).
local reserved: {function: boolean} = setmetatable({}, {__mode = "k"})

M.STOPPED = messages.STOPPED
M.REFUSED = messages.REFUSED

--- Stop the callback that runs, when an allocation took the Lua heap past
--- its cap (`paw.opt.lua_memory`). The kernel names the callback on the
--- message row, and the heap gets its reserve. The error allocates
--- nothing.
local function stop_on_heap()
  if api.lua_heap_stop() then
    error(M.STOPPED, 0)
  end
end

--- Mark `fn` as a command that runs while the Lua heap is full, in its
--- reserve: the command line, a save, a quit. Returns `fn`.
function M.reserve<F>(fn: F): F
  reserved[fn as function] = true
  return fn
end

--- Whether the Lua heap is full: it stayed over its cap after the
--- collector ran. Lua draws no frame then. The kernel keeps the state.
function M.full(): boolean
  return api.lua_heap_is_full()
end

--- The check of a command that starts: nil when `fn` may run, or
--- `REFUSED`. While the Lua heap is full, only a function of `reserve`
--- runs, and the message row says again that the heap is full. The kernel
--- decides for each call of its own into Lua (`paw.api.kernel_entries`).
function M.refused(fn: function): string
  if not api.lua_heap_is_full() or reserved[fn] then
    return nil
  end
  api.lua_heap_refused()
  return M.REFUSED
end

--- The call of `long` that runs: what it calls once when the running call
--- passes the deadline that it had before, and the milliseconds that the
--- deadline then moves by. It belongs to that deadline only: a call that
--- sets a deadline of its own (`limited`, `within`) takes it off until it
--- ends.
local on_long: function()
local long_ms = 0.0

local function hook()
  local deadline = current()
  if not deadline then return end
  stop_on_heap()
  if api.cpu_ms() > deadline then
    if on_long then
      local said = on_long
      on_long = nil
      set(deadline + long_ms)
      pcall(said)
      return
    end
    local name = what[#what] or "a callback"
    local ms = budget or opt.lua_limit or 2000
    -- Another full stretch for whatever runs after the error, such as the
    -- handler that reports it.
    set(api.cpu_ms() + ms)
    error(string.format("%s ran for more than %g s without returning, and was stopped", name, ms / 1000), 2)
  end
  -- Called early (the limit moved after the kernel's thread looked): the
  -- thread is told again.
  set(deadline)
end
if async then api.limit_hook(hook) end

--- Call `fn(...)` as `call` does (`paw.try` or `pcall`), with the time
--- limit and the cap of the Lua heap. With `paw.opt.lua_limit = 0`, the
--- deadline is at no time, and the cap still holds.
local function limited<A>(name: string, call: Call<A>, fn: Body<A>, ...: A): Results
  local names, was, outer_long = what, budget, on_long
  local ms = opt.lua_limit as number or 0
  set(ms > 0 and api.cpu_ms() + ms or math.huge, name or "a callback")
  what, budget, on_long = { name }, nil, nil
  if not async then debug.sethook(hook, "", CHECK_EVERY) end
  local result = { call(fn, ...) }
  if not async then (debug.sethook as function())() end
  set(nil)
  what, budget, on_long = names, was, outer_long
  local stall = api.limit_stalled()
  if stall then messages.notify(stall, "warn") end
  return result
end

--- Call `fn(...)` against the budget of a callback (`paw.opt.budget_ms`):
--- if it takes longer, paw names it as `name` once in `:messages`. A nil
--- `name` is a timer, named by where `fn` is in the code. Returns what
--- `fn` returns.
function M.timed<A, R>(name: string, fn: function(A...): (R...), ...: A): R...
  if slow_ms <= 0 then
    return fn(...)
  end
  local saved = inner_slow
  inner_slow = false
  return finish(name, fn as function, saved, api.real_ms(), paused, fn(...))
end

--- The results of a call that the kernel made: what `fn` gave after a
--- success, nothing after an error that `paw.try` reported, or the error
--- again for a caller that takes it (`raise`).
local function answer(raise: boolean, result: Results): Value...
  if result[1] then
    return (lua51.unpack as function(Results, integer, integer): Value...)(result, 2, maxn(result))
  end
  if raise then error(result[2], 0) end
end

--- The time limit of a call that the kernel made. Inside a callback, the
--- deadline of the callback holds.
local function run_limited(name: string, raise: boolean, fn: Fn, ...: Value): Value...
  local call = raise and pcall as Call<Value> or paw.try as Call<Value>
  if current() then return answer(raise, { call(fn as Body<Value>, ...) }) end
  return answer(raise, limited(name, call, fn as Body<Value>, ...))
end

--- Run a handler of `paw._kernel` for the kernel, which decided before
--- that it may start (`paw.api.kernel_entries`): with the time limit
--- (`paw.opt.lua_limit`) and the budget (`paw.opt.budget_ms`), as `name`.
--- An error goes to the message row, or to the caller with `raise`.
function M.run(name: string, raise: boolean, fn: Fn, ...: Value): Value...
  if slow_ms <= 0 then
    return run_limited(name, raise, fn, ...)
  end
  local saved = inner_slow
  inner_slow = false
  return finish(name, fn as function, saved, api.real_ms(), paused, run_limited(name, raise, fn, ...))
end
api.limit_runner(M.run as function(string, boolean, function))

--- Name what runs inside the limited call, for the error should it run away
--- and for a stall report: `paw.limit.named("command `x`", fn, ...)`.
function M.named<A, R>(name: string, fn: function(A...): (R...), ...: A): R...
  local deadline = current()
  if not deadline then return M.timed(name, fn, ...) end
  local depth = #what
  what[depth + 1] = name
  set(deadline, name)
  local result = { M.timed(name, fn, ...) }
  for i = #what, depth + 1, -1 do what[i] = nil end
  local after = current()
  if after then set(after, what[#what] or "a callback") end
  return lua51.unpack(result)
end

--- Call `fn(...)` with at most `ms` milliseconds, as `call` does: its
--- error goes to the caller. Inside a limited call, the shorter of the two
--- limits holds, and the rest of the outer one goes on after. Use it for
--- code of an extension that must be fast, as a kind of clip's `compile`
--- (`paw.opt.clip_kind_limit`).
function M.within<A, R>(ms: number, name: string, fn: function(A...): (R...), ...: A): R...
  if (opt.lua_limit or 0) <= 0 or ms <= 0 then return fn(...) end
  local outer, was, depth = current(), budget, #what
  local mine = api.cpu_ms() + ms
  if outer and outer <= mine then return M.named(name, fn, ...) end
  local outer_long = on_long
  budget, on_long = ms, nil
  what[depth + 1] = name
  set(mine)
  if not outer and not async then debug.sethook(hook, "", CHECK_EVERY) end
  local result = { (pcall as Call<A>)(fn as Body<A>, ...) }
  if not outer and not async then (debug.sethook as function())() end
  for i = #what, depth + 1, -1 do what[i] = nil end
  budget, on_long = was, outer_long
  set(outer)
  if not result[1] then error(result[2], 0) end
  return (lua51.unpack as function(Results, integer, integer): R...)(result, 2, maxn(result))
end

--- Give the current call more time, as `:lua` does: `ms` from now.
function M.extend(ms: number)
  local deadline = current()
  if deadline then set(math.max(deadline, api.cpu_ms() + ms)) end
end

--- Call `fn(...)` with `ms` milliseconds more than the running call has,
--- for work that the user asked for and that can take long, such as the
--- write of a file (`paw.opt.format_limit`). When the call passes the
--- deadline that it had before, `said()` runs once (it shows that the work
--- goes on), and the deadline moves by the rest. Out of a limited call, it
--- calls `fn(...)` only. Returns what `fn` returns, and raises its error.
function M.long<A, R>(ms: number, said: function(), fn: function(A...): (R...), ...: A): R...
  local deadline = current()
  if not deadline or deadline == math.huge then return fn(...) end
  local extra = math.max(deadline, api.cpu_ms() + ms) - deadline
  if extra <= 0 then return fn(...) end
  local outer, outer_ms = on_long, long_ms
  on_long, long_ms = said, extra
  local result = { (pcall as Call<A>)(fn as Body<A>, ...) }
  on_long, long_ms = outer, outer_ms
  if not result[1] then error(result[2], 0) end
  return (lua51.unpack as function(Results, integer, integer): R...)(result, 2, maxn(result))
end

--- Mark a function that the runtime did not write. Where the limit can stop
--- compiled code, this does nothing. Where it cannot, the JIT compiler does
--- not compile the function and each function made inside it. So the
--- limit can stop their loops (unless `paw.opt.lua_limit = 0` disables the
--- limit before paw loads the code).
function M.untrusted<F>(fn: F): F
  if not async and fn is function and jit and jit.off and (opt.lua_limit or 0) > 0 then
    jit.off(fn as function, true)
  end
  return fn
end

--- Run `fn(...)` with its time not counted, for work that is known to be
--- long and to end: `paw.limit.unhurried(synthesise, phrase)`. Callbacks
--- the kernel makes meanwhile (timers during a wait) get a limit of their
--- own.
function M.unhurried<A, R>(fn: function(A...): (R...), ...: A): R...
  local deadline = current()
  if not deadline then
    if slow_ms <= 0 then return fn(...) end
    return resume(api.real_ms(), fn(...))
  end
  local was, names, before, used = deadline, what, api.real_ms(), api.cpu_ms()
  set(nil)
  what = {}
  local result = { (pcall as Call<A>)(fn as Body<A>, ...) }
  what = names
  paused = paused + (api.real_ms() - before)
  set(was + (api.cpu_ms() - used))
  if not async then debug.sethook(hook, "", CHECK_EVERY) end
  if not result[1] then error(result[2], 0) end
  stop_on_heap()
  return (lua51.unpack as function(Results, integer, integer): R...)(result, 2, maxn(result))
end

-- Modules found on disk (extensions' `lua/` directories, the user's own)
-- are untrusted, unless they are the runtime's files.
do
  local loaders = package.loaders as {function(string): (function | string)}
  local disk = loaders[2]
  if disk and not M.wrapped then
    M.wrapped = true
    loaders[2] = function(name: string): function | string
      local chunk = disk(name)
      if chunk is function then
        local source = debug.getinfo(chunk, "S").source or ""
        if not source:find("runtime/lua/paw/", 1, true) then M.untrusted(chunk) end
      end
      return chunk
    end
  end
end

return M
