--- @internal
-- The devices view as a grid of rows, so that the grammar works on it: its
-- rows are the devices of the cursor part, each followed by its
-- parameters. `j` `k` go from row to row, `w` `b` from device to device;
-- `+` `-` (and `Ctrl-a` `Ctrl-x` with a count) change the parameter under
-- the cursor, or a device's wet/dry mix on its own row; `d` `y` `p` cut,
-- copy and paste whole devices or the settings of parameters; `gc` bypasses;
-- `V` over rows and any of these does it to them all, and `.` again.
local api = require("paw.api")
local util = require("paw.util")
local messages = require("paw.messages")
local objects = require("paw.objects")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type registers = require("paw.keymap.registers")
local type KeymapModule = require("paw.keymap")
local type InspectorView = require("paw.views.inspector")
local type DevicesModule = require("paw.views.devices")

local type Row = InspectorView.Row
local type Region = contracts.Region
local type KeyContext = contracts.KeyContext
local type MapOptions = KeymapModule.MapOptions

local keymap = paw.keymap
local panel = paw.ui.views:get("inspector") as InspectorView

local record M
end

local function rows(): {Row}
  return panel:rows()
end

--- The row of the cursor. `rows()` first: on another part, or in another
--- project, it starts again on the first device before a key moves it.
local function here(): integer
  rows()
  return panel.row
end

--- What a row belongs to: its device, its branch or its container. The rows
--- of a branch or of a container have no device.
local function owner_of(row: Row): string
  if row.device then
    return "device " .. row.device.id
  end
  if row.branch then
    return "branch " .. tostring(row.branch)
  end
  return row.container and "container " .. tostring(row.container)
end

--- The row a device's heading is on, and the last row of its parameters. A
--- branch or a container has such a span too.
local function span_of(index: integer): integer, integer
  local list = rows()
  local id = list[index] and owner_of(list[index])
  if not id then
    return nil
  end
  local first, last: integer, integer
  for i, row in ipairs(list) do
    if owner_of(row) == id then
      first, last = first or i, i
    end
  end
  return first, last
end

local function to(index: integer)
  panel:set_row(index)
end

