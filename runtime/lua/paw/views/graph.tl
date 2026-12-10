--- The graph view: the project graph (one node for each head, each send
--- rides on its wire, the master at the right) or the part graph of one
--- part (its lanes, its head with its inserts, and the ends in other parts
--- as `@Name`). paw/graph_layout.tl lays out the nodes and the wires;
--- this module reads the graph through `paw.graph` only, and draws it.
---
--- The view takes the area of the windows, as a buffer of `:e` does.
--- The cursor is on a node, or on a wire after `)w`. The wire mode
--- (`\w`, `\s`, `\k`) moves the other end of a new wire with the motions,
--- marks with `×` each node that refuses it, and `Enter` joins it.
local api = require("paw.api")
local graph = require("paw.graph")
local kernel = require("paw.events.kernel")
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
  --- The id of the box of the wire on the surface, or nil when the layout
  --- drew no cell of it.
  box: integer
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
  --- The line of the box of each wire, by the id of the box.
  wire_of: {integer: Line}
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
  --- The node of the cursor: the node of the box of the cursor, or the
  --- node whose wire the cursor is on (`)w`).
  cursor: integer
  --- The node that `go` gave before the window had a surface: the maker
  --- gives it as the `focus`, and it goes when the window has a cursor.
  focus: integer
  --- `mix` or `all`.
  filter: graph.Filter
  --- Whether the control wires of the VCAs show as lines.
  control: boolean
  --- Whether the text pane shows, at 120 columns and wider.
  pane: boolean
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
  window_state = {"scope", "cursor", "focus", "filter", "control", "pane", "mode", "model", "zoomed", "width"},
  window_fresh = {"model"},
}

--- The first id of the boxes of the wires: the box of line `i` of the
--- model is `WIRE + i`, far over the ids of nodes and lanes.
local WIRE = 1073741824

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
  m.wire_of = {}
  for i, line in ipairs(m.lines) do
    if #(m.laid.paths[i] or {}) > 0 then
      line.box = WIRE + i
      m.wire_of[line.box] = line
    end
  end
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

--- The window that shows the graph: the window with the keyboard, else
--- the first window of the graph.
local function graph_window(): contracts.Window
  local current = paw.layout.current()
  if current and current.view == "graph" then
    return current
  end
  for _, win in ipairs(paw.layout.windows()) do
    if win.view == "graph" then
      return win
    end
  end
  return nil
end

--- Where the cursor of a new window goes: the node that `view:go` gave
--- before the first frame, else the head of the part under the cursor of
--- the song, else the head of the part of a part graph, else the first
--- stop.
local function focus_of(self: Graph, m: Model): integer
  if self.focus and (m.items[self.focus] or m.wire_of[self.focus]) then
    return self.focus
  end
  local part = paw.cursor.part_id()
  local head = part and graph.head(shown_as(part))
  if head and m.items[head] then
    return head
  end
  return (self.scope and graph.head(self.scope)) or m.stops[1]
end

--- The id of the box of the cursor of the window of the graph, or nil
--- before the window has a surface.
local function cursor_box(): integer
  local win = graph_window()
  return win and api.surface_cursor(win.id)
end

--- The item under the cursor: the node of its box, or the node of the
--- wire that it is on. Before the window has a surface: the node that
--- `go` gave, else the node where the cursor of a new window goes.
function view:item(): Item
  local m = self:build(self.width or 80)
  local id = cursor_box()
  if id then
    self.focus = nil
  end
  local line = id and m.wire_of[id]
  if line then
    local mine = self.cursor and (line.from == self.cursor or line.to == self.cursor or line.send == self.cursor)
    self.cursor = mine and self.cursor or line.from
  elseif id and m.items[id] then
    self.cursor = id
  else
    local focus = focus_of(self, m)
    local wire = m.wire_of[focus]
    self.cursor = wire and wire.from or focus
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
  local id = cursor_box()
  return id and self:build(self.width or 80).wire_of[id]
end

--- Put the cursor on the node or the wire of the box `id`. Before the
--- window has a surface, the maker gives it as the first cursor.
function view:go(id: integer)
  local m = self:build(self.width or 80)
  if not (id and (m.items[id] or m.wire_of[id])) then
    return
  end
  local win = graph_window()
  if m.items[id] then
    self.cursor = id
  end
  local set = win and api.surface_cursor_set(win.id, id)
  if win and not set then
    paw.surface.ready(win)
    set = api.surface_cursor_set(win.id, id)
  end
  if not set then
    self.focus = id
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

