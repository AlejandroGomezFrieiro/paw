-- Controller learn: a knob, fader or wheel of a MIDI controller moves a
-- part's fader or pan, or a parameter of a device, and a pad or a button
-- runs a command or presses a button that an extension adds.
--
--   :learn                 -- for what was moved last: then move the controller
--   :learn volume          -- the selected part's fader (or `pan`, or a parameter's name)
--   :learn command undo    -- a button that runs a command line
--   :learn.list            -- what is bound; choose one to take it away
--   :learn.remove 2        -- take the second away
--   paw.learn.bind({ cc = 74, channel = 1 }, { part = t.id, target = "param", device = d.id, param = "cutoff" })
--
-- The bindings belong to the project (`project.meta.learn`): they name its
-- parts and devices, are saved with it and undone like any edit. A move
-- from the controller is a move like any other: it writes automation when
-- the part's mode says so, and a sweep of it is one undo step.
--
-- A controller is where it was left, the song is not: so a control only
-- takes hold of its target once it has reached the target's value
-- (`paw.opt.learn_pickup`, on by default), instead of jumping it there.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local songmaster = require("paw.songmaster")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local commands = require("paw.commands")
local options = require("paw.options")
local registry = require("paw.registry")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type partial = require("paw.partial")
local type CursorModule = require("paw.cursor")
local type UiModule = require("paw.ui")
local type PickModule = require("paw.pick")

--- The part of `paw.params` (paw/params.lua) that learn calls: a value of
--- a parameter as a fraction of its range (0 to 1), and back.
local record Params
  fraction: function(p: types.ParamInfo, value: number): number
  from_fraction: function(p: types.ParamInfo, fraction: number): number
end

--- The part of `paw.fx` (paw/fx.lua) that learn sets: `:param.last learn`
--- calls `learn`.
local record Fx
  learn: function(device: integer, param: string)
end

local record Paw is partial.Paw
  cursor: CursorModule
  ui: UiModule
  pick: PickModule
  params: Params
  fx: Fx
end
local paw = (_G as {string: Paw}).paw

local type Context = contracts.CommandContext
local type Result = contracts.CommandResult

--- The kind of a controller: a controller number, a key or a pad, the
--- pitch wheel, or the pressure of the channel.
local enum SourceKind
  "cc"
  "note"
  "bend"
  "pressure"
end

--- What a controller moves or presses. `target` is "volume", "pan",
--- "param", or the name of a trigger (`M.trigger`). `part` names the part
--- (nil for a trigger that needs none), `device` and `param` a parameter,
--- `slot` a number that a trigger keeps (such as a row), and `command` the
--- command line of a `command` target.
local interface Target
  part: integer
  target: string
  device: integer
  param: string
  slot: integer
  command: string
end

--- A binding as `project.meta.learn` keeps it: the controller (`source`,
--- `number`, and `channel`, nil for every channel) and its target.
local record Binding is Target
  source: SourceKind
  number: integer
  channel: integer
end

--- The controller of a `midi.in` event that can move something, with its
--- value from 0 to 1.
local record Controller
  source: SourceKind
  number: integer
  channel: integer
  value: number
end

--- A controller as `M.bind` takes it: `{ cc = 74 }`, `{ note = 36 }`,
--- `{ bend = true }` or `{ pressure = true }`, with `channel` (1 to 16) or
--- without for every channel. `source` and `number` can name it too.
local record BindSource
  cc: integer
  note: integer
  bend: boolean
  pressure: boolean
  channel: integer
  source: SourceKind
  number: integer
end

--- A kind of target that a button or a pad presses (`M.trigger`).
local record Trigger
  press: function(b: Binding, down: boolean)
  name: function(t: Target): string
  check: function(t: Target)
  words: {string}
  target_for: function(word: string, part: integer, text: string): Target
  under_cursor: function(focused: string): Target
  verb: string
end

--- What learn keeps of each binding, by `key`: the last position received,
--- the position that it set, whether the control has hold of its target,
--- and whether its button is down.
local record Hold
  last: number
  set: number
  held: boolean
  down: boolean
