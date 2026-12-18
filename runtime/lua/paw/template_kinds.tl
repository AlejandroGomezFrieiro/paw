--- The kinds of template of the core: `part` (a part, or a group with
--- every part in it), `rack` (the inserts of a part, as a text of the
--- chain language, which links as a linked rack), `project` (a song's
--- tempo, time signature, key and parts) and `lane` (an automation
--- lane). paw/export.tl defines `export`.
local api = require("paw.api")
local type contracts = require("paw.contracts")
local chain_lib = require("paw.chain")
local graph = require("paw.graph")
local groups = require("paw.groups")
local kinds = require("paw.kinds")
local objects = require("paw.objects")
local rack_keys = require("paw.rack_keys")
local templates = require("paw.templates")
local type types = require("paw.types")

--- A part as a part template keeps it, and the parts in it when it is a
--- group.
local record PartData
  part: objects.PartSnapshot
  members: {PartData}
  --- The chain of its inserts as a text of the chain language, when it
  --- has splits or racks, and the ids that the text gives its devices, in
  --- the order of `part.devices`.
  chain: string
  devices: {integer}
end

--- What other modules use of the kind `rack`: the devices view makes its
--- commands of racks with it.
local record M
  rack_body: function(text: string): {string}
  refill: function(part: integer, split: integer, text: string, at: contracts.TemplateAt): string
end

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

--- True when the chain of the part `id` has a split or a rack: a list of
--- devices does not keep its shape.
local function has_shape(id: integer): boolean
  local chain = api.chain_get({part = id})
  if not chain then
    return false
  end
  local root = chain.root
  if root.kind ~= "chain" or #root.branches ~= 1 or #(root.macros or {}) > 0 or #(root.modulators or {}) > 0 then
    return true
  end
  for _, node in ipairs(root.branches[1].nodes) do
    if node.split then
      return true
    end
  end
  return false
end

--- The part `id` as a part template keeps it, with the parts in it when
--- it is a group.
local function pack_part(id: integer, content: boolean): PartData
  local part = objects.part(id)
  local node: PartData = {part = portable(part, content)}
  if has_shape(id) then
    node.chain = api.chain_text({part = id})
    node.devices = {}
    for i, device in ipairs(part:devices()) do
      node.devices[i] = device.id
    end
  end
  if groups.is_group(id) then
    node.members = {}
    for i, member in ipairs(groups.members(id)) do
      node.members[i] = pack_part(member, content)
    end
  end
  return node
end

--- The chain text of `node` for the part `part`, which holds its devices
--- in the same order: each device with the id that it has now, each other
--- node with none, so that it is made new. Nil when `node` keeps no chain.
local function shape_text(node: PartData, part: objects.Part): string
  if not node.chain then
    return nil
  end
  local now: {integer: integer} = {}
  for i, device in ipairs(part:devices()) do
    if node.devices[i] then
      now[node.devices[i]] = device.id
    end
  end
  return (
    node.chain:gsub(' rev="?[%w]*"?', ""):gsub(
      " #(%d+)",
      function(id: string): string
        local here = now[math.tointeger(tonumber(id))]
        return here and (" #" .. here) or ""
      end
    )
  )
end

--- Give the part `part` the shape of the chain that `node` keeps. A shape
--- that does not fit any more leaves the devices in series, and gives the
--- reason.
local function reshape(node: PartData, part: objects.Part): string
  local text = shape_text(node, part)
  if not text then
    return nil
  end
  local applied = api.chain_apply({part = part.id}, text, {force = true})
  return not applied.applied and applied.message or nil
end
--- Make the part of `node` at `index` of the list of parts (the end when
--- nil), in the group `into` when given, and the parts in it.
local function unpack_part(node: PartData, index: integer, into: integer): objects.Part
  local part = objects.restore_part(node.part, index)
  local why = reshape(node, part)
  if why then
    api.log(string.format("the part %s keeps its devices in series: %s", part.name, why), "warn")
  end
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
  local home = at.index and at.part and groups.home(at.part)
  if home then
    groups.add(made.id, home)
  end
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

