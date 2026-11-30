--- The graph view: the project graph (one node for each head, each send
--- rides on its wire, the master at the right) or the part graph of one
--- part (its lanes, its head with its inserts, and the ends in other parts
--- as `@Name`). paw/graph_layout.tl lays out the nodes and the wires;
--- this module reads the graph through `paw.graph` only, and draws it.
---
--- The view takes the area of the windows, as a buffer of `:e` does.
--- The cursor is on a node, or on a wire after `]w`. The wire mode
--- (`\w`, `\s`, `\k`) moves the other end of a new wire with the motions,
--- marks with `×` each node that refuses it, and `Enter` joins it.
local graph = require("paw.graph")
local layout = require("paw.graph_layout")
local util = require("paw.util")
local songmaster = require("paw.songmaster")
local type types = require("paw.types")
local type contracts = require("paw.contracts")

local type Buf = contracts.Buf

--- What a node of the view is.
local enum Kind
  "head"
  "send"
  "lane"
  "outside"
  "vca"
  "other"
  "producer"
end

--- A node as the view shows it: its kind, its part, its node in the
--- kernel (nil for a lane), and the rows of its card.
local record Item
  id: integer
  kind: Kind
  part: integer
  node: integer
  name: string
  role: types.Role
  folded: boolean
  inserts: {graph.Insert}
end

--- A wire as the view shows it, with the ends that `connect` and
--- `disconnect` take.
local record Line
  from: integer
  to: integer
  kind: layout.Kind
  default: boolean
  --- The send node that rides on the wire, or nil.
  send: integer
  kept_in: integer
  from_end: types.WireEnd
  to_end: types.WireEnd
  --- The row of the card of its end that it goes into: an insert for a
  --- key wire, the fader for a control wire.
  port: integer
end

--- The two wires of a send node: the node that feeds it, the node it
--- plays into, and the part that keeps that wire.
local record SendEnds
  from: integer
  to: integer
  kept: integer
end

--- The graph that the view drew last, and its layout.
local record Model
  key: string
  items: {integer: Item}
  lines: {Line}
  laid: layout.Laid
  stops: {integer}
  vcas: {Item}
  --- The VCAs that move each node's gain, by node.
  moved_by: {integer: {string}}
end

--- The wire mode: what the new wire is and where it starts.
local enum Making
  "wire"
  "send"
  "key"
end

local record Mode
  making: Making
  from: integer
  --- The nodes that refuse the wire, with why.
  refused: {integer: string}
end

local record Graph is contracts.View
  --- The part whose graph the window shows, or nil for the project graph.
  scope: integer
  --- The id of the node under the cursor.
  cursor: integer
  --- The index of the wire of the cursor node that the cursor is on, or nil.
  wire: integer
  --- `mix` or `all`.
  filter: graph.Filter
  --- Whether the control wires of the VCAs show as lines.
  control: boolean
  --- Whether the text pane shows, at 120 columns and wider.
  pane: boolean
  scroll: integer
  --- The width of the last draw.
  width: integer
  mode: Mode
  --- True when the view zoomed the window to take the whole area.
  zoomed: boolean
  model: Model
  --- The graph and the scope of the last shape text, and the text: a
  --- turn reads the graph once.
  shape_of: types.ProjectGraph
  shape_scope: integer
  shape_text: string
  build: function(self: Graph, width: integer): Model
  item: function(self: Graph): Item
  line: function(self: Graph): Line
  lines_of: function(self: Graph, id: integer): {Line}
  go: function(self: Graph, id: integer)
  start: function(self: Graph, making: Making)
  value_text: function(self: Graph, item: Item): string
end

local view: Graph = {
  name = "graph",
  title = "Graph",
  help = "graph-view",
  filter = "mix",
  control = false,
  pane = true,
  scroll = 0,
  window_state = {
    "scope", "cursor", "wire", "filter", "control", "pane", "scroll", "mode", "model", "zoomed", "width"
  },
  window_fresh = {"model"},
}

local function width_of(text: string): integer
  return utf8.len(text) or #text
end

local function db(value: number): string
  return string.format("%.1f", value or 0)
end

local function pan_text(pan: number): string
  if not pan or math.abs(pan) < 0.005 then
    return "C"
  end
  return string.format("%s%d", pan < 0 and "L" or "R", math.floor(math.abs(pan) * 100 + 0.5))
end

--- The part that a folded group shows `part` as: the outermost folded
--- group around it, else the part.
local function shown_as(part: integer): integer
  local at, shown = part, part
  for _ = 1, 64 do
    local group = paw.groups.of(at)
    if not group then
      break
    end
    if paw.groups.folded(group) then
      shown = group
    end
    at = group
  end
  return shown
end