end

--- A row of `:learn.list`.
local record ListItem
  text: string
  index: integer
end

--- The part of the devices view that learn reads: the parameter of the
--- row under the cursor.
local record DeviceRef
  id: integer
end
local record ParamRow
  device: DeviceRef
  param: types.ParamInfo
end
local record DevicesPanel
  row: integer
  rows: function(self: DevicesPanel): {ParamRow}
end

--- The fader and the pan of a part when learn looked last.
local record Seen
  volume: number
  pan: number
end

local record M
  type Target = Target
  type Binding = Binding
  type Controller = Controller
  type BindSource = BindSource
  type Trigger = Trigger
  --- What waits for a controller: the target that `:learn` asked for.
  learning: Target
  --- What moved last: the target of `:learn` with no word.
  last: Target
  --- The kinds of target that a button or a pad presses, by name.
  triggers: registry.Registry<Trigger>
end

local pickup = options.define("learn_pickup", true)

local part_number = api.part_get as function(integer, string): number
local set_part_number = api.part_set as function(integer, string, number)
local set_project_meta = api.project_set as function(string, types.Meta)

local hold: {string: Hold} = {}

--- The bindings of the project, in order.
function M.bindings(): {Binding}
  local list = api.project_get().meta.learn
  return list is table and list as {Binding} or {}
end

local bound_params: {string: boolean}

--- The parameters that a controller moves, as a set: the key is the device
--- id, a colon and the parameter key. The set is read once and kept until
--- the project changes, so a view can look up each row of a frame.
function M.bound_params(): {string: boolean}
  if not bound_params then
    bound_params = {}
    for _, b in ipairs(M.bindings()) do
      if b.target == "param" then
        bound_params[b.device .. ":" .. b.param] = true
      end
    end
  end
  return bound_params
end

local function save(list: {Binding})
  bound_params = nil
  local meta = api.project_get().meta
  meta.learn = #list > 0 and list or nil
  set_project_meta("meta", meta)
end

--- A controller as text: "CC 74 ch 1", "pitch wheel ch 2", "note 36 ch 10".
function M.source_name(b: Binding): string
  local what: string
  if b.source == "cc" then
    what = "CC " .. b.number
  elseif b.source == "note" then
    what = "note " .. b.number
  elseif b.source == "bend" then
    what = "pitch wheel"
  else
    what = "pressure"
  end
  return b.channel and (what .. " ch " .. b.channel) or what
end

-- What a button or a pad does rather than moves: kinds of target that
-- extensions add with `paw.learn.trigger` (the clip launcher adds `launch`,
-- `scene` and `stop`). A binding to a kind that no loaded extension adds
-- stays in the project and does nothing.
M.triggers = registry.new("triggers", "controller buttons")

--- Add a kind of target that a button or a pad presses: `spec` has
--- `press(binding, down)` (down is false when it is let go), `name(target)`
--- (the text of `:learn.list`), and optionally `check(target)` (an error for
--- a target that is not right), `words` (the words of `:learn` that name it),
--- `target_for(word, part, text)` (the target of a word, or nil: `word` is
--- the text of `:learn` in lower case, `text` as it was typed) and
--- `under_cursor(focused)` (the target under the cursor of a view, or nil)
--- and `verb` (what the messages say that the button does, "presses" when
--- it has none). A target can keep a number in `slot`, such as a row.
function M.trigger(name: string, spec: Trigger)
  assert(
    type(name) == "string" and type(spec) == "table" and type(spec.press) == "function",
    "paw.learn.trigger(name, { press = function(binding, down) ... end, name = ... })"
  )
  M.triggers:put(name, spec)
end

--- True if you press a target, and do not move it.
function M.is_trigger(target: Target): boolean
  return M.triggers:get(target.target) ~= nil
end

--- What a controller does to a target, in the messages: "moves" a control,
--- and the verb of a trigger ("presses" when it has none).
function M.verb(target: Target): string
  local trigger = M.triggers:get(target.target)
  if not trigger then
    return "moves"
  end
  return trigger.verb or "presses"
