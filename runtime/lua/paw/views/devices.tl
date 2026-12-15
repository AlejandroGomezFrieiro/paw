-- The devices view: the chain of a part as a graph. Devices in series,
-- splits with a lane for each branch, and racks in a frame (the flow
-- layout of paw/views/devices_layout.tl), or one row for each node in a
-- narrow window (the outline layout). A header gives the counts, the
-- latency and the keys of the chain; a second row gives the path of the
-- cursor and the chips of the states that change what you hear.
--
-- The cursor of the graph is on a node: a device, a split, a rack or a
-- branch. The inspector (paw/views/inspector.tl) is a window under the
-- graph: it shows the node under this cursor.
--
-- Containers start folded. The path to the cursor opens, and `za` `zo`
-- `zc` `zR` `zM` fold and open as in Vim. A container off the path that
-- does not fit in the width folds itself.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local draw = require("paw.draw")
local songmaster = require("paw.songmaster")
local templates = require("paw.templates")
local util = require("paw.util")
local layout = require("paw.views.devices_layout")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local selection = require("paw.selection")

local type Node = layout.Node
local type Branch = layout.Branch
local type Laid = layout.Laid

--- The part of `paw.params` (paw/params.lua, still Lua) that the view reads.
local record Params
  format: function(p: types.ParamInfo, value: number): string
end

--- The parts of `paw.routes` (paw/routes.lua, still Lua) that the view reads.
local record Routes
  sidechain_text: function(d: types.Device): string
end

--- What the view knows of a node of the chain besides its layout: the
--- split around it and the branch it is in (nil at the top level), its
--- place in that branch, and the kernel's record of a split or a device.
local record Place
  node: Node
  split: integer
  branch: integer
  index: integer
  depth: integer
  chain_split: types.ChainSplit
  device: types.Device
  --- On a split that the engine does not play as its kind says: why.
  why: string
end

--- The tree of a part as the view drew it last.
local record Tree
  items: {Node}
  places: {integer: Place}
  devices: integer
  containers: integer
  links: {integer: boolean}
  solo: string
  bypass: boolean
  --- The root split of the chain, nil for a part with no chain.
  root: types.ChainSplit
end

--- Where insert mode adds the next node: in the branch `branch` (nil for
--- the top level of the chain), after `at` of its nodes (0 for its start).
local record Caret
  branch: integer
  at: integer
end

local record Devices is contracts.View
  --- The id of the node under the cursor, or nil for the first node.
  cursor: integer
  --- The caret of insert mode, or nil outside it. The keys of the graph
  --- (paw/views/devices_keys.tl) set it.
  wire_caret: Caret
  --- The container that the window shows alone (`zn`), or nil for the
  --- whole chain.
  scope: integer
  --- The words of the chips that the keys add to the header of the part
  --- `part`: `B` when its second variant plays, `SOLO follows` when the
  --- solo follows the cursor. The keys of the graph set it.
  chips_of: function(part: integer): {string}
  --- The folds that a key chose, by the id of a container: true open,
  --- false folded. A container with no entry is open only on the path to
  --- the cursor.
  open: {integer: boolean}
  --- The part that the window shows whatever the cursor is on, or nil.
  pin: integer
  scroll: integer
  --- The part the cursor and the folds were chosen on.
  row_part: integer
  geometry: {string: integer}
  tree: Tree
  part_id: function(self: Devices): integer
  part: function(self: Devices): types.Part
  node: function(self: Devices): Place
  cursor_id: function(self: Devices): integer
  go: function(self: Devices, id: integer)
  stops: function(self: Devices): {integer}
  set_pin: function(self: Devices, part: integer)
  part_named: function(target: string | integer): integer
  path: function(self: Devices): {Place}
  series: function(self: Devices, place: Place): {integer}
  siblings: function(self: Devices, place: Place): {integer}
  targets: function(self: Devices, reg: contracts.Region, nodes?: {integer: boolean}): {integer}
  chosen: function(self: Devices, sel: contracts.Selection): {integer}
  items_of: function(self: Devices, branch: integer): {Node}
  places: function(self: Devices): {integer: Place}
end

local view: Devices = {
  cursor = nil,
  open = {},
  scroll = 0,
  chips_of = function(_: integer): {string} return {} end,
  window_state = {"cursor", "open", "scroll", "pin", "row_part", "scope"},
  window_fresh = {},
}

local BUILTIN_KINDS: {string: boolean} = {}
for _, word in ipairs({"chain", "layer", "band", "ms", "lr", "key", "vel", "select"}) do
  BUILTIN_KINDS[word] = true
end

-- The part ---------------------------------------------------------------------------

--- The pinned part of the window, if it is still in the project.
local function pinned(self: Devices): integer
  local id = self.pin
  if id and not songmaster.is(id) and pcall(api.part_get, id) then
    return id
  end
end

--- The id of the part whose chain the window shows: its pinned part, else
--- the cursor's.
function view:part_id(): integer
  return pinned(self) or paw.cursor.part_id()
end

-- The meters --------------------------------------------------------------------------

--- The start of the names of the meter watchers of this view.
local WATCHERS = "devices:"

--- The start of the names of the meter watchers of the seat `seat`.
local function watchers_of(seat: integer): string
  return WATCHERS .. seat .. ":"
end

--- The name of the meter watcher (`api.meter_watch_set`) of the window
--- `win` of the seat `seat`. The kernel keeps what each one watches: the
--- view only says it again.
local function watcher(seat: integer, win: integer): string
  return watchers_of(seat) .. win
