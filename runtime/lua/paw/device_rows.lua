--- @internal
-- The devices view as a grid of rows, so that the grammar works on it: its
-- rows are the devices of the cursor part, each followed by its
-- parameters. `j` `k` go from row to row, `w` `b` from device to device;
-- `+` `-` (and `Ctrl-a` `Ctrl-x` with a count) change the parameter under
-- the cursor, or a device's wet/dry mix on its own row; `d` `y` `p` cut,
-- copy and paste whole devices or the settings of parameters; `gc` bypasses;
-- `V` over rows and any of these does it to them all, and `.` again.
local api, util = paw.api, paw.util
local messages = require("paw.messages")
local keymap = paw.keymap
local panel = paw.ui.views:get("inspector")
local M = {}

local function rows() return panel:rows() end

--- The row of the cursor. `rows()` first: on another part, or in another
--- project, it starts again on the first device before a key moves it.
local function here()
  rows()
  return panel.row
end

--- What a row belongs to: its device, its branch or its container. The rows
--- of a branch or of a container have no device.
local function owner_of(row) return row.device and row.device.id or row.branch or row.container end

--- The row a device's heading is on, and the last row of its parameters. A
--- branch or a container has such a span too.
local function span_of(index)
  local list = rows()
  local id = list[index] and owner_of(list[index])
  if not id then return nil end
  local first, last
  for i, row in ipairs(list) do
    if owner_of(row) == id then
      first, last = first or i, i
    end
  end
  return first, last
end

local function to(index)
  panel:set_row(index)
  api.ui_redraw()
end