end

--- True if `line` names a command that paw has now. A line that starts
--- with a range is not checked here: the press reads its range.
local function known_command(line: string): boolean
  local name = commands.parse(line)
  if not name then
    return false
  end
  return commands.specs:get(name) ~= nil or commands.main(name) ~= nil or commands.range(line) ~= nil
end

--- Run the command line of a binding as one undo step of its own, and say
--- why when it fails: the handler of `midi.in` says nothing.
local function run_bound_command(b: Binding)
  api.undo_checkpoint()
  local ok, err = pcall(commands.exec, b.command) as (boolean, string)
  api.undo_checkpoint()
  if not ok then
    paw.notify("learn: " .. M.source_name(b) .. " runs `:" .. b.command .. "`: " .. tostring(err), "error")
  end
end

M.trigger(
  "command",
  {
    press = function(b: Binding, down: boolean)
      if down then
        run_bound_command(b)
      end
    end,
    name = function(t: Target): string
      local text = ":" .. t.command
      return known_command(t.command) and text or text .. " (no such command now)"
    end,
    check = function(t: Target)
      assert(
        type(t.command) == "string" and t.command:match("%S") ~= nil,
        "a command target names its `command`, a command line such as `transport.toggle`"
      )
    end,
    words = {"command"},
    verb = "runs",
    target_for = function(word: string, _: integer, text: string): Target
      if word ~= "command" and not word:match("^command%s") then
        return nil
      end
      local line = text:match("^%s*%S+%s*(.-)%s*$")
      if line == "" then
        error("say which command: `:learn command transport.toggle`", 0)
      end
      if not known_command(line) then
        error(commands.unknown((commands.parse(line))), 0)
      end
      local target: Target = {target = "command", command = line}
      return target
    end,
  }
)

--- What a binding moves, as text: "Lead › volume", "Lead › Filter › Cutoff".
function M.target_name(t: Target): string
  local trigger = M.triggers:get(t.target)
  if trigger then
    local ok, text = pcall(trigger.name, t) as (boolean, string)
    return ok and tostring(text) or "(" .. t.target .. ": " .. tostring(text) .. ")"
  end
  local ok, part = pcall(api.part_get, t.part) as (boolean, types.Part)
  if not ok then
    return "(a part that is gone)"
  end
  if t.target ~= "volume" and t.target ~= "pan" and t.target ~= "param" then
    return part.name .. " › " .. t.target .. " (no loaded extension presses it)"
  end
  if t.target ~= "param" then
    return part.name .. " › " .. t.target
  end
  local found, device = pcall(api.device_get, t.device) as (boolean, types.Device)
  if not found then
    return part.name .. " › (a device that is gone)"
  end
  for _, p in ipairs(device.param_info) do
    if p.key == t.param then
      return part.name .. " › " .. device.name .. " › " .. p.name
    end
  end
  return part.name .. " › " .. device.name .. " › " .. tostring(t.param)
end

local function same_target(a: Target, b: Target): boolean
  return a.part == b.part
    and a.target == b.target
    and a.device == b.device
    and a.param == b.param
    and a.slot == b.slot
    and a.command == b.command
end

local function key(b: Binding): string
  return table.concat(
    {
      b.source,
      tostring(b.number or ""),
      tostring(b.channel or ""),
      tostring(b.part or ""),
      b.target,
      tostring(b.device or ""),
      b.param or "",
      tostring(b.slot or ""),
      b.command or "",
    },
    ":"
  )
end

--- The controller of a `midi.in` event that can move something, or nil.
function M.source(event: types.MidiEvent): Controller
  if event.type == "cc" then
    return {source = "cc", number = event.number, channel = event.channel, value = event.value}
  elseif event.type == "bend" then
    return {source = "bend", channel = event.channel, value = (event.value + 1) / 2}
  elseif event.type == "pressure" and not event.key then
    return {source = "pressure", channel = event.channel, value = event.value}
  elseif event.type == "note_on" or event.type == "note_off" then
    -- A key or a pad: pressed is 1, let go 0. Only buttons are bound to them.
    return {source = "note", number = event.pitch, channel = event.channel, value = event.type == "note_on" and 1 or 0}
  end
