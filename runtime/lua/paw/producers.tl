local type types = require("paw.types")
local type contracts = require("paw.contracts")
local api = require("paw.api")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local registry = require("paw.registry")
local kinds = require("paw.kinds")

local type Kind = contracts.ProducerKind
local type Run = contracts.ProducerRun

--- `paw.producers`: the kinds of producer, the `producer` family of
--- `paw.kinds`, and the jobs of the producers of tier kernel. A producer
--- makes a derived take from the content of other clips
--- (`paw.takes.derive`):
---
---   paw.producers.define("sing", {
---     tier = "kernel",
---     ports = { { port = "words", type = "midi" }, { port = "voice", out = true, type = "midi" } },
---     run = function(run)
---       local out = {}
---       for i, n in ipairs(run.input.notes) do
---         out[i] = { start = n.start, length = n.length, pitch = n.pitch + 12, velocity = n.velocity }
---         run:step()
---       end
---       return { notes = out }
---     end,
---   })
---
--- The kernel keeps a copy of each kind on top (`paw.api.kinds_put`): a
--- derived take whose producer is not defined is absent. It keeps and
--- plays what it holds (`paw.api.clip_take_freshness`).
---
--- A job of tier kernel runs on the kernel thread, in a coroutine. Each
--- `run:step(ms)` says that it did `ms` milliseconds of work (1 when not
--- given, and at least 1), and the jobs of one turn share a budget of
--- `M.BUDGET` of them.
--- A job that is over the budget waits for the next turn: the kernel
--- thread never waits for it, and the keys of the user come in between.
--- The steps count the work, not the clock, so a job spreads over the same
--- turns on each machine. `run:progress(share)` says the share of the job
--- that is done, from 0 to 1, and the head of a derived lane shows it.
--- Opening a project starts no job: only a derive or a render does.
---
--- A producer of tier bake gives, from its `job`, the render that its
--- bake makes (`paw.api.bake_render`): `{ part = id }` or
--- `{ block = id, through = { ... } }`, with `tail`. `M.bake` asks the
--- kernel for it. It runs as a job of the bake scheduler, in the
--- background, and its file is kept in the bake cache under the key of
--- the job: the same job asked again gives the kept file.
---
--- `ports` gives the inputs and outputs. paw keeps them for the chain
--- language, and the first output gives the kind of a lane that a store
--- wire makes. `head` names the head of the rows of the lanes that the
--- producer feeds (`script` when not given).
local record M
  --- A job of a producer of tier kernel: its kind, the milliseconds of
  --- work that its steps said, the turns that it ran in, the share of it
  --- that is done (0 to 1, from `run:progress`), and whether it is done,
  --- with the error that stopped it.
  record Job
    kind: string
    steps: number
    turns: integer
    progress: number
    done: boolean
    error: string
    --- The key of the bake of a job of tier bake.
    key: string
  end

  --- The milliseconds of work that the jobs of one turn share.
  BUDGET: number

  --- The defined kinds by name, with the extension that defined each.
  kinds: registry.Registry<Kind>
end
M.BUDGET = 50

--- What this module reads of `paw`, which paw/init.lua makes.
local record Paw
  defer: function(fn: function(), ms?: number): integer
  notify: function(msg: string, level?: string)
end
local paw = (_G as {string: Paw}).paw

local TIERS: {string: boolean} = {live = true, kernel = true, bake = true}

M.kinds = registry.new(
  "producers",
  "producers",
  {
    changed = function(name: string, spec: Kind)
      kinds.mirror(
        "producer",
        name,
        spec
          and {
            title = spec.title,
            tier = spec.tier as string,
            version = spec.version,
            ports = spec.ports as {types.KindPort},
            converts = spec.converts,
          },
        M.kinds:owner(name)
      )
    end,
  }
)

--- Refuse `spec` of the kind `name` with a message that names `field`.
local function refuse(name: string, field: string, want: string)
  error(string.format("producer `%s`: `%s` %s", name, field, want), 0)
end

--- Check each port of `spec`: a name, a kind of stream, and `out` a flag.
local function check_ports(name: string, ports: {contracts.ProducerPort})
  if ports == nil then
    return
  end
  if type(ports) ~= "table" then
    refuse(name, "ports", "is a list of ports")
  end
  for i, port in ipairs(ports) do
    local field = string.format("ports[%d]", i)
    if type(port) ~= "table" or type(port.port) ~= "string" then
      refuse(name, field .. ".port", "is the name of the port")
    elseif type(port.type) ~= "string" then
      refuse(name, field .. ".type", "is the kind of stream of the port, as midi or audio")
    elseif port.out ~= nil and type(port.out) ~= "boolean" then
      refuse(name, field .. ".out", "is true for an output")
    elseif port.props ~= nil and type(port.props) ~= "table" then
      refuse(name, field .. ".props", "is a table of the properties of the stream, as { channels = 1 }")
    end
  end
