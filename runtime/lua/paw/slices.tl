-- Long work in slices between keys: `paw.slices(name, step, opts)` calls
-- `step(ms)` again and again, each time from a timer of its own, until it
-- returns true. A step does at most `ms` milliseconds of work (it looks at
-- `paw.api.real_ms()`), and keeps where it stopped for the next call. The
-- kernel takes the keys that wait before it fires a timer, so a key comes
-- in between two slices and the work does not hold it up.
--
--   paw.slices("count", function(ms)
--     local deadline = paw.api.real_ms() + ms
--     while i <= #list and paw.api.real_ms() < deadline do ... i = i + 1 end
--     return i > #list
--   end)
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local limit = require("paw.limit")

local record M
  --- A job that runs in slices: its name, the slices run, the
  --- milliseconds they took in all, and the longest one.
  record Job
    name: string
    slices: integer
    ms: number
    longest: number
  end
  --- What `paw.slices` takes besides the step: `ms`, the most milliseconds
  --- that one call of the step gets (4), `after`, the milliseconds before
  --- the first slice (0), and `idle`, true for work that nothing waits
  --- for (the index of help): a wait of a test does not wait for
  --- its slices (`paw.api.settle`).
  record Options
    ms: number
    after: number
    idle: boolean
  end
  --- One slice of a job: work for at most `ms` milliseconds, then return
  --- true when the job is over.
  type Step = function(ms: number): boolean
  metamethod __call: function(M, name: string, step: M.Step, opts?: M.Options): M.Job
end

-- `paw.limit.named` as this module calls it, and `paw.try` of it.
local type Named = function(string, M.Step, number): boolean
local type Try = function(Named, string, M.Step, number): boolean, boolean

-- What this module reads of `paw`, which paw/init.lua makes.
local record Paw
  defer: function(fn: function(), ms?: number): integer
  cancel: function(handle: integer)
  try: Try
end
local paw = (_G as {string: Paw}).paw

--- A job that runs: what it calls, how long a slice is, whether it is
--- idle work, the timer of its next slice.
local record Running
  job: M.Job
  step: M.Step
  ms: number
  idle: boolean
  timer: integer
end

local jobs: {string: Running} = {}

local named = limit.named as Named

local slice: function(r: Running)

--- Run the slice of `r` that its timer starts. An error in the code of
--- this module (the hook of the cap of the Lua heap can stop it there)
--- ends the job when no timer of its next slice is set.
local function fire(r: Running)
  local ok, err = pcall(slice, r) as (boolean, string)
  if ok then
    return
  end
  if jobs[r.job.name] == r and not r.timer then
    jobs[r.job.name] = nil
  end
  error(err, 0)
end

--- The timer of the next slice of `r`, in `ms` milliseconds. The timer of
--- idle work says so to the kernel. The timer runs while the Lua heap is
--- over its cap (`paw.limit.reserve`): the slice itself checks its step.
local function next_slice(r: Running, ms: number): integer
  local timer = limit.reserve(function() fire(r) end)
  if r.idle then
    return api.timer_start(ms, false, timer, true)
  end
  return paw.defer(timer, ms)
end

slice = function(r: Running)
  r.timer = nil
  local job = r.job
  if limit.refused(r.step as function, "the job " .. job.name) then
    jobs[job.name] = nil
    return
  end
  local t0 = api.real_ms()
  local ok, done = paw.try(named, "the job " .. job.name, r.step, r.ms)
  local took = api.real_ms() - t0
  job.slices = job.slices + 1
  job.ms = job.ms + took
  if took > job.longest then
    job.longest = took
  end
  -- Stopped, or started again, by its own step.
  if jobs[job.name] ~= r then
    return
  end
  if not ok or done then
    jobs[job.name] = nil
    return
  end
  r.timer = next_slice(r, 0)
end

--- Stop the job `name`. Returns true if it was running.
function M.stop(name: string): boolean
  local r = jobs[name]
  if not r then
    return false
  end
  jobs[name] = nil
  if r.timer then
    paw.cancel(r.timer)
  end
  return true
end

--- Call `step(ms)` again and again, each time from a timer of its own,
--- until it returns true. The step works for at most `ms` milliseconds
--- (`opts.ms`, 4) and keeps its place for the next call. The keys that
--- wait run between two calls. `opts.after` is the time before the first
--- call (0). With `opts.idle`, the job is idle work: a wait of a test does
--- not wait for it. A job of the same name stops first. An error in the
--- step shows as a message and ends the job. While the Lua heap is over
--- its cap, a job ends before its next slice, unless its step is in the
--- reserve (`paw.limit.reserve`). Returns the job.
function M.run(name: string, step: M.Step, opts?: M.Options): M.Job
  M.stop(name)
  opts = opts or {}
  local r: Running = {
    job = {name = name, slices = 0, ms = 0, longest = 0},
    step = step,
    ms = opts.ms or 4,
    idle = opts.idle or false,
  }
  jobs[name] = r
  r.timer = next_slice(r, opts.after or 0)
  return r.job
end

--- The job `name` while it runs, or nil.
function M.job(name: string): M.Job
  local r = jobs[name]
  return r and r.job
end

--- The jobs that run, by name.
function M.running(): {M.Job}
  local out: {M.Job} = {}
  for _, r in pairs(jobs) do
    out[#out + 1] = r.job
  end
  table.sort(out, function(a: M.Job, b: M.Job): boolean return a.name < b.name end)
  return out
end

return setmetatable(
  M,
  {
    __call = function(_: M, name: string, step: M.Step, opts?: M.Options): M.Job return M.run(name, step, opts) end,
  } as metatable<M>
)
