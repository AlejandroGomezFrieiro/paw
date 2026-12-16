local api = require("paw.api")
local messages = require("paw.messages")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local options = require("paw.options")
local registry = require("paw.registry")
local kinds = require("paw.kinds")
local limit = require("paw.limit")
local modifiers = require("paw.modifiers")

--- `paw.kinds.define("modifier", name, spec)`: the kinds of modifier that
--- extensions define, run in Lua. The kernel keeps what it saves, keys and
--- lists, and this module keeps the functions. The kernel collects the
--- entries of these kinds in each sync and gives them to `run_jobs` at the
--- end of the turn.
local record M
  --- The kinds of extensions by name, with the extension that defined
  --- each one.
  kinds: registry.Registry<contracts.ModifierKind>

  --- The clock that the time of a turn is counted on, in milliseconds
  --- (`paw.api.real_ms`). A test gives its own.
  clock: function(): number

  --- One job as the kernel gives it: the entry and its input notes.
  record Job
    kind: string
    params: types.Meta
    version: integer
    notes: types.ModifierColumns
  end

  --- What a job gave: the notes after it, or why it failed. `ran` is
  --- false for a job that did not fit in the time of the turn.
  record Done
    ran: boolean
    notes: types.ModifierColumns
    error: string
  end
end

local budget = options.define("modifier_limit", 50, {min = 0})

--- The milliseconds of `paw.opt.modifier_limit` that are left in this turn.
local left: number = 0

M.kinds = registry.new(
  "modifier_kinds",
  "kinds of modifier",
  {
    changed = function(name: string, spec: contracts.ModifierKind)
      kinds.mirror(
        "modifier",
        name,
        spec and {title = spec.title, version = spec.version, schema = spec.schema, main = spec.main},
        M.kinds:owner(name)
      )
    end,
  }
)

--- The kind of an extension `kind` as defined now, or nil: its words and
--- its main value.
modifiers.extern = function(kind: string): modifiers.Extern return M.kinds:get(kind) as modifiers.Extern end

local function define(name: string, spec: contracts.ModifierKind): contracts.ModifierKind
  if type(spec.run) ~= "function" then
    error(string.format("modifier kind `%s`: give `run`, a function of the notes and the values", name), 4)
  end
  if spec.version ~= nil and (math.type(spec.version) ~= "integer" or spec.version < 1) then
    error(string.format("modifier kind `%s`: its version is a whole number from 1", name), 4)
  end
  if spec.main ~= nil and not (spec.schema and spec.schema[spec.main]) then
    error(string.format("modifier kind `%s`: its main value `%s` is not in its schema", name, tostring(spec.main)), 4)
  end
  spec.name = name
  spec.title = spec.title or name
  spec.version = spec.version or 1
  kinds.put(M.kinds, name, spec)
  return spec
end

kinds.family(
  "modifier",
  {
    define = function(name: string, spec: contracts.Kind): contracts.Kind
      return define(name, spec as contracts.ModifierKind)
    end,
    remove = function(name: string) M.kinds:remove(name) end,
    get = function(name: string): contracts.Kind return M.kinds:get(name) end,
    owner = function(name: string): string return M.kinds:owner(name) end,
  }
)

M.clock = api.real_ms

--- Run one job in at most `ms` milliseconds (0: no limit). A job that
--- `shared` cuts short, the rest of the time of the turn and not all of
--- `paw.opt.modifier_limit`, did not run: it waits for the next turn. Its
--- result never depends on what ran before it. Gives what it did and the
--- milliseconds it took.
local function run(spec: contracts.ModifierKind, job: M.Job, ms: number, shared: boolean): M.Done, number
  local function body(): types.ModifierColumns
    return spec.run(job.notes, job.params or {}, job.version or 1)
  end
  local start = M.clock()
  local ok, notes = pcall(limit.within, ms, job.kind, body) as (boolean, types.ModifierColumns)
  local took = M.clock() - start
  if not ok and shared and took >= ms then
    return {ran = false}, took
  elseif not ok then
    return {ran = true, error = messages.reason(tostring(notes))}, took
  elseif type(notes) ~= "table" then
    return {ran = true, error = "`run` gave no notes"}, took
  end
  return {ran = true, notes = notes}, took
end

--- Run the jobs in their order, in the time that is left of
--- `paw.opt.modifier_limit` in this turn (all of it when `first`; 0 is no
--- limit). Gives what each one did, in the same order: a job that does not
--- fit, or that the end of the time of the turn cuts short, waits.
function M.run_jobs(jobs: {M.Job}, first: boolean): {M.Done}
  local full = budget:get() > 0 and budget:get() or math.huge
  if first then
    left = full
  end
  local out: {M.Done} = {}
  for i, job in ipairs(jobs) do
    local spec = M.kinds:get(job.kind)
    if not spec then
      out[i] = {ran = true, error = "no extension that is loaded defines it"}
    elseif left <= 0 then
      out[i] = {ran = false}
    else
      local took: number
      out[i], took = run(spec, job, left == math.huge and 0 or left, left < full)
      left = left - took
    end
  end
  return out
end

return M
