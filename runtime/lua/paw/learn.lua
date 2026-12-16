-- Controller learn: a knob, fader or wheel of a MIDI controller moves a
-- part's fader or pan, or a parameter of a device.
--
--   :learn                 -- for what was moved last: then move the controller
--   :learn volume          -- the selected part's fader (or `pan`, or a parameter's name)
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
local api = paw.api
local songmaster = require("paw.songmaster")
local M = {}

paw.option.define("learn_pickup", true)

-- What is waiting for a controller: the target `:learn` was asked for.
M.learning = nil
-- What was moved last: { part, target, device, param }.
M.last = nil

-- Per binding, by `key`: the last position received and whether the control
-- has hold of its target.
local hold = {}

--- The bindings: { { source, channel, number, part, target, device, param }, ... }.
function M.bindings()
  local list = api.project_get().meta.learn
  return type(list) == "table" and list or {}
end

local bound_params

--- The parameters that a controller moves, as a set: the key is the device
--- id, a colon and the parameter key. The set is read once and kept until
--- the project changes, so a view can look up each row of a frame.
function M.bound_params()
  if not bound_params then
    bound_params = {}
    for _, b in ipairs(M.bindings()) do
      if b.target == "param" then bound_params[b.device .. ":" .. b.param] = true end
    end
  end
  return bound_params
end

local function save(list)
  bound_params = nil
  local meta = api.project_get().meta
  meta.learn = #list > 0 and list or nil
  api.project_set("meta", meta)
end

--- A controller as text: "CC 74 ch 1", "pitch wheel ch 2", "note 36 ch 10".
function M.source_name(b)
  local what = b.source == "cc" and ("CC " .. b.number)
    or b.source == "note" and ("note " .. b.number)
    or b.source == "bend" and "pitch wheel"
    or "pressure"
  return b.channel and (what .. " ch " .. b.channel) or what
end

-- What a button or a pad does rather than moves: kinds of target that
-- extensions add with `paw.learn.trigger` (the clip launcher adds `launch`,
-- `scene` and `stop`). A binding to a kind that no loaded extension adds
-- stays in the project and does nothing.
M.triggers = require("paw.registry").new("triggers", "controller buttons")

--- Add a kind of target that a button or a pad presses: `spec` has
--- `press(binding, down)` (down is false when it is let go), `name(target)`
--- (the text of `:learn.list`), and optionally `check(target)` (an error for
--- a target that is not right), `words` (the words of `:learn` that name it),
--- `target_for(word, part, text)` (the target of a word, or nil: `word` is
--- the text of `:learn` in lower case, `text` as it was typed) and
--- `under_cursor(focused)` (the target under the cursor of a view, or nil).
--- A target can keep a number in `slot`, such as a row.
function M.trigger(name, spec)
  assert(
    type(name) == "string" and type(spec) == "table" and type(spec.press) == "function",
    "paw.learn.trigger(name, { press = function(binding, down) ... end, name = ... })"
  )
  M.triggers:put(name, spec)
end

--- True if you press a target, and do not move it.
function M.is_trigger(target) return M.triggers:get(target.target) ~= nil end

--- True if `line` names a command that paw has now. A line that starts
--- with a range is not checked here: the press reads its range.
local function known_command(line)
  local commands = paw.commands
  local name = commands.parse(line)
  if not name then return false end
  return commands.specs:get(name) ~= nil or commands.main(name) ~= nil or commands.range(line) ~= nil
end

--- Run the command line of a binding as one undo step of its own, and say
--- why when it fails: the handler of `midi.in` says nothing.
local function run_bound_command(b)
  api.undo_checkpoint()
  local ok, err = pcall(paw.commands.exec, b.command)
  api.undo_checkpoint()
  if not ok then
    paw.notify("learn: " .. M.source_name(b) .. " runs `:" .. b.command .. "`: " .. tostring(err), "error")
  end
end

M.trigger("command", {
  press = function(b, down)
    if down then run_bound_command(b) end
  end,
  name = function(t)
    local text = ":" .. t.command
    return known_command(t.command) and text or text .. " (no such command now)"
  end,
  check = function(t)
    assert(
      type(t.command) == "string" and t.command:match("%S"),
      "a command target names its `command`, a command line such as `transport.toggle`"
    )
  end,
  words = { "command" },
  target_for = function(word, _, text)
    if word ~= "command" and not word:match("^command%s") then return end
    local line = text:match("^%s*%S+%s*(.-)%s*$")
    if line == "" then error("say which command: `:learn command transport.toggle`", 0) end
    if not known_command(line) then error(paw.commands.unknown(paw.commands.parse(line)), 0) end
    return { target = "command", command = line }
  end,
})

