--- The part graph of a part: its nodes of the mix and the wires that end
--- in it, as the kernel keeps them. The head of a part is the node that
--- its row and its column in the mixer control. `paw.api.node_set`
--- changes a node, and `paw.api.wire_add` and `paw.api.wire_remove`
--- change the wires.
local api = require("paw.api")
local type types = require("paw.types")

local record M
end

local part_graph = api.part_get as function(integer, string): types.PartGraph

--- The part graph of a part, or nil for a part that is not there.
function M.of(part: integer): types.PartGraph
  local ok, graph = pcall(part_graph, part, "graph")
  return ok and graph or nil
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
  local ok, node = pcall(api.node_get, id)
  return ok and node.part or nil
end

return M
