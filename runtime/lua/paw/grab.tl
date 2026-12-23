--- The grabs of the keys: a stack for each seat. A prompt, a menu, insert
--- mode of a text buffer, a wait for a controller and an extension each push
--- a grab, and the grab on top takes every key and every pasted text. A
--- grab that goes gives the keys to the grab below it, wherever it was in
--- the stack. paw ends grabs from outside only through `cancel_over`, and
--- each grab says how it ends then (`cancel`).
local events = require("paw.events")
local registry = require("paw.registry")
local seats = require("paw.seats")

local record M
  --- A function that takes a key, or a pasted text with `pasted`.
  type Taker = function(key: string, pasted?: boolean)

  --- One grab of the keys of one seat.
  record Grab
    --- Takes each key while the grab is on top.
    key: M.Taker
    --- Runs when paw ends the grab from outside (`cancel_over`), after the
    --- grab left the stack. Nil: the grab only goes.
    cancel: function()
    --- Whether the grab takes the Alt key `key` as it is. Another Alt key
    --- comes as `<Esc>` and the key. Nil: it takes none.
    takes_alt: function(key: string): boolean
    --- The seat whose keys the grab takes.
    seat: integer
    --- Take the grab off the stack of its seat. It does nothing when the
    --- grab is not on it.
    release: function(self: Grab)
  end
end

--- The grabs of each seat, the first at the bottom.
local stacks: {integer: {M.Grab}} = {}

local function stack_of(seat: integer): {M.Grab}
  local stack = stacks[seat]
  if not stack then
    stack = {}
    stacks[seat] = stack
  end
  return stack
end

local function index_of(stack: {M.Grab}, grab: M.Grab): integer
  for i = #stack, 1, -1 do
    if stack[i] == grab then
      return i
    end
  end
end

local function release(grab: M.Grab)
  local stack = stacks[grab.seat]
  local i = stack and index_of(stack, grab)
  if i then
    table.remove(stack, i)
  end
end

--- Push a grab of the keys of the current seat: `key` takes each key and
--- each pasted text while the grab is on top. `cancel` runs when paw ends
--- the grab from outside.
function M.push(key: M.Taker, cancel?: function()): M.Grab
  local grab: M.Grab = {key = key, cancel = cancel, seat = seats.current, release = release}
  local stack = stack_of(seats.current)
  stack[#stack + 1] = grab
  return grab
end

--- The grab on top in the current seat, or nil.
function M.top(): M.Grab
  local stack = stacks[seats.current]
  return stack and stack[#stack]
end

--- True when `grab` is on the stack of its seat.
function M.held(grab: M.Grab): boolean
  local stack = grab and stacks[grab.seat]
  return stack ~= nil and index_of(stack, grab) ~= nil
end

--- End each grab of the current seat that is above `keep`: each one leaves
--- the stack, from the top, and then its `cancel` runs. With no `keep`, or
--- a `keep` that is not on the stack, every grab ends.
function M.cancel_over(keep?: M.Grab)
  local stack = stack_of(seats.current)
  local floor = keep and index_of(stack, keep) or 0
  while #stack > floor do
    local grab = table.remove(stack)
    if grab.cancel then
      grab.cancel()
    end
    floor = math.min(floor, #stack)
  end
end

--- The grab of each extension in each seat (`grab_keys`), so that the
--- unload of the extension takes them off.
local owned: registry.Registry<M.Grab> = registry.new(
  "key grabbers",
  "key grabbers",
  {
    changed = function(_: string, _: M.Grab, old: M.Grab)
      if old then
        old:release()
      end
    end,
  }
)

local function owned_key(seat: integer): string
  return "keys@" .. seat .. "@" .. (registry.owner and registry.owner() or "")
end

--- Take every key and every pasted text of the current seat until
--- `release_keys`. The extension that calls owns the grab: its unload
--- takes the grab off in each seat. A second call by the same extension in
--- the same seat replaces its grab, and puts it on top.
function M.grab_keys(key: M.Taker)
  local grab = M.push(key)
  owned:put(owned_key(seats.current), grab)
end

--- Take off the grab that the calling extension made with `grab_keys` in
--- the current seat. The grab below it has the keys again. Does nothing
--- when the extension holds no grab in this seat.
function M.release_keys()
  owned:remove(owned_key(seats.current))
end

events.on(
  events.event("seat.closing") as events.Event<events.Payload>,
  function()
    local seat = seats.current
    local prefix = "keys@" .. seat .. "@"
    for key in pairs(owned:entries()) do
      if key:sub(1, #prefix) == prefix then
        owned:remove(key)
      end
    end
    stacks[seat] = nil
  end
)

return M
