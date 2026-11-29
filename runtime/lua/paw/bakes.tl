--- The queue of bakes: the sound that paw makes on other threads (the
--- versions of stretched clips and of clips with an edit list), why each
--- is wanted, and the bakes held since a project opened. The work is in
--- the kernel (crates/paw-core/src/bake/scheduler.rs).
local api = require("paw.api")
local command = require("paw.command")
local type types = require("paw.types")
local type partial = require("paw.partial")
local type UiModule = require("paw.ui")

local record Paw is partial.Paw
  ui: UiModule
end
local paw = (_G as {string: Paw}).paw

local type Context = command.Context
local type Result = command.Result

local record M
end

--- Each bake that paw makes or keeps: what it makes, its state, why it is
--- wanted, how far it is and the key of its job. The ones at work first.
function M.list(): {types.Bake}
  return api.bakes_list()
end

--- Let the bakes that wait for the first edit start now. Returns how many
--- waited.
function M.run(): integer
  return api.bakes_run()
end

--- Make again the bakes that failed. Returns how many failed.
function M.retry(): integer
  return api.bakes_retry()
end

--- The key of a bake's job, as 64 hexadecimal digits. The same job always
--- has the same key, so a result kept with the key of its job is up to
--- date while the key of the job is the same.
function M.key(job: types.BakeJob): string
  return api.bake_key(job)
end

local WHY: {types.BakeWhy: string} = {
  playing = "the song plays it next",
  visible = "a window shows it",
  export = "a render waits for it",
  background = "the rest of the project",
}

local function state_line(bake: types.Bake): string
  if bake.state == "running" then
    return string.format("%3d%%  %s, for %s", math.floor(bake.progress * 100 + 0.5), bake.what, WHY[bake.why])
  elseif bake.state == "waiting" then
    return string.format("wait  %s, for %s", bake.what, WHY[bake.why])
  elseif bake.state == "held" then
    return string.format("held  %s: waits for the first edit, or :bakes run", bake.what)
  elseif bake.state == "failed" then
    return string.format("fail  %s: %s", bake.what, bake.error)
  end
  return string.format("made  %s", bake.what)
end

--- One line of `:bakes`: the state, what the bake makes, and why. A bake
--- whose kept result was made from other bytes of its file says so.
function M.line(bake: types.Bake): string
  local line = state_line(bake)
  return bake.stale and line .. " (stale, its file changed)" or line
end

local function plural(n: integer, word: string): string
  return string.format("%d %s%s", n, word, n == 1 and "" or "s")
end

local function show(): Result
  local lines: {string} = {}
  local made = 0
  for _, bake in ipairs(M.list()) do
    if bake.state == "ready" then
      made = made + 1
    else
      lines[#lines + 1] = M.line(bake)
    end
  end
  if #lines == 0 then
    return paw.notify(string.format("no bake runs or waits (%s made)", plural(made, "bake")))
  end
  local widest = 0
  for _, line in ipairs(lines) do
    widest = math.max(widest, #line)
  end
  paw.ui.page("Bakes", lines, {width = math.min(math.max(widest, 40) + 4, 120), height = #lines + 2})
end

command.define(
  "bakes",
  function(ctx: Context): Result
    local verb = ctx.args[1]
    if verb == "run" then
      local n = M.run()
      return paw.notify(n == 0 and "no bake waits for the first edit" or plural(n, "held bake") .. " start now")
    elseif verb == "retry" then
      local n = M.retry()
      return paw.notify(n == 0 and "no bake failed" or plural(n, "failed bake") .. " start again")
    elseif verb then
      return paw.notify("usage: bakes, bakes run or bakes retry", "warn")
    end
    return show()
  end,
  {
    desc = "List what paw bakes and why; `bakes run` starts the bakes held until the first edit, `bakes retry` the ones that failed",
    complete = function(_: string, _: command.Info): {string} return {"run", "retry"} end,
  }
)

return M
