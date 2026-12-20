--- The user's configuration file (`init.lua`, or `init.tl`): run it at the
--- start, and say in one line what an error in it cost.
local api = require("paw.api")
local messages = require("paw.messages")
local util = require("paw.util")
local lang = require("paw.lang")
local limit = require("paw.limit")

local record Lua51
  xpcall: function(function, function(string): string): boolean, string
end
local lua51 = _G as Lua51

local record M
  --- What a start did with the file, for a message and a test.
  record Outcome
    --- "ran": the whole file; "stopped": it stopped at an error;
    --- "none": a syntax error, and nothing ran.
    status: Status
    --- The line of the error, when it is in the file.
    line: integer
    --- The one line that the user sees, nil for "ran".
    message: string
  end
  enum Status
    "ran"
    "stopped"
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

--- Run the file `path`, and say in one line what did not run. An error
--- while it runs leaves the lines before it in effect, as Lua ran them. A
--- syntax error runs nothing of the file: a start of the file that
--- compiles can still end inside a statement of many lines.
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
  local where = line and string.format(", line %d", line) or ""
  local outcome: M.Outcome = {status = "none", line = line}
  outcome.message = string.format(
    "%s%s: %s. %s did not run, so paw uses its defaults", name, where, reason, path:match("[^/]*$")
  )
  messages.notify(outcome.message, "error")
  return outcome
end

return M