end

local function check(target: Target)
  assert(type(target) == "table", "a target is a table")
  if M.is_trigger(target) then
    if target.part then
      api.part_get(target.part)
    end
    local trigger = M.triggers:get(target.target)
    if trigger.check then
      trigger.check(target)
    end
    return
  end
  assert(target.part, "a target names its part")
  api.part_get(target.part)
  if target.target == "param" then
    local device = api.device_get(target.device)
    assert(device.part == target.part, "the device is not on that part")
    local found = false
    for _, p in ipairs(device.param_info) do
      found = found or p.key == target.param
    end
    assert(found, "the device has no parameter `" .. tostring(target.param) .. "`")
  elseif target.target ~= "volume" and target.target ~= "pan" then
    local names: {string} = {}
    for name in pairs(M.triggers:entries()) do
      names[#names + 1] = "`" .. name .. "`"
    end
    table.sort(names)
    error(
      "a controller moves `volume`, `pan` or a `param`"
        .. (#names > 0 and (", or presses " .. table.concat(names, ", ")) or ""),
      3
    )
  end
end

local function source_kind(source: BindSource): SourceKind
  if source.cc then
    return "cc"
  elseif source.note then
    return "note"
  elseif source.bend then
    return "bend"
  elseif source.pressure then
    return "pressure"
  end
  return source.source
end

--- Bind a controller to a target, in place of whatever moved that target
--- before. Returns the binding.
function M.bind(source: BindSource, target: Target): Binding
  check(target)
  local b: Binding = {
    source = source_kind(source),
    number = source.cc or source.note or source.number,
    channel = source.channel,
    part = target.part,
    target = target.target or "volume",
    device = target.device,
    param = target.param,
    slot = target.slot,
    command = target.command,
  }
  assert(
    b.source == "cc" or b.source == "bend" or b.source == "pressure" or b.source == "note",
    "a controller is `cc`, `note`, `bend` or `pressure`"
  )
  assert(
    b.source ~= "note" or M.is_trigger(b),
    "a key or a pad presses a button (such as the clip launcher's); it moves nothing"
  )
  if b.source == "cc" or b.source == "note" then
    assert(
      type(b.number) == "number" and b.number >= 0 and b.number <= 127, "controller and note numbers go from 0 to 127"
    )
  end
  local list: {Binding} = {}
  for _, old in ipairs(M.bindings()) do
    if not same_target(old, b) then
      list[#list + 1] = old
    end
  end
  list[#list + 1] = b
  save(list)
  return b
end

--- Take a binding away: by its place in `bindings()`, or everything that
--- moves a target. Returns how many went.
function M.unbind(which: integer | Target): integer
  local list: {Binding} = {}
  local gone = 0
  for i, b in ipairs(M.bindings()) do
    local hit: boolean
    if which is integer then
      hit = i == which
    else
      hit = same_target(b, which)
    end
    if hit then
      gone = gone + 1
    else
      list[#list + 1] = b
    end
  end
  if gone > 0 then
    save(list)
  end
  return gone
end

--- Forget every controller binding.
function M.clear()
  if #M.bindings() > 0 then
    save({})
  end
end

--- What moves a target: its binding, or nil.
function M.bound(target: Target): Binding
  for _, b in ipairs(M.bindings()) do
    if same_target(b, target) then
      return b
    end
  end
end

-- A fader's travel: silence at the bottom, then -60 dB to +6 dB.
local function fader_db(f: number): number
  return f <= 0.001 and -120 or -60 + 66 * f
end
local function fader_fraction(db: number): number
  return db <= -60 and 0 or math.min(1, (db + 60) / 66)
end

local function param_of(b: Binding): types.ParamInfo
  for _, p in ipairs(api.device_get(b.device).param_info) do
    if p.key == b.param then
      return p
    end
  end
end

--- Where a binding's target is now, 0 to 1.
local function position(b: Binding): number
  if b.target == "volume" then
    return fader_fraction(part_number(b.part, "volume"))
  end
  if b.target == "pan" then
    return (part_number(b.part, "pan") + 1) / 2
  end
  local p = param_of(b)
  return p and paw.params.fraction(p, api.device_get(b.device).params[b.param]) or 0
end

local function move(b: Binding, f: number)
  if b.target == "volume" then
    set_part_number(b.part, "volume", fader_db(f))
  elseif b.target == "pan" then
    local pan = f * 2 - 1
    -- The middle of a knob with 128 steps is not quite the middle.
    set_part_number(b.part, "pan", math.abs(pan) < 0.02 and 0 or pan)
  else
    local p = param_of(b)
    if p then
      api.device_set_param(b.device, b.param, paw.params.from_fraction(p, f))
    end
  end
end

local function hold_of(b: Binding): Hold
  local state = hold[key(b)] or {}
  hold[key(b)] = state
  return state
end

--- A controller moved to `f` (0 to 1): move what it is bound to.
local function apply(b: Binding, f: number)
  local state = hold_of(b)
  local now = position(b)
  -- Moved by something else since: the control has to catch it again.
  if state.set and math.abs(now - state.set) > 0.02 then
    state.held = false
  end
  if not state.held and pickup:get() then
    local reached = math.abs(f - now) <= 0.04 or (state.last ~= nil and (state.last - now) * (f - now) <= 0)
    state.last = f
    if not reached then
      return
    end
  end
  state.held, state.last = true, f
  move(b, f)
  state.set = position(b)
end

--- A button pressed (`f` 0.5 or more: a note on, a CC up) or let go: press
--- what it is bound to, once for each press.
local function press(b: Binding, f: number)
  local state = hold_of(b)
  local down = f >= 0.5
  if down == (state.down or false) then
    return
  end
  state.down = down
  M.triggers:get(b.target).press(b, down)
end

--- Wait for the next controller move and bind it to `target` (or to what
--- was moved last).
function M.start(target: Target)
  target = target or M.last
  if not target then
    return paw.notify("learn: move a fader, a pan or a parameter first, or say which: `:learn volume`", "warn")
  end
  check(target)
  M.learning = target
  api.ui_redraw()
  paw.notify(
    "learn: "
      .. (M.is_trigger(target) and "press a pad or a button" or "move a knob or fader")
      .. " of the controller for "
      .. M.target_name(target)
      .. " (`:learn.cancel` gives up)"
  )
end

--- Stop the wait for a controller to learn.
function M.cancel()
  if M.learning then
    paw.notify("learn: given up")
  end
  M.learning = nil
  api.ui_redraw()
end

events.on(
  kernel.midi_in,
  function(event: types.MidiEvent)
    local source = M.source(event)
    if not source then
      return
    end
    if M.learning then
      local target = M.learning
      local trigger = M.is_trigger(target)
      -- A key binds only a button, and a button is learned from its press,
      -- not from its letting go.
      if (source.source == "note" and not trigger) or (trigger and source.value < 0.5) then
        return
      end
      M.learning = nil
      local given: BindSource = {source = source.source, number = source.number, channel = source.channel}
      local ok, b = pcall(M.bind, given, target) as (boolean, Binding)
      if not ok then
        return paw.notify("learn: " .. tostring(b), "error")
      end
      -- It is where it is: no waiting for it to reach the target, and the
      -- press that taught it launches nothing.
      hold[key(b)] = {held = true, last = source.value, down = trigger}
      paw.notify(M.source_name(b) .. " now " .. M.verb(b) .. " " .. M.target_name(b))
      api.ui_redraw()
      return
    end
    for _, b in ipairs(M.bindings()) do
      if b.source == source.source and b.number == source.number and (not b.channel or b.channel == source.channel) then
        -- A target that is gone is passed over; `:learn.list` shows it.
        pcall(M.is_trigger(b) and press or apply, b, source.value)
      end
    end
  end
)

-- What was moved last, for `:learn` without a word. Parameters say so
-- themselves; a fader or pan is found by what changed on its part.
events.on(
  kernel.param_touched,
  function(e: kernel.ParamTouched)
    local ok, device = pcall(api.device_get, e.device) as (boolean, types.Device)
    if ok then
      local target: Target = {part = device.part, target = "param", device = e.device, param = e.param}
      M.last = target
    end
  end
)

local seen: {integer: Seen} = {}

local function look(id: integer)
  local ok, volume = pcall(part_number, id, "volume") as (boolean, number)
  if not ok then
    seen[id] = nil
    return
  end
  local was = seen[id]
  local now: Seen = {volume = volume, pan = part_number(id, "pan")}
  seen[id] = now
  if not was then
    return
  end
  if was.volume ~= now.volume then
    local target: Target = {part = id, target = "volume"}
    M.last = target
  end
  if was.pan ~= now.pan then
    local target: Target = {part = id, target = "pan"}
    M.last = target
  end
end
local function look_all()
  seen = {}
  for _, id in ipairs(api.part_list({all = true})) do
    look(id)
  end
  look(songmaster.id())
end
events.on(
  kernel.part_changed,
  function(e: kernel.PartChange)
    for _, field in ipairs(e.fields or {}) do
      if field == "volume" or field == "pan" then
        return look(e.id)
      end
    end
  end
)
events.on(
  kernel.part_added,
  function(e: kernel.PartId)
    if e.id then
      look(e.id)
    end
  end
)
events.on(kernel.project_changed, function(_: kernel.Nothing) bound_params = nil end)
events.on(
  kernel.project_loaded,
  function(_: kernel.Loaded) bound_params = nil; M.learning, M.last, hold = nil, nil, {}; look_all() end
)
events.on(events.startup, function(_: events.Payload) look_all() end)

--- The target that the text of `:learn` names: a trigger's word, or on
--- the selected part "volume", "pan", or a parameter of one of its devices
--- by key or name.
function M.target_for(text: string): Target
  local part = paw.cursor.part_id()
  local word = text:lower()
  for _, trigger in pairs(M.triggers:entries()) do
    local target = trigger.target_for and trigger.target_for(word, part, text)
    if target then
      return target
    end
  end
  if not part then
    error("no part selected", 0)
  end
  if word == "volume" or word == "pan" then
    local target: Target = {part = part, target = word}
    return target
  end
  for _, id in ipairs(api.part_get(part).devices) do
    for _, p in ipairs(api.device_get(id).param_info) do
      if p.key:lower() == word or p.name:lower() == word then
        local target: Target = {part = part, target = "param", device = id, param = p.key}
        return target
      end
    end
  end
  error("the selected part has no parameter `" .. word .. "`", 0)
end

--- What the keyboard is on, if that is something a controller can move:
--- the parameter under the devices view's cursor, the mixer's fader.
function M.under_cursor(): Target
  local ui = paw.ui
  if ui.focused == "inspector" then
    local panel = ui.views:get("inspector") as DevicesPanel
    local row = panel:rows()[panel.row]
    if row and row.param then
      local target: Target = {
        part = api.device_get(row.device.id).part,
        target = "param",
        device = row.device.id,
        param = row.param.key,
      }
      return target
    end
  elseif ui.focused == "mixer" then
    local part = paw.cursor.part_id()
    if part then
      local target: Target = {part = part, target = "volume"}
      return target
    end
  end
  for _, trigger in pairs(M.triggers:entries()) do
    local target = trigger.under_cursor and trigger.under_cursor(ui.focused)
    if target then
      return target
    end
  end
end

--- The words after the name of a command, as one text: nil when there are none.
local function text_of(ctx: Context): string
  local words: {string} = {}
  for i, word in ipairs(ctx.args) do
    words[i] = tostring(word)
  end
  local text = table.concat(words, " ")
  return text:match("%S") and text or nil
end

local function complete_learn(text: string): {string | contracts.CompleteCandidate}
  local out: {string | contracts.CompleteCandidate} = {}
  local line = text:match("^command%s+(.*)$")
  if line then
    for _, entry in ipairs(commands.complete(line)) do
      out[#out + 1] = "command " .. entry.text
    end
    return out
  end
  out[1], out[2] = "volume", "pan"
  for _, trigger in pairs(M.triggers:entries()) do
    for _, word in ipairs(trigger.words or {}) do
      out[#out + 1] = word
    end
  end
  local part = paw.cursor.part_id()
  for _, id in ipairs(part and api.part_get(part).devices or {}) do
    for _, p in ipairs(api.device_get(id).param_info) do
      out[#out + 1] = p.key
    end
  end
  return out
end

local function param_target(device: integer, param: string): Target
  local target: Target = {part = api.device_get(device).part, target = "param", device = device, param = param}
  return target
end

commands.define(
  "learn",
  function(ctx: Context): Result
    local text = text_of(ctx)
    M.start(text and M.target_for(text) or M.under_cursor() or M.last)
  end,
  {
    desc = "Bind a MIDI controller: `learn` for what was moved last, `learn volume`, `learn pan`, `learn cutoff`, `learn command transport.toggle`, then move the controller or press the pad",
    raw = true,
    complete = complete_learn,
  }
)
commands.define("learn.cancel", function(_: Context): Result M.cancel() end, {desc = "Stop waiting for a controller"})
-- For a frontend's menus, which know the device and the parameter.
commands.define(
  "learn.param",
  function(ctx: Context): Result
    M.start(param_target(math.tointeger(tonumber(ctx.args[1])), tostring(ctx.args[2])))
  end,
  {desc = "Bind a MIDI controller to a parameter of a device, by their ids: `learn.param 12 cutoff`"}
)
-- `:param.last learn` (paw.fx) learns the parameter touched last.
--- Learn a controller for a device's parameter: the next one moved moves it.
paw.fx.learn = function(device: integer, param: string) M.start(param_target(device, param)) end
commands.define(
  "learn.remove",
  function(ctx: Context): Result
    local text = text_of(ctx)
    local which = math.tointeger(tonumber(text))
    if not which then
      local target = text and M.target_for(text) or M.under_cursor() or M.last
      if not target or M.unbind(target) == 0 then
        return paw.notify("learn: no controller moves that", "warn")
      end
      return paw.notify("learn: nothing " .. M.verb(target) .. " " .. M.target_name(target) .. " now")
    end
    local b = M.bindings()[which]
    if not b then
      return paw.notify("learn: there are " .. #M.bindings() .. " bindings", "warn")
    end
    M.unbind(which)
    paw.notify("learn: " .. M.source_name(b) .. " no longer " .. M.verb(b) .. " " .. M.target_name(b))
  end,
  {
    desc = "Take a controller binding away: `learn.remove 2` (as `learn.list` numbers them), `learn.remove volume`",
    raw = true,
  }
)
commands.define(
  "learn.clear",
  function(_: Context): Result M.clear(); paw.notify("learn: every controller binding is gone") end,
  {desc = "Take every controller binding away"}
)
commands.define(
  "learn.list",
  function(_: Context): Result
    local list = M.bindings()
    if #list == 0 then
      return paw.notify("learn: no controller is bound; `:learn` binds one")
    end
    local items: {ListItem} = {}
    for i, b in ipairs(list) do
      items[i] = {text = string.format("%d  %-18s → %s", i, M.source_name(b), M.target_name(b)), index = i}
    end
    local source: contracts.PickSource<ListItem> = {
      title = "Controllers (<CR> takes one away)",
      items = items,
      on_choose = function(item: ListItem) commands.run("learn.remove", {item.index}) end,
    }
    paw.pick(source)
  end,
  {desc = "List the controller bindings; choosing one takes it away"}
)

return M
