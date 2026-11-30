--- The kinds of template of the core: `part` (a part, or a group with
--- every part in it), `rack` (the inserts of a part, as a text of the
--- chain language, which links as a linked rack), `project` (a song's
--- tempo, time signature, key and parts) and `lane` (an automation
--- lane). paw/export.tl defines `export`.
local api = require("paw.api")
local type contracts = require("paw.contracts")
local graph = require("paw.graph")
local groups = require("paw.groups")
local kinds = require("paw.kinds")
local objects = require("paw.objects")
local templates = require("paw.templates")
local type types = require("paw.types")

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

--- The part `id` as a part template keeps it, with the parts in it when
--- it is a group.
local function pack_part(id: integer, content: boolean): PartData
  local node: PartData = {part = portable(objects.part(id), content)}
  if groups.is_group(id) then
    node.members = {}
    for i, member in ipairs(groups.members(id)) do
      node.members[i] = pack_part(member, content)
    end
  end
  return node
end

--- Make the part of `node` at `index` of the list of parts (the end when
--- nil), in the group `into` when given, and the parts in it.
local function unpack_part(node: PartData, index: integer, into: integer): objects.Part
  local part = objects.restore_part(node.part, index)
  if node.members then
    api.node_set(graph.head(part.id), {role = "bus"})
  end
  if into then
    groups.add(part.id, into)
  end
  for _, member in ipairs(node.members or {}) do
    unpack_part(member, nil, part.id)
  end
  return part
end

local function capture_part(at: contracts.TemplateAt, opts: contracts.TemplateCapture): PartData
  return pack_part(part_at(at).id, opts.content)
end

local function make_part(data: PartData, at: contracts.TemplateAt): contracts.TemplateMade
  if type(data) ~= "table" or type(data.part) ~= "table" then
    error("the template holds no part", 0)
  end
  local made = unpack_part(data, at.index and at.index + 1 or nil, nil)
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

--- The text of a rack template named `name` with the lines `body`.
local function rack_text(name: string, body: {string}): string
  return string.format("chain 1 %q\n%s\n", name, table.concat(body, "\n"))
end

local function capture_rack(at: contracts.TemplateAt, _: contracts.TemplateCapture): string
  local part = part_at(at)
  local body = rack_body(api.chain_text({part = part.id}))
  if #body == 0 then
    error("the part has no devices to save", 0)
  end
  return rack_text(part.name, body)
end

local function make_rack(text: string, at: contracts.TemplateAt): contracts.TemplateMade
  local part = part_at(at)
  local body = rack_body(text)
  local now = api.chain_text({part = part.id})
  local before = #part:devices()
  local applied = api.chain_apply({part = part.id}, now:gsub("\n*$", "\n") .. table.concat(body, "\n") .. "\n")
  if not applied.applied then
    error(applied.message, 0)
  end
  local added = #part:devices() - before
  return {
    part = part.id,
    message = string.format("%d device%s added to “%s”", added, added == 1 and "" or "s", part.name),
  }
end

--- The definition of the linked rack named `name`, or nil.
local function rack_named(name: string): types.RackDef
  for _, def in ipairs(api.rack_list()) do
    if def.name == name then
      return def
    end
  end
  return nil
end

