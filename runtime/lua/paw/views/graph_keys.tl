--- The keys and the commands of the graph view (paw/views/graph.tl). The
--- motions only move: along the signal (`h` `l`), in a column (`j` `k`),
--- in the order of reading (`w` `b`), to the ends of the path (`e` `^`
--- `$`). `j k h l w b 0 $ gg G` are actions over the boxes of the surface
--- of the graph, which the kernel runs with no call into Lua. `+ -` change
--- the gain or the level, `[ ]` the pan, `K` describes and `Esc` cancels
--- the wire mode. The keys of the view only are on `<localleader>`.
local graph = require("paw.graph")
local gv = require("paw.views.graph")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type KeymapModule = require("paw.keymap")

local type KeyContext = contracts.KeyContext
local type Item = gv.Item

local view = gv.view

--- Map `lhs` in the graph to `fn`. The surface of the graph is made
--- again after it: the key can change what the graph shows.
local function map(lhs: string, fn: function(ctx: KeyContext), desc: string, opts?: KeymapModule.MapOptions)
  local o: KeymapModule.MapOptions = opts or {}
  o.view, o.desc = "graph", desc
  paw.keymap.set(lhs, function(ctx: KeyContext) fn(ctx); paw.surface.changed("graph") end, o)
end

local function motion(lhs: string, fn: function(ctx: KeyContext), desc: string)
  paw.keymap.set(lhs, fn, {view = "graph", desc = desc, motion = true})
end

--- The kinds of the boxes of the graph that each motion stops on: the
--- cards, the master (`sink`), the labels of the sends and the rows of
--- the VCAs. No motion of the kernel stops on a wire.
local NODES = "card|sink"
local STOPS = "card|send|vca|sink"

--- The motions that the kernel runs over the boxes of the graph.
local BOX_MOTIONS: {{string, string, string}} = {
  {"j", "box.down kind=" .. NODES, "The next node in the column"},
  {"k", "box.up kind=" .. NODES, "The node above in the column"},
  {"l", "box.follow kind=" .. NODES, "Follow the signal: the node that this one feeds"},
  {"h", "box.back kind=" .. NODES, "Back along the signal: a node that feeds this one"},
  {"w", "box.next kind=" .. STOPS, "The next node, column by column"},
  {"b", "box.prev kind=" .. STOPS, "The node before, column by column"},
  {"gg", "box.first kind=" .. STOPS, "The first node"},
  {"0", "box.first kind=" .. STOPS, "The first column"},
  {"G", "box.last kind=sink", "The master"},
  {"$", "box.last kind=sink", "The master"},
}
for _, m in ipairs(BOX_MOTIONS) do
  paw.keymap.set(m[1], m[2], {view = "graph", desc = m[3], motion = true})
end
paw.keymap.set(
  "K", "describe", {view = "graph", desc = "Describe the node or the wire under the cursor", role = "describe"}
)

--- The graph that the window shows now.
local function model(): gv.Model
  return view:build(view.width or 80)
end

--- The id of the node under the cursor.
local function here(): integer
  local item = view:item()
  return item and item.id
end

local function say(ok: boolean, message: string)
  paw.notify(message, not ok and "warn" or nil)
end

--- The place of the cursor node in its column of the layout.
local function in_column(): {integer}, integer
  local m = model()
  local at = m and m.laid.nodes[here()]
  if not at then
    return nil, nil
  end
  local column = m.laid.columns[at.col + 1]
  for i, id in ipairs(column) do
    if id == here() then
      return column, i
    end
  end
  return column, 1
end

