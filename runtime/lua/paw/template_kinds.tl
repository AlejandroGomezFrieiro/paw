--- The kinds of template of the core: `part` (a part, or a group with
--- every part in it) and `rack` (the inserts of a part, as a text of the
--- chain language). paw/export.tl defines `export`.
local api = require("paw.api")
local type contracts = require("paw.contracts")
local graph = require("paw.graph")
local groups = require("paw.groups")
local kinds = require("paw.kinds")
local objects = require("paw.objects")
local templates = require("paw.templates")

--- A part as a part template keeps it, and the parts in it when it is a
--- group.
local record PartData
  part: objects.PartSnapshot
  members: {PartData}
end

local M = {}

--- Devices as a template keeps them: without the parts that they listened
--- to or played their other outputs into.
local function unrouted(devices: {objects.DeviceSnapshot}): {objects.DeviceSnapshot}
  for _, device in ipairs(devices) do
    device.sidechain, device.sidechain_pre, device.outputs = nil, nil, nil
  end
  return devices
end

--- A part as a template keeps it: without what ties it to one project
--- (the parts that it played into or listened to, its place in a group),
--- and without its clips unless `content` is set.
local function portable(part: objects.Part, content: boolean): objects.PartSnapshot
  local snap = part:snapshot()
  snap.output, snap.sends, snap.parent, snap.vcas = nil, {}, nil, nil
  if snap.role == "bus" then
    snap.role = nil
  end
  unrouted(snap.devices)
  if not content then
    snap.clips = {}
  end
  return snap
end

local function part_at(at: contracts.TemplateAt): objects.Part
  if not at.part then
    error("no part at the cursor", 0)
  end
  return objects.part(at.part)
end

local function capture_part(at: contracts.TemplateAt, opts: contracts.TemplateCapture): PartData
  local function pack(id: integer): PartData
    local node: PartData = {part = portable(objects.part(id), opts.content)}
    if groups.is_group(id) then
      node.members = {}
      for i, member in ipairs(groups.members(id)) do
        node.members[i] = pack(member)
      end
    end
    return node
  end
  return pack(part_at(at).id)
end

local function make_part(data: PartData, at: contracts.TemplateAt): contracts.TemplateMade
  if type(data) ~= "table" or type(data.part) ~= "table" then
    error("the template holds no part", 0)
  end
  local function unpack_node(node: PartData, index: integer, into: integer): objects.Part
    local part = objects.restore_part(node.part, index)
    if node.members then
      api.node_set(graph.head(part.id), {role = "bus"})
    end
    if into then
      groups.add(part.id, into)
    end
    for _, member in ipairs(node.members or {}) do
      unpack_node(member, nil, part.id)
    end
    return part
  end
  local made = unpack_node(data, at.index and at.index + 1 or nil, nil)
  return {
    part = made.id,
    message = string.format("%s “%s” made from a template", data.members and "group" or "part", made.name),
  }
end

kinds.core("template", "part")
templates.define(
  "part",
  {
    title = "part",
    views = {"arrange"},
    capture = capture_part,
    make = make_part,
  } as contracts.TemplateKind<PartData>
)

--- The lines of the inserts of a chain text: no header, no ids, no
--- checks.
local function rack_body(text: string): {string}
  local out: {string} = {}
  local first = true
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    if first then
      first = false
    elseif line:match("^checks%s*$") then
      break
    elseif line:match("%S") then
      out[#out + 1] = (line:gsub(" #%d+", ""))
    end
  end
  return out
end

local function capture_rack(at: contracts.TemplateAt, _: contracts.TemplateCapture): string
  local part = part_at(at)
  local body = rack_body(api.chain_text({part = part.id}))
  if #body == 0 then
    error("the part has no devices to save", 0)
  end
  return string.format("chain 1 %q\n%s\n", part.name, table.concat(body, "\n"))
end

local function make_rack(text: string, at: contracts.TemplateAt): contracts.TemplateMade
  local part = part_at(at)
  local body = rack_body(text)
  local now = api.chain_text({part = part.id})
  local applied = api.chain_apply({part = part.id}, now:gsub("\n*$", "\n") .. table.concat(body, "\n") .. "\n")
  if not applied.applied then
    error(applied.message, 0)
  end
  return {
    part = part.id,
    message = string.format("%d device%s added to “%s”", #body, #body == 1 and "" or "s", part.name),
  }
end

kinds.core("template", "rack")
templates.define(
  "rack",
  {
    title = "rack",
    ending = "chain",
    views = {"arrange"},
    capture = capture_rack,
    make = make_rack,
    encode = function(text: string): string return text end,
    decode = function(text: string): string, integer
      local version = text:match("^chain%s+(%d+)")
      if not version then
        error("a rack template starts with `chain 1`", 0)
      end
      return text, 1
    end,
  } as contracts.TemplateKind<string>
)

return M
