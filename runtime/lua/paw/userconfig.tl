--- The user's configuration file (`init.lua`, or `init.tl`): run it at the
--- start, and say in one line what an error in it cost.
local api = require("paw.api")
local messages = require("paw.messages")
local util = require("paw.util")
local fs = require("paw.fs")
local lang = require("paw.lang")
local limit = require("paw.limit")

local record Lua51
  loadstring: function(string, string): function, string
  xpcall: function(function, function(string): string): boolean, string
end
local lua51 = _G as Lua51

local record M
  --- What a start did with the file, for a message and a test.
  record Outcome
    --- "ran": the whole file; "stopped": it stopped at an error;
    --- "part": a syntax error, and paw ran the lines before it;
    --- "none": a syntax error, and nothing ran.
    status: Status
    --- The line of the error, when it is in the file.
    line: integer
    --- The last line that ran, for "part".
    ran_to: integer
    --- The one line that the user sees, nil for "ran".
    message: string
  end
  enum Status
    "ran"
    "stopped"
    "part"
    "none"
  end
end

--- The first line of `path` that `err` or its traceback names, and the
--- reason of the error. An error in a module that the file calls names
--- the line of the call. Lua cuts a long path at its start in a message,
--- so the search is for the end of the path.
local function place(err: string, path: string): integer, string
  local tail = path:sub(-40) .. ":"
  local start = err:find(tail, 1, true)
  local line = start and err:sub(start + #tail):match("^(%d+):")
  return math.tointeger(tonumber(line)), messages.reason(err)
end

--- The longest start of `source` before the line `line` that compiles:
--- its last line and its chunk, or 0 when none does.
local function lines_before(source: string, line: integer, path: string): integer, function
  local starts: {integer} = {1}
  for at in source:gmatch("()\n") do
    starts[#starts + 1] = at + 1
  end
  for last = math.min(line - 1, #starts) as integer, 1, -1 do
    local chunk = lua51.loadstring(source:sub(1, starts[last + 1] and starts[last + 1] - 1 or #source), "@" .. path)
    if chunk then
      return last, chunk
    end
  end
  return 0, nil
end

--- Run `chunk` as code of the user. The error with its traceback, or nil.
local function run(chunk: function): string
  local ok, err = lua51.xpcall(limit.untrusted(chunk), messages.traceback)
  if ok or messages.capped(err) then
    return nil
  end
  api.log(err, "error")
  return err
end

local LOST = "so what the rest of it sets, such as options and extensions, is missing"

--- Run the file `path`. A syntax error in a Lua file runs the lines before
--- it that compile, as an error while it runs leaves the lines before it
--- in effect. Says what did not run in one line.
function M.source(path: string): M.Outcome
  local name = util.tilde(path)
  local chunk, err = lang.loadfile(path)
  if chunk then
    local failed = run(chunk)
    if not failed then
      return {status = "ran"}
    end
    local line, reason = place(failed, path)
    local outcome: M.Outcome = {status = "stopped", line = line}
    if line then
      outcome.message = string.format("%s, line %d: %s. The lines after it did not run, %s", name, line, reason, LOST)
    else
      outcome.message = string.format(
        "%s stopped at an error: %s. The lines after it did not run, %s", name, reason, LOST
      )
    end
    messages.notify(outcome.message, "error")
    return outcome
  end
  local line, reason = place(err, path)
  local outcome: M.Outcome = {status = "none", line = line, ran_to = 0}
  local source: string
  if line and not lang.of(path) then
    source = fs.read(path)
  end
  if source then
    local last, before = lines_before(source, line, path)
    if before then
      outcome.status, outcome.ran_to = "part", last
      local ran = last == 1 and "line 1 and none after it" or string.format("lines 1 to %d and none after them", last)
      outcome.message = string.format("%s, line %d: %s. paw ran %s, %s", name, line, reason, ran, LOST)
      messages.notify(outcome.message, "error")
      local failed = run(before)
      if failed then
        messages.notify(string.format("%s: %s", name, messages.failure(failed)), "error")
      end
      return outcome
    end
  end
  local where = line and string.format(", line %d", line) or ""
  outcome.message = string.format("%s%s: %s. paw did not run it and uses its defaults", name, where, reason)
  messages.notify(outcome.message, "error")
  return outcome
end

return M