--- The lines of a text after its header and before its `checks`.
local function inserts_of(text: string): {string}
  local out: {string} = {}
  local first = true
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    if first then
      first = false
    elseif line:match("^checks%s*$") then
      break
    elseif line:match("%S") then
      out[#out + 1] = line
    end
  end
  return out
end

--- The part of `line` before its links (`->`), and the links.
local function head_links(line: string): string, string
  local head, links = line:match("^(.-)%s*%->%s*(.*)$")
  if head then
    return head, links
  end
  return line, nil
end

--- The ids that the links of the modulators of `lines` name.
local function link_targets(lines: {string}): {string: boolean}
  local out: {string: boolean} = {}
  for _, line in ipairs(lines) do
    local _, links = head_links(line)
    for id in (links or ""):gmatch("#(%d+)%.") do
      out[id] = true
    end
  end
  return out
end

--- `lines` as a rack template keeps them: a node keeps its id only when a
--- link of a modulator names it, so that the macros come with the rack.
local function template_lines(lines: {string}): {string}
  local keep = link_targets(lines)
  local out: {string} = {}
  for i, line in ipairs(lines) do
    local head, links = head_links(line)
    local modulator = links ~= nil or line:match("^%s*macro%s") ~= nil
    head = head:gsub(
      " #(%d+)", function(id: string): string return (not modulator and keep[id]) and (" #" .. id) or "" end
    )
    out[i] = links and (head .. " -> " .. links) or head
  end
  return out
end

--- The lines of the inserts of a chain text: no header, no checks, and
--- no ids but those of the targets of links.
local function rack_body(text: string): {string}
  return template_lines(inserts_of(text))
end

--- The name in the header of a rack template, or nil.
local function rack_name(text: string): string
  return text:match('^chain%s+%d+%s+"(.-)"')
end

--- The text of a rack template named `name` with the lines `body`.
local function rack_text(name: string, body: {string}): string
  return string.format("chain 1 %q\n%s\n", name, table.concat(body, "\n"))
end

--- The id of the node of a line of a chain text, or nil.
local function line_id(line: string): integer
  return math.tointeger(tonumber(line:match("^%s*%S+ #(%d+)")))
end

--- `lines` with the key of each device that listens to a part named in a
--- comment, so that a rack template keeps what its devices listen to.
local function with_keys(part: objects.Part, lines: {string}): {string}
  local keyed: {integer: string} = {}
  for _, device in ipairs(part:devices()) do
    local from = device:get().sidechain
    if from then
      keyed[device.id] = api.part_get(from).name
    end
  end
  local out: {string} = {}
  for i, line in ipairs(lines) do
    local id = line_id(line)
    out[i] = id and keyed[id] and rack_keys.with_key(line, keyed[id]) or line
  end
  return out
end

--- The indent of `line`, in characters.
local function indent_of(line: string): integer
  return #line:match("^%s*")
end

--- The place of the line of the node `id` in `lines`, and the place of
--- the last line under it. Nil when no line has the node.
local function block_of(lines: {string}, id: integer): integer, integer
  for i, line in ipairs(lines) do
    if line_id(line) == id then
      local last = i
      while lines[last + 1] and indent_of(lines[last + 1]) > indent_of(line) do
        last = last + 1
      end
      return i, last
    end
  end
  return nil, nil
end

--- `lines` from `first` to `last`, each with `drop` characters less of
--- indent.
local function dedent(lines: {string}, first: integer, last: integer, drop: integer): {string}
  local out: {string} = {}
  for i = first, last do
    out[#out + 1] = lines[i]:sub(drop + 1)
  end
  return out
end

--- The lines of the split `id` as the inserts of a rack: what a `rack`
--- holds, or the split itself. Nil when the chain does not have it.
local function split_lines(lines: {string}, id: integer): {string}
  local first, last = block_of(lines, id)
  if not first then
    return nil
  end
  local indent = indent_of(lines[first])
  if lines[first]:match("^%s*rack ") then
    return dedent(lines, first + 1, last, indent + 2)
  end
  return dedent(lines, first, last, indent)
end

--- The name of the split `id` of the part `part`, or nil.
local function split_name(part: integer, id: integer): string
  local chain = api.chain_get({part = part})
  local found = chain and chain_lib.find(chain, id)
  local name = found and found.split and found.split.name
  return name ~= "" and name or nil
end

local function capture_rack(at: contracts.TemplateAt, _: contracts.TemplateCapture): string
  local part = part_at(at)
  local lines = with_keys(part, inserts_of(api.chain_text({part = part.id})))
  local name = part.name
  if at.node then
    lines = split_lines(lines, at.node) or lines
    name = split_name(part.id, at.node) or name
  end
  local body = template_lines(lines)
  if #body == 0 then
    error("the part has no devices to save", 0)
  end
  return rack_text(name, body)
end

--- Stop with the first error of the rack template `name` before anything
--- changes.
local function check_rack(name: string, body: {string})
  for _, d in ipairs(api.chain_lint(rack_text(name, body)).diagnostics) do
    if d.severity == "error" then
      error(string.format("the rack template %s: line %d: %s", name, d.line, d.message), 0)
    end
  end
end

--- The split `id` of the chain of the part `part`.
local function split_of(part: integer, id: integer): types.ChainSplit
  return chain_lib.find(api.chain_get({part = part}), id).split
end

--- Make the devices of the rack `split` of the part `part` the lines
--- `body`, in place of what it holds.
local function fill_rack(part: integer, split: integer, body: {string})
  local h: types.ChainOwner = {part = part}
  local lines: {string} = {}
  for line in (api.chain_text(h) .. "\n"):gmatch("([^\n]*)\n") do
    lines[#lines + 1] = line
  end
  local first, last = block_of(lines, split)
  local pad = string.rep(" ", indent_of(lines[first]) + 2)
  local out: {string} = {}
  for i = 1, first do
    out[#out + 1] = lines[i]
  end
  for _, line in ipairs(body) do
    out[#out + 1] = pad .. line
  end
  for i = last + 1, #lines do
    out[#out + 1] = lines[i]
  end
  local applied = api.chain_apply(h, table.concat(out, "\n"))
  if not applied.applied then
    error(applied.message, 0)
  end
end

--- The id of the node of a line of a template, or nil.
local function own_id(line: string): string
  local head = head_links(line)
  return (head:gsub("%s*%-%-.*$", "")):match(" #(%d+)")
end

--- The first word of a line: the kind of its node, or `|`.
local function word_of(line: string): string
  return line:match("^%s*(%S+)")
end

--- A block of modulators of a template: the line of the container it is
--- in (0 for the rack), and its lines under `mods`, with their indent
--- after the indent of `mods`.
local record ModsBlock
  container: integer
  lines: {string}
end

--- The lines of a template without its `mods` blocks, the old id of each
--- of those lines, and the blocks.
local function split_mods(lines: {string}): {string}, {integer: string}, {ModsBlock}
  local plain: {string} = {}
  local olds: {integer: string} = {}
  local blocks: {ModsBlock} = {}
  local i = 1
  while i <= #lines do
    local line = lines[i]
    local depth = indent_of(line)
    if line:match("^%s*mods%s*$") then
      local block: ModsBlock = {container = 0, lines = {}}
      for k = #plain, 1, -1 do
        if indent_of(plain[k]) < depth then
          block.container = k
          break
        end
      end
      i = i + 1
      while lines[i] and indent_of(lines[i]) > depth do
        block.lines[#block.lines + 1] = lines[i]:sub(depth + 1)
        i = i + 1
      end
      blocks[#blocks + 1] = block
    else
      plain[#plain + 1] = (line:gsub(" #%d+", ""))
      olds[#plain] = own_id(line)
      i = i + 1
    end
  end
  return plain, olds, blocks
end

--- The line `line` of a modulator with the targets of its links mapped by
--- `map`. A link whose target does not map goes, and its id goes into
--- `lost`.
local function map_links(line: string, map: {string: string}, lost: {string}): string
  local head, links = head_links(line)
  head = head:gsub(" #%d+", "")
  if not links then
    return head
  end
  local kept: {string} = {}
  for link in (links .. ","):gmatch("%s*([^,]-)%s*,") do
    local id = link:match("^#(%d+)%.")
    if id and map[id] then
      kept[#kept + 1] = (link:gsub("^#%d+", "#" .. map[id]))
    elseif id then
      lost[#lost + 1] = "#" .. id
    end
  end
  return #kept > 0 and (head .. " -> " .. table.concat(kept, ", ")) or head
end

--- Give the rack `split` of the part `part`, filled from the template
--- lines `plain`, the modulators `blocks`. A link goes to the node that
--- has the place and the kind of its old target. Gives the ids of the
--- targets that did not map.
local function put_mods(
  part: integer, split: integer, plain: {string}, olds: {integer: string}, blocks: {ModsBlock}
): {string}
  local lost: {string} = {}
  if #blocks == 0 then
    return lost
  end
  local h: types.ChainOwner = {part = part}
  local lines: {string} = {}
  for line in (api.chain_text(h) .. "\n"):gmatch("([^\n]*)\n") do
    lines[#lines + 1] = line
  end
  local first, last = block_of(lines, split)
  local map: {string: string} = {}
  if last - first == #plain then
    for k, old in pairs(olds) do
      local now = lines[first + k]
      if word_of(now) == word_of(plain[k]) then
        map[old] = own_id(now)
      end
    end
  end
  table.sort(blocks, function(a: ModsBlock, b: ModsBlock): boolean return a.container > b.container end)
  for _, block in ipairs(blocks) do
    local at = first + block.container
    local stop = at
    while stop < last and indent_of(lines[stop + 1]) > indent_of(lines[at]) do
      stop = stop + 1
    end
    local pad = string.rep(" ", indent_of(lines[at]) + 2)
    local add: {string} = {pad .. "mods"}
    for _, line in ipairs(block.lines) do
      add[#add + 1] = pad .. map_links(line, map, lost)
    end
    for j = #add, 1, -1 do
      table.insert(lines, stop + 1, add[j])
    end
  end
  local applied = api.chain_apply(h, table.concat(lines, "\n"))
  if not applied.applied then
    error(applied.message, 0)
  end
  return lost
end

--- Fill the rack `split` of the part `part` from the rack template
--- `text`: its devices, then its macros and modulators. Gives the words
--- of the links that did not map, or nil.
local function load_rack(part: integer, split: integer, text: string, name: string): string
  local plain, olds, blocks = split_mods(inserts_of(text))
  fill_rack(part, split, plain)
  local lost = put_mods(part, split, plain, olds, blocks)
  if #lost == 0 then
    return nil
  end
  return string.format(
    "%s: %d macro link%s not kept: %s %s not in the rack",
    name,
    #lost,
    #lost == 1 and "" or "s",
    table.concat(lost, ", "),
    #lost == 1 and "is" or "are"
  )
end

--- Stop with the first error of the devices of the rack template `text`
--- before anything changes.
local function check_text(name: string, text: string)
  local plain = split_mods(inserts_of(text))
  check_rack(name, plain)
end

--- Fill the keys that `body` names for the devices of the rack `split`
--- of the part `part`, as `at.keys` chose them or by a guess. Gives the
--- words of the message, or nil when the rack has no keys.
local function fill_keys(part: integer, split: integer, body: {string}, at: contracts.TemplateAt): string
  local wanted, names = rack_keys.wanted(body)
  if #names == 0 then
    return nil
  end
  local keys = rack_keys.fill(names, at.keys, part)
  rack_keys.apply(rack_keys.devices_of(split_of(part, split)), wanted, keys)
  return "keys " .. rack_keys.words(keys)
end

--- `message`, and each of `more` that is there after it.
local function with_words(message: string, ...: string): string
  local out = message
  for i = 1, select("#", ...) do
    local words = select(i, ...)
    if words then
      out = out .. "; " .. words
    end
  end
  return out
end

local function make_rack(text: string, at: contracts.TemplateAt): contracts.TemplateMade
  local part = part_at(at)
  local body = rack_body(text)
  local name = rack_name(text) or "rack"
  check_text(name, text)
  local before = #part:devices()
  local split = api.chain_split_add({part = part.id}, "chain", at.place, {name = name})
  local lost = load_rack(part.id, split, text, name)
  local added = #part:devices() - before
  return {
    part = part.id,
    message = with_words(
      string.format("rack “%s” added to “%s”: %d device%s", name, part.name, added, added == 1 and "" or "s"),
      fill_keys(part.id, split, body, at),
      lost
    ),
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

--- Put a new instance of the rack definition `rack` at `place` of the
--- chain of the part `part`, or at its end when nil. Gives the instance.
local function place_rack(part: integer, rack: integer, place: types.ChainPlace): integer
  local h: types.ChainOwner = {part = part}
  place = place or end_of_chain(part)
  if place then
    return api.rack_place(h, rack, place)
  end
  local empty = api.chain_split_add(h, "chain")
  local instance = api.rack_place(h, rack, {before = empty})
  api.chain_remove(h, empty)
  return instance
end

local function link_rack(text: string, at: contracts.TemplateAt, name: string): contracts.TemplateMade
  local part = part_at(at)
  local before = #part:devices()
  local def = rack_named(name)
  local instance: integer
  if def then
    instance = place_rack(part.id, def.id, at.place)
  else
    check_text(name, text)
    local h: types.ChainOwner = {part = part.id}
    instance = api.chain_split_add(h, "chain", at.place, {name = name})
    def = {id = api.rack_define(h, instance, name)}
    api.rack_redefine(def.id, text)
  end
  local devices = #part:devices() - before
  local count = instance_count(def.id)
  return {
    part = part.id,
    message = with_words(
      string.format(
        "linked rack “%s” added to “%s”: %d device%s, %d instance%s",
        name,
        part.name,
        devices,
        devices == 1 and "" or "s",
        count,
        count == 1 and "" or "s"
      ),
      fill_keys(part.id, instance, rack_body(text), at)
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

M.rack_body = rack_body

--- Make the rack `split` of the part `part` hold the devices of the rack
--- template `text` again, in place of what it holds (one undo step).
--- Gives the words of the message.
function M.refill(part: integer, split: integer, text: string, at: contracts.TemplateAt): string
  local body = rack_body(text)
  local name = rack_name(text) or "rack"
  check_text(name, text)
  local before = #rack_keys.devices_of(split_of(part, split))
  local lost = load_rack(part, split, text, name)
  local now = #rack_keys.devices_of(split_of(part, split))
  return with_words(
    string.format("%d device%s, %d before", now, now == 1 and "" or "s", before), fill_keys(part, split, body, at), lost
  )
end

local rack_link: contracts.TemplateLink<string> = {
  make = link_rack,
  held = function(name: string): string
    local def = rack_named(name)
    return def and rack_text(name, template_lines(inserts_of(api.rack_text(def.id))))
  end,
  at = rack_instances,
  push = function(instance: contracts.TemplateInstance): string
    api.rack_apply({part = instance.part}, instance.id)
    return rack_text(instance.name, template_lines(inserts_of(api.rack_text(existing_rack(instance.name).id))))
  end,
  pull = function(name: string, text: string): integer
    local def = existing_rack(name)
    api.rack_redefine(def.id, text)
    return instance_count(def.id)
  end,
  unlink = function(instance: contracts.TemplateInstance) api.rack_unlink({part = instance.part}, instance.id) end,
  define = function(at: contracts.TemplateAt, name: string) api.rack_define({part = at.part}, at.node, name) end,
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
    encode = function(text: string, _: integer, name: string): string
      return (
        text:gsub(
          '^chain%s+(%d+)%s+"[^"\n]*"',
          function(version: string): string return string.format("chain %s %q", version, name) end,
          1
        )
      )
    end,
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