end

--- A window of this seat may have declared a watch since the last sync
--- with no devices window: a sync with none on the screen then has work.
local declared = false
paw.seats.keep(
  "devices.declared",
  function(): boolean return declared end,
  function(d: boolean) declared = d end,
  function(): boolean return false end
)

--- The part of the cursor of each seat at its last sync. A draw of the
--- view syncs again when the cursor went to another part: a move of the
--- cursor calls no Lua for the watches.
local synced: {integer: integer} = {}

--- Start or stop the timer of the CPU figures (below).
local sync_cpu: function()

--- Say to the kernel which part each window of this seat measures: the
--- part that a window of the view in the current tab shows, and end the
--- watches of the seat's other windows with one call. The loudness of a chain costs work on the audio
--- thread, so only the parts that the windows show have it. It runs when
--- a window shows the view, hides it, closes or shows another buffer, on
--- a pin, when the window, the tab or the parts change, at a draw after
--- the cursor went to another part, in a seat that opens, and in each
--- seat when another project opens.
local function sync_watches()
  local seat = paw.seats.current
  synced[seat] = paw.cursor.part_id()
  if not paw.layout.find(paw.ui.layout, "devices") then
    if declared then
      api.meter_watch_clear(watchers_of(seat))
      declared = false
      sync_cpu()
    end
    return
  end
  declared = true
  local keep: {string} = {}
  for _, win in ipairs(paw.layout.windows()) do
    if win.view == "devices" and not win.hidden then
      local who = watcher(seat, win.id)
      local part = paw.layout.within(win, function(): integer return view:part_id() end)
      if part and pcall(api.meter_watch_set, who, part) then
        keep[#keep + 1] = who
      end
    end
  end
  api.meter_watch_clear(watchers_of(seat), keep)
  sync_cpu()
end
for _, name in ipairs({"win.enter", "buf.enter", "tab.enter", "part.added", "part.removed"}) do
  local event: events.Event<events.Payload> = events.event(name)
  events.on(event, function() sync_watches() end)
end

--- The kernel ends every watch when another project opens: each seat
--- says its windows' parts again, not only the seat whose turn it is.
local loaded: events.Event<events.Payload> = events.event("project.loaded")
events.on(
  loaded,
  function()
    for _, seat in ipairs(paw.seats.list()) do
      if seat == paw.seats.current then
        sync_watches()
      else
        paw.seats.within(seat, sync_watches)
      end
    end
  end
)

local record WinClosed
  win: integer
end
local win_closed: events.Event<WinClosed> = events.event("win.closed")
events.on(
  win_closed, function(e: WinClosed) api.meter_watch_set(watcher(paw.seats.current, e.win), nil); sync_cpu() end
)

local record SeatEvent
  seat: integer
end

--- A new seat starts with a copy of the windows of the instance's seat:
--- its devices windows measure from the start.
local seat_opened: events.Event<SeatEvent> = events.event("seat.opened")
events.on(seat_opened, function(e: SeatEvent) paw.seats.within(e.seat, sync_watches) end)

local seat_closing: events.Event<SeatEvent> = events.event("seat.closing")
events.on(seat_closing, function(e: SeatEvent) api.meter_watch_clear(watchers_of(e.seat)); sync_cpu() end)

function view:part(): types.Part
  local id = self:part_id()
  return id and api.part_get(id) or nil
end

--- The part that a name stands for: its number, `paw://part/3`, or its name.
function view.part_named(target: string | integer): integer
  local id = math.tointeger(tonumber(target) or tonumber(tostring(target):match("^paw://part/(%d+)")))
  if id then
    return (not songmaster.is(id) and pcall(api.part_get, id)) and id or nil
  end
  for _, other in ipairs(api.part_list()) do
    if api.part_get(other).name == target then
      return other
    end
  end
end

--- Pin the window to a part (`:e devices://Bass`, `:vs devices://3`).
function view:open_target(target: string): boolean, string
  local id = view.part_named(target)
  if not id then
    return false, "no part `" .. tostring(target) .. "`"
  end
  self.pin, self.cursor, self.scroll = id, nil, 0
  return true
end

--- What a saved layout keeps of the window: the number of its pinned part.
function view:window_target(): string | integer
  return pinned(self)
end

--- Pin the window to `part` (an id), or with nil follow the cursor again.
function view:set_pin(part: integer)
  self.pin, self.cursor, self.scroll = part, nil, 0
  sync_watches()
  if part then
    paw.notify("the devices view stays on " .. api.part_get(part).name .. "; `:devices.pin` again follows the cursor")
  else
    paw.notify("the devices view follows the cursor part")
  end
  api.ui_redraw()
end

--- Keys and commands typed in a pinned window act on its part: the part
--- of "the cursor" is the window's while that window has the keyboard, or
--- while paw draws it.
paw.cursor.lens = function(): integer
  local u = paw.ui
  local L = paw.layout
  local win = u.drawing_win
  if win then
    if win.view ~= "devices" or L.bound("devices") ~= win then
      return nil
    end
  else
    if (u.focused ~= "devices" and u.focused ~= "inspector") or u.float then
      return nil
    end
    win = L.find(u.layout, "devices")
    if not (win and L.bound("devices") == win) then
      return nil
    end
  end
  return pinned(view)
end

-- The tree ---------------------------------------------------------------------------

--- The text of a value of a parameter, as the panels write it.
local function value_text(p: types.ParamInfo, value: number): string
  return (paw.params as Params).format(p, value)
end

--- The second row of a device's card: its preset, else its first own
--- parameter and its value.
local function device_summary(d: types.Device): string
  local meta = d.meta as {string: util.Data}
  local preset = meta and meta.preset
  if preset is string then
    return preset
  end
  for _, p in ipairs(d.param_info or {}) do
    if not (p.key == "fx_wet" or p.key == "fx_gain") then
      return p.name:lower() .. " " .. value_text(p, d.params[p.key] or p.default)
    end
  end
  return ""
end

--- A peak as the cell of a meter reads it: -60 dB to 0 dB, 0 to 1.
local function level(peak: number): number
  if not peak or peak <= 0 then
    return 0
  end
  return util.clamp((20 * math.log10(peak) + 60) / 60, 0, 1)
end

--- Why the engine does not play a split as its kind says, or nil: a word
--- for the header of the split, and the whole reason for `K`. The engine
--- then plays the first branch of the split.
local function split_warning(kind: string, known: {string: boolean}): string, string
  if not known[kind] then
    return "absent", "no loaded extension defines the kind " .. kind
  elseif not BUILTIN_KINDS[kind] then
    return "not played", "the engine does not play " .. kind .. " splits yet"
  end
end

--- The values of a split in its header: the crossovers of a band split.
local function values_text(s: types.ChainSplit): string
  local values = s.values as {string: {number}}
  local xover = values and values.xover
  if not xover then
    return ""
  end
  local words: {string} = {}
  for _, f in ipairs(xover) do
    words[#words + 1] = f >= 1000 and string.format("%g kHz", f / 1000) or string.format("%g Hz", f)
  end
  return " · " .. table.concat(words, " · ")
end

local function gain_text(db: number): string
  return string.format("%.1f", db or 0)
end

--- The tree of the part `part`: its chain, or its devices in series.
local function tree_of(part: types.Part): Tree
  local tree: Tree = {items = {}, places = {}, devices = 0, containers = 0, links = {}}
  local h: types.ChainOwner = {part = part.id}
  local chain = paw.chain.get(h)
  local ok, got = pcall(paw.chain.meters, h) as (boolean, types.ChainMeters)
  local peaks: {integer: number} = ok and got.peaks or {}
  local known: {string: boolean} = {}
  for _, word in ipairs(paw.chain.kinds()) do
    known[word] = true
  end
  local routes = paw.routes as Routes
  local bypassed = 0

  local function device_node(id: integer, place: Place): Node
    local d = api.device_get(id)
    tree.devices = tree.devices + 1
    if d.bypass then
      bypassed = bypassed + 1
    end
    local badges: {string} = {}
    if tree.links[id] then
      badges[#badges + 1] = "~"
    end
    if routes.sidechain_text(d) then
      badges[#badges + 1] = "↯"
    end
    if next(d.outputs or {}) then
      badges[#badges + 1] = "⇉"
    end
    local node: Node = {
      kind = "device",
      id = id,
      name = d.name or d.kind,
      summary = device_summary(d),
      meter = level(peaks[id]),
      badges = table.concat(badges, ""),
      off = d.bypass,
    }
    place.node, place.device = node, d
    tree.places[id] = place
    return node
  end

  local walk_split: function(s: types.ChainSplit, place: Place): Node
  local function items_of(nodes: {types.ChainNode}, split: integer, branch: integer, depth: integer): {Node}
    local out: {Node} = {}
    for i, n in ipairs(nodes) do
      local place: Place = {split = split, branch = branch, index = i, depth = depth}
      out[#out + 1] = n.split and walk_split(n.split, place) or device_node(n.device, place)
    end
    return out
  end

  walk_split = function(s: types.ChainSplit, place: Place): Node
    tree.containers = tree.containers + 1
    for _, link in ipairs(s.links or {}) do
      tree.links[link.device] = true
    end
    local rack = s.kind == "chain" and #s.branches == 1
    local name = (s.name and s.name ~= "") and s.name or s.kind
    local warn, why = split_warning(s.kind, known)
    local node: Node = {
      kind = rack and "rack" or "split",
      id = s.id,
      name = name,
      meter = level(peaks[s.id]),
      branches = {},
      warn = warn,
      devices = 0,
      badges = s.linked and draw.g.link or nil,
    }
    place.why = why
    place.node, place.chain_split = node, s
    tree.places[s.id] = place
    local before = tree.devices
    local gains: {string} = {}
    for i, b in ipairs(s.branches) do
      local label = (b.name and b.name ~= "") and b.name or tostring(i)
      local branch: Branch = {
        id = b.id,
        label = (b.name and b.name ~= "") and (i .. " " .. b.name) or tostring(i),
        gain = gain_text(b.gain),
        items = items_of(b.nodes, s.id, b.id, place.depth + 1),
      }
      node.branches[i] = branch
      tree.places[b.id] = {
        node = {kind = "split", id = b.id, name = branch.label}, split = s.id, branch = b.id, depth = place.depth + 1
      }
      if b.solo then
        tree.solo = label
      end
      gains[#gains + 1] = (b.gain or 0) ~= 0 and (label .. " " .. branch.gain) or label
    end
    node.devices = tree.devices - before
    local macro = s.macros and s.macros[1]
    local mods = #(s.modulators or {})
    if macro then
      node.summary = string.format("%s %d %%", macro.name, math.floor(macro.value * 100 + 0.5))
        .. (mods > 0 and (" · ~" .. mods) or "")
    elseif mods > 0 then
      node.summary = "~" .. mods .. (mods == 1 and " mod" or " mods")
    elseif rack then
      node.summary = node.devices .. (node.devices == 1 and " device" or " devices")
    else
      node.summary = table.concat(gains, " · ")
    end
    local mix = (s.mix or 1) < 1 and string.format(" · mix %d %%", math.floor(s.mix * 100 + 0.5)) or ""
    node.head = s.kind
      .. ((s.name and s.name ~= "") and (" " .. s.name) or "")
      .. (s.linked and (" " .. draw.g.link) or "")
      .. values_text(s)
      .. mix
    return node
  end

  if not chain then
    for i, id in ipairs(part.devices or {}) do
      tree.items[i] = device_node(id, {index = i, depth = 0})
    end
  else
    -- The links first, so that each device knows that a macro moves it.
    local function links(s: types.ChainSplit)
      for _, link in ipairs(s.links or {}) do
        tree.links[link.device] = true
      end
      for _, b in ipairs(s.branches) do
        for _, n in ipairs(b.nodes) do
          if n.split then
            links(n.split)
          end
        end
      end
    end
    links(chain.root)
    tree.root = chain.root
    local root = chain.root
    if root.kind == "chain" and #root.branches == 1 then
      tree.items = items_of(root.branches[1].nodes, nil, nil, 0)
    else
      tree.containers = tree.containers - 1
      tree.items = {walk_split(root, {index = 1, depth = 0})}
      tree.containers = tree.containers + 1
    end
  end
  tree.bypass = tree.devices > 0 and bypassed == tree.devices
  return tree
end

--- The tree of the window's part, made again when the project changed.
--- The view counts the changes itself: it does not read the revision of
--- the frontends, which are a layer above the views.
local kept: {string: Tree} = {}
local kept_at: {string: string} = {}
local changes = 0
for _, name in ipairs({"changed", "project.loaded", "engine.started"}) do
  events.on(events.event(name) as events.Event<events.Payload>, function() changes = changes + 1 end)
end
local function current_tree(self: Devices): Tree
  local part = self:part()
  if not part then
    return {items = {}, places = {}, devices = 0, containers = 0, links = {}}
  end
  if self.row_part ~= part.id then
    self.row_part, self.cursor, self.scroll, self.open, self.scope = part.id, nil, 0, {}, nil
  end
  local key = tostring(part.id)
  local stamp = changes .. ":" .. tostring(api.project_get().edits)
  if kept_at[key] ~= stamp or not kept[key] then
    kept[key], kept_at[key] = tree_of(part), stamp
  end
  self.tree = kept[key]
  return kept[key]
end

paw.on(kernel.project_loaded, function() view.row_part = nil; kept, kept_at = {}, {} end)

-- The cursor -------------------------------------------------------------------------

--- The places from the top level down to the cursor's node, outermost first.
function view:path(): {Place}
  local tree = self.tree or current_tree(self)
  local out: {Place} = {}
  local cursor = self:cursor_id()
  local place = cursor and tree.places[cursor]
  while place do
    table.insert(out, 1, place)
    local up = place.branch and place.branch ~= place.node.id and tree.places[place.branch]
      or (place.split and tree.places[place.split])
    place = up or nil
  end
  return out
end

--- The nodes at the top of the window: the container of the scope
--- (`zn`) while it is in the chain, else the top level of the chain.
local function shown(self: Devices, tree: Tree): {Node}
  local place = self.scope and tree.places[self.scope]
  if place then
    return {place.node}
  end
  return tree.items
end

--- The ids of the splits and branches around the cursor, and the
--- container of the scope: these are open.
local function on_path(self: Devices): {integer: boolean}
  local out: {integer: boolean} = {}
  if self.scope then
    out[self.scope] = true
  end
  local cursor = self:cursor_id()
  for _, place in ipairs(self:path()) do
    if place.node.id ~= cursor then
      out[place.node.id] = true
    end
  end
  return out
end

local function opener(self: Devices, path: {integer: boolean}): function(integer): boolean
  return function(id: integer): boolean
    local chosen = self.open[id]
    if chosen ~= nil then
      return chosen
    end
    return path[id] == true
  end
end

--- The ids that the cursor stops on, in the order of the signal: each node,
--- and in an open split each branch before its nodes.
function view:stops(): {integer}
  local tree = current_tree(self)
  local is_open = opener(self, on_path(self))
  local out: {integer} = {}
  local function walk(items: {Node})
    for _, node in ipairs(items) do
      out[#out + 1] = node.id
      if node.branches and is_open(node.id) then
        for _, b in ipairs(node.branches) do
          if node.kind == "split" then
            out[#out + 1] = b.id
          end
          walk(b.items)
        end
      end
    end
  end
  walk(shown(self, tree))
  return out
end

--- The devices in series with the node at `place`, in their order: the
--- devices of its branch, or of the top level. A split among them is left
--- out. For a branch, the devices of that branch.
function view:series(place: Place): {integer}
  local tree = current_tree(self)
  local items = tree.items
  local split = place.split and tree.places[place.split]
  for _, b in ipairs(split and split.node.branches or {}) do
    if b.id == place.branch then
      items = b.items
    end
  end
  local out: {integer} = {}
  for _, node in ipairs(items) do
    if node.kind == "device" then
      out[#out + 1] = node.id
    end
  end
  return out
end

--- The places of the nodes of the chain, by id: each device, split, rack
--- and branch.
function view:places(): {integer: Place}
  return current_tree(self).places
end

--- The nodes of the branch `branch` in their order, or of the top level
--- of the chain when `branch` is nil.
function view:items_of(branch: integer): {Node}
  local tree = current_tree(self)
  local place = branch and tree.places[branch]
  if not place then
    return tree.items
  end
  for _, b in ipairs(tree.places[place.split].node.branches) do
    if b.id == branch then
      return b.items
    end
  end
  return {}
end

--- The ids of the nodes in series in the branch of the node at `place`
--- (devices and containers), in the order of the signal.
function view:siblings(place: Place): {integer}
  local out: {integer} = {}
  for _, node in ipairs(self:items_of(place.branch)) do
    out[#out + 1] = node.id
  end
  return out
end

--- The id of the container or branch that holds `id` at once, or nil at
--- the top level. A branch is held by its split.
local function holder(tree: Tree, id: integer): integer
  local place = tree.places[id]
  if not place then
    return nil
  end
  if place.branch and place.branch ~= id then
    return place.branch
  end
  return place.split
end

--- The nodes that a region of the keymap names, in the order of the
--- signal, with no node inside another: a device, a container or a branch.
--- The rows of a region are places in `stops`. A region of whole rows
--- (`V`) names the branch of each row, a block (`Ctrl-v`) the nodes whose
--- place in their branch is in its columns, and `nodes` names them outright.
function view:targets(reg: contracts.Region, nodes?: {integer: boolean}): {integer}
  local tree = current_tree(self)
  local stops = self:stops()
  local chosen: {integer: boolean} = {}
  local order: {integer} = {}
  local function take(id: integer)
    if id and not chosen[id] then
      chosen[id] = true
      order[#order + 1] = id
    end
  end
  local r0 = math.tointeger(math.max(1, reg.r0))
  local r1 = math.tointeger(math.min(#stops, reg.r1))
  if nodes then
    -- The nodes in the order of the signal, then those in folded
    -- containers, which have no stop.
    for _, id in ipairs(stops) do
      if nodes[id] then
        take(id)
      end
    end
    local rest: {integer} = {}
    for id in pairs(nodes) do
      rest[#rest + 1] = id
    end
    table.sort(rest)
    for _, id in ipairs(rest) do
      take(id)
    end
  elseif reg.kind == "block" then
    local first, last = reg.c0, math.max(reg.c0, reg.c1 - 1)
    for r = r0, r1 do
      local place = tree.places[stops[r]]
      if place and place.index and place.index >= first and place.index <= last then
        take(stops[r])
      end
    end
  elseif reg.kind == "line" and reg.made == "selection" then
    for r = r0, r1 do
      local place = tree.places[stops[r]]
      take(place and place.branch or stops[r])
    end
  else
    for r = r0, r1 do
      take(stops[r])
    end
  end
  -- A node inside another chosen one goes with it.
  local out: {integer} = {}
  for _, id in ipairs(order) do
    local up = holder(tree, id)
    local inside = false
    while up do
      inside = inside or chosen[up]
      up = holder(tree, up)
    end
    if not inside then
      out[#out + 1] = id
    end
  end
  return out
end

--- The nodes that the selection `sel` names: its nodes when it is a
--- selection of nodes, else the nodes its span covers.
function view:chosen(sel: contracts.Selection): {integer}
  if not sel then
    return {}
  end
  local nodes = sel.kind == "node" and selection.ids(sel) or nil
  return self:targets(selection.span(sel), nodes)
end

--- The id of the node under the cursor: the node of `cursor` while it
--- is in the chain, else the first node that the window shows. It writes
--- no state, so a window can draw with it.
function view:cursor_id(): integer
  local tree = current_tree(self)
  if self.cursor and tree.places[self.cursor] then
    return self.cursor
  end
  local first = shown(self, tree)[1]
  return first and first.id
end

--- The place of the node under the cursor (`cursor_id`).
function view:node(): Place
  local id = self:cursor_id()
  return id and current_tree(self).places[id]
end

--- Put the cursor on the node `id`.
function view:go(id: integer)
  self.cursor = id
  api.ui_redraw()
end

-- Drawing ----------------------------------------------------------------------------

local function breadcrumb(self: Devices, part: types.Part): string
  local words: {string} = {part.name}
  local cursor = self:cursor_id()
  for _, place in ipairs(self:path()) do
    local node = place.node
    if node.id ~= cursor or node.kind ~= "device" then
      words[#words + 1] = node.name
    end
  end
  if #words > 5 then
    words = {words[1], "…", words[#words - 3], words[#words - 2], words[#words - 1], words[#words]}
  end
  return table.concat(words, " › ")
end

--- The chips of the states that change what you hear, and of the pin.
local function chips(self: Devices, tree: Tree): {string}
  local out: {string} = {}
  if tree.solo then
    out[#out + 1] = "SOLO " .. tree.solo
  end
  if tree.bypass then
    out[#out + 1] = "BYPASS"
  end
  for _, word in ipairs(self.chips_of(self:part_id())) do
    out[#out + 1] = word
  end
  if pinned(self) then
    out[#out + 1] = "pinned"
  end
  return out
end

--- The CPU of the chain of each part that a devices window shows, while
--- the song plays: the share of the time of the clock that its devices
--- took over the last second, in percent. A timer measures it once a
--- second, so the figure does not depend on how often a window draws. The
--- timer runs only while the song plays and a window of a seat shows the
--- view.
local cpu_of: {integer: integer} = {}
--- The time of the devices of each part and the clock at the last measure.
local cpu_from: {integer: {number}} = {}
local cpu_timer: integer
--- The CPU text that the header of each part showed when a window drew it
--- last, "" for no figure. A part is in it only after a whole frame drew
--- its header, so the timer asks for a frame only while a window shows a
--- figure that moved.
local cpu_drawn: {integer: string} = {}

local function cpu_text(id: integer): string
  local figure = cpu_of[id]
  return figure and string.format("cpu %d %%", figure) or ""
end

local function shown_cpu_moved(): boolean
  for id, drawn in pairs(cpu_drawn) do
    if drawn ~= cpu_text(id) then
      return true
    end
  end
  return false
end

--- The parts that the devices windows of all seats show: the parts of
--- their meter watches.
local function shown_parts(): {integer: boolean}
  local out: {integer: boolean} = {}
  for who, part in pairs(api.meter_watches()) do
    if who:sub(1, #WATCHERS) == WATCHERS then
      out[part] = true
    end
  end
  return out
end

local function measure_cpu()
  local now = api.now()
  for id in pairs(shown_parts()) do
    local ok, meters = pcall(paw.chain.meters, {part = id}) as (boolean, types.ChainMeters)
    if ok then
      local ns = 0
      for _, t in pairs(meters.time) do
        ns = ns + t
      end
      local before = cpu_from[id]
      if before and now > before[2] then
        cpu_of[id] = math.floor((ns - before[1]) / ((now - before[2]) * 1e4) + 0.5)
      end
      cpu_from[id] = {ns, now}
    end
  end
  if shown_cpu_moved() then
    cpu_drawn = {}
    api.ui_redraw()
  end
end

sync_cpu = function()
  local wanted = api.transport_get().playing and next(shown_parts()) ~= nil
  if wanted and not cpu_timer then
    cpu_of, cpu_from = {}, {}
    measure_cpu()
    cpu_timer = paw.every(1000, measure_cpu)
  elseif not wanted and cpu_timer then
    paw.cancel(cpu_timer)
    cpu_timer, cpu_of, cpu_from = nil, {}, {}
  end
end

paw.on(kernel.transport_play, function() sync_cpu() end)
paw.on(kernel.transport_stop, function() sync_cpu() end)

--- The header: devices, containers, latency, the CPU while the song
--- plays, and the parts that keys of the chain listen to.
local function header(part: types.Part, tree: Tree): string
  local words: {string} = {tree.devices .. " dev"}
  if tree.containers > 0 then
    words[#words + 1] = tree.containers .. " cont"
  end
  local ok, meters = pcall(paw.chain.meters, {part = part.id}) as (boolean, types.ChainMeters)
  if ok then
    words[#words + 1] = string.format("%.1f ms", meters.latency)
  end
  local cpu = cpu_text(part.id)
  cpu_drawn[part.id] = cpu
  if cpu ~= "" then
    words[#words + 1] = cpu
  end
  local keys: {string} = {}
  local routes = paw.routes as Routes
  for _, place in pairs(tree.places) do
    local text = place.device and routes.sidechain_text(place.device)
    if text then
      keys[#keys + 1] = text
    end
  end
  table.sort(keys)
  if #keys > 0 then
    words[#words + 1] = "keys " .. table.concat(keys, ", ")
  end
  return table.concat(words, " · ")
end

--- The roles of the runs of a layout, in `buf` from row `top`, with the
--- cursor's node lit and the nodes of a selection (`chosen`) marked.
local function paint(buf: contracts.Buf, laid: Laid, top: integer, cursor: integer, chosen: {integer: boolean})
  for _, run in ipairs(laid.runs) do
    local y = run.y - top
    local h = run.sub and 2 or 1
    if y + h > 0 and y < buf.height then
      local selected = run.id == cursor and run.role ~= "wire"
      local marked = run.role ~= "wire" and run.id and chosen[run.id] and not selected
      buf:mark(
        run.role,
        run.x,
        y,
        math.max(1, math.min(run.w, buf.width - run.x)),
        h,
        {
          text = run.text,
          sub = run.sub,
          style = run.style,
          sub_style = run.sub_style,
          selected = selected or nil,
          chosen = marked or nil,
          id = run.id,
          hit = run.id and run.role ~= "wire" and {kind = "node", id = run.id} or nil,
        } as contracts.MarkProps
      )
    end
  end
end

--- The name of a node of the tree in a title, a card's mark first.
local function node_name(tree: Tree, id: integer): string
  local place = id and tree.places[id]
  if not place then
    return "the chain"
  end
  return (place.node.kind == "device" and "" or "▣ ") .. place.node.name
end

--- Where the caret of insert mode is, in words: `before ▣ Level`.
local function caret_words(self: Devices, tree: Tree): string
  local caret = self.wire_caret
  local items = self:items_of(caret.branch)
  if items[caret.at + 1] then
    return "before " .. node_name(tree, items[caret.at + 1].id)
  elseif items[caret.at] then
    return "after " .. node_name(tree, items[caret.at].id)
  elseif caret.branch then
    return "in " .. node_name(tree, caret.branch)
  end
  return "at the end"
end

--- What a selection takes, in words: `3 nodes`, `2 branches`, `3 x 1 block`.
local function selection_words(self: Devices, reg: contracts.Region, ids: {integer}): string
  if reg.kind == "block" then
    local columns = math.tointeger(math.max(1, reg.c1 - reg.c0))
    local rows: {integer: boolean} = {}
    local n = 0
    for _, id in ipairs(ids) do
      local branch = self:places()[id].branch
      if branch and not rows[branch] then
        rows[branch], n = true, n + 1
      end
    end
    return string.format("%d x %d block", n, columns)
  end
  -- A whole branch counts as a branch, any other node as a node, so that
  -- `V` on a node at the top level says "1 node".
  local branches, nodes = 0, 0
  for _, id in ipairs(ids) do
    local place = self:places()[id]
    if place and place.branch == id then
      branches = branches + 1
    else
      nodes = nodes + 1
    end
  end
  local words: {string} = {}
  if branches > 0 then
    words[#words + 1] = branches .. (branches == 1 and " branch" or " branches")
  end
  if nodes > 0 or branches == 0 then
    words[#words + 1] = nodes .. (nodes == 1 and " node" or " nodes")
  end
  return table.concat(words, ", ")
end

--- The name and the context of the title in each mode of the keys: the
--- mode shows in the title too, as section "Modes" of the design asks.
local function title(self: Devices, part: types.Part, tree: Tree, focused: boolean): string, string
  local context = part and (part.name .. (pinned(self) and " · pinned" or "")) or nil
  if not (focused and part) then
    return "Devices", context
  end
  local mode = paw.keymap.mode
  if paw.keymap.inserting() and self.wire_caret then
    return "INSERT", caret_words(self, tree) .. " · " .. part.name
  elseif mode == "x" then
    local sel = selection.get()
    if sel then
      return "Devices", context .. " · " .. selection_words(self, selection.span(sel), self:chosen(sel))
    end
  elseif mode == "o" then
    return "Devices", context .. " · " .. paw.keymap.pending() .. "…"
  end
  return "Devices", context
end

--- The nodes of the open selection, if the keyboard is in this view.
local function chosen_ids(self: Devices, focused: boolean): {integer: boolean}
  local out: {integer: boolean} = {}
  local sel = focused and paw.keymap.mode == "x" and selection.get()
  if sel then
    for _, id in ipairs(self:chosen(sel)) do
      out[id] = true
    end
  end
  return out
end

--- The caret of insert mode, `┃` on the wire before the node after it, or
--- after the node before it, or at the end of the lane of an empty branch.
local function paint_caret(self: Devices, buf: contracts.Buf, laid: Laid, top: integer)
  local items = self:items_of(self.wire_caret.branch)
  local after, before = items[self.wire_caret.at + 1], items[self.wire_caret.at]
  for _, run in ipairs(laid.runs) do
    local x: integer
    if after and run.id == after.id and run.role == "node" then
      x = run.x - 3
    elseif not after and before and run.id == before.id and run.role == "node" then
      x = run.x + run.w + 1
    elseif not after and not before and run.id == self.wire_caret.branch and run.role == "lane" then
      x = run.x + run.w + 1
    end
    local y = run.y - top
    if x and x >= 0 and x < buf.width and y >= 0 and y < buf.height then
      buf:mark("wire", x, y, 1, 1, {text = "┃", style = "InsertCursor"} as contracts.MarkProps)
      return
    end
  end
end

--- The words of a source in the lane of the sources.
local function source_words(split: types.ChainSplit): {string}
  local words: {string} = {}
  for _, m in ipairs(split and split.macros or {}) do
    words[#words + 1] = string.format("%s %d %%", m.name, math.floor(m.value * 100 + 0.5))
  end
  for _, m in ipairs(split and split.modulators or {}) do
    local v = m.values or {}
    local what = v.sync or v.source or (v.rate and (tostring(v.rate) .. " Hz"))
    local name = (m.name and m.name ~= "") and m.name or m.kind
    words[#words + 1] = what and (name .. " " .. tostring(what)) or name
  end
  return words
end

--- The lane of the sources: the macros and modulators of the container
--- around the cursor, or of the root of the chain. Empty when it has none.
local function mods_lane(self: Devices, tree: Tree): string
  local place = self:node()
  local split = place and place.chain_split
  if place and not split then
    local up = place.split and tree.places[place.split]
    split = up and up.chain_split or tree.root
  end
  local words = source_words(split or tree.root)
  return #words > 0 and ("~ mods  " .. table.concat(words, " · ")) or ""
end

--- The rows of the body (under the title bar) that a window needs to show
--- the lane of mods.
local LANE_MIN_ROWS = 5

local function lay_out(self: Devices, tree: Tree, width: integer): layout.Laid
  local opts: layout.Options = {
    width = width, path = on_path(self), cursor = self:cursor_id(), open = opener(self, on_path(self))
  }
  local items = shown(self, tree)
  return width >= layout.FLOW and layout.flow(items, opts) or layout.outline(items, opts)
end

local EMPTY_ROWS = 5

function view:fit_rows(width: integer): integer
  local tree = current_tree(self)
  if not self:part() or #tree.items == 0 then
    return EMPTY_ROWS
  end
  local lane = mods_lane(self, tree) ~= "" and 1 or 0
  local rows = lay_out(self, tree, width).height + lane + 2
  return lane == 1 and math.max(rows, LANE_MIN_ROWS + 1) or rows
end

function view:render(buf: contracts.Buf, ctx: contracts.RenderContext)
  if synced[paw.seats.current] ~= paw.cursor.part_id() then
    sync_watches()
  end
  local part = self:part()
  local tree = current_tree(self)
  local name, context = title(self, part, tree, ctx.focused)
  local inner = paw.ui.titlebar(
    buf,
    {
      name = name,
      context = context,
      focused = ctx.focused or paw.ui.focused == "inspector",
      right = part and tree.devices > 0 and header(part, tree) or nil,
    }
  )
  local w, h = inner.width, inner.height
  if not part or #tree.items == 0 then
    inner:text(2, 1, "No devices.", "Empty")
    inner:text(2, 3, "a", "EmptyKey")
    inner:text(5, 3, "add one", "Empty")
    self.geometry = {top = 1}
    return
  end
  local cursor = self:cursor_id()
  -- The path of the cursor, and the chips at the right.
  local chip_list = chips(self, tree)
  local right = table.concat(chip_list, "  ")
  local crumb = breadcrumb(self, part)
  local room = w - 2 - (right ~= "" and api.str_width(right) + 2 or 0)
  inner:mark(
    "label",
    1,
    0,
    math.max(1, room),
    1,
    {text = util.fit(crumb, math.max(1, room)), style = "Dim"} as contracts.LabelMark
  )
  if right ~= "" then
    inner:mark(
      "chip",
      w - 3 - api.str_width(right),
      0,
      api.str_width(right) + 2,
      1,
      {text = right, style = "Warn"} as contracts.MarkProps
    )
  end
  local laid = lay_out(self, tree, w)
  local lane = mods_lane(self, tree)
  local lane_shown = lane ~= "" and h >= LANE_MIN_ROWS
  local area = h - 1 - (lane_shown and 1 or 0)
  if lane_shown then
    inner:text(1, h - 1, util.fit(lane, math.max(1, w - 2)), "Dim")
  end
  local row = laid.rows[cursor] or 0
  if row < self.scroll then
    self.scroll = row
  elseif row + 2 > self.scroll + area then
    self.scroll = row + 2 - area
  end
  self.scroll = math.tointeger(util.clamp(self.scroll, 0, math.max(0, laid.height - area)))
  local inserting = ctx.focused and paw.keymap.inserting() and self.wire_caret
  local graph = inner:sub(0, 1, w, area)
  paint(graph, laid, self.scroll, (not inserting) and cursor or nil, chosen_ids(self, ctx.focused))
  if inserting then
    paint_caret(self, graph, laid, self.scroll)
  end
  self.geometry = {top = 1, height = laid.height, width = w}
end

--- Its title where a window shows one over it.
function view:title_of(): string
  local part = self:part()
  return part and ("Devices · " .. part.name) or "Devices"
end

-- The inspector goes with the graph: it shows when the graph shows, under it.
function view:on_show()
  sync_watches()
  if paw.ui.views:get("inspector") then
    paw.layout.reveal("inspector")
  end
end

function view:on_hide()
  sync_watches()
  if paw.ui.views:get("inspector") then
    paw.ui.hide("inspector")
  end
end

--- `K` on a node: what it is, where it is, and for a split what the
--- engine plays.
function view:describe(): contracts.Description
  local place = self:node()
  if not place then
    return nil
  end
  local node = place.node
  local part = self:part()
  local lines: contracts.Description = {title = node.name}
  lines[#lines + 1] = "Path       " .. breadcrumb(self, part)
  if place.device then
    lines[#lines + 1] = "Device     " .. place.device.kind .. (place.device.bypass and ", bypassed" or "")
  elseif place.chain_split then
    local s = place.chain_split
    lines[#lines + 1] = string.format(
      "Split      %s, %d branch%s", s.kind, #s.branches, #s.branches == 1 and "" or "es"
    )
    for i, b in ipairs(node.branches) do
      lines[#lines + 1] = (i == 1 and "Branches   " or "           ") .. b.label .. "  " .. b.gain .. " dB"
    end
    if place.why then
      lines[#lines + 1] = "Plays      its first branch: " .. place.why
    end
    for _, instance in ipairs(templates.instances({part = part.id})) do
      if instance.id == s.id then
        lines[#lines + 1] = string.format(
          "Linked     %s template “%s”: %s",
          instance.kind,
          instance.name,
          #instance.overrides == 0 and "no overrides" or ("overrides " .. table.concat(instance.overrides, ", "))
        )
      end
    end
    lines[#lines + 1] = "Keys       za fold · Enter the inspector"
  end
  return lines
end

-- The pointer: a click on a node puts the cursor there.
view.gestures = {
  node = function(self: Devices, e: contracts.MouseEvent): boolean
    if e.kind ~= "down" and e.kind ~= "press" then
      return false
    end
    local hit = e.hit as {string: integer}
    self:go(hit.id)
    return true
  end,
}

-- The grid of the keymap ------------------------------------------------------------

--- The cursor as the keymap moves it, so that the operators, visual mode,
--- counts and marks of `paw.keymap` work on the graph: the row is the place
--- of the node in the order of the signal (`stops`), the column its place
--- in its branch (0 on the head of a branch).
view.grid = {
  get = function(): number, number
    local place = view:node()
    if not place then
      return 1, 0
    end
    for i, id in ipairs(view:stops()) do
      if id == place.node.id then
        return i, place.index or 0
      end
    end
    return 1, 0
  end,
  set = function(row: number, _: number)
    local stops = view:stops()
    local id = stops[math.tointeger(util.clamp(math.floor(row), 1, math.max(1, #stops)))]
    if id then
      view:go(id)
    end
  end,
  step = function(): number return 1 end,
}

paw.ui.view("devices", view)

--- The module: the view, and the types of its tree for the keys of the
--- graph (paw/views/devices_keys.tl).
local record M
  type Place = Place
  type Tree = Tree
  type Caret = Caret
  type Devices = Devices
  view: Devices
end
M.view = view

return M
