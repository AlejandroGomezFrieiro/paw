--- The part graph of a part: its nodes of the mix and the wires that end
--- in it, as the kernel keeps them, and the project graph, the union of
--- the part graphs with the default outputs. The head of a part is the
--- node that its row and its column in the mixer control.
--- `paw.api.node_set` changes a node. `connect` and `disconnect` change
--- the wires, each as one undo step with a message, and `export` and
--- `import` give and apply the text of a part graph.
local api = require("paw.api")
local events = require("paw.events")
local songmaster = require("paw.songmaster")
local type types = require("paw.types")

local record M
  --- What `paw.graph.project` keeps: `mix` the strips, buses, sends,
  --- VCAs and the master; `all` also the lanes and the other nodes.
  enum Filter
    "mix"
    "all"
  end

  record ProjectOptions
    filter: Filter
  end

  --- An end of a wire: a `WireEnd`, a path of the chain language
  --- (`@"Bass"`, `@"Bass#s1"`, `@"Bass#12.key"`, `@"Kit#12.out2"`), or the name of a part.
  type End = types.WireEnd | string

  --- A part: its id, its object or its name.
  type Owner = integer | string | Part

  record Part
    id: integer
  end

  record ConnectOptions
    --- Add a send node from `from` into `to`, in place of a wire.
    send: boolean
    --- The level of the new send in dB.
    level: number
    --- The new send takes the sound before the fader.
    pre: boolean
  end

  --- One device of a part as the graph view shows it, with the part it
  --- listens to (`key`).
  record Insert
    id: integer
    name: string
    kind: string
    key: integer
    bypass: boolean
  end

  --- The part that owns device `id`, or nil.
  device_part: function(id: integer): integer

  record ImportOptions
    --- Say what would change, and change nothing.
    dry_run: boolean
    --- Apply even when the text was printed before the part changed.
    force: boolean
    --- `source` is the path of a file that holds the text.
    file: boolean
  end
end

local part_graph = api.part_get as function(integer, string): types.PartGraph
local part_name = api.part_get as function(integer, string): string

--- What was read since the last change, by `paw.events.stamp()`: a
--- frame asks for the graph of each part many times, and each read is a
--- call into the kernel. The tables are only read.
local kept_graph: {integer: types.PartGraph | boolean} = {}
local kept_owner: {integer: integer | boolean} = {}
local kept_stamp = -1

local function keep_current()
  local now = events.stamp()
  if now ~= kept_stamp then
    kept_graph, kept_owner, kept_stamp = {}, {}, now
  end
end

local kept_project: types.ProjectGraph
local kept_project_stamp = -1
local kept_mix: types.ProjectGraph