--- The devices whose heading a region covers, and the parameter rows it
--- covers of the others.
local function in_region(region: Region): {integer}, {Row}
  local list = rows()
  local devices: {integer} = {}
  local params: {Row} = {}
  local whole: {integer: boolean} = {}
  for i = math.floor(region.r0), math.floor(region.r1) do
    local row = list[i]
    if row and row.device and not row.param and not row.picture then
      whole[row.device.id] = true
      devices[#devices + 1] = row.device.id
    end
  end
  for i = math.floor(region.r0), math.floor(region.r1) do
    local row = list[i]
    if row and row.param and row.device and not whole[row.device.id] then
      params[#params + 1] = row
    end
  end
  return devices, params
end

panel.grid = {
  get = function(): number, number return here(), 0 end,
  set = function(row: number) to(math.floor(row)) end,
  step = function(): number return 1 end,
}

local map = keymap.set
local lines: MapOptions = {motion = true, linewise = true}
local far_lines: MapOptions = {motion = true, linewise = true, jump = true}

local function dmap(lhs: string, rhs: KeymapModule.Rhs, desc: string, opts?: MapOptions)
  local options: MapOptions = opts and util.shallow_copy(opts) or {}
  options.view, options.desc = "inspector", desc
  map(lhs, rhs, options)
end

local function step(n: integer): contracts.KeyFn
  return function(ctx: KeyContext) to(here() + n * (ctx.count or 1)) end
end

dmap("j", step(1), "Next row", lines)
dmap("k", step(-1), "Previous row", lines)
dmap("<Down>", step(1), "Next row", lines)
dmap("<Up>", step(-1), "Previous row", lines)
dmap("gg", function(ctx: KeyContext) to(ctx.count or 1) end, "The first row, or row N", far_lines)
dmap("G", function(ctx: KeyContext) to(ctx.count or #rows()) end, "The last row, or row N", far_lines)
--- The last row of the `count`th thing from the row `index`: a device, a
--- rack or a branch.
local function end_of(index: integer, count: integer): integer
  local _, last = span_of(index)
  for _ = 2, count do
    local _, after = span_of((last or index) + 1)
    last = after or last
  end
  return last or index
end

--- Go `count` devices on (`dir` 1) or back (-1): to the heading of the
--- next device of the rows, past their ends to the next node of the
--- graph (a rack, a split, a branch), with its heading at the top of the
--- list. At the first or the last node it says so. For an operator it
--- stays in the rows, because a region of the rows of another node would
--- not hold the row where the operator started. There `w` stops before the
--- next device, so `gcw` takes what is under the cursor.
local function by_device(dir: integer): contracts.KeyFn
  return function(ctx: KeyContext)
    if keymap.motion_for and dir > 0 then
      return to(end_of(here(), ctx.count or 1))
    end
    for _ = 1, ctx.count or 1 do
      local first, last = span_of(here())
      local target: integer
      if dir > 0 and last and rows()[last + 1] then
        target = last + 1
      elseif dir < 0 and first and first < panel.row then
        target = first
      elseif dir < 0 and first and first > 1 then
        target = (span_of(first - 1))
      end
      if target then
        panel:to_heading(target)
      elseif not keymap.motion_for then
        local stopped = panel:step_node(dir)
        if stopped then
          return paw.notify(stopped, "warn")
        end
      end
    end
  end
end

dmap("w", by_device(1), "The next device, or the next node of the graph", lines)
dmap("b", by_device(-1), "This device's heading, or the device before", lines)
dmap(
  "e",
  function(ctx: KeyContext)
    for _ = 1, ctx.count or 1 do
      local _, last = span_of(here())
      if not last then
        break
      end
      if last > panel.row then
        to(last)
      else
        local _, after = span_of(last + 1)
        if after then
          to(after)
        end
      end
    end
  end,
  "The last parameter of this device, or of the next",
  lines
)

--- The value under the cursor: a step of the parameter's range for each of
--- the count; on a device's own row its wet/dry mix.
local function adjust(sign: integer): contracts.KeyFn
  return function(ctx: KeyContext) panel:adjust(sign * (ctx.count or 1)) end
end
dmap("+", adjust(1), "Raise the parameter, or the device's wet mix", {role = "main+"})
dmap("-", adjust(-1), "Lower the parameter, or the device's wet mix", {role = "main-"})
dmap("<C-a>", adjust(1), "Raise the parameter a step for each of the count", {role = "main+"})
dmap("<C-x>", adjust(-1), "Lower the parameter a step for each of the count", {role = "main-"})
local function second(sign: integer): contracts.KeyFn
  return function(ctx: KeyContext) panel:second(sign * 5 * (ctx.count or 1)) end
end
dmap("}", second(1), "Deepen the link of the row, or the one link of the parameter, by 5 %", {role = "second+"})
dmap("{", second(-1), "Make the link of the row, or the one link of the parameter, 5 % shallower", {role = "second-"})

--- The split that holds the device `id` in the chain of `part`, or nil.
local function home_of(part: integer, id: integer): types.ChainSplit
  local chain = api.chain_get({part = part})
  local function walk(split: types.ChainSplit): types.ChainSplit
    for _, b in ipairs(split.branches) do
      for _, n in ipairs(b.nodes) do
        if n.device == id then
          return split
        end
        local found = n.split and walk(n.split)
        if found then
          return found
        end
      end
    end
  end
  return chain and walk(chain.root)
end

local type Source = paw.chain.Source

--- Link a source of the device's container to the parameter of the row:
--- with `macro`, a new macro of the parameter in full; else a source of the
--- container (a new macro when it has none) at 25 %.
local function modulate_row(macro: boolean): contracts.KeyFn
  return function()
    local row = panel:rows()[panel.row]
    if not (row and row.param) then
      return paw.notify("gm and gM link a parameter: go to its row", "warn")
    end
    local part, id, key = panel:part_id(), row.device.id, row.param.key
    local home = home_of(part, id)
    local h: types.ChainOwner = {part = part}
    local sources: {Source} = {}
    for _, source in ipairs(paw.chain.sources(h)) do
      if home and source.split.id == home.id then
        sources[#sources + 1] = source
      end
    end
    local function link(source_id: integer, depth: number)
      local ok, err = pcall(paw.chain.link, h, source_id, id, key, depth)
      if not ok then
        paw.notify(messages.reason(err as string), "warn")
      end
    end
    if macro or #sources == 0 then
      local made = api.chain_macro_add(h, home and home.id, row.param.name)
      return link(made, macro and 1 or 0.25)
    elseif #sources == 1 then
      return link(sources[1].id, 0.25)
    end
    paw.pick(
      {
        prompt = "Modulate with: ",
        items = sources,
        format = function(source: Source): string
          return source.kind == "macro" and ("macro " .. source.name) or source.name
        end,
        on_choose = function(source: Source) link(source.id, 0.25) end,
      }
    )
  end
end
dmap("gm", modulate_row(false), "Link a macro or a modulator of the container to the parameter at 25 %")
dmap("gM", modulate_row(true), "Make the parameter a macro of its container, linked in full")

--- Put parameters back at their defaults.
local function reset(params: {Row})
  for _, row in ipairs(params) do
    if row.param.default ~= nil then
      api.device_set_param(row.device.id, row.param.key, row.param.default)
    end
  end
end

dmap(
  "x",
  function()
    local _, row = panel:selected()
    if not row then
      return
    end
    if row.param then
      return reset({row})
    end
    paw.cmd("device.remove")
  end,
  "Remove the device; on a parameter, put it back at its default"
)
dmap(
  "c",
  function()
    local _, row = panel:selected()
    if not row then
      return
    end
    paw.cmd(row.param and "device.value" or "preset")
  end,
  "Change: type the parameter's value; on a device, choose a preset"
)
dmap(
  "<CR>",
  function()
    local _, row = panel:selected()
    if not row then
      return
    end
    paw.cmd(row.param and "curve.open" or "device.editor")
  end,
  "Edit the parameter's curve; on a device, show or hide its window"
)
dmap("]p", "preset.next", "Next preset")
dmap("[p", "preset.prev", "Previous preset")
dmap("<leader>dw", "preset.save", "Save the device's settings as a preset")
dmap("<leader>dW", "preset.default", "New ones start from this preset")
dmap("a", "device.add", "Add a device")
dmap("gR", "device.restart", "Start a stopped plugin again")
dmap("o", "device.offline", "Set the device offline, or back online")
dmap(
  "<A-j>",
  function()
    local device = panel:selected()
    if device then
      device:move(device.index + 1)
    end
  end,
  "Move the device later in the chain"
)
dmap(
  "<A-k>",
  function()
    local device = panel:selected()
    if device and device.index > 1 then
      device:move(device.index - 1)
    end
  end,
  "Move the device earlier in the chain"
)
dmap("s", "part.solo", "Solo the part")
dmap("M", "part.mute", "Mute the part")
dmap("r", "part.armed", "Arm the part for recording")
dmap("gS", "device.sidechain", "Choose the key the device listens to: a node of its chain or another part (side-chain)")

--- What `K` shows: the device, or the parameter, under the cursor.
function panel:describe(): contracts.Description
  local _, row = self:selected()
  if not (row and row.device) then
    local devices = paw.ui.views:get("devices")
    return devices:describe()
  end
  local d = row.device
  local out: contracts.Description = {only = true, title = d.name}
  if row.param then
    local p = row.param
    out[#out + 1] = {text = "Parameter  " .. p.name, style = "Title"}
    out[#out + 1] = "  now      " .. paw.params.format(p, panel.value(row))
    out[#out + 1] = "  from     " .. paw.params.format(p, p.min) .. " to " .. paw.params.format(p, p.max)
    if p.default ~= nil then
      out[#out + 1] = "  default  " .. paw.params.format(p, p.default)
    end
    out[#out + 1] = ""
  end
  out[#out + 1] = {text = "Device  " .. d.name, style = "Title"}
  out[#out + 1] = string.format(
    "  %s%s, %d parameters", d.format or "", d.bypass and ", bypassed" or "", #(d.param_info or {})
  )
  local hidden = d.hidden_params
  if hidden and hidden.midi_controllers > 0 then
    out[#out + 1] = string.format(
      "  hidden   %d MIDI controllers: CC from a clip or a lane moves them", hidden.midi_controllers
    )
  end
  if hidden and #hidden.flagged > 0 then
    out[#out + 1] = "  hidden   by the plugin: " .. table.concat(hidden.flagged, ", ")
  end
  local note = panel.empty_note(d)
  if note then
    out[#out + 1] = "  " .. note
  end
  local meta = d.meta
  local preset = meta is {string: string} and meta.preset
  if preset then
    out[#out + 1] = "  preset   " .. preset
  end
  local key = paw.routes.sidechain_text(d)
  if key then
    out[#out + 1] = "  listens to " .. key
  end
  return out
end

--- What an operator over rows does to its region.
local type RegionOp = function(region: Region, ctx?: KeyContext)

local function op(lhs: string, fn: RegionOp, desc: string, opts?: MapOptions)
  local options: MapOptions = opts and util.shallow_copy(opts) or {}
  options.view, options.desc, options.each = "inspector", desc, true
  keymap.operator(lhs, fn as KeymapModule.Operator, options)
end

--- A setting of a parameter, as `y` keeps it.
local record Setting
  key: string
  value: number
end

--- What `d` and `y` keep in a register: one device, several in their
--- order, or the settings of parameters.
local record DeviceRegister is registers.Register
  device: objects.DeviceSnapshot
  devices: {objects.DeviceSnapshot}
  values: {Setting}
end

--- The register value for whole devices: one, or several in their order.
local function taken(devices: {integer}): DeviceRegister, integer
  local snaps: {objects.DeviceSnapshot} = {}
  for i, id in ipairs(devices) do
    snaps[i] = objects.device(id):snapshot()
  end
  if #snaps == 1 then
    return {kind = "device", device = snaps[1]}, 1
  end
  return {kind = "devices", devices = snaps}, #snaps
end

op(
  "d",
  function(region: Region, ctx?: KeyContext)
    local devices, params = in_region(region)
    if #devices > 0 then
      local value, n = taken(devices)
      keymap.setreg(value, ctx.register)
      for _, id in ipairs(devices) do
        objects.device(id):remove()
      end
      paw.notify(n .. (n == 1 and " device cut" or " devices cut"))
    end
    reset(params)
  end,
  "Delete: devices are cut, parameters go back to their defaults"
)
op(
  "y",
  function(region: Region, ctx?: KeyContext)
    local devices, params = in_region(region)
    if #devices > 0 then
      local value, n = taken(devices)
      keymap.setreg(value, ctx.register, true)
      return paw.notify(n .. (n == 1 and " device yanked" or " devices yanked"))
    end
    local values: {Setting} = {}
    for _, row in ipairs(params) do
      values[#values + 1] = {key = row.param.key, value = panel.value(row)}
    end
    local value: DeviceRegister = {kind = "params", values = values}
    keymap.setreg(value, ctx.register, true)
    paw.notify(#values .. (#values == 1 and " setting yanked" or " settings yanked"))
  end,
  "Yank: devices whole, or the settings of parameters"
)
op(
  "gc",
  function(region: Region)
    local list = rows()
    local ids: {integer} = {}
    local nodes: {integer} = {}
    local seen: {integer: boolean} = {}
    for i = math.floor(region.r0), math.floor(region.r1) do
      local row = list[i]
      if row and row.device and not seen[row.device.id] then
        seen[row.device.id] = true
        ids[#ids + 1] = row.device.id
      elseif row and not row.device and (row.container or row.branch) then
        local node = (row.container or row.place).node.id
        if not seen[node] then
          seen[node] = true
          nodes[#nodes + 1] = node
        end
      end
    end
    if #ids == 0 or #nodes > 0 then
      for _, id in ipairs(ids) do
        nodes[#nodes + 1] = id
      end
      local graph = paw.ui.views:get("devices") as DevicesModule.Devices
      graph:bypass_nodes(nodes)
      return
    end
    local all = true
    for _, id in ipairs(ids) do
      all = all and api.device_get(id).bypass
    end
    local names: {string} = {}
    for _, id in ipairs(ids) do
      local device = objects.device(id)
      device.bypass = not all
      names[#names + 1] = device.name
    end
    local part = panel:part()
    local listed = table.concat(names, ", ") .. (part and (" on " .. part.name) or "")
    paw.notify(all and (listed .. " play again") or ("bypassed " .. listed))
  end,
  "Bypass the devices, or let them play again",
  {role = "mute"}
)

--- On a selection the value keys change every parameter selected.
local function vop(lhs: string, sign: integer, desc: string, role: string)
  local change: RegionOp = function(region: Region, ctx?: KeyContext)
    local list = rows()
    for i = math.floor(region.r0), math.floor(region.r1) do
      local row = list[i]
      if row and row.param then
        api.device_set_param(
          row.device.id, row.param.key, paw.params.step(row.param, panel.value(row), sign * (ctx.count or 1))
        )
      end
    end
  end
  map(
    lhs,
    nil,
    {
      view = "inspector",
      mode = "x",
      desc = desc,
      role = role,
      each = true,
      operator = change as KeymapModule.Operator,
    }
  )
end
vop("+", 1, "Raise the parameters selected", "main+")
vop("-", -1, "Lower the parameters selected", "main-")
vop("<C-a>", 1, "Raise the parameters selected by the count", "main+")
vop("<C-x>", -1, "Lower the parameters selected by the count", "main-")

local function paste(offset: integer): contracts.KeyFn
  return function(ctx: KeyContext)
    local value = keymap.getreg(ctx.register) as DeviceRegister
    local part = paw.cursor.part()
    if not part then
      return paw.notify("no part selected", "warn")
    end
    local device = panel:selected()
    if value and value.kind == "params" then
      if not device then
        return
      end
      for _, v in ipairs(value.values) do
        api.device_set_param(device.id, v.key, v.value)
      end
      return paw.notify(#value.values .. " settings pasted on " .. device.name)
    end
    if not (value and (value.kind == "device" or value.kind == "devices")) then
      return paw.notify("no device in the register: `yy` or `dd` on one first", "warn")
    end
    local at = device and device.index + offset or nil
    for i, snap in ipairs(value.devices or {value.device}) do
      objects.restore_device(snap, part, at and at + i - 1)
    end
  end
end
dmap("p", paste(1), "Paste devices after this one, or settings onto it")
dmap("P", paste(0), "Paste devices before this one, or settings onto it")

local function devices_pin(ctx: paw.command.Context)
  local L = paw.layout
  local graph = paw.ui.views:get("devices") as DevicesModule.Devices
  local cur = L.current()
  local win = cur and cur.view == "devices" and cur or L.find(paw.ui.layout, "devices", true)
  if not win then
    return paw.notify("no devices view on the screen: `" .. paw.keymap.hint_key("<leader>dd") .. "` shows it", "warn")
  end
  local words: {string} = {}
  for _, word in ipairs(ctx.args or {}) do
    words[#words + 1] = tostring(word)
  end
  local name = #words > 0 and table.concat(words, " ") or nil
  L.within(
    win,
    function()
      if name then
        local id = graph.part_named(name)
        if not id then
          return paw.notify("no part `" .. name .. "`", "warn")
        end
        return graph:set_pin(id)
      end
      if graph.pin then
        return graph:set_pin(nil)
      end
      local id = graph:part_id()
      if not id then
        return paw.notify("no part to pin the devices view to", "warn")
      end
      graph:set_pin(id)
    end
  )
end

paw.command(
  "devices.pin",
  devices_pin,
  {
    desc = "Keep the devices view on a part whatever the cursor is on, or follow the cursor again: `devices.pin`, `devices.pin Bass`",
    complete = {"parts"},
  }
)
dmap("<localleader>p", "devices.pin", "Pin the devices view to its part, or follow the cursor again")
dmap(
  "<localleader>i",
  function()
    if not panel.close_float() then
      panel.float_full()
    end
  end,
  "Show the inspector over all of the screen, or close it there"
)
dmap(
  "<Esc>",
  function()
    if not panel.close_float() then
      keymap.escape_hint()
    end
  end,
  "Close the inspector where it floats",
  {repeatable = false}
)

--- The keys the panel had before the rule (`paw.opt.keys = "classic"`).
local function classic(lhs: string, rhs: KeymapModule.Rhs, desc: string)
  keymap.classic(lhs, rhs, {view = "inspector", desc = desc, mode = "n"})
end
classic("l", adjust(1), "Raise the parameter")
classic("h", adjust(-1), "Lower the parameter")
classic("L", function() panel:adjust(10) end, "Raise the parameter a lot")
classic("H", function() panel:adjust(-10) end, "Lower the parameter a lot")
classic("b", "device.bypass", "Bypass the device")
classic("e", "device.editor", "Show or hide the plugin's window")
classic("<CR>", "device.editor", "Show or hide the plugin's window")
classic("s", "preset", "Choose a preset")
classic(">", "preset.next", "Next preset")
classic("<lt>", "preset.prev", "Previous preset")
classic("w", "preset.save", "Save as a preset")
classic("W", "preset.default", "New ones start from this preset")
classic(
  "K", "device.sidechain", "Choose the key the device listens to: a node of its chain or another part (side-chain)"
)
classic("x", "device.remove", "Remove the device")

return M
