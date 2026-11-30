--- The part graph of a part: its nodes of the mix and the wires that end
--- in it, as the kernel keeps them. The head of a part is the node that
--- its row and its column in the mixer control. `paw.api.node_set`
--- changes a node, and `paw.api.wire_add` and `paw.api.wire_remove`
--- change the wires.
local api = require("paw.api")
local events = require("paw.events")
local type types = require("paw.types")

local record M
end

local part_graph = api.part_get as function(integer, string): types.PartGraph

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

--- The part graph of a part, or nil for a part that is not there.
function M.of(part: integer): types.PartGraph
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
--- the head from nodes that are not the head of their own part.
function M.sends_in(part: integer): integer
  local graph = M.of(part)
  local n = 0
  for _, wire in ipairs(graph and graph.wires or {}) do
    local from = wire.from.node
    if wire.to.node == graph.head and not wire.to.param and from then
      local owner = M.part_of(from)
      if owner and M.head(owner) ~= from then
        n = n + 1
      end
    end
  end
  return n
end

return M