--- What a binding moves, as text: "Lead › volume", "Lead › Filter › Cutoff".
function M.target_name(t)
  local trigger = M.triggers:get(t.target)
  if trigger then
    local ok, text = pcall(trigger.name, t)
    return ok and tostring(text) or "(" .. t.target .. ": " .. tostring(text) .. ")"
  end
  local ok, part = pcall(api.part_get, t.part)
  if not ok then return "(a part that is gone)" end
  if t.target ~= "volume" and t.target ~= "pan" and t.target ~= "param" then
    return part.name .. " › " .. t.target .. " (no loaded extension presses it)"
  end
  if t.target ~= "param" then return part.name .. " › " .. t.target end
  local found, device = pcall(api.device_get, t.device)
  if not found then return part.name .. " › (a device that is gone)" end
  for _, p in ipairs(device.param_info) do
    if p.key == t.param then return part.name .. " › " .. device.name .. " › " .. p.name end
  end
  return part.name .. " › " .. device.name .. " › " .. tostring(t.param)
end

local function same_target(a, b)
  return a.part == b.part
    and a.target == b.target
    and a.device == b.device
    and a.param == b.param
    and a.slot == b.slot
    and a.command == b.command
end

local function key(b)
  return table.concat({
    b.source,
    b.number or "",
    b.channel or "",
    b.part or "",
    b.target,
    b.device or "",
    b.param or "",
    b.slot or "",
    b.command or "",
  }, ":")
end

--- The source of a `midi.in` event that can move something, or nil:
--- { source, number, channel, value } with the value from 0 to 1.
function M.source(event)
  if event.type == "cc" then
    return { source = "cc", number = event.number, channel = event.channel, value = event.value }
  elseif event.type == "bend" then
    return { source = "bend", channel = event.channel, value = (event.value + 1) / 2 }
  elseif event.type == "pressure" and not event.key then
    return { source = "pressure", channel = event.channel, value = event.value }
  elseif event.type == "note_on" or event.type == "note_off" then
    -- A key or a pad: pressed is 1, let go 0. Only buttons are bound to them.
    return { source = "note", number = event.pitch, channel = event.channel, value = event.type == "note_on" and 1 or 0 }
  end
end

local function check(target)
  assert(type(target) == "table", "a target is a table")
  if M.is_trigger(target) then
    if target.part then api.part_get(target.part) end
    local trigger = M.triggers:get(target.target)
    if trigger.check then trigger.check(target) end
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
    local names = {}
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

