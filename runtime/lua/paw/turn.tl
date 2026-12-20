--- The end of a turn of the kernel, in one place: its steps in their order,
--- and the delivery of the change events. Each module that has work at the
--- end of a turn puts its function on its step (`on`), so that no module
--- above it lists the work by hand, and the order of the steps is the order
--- of `STEPS` (docs/reference/the-order-of-a-turn.md).
local api = require("paw.api")
local changes = require("paw.changes")
local derived = require("paw.derived")
local events = require("paw.events")
local kernel_events = require("paw.events.kernel")
local limit = require("paw.limit")
local messages = require("paw.messages")
local seats = require("paw.seats")
local timers = require("paw.timers")

local record M
  --- A step of the end of a turn. Each has one owner, which puts its
  --- function with `on`.
  enum Step
    "kernel commands"
    "events"
    "hooks"
    "after turn"
    "scenes"
    "state"
    "kernel keys"
    "collector"
    "key reader"
  end
end

--- The steps in their order, each with the name that the time limit and an
--- error give it. Hooks come before the scenes: `edit.before` may take the
--- turn back, and the scenes sent after it must show what stayed.
local STEPS: {{M.Step, string}} = {
  {"kernel commands", "the commands of the kernel"},
  {"events", "an event handler"},
  {"hooks", "the end of a turn"},
  {"after turn", "a function of paw.after_turn"},
  {"scenes", "sending scenes"},
  {"state", "sending the state"},
  {"kernel keys", "the keys for the kernel"},
  {"collector", "the collector"},
  {"key reader", "the reader of the keys"},
}

local work: {M.Step: function()} = {}

--- Put `fn` on the step `step` of the end of each turn. A second call for
--- one step replaces its function.
function M.on(step: M.Step, fn: function())
  work[step] = fn
end

local inputs: {function()} = {}

--- Call `fn` each time a turn has input of the user: a key, the pointer or
--- a call on the control socket. An event would change `paw.events.stamp`
--- at each key, and every view would draw again.
function M.on_input(fn: function())
  inputs[#inputs + 1] = fn
end

--- Tell the functions of `on_input` that this turn has input of the user.
function M.had_input()
  for _, fn in ipairs(inputs) do
    fn()
  end
end

local takers: {function(kernel_events.Changes)} = {}

--- Give `fn` each change list that the delivery takes, before the event
--- `changes`. A handler of `changes` would make the kernel send every
--- event, so the runtime modules that read each list take it here.
function M.on_changes(fn: function(kernel_events.Changes))
  takers[#takers + 1] = fn
end

--- The events of an input that the user played: what their handlers
--- change is the user's (the step input of a MIDI controller). The edits
--- before the handlers are pushed first, and theirs before they end, so
--- that each change has its own mark.
local USER_INPUTS: {string: boolean} = {["midi.in"] = true}

--- Deliver the change events of the edits pushed to the engine until now.
--- Handlers may edit the project and cause more events, so the delivery
--- goes round until it is quiet, with a limit in case two handlers keep
--- triggering each other. The kernel pushed the edits of the turn before
--- the first round. The edits of the handlers are pushed before each round
--- after it.
local function deliver_rounds()
  for round = 1, 64 do
    if round > 1 then
      api.flush()
    end
    local list = api.events_take()
    local count = changes.count(list)
    if count == 0 then
      return
    end
    derived.taken(list)
    for _, take in ipairs(takers) do
      take(list)
    end
    events.emit_named(kernel_events.changes, list)
    for i = 1, count do
      local name = list.name[i]
      if name == "changed" then
        messages.say_warnings()
        api.ui_redraw()
      elseif name == "transport.record" or name == "transport.recorded" or name == "transport.lost" then
        messages.say_warnings()
      end
      if events.heard(name) and USER_INPUTS[name] then
        local payload = changes.payload(list, i)
        api.flush()
        api.events_as_user(function() events.emit(name, payload); api.flush() end)
      elseif events.heard(name) then
        events.emit(name, changes.payload(list, i))
      end
    end
  end
  messages.notify("event handlers keep triggering each other; stopped delivering events for this turn", "error")
end

--- `deliver_rounds`, marked as one delivery for the kernel: what the
--- handlers change as a project opens is part of the opening.
local function deliver()
  api.events_deliver(deliver_rounds)
end

--- Push the edits made until now to the engine, and send their change
--- events. The kernel does this at the end of each turn. `paw.flush()`
--- makes handlers run sooner.
function M.flush()
  api.flush()
  deliver()
end

M.on("events", deliver)
M.on("after turn", function() timers.run_after_turn(M.flush) end)

--- The steps that give the kernel the state of one seat. They run in the
--- seat of the end of the turn, and again in each other seat in which Lua
--- ran in the turn.
local SEAT_STEPS: {M.Step: boolean} = {["kernel keys"] = true, ["key reader"] = true}

--- The first step whose messages are side messages of the report of the
--- turn (`paw.api.message_turn_ends`): the commands of the kernel are
--- still the action of the input.
local SIDE_FROM: M.Step = "events"

--- Run the steps of `STEPS` for which `wanted` is true, in order, each
--- with the time limit. A step that fails does not stop the steps after
--- it.
local function run(wanted: function(M.Step): boolean)
  for _, step in ipairs(STEPS) do
    if step[1] == SIDE_FROM then
      api.message_turn_ends()
    end
    local fn = work[step[1]]
    if fn and wanted(step[1]) then
      messages.try(function() limit.named(step[2], fn) end)
    end
  end
end

local function every(): boolean
  return true
end

local function of_seat(step: M.Step): boolean
  return SEAT_STEPS[step]
end

local function close_seat()
  run(of_seat)
end

--- Run each step of the end of a turn. Then run the steps of one seat in
--- each seat of `others` (the seats in which Lua ran in the turn) that is
--- open and is not the current seat: the input of an attached terminal
--- runs in its own seat, and the turn ends in the seat of the instance.
function M.close(others?: {integer})
  run(every)
  for _, seat in ipairs(others or {}) do
    if seat ~= seats.current and (seat == 0 or seats.has(seat)) then
      seats.within(seat, close_seat)
    end
  end
end

return M
