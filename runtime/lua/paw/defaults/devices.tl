--- The default commands and keys: devices. paw/defaults.tl loads it.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type Context = paw.command.Context
local api = paw.api
local command = paw.command
local cursor = paw.cursor
local common = require("paw.defaults.common")
local need_part = common.need_part

--- Device kinds whose kind or name contains `text`, built-in ones first.
local function device_kinds(text: string): {string}
  local wanted = text:lower()
  local found: {types.DeviceType} = {}
  for _, info in ipairs(paw.device_types()) do
    if info.kind:lower():find(wanted, 1, true) or info.name:lower():find(wanted, 1, true) then
      found[#found + 1] = info
    end
  end
  table.sort(
    found,
    function(a: types.DeviceType, b: types.DeviceType): boolean
      if (a.format == "builtin") ~= (b.format == "builtin") then
        return a.format == "builtin"
      end
      return a.kind < b.kind
    end
  )
  local out: {string} = {}
  for i, info in ipairs(found) do
    out[i] = info.kind
  end
  return out
end

local function words_of(args: paw.command.Args): string
  local words: {string} = {}
  for i, value in ipairs(args) do
    words[i] = tostring(value)
  end
  return table.concat(words, " ")
end

command(
  "device.add",
  function(ctx: Context)
    local part = ctx.part
    local function add(text: string)
      if text == "" then
        return
      end
      local matches = device_kinds(text)
      local kind = matches[1]
      for _, match in ipairs(matches) do
        if match == text then
          kind = match
        end
      end
      if not kind then
        return paw.notify("no device matches `" .. text .. "`", "warn")
      end
      paw.fx.add(part, kind)
    end
    if ctx.args[1] then
      return add(words_of(ctx.args))
    end
    paw.notify(#paw.device_types() .. " devices. Type part of a name and press <Tab>; `:devices` lists them all.")
    paw.ui.input({prompt = "Add device: ", complete = device_kinds, history = "device"}, add)
  end,
  {
    needs = {part = true},
    desc = "Add a device to the part: `device.add delay`, `device.add dragonfly hall`",
    complete = {"devices"},
  }
)
command(
  "midi.inputs",
  function()
    local lines: {string | contracts.PageLine} = {}
    for _, port in ipairs(paw.midi.inputs()) do
      lines[#lines + 1] = {
        text = string.format("%-8s %s %s", port.id, port.open and "open  " or "closed", port.name),
        style = port.open and "Normal" or "Dim",
      } as contracts.PageLine
    end
    if #lines == 0 then
      lines[1] = "No MIDI input ports (they are only opened with an audio device)."
    end
    paw.ui.page("MIDI inputs", lines)
  end,
  {desc = "List MIDI input ports"}
)
command(
  "midi.select",
  function(ctx: Context)
    local which: {string} = {}
    for _, value in ipairs(ctx.args) do
      which[#which + 1] = tostring(value)
    end
    if #which == 0 or which[1] == "all" then
      which = nil
    end
    paw.midi.select(which)
    paw.notify(which and "MIDI input from " .. table.concat(which, ", ") or "MIDI input from every port")
  end,
  {desc = "Open only some MIDI ports by id or name, or all: `midi.select Keystation`, `midi.select all`"}
)
command(
  "devices",
  function()
    local lines: {string | contracts.PageLine} = {}
    for _, kind in ipairs(device_kinds("")) do
      lines[#lines + 1] = kind
    end
    paw.ui.page("Devices", lines)
  end,
  {desc = "List every device that can be added"}
)

--- The device under the cursor of the devices view, or nil with a message
--- that says what the cursor is on and what the key `key` acts on.
local function device_here(key: string, what: string): paw.Device
  local device = common.inspector():selected()
  if device then
    return device
  end
  local place = common.inspector():node()
  local on = place and ("; the cursor is on " .. place.node.name) or ""
  paw.notify("no device here: " .. key .. " " .. what .. on, "warn")
end

local function panel_focused(): boolean
  return paw.ui.focused == "inspector" or paw.ui.focused == "devices"
end

command(
  "device.remove",
  function()
    local device = device_here("x", "removes a device")
    if device then
      device:remove()
    end
  end,
  {desc = "Remove the device under the cursor of the devices view"}
)
command(
  "device.restart",
  function()
    local chosen = panel_focused() and common.inspector():selected() or nil
    local part = need_part()
    local started = 0
    local failed: string
    for _, device in ipairs(chosen and {chosen} or part and part:devices() or {}) do
      local d = device:get()
      if d.status == "stopped" or d.status == "failed" or d.missing or chosen then
        local ok, err = pcall(device.restart, device) as (boolean, string)
        if ok then
          started = started + 1
        else
          failed = tostring(err):match("^[^\n]*")
        end
      end
    end
    if failed then
      return paw.notify(failed, "error")
    end
    paw.notify(
      started == 0 and "no device here has stopped"
        or started == 1 and "the device is running again"
        or started .. " devices are running again"
    )
  end,
  {desc = "Start a plugin again that stopped working, with the state the project last had of it"}
)
command(
  "device.bypass",
  function()
    local device = device_here("gcc", "bypasses a device")
    if device then
      device.bypass = not device.bypass
    end
  end,
  {desc = "Bypass the device under the cursor of the devices view"}
)
--- Why `device` cannot show its own window, or nil when it can. A plugin
--- that does not run reports no editor, so its status comes first.
local function no_window(device: paw.Device): string
  local name = device.name
  if device.status == "failed" then
    return name .. " is not loaded: " .. tostring(device.why) .. ". `:device.restart` tries again"
  elseif device.status == "stopped" then
    return name .. " is not loaded: " .. (device.stopped or "it stopped") .. ". `:device.restart` tries again"
  elseif device.status == "missing" then
    return name .. " is not loaded: " .. (device.why or "the plugin is not installed on this machine")
  elseif device.status == "offline" then
    return name .. " is offline: `:device.offline` sets it back online"
  elseif device.status == "loading" then
    return name .. " is still loading"
  elseif not device.editor then
    return name .. " has no window of its own: its parameters are in the panel"
  end
end

command(
  "device.editor",
  function()
    local device: paw.Device
    if panel_focused() then
      device = common.inspector():selected()
    elseif paw.ui.focused == "mixer" then
      device = require("paw.mixer_rows").device()
    end
    local refusal = device and no_window(device)
    if refusal then
      return paw.notify(refusal, "warn")
    end
    if not device then
      local part = need_part()
      for _, candidate in ipairs(part and part:devices() or {}) do
        if candidate.editor then
          device = candidate
          break
        end
      end
    end
    if not device then
      return paw.notify("no device with an editor window here", "warn")
    end
    if api.device_editor(device.id) then
      paw.notify("opened the window of " .. device.name)
    else
      paw.notify("closed the window of " .. device.name)
    end
  end,
  {desc = "Show or hide the plugin's own window", key = "ge", hint = "Show or hide the plugin's window"}
)
command(
  "device.set",
  function(ctx: Context)
    local part = need_part()
    local device = part and part:device(tostring(ctx.args[1]))
    if not device then
      return paw.notify("usage: device.set <kind> <param>=<value> ...", "warn")
    end
    for key, value in pairs(ctx.args as {string: paw.command.Arg}) do
      if type(key) == "string" then
        device:set(key, value as (number | string))
      end
    end
  end,
  {
    desc = "Set parameters: `device.set synth cutoff=800 wave=2`",
    complete = function(_: string, info: contracts.CompleteInfo): {string | contracts.CompleteCandidate}
      if info.index == 1 then
        return paw.commands.completers:get("part_devices")(nil) as {string | contracts.CompleteCandidate}
      end
      local part = cursor.part()
      local device = part and part:device(info.words[1])
      local out: {string | contracts.CompleteCandidate} = {}
      for _, p in ipairs(device and device:get().param_info or {}) do
        out[#out + 1] = {text = p.key .. "=", desc = p.name}
      end
      return out
    end,
  }
)