--- The text of the folds, for the key of the kept layout.
local function folds_key(parts: {integer}): string
  local out: {string} = {}
  for _, part in ipairs(parts) do
    if paw.groups.is_group(part) and paw.groups.folded(part) then
      out[#out + 1] = tostring(part)
    end
  end
  return table.concat(out, ",")
end

--- A node end of a wire, for `connect` and `disconnect`.
local function node_end(node: integer): types.WireEnd
  return {node = node}
end

--- The project graph as items and lines: each send rides on its wire, a
--- folded group is one node, and the VCAs go to the band.
local function project_model(self: Graph, pg: types.ProjectGraph): Model, {layout.Node}
  local items: {integer: Item} = {}
  local m: Model = {items = items, lines = {}, vcas = {}, moved_by = {}}
  local rank: {integer: integer} = {}
  for i, part in ipairs(pg.parts) do
    rank[part] = i
  end
  local master = songmaster.id()
  local node_of: {integer: integer} = {}
  for _, node in ipairs(pg.nodes) do
    local shown = shown_as(node.part)
    if node.producer then
      node_of[node.id] = nil
    elseif node.role == "vca" then
      local vca: Item = {
        id = node.id, kind = "vca", part = node.part, node = node.id, name = node.name, role = node.role
      }
      m.vcas[#m.vcas + 1] = vca
      items[node.id] = vca
    elseif shown ~= node.part then
      node_of[node.id] = graph.head(shown)
    elseif node.level then
      node_of[node.id] = node.id
      items[node.id] = {id = node.id, kind = "send", part = node.part, node = node.id, name = node.name}
    else
      node_of[node.id] = node.id
      items[node.id] = {
        id = node.id,
        kind = node.role and "head" or "other",
        part = node.part,
        node = node.id,
        name = node.name,
        role = node.role,
        folded = paw.groups.is_group(node.part) and paw.groups.folded(node.part),
      }
    end
  end
  local sends: {integer: SendEnds} = {}
  local seen: {string: boolean} = {}
  local function add(line: Line)
    local key = line.from .. ">" .. line.to .. ":" .. tostring(line.send) .. line.kind
    if line.from ~= line.to and not seen[key] then
      seen[key] = true
      m.lines[#m.lines + 1] = line
    end
  end
  for _, wire in ipairs(pg.wires) do
    local from = wire.from.node and node_of[wire.from.node]
    if wire.from.device then
      from = node_of[graph.head(graph.device_part(wire.from.device))]
    end
    local to = wire.to.node and node_of[wire.to.node]
    if wire.to.device then
      to = node_of[graph.head(graph.device_part(wire.to.device))]
    end
    if wire.kind == "control" and not wire.from.lane then
      local member = wire.to.node
      m.moved_by[member] = m.moved_by[member] or {}
      table.insert(m.moved_by[member], items[wire.from.node] and items[wire.from.node].name or "?")
      if self.control and to and wire.from.node then
        add({from = wire.from.node, to = to, kind = "control", default = false, from_end = wire.from, to_end = wire.to})
      end
    elseif from and to then
      local send_from = items[from] and items[from].kind == "send"
      local send_to = items[to] and items[to].kind == "send"
      if send_to then
        sends[to] = sends[to] or {}
        sends[to].from = from
      elseif send_from then
        sends[from] = sends[from] or {}
        sends[from].to, sends[from].kept = to, wire.kept_in
      else
        add(
          {
            from = from,
            to = to,
            kind = wire.kind == "key" and "key" or "audio",
            default = wire.default,
            kept_in = wire.kept_in,
            from_end = wire.from,
            to_end = wire.to,
          }
        )
      end
    end
  end
  for send, ends in pairs(sends) do
    if ends.from and ends.to then
      add(
        {
          from = ends.from,
          to = ends.to,
          kind = "audio",
          default = false,
          send = send,
          kept_in = ends.kept,
          from_end = node_end(send),
          to_end = node_end(ends.to),
        }
      )
    end
  end
  table.sort(
    m.lines,
    function(a: Line, b: Line): boolean
      if a.from ~= b.from then
        return a.from < b.from
      end
      if a.to ~= b.to then
        return a.to < b.to
      end
      return (a.send or 0) < (b.send or 0)
    end
  )
  local nodes: {layout.Node} = {}
  for id, item in pairs(items) do
    if item.kind == "head" or item.kind == "other" or (item.kind == "vca" and self.control) then
      nodes[#nodes + 1] = {id = id, width = 0, height = 1, rank = rank[item.part] or 0, sink = item.part == master}
    end
  end
  table.sort(nodes, function(a: layout.Node, b: layout.Node): boolean return a.rank < b.rank end)
  return m, nodes
end

--- The name of a curve or state lane: its target, `Volume` or
--- `Compressor › Threshold`.
local function curve_name(lane: integer): string
  local ok, name = pcall(paw.lanes.name, lane) as (boolean, string)
  return ok and name or ("lane " .. lane)
end

--- The part graph of `part` as items and lines: its lanes, its head with
--- a row for each insert and a row for the fader, its other nodes, and
--- the ends in other parts.
local function part_model(pg: types.ProjectGraph, part: integer): Model, {layout.Node}
  local items: {integer: Item} = {}
  local m: Model = {items = items, lines = {}, vcas = {}, moved_by = {}}
  local own: {integer: types.GraphNode} = {}
  local head = graph.head(part)
  for _, node in ipairs(pg.nodes) do
    if node.part == part then
      own[node.id] = node
    end
  end
  local inserts = graph.inserts(part)
  local nodes: {layout.Node} = {}
  local rank = 0
  local function node_item(id: integer, item: Item, height: integer, sink: boolean)
    if items[id] then
      return
    end
    items[id] = item
    rank = rank + 1
    nodes[#nodes + 1] = {id = id, width = 0, height = height, rank = rank, sink = sink}
  end
  local function outside(node: integer, sink: boolean): integer
    local owner = graph.part_of(node)
    local name = owner and ("@" .. graph.name(owner)) or "@?"
    local found = graph.node(node)
    if found and found.role == "vca" then
      name = "◆ " .. found.name
    end
    node_item(node, {id = node, kind = "outside", part = owner, node = node, name = name}, 1, sink)
    return node
  end
  local port_of: {integer: integer} = {}
  for i, insert in ipairs(inserts) do
    port_of[insert.id] = i
  end
  local lanes = paw.lanes and paw.lanes.clip_lanes(part) or {}
  local lane_name: {integer: string} = {}
  for i, lane in ipairs(lanes) do
    lane_name[lane.id] = lane.name or ("lane " .. i)
  end
  local function lane_item(lane: integer, kind: types.WireKind): Item
    local name = lane_name[lane] or "lane"
    return {id = lane, kind = "lane", part = part, name = (kind == "notes" and "♩ " or "∿ ") .. name}
  end
  local sends: {integer: SendEnds} = {}
  for _, wire in ipairs(pg.wires) do
    local from, to = wire.from.node, wire.to.node
    local to_port = 0
    if wire.to.device then
      to = graph.device_part(wire.to.device) == part and head or nil
      to_port = port_of[wire.to.device] or 0
    end
    if wire.from.device and graph.device_part(wire.from.device) == part then
      from = head
    end
    if wire.store and from and own[from] and wire.to.lane then
      node_item(wire.to.lane, lane_item(wire.to.lane, wire.kind), 1, false)
      m.lines[#m.lines + 1] = {
        from = from,
        to = wire.to.lane,
        kind = "audio",
        default = false,
        kept_in = wire.kept_in,
        from_end = wire.from,
        to_end = wire.to,
      }
    elseif wire.from.lane and wire.kind == "control" then
      local target = wire.to.device and graph.device_part(wire.to.device) == part and head or nil
      if wire.to.node and own[wire.to.node] then
        target = own[wire.to.node].level and head or wire.to.node
      end
      if target then
        node_item(
          wire.from.lane,
          {id = wire.from.lane, kind = "lane", part = part, name = "⌇ " .. curve_name(wire.from.lane)},
          1,
          false
        )
        m.lines[#m.lines + 1] = {
          from = wire.from.lane,
          to = target,
          kind = "control",
          default = false,
          kept_in = wire.kept_in,
          from_end = wire.from,
          to_end = wire.to,
          port = wire.to.device and port_of[wire.to.device] or nil,
        }
      end
    elseif wire.from.lane and to and own[to] then
      node_item(wire.from.lane, lane_item(wire.from.lane, wire.kind), 1, false)
      m.lines[#m.lines + 1] = {
        from = wire.from.lane, to = to, kind = "audio", default = true, from_end = wire.from, to_end = wire.to
      }
    elseif wire.kind == "control" and to and own[to] then
      if from then
        outside(from, false)
        m.lines[#m.lines + 1] = {
          from = from, to = to, kind = "control", default = false, from_end = wire.from, to_end = wire.to
        }
        m.moved_by[to] = m.moved_by[to] or {}
        local vca = graph.node(from)
        table.insert(m.moved_by[to], vca and vca.name or items[from].name)
      end
    elseif from and to and (own[from] or own[to]) then
      local from_send = own[from] and own[from].level
      local to_send = own[to] and own[to].level
      if to_send then
        sends[to] = sends[to] or {}
        sends[to].from = from
      elseif from_send then
        sends[from] = sends[from] or {}
        sends[from].to, sends[from].kept = to, wire.kept_in
      else
        if not own[from] then
          outside(from, false)
        end
        if not own[to] then
          outside(to, true)
        end
        m.lines[#m.lines + 1] = {
          from = from,
          to = to,
          kind = wire.kind == "key" and "key" or "audio",
          default = wire.default,
          kept_in = wire.kept_in,
          from_end = wire.from,
          to_end = wire.to,
          port = to == head and wire.kind == "key" and to_port or nil,
        }
      end
    end
  end
  local fader = 1 + #inserts
  for _, node in pairs(own) do
    if node.id == head then
      node_item(
        head,
        {
          id = head,
          kind = "head",
          part = part,
          node = head,
          name = node.name,
          role = node.role,
          inserts = inserts,
        },
        node.role == "vca" and 1 or 2 + #inserts,
        songmaster.is(part)
      )
    elseif not node.level then
      local name = node.name
      if node.producer then
        name = node.name ~= "" and ("⚙ " .. node.producer .. " " .. node.name) or ("⚙ " .. node.producer)
      end
      node_item(
        node.id,
        {
          id = node.id,
          kind = node.producer and "producer" or "other",
          part = part,
          node = node.id,
          name = name,
          role = node.role,
        },
        1,
        false
      )
    else
      items[node.id] = {id = node.id, kind = "send", part = part, node = node.id, name = node.name}
    end
  end
  for send, ends in pairs(sends) do
    if ends.from and ends.to then
      if not items[ends.to] then
        outside(ends.to, true)
      end
      m.lines[#m.lines + 1] = {
        from = ends.from,
        to = ends.to,
        kind = "audio",
        default = false,
        send = send,
        kept_in = ends.kept,
        from_end = node_end(send),
        to_end = node_end(ends.to),
      }
    end
  end
  for _, line in ipairs(m.lines) do
    if line.kind == "control" and line.to == head and not line.port then
      line.port = fader
    end
  end
  return m, nodes
end

--- The width of the card of an item.
local function width_for(item: Item, w: integer, part_scope: boolean): integer
  if item.kind == "head" or item.kind == "other" or item.kind == "vca" then
    if part_scope then
      return w < 100 and 26 or 30
    end
    return w < 100 and 18 or 31
  end
  return math.min(14, math.max(8, width_of(item.name) + 1))
end

--- The text of an end of a wire, for the key of the kept model.
local function end_text(e: types.WireEnd): string
  return string.format(
    "%s.%s.%s.%s.%s", tostring(e.node), tostring(e.lane), tostring(e.device), e.port or "", e.param or ""
  )
end

--- What the model copies from the graph: each node with its name and
--- role, each wire, and in a part graph its lanes and inserts by name. A
--- rename, a new lane or another project changes it; a value does not.
local function shape(pg: types.ProjectGraph, scope: integer): string
  local out: {string} = {}
  for _, node in ipairs(pg.nodes) do
    out[#out + 1] = string.format(
      "%s:%s:%s:%s", tostring(node.id), node.name, tostring(node.role), node.level and "s" or ""
    )
  end
  for _, wire in ipairs(pg.wires) do
    out[#out + 1] = end_text(wire.from) .. ">" .. end_text(wire.to) .. ":" .. wire.kind .. tostring(wire.default)
  end
  if scope then
    for _, lane in ipairs(paw.lanes.clip_lanes(scope)) do
      out[#out + 1] = string.format("lane %s %s", tostring(lane.id), tostring(lane.name))
    end
    for _, insert in ipairs(graph.inserts(scope)) do
      out[#out + 1] = string.format(
        "insert %s %s %s %s", tostring(insert.id), insert.name, tostring(insert.key), tostring(insert.bypass)
      )
    end
  end
  return table.concat(out, "|")
end

--- The model of the window, kept while what it copies from the graph is
--- the same (`shape`): a change of a value lays out nothing.
function view:build(w: integer): Model
  local pg = graph.project({filter = self.scope and "all" or self.filter})
  local scope = self.scope
  if scope and not graph.head(scope) then
    self.scope, scope = nil, nil
  end
  if self.shape_of ~= pg or self.shape_scope ~= scope then
    self.shape_of, self.shape_scope, self.shape_text = pg, scope, shape(pg, scope)
  end
  local key = string.format(
    "%s %s %s %s %d %s", tostring(scope), self.filter, tostring(self.control), folds_key(pg.parts), w, self.shape_text
  )
  if self.model and self.model.key == key then
    return self.model
  end
  local m: Model
  local nodes: {layout.Node}
  if scope then
    m, nodes = part_model(pg, scope)
  else
    m, nodes = project_model(self, pg)
  end
  for _, node in ipairs(nodes) do
    node.width = width_for(m.items[node.id], w, scope ~= nil)
  end
  local wires: {layout.Wire} = {}
  for _, line in ipairs(m.lines) do
    local send = line.send and m.items[line.send]
    local level = send and graph.node(line.send)
    wires[#wires + 1] = {
      from = line.from,
      to = line.to,
      kind = line.kind,
      default = line.default,
      port = line.port or 0,
      label = send and ("◇" .. db(level and level.level)) or nil,
      id = line.send,
    }
  end
  m.laid = layout.lay(nodes, wires, {margin = scope and 0 or (self.control and 4 or 2), keys_in_margin = scope == nil})
  m.stops = {}
  for _, column in ipairs(m.laid.columns) do
    for _, id in ipairs(column) do
      m.stops[#m.stops + 1] = id
      for _, line in ipairs(m.lines) do
        if line.from == id and line.send then
          m.stops[#m.stops + 1] = line.send
        end
      end
    end
  end
  for _, vca in ipairs(m.vcas) do
    if not m.laid.nodes[vca.id] then
      m.stops[#m.stops + 1] = vca.id
    end
  end
  m.key = key
  self.model = m
  return m
end

--- The item under the cursor: the cursor node, else the head of the part
--- under the cursor of the song, else the first stop.
function view:item(): Item
  local m = self:build(self.width or 80)
  if not (self.cursor and m.items[self.cursor]) then
    local part = paw.cursor.part_id()
    local head = part and graph.head(shown_as(part))
    self.cursor = (head and m.items[head]) and head or (self.scope and graph.head(self.scope)) or m.stops[1]
  end
  return m.items[self.cursor]
end

--- The wires that start or end at node `id`: the ones out first.
function view:lines_of(id: integer): {Line}
  local out, into: {Line}, {Line} = {}, {}
  for _, line in ipairs(self:build(self.width or 80).lines) do
    if line.from == id or line.send == id then
      out[#out + 1] = line
    elseif line.to == id then
      into[#into + 1] = line
    end
  end
  for _, line in ipairs(into) do
    out[#out + 1] = line
  end
  return out
end

--- The wire under the cursor, or nil.
function view:line(): Line
  if not self.wire then
    return nil
  end
  local item = self:item()
  return item and self:lines_of(item.id)[self.wire]
end

--- Put the cursor on node `id`, off any wire.
function view:go(id: integer)
  if id and self:build(self.width or 80).items[id] then
    self.cursor, self.wire = id, nil
  end
end

--- The nodes that feed node `id`, at any depth, through each wire.
local function upstream(m: Model, id: integer): {integer: boolean}
  local into: {integer: {integer}} = {}
  for _, line in ipairs(m.lines) do
    into[line.to] = into[line.to] or {}
    table.insert(into[line.to], line.from)
  end
  local seen: {integer: boolean} = {[id] = true}
  local queue = {id}
  while #queue > 0 do
    local at = table.remove(queue)
    for _, from in ipairs(into[at] or {}) do
      if not seen[from] then
        seen[from] = true
        queue[#queue + 1] = from
      end
    end
  end
  return seen
end

--- Start the wire mode from the node under the cursor.
function view:start(making: Making)
  local item = self:item()
  if not item or item.kind == "lane" then
    return paw.notify("a wire starts from a node of the mix", "warn")
  end
  if item.kind == "vca" and making ~= "key" then
    return paw.notify(item.name .. " is a VCA, and a VCA plays no sound: it has no output", "warn")
  end
  local from = item.kind == "send" and graph.head(item.part) or item.id
  local refused: {integer: string} = {}
  for id in pairs(upstream(self:build(self.width or 80), from)) do
    refused[id] = id == from and "the start of the wire"
      or "makes a loop: it feeds " .. (self.model.items[from] and self.model.items[from].name or "it")
  end
  for _, vca in ipairs(self.model.vcas) do
    refused[vca.id] = "a VCA takes no sound"
  end
  self.mode = {making = making, from = from, refused = refused}
end

--- The value of a node for the title: its gain, or the level of a send.
function view:value_text(item: Item): string
  local node = item and item.node and graph.node(item.node)
  if not node then
    return nil
  end
  if node.level then
    return string.format("%s level %s dB", node.name, db(node.level))
  end
  return string.format("%s gain %s dB", item.kind == "head" and graph.name(item.part) or node.name, db(node.gain))
end

--- The words of the title: the counts of the project graph, or what the
--- part graph holds.
local function counts(self: Graph, m: Model): string
  if self.scope then
    local item = m.items[graph.head(self.scope)]
    local lanes, sends = 0, 0
    for _, it in pairs(m.items) do
      lanes = lanes + (it.kind == "lane" and 1 or 0)
      sends = sends + (it.kind == "send" and 1 or 0)
    end
    local inserts = item and item.inserts and #item.inserts or 0
    return string.format(
      "%s  %s #%d, %d lane%s, %d insert%s, %d send%s",
      graph.name(self.scope),
      item and item.role or "node",
      item and item.id or 0,
      lanes,
      lanes == 1 and "" or "s",
      inserts,
      inserts == 1 and "" or "s",
      sends,
      sends == 1 and "" or "s"
    )
  end
  local n: {string: integer} = {}
  for _, item in pairs(m.items) do
    if item.role and item.part ~= songmaster.id() then
      n[item.role] = (n[item.role] or 0) + 1
    end
  end
  local words: {string} = {}
  for _, kind in ipairs({{"strip", "strips"}, {"bus", "buses"}, {"vca", "VCAs"}}) do
    local count = n[kind[1]]
    if count then
      words[#words + 1] = count .. " " .. (count == 1 and (kind[1] == "vca" and "VCA" or kind[1]) or kind[2])
    end
  end
  return "project  " .. table.concat(words, ", ")
end

--- The second row: the path of the cursor and what reaches it, or in the
--- wire mode what the end under the cursor says.
local function crumb(self: Graph, m: Model): string
  local item = self:item()
  if not item then
    return ""
  end
  if self.mode then
    local why = self.mode.refused[item.id]
    return string.format("to %s: %s", item.name, why and ("× " .. why) or "Enter joins")
  end
  local line = self:line()
  if line then
    local from = m.items[line.from]
    local to = m.items[line.to]
    local word = line.send and graph.send_word(line.send)
    return string.format(
      "wire  %s%s → %s", from and from.name or "?", word and (" " .. word) or "", to and to.name or "?"
    )
  end
  local words: {string} = {item.name}
  if item.kind == "send" then
    words[1] = graph.name(item.part) .. " › send " .. item.name
  elseif item.node then
    words[1] = item.name .. " › " .. (item.role or item.kind) .. " #" .. item.node
  end
  for _, l in ipairs(self:lines_of(item.id)) do
    if l.kind == "key" and l.to == item.id then
      words[#words + 1] = "↯ key from " .. (m.items[l.from] and m.items[l.from].name or "?")
    end
  end
  for _, name in ipairs(m.moved_by[item.id] or {}) do
    words[#words + 1] = "◆ " .. name
  end
  for _, l in ipairs(self:lines_of(item.id)) do
    if l.from == item.id and l.kind == "audio" and not l.send then
      words[#words + 1] = "→ " .. (m.items[l.to] and m.items[l.to].name or "?")
    end
  end
  return table.concat(words, "  ")
end

--- The text of a card: its rows.
local function card(self: Graph, m: Model, item: Item, width: integer): {string}
  local node = item.node and graph.node(item.node)
  local mark = " "
  if self.mode and self.mode.refused[item.id] then
    mark = "×"
  elseif m.moved_by[item.id] then
    mark = "◆"
  end
  if item.kind == "lane" or item.kind == "outside" then
    return {item.name}
  end
  if item.kind == "producer" then
    return {"▌" .. item.name}
  end
  local gain = node and node.gain or 0
  if self.scope and item.kind == "head" then
    local rows = {util.fit("▌" .. item.name, width - 13) .. util.fit(" " .. (item.role or "") .. " #" .. item.id, 13)}
    for _, insert in ipairs(item.inserts or {}) do
      local tag = "#" .. insert.id
      local name = insert.name .. (insert.key and " ↯" or "") .. (insert.bypass and " off" or "")
      rows[#rows + 1] = "  " .. util.fit(name, width - 3 - width_of(tag)) .. tag
    end
    if item.role ~= "vca" then
      rows[#rows + 1] = "  "
        .. util.fit(string.format("fader %s dB", db(gain)), width - 10)
        .. util.fit("pan " .. pan_text(node and node.pan), 8)
    end
    return rows
  end
  local name = "▌" .. util.fit((item.folded and "▸" or "") .. item.name, width >= 31 and 8 or 7)
  local tag = item.role == "bus" and "bus" or item.role == "vca" and "vca" or "   "
  if width >= 31 then
    local count = item.part and #graph.inserts(item.part) or 0
    local devs = count > 0 and (count .. " dev") or ""
    return {name .. " " .. util.fit(devs, 5) .. " " .. tag .. " " .. mark .. string.format("%7s dB", db(gain))}
  end
  return {name .. " " .. tag .. mark .. string.format("%5s", db(gain))}
end

--- The headings of the columns.
local function headings(self: Graph, m: Model, body: Buf, y: integer)
  local xs = m.laid.xs
  local words: {string} = {}
  for i = 1, #xs do
    if self.scope then
      words[i] = i == 1 and "in" or i == #xs and "out" or ""
    else
      words[i] = i == 1 and "strips" or i == #xs and "master" or "buses"
    end
  end
  for i, x in ipairs(xs) do
    if words[i] ~= "" and (i == 1 or words[i] ~= words[i - 1]) then
      body:text(x, y, words[i], "Dim")
    end
  end
end

--- Draw the graph from row `top` of the model, `rows` rows.
local function draw_graph(self: Graph, m: Model, body: Buf, y0: integer, top: integer, rows: integer, focused: boolean)
  local laid = m.laid
  local line = self:line()
  local on: {integer: boolean} = {}
  if line then
    for index, l in ipairs(m.lines) do
      if l == line then
        for _, cell in ipairs(laid.paths[index] or {}) do
          on[cell[2] * 65536 + cell[1]] = true
        end
      end
    end
  end
  for y = top, top + rows - 1 do
    for x, cell in pairs(laid.cells[y] or {}) do
      if x < body.width then
        local lit = on[y * 65536 + x]
        body:text(x, y0 + y - top, cell.glyph, lit and "Selected" or cell.dim and "Faint" or "Normal")
      end
    end
  end
  for _, label in ipairs(laid.labels) do
    local y = label.row - top
    if y >= 0 and y < rows then
      local selected = focused and label.id ~= nil and label.id == self.cursor and not self.wire
      local wire = m.lines[label.wire]
      local text = label.text
      local send = label.id and graph.node(label.id)
      if send and send.level then
        text = "◇" .. db(send.level)
      end
      body:mark(
        "graph-wire",
        label.x,
        y0 + y,
        width_of(text),
        1,
        {
          text = text,
          style = "Normal",
          selected = selected or (wire ~= nil and wire == line) or nil,
          id = label.id,
          kind = wire and wire.kind,
          default = wire and wire.default,
        } as contracts.MarkProps
      )
    end
  end
  local items = m.items
  for id, at in pairs(laid.nodes) do
    local item = items[id]
    local text = card(self, m, item, at.width)
    for i, row in ipairs(text) do
      local y = at.row + i - 1 - top
      if y >= 0 and y < rows then
        local selected = focused and id == self.cursor and not self.wire and i == 1
        body:mark(
          i == 1 and "graph-node" or "graph-port",
          at.x,
          y0 + y,
          math.min(at.width, body.width - at.x),
          1,
          {
            text = row,
            style = (item.kind == "outside" or item.kind == "lane") and "Dim" or "Normal",
            selected = selected or nil,
            id = id,
            role = item.role,
            node = item.node,
            port = i - 1,
            side = "in",
            bind = item.node and ("meter:" .. item.node) or nil,
          } as contracts.MarkProps
        )
      end
    end
  end
end

--- The band of the VCAs and the legend, from row `y`.
local function band(self: Graph, m: Model, body: Buf, y: integer, focused: boolean): integer
  if #m.vcas > 0 then
    body:text(0, y, "VCAs " .. string.rep("─", math.max(0, body.width - 6)), "Dim")
    y = y + 1
    for _, vca in ipairs(m.vcas) do
      local node = graph.node(vca.id)
      local members: {string} = {}
      for _, line in ipairs(graph.project().wires) do
        if line.kind == "control" and line.from.node == vca.id then
          local part = graph.part_of(line.to.node)
          members[#members + 1] = part and graph.name(part) or "?"
        end
      end
      local text = string.format(
        "◆ %s vca %6s   moves %s", util.fit(vca.name, 8), db(node and node.gain), table.concat(members, ", ")
      )
      body:mark(
        "graph-node",
        0,
        y,
        math.min(width_of(text), body.width),
        1,
        {
          text = text,
          style = "Normal",
          selected = focused and self.cursor == vca.id or nil,
          id = vca.id,
          role = "vca",
        } as contracts.MarkProps
      )
      y = y + 1
    end
  end
  y = y + 1
  body:text(0, y, "─ audio   ┄ key   ◇ send   ◆ VCA   ▶ port   a default wire is dim", "Dim")
  return y + 1
end

function view:render(buf?: Buf, ctx?: contracts.RenderContext)
  local focused = ctx and ctx.focused
  self.width = buf.width
  local m = self:build(buf.width)
  local item = self:item()
  local context = counts(self, m)
  if self.mode then
    context = "project  WIRE from " .. (m.items[self.mode.from] and m.items[self.mode.from].name or "?")
  end
  local body = paw.ui.titlebar(
    buf,
    {
      name = "Graph",
      context = context,
      focused = focused,
      right = self.mode and "Enter joins · Esc cancels" or self:value_text(item),
    }
  )
  local w, h = body.width, body.height
  body:fill(0, 0, w, h, " ", "Normal")
  body:text(1, 0, util.fit(crumb(self, m), math.max(1, w - 2)), self.mode and "Warn" or "Dim")
  local pane = self.scope and self.pane and w >= 120
  local gw = pane and w - 44 or w
  local area = body:sub(0, 0, gw, h)
  headings(self, m, area, 1)
  local extra = self.scope and 2 or (#m.vcas > 0 and #m.vcas + 3 or 2)
  local rows = math.max(1, h - 2 - extra - 1)
  local at = item and m.laid.nodes[item.id]
  if at then
    if at.row < self.scroll then
      self.scroll = at.row
    elseif at.row + at.height > self.scroll + rows then
      self.scroll = at.row + at.height - rows
    end
  end
  self.scroll = math.tointeger(util.clamp(self.scroll or 0, 0, math.max(0, m.laid.height - rows))) or 0
  draw_graph(self, m, area, 2, self.scroll, rows, focused)
  if not self.scope then
    band(self, m, area, 2 + math.min(rows, m.laid.height) + 1, focused)
  end
  if pane then
    local x = gw + 1
    body:fill(gw, 1, 1, h - 1, "│", "Rule")
    local wanted = item and item.node and ("#" .. item.node)
    local line = self:line()
    if line and line.send then
      wanted = graph.send_word(line.send)
    end
    local lines: {string} = {}
    for text in (graph.export(self.scope) .. "\n"):gmatch("([^\n]*)\n") do
      lines[#lines + 1] = text
    end
    for i, text in ipairs(lines) do
      if i + 1 >= h then
        break
      end
      local mark = wanted and text:find(wanted .. "%f[^%w]") and "▸" or " "
      body:text(x, i, mark .. util.fit(text, 42), mark == "▸" and "Bright" or "Dim")
    end
  end
end

function view:stamp(_?: contracts.RenderContext): string
  return string.format(
    "%s %s %s %s %s",
    tostring(self.cursor),
    tostring(self.wire),
    tostring(self.scope),
    tostring(self.scroll),
    tostring(self.mode ~= nil)
  )
end

function view:title_of(): string
  return self.scope and ("Graph · " .. graph.name(self.scope)) or "Graph"
end

--- `K`: what the node or the wire under the cursor is, where its sound
--- goes, and which file keeps a wire.
function view:describe(): contracts.Description
  local item = self:item()
  local m = self.model
  if not m or not item then
    return nil
  end
  local line = self:line()
  if line then
    local from, to = m.items[line.from], m.items[line.to]
    local word = line.send and graph.send_word(line.send)
    local send = line.send and graph.node(line.send)
    local lines: contracts.Description = {
      title = string.format(
        "wire · %s%s → %s", from and from.name or "?", word and (" " .. word) or "", to and to.name or "?"
      ),
      only = true,
    }
    lines[#lines + 1] = "From     "
      .. (from and from.name or "?")
      .. (
        send and string.format(", send %s, %s dB %s the fader", word, db(send.level), send.pre and "before" or "after")
        or ""
      )
    lines[#lines + 1] = "To       "
      .. (to and to.name or "?")
      .. (line.port and line.port > 0 and (", row " .. line.port) or "")
    lines[#lines + 1] = "Carries  " .. line.kind
    lines[#lines + 1] = "Kept in  "
      .. (line.kept_in and ("the file of " .. graph.name(line.kept_in)) or "no file: the default output")
    lines[#lines + 1] = "Keys     dd remove · + - level · ~ before the fader"
    return lines
  end
  local node = item.node and graph.node(item.node)
  local lines: contracts.Description = {
    title = item.name
      .. (item.kind ~= "send" and item.node and (" · " .. (item.role or item.kind) .. " #" .. item.node) or ""),
    only = true,
  }
  if item.kind == "head" and item.role ~= "vca" then
    local inserts: {string} = {}
    for _, insert in ipairs(graph.inserts(item.part)) do
      inserts[#inserts + 1] = insert.name .. (insert.key and (" (key " .. graph.name(insert.key) .. ")") or "")
    end
    lines[#lines + 1] = "Role     " .. tostring(item.role) .. ", the head of " .. graph.name(item.part)
    lines[#lines + 1] = "Inserts  " .. (#inserts > 0 and table.concat(inserts, ", ") or "none")
    for _, l in ipairs(self:lines_of(item.id)) do
      local to = m.items[l.to]
      if l.from == item.id and not l.send and l.kind == "audio" then
        lines[#lines + 1] = "Out      "
          .. (to and to.name or "?")
          .. (l.default and ", the default: no wire kept" or "")
      elseif l.send and l.from == item.id then
        local s = graph.node(l.send)
        lines[#lines + 1] = string.format(
          "Send     %s %s dB %s the fader, to %s",
          graph.send_word(l.send),
          db(s and s.level),
          s and s.pre and "before" or "after",
          to and to.name or "?"
        )
      end
    end
    for _, name in ipairs(m.moved_by[item.id] or {}) do
      lines[#lines + 1] = "VCA      " .. name .. ", on the gain"
    end
    lines[#lines + 1] = "Keys     + - gain · [ ] pan · \\w wire · \\s send · zn its part graph"
  elseif item.kind == "send" then
    lines[#lines + 1] = string.format(
      "Send     %s dB %s the fader", db(node and node.level), node and node.pre and "before" or "after"
    )
    lines[#lines + 1] = "Keys     + - level · ~ before the fader · dd remove"
  elseif item.kind == "vca" then
    lines[#lines + 1] = "Role     vca: it moves the gain of its members, and plays no sound"
    lines[#lines + 1] = "Keys     + - gain"
  else
    lines[#lines + 1] = "Kind     " .. item.kind
  end
  return lines
end

--- Show the view in the window of the cursor, over the area of all the
--- windows, on the project graph, or on the part graph of `part`.
local function open(part?: integer)
  local win = paw.layout.current()
  if not win then
    return
  end
  if win.view ~= "graph" then
    paw.layout.show_in(win, "graph")
    if win.alt then
      win.alt.edit = true
    end
    if #paw.layout.windows() > 1 then
      if not paw.layout.maximize() then
        paw.layout.maximize()
      end
      view.zoomed = true
    end
  end
  view.scope, view.mode, view.wire = part, nil, nil
  view.cursor = nil
end

--- Close the view: the window shows what it showed before.
local function close()
  paw.layout.alternate()
end

function view:on_hide()
  if self.zoomed then
    self.zoomed = false
    paw.layout.maximize()
  end
  self.mode = nil
end

paw.ui.view("graph", view)

local record M
  type Graph = Graph
  type Item = Item
  type Line = Line
  type Model = Model
  view: Graph
  open: function(part?: integer)
  close: function()
end
M.view = view
M.open = open
M.close = close
return M