end

--- Check `spec` of the kind `name`, field by field, and complete it.
local CONTROL_KINDS: {string: boolean} = {curve = true, value = true, record = true, phonemes = true}
local MOVES: {string: boolean} = {bend = true, pressure = true, cc = true}

local function check_controls(name: string, controls: {contracts.ProducerControl})
  if controls == nil then
    return
  end
  if type(controls) ~= "table" then
    refuse(name, "controls", "is a list of the values that the producer reads on each note")
  end
  for i, c in ipairs(controls) do
    local at = string.format("controls[%d]", i)
    if type(c.key) ~= "string" then
      refuse(name, at .. ".key", "is the name of the control")
    elseif not CONTROL_KINDS[c.kind as string] then
      refuse(name, at .. ".kind", "is curve, value, record or phonemes")
    elseif c.kind == "curve" and not MOVES[c.move as string] then
      refuse(name, at .. ".move", "is the type of the moves of the note that keep the curve: bend, pressure or cc")
    elseif c.kind == "curve" and c.move == "cc" and math.type(c.number) ~= "integer" then
      refuse(name, at .. ".number", "is the number of the controller of the curve")
    elseif c.kind == "record" and type(c.fields) ~= "table" then
      refuse(name, at .. ".fields", "is a table of the values of the record by name, with their units")
    elseif c.kind == "phonemes" and type(c.split) ~= "function" then
      refuse(name, at .. ".split", "is a function that gives the phonemes of a lyric")
    end
  end
end

local function check(name: string, spec: Kind)
  if not TIERS[spec.tier as string] then
    refuse(name, "tier", "is live, kernel or bake")
  end
  local version = spec.version or 1
  if math.type(version) ~= "integer" or version < 1 then
    refuse(name, "version", "is a whole number from 1")
  end
  check_ports(name, spec.ports)
  local functions: {{string, function}} = {
    {"span", spec.span as function}, {"run", spec.run as function}, {"job", spec.job as function}
  }
  for _, field in ipairs(functions) do
    if field[2] ~= nil and type(field[2]) ~= "function" then
      refuse(name, field[1], "is a function")
    end
  end
  if spec.tier == "kernel" and spec.run == nil then
    refuse(name, "run", "is the function that a producer of tier kernel makes its output with")
  elseif spec.tier == "bake" and spec.job == nil then
    refuse(name, "job", "is the function that gives the bake job of a producer of tier bake")
  end
  check_controls(name, spec.controls)
  if spec.meta ~= nil and type(spec.meta) ~= "string" then
    refuse(name, "meta", "is the key of the meta of a note that keeps the controls")
  end
  if spec.converts ~= nil and type(spec.converts) ~= "boolean" then
    refuse(name, "converts", "is true for a converter")
  end
  if spec.head ~= nil and type(spec.head) ~= "string" then
    refuse(name, "head", "is the name of a lane head")
  end
  spec.name, spec.version = name, version
  spec.title = spec.title or name
end

kinds.family(
  "producer",
  {
    define = function(name: string, given: contracts.Kind): contracts.Kind
      local spec = given as Kind
      check(name, spec)
      kinds.put(M.kinds, name, spec)
      return spec
    end,
    remove = function(name: string) M.kinds:remove(name) end,
    get = function(name: string): contracts.Kind return M.kinds:get(name) end,
    owner = function(name: string): string return M.kinds:owner(name) end,
  }
)

--- Define the producer `name` (`paw.kinds.define("producer", name, spec)`).
--- A spec with a wrong field is refused with a message that names the field.
function M.define(name: string, spec: Kind): Kind
  return kinds.define("producer", name, spec) as Kind
end

--- Take away the producer `name`: its derived takes keep and play what
--- they hold, and show that it is absent.
function M.remove(name: string)
  M.kinds:remove(name)
end

--- The producer `name` as defined, or nil.
function M.get(name: string): Kind
  return M.kinds:get(name)
end

--- A job that waits or runs: its coroutine, and what to do with the output.
local record Running
  job: M.Job
  co: thread
  done: function(output: types.TakeContent)
  turn: integer
end

local queue: {Running} = {}
local timer: integer = nil
local turns = 0

local pump: function()