--- The devices whose heading a region covers, and the parameter rows it
--- covers of the others: { device ids }, { { device, param } }.
local function in_region(region)
  local list, devices, params, whole = rows(), {}, {}, {}
  for i = region.r0, region.r1 do
    local row = list[i]
    if row and row.device and not row.param and not row.picture then
      whole[row.device.id] = true
      devices[#devices + 1] = row.device.id
    end
  end
  for i = region.r0, region.r1 do
    local row = list[i]
    if row and row.param and row.device and not whole[row.device.id] then params[#params + 1] = row end
  end
  return devices, params
end

-- Rows are the panel's rows; there are no columns.
panel.grid = {
  get = function() return here(), 0 end,
  set = function(row) to(row) end,
  step = function() return 1 end,
  rows = true,
}

-- Keys ----------------------------------------------------------------------------------

local map = keymap.set
local lines = { motion = true, linewise = true }
local far_lines = { motion = true, linewise = true, jump = true }
local function dmap(lhs, rhs, desc, opts) map(lhs, rhs, util.merge({ view = "inspector", desc = desc }, opts)) end
local function step(n)
  return function(ctx) to(here() + n * (ctx.count or 1)) end
end

dmap("j", step(1), "Next row", lines)
dmap("k", step(-1), "Previous row", lines)
dmap("<Down>", step(1), "Next row", lines)
dmap("<Up>", step(-1), "Previous row", lines)
dmap("gg", function(ctx) to(ctx.count or 1) end, "The first row, or row N", far_lines)
dmap("G", function(ctx) to(ctx.count or #rows()) end, "The last row, or row N", far_lines)
dmap("w", function(ctx)
  for _ = 1, ctx.count or 1 do
    local _, last = span_of(here())
    if not last or not rows()[last + 1] then break end
    to(last + 1)
  end
end, "The next device", lines)
dmap("b", function(ctx)
  for _ = 1, ctx.count or 1 do
    local first = span_of(here())
    if not first then break end
    if first < panel.row then
      to(first)
    elseif first > 1 then
      to((span_of(first - 1)))
    end
  end
end, "This device's heading, or the device before", lines)
dmap("e", function(ctx)
  for _ = 1, ctx.count or 1 do
    local _, last = span_of(here())
    if not last then break end
    if last > panel.row then
      to(last)
    else
      local _, after = span_of(last + 1)
      if after then to(after) end
    end
  end
end, "The last parameter of this device, or of the next", lines)

-- The value under the cursor: a step of the parameter's range for each of
-- the count; on a device's own row its wet/dry mix.
local function adjust(sign)
  return function(ctx) panel:adjust(sign * (ctx.count or 1)) end
end
dmap("+", adjust(1), "Raise the parameter, or the device's wet mix", { role = "main+" })
dmap("-", adjust(-1), "Lower the parameter, or the device's wet mix", { role = "main-" })
dmap("<C-a>", adjust(1), "Raise the parameter a step for each of the count", { role = "main+" })
dmap("<C-x>", adjust(-1), "Lower the parameter a step for each of the count", { role = "main-" })
local function second(sign)
  return function(ctx) panel:second(sign * 5 * (ctx.count or 1)) end
end
dmap("}", second(1), "Deepen the link of the row, or the one link of the parameter, by 5 %", { role = "second+" })
dmap("{", second(-1), "Make the link of the row, or the one link of the parameter, 5 % shallower", { role = "second-" })
--- The split that holds the device `id` in the chain of `part`, or nil.
local function home_of(part, id)
  local chain = api.chain_get({ part = part })
  local function walk(split)
    for _, b in ipairs(split.branches) do
      for _, n in ipairs(b.nodes) do
        if n.device == id then return split end
        local found = n.split and walk(n.split)
        if found then return found end
      end
    end
  end
  return chain and walk(chain.root)
end

--- Link a source of the device's container to the parameter of the row:
--- with `macro`, a new macro of the parameter in full; else a source of the
--- container (a new macro when it has none) at 25 %.
local function modulate_row(macro)
  return function()
    local row = panel:rows()[panel.row]
    if not (row and row.param) then return paw.notify("gm and gM link a parameter: go to its row", "warn") end
    local part, id, key = panel:part_id(), row.device.id, row.param.key
    local home = home_of(part, id)
    local h = { part = part }
    local sources = {}
    for _, source in ipairs(paw.chain.sources(h)) do
      if home and source.split.id == home.id then sources[#sources + 1] = source end
    end
    local function link(source_id, depth)
      local ok, err = pcall(paw.chain.link, h, source_id, id, key, depth)
      if not ok then paw.notify(messages.reason(err), "warn") end
    end
    if macro or #sources == 0 then
      local made = api.chain_macro_add(h, home and home.id, row.param.name)
      return link(made, macro and 1 or 0.25)
    elseif #sources == 1 then
      return link(sources[1].id, 0.25)
    end
    paw.pick({
      prompt = "Modulate with: ",
      items = sources,
      format = function(source) return source.kind == "macro" and ("macro " .. source.name) or source.name end,
      on_choose = function(source) link(source.id, 0.25) end,
    })
  end
end
dmap("gm", modulate_row(false), "Link a macro or a modulator of the container to the parameter at 25 %")
dmap("gM", modulate_row(true), "Make the parameter a macro of its container, linked in full")

--- Put parameters back at their defaults.
local function reset(params)
  for _, row in ipairs(params) do
    if row.param.default ~= nil then api.device_set_param(row.device.id, row.param.key, row.param.default) end
  end
end

dmap("x", function()
  local _, row = panel:selected()
  if not row then return end
  if row.param then return reset({ row }) end
  paw.cmd("device.remove")
end, "Remove the device; on a parameter, put it back at its default")
dmap("c", function()
  local _, row = panel:selected()
  if not row then return end
  paw.cmd(row.param and "device.value" or "preset")
end, "Change: type the parameter's value; on a device, choose a preset")
dmap("<CR>", function()
  local _, row = panel:selected()
  if not row then return end
  paw.cmd(row.param and "curve.open" or "device.editor")
end, "Edit the parameter's curve; on a device, show or hide its window")
dmap("]p", "preset.next", "Next preset")
dmap("[p", "preset.prev", "Previous preset")
dmap("<leader>dw", "preset.save", "Save the device's settings as a preset")
dmap("<leader>dW", "preset.default", "New ones start from this preset")
dmap("a", "device.add", "Add a device")
dmap("gR", "device.restart", "Start a stopped plugin again")
dmap("o", "device.offline", "Set the device offline, or back online")
dmap("<A-j>", function()
  local device = panel:selected()
  if device then device:move(device.index + 1) end
end, "Move the device later in the chain")
dmap("<A-k>", function()
  local device = panel:selected()
  if device and device.index > 1 then device:move(device.index - 1) end
end, "Move the device earlier in the chain")
-- `s` `M` `r` solo, mute and arm the part, as wherever there is a part.
dmap("s", "part.solo", "Solo the part")
dmap("M", "part.mute", "Mute the part")
dmap("r", "part.armed", "Arm the part for recording")
dmap("gS", "device.sidechain", "Choose the key the device listens to: a node of its chain or another part (side-chain)")

--- What `K` shows: the device, or the parameter, under the cursor.
function panel:describe()
  local _, row = self:selected()
  if not (row and row.device) then return paw.ui.views:get("devices"):describe() end
  local d = row.device
  local out = { only = true, title = d.name }
  if row.param then
    local p = row.param
    out[#out + 1] = { text = "Parameter  " .. p.name, style = "Title" }
    out[#out + 1] = "  now      " .. paw.frontend.format_value(p, panel.value(row))
    out[#out + 1] = "  from     "
      .. paw.frontend.format_value(p, p.min)
      .. " to "
      .. paw.frontend.format_value(p, p.max)
    if p.default ~= nil then out[#out + 1] = "  default  " .. paw.frontend.format_value(p, p.default) end
    out[#out + 1] = ""
  end
  out[#out + 1] = { text = "Device  " .. d.name, style = "Title" }
  out[#out + 1] =
    string.format("  %s%s, %d parameters", d.format or "", d.bypass and ", bypassed" or "", #(d.param_info or {}))
  local preset = type(d.meta) == "table" and d.meta.preset
  if preset then out[#out + 1] = "  preset   " .. preset end
  local key = paw.routes.sidechain_text(d)
  if key then out[#out + 1] = "  listens to " .. key end
  return out
end

-- Operators over rows.
local function op(lhs, fn, desc, opts)
  keymap.operator(lhs, fn, util.merge({ view = "inspector", desc = desc, each = true }, opts))
end
--- The register value for whole devices: one, or several in their order.
local function taken(devices)
  local snaps = {}
  for i, id in ipairs(devices) do
    snaps[i] = paw.device(id):snapshot()
  end
  if #snaps == 1 then return { kind = "device", device = snaps[1] }, 1 end
  return { kind = "devices", devices = snaps }, #snaps
end

op("d", function(region, ctx)
  local devices, params = in_region(region)
  if #devices > 0 then
    local value, n = taken(devices)
    keymap.setreg(value, ctx.register)
    for _, id in ipairs(devices) do
      paw.device(id):remove()
    end
    paw.notify(n .. (n == 1 and " device cut" or " devices cut"))
  end
  reset(params)
end, "Delete: devices are cut, parameters go back to their defaults")
op("y", function(region, ctx)
  local devices, params = in_region(region)
  if #devices > 0 then
    local value, n = taken(devices)
    keymap.setreg(value, ctx.register, true)
    return paw.notify(n .. (n == 1 and " device yanked" or " devices yanked"))
  end
  local values = {}
  for _, row in ipairs(params) do
    values[#values + 1] = { key = row.param.key, value = panel.value(row) }
  end
  keymap.setreg({ kind = "params", values = values }, ctx.register, true)
  paw.notify(#values .. (#values == 1 and " setting yanked" or " settings yanked"))
end, "Yank: devices whole, or the settings of parameters")
op("gc", function(region)
  local list, ids, seen = rows(), {}, {}
  for i = region.r0, region.r1 do
    local row = list[i]
    if row and row.device and not seen[row.device.id] then
      seen[row.device.id] = true
      ids[#ids + 1] = row.device.id
    end
  end
  local all = #ids > 0
  for _, id in ipairs(ids) do
    all = all and api.device_get(id).bypass
  end
  for _, id in ipairs(ids) do
    paw.device(id).bypass = not all
  end
end, "Bypass the devices, or let them play again", { role = "mute" })

-- On a selection the value keys change every parameter selected.
local function vop(lhs, sign, desc, role)
  map(lhs, nil, {
    view = "inspector",
    mode = "x",
    desc = desc,
    role = role,
    each = true,
    operator = function(region, ctx)
      local list = rows()
      for i = region.r0, region.r1 do
        local row = list[i]
        if row and row.param then
          api.device_set_param(
            row.device.id,
            row.param.key,
            paw.params.step(row.param, panel.value(row), sign * (ctx.count or 1))
          )
        end
      end
    end,
  })
end
vop("+", 1, "Raise the parameters selected", "main+")
vop("-", -1, "Lower the parameters selected", "main-")
vop("<C-a>", 1, "Raise the parameters selected by the count", "main+")
vop("<C-x>", -1, "Lower the parameters selected by the count", "main-")

local function paste(offset)
  return function(ctx)
    local value, part = keymap.getreg(ctx.register), paw.cursor.part()
    if not part then return paw.notify("no part selected", "warn") end
    local device = panel:selected()
    -- Settings: onto the device under the cursor, by the parameters' keys.
    if value and value.kind == "params" then
      if not device then return end
      for _, v in ipairs(value.values) do
        api.device_set_param(device.id, v.key, v.value)
      end
      return paw.notify(#value.values .. " settings pasted on " .. device.name)
    end
    if not (value and (value.kind == "device" or value.kind == "devices")) then
      return paw.notify("no device in the register: `yy` or `dd` on one first", "warn")
    end
    local at = device and device.index + offset or nil
    -- Several devices, from a selection, go in in their order.
    for i, snap in ipairs(value.devices or { value.device }) do
      paw.restore_device(snap, part, at and at + i - 1)
    end
  end
end
dmap("p", paste(1), "Paste devices after this one, or settings onto it")
dmap("P", paste(0), "Paste devices before this one, or settings onto it")

-- A window of the devices view pinned to a part shows that part's devices
-- wherever the cursor goes: two windows show two parts. Its inspector
-- shows the node under its cursor.
paw.command("devices.pin", function(ctx)
  local L = paw.layout
  local graph = paw.ui.views:get("devices")
  local cur = L.current()
  local win = cur and cur.view == "devices" and cur or L.find(paw.ui.layout, "devices", true)
  if not win then
    return paw.notify("no devices view on the screen: `" .. paw.keymap.hint_key("<leader>dd") .. "` shows it", "warn")
  end
  local name = ctx.args[1] and table.concat(ctx.args, " ")
  L.within(win, function()
    if name then
      local id = graph.part_named(name)
      if not id then return paw.notify("no part `" .. name .. "`", "warn") end
      return graph:set_pin(id)
    end
    if graph.pin then return graph:set_pin(nil) end
    local id = graph:part_id()
    if not id then return paw.notify("no part to pin the devices view to", "warn") end
    graph:set_pin(id)
  end)
end, {
  desc = "Keep the devices view on a part whatever the cursor is on, or follow the cursor again: `devices.pin`, `devices.pin Bass`",
  complete = { "parts" },
})
dmap("<localleader>p", "devices.pin", "Pin the devices view to its part, or follow the cursor again")
dmap("<localleader>i", function()
  if not panel.close_float() then panel.float_full() end
end, "Show the inspector over all of the screen, or close it there")
dmap("<Esc>", function()
  if not panel.close_float() then keymap.escape_hint() end
end, "Close the inspector where it floats", { repeatable = false })

-- The keys the panel had before the rule (`paw.opt.keys = "classic"`).
local function classic(lhs, rhs, desc, opts)
  keymap.classic(lhs, rhs, util.merge({ view = "inspector", desc = desc, mode = "n" }, opts))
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
  "K",
  "device.sidechain",
  "Choose the key the device listens to: a node of its chain or another part (side-chain)"
)
classic("x", "device.remove", "Remove the device")

return M