--- Bind a controller to a target, in place of whatever moved that target
--- before. `source` is { cc = 74 }, { bend = true } or { pressure = true },
--- or for a button { note = 36 }, with `channel` (1 to 16) or without for
--- any channel. Returns the binding.
function M.bind(source, target)
  check(target)
  local b = {
    source = source.cc and "cc"
      or source.note and "note"
      or source.bend and "bend"
      or source.pressure and "pressure"
      or source.source,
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
      type(b.number) == "number" and b.number >= 0 and b.number <= 127,
      "controller and note numbers go from 0 to 127"
    )
  end
  local list = {}
  for _, old in ipairs(M.bindings()) do
    if not same_target(old, b) then list[#list + 1] = old end
  end
  list[#list + 1] = b
  save(list)
  return b
end

--- Take a binding away: by its place in `bindings()`, or everything that
--- moves a target. Returns how many went.
function M.unbind(which)
  local list, gone = {}, 0
  for i, b in ipairs(M.bindings()) do
    local hit = type(which) == "number" and i == which or type(which) == "table" and same_target(b, which)
    if hit then
      gone = gone + 1
    else
      list[#list + 1] = b
    end
  end
  if gone > 0 then save(list) end
  return gone
end

--- Forget every controller binding.
function M.clear()
  if #M.bindings() > 0 then save({}) end
end

--- What moves a target: its binding, or nil.
function M.bound(target)
  for _, b in ipairs(M.bindings()) do
    if same_target(b, target) then return b end
  end
end

-- A fader's travel: silence at the bottom, then -60 dB to +6 dB.
local function fader_db(f) return f <= 0.001 and -120 or -60 + 66 * f end
local function fader_fraction(db) return db <= -60 and 0 or math.min(1, (db + 60) / 66) end

local function param_of(b)
  for _, p in ipairs(api.device_get(b.device).param_info) do
    if p.key == b.param then return p end
  end
end

--- Where a binding's target is now, 0 to 1.
local function position(b)
  if b.target == "volume" then return fader_fraction(api.part_get(b.part, "volume")) end
  if b.target == "pan" then return (api.part_get(b.part, "pan") + 1) / 2 end
  local p = param_of(b)
  return p and paw.params.fraction(p, api.device_get(b.device).params[b.param]) or 0
end

local function move(b, f)
  if b.target == "volume" then
    api.part_set(b.part, "volume", fader_db(f))
  elseif b.target == "pan" then
    local pan = f * 2 - 1
    -- The middle of a knob with 128 steps is not quite the middle.
    api.part_set(b.part, "pan", math.abs(pan) < 0.02 and 0 or pan)
  else
    local p = param_of(b)
    if p then api.device_set_param(b.device, b.param, paw.params.from_fraction(p, f)) end
  end
end

--- A controller moved to `f` (0 to 1): move what it is bound to.
local function apply(b, f)
  local state = hold[key(b)] or {}
  hold[key(b)] = state
  local now = position(b)
  -- Moved by something else since: the control has to catch it again.
  if state.set and math.abs(now - state.set) > 0.02 then state.held = false end
  if not state.held and paw.opt.learn_pickup then
    local reached = math.abs(f - now) <= 0.04 or (state.last and (state.last - now) * (f - now) <= 0)
    state.last = f
    if not reached then return false end
  end
  state.held, state.last = true, f
  move(b, f)
  state.set = position(b)
  return true
end

--- A button pressed (`f` 0.5 or more: a note on, a CC up) or let go: press
--- what it is bound to, once for each press.
local function press(b, f)
  local state = hold[key(b)] or {}
  hold[key(b)] = state
  local down = f >= 0.5
  if down == (state.down or false) then return end
  state.down = down
  M.triggers:get(b.target).press(b, down)
end

--- Wait for the next controller move and bind it to `target` (or to what
--- was moved last).
function M.start(target)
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
  if M.learning then paw.notify("learn: given up") end
  M.learning = nil
  api.ui_redraw()
end

paw.on("midi.in", function(event)
  local source = M.source(event)
  if not source then return end
  if M.learning then
    local target = M.learning
    local trigger = M.is_trigger(target)
    -- A key binds only a button, and a button is learned from its press,
    -- not from its letting go.
    if (source.source == "note" and not trigger) or (trigger and source.value < 0.5) then return end
    M.learning = nil
    local ok, b = pcall(M.bind, source, target)
    if not ok then return paw.notify("learn: " .. tostring(b), "error") end
    -- It is where it is: no waiting for it to reach the target, and the
    -- press that taught it launches nothing.
    hold[key(b)] = { held = true, last = source.value, down = trigger or nil }
    paw.notify(M.source_name(b) .. (trigger and " now presses " or " now moves ") .. M.target_name(b))
    api.ui_redraw()
    return
  end
  for _, b in ipairs(M.bindings()) do
    if b.source == source.source and b.number == source.number and (not b.channel or b.channel == source.channel) then
      -- A target that is gone is passed over; `:learn.list` shows it.
      pcall(M.is_trigger(b) and press or apply, b, source.value)
    end
  end
end)

-- What was moved last, for `:learn` without a word. Parameters say so
-- themselves; a fader or pan is found by what changed on its part.
paw.on("param.touched", function(e)
  local ok, device = pcall(api.device_get, e.device)
  if ok then M.last = { part = device.part, target = "param", device = e.device, param = e.param } end
end)
local seen = {}
local function look(id)
  local ok, volume = pcall(api.part_get, id, "volume")
  if not ok then
    seen[id] = nil
    return
  end
  local was = seen[id]
  local t = { volume = volume, pan = api.part_get(id, "pan") }
  seen[id] = t
  if not was then return end
  if was.volume ~= t.volume then M.last = { part = id, target = "volume" } end
  if was.pan ~= t.pan then M.last = { part = id, target = "pan" } end
end
local function look_all()
  seen = {}
  for _, id in ipairs(api.part_list({ all = true })) do
    look(id)
  end
  look(songmaster.id())
end
paw.on("part.changed", function(e)
  for _, field in ipairs(e.fields or {}) do
    if field == "volume" or field == "pan" then return look(e.id) end
  end
end)
paw.on("part.added", function(e)
  if e.id then look(e.id) end
end)
paw.on("project.changed", function() bound_params = nil end)
paw.on("project.loaded", function()
  bound_params = nil
  M.learning, M.last, hold = nil, nil, {}
  look_all()
end)
paw.on("startup", look_all)

--- The target a word names on the selected part: "volume", "pan", or a
--- parameter of one of its devices by key or name.
function M.target_for(text)
  local part = paw.cursor.part_id()
  text = tostring(text)
  local word = text:lower()
  -- Buttons that extensions add.
  for _, trigger in pairs(M.triggers:entries()) do
    local target = trigger.target_for and trigger.target_for(word, part, text)
    if target then return target end
  end
  if not part then error("no part selected", 0) end
  if word == "volume" or word == "pan" then return { part = part, target = word } end
  for _, id in ipairs(api.part_get(part).devices) do
    for _, p in ipairs(api.device_get(id).param_info) do
      if p.key:lower() == word or p.name:lower() == word then
        return { part = part, target = "param", device = id, param = p.key }
      end
    end
  end
  error("the selected part has no parameter `" .. word .. "`", 0)
end

--- What the keyboard is on, if that is something a controller can move:
--- the parameter under the devices view's cursor, the mixer's fader.
function M.under_cursor()
  local ui = paw.ui
  if ui.focused == "inspector" then
    local panel = ui.views:get("inspector")
    local row = panel:rows()[panel.row]
    if row and row.param then
      return {
        part = api.device_get(row.device.id).part,
        target = "param",
        device = row.device.id,
        param = row.param.key,
      }
    end
  elseif ui.focused == "mixer" then
    local part = paw.cursor.part_id()
    if part then return { part = part, target = "volume" } end
  end
  for _, trigger in pairs(M.triggers:entries()) do
    local target = trigger.under_cursor and trigger.under_cursor(ui.focused)
    if target then return target end
  end
end

--- The words after the name of a command, as one text: nil when there are none.
local function text_of(ctx)
  local text = table.concat(ctx.args, " ")
  return text:match("%S") and text or nil
end

paw.command("learn", function(ctx)
  local text = text_of(ctx)
  M.start(text and M.target_for(text) or M.under_cursor() or M.last)
end, {
  desc = "Bind a MIDI controller: `learn` for what was moved last, `learn volume`, `learn pan`, `learn cutoff`, `learn command transport.toggle`, then move the controller or press the pad",
  raw = true,
  complete = function(text)
    local line = tostring(text):match("^command%s+(.*)$")
    if line then
      local names = {}
      for _, entry in ipairs(paw.commands.complete(line)) do
        names[#names + 1] = "command " .. entry.text
      end
      return names
    end
    local words = { "volume", "pan" }
    for _, trigger in pairs(M.triggers:entries()) do
      for _, word in ipairs(trigger.words or {}) do
        words[#words + 1] = word
      end
    end
    local part = paw.cursor.part_id()
    for _, id in ipairs(part and api.part_get(part).devices or {}) do
      for _, p in ipairs(api.device_get(id).param_info) do
        words[#words + 1] = p.key
      end
    end
    return words
  end,
})
paw.command("learn.cancel", M.cancel, { desc = "Stop waiting for a controller" })
-- For a frontend's menus, which know the device and the parameter.
paw.command("learn.param", function(ctx)
  local device = tonumber(ctx.args[1])
  local d = device and api.device_get(device)
  M.start({ part = d.part, target = "param", device = device, param = tostring(ctx.args[2]) })
end, { desc = "Bind a MIDI controller to a parameter of a device, by their ids: `learn.param 12 cutoff`" })
-- `:param.last learn` (paw.fx) learns the parameter touched last.
--- Learn a controller for a device's parameter: the next one moved moves it.
paw.fx.learn = function(device, param)
  M.start({ part = api.device_get(device).part, target = "param", device = device, param = param })
end
paw.command("learn.remove", function(ctx)
  local text = text_of(ctx)
  local which = tonumber(text)
  if not which then
    local target = text and M.target_for(text) or M.under_cursor() or M.last
    if not target or M.unbind(target) == 0 then return paw.notify("learn: no controller moves that", "warn") end
    return paw.notify("learn: nothing moves " .. M.target_name(target) .. " now")
  end
  local b = M.bindings()[which]
  if not b then return paw.notify("learn: there are " .. #M.bindings() .. " bindings", "warn") end
  M.unbind(which)
  paw.notify("learn: " .. M.source_name(b) .. " no longer moves " .. M.target_name(b))
end, {
  desc = "Take a controller binding away: `learn.remove 2` (as `learn.list` numbers them), `learn.remove volume`",
  raw = true,
})
paw.command("learn.clear", function()
  M.clear()
  paw.notify("learn: every controller binding is gone")
end, { desc = "Take every controller binding away" })
paw.command("learn.list", function()
  local list = M.bindings()
  if #list == 0 then return paw.notify("learn: no controller is bound; `:learn` binds one") end
  local items = {}
  for i, b in ipairs(list) do
    items[i] = { text = string.format("%d  %-18s → %s", i, M.source_name(b), M.target_name(b)), index = i }
  end
  paw.pick({
    title = "Controllers (<CR> takes one away)",
    items = items,
    on_choose = function(item) paw.commands.run("learn.remove", { item.index }) end,
  })
end, { desc = "List the controller bindings; choosing one takes it away" })

return M
