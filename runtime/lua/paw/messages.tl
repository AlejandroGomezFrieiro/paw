-- The messages of the program: what `paw.notify` says, and what an error
-- that `paw.try` catches says. The kernel keeps every message, writes it
-- to the log and shows it on the command row (`paw.api.message_push`).
-- This module counts them and gives them to a sink. It is in a low layer
-- (tools/lint/layers.txt), so that each module can give a message.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local type types = require("paw.types")

-- Lua 5.1's `unpack`, which Teal's library leaves out, and LuaJIT's
-- `xpcall`, which passes on the arguments after the handler.
local record Lua51
  unpack: function<T>({T}, ?integer, ?integer): T...
  xpcall: function<A, R>(function(...: A): (R...), function(string): (string), ...: A): boolean, R...
end
local lua51 = _G as Lua51
local registry = require("paw.registry")

local record M
  type Message = types.Message
  --- How `notify` gives a message. `ended`: the message says that work in
  --- the background ended, such as a measure of the mix. It shows also
  --- when the last key gave its own message, and stays until the next key.
  record NotifyOptions
    ended: boolean
  end

  --- The error of a callback that the cap of the Lua heap stopped
  --- (paw/limit.tl). The kernel names the callback on the message row,
  --- so `try` does not report it.
  STOPPED: string
  --- The error of a callback that the cap of the Lua heap did not let
  --- start. The kernel says why on the message row.
  REFUSED: string
  --- Whether `err` is a stop of the cap of the Lua heap (`STOPPED`,
  --- `REFUSED`), also with a traceback after it. Allocates nothing.
  capped: function(err: string): boolean
  --- The handler of `xpcall` that paw uses: the error and its traceback,
  --- or a stop of the cap of the Lua heap as it is, with no allocation.
  traceback: function(err: string): string
  --- The second line of a window whose view failed to draw.
  DRAW_FAILED_HINT: string

  --- How many messages of each level ("warn", "error") came so far, also
  --- those that went to a sink. A caller reads it before and after some
  --- work to know whether the work warned.
  counts: {string: integer}
  --- The text of the last message of each level, also of one that went
  --- to a sink.
  last_text: {string: string}
  --- Hears each message that the kernel keeps. paw/ui.tl sets it.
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

--- Give a message. `level` is "info" (the default), "warn" or "error".
--- With `{ ended = true }`, the message says that work in the background
--- ended: it shows also when the last key gave its own message, and stays
--- on the command row until the next key.
function M.notify(text: string, level?: string, opts?: M.NotifyOptions)
  -- What the kernel refused, as it said it, without the prefix its errors
  -- carry through Lua.
  text, level = (tostring(text):gsub("runtime error: ", "")), level or "info"
  M.counts[level] = (M.counts[level] or 0) + 1
  M.last_text[level] = text
  if current then
    current(text, level)
    return
  end
  local message = api.message_push(text, level as types.MessageLevel, opts and opts.ended or nil)
  if M.show then
    M.show(message)
  end
end

--- The warnings of `list` with each text once, in their order. A text
--- that came more than once says how many times.
local function each_once(list: {string}): {string}
  local count: {string: integer} = {}
  local order: {string} = {}
  for _, warning in ipairs(list) do
    if not count[warning] then
      order[#order + 1] = warning
    end
    count[warning] = (count[warning] or 0) + 1
  end
  for i, warning in ipairs(order) do
    if count[warning] > 1 then
      order[i] = string.format("%s (%d times)", warning, count[warning])
    end
  end
  return order
end

--- Say what the kernel warns of (`paw.api.warnings`): each text once,
--- five at most, and how many more there are, in the log (`:log`), when
--- one edit warns of thousands of things.
function M.say_warnings()
  local list = each_once(api.warnings())
  for i, warning in ipairs(list) do
    if i <= 5 then
      M.notify(warning, "warn")
    else
      api.log(warning, "warn")
    end
  end
  local more = #list - 5
  if more > 0 then
    M.notify(string.format("and %d more warning%s: `:log` shows them", more, more == 1 and "" or "s"), "warn")
  end
end

--- The reason of an error that code raised on purpose, as a message says
--- it: the first line, without the place in the code (`paw/x.lua:12: `)
--- and without the `runtime error: ` of the kernel.
function M.reason(err: string): string
  local line = tostring(err):match("^[^\n]*")
  line = line:gsub("^runtime error: ", ""):gsub("^[^:]*:%d+: ", ""):gsub("^runtime error: ", "")
  return line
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

M.DRAW_FAILED_HINT = ":messages has the error, :b arrange shows the arrange view"

--- The failures of a draw that gave a message, by the name of the view and
--- the place of the error (`file:line`). A failure that is in the set
--- gives no message again. The set keeps `DRAW_FAILURES_KEPT` at most: a
--- view whose error text changes at each frame does not fill memory.
local draw_failures: {string: boolean} = {}
local draw_failures_count = 0
local DRAW_FAILURES_KEPT = 64

--- Where `err` came from: the first `file:line` of its text, else the
--- start of its first line.
local function place(err: string): string
  local text = tostring(err)
  return text:match("([%w_%-]+%.lua:%d+):") or text:match("([%w_%-]+%.tl:%d+):") or text:match("^[^\n]*"):sub(1, 80)
end

--- The line that a window shows when its view `name` fails to draw:
--- `<title> cannot draw: <reason> (<file>:<line>)`. The first failure of
--- a view at a place gives one message at the level `error` and writes the
--- whole error to the log. A failure at the same place gives nothing more.
function M.draw_failure(name: string, title: string, err: string): string
  local line = title .. " cannot draw: " .. M.failure(err)
  local key = name .. "\n" .. place(err)
  if not draw_failures[key] and not M.capped(err) then
    if draw_failures_count >= DRAW_FAILURES_KEPT then
      draw_failures, draw_failures_count = {}, 0
    end
    draw_failures[key], draw_failures_count = true, draw_failures_count + 1
    api.log(name .. " cannot draw: " .. tostring(err), "error")
    M.notify(line, "error")
  end
  return line
end

M.STOPPED = "the Lua heap is over its cap: the callback was stopped"
M.REFUSED = "the Lua heap is full: the callback did not start"

--- Whether `err` is a stop of the cap of the Lua heap, also with a
--- traceback after it.
function M.capped(err: string): boolean
  return type(err) == "string" and (err:find(M.STOPPED, 1, true) == 1 or err:find(M.REFUSED, 1, true) == 1)
end

--- The handler of `xpcall`: the error and its traceback, or a stop of the
--- cap of the Lua heap as it is.
function M.traceback(err: string): string
  if M.capped(err) then
    return err
  end
  return debug.traceback(err)
end

--- Call a function. If it fails, show the error as a message and do not
--- raise it. Returns true and the results of the function, or false and the error.
--- The message is the first lines of the error (`paw.failure`). The log
--- keeps the list of calls.
function M.try<A, R>(fn: function(...: A): (R...), ...: A): boolean, R...
  local result = {lua51.xpcall(fn, M.traceback, ...)}
  local err = not result[1] and tostring(result[2])
  if err and not M.capped(err) then
    local short = M.failure(err)
    if short ~= err then
      api.log(err, "error")
    end
    M.notify(short, "error")
  end
  return (lua51.unpack as function({boolean | R}): (boolean, R...))(result as {boolean | R})
end

return M