--- The parts that have the name `name`, in the order of the project.
local function named(name: string): {integer}
  local out: {integer} = {}
  for _, id in ipairs(api.part_list({all = true})) do
    if part_name(id, "name") == name then
      out[#out + 1] = id
    end
  end
  return out
end

--- The id of a part given by its id, its object or its name, or nil and
--- why.
function M.part(owner: M.Owner): integer, string
  if owner is integer then
    return owner
  elseif owner is string then
    if owner == "master" then
      return songmaster.id()
    end
    local found = named(owner)
    if #found == 1 then
      return found[1]
    elseif #found > 1 then
      return nil, string.format("two parts are called \"%s\": give the id of one", owner)
    end
    return nil, string.format("no part \"%s\"", owner)
  elseif owner then
    return (owner as M.Part).id
  end
  return nil, "no part given"
end

--- The part graph of a part, given by its id, its object or its name, or
--- nil for a part that is not there.
function M.of(owner: M.Owner): types.PartGraph
  local part = M.part(owner)
  if not part then
    return nil
  end
  keep_current()
  local kept = kept_graph[part]
  if kept == nil then
    local ok, graph = pcall(part_graph, part, "graph")
    kept = ok and graph or false
    kept_graph[part] = kept
  end
  return kept ~= false and kept as types.PartGraph or nil
end

--- The id of the head node of a part, or nil for a folder or a part that
--- is not there.
function M.head(part: integer): integer
  local graph = M.of(part)
  return graph and graph.head
end

--- The role of the head of a part: "strip", "bus", "vca" or "master", or
--- nil for a folder or a part that is not there.
function M.role(part: integer): types.Role
  local graph = M.of(part)
  if not graph then
    return nil
  end
  for _, node in ipairs(graph.nodes) do
    if node.id == graph.head then
      return node.role
    end
  end
  return nil
end

--- True when part `part` is a folder: a part that is there and has no
--- head. Its parts play where the folder would play.
function M.is_folder(part: integer): boolean
  local graph = M.of(part)
  return graph ~= nil and graph.head == nil
end

--- The heads of the VCAs whose control wires go to the gain of the head of
--- a part, in the order of the wires.
function M.vca_heads(part: integer): {integer}
  local graph = M.of(part)
  local out: {integer} = {}
  for _, wire in ipairs(graph and graph.wires or {}) do
    if wire.to.node == graph.head and wire.to.param == "gain" and wire.from.node then
      out[#out + 1] = wire.from.node
    end
  end
  return out
end

--- The part that owns node `id`, or nil when no part has it.
function M.part_of(id: integer): integer
  keep_current()
  local kept = kept_owner[id]
  if kept == nil then
    local ok, node = pcall(api.node_get, id)
    kept = ok and node.part or false
    kept_owner[id] = kept
  end
  return kept ~= false and kept as integer or nil
end

--- The node that the lanes of a part feed: its head when the head is a
--- strip, a bus or the master. Nil when the lanes are silent: the part is
--- a folder, a VCA or not there.
function M.lanes_feed(part: integer): integer
  local role = M.role(part)
  if role == "strip" or role == "bus" or role == "master" then
    return M.head(part)
  end
  return nil
end

--- How many sends of other parts feed the head of a part: the wires into
--- the head from nodes of another part that are not its head. The kernel
--- counts the same (`Routes::sends_into`).
function M.sends_in(part: integer): integer
  local graph = M.of(part)
  local n = 0
  for _, wire in ipairs(graph and graph.wires or {}) do
    local from = wire.from.node
    if wire.to.node == graph.head and not wire.to.param and from then
      local owner = M.part_of(from)
      if owner and owner ~= part and M.head(owner) ~= from then
        n = n + 1
      end
    end
  end
  return n
end

--- Whether `wire` belongs to the filter `mix`: no lane and no device
--- output pair.
local function in_mix(wire: types.ProjectWire): boolean
  return not wire.from.lane and not (wire.from.device and wire.kind ~= "key")
end

--- The project graph: the parts in the order of the screen, each node,
--- each wire with its kind (`audio`, `notes`, `control` or `key`), the
--- default outputs (`default = true`) and the part that keeps each wire
--- (`kept_in`), and a `revision` that changes only when a node or a wire
--- comes or goes. With `{ filter = "mix" }`, only the strips, buses,
--- sends, VCAs and the master and the wires between them.
function M.project(opts?: M.ProjectOptions): types.ProjectGraph
  local now = events.stamp()
  if now ~= kept_project_stamp or not kept_project then
    kept_project, kept_project_stamp, kept_mix = api.graph_project(), now, nil
  end
  if not opts or opts.filter ~= "mix" then
    return kept_project
  end
  if kept_mix then
    return kept_mix
  end
  local nodes: {types.GraphNode} = {}
  for _, node in ipairs(kept_project.nodes) do
    if node.role or node.level then
      nodes[#nodes + 1] = node
    end
  end
  local wires: {types.ProjectWire} = {}
  for _, wire in ipairs(kept_project.wires) do
    if in_mix(wire) then
      wires[#wires + 1] = wire
    end
  end
  kept_mix = {
    revision = kept_project.revision,
    parts = kept_project.parts,
    order = kept_project.order,
    nodes = nodes,
    wires = wires,
  }
  return kept_mix
end

local MADE = 2 ^ 52
local PLACES = 4096

--- The word of the text for a send node of a part: `s1`, `s2`.
function M.send_word(node: integer): string
  if node < MADE then
    return nil
  end
  return "s" .. math.floor(node % PLACES)
end

--- The node of a part graph whose word of the text is `word`: `s1`, or
--- an id.
local function local_node(part: integer, word: string): integer
  local graph = M.of(part)
  for _, node in ipairs(graph and graph.nodes or {}) do
    if tostring(node.id) == word or M.send_word(node.id) == word then
      return node.id
    end
  end
  return nil
end

local part_devices = api.part_get as function(integer, string): {integer}

--- The part that owns device `id`, or nil.
local function device_part(id: integer): integer
  for _, part in ipairs(api.part_list({all = true})) do
    for _, device in ipairs(part_devices(part, "devices") or {}) do
      if device == id then
        return part
      end
    end
  end
  return nil
end

local PORTS: {string: boolean} = {gain = true, key = true, pre = true, notes = true, midi = true}

local function is_port(word: string): boolean
  return PORTS[word] or word:match("^out%d+$") ~= nil
end

--- The `WireEnd` of an end, or nil and why.
function M.end_of(given: M.End): types.WireEnd, string
  if not (given is string) then
    return given as types.WireEnd
  end
  local text = given as string
  local path = text:match('^@"(.*)"$')
  if not path then
    local part, why = M.part(text)
    if not part then
      return nil, why
    end
    return {node = M.head(part)}
  end
  local port: string
  local base, word = path:match("^(.*)%.(%a+%d*)$")
  if base and is_port(word) then
    path, port = base, word
  end
  local name, where = path:match("^(.*)#([%w]+)$")
  local part, why = M.part(name or path)
  if not part then
    return nil, why
  end
  if not where then
    return {node = M.head(part), port = port ~= "gain" and port or nil, param = port == "gain" and port or nil}
  end
  local id = math.tointeger(tonumber(where))
  if id and device_part(id) == part then
    return {device = id, port = port or "key"}
  end
  local node = local_node(part, where)
  if not node then
    return nil, string.format("%s has no node #%s", part_name(part, "name"), where)
  end
  return {node = node, port = port ~= "gain" and port or nil, param = port == "gain" and port or nil}
end

--- The name of a node for a message: the name of its part for a head,
--- `Bass s1` for a send.
local function node_name(node: integer): string
  local part = M.part_of(node)
  if not part then
    return "node " .. tostring(node)
  end
  local name = part_name(part, "name")
  local word = M.send_word(node)
  return word and name .. " " .. word or name
end

--- The name of the part whose head is `node`, or of the part of a send.
local function owner_name(node: integer): string
  local part = M.part_of(node)
  return part and part_name(part, "name") or "node " .. tostring(node)
end

--- The name of a device for a message.
local function device_name(id: integer): string
  local ok, device = pcall(api.device_get, id)
  return ok and device and (device.name ~= "" and device.name or device.kind) or "device " .. tostring(id)
end

--- The part that the head `node` plays into now, by the project graph.
local function output_of(node: integer): integer
  for _, wire in ipairs(M.project().wires) do
    if
      wire.from.node == node and not wire.from.port and wire.to.node and not wire.to.param and wire.kind == "audio"
    then
      local part = M.part_of(wire.to.node)
      if part and M.head(part) == wire.to.node then
        return part
      end
    end
  end
  return nil
end

--- The first line of a kernel error, with no place of the code.
local function clean(err: string): string
  return (tostring(err):gsub("^runtime error: ", ""):gsub("^[^:]*:%d+: ", ""):match("^[^\n]*"))
end

--- The message of a new wire from `from` to `to`.
local function joined(from: types.WireEnd, to: types.WireEnd, before: integer): string
  if from.device then
    local holder = device_part(from.device)
    return string.format(
      "%s: %s %s plays into %s",
      holder and part_name(holder, "name") or "?",
      device_name(from.device),
      from.port,
      owner_name(to.node)
    )
  elseif to.device then
    local holder = device_part(to.device)
    return string.format(
      "%s: %s listens to %s", holder and part_name(holder, "name") or "?", device_name(to.device), owner_name(from.node)
    )
  elseif to.param == "gain" then
    return string.format("%s: %s moves its gain", owner_name(to.node), owner_name(from.node))
  elseif M.send_word(from.node) then
    return string.format("%s: send %s to %s", owner_name(from.node), M.send_word(from.node), owner_name(to.node))
  end
  local old = before and part_name(before, "name") or "none"
  return string.format("%s: output %s to %s", owner_name(from.node), old, owner_name(to.node))
end

--- Add a send node from the head `from` into the head `to`.
local function add_send(from: types.WireEnd, to: types.WireEnd, opts: M.ConnectOptions): boolean, string
  local part, target = M.part_of(from.node), M.part_of(to.node)
  if not part or M.head(part) ~= from.node or not target or M.head(target) ~= to.node then
    return false, "a send goes from the head of a part into the head of another part"
  end
  local sends = api.part_get(part).sends
  local level = opts.level or 0
  sends[#sends + 1] = {target = target, level = level, pre = opts.pre or nil}
  api.undo_label(nil)
  local ok, err = pcall(api.part_set, part, {sends = sends}) as (boolean, string)
  if not ok then
    return false, clean(err)
  end
  local message = string.format(
    "%s: send s%d to %s at %.1f dB", part_name(part, "name"), #sends, part_name(target, "name"), level
  )
  api.undo_label(message)
  return true, message
end

--- Join two ends with a wire, as one undo step, and give true and the
--- message. A refusal gives false and the message, and changes nothing.
--- `{ send = true }` adds a send node and its wire, with `level` and
--- `pre`.
function M.connect(from: M.End, to: M.End, opts?: M.ConnectOptions): boolean, string
  local a, why = M.end_of(from)
  if not a then
    return false, why
  end
  local b, why_to = M.end_of(to)
  if not b then
    return false, why_to
  end
  if opts and opts.send then
    return add_send(a, b, opts)
  end
  local before = a.node and output_of(a.node)
  api.undo_label(nil)
  local ok, added = pcall(api.wire_add, a, b)
  if not ok then
    return false, clean(added as string)
  end
  if not added then
    return false,
      string.format(
        "%s plays into %s already",
        a.device and string.format("%s %s", device_name(a.device), a.port) or node_name(a.node),
        b.device and device_name(b.device) or node_name(b.node)
      )
  end
  local message = joined(a, b, before)
  api.undo_label(message)
  return true, message
end

--- Whether the project graph has a default wire from `from` to `to`.
local function is_default(from: types.WireEnd, to: types.WireEnd): boolean
  for _, wire in ipairs(M.project().wires) do
    if wire.default and wire.from.node == from.node and wire.to.node == to.node and not wire.from.lane then
      return true
    end
  end
  return false
end

--- Remove a wire, as one undo step, and give true and the message. A send
--- wire removes its send node. The default output has no wire: it gives
--- false and says how to choose another part.
function M.disconnect(from: M.End, to: M.End): boolean, string
  local a, why = M.end_of(from)
  if not a then
    return false, why
  end
  local b, why_to = M.end_of(to)
  if not b then
    return false, why_to
  end
  if a.node and b.node and is_default(a, b) then
    return false,
      string.format(
        "%s plays into %s by default: connect it to another part to change that", node_name(a.node), node_name(b.node)
      )
  end
  local word = a.node and M.send_word(a.node)
  local source = a.node and owner_name(a.node) or "?"
  local target = b.device and device_name(b.device) or b.node and node_name(b.node) or "?"
  local holder = b.device and device_part(b.device)
  api.undo_label(nil)
  local ok, removed = pcall(api.wire_remove, a, b)
  if not ok then
    return false, clean(removed as string)
  end
  if not removed then
    local origin = a.device and string.format("%s %s", device_name(a.device), a.port) or a.node and node_name(a.node)
    return false, string.format("no wire from %s to %s", origin or "?", target)
  end
  local message: string
  if a.device then
    local owner = device_part(a.device)
    message = string.format(
      "%s: %s %s plays into no part", owner and part_name(owner, "name") or "?", device_name(a.device), a.port
    )
  elseif b.device then
    message = string.format("%s: %s listens to no part", holder and part_name(holder, "name") or "?", target)
  elseif b.param == "gain" then
    message = string.format("%s: %s no longer moves its gain", owner_name(b.node), source)
  elseif word then
    message = string.format("%s: removed send %s to %s", source, word, target)
  else
    local now = output_of(a.node)
    message = string.format("%s: output %s to %s", source, target, now and part_name(now, "name") or "none")
  end
  api.undo_label(message)
  return true, message
end

--- The text of the part graph of a part, with the fields of its devices
--- that its file keeps. With `path`, also write the text into that file.
function M.export(owner: M.Owner, path?: string): string
  local part, why = M.part(owner)
  if not part then
    error(why, 2)
  end
  local text = api.part_graph_text(part)
  if path then
    api.fs_write(path, text)
  end
  return text
end

--- Apply a text to the part graph of a part, as `:w` does in its buffer:
--- one undo step that says what changed. With `{ file = true }`, `source`
--- is the path of a file, and an error names the file and the line:
--- `bass.chain:7: no part or lane "Drumz"; nothing changed`. A part or a
--- file that is not there gives a refusal that says so. A text that names
--- a `rev` (a text that `export` made) is refused when the part changed
--- after the print, unless `force`.
function M.import(owner: M.Owner, source: string, opts?: M.ImportOptions): types.GraphApplied
  local part, why = M.part(owner)
  if not part then
    return {applied = false, refused = true, changes = {}, diagnostics = {}, message = why .. "; nothing changed"}
  end
  local text = source
  if opts and opts.file then
    local file = io.open(source, "r")
    if not file then
      local message = string.format("cannot read %s: no such file; nothing changed", source)
      return {applied = false, refused = true, changes = {}, diagnostics = {}, message = message}
    end
    text = file:read("*a")
    file:close()
  end
  api.undo_label(nil)
  local applied = api.part_graph_apply(
    part, text, {dry_run = opts and opts.dry_run or nil, force = opts and opts.force or nil}
  )
  if applied.refused and opts and opts.file then
    applied.message = applied.message:gsub("^line (%d+):", source:match("[^/]*$") .. ":%1:")
  elseif applied.applied then
    api.undo_label(applied.message)
  end
  return applied
end

--- A node of a part graph, as the kernel keeps it now.
function M.node(id: integer): types.GraphNode
  local ok, node = pcall(api.node_get, id) as (boolean, types.GraphNode)
  return ok and node or nil
end

--- The name of a part.
function M.name(part: integer): string
  return part_name(part, "name")
end

--- The devices of a part, in the order of its chain, each with the part
--- it listens to (`key`).
function M.inserts(part: integer): {M.Insert}
  local out: {M.Insert} = {}
  for _, id in ipairs(part_devices(part, "devices") or {}) do
    local ok, device = pcall(api.device_get, id) as (boolean, types.Device)
    if ok and device then
      out[#out + 1] = {
        id = id,
        name = device.name ~= "" and device.name or device.kind,
        kind = device.kind,
        key = device.sidechain,
        bypass = device.bypass,
      }
    end
  end
  return out
end

M.device_part = device_part

--- Change a node as one undo step named `message`: its gain, pan, mute,
--- the level of a send or whether a send takes the sound before the
--- fader. Gives true and the message, or false and why.
function M.set(node: integer, patch: types.NodeChanges, message: string): boolean, string
  api.undo_label(nil)
  local ok, err = pcall(api.node_set, node, patch) as (boolean, string)
  if not ok then
    return false, clean(err)
  end
  api.undo_label(message)
  return true, message
end

return M