local function step_column(n: integer)
  local column, i = in_column()
  if column then
    view:go(column[math.max(1, math.min(#column, i + n))])
  end
end

--- The node that the cursor node feeds (`next`), or a node that feeds it,
--- the nearest row first.
local function along(forward: boolean): integer
  local m = model()
  local line = view:line()
  if line then
    return forward and line.to or line.from
  end
  local id = here()
  local at_here = m.laid.nodes[id]
  local item = m.items[id]
  if item and item.kind == "send" then
    for _, l in ipairs(m.lines) do
      if l.send == id then
        return forward and l.to or l.from
      end
    end
  end
  local best, best_d: integer, integer = nil, nil
  for _, l in ipairs(m.lines) do
    local other = forward and l.from == id and l.to or (not forward and l.to == id and l.from) or nil
    local at = other and m.laid.nodes[other]
    if at and l.kind == "audio" then
      local d = at_here and math.abs(at.row - at_here.row) or 0
      if not best_d or d < best_d then
        best, best_d = other, d
      end
    end
  end
  return best
end

local function master_stop(): integer
  local m = model()
  local last = m and m.laid.columns[#m.laid.columns]
  return last and last[1]
end

motion("<C-d>", function() step_column(4) end, "Four nodes down the column")
motion("<C-u>", function() step_column(-4) end, "Four nodes up the column")
motion(
  "e",
  function()
    local id, master = here(), master_stop()
    for _ = 1, 256 do
      local nxt = along(true)
      if not nxt or nxt == master then
        break
      end
      view:go(nxt)
      if here() == id then
        break
      end
      id = nxt
    end
  end,
  "The last node of the path before the master"
)
motion(
  "^",
  function()
    for _ = 1, 256 do
      local back = along(false)
      if not back then
        break
      end
      view:go(back)
    end
  end,
  "The start of the path to the cursor"
)
--- Put the cursor on the wire `by` wires after the wire of the cursor
--- among the wires of the node of the cursor that have a box, or on the
--- first or the last of them from the node.
local function step_wire(by: integer)
  local lines: {gv.Line} = {}
  local at = 0
  local line = view:line()
  for _, l in ipairs(view:lines_of(here())) do
    if l.box then
      lines[#lines + 1] = l
      if l == line then
        at = #lines
      end
    end
  end
  if #lines > 0 then
    local from = at > 0 and at or (by > 0 and 0 or 1)
    view:go(lines[(from + by - 1) % #lines + 1].box)
  end
end
motion(")w", function() step_wire(1) end, "The next wire of the node")
motion("(w", function() step_wire(-1) end, "The wire before of the node")

--- The node whose value `+ -` change: the send of a wire, else the node.
local function valued(): Item
  local line = view:line()
  if line and line.send then
    return model().items[line.send]
  end
  return view:item()
end

local function nudge(ctx: KeyContext, sign: integer)
  local item = valued()
  local node = item and item.node and graph.node(item.node)
  if not node then
    return paw.notify("no value here: a lane has no gain", "warn")
  end
  local by = sign * (ctx.count or 1)
  if node.level then
    local to = math.max(-120, math.min(24, node.level + by))
    local part = graph.name(node.part)
    local word = graph.send_word(node.id) or node.name
    return say(
      graph.set(node.id, {level = to}, string.format("%s: send %s %.1f dB to %.1f dB", part, word, node.level, to))
    )
  end
  local to = math.max(-120, math.min(24, node.gain + by))
  local name = item.kind == "head" and graph.name(item.part) or node.name
  say(graph.set(node.id, {gain = to}, string.format("%s: gain %.1f dB to %.1f dB", name, node.gain, to)))
end

local function pan(ctx: KeyContext, sign: integer)
  local item = valued()
  local node = item and item.node and graph.node(item.node)
  if not node then
    return paw.notify("no pan here", "warn")
  end
  if node.level then
    return paw.notify("a send has no pan: + - change its level", "warn")
  end
  if node.role == "vca" then
    return paw.notify(node.name .. " is a VCA, and a VCA has no pan", "warn")
  end
  local to = math.max(-1, math.min(1, (node.pan or 0) + sign * 0.1 * (ctx.count or 1)))
  to = math.floor(to * 100 + 0.5) / 100
  say(
    graph.set(
      node.id,
      {pan = to},
      string.format("%s: pan %d to %d", item.name, math.floor((node.pan or 0) * 100 + 0.5), math.floor(to * 100 + 0.5))
    )
  )
end

map(
  "+", function(ctx: KeyContext) nudge(ctx, 1) end, "Raise the gain, or the level of a send, by 1 dB", {role = "main+"}
)
map(
  "-", function(ctx: KeyContext) nudge(ctx, -1) end, "Lower the gain, or the level of a send, by 1 dB", {role = "main-"}
)
map(
  "<C-a>",
  function(ctx: KeyContext) nudge(ctx, 1) end,
  "Raise the gain, or the level of a send, by 1 dB",
  {role = "main+"}
)
map(
  "<C-x>",
  function(ctx: KeyContext) nudge(ctx, -1) end,
  "Lower the gain, or the level of a send, by 1 dB",
  {role = "main-"}
)
map("]", function(ctx: KeyContext) pan(ctx, 1) end, "Pan to the right", {role = "second+"})
map("[", function(ctx: KeyContext) pan(ctx, -1) end, "Pan to the left", {role = "second-"})
map(
  "~",
  function()
    local item = valued()
    local node = item and item.node and graph.node(item.node)
    if not node or not node.level then
      return paw.notify("~ changes a send: put the cursor on a send or its wire", "warn")
    end
    local word = graph.send_word(node.id) or node.name
    local where = node.pre and "after" or "before"
    say(
      graph.set(
        node.id,
        {pre = not node.pre},
        string.format("%s: send %s takes the sound %s the fader", graph.name(node.part), word, where)
      )
    )
  end,
  "A send takes the sound before the fader, or after it"
)

local function remove()
  local m = model()
  local line = view:line()
  local item = view:item()
  if not line and item and item.kind == "send" then
    for _, l in ipairs(m.lines) do
      if l.send == item.id then
        line = l
      end
    end
  end
  if not line then
    if item and item.kind == "head" then
      return paw.notify(item.name .. " is the head of its part: delete the part in the arrange view", "warn")
    end
    return paw.notify("no wire here: )w puts the cursor on a wire", "warn")
  end
  local ok, message = graph.disconnect(line.from_end, line.to_end)
  if not ok and line.default then
    message = message:gsub("connect it to another part to change that", "\\w chooses another part")
  end
  say(ok, message)
  if ok then
    view:go(view.cursor)
  end
end
map("dd", remove, "Remove the wire, or the send, under the cursor")
map("x", remove, "Remove the wire, or the send, under the cursor")

map(
  "<Esc>",
  function()
    if view.mode then
      view.mode = nil
      return paw.notify("no wire made")
    end
    if view:line() then
      view:go(view.cursor)
    end
  end,
  "Leave the wire mode, or the wire"
)

--- The end of a new key wire in part `part`: the first device that can
--- listen, or nil and why.
local function key_end(item: Item): types.WireEnd, string
  local inserts = item.part and graph.inserts(item.part) or {}
  if #inserts == 0 then
    return nil, string.format("%s has no device with a key input: a compressor or a gate listens", item.name)
  end
  return {device = inserts[1].id, port = "key"}
end

map(
  "<CR>",
  function()
    local item = view:item()
    if not item then
      return
    end
    if view.mode then
      local mode = view.mode
      local from: types.WireEnd = {node = mode.from}
      local to: types.WireEnd = {node = item.node}
      if mode.making == "key" then
        local why: string
        to, why = key_end(item)
        if not to then
          return paw.notify(why, "warn")
        end
      end
      if not to.device and not item.node then
        return paw.notify("a wire ends in a node of the mix", "warn")
      end
      local ok, message = graph.connect(from, to, {send = mode.making == "send"})
      if ok then
        view.mode = nil
        say(ok, message)
      else
        paw.notify(message .. "; nothing changed", "warn")
      end
      return
    end
    if item.kind == "outside" and item.part then
      gv.open(item.part)
      return
    end
    if item.part then
      paw.cursor.set_part(item.part)
      paw.notify(item.name .. ": its inserts are in the devices view, <Space>dd")
    end
  end,
  "Join the wire; on an end in another part, its part graph"
)

map("<localleader>w", function() view:start("wire") end, "Start a wire from the node; Enter joins it")
map("<localleader>s", function() view:start("send") end, "Start a send from the node; Enter adds it")
map(
  "<localleader>k",
  function() view:start("key") end,
  "Start a side-chain from the node; Enter on a part joins its first device"
)
map(
  "<localleader>a",
  function()
    view.filter = view.filter == "all" and "mix" or "all"
    paw.notify(view.filter == "all" and "graph: all nodes" or "graph: the mix only")
  end,
  "Show all nodes, or only the mix"
)
map(
  "<localleader>c",
  function()
    view.control = not view.control
    paw.notify(view.control and "graph: the control wires of the VCAs show" or "graph: the VCAs show as ◆")
  end,
  "Show the control wires of the VCAs as lines, or as ◆"
)
map("<localleader>t", function() view.pane = not view.pane end, "Show or hide the text pane of the part graph")
map(
  "<localleader>m",
  function()
    local item = view:item()
    if item and item.part then
      paw.cursor.set_part(item.part)
    end
    gv.close()
    paw.ui.show("mixer")
    paw.ui.focus("mixer")
  end,
  "Open the mixer on the column of the node"
)
map(
  "zn",
  function()
    local item = view:item()
    if item and item.part then
      gv.open(item.part)
      view:go(graph.head(item.part))
    end
  end,
  "Go into the part graph of the node"
)
map(
  "zw",
  function() local scope = view.scope; gv.open(nil); view:go(scope and graph.head(scope)) end,
  "Back to the project graph"
)

--- The group of the node under the cursor: itself, or the group it is in.
local function group_here(): integer
  local item = view:item()
  local part = item and item.part
  if part and paw.groups.is_group(part) then
    return part
  end
  return part and paw.groups.of(part)
end

local function fold(on?: boolean)
  local group = group_here()
  if not group then
    return paw.notify("not in a group: za folds a group", "warn")
  end
  paw.groups.fold(group, on)
  view:go(graph.head(group))
end
map("za", function() fold() end, "Fold or open the group of the node")
map("zc", function() fold(true) end, "Fold the group of the node")
map("zo", function() fold(false) end, "Open the group of the node")
local function fold_all(on: boolean)
  for _, part in ipairs(graph.project().parts) do
    if paw.groups.is_group(part) then
      paw.groups.fold(part, on)
    end
  end
end
map("zR", function() fold_all(false) end, "Open every group")
map("zM", function() fold_all(true) end, "Fold every group")

--- The words of a command, as text.
local function words(ctx: contracts.CommandContext): {string}
  local out: {string} = {}
  for i, a in ipairs(ctx.args) do
    out[i] = tostring(a)
  end
  return out
end

paw.command(
  "graph",
  function(ctx: contracts.CommandContext)
    local args = words(ctx)
    if not args[1] then
      return gv.open(nil)
    end
    local part, why = graph.part(args[1])
    if not part then
      return paw.notify(why, "warn")
    end
    gv.open(part)
  end,
  {desc = "Open the project graph, or the part graph of a part: `:graph Bass`"}
)

paw.command(
  "graph.toggle",
  function()
    if paw.layout.current() and paw.layout.current().view == "graph" then
      return gv.close()
    end
    gv.open(nil)
  end,
  {desc = "Show the project graph over the windows, or close it"}
)

paw.command(
  "graph.connect",
  function(ctx: contracts.CommandContext)
    local args = words(ctx)
    if #args < 2 then
      return paw.notify("usage: :graph.connect {from} {to}: `:graph.connect Bass Drums`", "warn")
    end
    say(graph.connect(args[1], args[2]))
  end,
  {desc = "Join two ends with a wire: `:graph.connect Bass Drums`, `:graph.connect Kick @\"Bass#12.key\"`"}
)

paw.command(
  "graph.disconnect",
  function(ctx: contracts.CommandContext)
    local args = words(ctx)
    if #args < 2 then
      return paw.notify("usage: :graph.disconnect {from} {to}", "warn")
    end
    say(graph.disconnect(args[1], args[2]))
  end,
  {desc = "Remove a wire: `:graph.disconnect @\"Bass#s1\" Reverb`"}
)

paw.command(
  "graph.export",
  function(ctx: contracts.CommandContext)
    local args = words(ctx)
    local part, why = graph.part(args[1] or (view.scope or paw.cursor.part_id()))
    if not part then
      return paw.notify(why, "warn")
    end
    local file = args[2]
    if not file then
      paw.cmd("edit", {"paw://part/" .. graph.name(part) .. "/devices"})
      return
    end
    local text = graph.export(part, file)
    local _, count = text:gsub("\n", "")
    paw.notify(string.format("wrote %s: the part graph of %s, %d lines", file, graph.name(part), count))
  end,
  {desc = "Write the text of a part graph into a file: `:graph.export Bass bass.chain`"}
)

for _, bang in ipairs({"", "!"}) do
  paw.command(
    "graph.import" .. bang,
    function(ctx: contracts.CommandContext)
      local args = words(ctx)
      local part_word, file = args[1], args[2]
      if not file then
        part_word, file = nil, args[1]
      end
      if not file then
        return paw.notify("usage: :graph.import [part] {file}", "warn")
      end
      local part, why = graph.part(part_word or (view.scope or paw.cursor.part_id()))
      if not part then
        return paw.notify(why, "warn")
      end
      local applied = graph.import(part, file, {file = true, force = bang == "!" or nil})
      paw.notify(applied.message, applied.refused and "warn" or nil)
    end,
    {
      desc = bang == ""
        and "Apply the text of a file to a part graph, as `:w` in its buffer: `:graph.import Bass bass.chain`" or "Apply the text of a file even when the part changed since the text was printed: `:graph.import! Bass bass.chain`",
    }
  )
end

return {}
