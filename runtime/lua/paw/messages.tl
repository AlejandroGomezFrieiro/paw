-- The messages of the program: what `paw.notify` says, and what an error
-- that `paw.try` catches says. This module keeps every message and writes
-- it to the log. It is in a low layer (tools/lint/layers.txt), so that each
-- module can give a message. It does not draw: paw/ui.tl sets `show`, and
-- shows the message on the command line.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")

-- Lua 5.1's `unpack`, which Teal's library leaves out, and LuaJIT's
-- `xpcall`, which passes on the arguments after the handler.
local record Lua51
  unpack: function<T>({T}, ?integer, ?integer): T...
  xpcall: function<A, R>(function(...: A): (R...), function(string): (string), ...: A): boolean, R...
end
local lua51 = _G as Lua51
local registry = require("paw.registry")

local record M
  --- A message: its text, its level ("info", "warn" or "error") and when
  --- it came (`paw.api.now()`).
  record Message
    text: string
    level: string
    time: number
  end

  --- Every message so far, oldest first: the last 500.
  list: {Message}
  --- How many messages of each level ("warn", "error") came so far, also
  --- those that went to a sink. A caller reads it before and after some
  --- work to know whether the work warned.
  counts: {string: integer}
  --- The text of the last message of each level, also of one that went
  --- to a sink.
  last_text: {string: string}
  --- Shows a message that came. paw/ui.tl sets it. Nil until then, so a
  --- message before the screen is only kept and logged.
  show: function(message: Message)
  --- Take the messages: while the sink is the last one pushed, `notify`
  --- gives each message to `sink(text, level)` and does nothing else with
  --- it, so the message is not kept, logged or shown. The extension that
  --- calls owns the sink: its unload pops it. A second push by the same
  --- extension replaces its sink.
  push_sink: function(sink: function(text: string, level: string))
  --- Take the sink of the calling extension off: the sink below it
  --- takes the messages again, or `notify` keeps them. Does nothing when
  --- the calling extension holds no sink.
  pop_sink: function()
end
M.list = {}
M.counts = {}
M.last_text = {}

local current: function(text: string, level: string)

local sinks: registry.Registry<function(text: string, level: string)> = registry.new(
  "message sinks",
  "message sinks",
  {
    changed = function(_: string, sink: function(text: string, level: string)) current = sink end,
  }
)

--- Take the messages of `paw.notify`. While the sink is the last one
--- pushed, each message goes to `sink(text, level)`, and paw does not keep,
--- log or show it. The extension that calls owns the sink, and its unload
--- takes the sink off. A second push by the same extension replaces its
--- sink.
function M.push_sink(sink: function(text: string, level: string))
  sinks:put("messages", sink)
end

--- Take the sink of the calling extension off. The sink that it took over
--- from hears the messages again, or paw keeps them. If another extension
--- pushed a sink after it, that sink keeps the messages, and the sink of the
--- caller goes from under it. Does nothing when the calling extension has
--- no sink.
function M.pop_sink()
  sinks:unload(registry.owner())
end

-- The most messages that `M.list` keeps.
local KEEP = 500

-- The levels of the log that a message can have: another level is "info"
-- in the log.
local LOG_LEVELS: {string: boolean} = {error = true, warn = true, info = true, debug = true}

--- Give a message. `level` is "info" (the default), "warn" or "error".
function M.notify(text: string, level?: string)
  -- What the kernel refused, as it said it, without the prefix its errors
  -- carry through Lua.
  text, level = (tostring(text):gsub("runtime error: ", "")), level or "info"
  M.counts[level] = (M.counts[level] or 0) + 1
  M.last_text[level] = text
  if current then
    current(text, level)
    return
  end
  local message: M.Message = {text = text, level = level, time = api.now()}
  M.list[#M.list + 1] = message
  if #M.list > KEEP then
    table.remove(M.list, 1)
  end
  api.log(text, LOG_LEVELS[level] and level or "info")
  -- Without a terminal, the message also goes to stderr.
  if not api.ui_attached() then
    io.stderr:write(text, "\n")
  end
  if M.show then
    M.show(message)
  end
end

--- What a user sees of an error: one line, without the list of calls.
--- The place in the code (`paw/x.lua:12:`) moves to the end, where it does
--- not hide what went wrong. The whole error goes to the log.
function M.failure(err: string): string
  local text = tostring(err)
  local short = text:match("^(.-)\n*stack traceback:") or text
  short = short:gsub("%s+$", "")
  -- A module in Lua or in Teal (`paw/x.tl:12:`).
  local file, line, rest = short:match("^[^\n]-([%w_%-]+%.lua):(%d+): (.*)$")
  if not file then
    file, line, rest = short:match("^[^\n]-([%w_%-]+%.tl):(%d+): (.*)$")
  end
  if file then
    -- An error raised by the code itself (`attempt to index a nil value`)
    -- says where; one raised on purpose says what to do, and that is enough.
    local internal = rest:match("^attempt to ")
      or rest:match("^bad argument")
      or rest:match("^stack overflow")
      or rest:match("^table index is ")
    short = internal and string.format("%s (%s:%s)", rest, file, line) or rest
  end
  return short
end

--- Call a function. If it fails, show the error as a message and do not
--- raise it. Returns true and the results of the function, or false and the error.
--- The message is the first lines of the error (`paw.failure`). The log
--- keeps the list of calls.
function M.try<A, R>(fn: function(...: A): (R...), ...: A): boolean, R...
  local result = {lua51.xpcall(fn, debug.traceback, ...)}
  if not result[1] then
    local err = tostring(result[2])
    local short = M.failure(err)
    if short ~= err then
      api.log(err, "error")
    end
    M.notify(short, "error")
  end
  return (lua51.unpack as function({boolean | R}): (boolean, R...))(result as {boolean | R})
end

return M