--- Each split in `split`, itself too, that follows a rack definition.
local function linked_splits(split: types.ChainSplit, out: {types.ChainSplit}): {types.ChainSplit}
  if split.linked then
    out[#out + 1] = split
  end
  for _, branch in ipairs(split.branches or {}) do
    for _, node in ipairs(branch.nodes or {}) do
      if node.split then
        linked_splits(node.split, out)
      end
    end
  end
  return out
end

--- The splits of the part `part` that follow a rack definition.
local function linked_of(part: integer): {types.ChainSplit}
  local chain = api.chain_get({part = part})
  return chain and linked_splits(chain.root, {}) or {}
end

--- How many splits of the song follow the rack definition `rack`.
local function instance_count(rack: integer): integer
  local count = 0
  for _, part in ipairs(api.part_list({all = true})) do
    for _, split in ipairs(linked_of(part)) do
      if split.linked.of == rack then
        count = count + 1
      end
    end
  end
  return count
end

--- The values that the instance `split` of the part `part` overrides, in
--- words: `compressor ratio` for a parameter of a device, the field
--- alone for a split or a branch.
local function override_words(part: integer, split: types.ChainSplit): {string}
  local kind_of: {integer: string} = {}
  for _, device in ipairs(objects.part(part):devices()) do
    kind_of[device.id] = device.kind
  end
  local ids = split.linked.overrides and split.linked.overrides.ids or {}
  local out: {string} = {}
  for _, key in ipairs(api.rack_overrides({part = part}, split.id)) do
    local def, field = key:match("^#(%d+)%.(.+)$")
    local here = def and (ids[math.tointeger(tonumber(def))] or (ids as {string: integer})[def])
    local kind = here and kind_of[here]
    out[#out + 1] = kind and (kind .. " " .. field) or field or key
  end
  return out
end

--- The place at the end of the chain of the part `part`, or nil when the
--- part has no chain and no devices.
local function end_of_chain(part: integer): types.ChainPlace
  local chain = api.chain_get({part = part})
  if chain then
    return {branch = chain.root.branches[1].id}
  end
  local devices = api.part_get(part).devices or {}
  return #devices > 0 and {after = devices[#devices]} or nil
end

--- Put a new instance of the rack definition `rack` at the end of the
--- chain of the part `part`.
local function place_rack(part: integer, rack: integer)
  local h: types.ChainOwner = {part = part}
  local place = end_of_chain(part)
  if place then
    api.rack_place(h, rack, place)
    return
  end
  local empty = api.chain_split_add(h, "chain")
  api.rack_place(h, rack, {before = empty})
  api.chain_remove(h, empty)
end

local function link_rack(text: string, at: contracts.TemplateAt, name: string): contracts.TemplateMade
  local part = part_at(at)
  local before = #part:devices()
  local def = rack_named(name)
  if def then
    place_rack(part.id, def.id)
  else
    for _, d in ipairs(api.chain_lint(text).diagnostics) do
      if d.severity == "error" then
        error(string.format("the rack template %s: line %d: %s", name, d.line, d.message), 0)
      end
    end
    local h: types.ChainOwner = {part = part.id}
    local split = api.chain_split_add(h, "chain", nil, {name = name})
    def = {id = api.rack_define(h, split, name)}
    api.rack_redefine(def.id, text)
  end
  local devices = #part:devices() - before
  local count = instance_count(def.id)
  return {
    part = part.id,
    message = string.format(
      "linked rack “%s” added to “%s”: %d device%s, %d instance%s",
      name,
      part.name,
      devices,
      devices == 1 and "" or "s",
      count,
      count == 1 and "" or "s"
    ),
  }
end

local function rack_instances(at: contracts.TemplateAt): {contracts.TemplateInstance}
  local out: {contracts.TemplateInstance} = {}
  if not at.part then
    return out
  end
  local names: {integer: string} = {}
  for _, def in ipairs(api.rack_list()) do
    names[def.id] = def.name
  end
  for _, split in ipairs(linked_of(at.part)) do
    local name = names[split.linked.of]
    if name then
      out[#out + 1] = {
        kind = "rack",
        name = name,
        part = at.part,
        id = split.id,
        overrides = override_words(at.part, split),
      }
    end
  end
  return out
end

local function existing_rack(name: string): types.RackDef
  local def = rack_named(name)
  if not def then
    error(string.format("the project has no linked rack %s", name), 0)
  end
  return def
end

local rack_link: contracts.TemplateLink<string> = {
  make = link_rack,
  held = function(name: string): string
    local def = rack_named(name)
    return def and rack_text(name, rack_body(api.rack_text(def.id)))
  end,
  at = rack_instances,
  push = function(instance: contracts.TemplateInstance): string
    api.rack_apply({part = instance.part}, instance.id)
    return rack_text(instance.name, rack_body(api.rack_text(existing_rack(instance.name).id)))
  end,
  pull = function(name: string, text: string): integer
    local def = existing_rack(name)
    api.rack_redefine(def.id, text)
    return instance_count(def.id)
  end,
  unlink = function(instance: contracts.TemplateInstance) api.rack_unlink({part = instance.part}, instance.id) end,
}

kinds.core("template", "rack")
templates.define(
  "rack",
  {
    title = "rack",
    ending = "chain",
    views = {"arrange"},
    capture = capture_rack,
    make = make_rack,
    link = rack_link,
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

--- A song as a project template keeps it: its tempo, time signature and
--- key, and its parts at the top with the parts in each group. `marks`
--- and `regions` only with the content.
local record ProjectData
  tempo: number
  sig_num: integer
  sig_den: integer
  key: string
  parts: {PartData}
  marks: {types.Mark}
  regions: {types.Region}
end

local function capture_project(_: contracts.TemplateAt, opts: contracts.TemplateCapture): ProjectData
  local project = api.project_get()
  local data: ProjectData = {
    tempo = project.tempo,
    sig_num = project.sig_num,
    sig_den = project.sig_den,
    key = project.key,
    parts = {},
  }
  for _, id in ipairs(api.part_list()) do
    if not api.part_get(id).parent then
      data.parts[#data.parts + 1] = pack_part(id, opts.content)
    end
  end
  if opts.content then
    data.marks, data.regions = project.marks, project.regions
  end
  return data
end

local function make_project(data: ProjectData, _: contracts.TemplateAt): contracts.TemplateMade
  if type(data) ~= "table" or type(data.parts) ~= "table" then
    error("the template holds no song", 0)
  elseif #api.part_list() > 0 then
    error("a project template starts an empty song: `:new` first, then insert it", 0)
  end
  api.project_set({tempo = data.tempo, sig_num = data.sig_num, sig_den = data.sig_den})
  if data.key then
    api.project_set({key = data.key})
  end
  if data.marks or data.regions then
    api.project_set({marks = data.marks, regions = data.regions})
  end
  local first: objects.Part
  for _, node in ipairs(data.parts) do
    local made = unpack_part(node, nil, nil)
    first = first or made
  end
  local count = #api.part_list()
  return {
    part = first and first.id or nil,
    message = string.format("song made from a template: %d part%s", count, count == 1 and "" or "s"),
  }
end

kinds.core("template", "project")
templates.define(
  "project",
  {
    title = "project",
    views = {"arrange"},
    capture = capture_project,
    make = make_project,
  } as contracts.TemplateKind<ProjectData>
)

--- An automation lane as a lane template keeps it: what it moves (a
--- parameter or the state of a device by the kind of the device), and
--- its states. `points` only with the content.
local record LaneData
  target: types.LaneTarget
  device: string
  param: string
  enabled: boolean
  states: {types.LaneState}
  points: {types.LanePoint}
end

--- The kind of the device `id` of the part `part`, or nil.
local function device_kind(part: integer, id: integer): string
  for _, device in ipairs(objects.part(part):devices()) do
    if device.id == id then
      return device.kind
    end
  end
  return nil
end

--- The first device of the kind `kind` of the part `part`, or nil.
local function device_of_kind(part: integer, kind: string): integer
  for _, device in ipairs(objects.part(part):devices()) do
    if device.kind == kind then
      return device.id
    end
  end
  return nil
end

--- What a lane moves, in words: `volume`, `compressor ratio`.
local function lane_words(data: LaneData): string
  if data.target == "param" then
    return data.device .. " " .. data.param
  elseif data.target == "state" then
    return "the state of " .. data.device
  end
  return data.target as string
end

local function capture_lane(at: contracts.TemplateAt, opts: contracts.TemplateCapture): LaneData
  if not at.lane then
    error("no automation lane at the cursor: move to the row of a lane", 0)
  end
  local lane = api.lane_get(at.lane)
  if lane.target == "macro" then
    error("a lane of a macro is not kept as a template: it moves a macro of this chain only", 0)
  end
  local data: LaneData = {target = lane.target, param = lane.param, enabled = lane.enabled}
  if lane.device then
    data.device = device_kind(lane.part, lane.device)
  end
  if lane.target == "state" then
    data.states = objects.lane(lane.id):states()
  end
  if opts.content then
    data.points = api.lane_points(lane.id)
  end
  return data
end

local function make_lane(data: LaneData, at: contracts.TemplateAt): contracts.TemplateMade
  if type(data) ~= "table" or not data.target then
    error("the template holds no lane", 0)
  end
  local part = part_at(at)
  local device: integer
  if data.device then
    device = device_of_kind(part.id, data.device)
    if not device then
      error(string.format("“%s” has no %s for the lane to move", part.name, data.device), 0)
    end
  end
  api.lane_add(
    part.id,
    {
      target = data.target,
      device = device,
      param = data.param,
      enabled = data.enabled,
      states = data.states,
      points = data.points,
    }
  )
  return {part = part.id, message = string.format("lane of %s added to “%s”", lane_words(data), part.name)}
end

kinds.core("template", "lane")
templates.define(
  "lane",
  {
    title = "lane",
    views = {"arrange"},
    capture = capture_lane,
    make = make_lane,
  } as contracts.TemplateKind<LaneData>
)

return M