--- The second row with the cursor on `item`, or on the wire `line` of it:
--- the path and what reaches it, or in the wire mode what the end says.
local function crumb(self: Graph, m: Model, item: Item, line: Line): string
  if self.mode then
    local why = self.mode.refused[item.id]
    return string.format("to %s: %s", item.name, why and ("× " .. why) or "Enter joins")
  end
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

--- The rows of the window over the part that scrolls: the title bar and
--- the second row, where paw writes the `info` of the box of the cursor.
local TOP = 2

--- Writes what the graph draws as the nodes of a surface. A text is a
--- run and a fill is a fill, each cut to the area of the writer, with the
--- highlight group of its style, and named by its order. The title bar of
--- `paw.ui.titlebar` draws through it as through a buffer.
local record Writer is contracts.Buf
  nodes: {types.SceneNode}
  keys: {string}
  put: function(self: Writer, node: types.SceneNode, style: contracts.Style)
end
local writer_meta: metatable<Writer> = {__index = Writer}

--- A writer over the area `x, y, w, h` that adds its nodes to `nodes` and
--- their keys to `keys`.
local function writer(nodes: {types.SceneNode}, keys: {string}, x: integer, y: integer, w: integer, h: integer): Writer
  local out: Writer = {nodes = nodes, keys = keys, x = x, y = y, width = w, height = h, cx = x, cy = y, cw = w, ch = h}
  return setmetatable(out, writer_meta)
end