--- Run the jobs of the queue in order for one budget, then ask for the
--- next turn while jobs are left.
pump = function()
  timer = nil
  turns = turns + 1
  local left = M.BUDGET
  while left > 0 and #queue > 0 do
    local r = queue[1]
    if r.turn ~= turns then
      r.turn, r.job.turns = turns, r.job.turns + 1
    end
    local ok, result = coroutine.resume(r.co)
    if coroutine.status(r.co) == "dead" then
      table.remove(queue, 1)
      r.job.done = true
      local failure: string
      if not ok then
        failure = tostring(result)
      else
        local committed, err = pcall(r.done, result as types.TakeContent) as (boolean, string)
        failure = not committed and err or nil
      end
      if failure then
        r.job.error = failure
        paw.notify(string.format("the producer %s failed: %s", r.job.kind, r.job.error), "error")
      end
    else
      local ms = result as number
      r.job.steps = r.job.steps + ms
      left = left - ms
    end
  end
  if #queue > 0 then
    timer = paw.defer(pump, 0)
  end
end

--- Start a job of the producer `name` of tier kernel on `run`. `done`
--- gets the output when the job ends. The job starts in the next turn.
--- `body` runs in place of the `run` of the producer: a caller that runs
--- the producer on many inputs in one job gives it.
function M.start(
  name: string, run: Run, done: function(output: types.TakeContent), body?: function(run: Run): types.TakeContent
): M.Job
  local spec = M.get(name)
  if not spec then
    error(string.format("no producer `%s` is defined", name), 2)
  elseif spec.tier ~= "kernel" then
    error(
      string.format("the producer `%s` is of tier %s: a job of the kernel runs only tier kernel", name, spec.tier), 2
    )
  end
  run.step = function(_: Run, ms?: number)
    local cost = ms or 1
    if type(cost) ~= "number" or cost < 0 then
      error("run:step(ms) takes the milliseconds of work as a number from 0", 2)
    end
    coroutine.yield(math.max(cost, 1))
  end
  local job: M.Job = {kind = name, steps = 0, turns = 0, progress = 0, done = false}
  run.progress = function(_: Run, share: number)
    if type(share) ~= "number" then
      error("run:progress(share) takes the share of the job that is done, from 0 to 1", 2)
    end
    job.progress = math.min(math.max(share, 0), 1)
  end
  local fn = body or spec.run
  local co = coroutine.create(function(): types.TakeContent return fn(run) end)
  queue[#queue + 1] = {job = job, co = co, done = done}
  if not timer then
    timer = paw.defer(pump, 0)
  end
  return job
end

--- A bake that runs: its job, and what to do with its file.
local record Baking
  job: M.Job
  done: function(file: string, err: string)
end

local baking: {string: Baking} = {}

--- Start a job of the producer `name` of tier bake on `run`: the bake of
--- the render that its `job` gives. `done` gets the file, or nil and the
--- reason, when the bake ends. The same render asked again while it bakes
--- is one bake, and `done` is called for the last ask.
function M.bake(name: string, run: Run, done: function(file: string, err: string)): M.Job
  local spec = M.get(name)
  if not spec then
    error(string.format("no producer `%s` is defined", name), 2)
  elseif spec.tier ~= "bake" then
    error(string.format("the producer `%s` is of tier %s: a bake runs only tier bake", name, spec.tier), 2)
  end
  local ask = spec.job(run) as types.RenderBake
  local made = api.bake_render(ask)
  local job: M.Job = {kind = name, steps = 0, turns = 0, progress = 0, done = false, key = made.key}
  baking[made.key] = {job = job, done = done}
  return job
end

--- Stop the bake of `job`: `done` is not called.
function M.cancel(job: M.Job)
  if job.key and baking[job.key] then
    baking[job.key] = nil
    api.bake_render_cancel(job.key)
  end
  job.done, job.error = true, "cancelled"
end

events.on(
  kernel.bake_rendered,
  function(event: kernel.BakeRendered)
    local b = baking[event.key]
    if not b then
      return
    end
    baking[event.key] = nil
    b.job.done, b.job.progress, b.job.error = true, 1, event.error
    b.done(event.file, event.error)
  end
)

events.on(
  kernel.project_loaded,
  function()
    for _, b in pairs(baking) do
      b.job.done, b.job.error = true, "cancelled"
    end
    baking = {}
  end
)

--- The jobs that wait or run, in order.
function M.jobs(): {M.Job}
  local out: {M.Job} = {}
  for i, r in ipairs(queue) do
    out[i] = r.job
  end
  local keys: {string} = {}
  for key in pairs(baking) do
    keys[#keys + 1] = key
  end
  table.sort(keys)
  for _, key in ipairs(keys) do
    out[#out + 1] = baking[key].job
  end
  return out
end

return M