function Writer:put(node: types.SceneNode, style: contracts.Style)
  node.k = "n" .. (#self.nodes + 1)
  node.clip = {self.x, self.y, self.width, self.height}
  if style is string then
    node.hl = style
  end
  self.nodes[#self.nodes + 1] = node
  self.keys[#self.keys + 1] = node.k
end

function Writer:text(x: number, y: number, text: string, style?: contracts.Style): integer
  if text == "" or x >= self.width or y < 0 or y >= self.height then
    return 0
  end
  local width = api.str_width(text)
  self:put({t = "run", text = text, r = {self.x + x, self.y + y, width, 1}}, style)
  return width
end

function Writer:fill(x: number, y: number, w: number, h: number, char?: string, style?: contracts.Style)
  if w > 0 and h > 0 then
    self:put({t = "fill", ch = char, r = {self.x + x, self.y + y, w, h}}, style)
  end
end

function Writer:sub(x: number, y: number, w: number, h: number): Buf
  local x0, y0 = math.floor(self.x + x), math.floor(self.y + y)
  local right = math.min(x0 + math.floor(w), self.x + self.width)
  local bottom = math.min(y0 + math.floor(h), self.y + self.height)
  return writer(self.nodes, self.keys, x0, y0, math.max(0, right - x0), math.max(0, bottom - y0))
end

--- Draw the cells of the wires of row `row` of the layout at row `y` of
--- `page`: one run for each stretch of cells of one style.
local function wire_row(page: Buf, row: {integer: layout.Cell}, y: integer)
  local xs: {integer} = {}
  for x in pairs(row) do
    if x < page.width then
      xs[#xs + 1] = x
    end
  end
  table.sort(xs)
  local i = 1
  while i <= #xs do
    local style = row[xs[i]].dim and "Faint" or "Normal"
    local glyphs = {row[xs[i]].glyph}
    local j = i + 1
    while j <= #xs and xs[j] == xs[j - 1] + 1 and (row[xs[j]].dim and "Faint" or "Normal") == style do
      glyphs[#glyphs + 1] = row[xs[j]].glyph
      j = j + 1
    end
    page:text(xs[i], y, table.concat(glyphs), style)
    i = j
  end
end

--- Draw the graph from row `y0` of `page`: the wires, the labels of the
--- sends and the cards. Gives where the label of each send is.
local function draw_graph(self: Graph, m: Model, page: Buf, y0: integer): {integer: {number}}
  local laid = m.laid
  for y, row in pairs(laid.cells) do
    wire_row(page, row, y0 + y)
  end
  local labels: {integer: {number}} = {}
  for _, label in ipairs(laid.labels) do
    local text = label.text
    local send = label.id and graph.node(label.id)
    if send and send.level then
      text = "◇" .. db(send.level)
    end
    local width = width_of(text)
    page:sub(label.x, y0 + label.row, width, 1):text(0, 0, text, "Normal")
    if label.id then
      labels[label.id] = {label.x, y0 + label.row, math.max(0, math.min(width, page.width - label.x)), 1}
    end
  end
  for id, at in pairs(laid.nodes) do
    local item = m.items[id]
    local style = (item.kind == "outside" or item.kind == "lane") and "Dim" or "Normal"
    for i, row in ipairs(card(self, m, item, at.width)) do
      page:sub(at.x, y0 + at.row + i - 1, math.min(at.width, page.width - at.x), 1):text(0, 0, row, style)
    end
  end
  return labels
end

--- The band of the VCAs and the legend, from row `y` of `page`. Gives
--- where the row of each VCA is, and the row after the legend.
local function band(m: Model, page: Buf, y: integer): {integer: {number}}, integer
  local rows: {integer: {number}} = {}
  if #m.vcas > 0 then
    page:text(0, y, "VCAs " .. string.rep("─", math.max(0, page.width - 6)), "Dim")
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
      local width = math.min(width_of(text), page.width)
      page:sub(0, y, width, 1):text(0, 0, text, "Normal")
      rows[vca.id] = {0, y, width, 1}
      y = y + 1
    end
  end
  y = y + 1
  page:text(0, y, "─ audio   ┄ key   ◇ send   ◆ VCA   ▶ port   a default wire is dim", "Dim")
  return rows, y + 1
end

--- The text of the second row with the cursor on `item` (on its wire
--- `line`), `width` cells wide: the path, and the value at the right end.
local function info_of(self: Graph, m: Model, item: Item, line: Line, width: integer): string
  local text = crumb(self, m, item, line)
  local value = not self.mode and self:value_text(item) or nil
  local room = value and width - width_of(value) - 2 or 0
  if room < 4 then
    return util.fit(text, width)
  end
  return util.fit(text, room) .. "  " .. value
end

--- The boxes of the cards, the sends, the VCAs and the wires in the order
--- of the page, then the rows of the text pane as echoes of their nodes;
--- and the links of the signal between them.
local function boxes_of(
  self: Graph,
  m: Model,
  gw: integer,
  labels: {integer: {number}},
  vcas: {integer: {number}},
  pane_rows: {{number}},
  pane_text: {string},
  width: integer
): {types.SurfaceBox}, {types.SurfaceLink}
  local boxes: {types.SurfaceBox} = {}
  local has: {integer: string} = {}
  local function add(box: types.SurfaceBox)
    boxes[#boxes + 1] = box
    has[box.id] = box.kind
  end
  local last = m.laid.columns[#m.laid.columns]
  local sink = last and last[1]
  for _, id in ipairs(m.stops) do
    local item = m.items[id]
    local at = m.laid.nodes[id]
    local info = item and info_of(self, m, item, nil, width)
    if at and at.x < gw then
      local rect = {at.x, at.row + 1, math.min(at.width, gw - at.x), at.height}
      add({id = id, kind = id == sink and "sink" or "card", rect = rect, row = -at.row, info = info})
    elseif labels[id] then
      add({id = id, kind = "send", rect = labels[id], info = info})
    elseif vcas[id] then
      add({id = id, kind = "vca", rect = vcas[id], info = info})
    end
  end
  for index, line in ipairs(m.lines) do
    local cells: {{number}} = {}
    for _, cell in ipairs(m.laid.paths[index] or {}) do
      if cell[1] < gw then
        cells[#cells + 1] = {cell[1], cell[2] + 1, 1, 1}
      end
    end
    local from = m.items[line.from]
    if line.box and #cells > 0 and from then
      local first = table.remove(cells, 1)
      add({id = line.box, kind = "wire", rect = first, more = cells, info = info_of(self, m, from, line, width)})
    end
  end
  for _, vca in ipairs(m.vcas) do
    if has[vca.id] and has[vca.id] ~= "vca" and vcas[vca.id] then
      boxes[#boxes + 1] = {id = vca.id, kind = "vca", rect = vcas[vca.id]}
    end
  end
  for i, text in ipairs(pane_text) do
    for id, item in pairs(m.items) do
      if has[id] and item.node and text:find("#" .. item.node .. "%f[^%w]") then
        boxes[#boxes + 1] = {id = id, kind = "text", rect = pane_rows[i]}
      end
    end
    for _, line in ipairs(m.lines) do
      local word = line.send and line.box and has[line.box] and graph.send_word(line.send)
      if word and text:find(word .. "%f[^%w]") then
        boxes[#boxes + 1] = {id = line.box, kind = "text", rect = pane_rows[i]}
      end
    end
  end
  local links: {types.SurfaceLink} = {}
  local function link(from: integer, to: integer, kind: string)
    if from and to and has[from] and has[to] then
      links[#links + 1] = {from = from, to = to, kind = kind}
    end
  end
  for _, line in ipairs(m.lines) do
    if line.send then
      link(line.from, line.send, line.kind)
      link(line.send, line.to, line.kind)
    elseif line.kind == "audio" then
      link(line.from, line.to, line.kind)
    end
    link(line.from, line.box, line.kind)
    link(line.box, line.to, line.kind)
  end
  return boxes, links
end

--- The maker of the surface of a window: the title bar and the second
--- row stay, and the headings, the graph, the band of the VCAs and the
--- text pane of a part graph scroll. It does not read the cursor: each
--- box gives the second row for the cursor on it.
view.surface = function(_: contracts.View, ctx: contracts.SurfaceContext): types.Surface
  local w, h = ctx.width, ctx.height
  view.width = w
  local m = view:build(w)
  local win = paw.layout.current()
  local nodes: {types.SceneNode} = {}
  local pinned: {string} = {}
  local root: {string} = {}
  local context = counts(view, m)
  if view.mode then
    context = "project  WIRE from " .. (m.items[view.mode.from] and m.items[view.mode.from].name or "?")
  end
  paw.ui.titlebar(
    writer(nodes, pinned, 0, 0, w, h),
    {
      name = "Graph",
      context = context,
      focused = win ~= nil and win.id == ctx.window,
      right = view.mode and "Enter joins · Esc cancels" or nil,
    }
  )
  local pane = view.scope and view.pane and w >= 120
  local gw = pane and w - 44 or w
  local page = writer(nodes, root, 0, 0, gw, 65536)
  headings(view, m, page, 0)
  local labels = draw_graph(view, m, page, 1)
  local vcas: {integer: {number}} = {}
  local bottom = m.laid.height + 1
  if not view.scope then
    vcas, bottom = band(m, page, m.laid.height + 2)
  end
  local pane_rows: {{number}} = {}
  local pane_text: {string} = {}
  if pane then
    local text_page = writer(nodes, root, gw + 1, 0, 43, 65536)
    for text in (graph.export(view.scope) .. "\n"):gmatch("([^\n]*)\n") do
      text_page:text(0, #pane_text, " " .. util.fit(text, 42), "Dim")
      pane_rows[#pane_rows + 1] = {gw + 1, #pane_text, 43, 1}
      pane_text[#pane_text + 1] = text
    end
    bottom = math.max(bottom, #pane_text)
    writer(nodes, root, 0, 0, w, 65536):fill(gw, 0, 1, math.max(bottom, h - TOP), "│", "Rule")
  end
  local boxes, links = boxes_of(view, m, gw, labels, vcas, pane_rows, pane_text, math.max(1, w - 2))
  return {
    size = {w, math.max(bottom, h - TOP)},
    root = root,
    pinned = pinned,
    nodes = nodes,
    viewport = {0, TOP, w, math.max(0, h - TOP)},
    info = {rect = {1, 1, math.max(1, w - 2), 1}, hl = view.mode and "Warn" or "Dim"},
    boxes = boxes,
    links = links,
    focus = focus_of(view, m),
  }
end

--- A press on a box puts the cursor of the window on it: the kernel does
--- that, and the graph has nothing to add.
function view:on_box(_id: integer, _e: contracts.MouseEvent)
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
  view.scope, view.mode, view.cursor, view.focus = part, nil, nil, nil
  view:go(focus_of(view, view:build(view.width or 80)))
  paw.surface.changed("graph")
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

--- A change of what the graph shows (a part, a wire, a value, an undo),
--- another project, or another window with the keyboard makes the
--- surface of the graph again while a window shows it.
local function remake()
  if graph_window() then
    paw.surface.changed("graph")
  end
end
paw.on(kernel.changed, remake)
paw.on(kernel.project_loaded, function() remake() end)
paw.on(paw.ui.view_focused, function() remake() end)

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
