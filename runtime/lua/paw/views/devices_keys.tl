-- The keys of the devices view (paw/views/devices.tl): the grammar of the
-- graph, with the five modes of `paw.keymap`.
--
-- - Normal mode moves over nodes and changes their values. It adds a node
--   only with `a` (from the picker) and `p` `P` `gp` `gP` (a register).
-- - Insert mode (`i`, `o`, `O`, `c`) adds nodes at a caret on a wire. Each
--   key of `paw.opt.graph_insertkeys` adds one node, and the caret moves
--   past it. All of one insert is one undo step (the keymap joins it).
-- - Visual mode (`v`, `V`, `Ctrl-v`) selects nodes, branches or a block.
-- - After an operator, a motion or a text object says what it acts on.
--
-- The keys act through the seam of the view: its grid (rows are the
-- places of the nodes in the order of the signal), `view:targets` (the
-- nodes that a region names), its tree of places, and `paw.chain` for the
-- edits. Some keys also read the kernel's model, and the model rework of
-- the mix (mix as nodes) must change these reads:
--
-- - `api.chain_get`: `put`, `split_now`, the value keys on a branch, the
--   solo keys and `:zone`.
-- - `api.part_get(part).devices` (the flat list of devices of a part):
--   `put` on a part with no chain, and `\b` and `\a` in
--   paw/views/devices_ab.tl.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local messages = require("paw.messages")
local util = require("paw.util")
local events = require("paw.events")
local devices = require("paw.views.devices")
local layout = require("paw.views.devices_layout")
local ab = require("paw.views.devices_ab")
require("paw.views.devices_key_list")
local racks = require("paw.views.devices_racks")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type GrabModule = require("paw.grab")
local selection = require("paw.selection")
local type objects = require("paw.objects")
local type KeymapModule = require("paw.keymap")
local type ChainModule = require("paw.chain")

local type Place = devices.Place
local type Region = contracts.Region
local type KeyContext = contracts.KeyContext
local type Kind = contracts.InsertKind

--- The part of the inspector (paw/views/inspector.tl) that the
--- keys of the graph call.
local record Inspector
  float_full: function()
  carry: function(ids: {integer})
end

local view = devices.view

-- Helpers ----------------------------------------------------------------------------

--- The handle of the chain of the window's part.
local function owner(): types.ChainOwner
  return {part = view:part_id()}
end

--- The name of the node `id` in a message.
local function name_of(id: integer): string
  local place = view:places()[id]
  return place and place.node.name or tostring(id)
end

--- "1 node", "3 nodes".
local function count_of(n: integer, word: string, words: string): string
  return n .. " " .. (n == 1 and word or words)
end

--- True when the place is the head of a branch.
local function is_branch(place: Place): boolean
  return place ~= nil and place.branch ~= nil and place.branch == place.node.id
end

--- Run `fn`, and show the error of an edit that the kernel refused as a
--- message: the first line, with no trace.
local function try(fn: function()): boolean
  local ok, err = pcall(fn) as (boolean, string)
  if not ok then
    paw.notify(messages.reason(err), "warn")
  end
  return ok
end

--- Put the node `id` at `place` in the chain. A part with no chain keeps
--- none while the place is at its top level: the order of its devices
--- gives the place.
local function put(id: integer, place: types.ChainPlace)
  if not place then
    return
  end
  local part = view:part_id()
  if api.chain_get({part = part}) or place.branch then
    api.chain_move({part = part}, id, place)
    return
  end
  local list: {integer} = {}
  for _, other in ipairs(api.part_get(part).devices) do
    if other ~= id then
      list[#list + 1] = other
    end
  end
  for i, other in ipairs(list) do
    if other == place.before then
      return api.device_move(id, part, i)
    elseif other == place.after then
      return api.device_move(id, part, i + 1)
    end
  end
end

--- Add a device of `kind` at `place` (the end of the chain when nil), or
--- the copy of a device (`snap`). Gives its id.
local function add_device(kind: string, place: types.ChainPlace, snap?: objects.DeviceSnapshot): integer
  local part = view:part_id()
  local id = snap and paw.restore_device(snap, part).id or api.device_add(part, kind)
  put(id, place)
  return id
end

--- Add an empty split of `kind` at `place` (the end of the chain when
--- nil). Gives its id.
local function add_split(kind: string, place: types.ChainPlace, opts: types.ChainWrapOptions): integer
  return api.chain_split_add(owner(), kind, place, opts)
end

--- The split of the chain with the id `id`, as the kernel has it now.
local function split_now(id: integer): types.ChainSplit
  local chain = api.chain_get(owner())
  local found = chain and paw.chain.find(chain, id)
  return found and found.split
end

--- The place in the chain after `at` nodes of the branch `branch` (nil for
--- the top level). Nil at the end of an empty top level.
local function place_at(branch: integer, at: integer): types.ChainPlace
  local items = view:items_of(branch)
  if items[at] then
    return {after = items[at].id}
  elseif items[1] then
    return {before = items[1].id}
  elseif branch then
    return {branch = branch, index = 1}
  end
  return nil
end

--- The place of the node `id` as a caret: its branch, and the nodes before it.
local function caret_of(place: Place): devices.Caret
  if is_branch(place) then
    return {branch = place.node.id, at = 0}
  end
  return {branch = place.branch, at = (place.index or 1) - 1}
end

-- Registers --------------------------------------------------------------------------

local record SplitCopy
  kind: string
  name: string
  mix: number
  values: types.Meta
  branches: {BranchCopy}
end

local record BranchCopy
  name: string
  gain: number
  pan: number
  mute: boolean
  nodes: {Copy}
end

--- A node in a register: a device, a split with its branches, or a branch.
local record Copy
  device: objects.DeviceSnapshot
  split: SplitCopy
  branch: BranchCopy
end

--- What `d` `y` `x` put in a register. Devices alone are the kinds that the
--- inspector writes too (`device`, `devices`), so that each pastes the other's.
local record Taken is KeymapModule.Register
  nodes: {Copy}
  device: objects.DeviceSnapshot
  devices: {objects.DeviceSnapshot}
end

local copy_split: function(s: types.ChainSplit): SplitCopy

local function copy_branch(b: types.ChainBranch): BranchCopy
  local nodes: {Copy} = {}
  for i, n in ipairs(b.nodes) do
    nodes[i] = n.split and {split = copy_split(n.split)} or {device = paw.device(n.device):snapshot()}
  end
  return {name = b.name, gain = b.gain, pan = b.pan, mute = b.mute, nodes = nodes}
end

copy_split = function(s: types.ChainSplit): SplitCopy
  local branches: {BranchCopy} = {}
  for i, b in ipairs(s.branches) do
    branches[i] = copy_branch(b)
  end
  return {kind = s.kind, name = s.name, mix = s.mix, values = s.values, branches = branches}
end

local function copy_of(id: integer): Copy
  local place = view:places()[id]
  if place.device then
    return {device = paw.device(id):snapshot()}
  elseif place.chain_split then
    return {split = copy_split(place.chain_split)}
  end
  local chain = api.chain_get(owner())
  return {branch = copy_branch(paw.chain.find(chain, id).branch)}
end

local function taken(ids: {integer}): Taken
  local nodes: {Copy} = {}
  local snaps: {objects.DeviceSnapshot} = {}
  for i, id in ipairs(ids) do
    nodes[i] = copy_of(id)
    if nodes[i].device then
      snaps[#snaps + 1] = nodes[i].device
    end
  end
  if #snaps == 1 and #nodes == 1 then
    return {kind = "device", device = snaps[1]}
  elseif #snaps == #nodes then
    return {kind = "devices", devices = snaps}
  end
  return {kind = "nodes", nodes = nodes}
end

--- The nodes of a register, or nil when it holds no node.
local function copies_in(value: KeymapModule.Register): {Copy}
  local t = value as Taken
  if not t then
    return nil
  elseif t.kind == "nodes" then
    return t.nodes
  elseif t.kind == "device" then
    return {{device = t.device}}
  elseif t.kind == "devices" then
    local out: {Copy} = {}
    for i, snap in ipairs(t.devices) do
      out[i] = {device = snap}
    end
    return out
  end
end

local paste_list: function(copies: {Copy}, place: types.ChainPlace): {integer}

--- Make the node of `c` at `place`. A branch goes in as its nodes in
--- series. Gives the ids of the nodes made at that level.
local function paste_one(c: Copy, place: types.ChainPlace): {integer}
  if c.device then
    return {add_device(c.device.kind, place, c.device)}
  elseif c.branch then
    return paste_list(c.branch.nodes, place)
  end
  local s = c.split
  local id = add_split(s.kind, place, {branches = #s.branches, name = s.name, values = s.values})
  local made = split_now(id)
  if s.mix then
    api.chain_set(owner(), id, {mix = s.mix})
  end
  for i, b in ipairs(s.branches) do
    local branch = made.branches[i].id
    api.chain_set(owner(), branch, {name = b.name, gain = b.gain, pan = b.pan, mute = b.mute})
    paste_list(b.nodes, {branch = branch, index = 1})
  end
  return {id}
end

paste_list = function(copies: {Copy}, place: types.ChainPlace): {integer}
  local out: {integer} = {}
  for _, c in ipairs(copies) do
    for _, id in ipairs(paste_one(c, place)) do
      out[#out + 1] = id
      place = {after = id}
    end
  end
  return out
end

-- Targets of an operator ---------------------------------------------------------

--- The nodes that an operator acts on. The operator's own key again (`dd`,
--- `3dd`) takes the node and the nodes after it in series, as many as the
--- count; on the head of a branch, the branch.
--- The nodes of the selection of the operator that runs, nil outside an
--- operator or when the selection is not of nodes.
local operating: {integer: boolean}

local function targets(reg: Region): {integer}
  if reg.kind == "line" and reg.made == nil then
    local place = view:node()
    if not place then
      return {}
    end
    if is_branch(place) then
      return {place.node.id}
    end
    local list = view:siblings(place)
    local out: {integer} = {}
    local n = math.tointeger(reg.r1 - reg.r0 + 1)
    for i = place.index or 1, math.min(#list, (place.index or 1) + n - 1) do
      out[#out + 1] = list[i]
    end
    return out
  end
  return view:targets(reg, operating)
end

--- The words of what `ids` are, for a message: one name, or a count.
local function what(ids: {integer}): string
  if #ids == 1 then
    local place = view:places()[ids[1]]
    if is_branch(place) then
      return "branch " .. place.node.name .. " of " .. name_of(place.split)
    end
    return name_of(ids[1])
  end
  local branches = 0
  for _, id in ipairs(ids) do
    if is_branch(view:places()[id]) then
      branches = branches + 1
    end
  end
  if branches == #ids then
    return count_of(#ids, "branch", "branches")
  end
  return count_of(#ids, "node", "nodes")
end

--- Remove the nodes `ids` from the chain: a device, a container with its
--- devices, a branch with its devices.
local function remove(ids: {integer})
  for _, id in ipairs(ids) do
    local place = view:places()[id]
    if place and place.device then
      api.device_remove(id)
    elseif place then
      api.chain_remove(owner(), id)
    end
  end
end

--- Cut `ids` into the register of `ctx`, and say so. False when there is
--- nothing to cut.
local function cut(ids: {integer}, ctx: KeyContext, verb: string): boolean
  if #ids == 0 then
    paw.notify("nothing here to " .. verb, "warn")
    return false
  end
  local words = what(ids)
  paw.keymap.setreg(taken(ids), ctx and ctx.register)
  -- The cursor goes to the node that takes their place: the next in
  -- series, else the one before, else the container around them.
  local place = view:places()[ids[1]]
  local list: {integer} = {}
  if not is_branch(place) then
    list = view:siblings(place)
  end
  local first, last = 0, 0
  for i, id in ipairs(list) do
    if id == ids[1] then
      first = i
    end
    if id == ids[#ids] then
      last = i
    end
  end
  local next_id = list[last + 1] or list[first - 1] or place.split
  remove(ids)
  view.cursor = next_id
  paw.notify(verb == "cut" and ("cut " .. words) or (verb .. " " .. words))
  return true
end

-- Motions ----------------------------------------------------------------------------

local function map(lhs: string, fn: function(ctx: KeyContext), desc: string, opts?: KeymapModule.MapOptions)
  local o: KeymapModule.MapOptions = opts or {}
  o.view, o.desc = "devices", desc
  paw.keymap.set(lhs, fn, o)
end

local function motion(lhs: string, fn: function(ctx: KeyContext), desc: string)
  map(lhs, fn, desc, {motion = true})
end

--- The place of the cursor in the list of stops.
local function stop_index(stops: {integer}): integer
  local cursor = view:cursor_id()
  for i, id in ipairs(stops) do
    if id == cursor then
      return i
    end
  end
  return 1
end

--- Move the cursor `n` stops along the signal (back when `n` is negative).
local function step(n: integer): function(ctx: KeyContext)
  return function(ctx: KeyContext)
    local stops = view:stops()
    local to = math.tointeger(util.clamp(stop_index(stops) + n * (ctx.count or 1), 1, #stops))
    if stops[to] then
      view:go(stops[to])
    end
  end
end

--- Move the cursor to the branch below (or above) in the split around it,
--- at the same place in that branch. In a narrow window, the next row.
local function across(n: integer): function(ctx: KeyContext)
  local along = step(n)
  return function(ctx: KeyContext)
    local places = view:places()
    local place = view:node()
    if not place or (view.geometry and view.geometry.width or layout.FLOW) < layout.FLOW then
      return along(ctx)
    end
    -- Up from the cursor to the innermost split with more than one
    -- branch, with the place of the cursor's line in its branch (0 for
    -- the branch's head).
    local index = is_branch(place) and 0 or (place.index or 0)
    local p = place
    while p and p.branch do
      local split = places[p.split]
      if split and split.node.kind == "split" and #split.node.branches > 1 then
        local branches = split.node.branches
        local at = 1
        for i, b in ipairs(branches) do
          if b.id == p.branch then
            at = i
          end
        end
        local to = branches[math.tointeger(util.clamp(at + n * (ctx.count or 1), 1, #branches))]
        local item = index > 0 and to.items[math.min(index, #to.items)] or nil
        return view:go(item and item.id or to.id)
      end
      index = split and split.index or 0
      p = split
    end
    along(ctx)
  end
end

--- The container (a split or a rack) that holds the cursor, `levels` out.
local function container_around(id: integer, levels: integer): Place
  local places = view:places()
  local place = places[id]
  local found: Place
  for _ = 1, levels do
    local up = place and place.split and places[place.split]
    if not up then
      break
    end
    found, place = up, up
  end
  return found
end

--- The last stop inside the node `id`, or its own stop.
local function last_inside(stops: {integer}, id: integer): integer
  local places = view:places()
  local at = 0
  for i, other in ipairs(stops) do
    if other == id then
      at = i
    end
  end
  local last = at
  for i = at + 1, #stops do
    local p = places[stops[i]]
    local inside = false
    while p do
      if p.node.id == id then
        inside = true
        break
      end
      local up = (p.branch and p.branch ~= p.node.id) and p.branch or p.split
      p = up and places[up]
    end
    if not inside then
      break
    end
    last = i
  end
  return last
end

motion("l", step(1), "The next node along the signal")
motion("h", step(-1), "The node before along the signal")
motion("w", step(1), "The next node")
motion("b", step(-1), "The node before")
motion("<Right>", step(1), "The next node along the signal")
motion("<Left>", step(-1), "The node before along the signal")
motion("j", across(1), "The branch below, or the next row in a narrow window")
motion("k", across(-1), "The branch above, or the row before in a narrow window")
motion("<Down>", across(1), "The branch below")
motion("<Up>", across(-1), "The branch above")
motion(
  "gg",
  function()
    local stops = view:stops()
    if stops[1] then
      view:go(stops[1])
    end
  end,
  "The first node"
)
motion(
  "G",
  function()
    local stops = view:stops()
    if #stops > 0 then
      view:go(stops[#stops])
    end
  end,
  "The last node"
)

--- A motion to a node of the cursor's branch: `pick(list)` chooses it.
local function in_branch(pick: function(list: {integer}): integer): function(ctx: KeyContext)
  return function()
    local place = view:node()
    if not place then
      return
    end
    local list = is_branch(place) and {} or view:siblings(place)
    if is_branch(place) then
      for _, node in ipairs(view:items_of(place.node.id)) do
        list[#list + 1] = node.id
      end
    end
    local id = pick(list)
    if id then
      view:go(id)
    end
  end
end

motion("^", in_branch(function(list: {integer}): integer return list[1] end), "The first node of the branch")
motion("$", in_branch(function(list: {integer}): integer return list[#list] end), "The last node of the branch")
motion(
  "e",
  in_branch(
    function(list: {integer}): integer
      for i = #list, 1, -1 do
        if view:places()[list[i]].device then
          return list[i]
        end
      end
    end
  ),
  "The last device of the branch"
)
motion(
  "0",
  function()
    local place = view:node()
    local up = place and place.split and view:places()[place.split]
    if up then
      view:go(up.node.id)
    end
  end,
  "The split at the start of the branch"
)
motion(
  "%",
  function()
    local place = view:node()
    if not place then
      return
    end
    -- On a split: its last node. Inside one: the split.
    if place.chain_split then
      local stops = view:stops()
      return view:go(stops[last_inside(stops, place.node.id)])
    end
    local up = container_around(place.node.id, 1)
    if up then
      view:go(up.node.id)
    end
  end,
  "From a split to its last node, and back"
)
motion(
  "[{",
  function(ctx: KeyContext)
    local cursor = view:cursor_id()
    local up = cursor and container_around(cursor, ctx.count or 1)
    if up then
      view:go(up.node.id)
    end
  end,
  "The split or rack around the cursor"
)
motion(
  "]}",
  function(ctx: KeyContext)
    local cursor = view:cursor_id()
    local up = cursor and container_around(cursor, ctx.count or 1)
    if up then
      local stops = view:stops()
      view:go(stops[last_inside(stops, up.node.id)])
    end
  end,
  "The last node of the split or rack around the cursor"
)

-- Folds and scopes -----------------------------------------------------------------

--- The container that a fold key acts on: the node under the cursor when
--- it is one, else the container around it.
local function container(): Place
  local place = view:node()
  if place and place.chain_split then
    return place
  end
  return place and container_around(place.node.id, 1)
end

--- Whether the container `id` is open now.
local function is_open(id: integer): boolean
  local chosen = view.open[id]
  if chosen ~= nil then
    return chosen
  end
  local cursor = view:cursor_id()
  for _, place in ipairs(view:path()) do
    if place.node.id == id and id ~= cursor then
      return true
    end
  end
  return id == view.scope
end

local function fold(want: string): function()
  return function()
    local place = container()
    if not place then
      return paw.notify("no split or rack here")
    end
    local id = place.node.id
    local open = want == "toggle" and not is_open(id) or want == "open"
    view.open[id] = open
    -- A fold over the cursor moves the cursor to the container.
    if not open then
      view.cursor = id
    end
    paw.notify((open and "opened " or "folded ") .. place.node.name)
  end
end

map("za", fold("toggle"), "Fold or open the split or rack")
map("zo", fold("open"), "Open the split or rack")
map("zc", fold("close"), "Fold the split or rack")
map(
  "zR",
  function()
    for id, place in pairs(view:places()) do
      if place.chain_split then
        view.open[id] = true
      end
    end
    paw.notify("opened every split and rack")
  end,
  "Open every split and rack"
)
map(
  "zM",
  function()
    view.open = {}
    for _, place in pairs(view:places()) do
      if place.chain_split then
        view.open[place.node.id] = false
      end
    end
    -- The cursor goes to the top-level node that holds it.
    local path = view:path()
    if path[1] then
      view.cursor = path[1].node.id
    end
    paw.notify("folded every split and rack")
  end,
  "Fold every split and rack"
)

--- Show only the container `id` in the window, with the path at the top.
local function enter(id: integer)
  -- The container opens: the window shows what is inside it.
  view.scope, view.cursor = id, id
  view.open[id] = true
  paw.notify("in " .. name_of(id) .. " · `zW` goes out")
end

local function widen()
  if not view.scope then
    return paw.notify("the window shows the whole chain")
  end
  local id = view.scope
  view.scope = nil
  view.cursor = id
  paw.notify("the whole chain")
end
map("zW", widen, "Show the whole chain again")
map("zw", widen, "Show the whole chain again")

-- Text objects ---------------------------------------------------------------------

--- A region that names the nodes `ids` outright, over the rows from the
--- first to the last stop inside them.
local function object_of(ids: {integer}): Region, {contracts.ObjectRef}
  if #ids == 0 then
    return nil
  end
  local refs: {contracts.ObjectRef} = {}
  for i, id in ipairs(ids) do
    refs[i] = {kind = "node", id = id, owner = view:part_id()}
  end
  local stops = view:stops()
  local first, last = math.huge, 0
  for _, id in ipairs(ids) do
    for i, other in ipairs(stops) do
      if other == id then
        first = math.min(first, i)
        last = math.max(last, last_inside(stops, id))
      end
    end
  end
  if last == 0 then
    first, last = stop_index(stops), stop_index(stops)
  end
  return {view = "devices", kind = "char", r0 = first, r1 = last, c0 = 0, c1 = 0, made = "object"}, refs
end

selection.kind(
  "node",
  {
    view = "devices",
    noun = "node",
    plural = "nodes",
    at = function(): contracts.ObjectRef
      local place = view:node()
      return place and {kind = "node", id = place.node.id, owner = view:part_id()}
    end,
    --- A node in a folded container has no stop: its region is row 0.
    regions = function(refs: {contracts.ObjectRef}): {Region}
      local stops = view:stops()
      local out: {Region} = {}
      for i, ref in ipairs(refs) do
        out[i] = {view = "devices", kind = "char", r0 = 0, r1 = 0, c0 = 0, c1 = 0, made = "object"}
        for at, id in ipairs(stops) do
          if id == ref.id then
            out[i] = {
              view = "devices", kind = "char", r0 = at, r1 = last_inside(stops, id), c0 = 0, c1 = 0, made = "object"
            }
          end
        end
      end
      return out
    end,
    name = function(ref: contracts.ObjectRef): string return name_of(ref.id) end,
    go = function(ref: contracts.ObjectRef) view.cursor = ref.id end,
  }
)

--- The branch around the cursor (the cursor's own on a head), `levels` out.
local function branch_around(levels: integer): Place
  local places = view:places()
  local place = view:node()
  local found: Place
  local n = 0
  while place and n < levels do
    local branch = is_branch(place) and place or (place.branch and places[place.branch])
    if not branch then
      break
    end
    found, n = branch, n + 1
    place = places[branch.split]
  end
  return found
end

--- The split (or the rack, with `rack`) under or around the cursor, `levels` out.
local function split_around(rack: boolean, levels: integer): Place
  local places = view:places()
  local place = view:node()
  local found: Place
  local n = 0
  while place and n < levels do
    if place.chain_split and (place.node.kind == "rack") == rack then
      found, n = place, n + 1
    end
    place = place.split and places[place.split]
  end
  return found
end

local function textobject(lhs: string, fn: KeymapModule.TextObject, desc: string)
  paw.keymap.textobject(lhs, fn, {view = "devices", desc = desc})
end

textobject(
  "in",
  function(): Region, {contracts.ObjectRef}
    local place = view:node()
    if place then
      return object_of({place.node.id})
    end
  end,
  "The node: a device, or a container with its inside"
)
textobject(
  "ab",
  function(ctx: KeyContext): Region, {contracts.ObjectRef}
    local branch = branch_around(ctx.count or 1)
    if branch then
      return object_of({branch.node.id})
    end
  end,
  "The branch: its head and its nodes"
)
textobject(
  "ib",
  function(ctx: KeyContext): Region, {contracts.ObjectRef}
    local branch = branch_around(ctx.count or 1)
    local ids: {integer} = {}
    for _, node in ipairs(branch and view:items_of(branch.node.id) or {}) do
      ids[#ids + 1] = node.id
    end
    return object_of(ids)
  end,
  "The nodes of the branch"
)

--- The text objects of a container: `a` the container, `i` its inside.
local function containers(letter: string, rack: boolean, word: string)
  textobject(
    "a" .. letter,
    function(ctx: KeyContext): Region, {contracts.ObjectRef}
      local place = split_around(rack, ctx.count or 1)
      if place then
        return object_of({place.node.id})
      end
    end,
    "The " .. word .. ", with its inside"
  )
  textobject(
    "i" .. letter,
    function(ctx: KeyContext): Region, {contracts.ObjectRef}
      local place = split_around(rack, ctx.count or 1)
      if not place then
        return nil
      end
      local ids: {integer} = {}
      for _, b in ipairs(place.node.branches) do
        if rack then
          for _, node in ipairs(b.items) do
            ids[#ids + 1] = node.id
          end
        else
          ids[#ids + 1] = b.id
        end
      end
      return object_of(ids)
    end,
    "The inside of the " .. word
  )
end
containers("s", false, "split")
containers("r", true, "rack")

textobject(
  "ie",
  function(): Region, {contracts.ObjectRef}
    local ids: {integer} = {}
    for _, node in ipairs(view:items_of(nil)) do
      ids[#ids + 1] = node.id
    end
    return object_of(ids)
  end,
  "The entire chain"
)
textobject(
  "im",
  function(): Region, {contracts.ObjectRef}
    local place = container()
    local ids: {integer} = {}
    for _, link in ipairs(place and place.chain_split.links or {}) do
      ids[#ids + 1] = link.device
    end
    if #ids == 0 then
      paw.notify("no macro of this container moves a device", "warn")
    end
    return object_of(ids)
  end,
  "The devices that the macros of the container move"
)

-- Operators --------------------------------------------------------------------------

local function operator(
  lhs: string, fn: function(reg: Region, ctx: KeyContext), desc: string, opts?: KeymapModule.MapOptions
)
  local o: KeymapModule.MapOptions = opts or {}
  o.view, o.desc = "devices", desc
  paw.keymap.operator(
    lhs,
    function(sel: contracts.Selection, ctx?: KeyContext)
      operating = sel.kind == "node" and selection.ids(sel) or nil
      local ok, err = pcall(fn, selection.span(sel), ctx) as (boolean, string)
      operating = nil
      if not ok then
        error(err, 0)
      end
    end,
    o
  )
end

--- True when the key after the operator was `s`: it did its own work
--- (`ds`, `cs`), and the cursor that it moved names no region.
local function surround(ctx: KeyContext): boolean
  return ctx ~= nil and ctx.keys == "s"
end

operator(
  "d",
  function(reg: Region, ctx: KeyContext)
    if not surround(ctx) then
      cut(targets(reg), ctx, "cut")
    end
  end,
  "Cut nodes into a register"
)
operator(
  "y",
  function(reg: Region, ctx: KeyContext)
    local ids = targets(reg)
    if #ids == 0 then
      return paw.notify("nothing here to copy", "warn")
    end
    paw.keymap.setreg(taken(ids), ctx and ctx.register, true)
    paw.notify("copied " .. what(ids))
  end,
  "Copy nodes into a register"
)

-- Insert mode ------------------------------------------------------------------------

--- What one insert made, newest last, for `<BS>` and the message at its end.
local record Made
  id: integer
  split: boolean
  caret: devices.Caret
end
local made: {Made} = {}
local typed_count: integer

--- What the parameters of a device that `c` cut had: the links of macros
--- to them and their automation lanes, by the key and the name of each
--- parameter. The device that takes its place gets them.
local record Kept
  record Link
    source: integer
    key: string
    name: string
    depth: number
  end
  record Lane
    key: string
    name: string
    enabled: boolean
    points: {types.LanePoint}
  end
  links: {Link}
  lanes: {Lane}
end

--- The node that the picker adds goes here: the part and the place,
--- whether insert mode moves its caret past it, and what a device that `c`
--- cut there had.
local record Adding
  part: integer
  place: types.ChainPlace
  insert: boolean
  kept: Kept
end
local adding: Adding
--- What the last device that the picker put in place got of the device
--- before it, in words, for the message of the choice.
local kept_words: string

--- The links and the lanes of the parameters of the device `id`.
local function kept_of(id: integer): Kept
  local d = api.device_get(id)
  local names: {string: string} = {}
  for _, p in ipairs(d.param_info or {}) do
    names[p.key] = p.name
  end
  local out: Kept = {links = {}, lanes = {}}
  local function walk(s: types.ChainSplit)
    for _, link in ipairs(s.links or {}) do
      if link.device == id then
        out.links[#out.links + 1] = {
          source = link.source, key = link.param, name = names[link.param], depth = link.depth
        }
      end
    end
    for _, b in ipairs(s.branches) do
      for _, n in ipairs(b.nodes) do
        if n.split then
          walk(n.split)
        end
      end
    end
  end
  local chain = api.chain_get(owner())
  if chain then
    walk(chain.root)
  end
  for _, lane in ipairs(api.lane_list(d.part)) do
    if lane.target == "param" and lane.device == id then
      out.lanes[#out.lanes + 1] = {
        key = lane.param, name = names[lane.param], enabled = lane.enabled, points = api.lane_points(lane.id)
      }
    end
  end
  return out
end

--- The key of the parameter of the device `id` with the key `key`, else
--- with the name `name` (in any case), or nil.
local function same_param(id: integer, key: string, name: string): string
  local by_name: string
  for _, p in ipairs(api.device_get(id).param_info or {}) do
    if p.key == key then
      return p.key
    end
    if name and not by_name and p.name:lower() == name:lower() then
      by_name = p.key
    end
  end
  return by_name
end

--- Give the device `id` the links and the lanes of `kept` on its
--- parameters with the same key or name. Gives what it kept, in words, or
--- nil when it kept nothing.
local function keep_on(id: integer, kept: Kept): string
  local links, lanes = 0, 0
  for _, link in ipairs(kept.links) do
    local key = same_param(id, link.key, link.name)
    if key and pcall(api.chain_link, owner(), link.source, id, key, link.depth) then
      links = links + 1
    end
  end
  local part = api.device_get(id).part
  for _, lane in ipairs(kept.lanes) do
    local key = same_param(id, lane.key, lane.name)
    if key then
      api.lane_add(part, {target = "param", device = id, param = key, enabled = lane.enabled, points = lane.points})
      lanes = lanes + 1
    end
  end
  local words: {string} = {}
  if links > 0 then
    words[#words + 1] = count_of(links, "link", "links")
  end
  if lanes > 0 then
    words[#words + 1] = count_of(lanes, "lane", "lanes")
  end
  return #words > 0 and ("kept " .. table.concat(words, " and ")) or nil
end

--- Start insert mode with the caret at `caret`.
local function start_insert(caret: devices.Caret)
  made, typed_count = {}, nil
  paw.keymap.set_mode("i")
  view.wire_caret = caret
end

--- The place of the caret in the chain.
local function caret_place(): types.ChainPlace
  return place_at(view.wire_caret.branch, view.wire_caret.at)
end

--- Note a node that insert mode made, and move the caret past it, or into
--- the first branch of a container.
local function inserted(id: integer, split: boolean)
  made[#made + 1] = {id = id, split = split, caret = {branch = view.wire_caret.branch, at = view.wire_caret.at}}
  local s = split and split_now(id)
  if s then
    view.wire_caret = {branch = s.branches[1].id, at = 0}
  else
    view.wire_caret = {branch = view.wire_caret.branch, at = view.wire_caret.at + 1}
  end
  view.cursor = id
end

--- Open the device picker; the device chosen goes at `place`.
--- The place goes when the picker closes with no choice, so that a later
--- add in another view does not go there. Outside insert mode the picker
--- lists the rack templates and the presets too (paw/views/devices_racks.tl).
local function pick_at(place: types.ChainPlace, insert: boolean, kept?: Kept)
  adding = {part = view:part_id(), place = place, insert = insert, kept = kept}
  local source = paw.pick.sources:get("devices") as contracts.PickSource<contracts.PickInfo>
  local function extra(item: contracts.PickInfo): racks.Extra
    return item and racks.is_extra(item) and item as racks.Extra or nil
  end
  local function choose_extra(item: racks.Extra, linked: boolean)
    if item.template then
      adding = nil
    end
    racks.choose(item, place, linked)
    adding = nil
  end
  local actions: {string: function(
    item: contracts.PickInfo, query: string
  ) | contracts.PickAction<contracts.PickInfo>} = {}
  for key, action in pairs(source.actions or {}) do
    local fn = action is contracts.PickAction<contracts.PickInfo> and action.fn
      or action as function(item: contracts.PickInfo, query: string)
    local wrapped = function(item: contracts.PickInfo, query: string) fn(not extra(item) and item or nil, query) end
    if action is contracts.PickAction<contracts.PickInfo> then
      actions[key] = {desc = action.desc, keep = action.keep, refresh = action.refresh, fn = wrapped}
    else
      actions[key] = wrapped
    end
  end
  actions["<C-l>"] = {
    desc = "linked",
    fn = function(item: contracts.PickInfo)
      local e = extra(item)
      if e then
        choose_extra(e, true)
      else
        paw.notify("only a rack template links: Enter adds the device", "warn")
      end
    end,
  }
  local spec: contracts.PickSource<contracts.PickInfo> = setmetatable(
    {
      width = not insert and 118 or nil,
      items = function(): {contracts.PickInfo}
        local list = source.items as function(): {contracts.PickInfo}
        local out = list()
        if not insert then
          for _, item in ipairs(racks.extras()) do
            out[#out + 1] = item
          end
        end
        return out
      end,
      format = function(item: contracts.PickInfo): string
        local e = extra(item)
        return e and racks.format(e) or source.format(item)
      end,
      rank = function(item: contracts.PickInfo, query: string, line: string): number
        local e = extra(item)
        if e then
          return racks.rank(e, query, line)
        end
        return source.rank(item, query, line)
      end,
      preview = function(item: contracts.PickInfo, width: integer, height: integer): {string | contracts.PageLine}
        local e = extra(item)
        return e and racks.preview(e, width) or source.preview(item, width, height)
      end,
      audition = function(item: contracts.PickInfo): string | contracts.Hearing<contracts.PickInfo>
        if extra(item) then
          return "a rack or a preset is heard once it is added"
        end
        return source.audition(item)
      end,
      actions = actions,
      on_choose = function(item: contracts.PickInfo)
        local e = extra(item)
        if e then
          return choose_extra(e, false)
        end
        kept_words = nil
        source.on_choose(item)
        if kept_words then
          paw.notify(tostring(paw.ui.message and paw.ui.message.text or "") .. "; " .. kept_words)
          kept_words = nil
        end
      end,
      on_cancel = function()
        adding = nil
        if source.on_cancel then
          source.on_cancel()
        end
      end,
    } as contracts.PickSource<contracts.PickInfo>,
    {__index = source} as metatable<contracts.PickSource<contracts.PickInfo>>
  )
  paw.pick(spec)
end

-- The device that the picker added goes to the place chosen, in the same
-- step as the add.
events.on(
  events.event("device.added_by_hand") as events.Event<{string: integer}>,
  function(e: {string: integer})
    local want = adding
    adding = nil
    if not (want and e.id and api.device_get(e.id).part == want.part) then
      return
    end
    put(e.id, want.place)
    if want.kept then
      kept_words = keep_on(e.id, want.kept)
    end
    if want.insert and view.wire_caret then
      inserted(e.id, false)
    end
  end
)

--- The kinds of split of the letters of `gs` and `cs`.
local SPLIT_LETTERS: {string: string} = {
  r = "chain", l = "layer", b = "band", m = "ms", s = "lr", k = "key", v = "vel", x = "select"
}

operator(
  "c",
  function(reg: Region, ctx: KeyContext)
    if surround(ctx) then
      return
    end
    local ids = targets(reg)
    -- `cc` on one node: a preset, or a name.
    if ctx.keys == "cc" and #ids == 1 then
      local place = view:places()[ids[1]]
      if place.device then
        paw.cmd("preset")
        return
      end
      local now = place.chain_split and place.chain_split.name or place.node.name
      paw.ui.input(
        {prompt = "Name: ", text = now},
        function(text: string)
          if text ~= "" then
            try(function() paw.chain.set(owner(), ids[1], {name = text}) end)
          end
        end
      )
      return
    end
    if #ids == 0 then
      return paw.notify("nothing here to change", "warn")
    end
    local first = view:places()[ids[1]]
    local caret = caret_of(first)
    local kept = #ids == 1 and first.device and kept_of(ids[1]) or nil
    -- A branch keeps its head: what goes is its nodes.
    if is_branch(first) and #ids == 1 then
      ids = {}
      for _, node in ipairs(view:items_of(first.node.id)) do
        ids[#ids + 1] = node.id
      end
      if #ids > 0 then
        cut(ids, ctx, "changed")
      end
    else
      cut(ids, ctx, "changed")
    end
    start_insert(caret)
    pick_at(caret_place(), true, kept)
  end,
  "Change: cut, then insert at its place from the picker; cc a preset or a name. A device keeps the links and lanes of its parameters"
)

--- Move the nodes `ids` (in a row of one branch) `n` places later in the
--- signal, earlier when `n` is negative. At the end of a branch they go out
--- of the split. Says what it did.
local function shift(ids: {integer}, n: integer)
  if #ids == 0 then
    return
  end
  local places = view:places()
  if is_branch(places[ids[1]]) then
    return paw.notify("`<A-j>` `<A-k>` move a node to another branch; `>` `<` move nodes along the signal", "warn")
  end
  local moved = 0
  for _ = 1, math.abs(n) do
    local place = view:places()[ids[1]]
    local list = view:siblings(place)
    local first, last = 0, 0
    for i, id in ipairs(list) do
      if id == ids[1] then
        first = i
      end
      if id == ids[#ids] then
        last = i
      end
    end
    local ok = try(
      function()
        if n > 0 and list[last + 1] then
          put(list[last + 1], {before = ids[1]})
        elseif n < 0 and first > 1 then
          put(list[first - 1], {after = ids[#ids]})
        elseif place.split then
          -- Out of the split, after it or before it.
          for k = 1, #ids do
            local id = n > 0 and ids[#ids - k + 1] or ids[k]
            put(id, n > 0 and {after = place.split} or {before = place.split})
          end
        else
          error((n > 0 and "the end" or "the start") .. " of the chain", 0)
        end
      end
    )
    if not ok then
      break
    end
    moved = moved + 1
  end
  if moved > 0 then
    paw.notify(string.format("moved %s %s", what(ids), n > 0 and "later" or "earlier"))
  end
end

--- What `>` and `<` move: the node alone when the key is doubled (`3>>`
--- moves it three places), else what the region names.
local function shifted(reg: Region): {integer}
  if reg.kind == "line" and reg.made == nil then
    local place = view:node()
    return place and {place.node.id} or {}
  end
  return targets(reg)
end

operator(
  ">",
  function(reg: Region, ctx: KeyContext) shift(shifted(reg), ctx.op_count or 1) end,
  "Move nodes later in the signal",
  {count = "operator"}
)
operator(
  "<lt>",
  function(reg: Region, ctx: KeyContext) shift(shifted(reg), -(ctx.op_count or 1)) end,
  "Move nodes earlier in the signal",
  {count = "operator"}
)

--- Every device in `ids` and inside their containers. A branch adds none: it mutes as a whole.
local function devices_in(ids: {integer}): {integer}
  local out: {integer} = {}
  local function walk(nodes: {layout.Node})
    for _, node in ipairs(nodes) do
      if node.kind == "device" then
        out[#out + 1] = node.id
      else
        for _, b in ipairs(node.branches) do
          walk(b.items)
        end
      end
    end
  end
  for _, id in ipairs(ids) do
    local place = view:places()[id]
    if place and not is_branch(place) then
      walk({place.node})
    end
  end
  return out
end

view.bypass_nodes = function(_: devices.Devices, ids: {integer})
  local all = devices_in(ids)
  if #all == 0 and #ids == 0 then
    paw.notify("nothing here to bypass", "warn")
    return
  end
  local branches: {integer} = {}
  for _, id in ipairs(ids) do
    if is_branch(view:places()[id]) then
      branches[#branches + 1] = id
    end
  end
  local any_on = false
  for _, id in ipairs(all) do
    any_on = any_on or not api.device_get(id).bypass
  end
  for _, id in ipairs(branches) do
    any_on = any_on or not paw.chain.find(api.chain_get(owner()), id).branch.mute
  end
  for _, id in ipairs(branches) do
    api.chain_set(owner(), id, {mute = any_on})
  end
  for _, id in ipairs(all) do
    api.device_set(id, {bypass = any_on})
  end
  paw.notify((any_on and "bypassed " or "playing again: ") .. what(ids))
end

operator(
  "gc",
  function(reg: Region) view:bypass_nodes(targets(reg)) end,
  "Bypass nodes, or mute branches; again lets them play",
  {role = "mute"}
)

--- The meters of the chain of the window's part, or nil.
local function meters_now(): types.ChainMeters
  local ok, meters = pcall(paw.chain.meters, owner()) as (boolean, types.ChainMeters)
  return ok and meters or nil
end

--- Splits whose branches each hear all of the split's input.
local WHOLE_INPUT: {string: boolean} = {chain = true, layer = true}

--- The loudness of what goes into the node at `place`: the node before it
--- in its branch, the input of the chain, or the input of a split whose
--- branches each hear all of it. Nil when no meter tells it.
local function loudness_into(meters: types.ChainMeters, place: Place): number
  local before = view:siblings(place)[(place.index or 1) - 1]
  if before then
    return meters.loudness[before]
  elseif not place.branch then
    return meters.loudness_in
  end
  local split = view:places()[place.split]
  if split and split.chain_split and WHOLE_INPUT[split.chain_split.kind] then
    return loudness_into(meters, split)
  end
  return nil
end

operator(
  "=",
  function(reg: Region)
    local meters = meters_now()
    if meters and meters.loudness_seconds <= 0 then
      meters = nil
    end
    local done = 0
    local skipped: {string} = {}
    for _, id in ipairs(devices_in(targets(reg))) do
      local into = meters and loudness_into(meters, view:places()[id])
      local db = meters and ab.gain_to_match(into, meters.loudness[id])
      if db then
        local d = api.device_get(id)
        api.device_set_param(id, "fx_gain", util.clamp((d.params.fx_gain or 0) + db, -60, 24))
        done = done + 1
      else
        local why = (into and into > ab.SILENCE) and "no output measured" or "no input measured"
        skipped[#skipped + 1] = name_of(id) .. " (" .. why .. ")"
      end
    end
    if done == 0 then
      return paw.notify("play the song first: `=` sets the output gain from the last 3 seconds that played", "warn")
    end
    local heard = meters.loudness_seconds
    local over = heard < 2.99 and string.format(" over the %.1f s that played since the window opened", heard) or ""
    local rest = #skipped > 0 and ("; skipped " .. table.concat(skipped, ", ")) or ""
    paw.notify("matched the loudness of " .. count_of(done, "device", "devices") .. over .. rest)
  end,
  "Match the output gain of devices to the loudness of their input over the last 3 seconds"
)

--- Ask for the letter of a kind of split (and a count of branches before
--- it), then call `fn` with the kind and the count.
local function ask_kind(fn: function(kind: string, branches: integer))
  local digits = ""
  paw.notify("kind of split: r rack, l layer, b band, m mid/side, s left/right, k key, v velocity, x select, o outs")
  local held: GrabModule.Grab
  held = paw.ui.grab(
    function(key: string)
      if key:match("^%d$") then
        digits = digits .. key
        return
      end
      held:release()
      local kind = SPLIT_LETTERS[key]
      if not kind then
        if key ~= "<Esc>" then
          paw.notify("`" .. key .. "` names no kind of split", "warn")
        end
        return
      end
      fn(kind, math.tointeger(tonumber(digits)))
    end
  )
end

--- The node or split that holds `id` at once, nil at the top level.
local function holder_of(id: integer): integer
  local place = view:places()[id]
  if not place then
    return nil
  end
  return place.branch ~= id and place.branch or place.split
end

--- How many runs of nodes that follow each other in one branch the
--- nodes `ids` make, with each node inside another of them left out.
local function pieces(ids: {integer}): integer
  local set: {integer: boolean} = {}
  for _, id in ipairs(ids) do
    set[id] = true
  end
  local places = view:places()
  local runs: {string: {integer}} = {}
  local count = 0
  for _, id in ipairs(ids) do
    local outer = holder_of(id)
    while outer and not set[outer] do
      outer = holder_of(outer)
    end
    local place = places[id]
    if not outer and place then
      local key = place.branch == id and "s" .. tostring(place.split) or "b" .. tostring(place.branch)
      runs[key] = runs[key] or {}
      table.insert(runs[key], place.index or 0)
    end
  end
  for _, list in pairs(runs) do
    table.sort(list)
    count = count + 1
    for i = 2, #list do
      if list[i] ~= list[i - 1] + 1 then
        count = count + 1
      end
    end
  end
  return count
end

--- Wrap `ids` in a split of `kind`; a rack asks for its name.
local function wrap(ids: {integer}, kind: string, branches: integer)
  local function make(name: string)
    try(
      function()
        local done = paw.chain.wrap(owner(), ids, kind, {branches = branches, name = name})
        view.cursor = done.id
      end
    )
  end
  if kind == "chain" then
    return paw.ui.input({prompt = "Rack name: ", text = "Rack"}, make)
  end
  make(nil)
end

operator(
  "gs",
  function(reg: Region)
    local ids = targets(reg)
    if #ids == 0 then
      return paw.notify("nothing here to wrap", "warn")
    end
    local n = pieces(ids)
    if n > 1 then
      return paw.notify(
        "gs wraps nodes that follow each other in one branch: the selection has " .. n .. " pieces", "warn"
      )
    end
    ask_kind(function(kind: string, branches: integer) wrap(ids, kind, branches) end)
  end,
  "Wrap nodes in a split: then its letter, r l b m s k v x o"
)

--- The split whose macros and modulators move the devices around the
--- node `id`: the container around it, or the root of the chain at the top
--- level. Nil when the part has no chain yet: an edit makes its root.
local function source_home(id: integer): types.ChainSplit
  local place = view:places()[id]
  local up = place and (place.chain_split and is_branch(place) and place or container_around(id, 1))
  if up then
    return up.chain_split
  end
  local chain = api.chain_get(owner())
  return chain and chain.root
end

--- The macros and the modulators of the split `split`, macros first.
local function sources_of(split: types.ChainSplit): {ChainModule.Source}
  local out: {ChainModule.Source} = {}
  for _, source in ipairs(paw.chain.sources(owner())) do
    if split and source.split.id == split.id then
      out[#out + 1] = source
    end
  end
  return out
end

--- The name of the split `split` in a message.
local function split_name(split: types.ChainSplit): string
  if not split then
    return "the chain"
  end
  return split.name ~= "" and split.name or split.kind
end

--- Let the picker choose one of `sources`, then run `fn` with it; with
--- one source, run `fn` with it at once.
local function choose_source(sources: {ChainModule.Source}, prompt: string, fn: function(source: ChainModule.Source))
  if #sources == 1 then
    return fn(sources[1])
  end
  paw.pick(
    {
      prompt = prompt,
      items = sources,
      format = function(source: ChainModule.Source): string
        return source.kind == "macro" and ("macro " .. source.name) or source.name
      end,
      on_choose = fn,
    } as contracts.PickSource<ChainModule.Source>
  )
end

--- The first parameter of a device that is its own (not the wet mix or
--- the output gain of the host).
local function main_param(id: integer): types.ParamInfo
  for _, p in ipairs(api.device_get(id).param_info or {}) do
    if p.key ~= "fx_wet" and p.key ~= "fx_gain" then
      return p
    end
  end
end

--- Link the source `source` to the main parameter of each device of
--- `all` at 25 %, and say so.
local function link_main(source: integer, all: {integer}, said: string)
  local linked = 0
  for _, id in ipairs(all) do
    local p = main_param(id)
    if p then
      api.chain_link(owner(), source, id, p.key, 0.25)
      linked = linked + 1
    end
  end
  paw.notify(string.format("linked %s to %s at 25 %%", count_of(linked, "device", "devices"), said))
end

operator(
  "gm",
  function(reg: Region)
    local all = devices_in(targets(reg))
    if #all == 0 then
      return paw.notify("no device here to modulate", "warn")
    end
    local home = source_home(all[1])
    local sources = sources_of(home)
    if #sources == 0 then
      local macro = api.chain_macro_add(owner(), home and home.id, "Macro 1")
      return link_main(macro, all, "the macro of " .. split_name(home))
    end
    choose_source(
      sources,
      "Modulate with: ",
      function(source: ChainModule.Source)
        try(
          function()
            link_main(source.id, all, source.kind == "macro" and ("the macro " .. source.name) or source.name)
          end
        )
      end
    )
  end,
  "Modulate: link a macro or a modulator of the container to the main parameter of each device"
)
operator(
  "gM",
  function(reg: Region)
    local all = devices_in(targets(reg))
    local p = all[1] and main_param(all[1])
    if not p then
      return paw.notify("no device here to make a macro of", "warn")
    end
    local home = source_home(all[1])
    local macro = api.chain_macro_add(owner(), home and home.id, p.name)
    local linked = 0
    for _, id in ipairs(all) do
      for _, other in ipairs(api.device_get(id).param_info or {}) do
        if other.key == p.key then
          api.chain_link(owner(), macro, id, p.key, 1)
          linked = linked + 1
        end
      end
    end
    paw.notify(string.format("made the macro %s of %s", p.name, count_of(linked, "device", "devices")))
  end,
  "Make the main parameter of the devices a macro of their container"
)
operator(
  "zf",
  function(reg: Region)
    local folded = 0
    for _, id in ipairs(targets(reg)) do
      if view:places()[id].chain_split then
        view.open[id], folded = false, folded + 1
      end
    end
    paw.notify(
      folded == 0 and "no split or rack there to fold" or ("folded " .. count_of(folded, "container", "containers"))
    )
  end,
  "Fold the containers that a motion covers",
  {repeatable = false}
)
operator(
  "zn",
  function(reg: Region, ctx: KeyContext)
    local home: Place
    if ctx.keys == "znn" then
      home = container()
    else
      for _, id in ipairs(targets(reg)) do
        home = home or (view:places()[id].chain_split and view:places()[id])
      end
    end
    if not home then
      return paw.notify("no split or rack there to enter", "warn")
    end
    enter(home.node.id)
  end,
  "Enter a split or rack: the window shows only its inside",
  {repeatable = false}
)

-- Normal-mode keys ----------------------------------------------------------------

--- The node under the cursor, or nil with a message.
local function here(): Place
  local place = view:node()
  if not place then
    paw.notify("no devices: `a` adds one", "warn")
  end
  return place
end

map(
  "<CR>",
  function()
    if here() then
      paw.ui.focus("inspector")
    end
  end,
  "Go to the inspector of the node: its window, or a float on a short screen"
)
map(
  "<CR>",
  function()
    local sel = selection.get()
    local ids = sel and view:chosen(sel) or {}
    if sel and sel.family == "objects" then
      view.cursor = sel.members[sel.primary].ref.id
    end
    local members: {integer} = {}
    for _, id in ipairs(ids) do
      local place = view:places()[id]
      if place and place.device then
        members[#members + 1] = place.device.id
      end
    end
    (paw.ui.views:get("inspector") as Inspector).carry(members)
    paw.ui.focus("inspector")
    if #members > 1 then
      paw.notify("the value keys of the inspector change " .. #members .. " devices")
    end
  end,
  "Go to the inspector of the primary member: its value keys change each device of the set",
  {mode = "x"}
)
map(
  "<localleader>i",
  function() (paw.ui.views:get("inspector") as Inspector).float_full() end,
  "Show the inspector over all of the screen"
)
map("<localleader>p", function() paw.cmd("devices.pin") end, "Pin the view to its part, or follow the cursor again")
map("s", function() paw.cmd("part.solo") end, "Solo the part")
map("M", function() paw.cmd("part.mute") end, "Mute the part")
map(
  "x",
  function(ctx: KeyContext)
    local place = here()
    if place then
      cut({place.node.id}, ctx, "cut")
    end
  end,
  "Cut the node into a register"
)
map(
  "~",
  function()
    local place = here()
    if not place then
      return
    end
    local all = devices_in({place.node.id})
    local on = false
    for _, id in ipairs(all) do
      on = on or not api.device_get(id).bypass
    end
    for _, id in ipairs(all) do
      api.device_set(id, {bypass = on})
    end
    paw.notify((on and "bypassed " or "playing again: ") .. place.node.name)
  end,
  "Bypass the node, or let it play"
)

--- Paste the register of `ctx` beside the cursor: after or before it in
--- series, or (`branch`) as a new branch below or above.
local function paste(before: boolean, branch: boolean): function(ctx: KeyContext)
  return function(ctx: KeyContext)
    local copies = copies_in(paw.keymap.getreg(ctx.register))
    if not copies then
      return paw.notify("no node in the register: `yy` or `dd` on one first", "warn")
    end
    local place = view:node()
    local at: types.ChainPlace
    try(
      function()
        if branch and place then
          local new = (place.split and not (view:places()[place.split].node.kind == "rack")) and place or nil
          local split = new and new.split
          if not split then
            -- Out of a split: the node goes into branch 1 of a new layer.
            split = paw.chain.wrap(owner(), {place.node.id}, "layer", {branches = 1}).id
          end
          local index: integer
          for i, b in ipairs(split_now(split).branches) do
            if b.id == (place.branch or -1) then
              index = before and i or i + 1
            end
          end
          local id = api.chain_branch_add(owner(), split, {index = index or (before and 1 or nil)})
          at = {branch = id, index = 1}
        elseif place and is_branch(place) then
          at = {branch = place.node.id, index = 1}
        elseif place then
          at = before and {before = place.node.id} or {after = place.node.id}
        end
        local ids: {integer} = {}
        for _ = 1, ctx.count or 1 do
          for _, id in ipairs(paste_list(copies, at)) do
            ids[#ids + 1] = id
            at = {after = id}
          end
        end
        view.cursor = ids[1]
        paw.notify("pasted " .. what(ids))
      end
    )
  end
end
map("p", paste(false, false), "Paste the register after the node")
map("P", paste(true, false), "Paste the register before the node")
map("gp", paste(false, true), "Paste the register as a new branch below")
map("gP", paste(true, true), "Paste the register as a new branch above")

map(
  "a",
  function()
    local place = view:node()
    local at = place and (is_branch(place) and {branch = place.node.id, index = 1} or {after = place.node.id})
    if not view:part_id() then
      return paw.notify("no part here", "warn")
    end
    pick_at(at, false)
  end,
  "Add a device after the node, from the picker"
)
map(
  "i",
  function()
    if not view:part_id() then
      return paw.notify("no part here", "warn")
    end
    local place = view:node()
    start_insert(place and caret_of(place) or {at = #view:items_of(nil)})
  end,
  "Insert nodes before the node"
)

--- Add a branch beside the cursor's (below, or above with `above`) and
--- start insert mode in it. Out of a split, the node goes into branch 1 of
--- a new layer first.
local function open_branch(above: boolean): function()
  return function()
    local place = here()
    if not place then
      return
    end
    try(
      function()
        local places = view:places()
        local in_split = place.split and places[place.split].node.kind == "split"
        local split = place.chain_split and place.node.kind == "split" and place.node.id or (in_split and place.split)
        local index: integer
        if not split then
          split = paw.chain.wrap(owner(), {place.node.id}, "layer", {branches = 1}).id
          index = above and 1 or 2
        elseif split == place.split then
          for i, b in ipairs(split_now(split).branches) do
            if b.id == place.branch then
              index = above and i or i + 1
            end
          end
        else
          index = above and 1 or nil
        end
        local id = api.chain_branch_add(owner(), split, {index = index})
        paw.notify("added a branch to " .. name_of(split))
        view.cursor = id
        start_insert({branch = id, at = 0})
      end
    )
  end
end
map("o", open_branch(false), "Add a branch below, and insert in it")
map("O", open_branch(true), "Add a branch above, and insert in it")

--- `ds`: unwrap the split around the cursor. The branch of the cursor
--- stays; the others go into the register.
local function unwrap_here(register: string)
  local place = here()
  local up = place and (is_branch(place) and view:places()[place.split] or container_around(place.node.id, 1))
  if not up then
    return paw.notify("no split around the cursor", "warn")
  end
  local keep = is_branch(place) and place.node.id or place.branch
  while keep and view:places()[keep].split ~= up.node.id do
    keep = view:places()[view:places()[keep].split].branch
  end
  local others: {integer} = {}
  for _, b in ipairs(up.node.branches) do
    if b.id ~= keep then
      others[#others + 1] = b.id
    end
  end
  if #others > 0 then
    paw.keymap.setreg(taken(others), register)
  end
  try(function() paw.chain.unwrap(owner(), up.node.id, keep) end)
end

--- `cs{kind}`: change the kind of the split under or around the cursor.
local function change_kind()
  local place = container()
  if not place then
    return paw.notify("no split here", "warn")
  end
  ask_kind(function(kind: string) try(function() paw.chain.set(owner(), place.node.id, {kind = kind}) end) end)
end

-- `s` after `d` or `c` is the split around the cursor, as vim-surround
-- has it. It is a key of the mode after an operator, so that `d` and `c`
-- start that mode at once and the status line says PENDING.
paw.keymap.set(
  "s",
  function(ctx: KeyContext)
    local op = paw.keymap.motion_for
    if op and op.lhs == "d" then
      unwrap_here(ctx.register)
    elseif op and op.lhs == "c" then
      change_kind()
    else
      paw.notify("`s` follows `d` (unwrap) or `c` (change the kind of the split)", "warn")
    end
  end,
  {mode = "o", view = "devices", desc = "ds unwraps the split around the cursor; cs{kind} changes its kind"}
)

--- Move the node under the cursor to the branch `n` below (above when
--- negative), at the same place.
local function to_branch(n: integer): function()
  return function()
    local place = here()
    local up = place and place.split and view:places()[place.split]
    if not up or is_branch(place) or up.node.kind ~= "split" then
      return paw.notify("the node is in no split with other branches", "warn")
    end
    local branches = up.node.branches
    local at = 1
    for i, b in ipairs(branches) do
      if b.id == place.branch then
        at = i
      end
    end
    local to = branches[at + n]
    if not to then
      return paw.notify(n > 0 and "the last branch" or "the first branch", "warn")
    end
    try(function() paw.chain.move(owner(), place.node.id, {branch = to.id, index = place.index}) end)
  end
end
map("<A-j>", to_branch(1), "Move the node to the branch below")
map("<A-k>", to_branch(-1), "Move the node to the branch above")

-- Value keys ----------------------------------------------------------------------

--- Change the main value (`main`) or the second value of the node `id` by
--- `steps` steps. Gives the words of the change.
local function nudge(id: integer, main: boolean, steps: integer): string
  local place = view:places()[id]
  if place.device then
    local key = main and "fx_wet" or "fx_gain"
    local now = api.device_get(id).params[key] or (main and 100 or 0)
    local value = main and util.clamp(now + 5 * steps, 0, 100) or util.clamp(now + steps, -60, 24)
    api.device_set_param(id, key, value)
    return string.format(main and "%s mix %d %%" or "%s out %.1f dB", place.node.name, math.floor(value + 0.5))
  elseif is_branch(place) then
    local b = paw.chain.find(api.chain_get(owner()), id).branch
    if main then
      api.chain_set(owner(), id, {gain = (b.gain or 0) + steps})
      return string.format("%s %.1f dB", place.node.name, (b.gain or 0) + steps)
    end
    local pan = util.clamp((b.pan or 0) + 0.1 * steps, -1, 1)
    api.chain_set(owner(), id, {pan = pan})
    return string.format("%s pan %.1f", place.node.name, pan)
  end
  local s = place.chain_split
  if main then
    local mix = util.clamp((s.mix or 1) + 0.05 * steps, 0, 1)
    api.chain_set(owner(), id, {mix = mix})
    return string.format("%s mix %d %%", place.node.name, math.floor(mix * 100 + 0.5))
  end
  api.chain_set(owner(), id, {gain = (s.gain or 0) + steps})
  return string.format("%s %.1f dB", place.node.name, (s.gain or 0) + steps)
end

--- A value key: on the node, or on each node of the selection.
local function value_key(main: boolean, sign: integer): function(ctx: KeyContext)
  return function(ctx: KeyContext)
    local sel = paw.keymap.mode == "x" and selection.get()
    local ids = sel and view:chosen(sel) or {view:node() and view:node().node.id}
    if sel then
      paw.keymap.set_mode("n")
    end
    local said: string
    for _, id in ipairs(ids) do
      said = nudge(id, main, sign * (ctx.count or 1))
    end
    if said then
      paw.notify(#ids == 1 and said or (what(ids) .. ": " .. said))
    end
  end
end

for _, key in ipairs(
  {
    {"+", true, 1, "main+"},
    {"<C-a>", true, 1, "main+"},
    {"-", true, -1, "main-"},
    {"<C-x>", true, -1, "main-"},
    {"}", false, 1, "second+"},
    {"{", false, -1, "second-"},
  }
) do
  local lhs, main, sign, role = key[1] as string, key[2] as boolean, key[3] as integer, key[4] as string
  local desc = main and "The main value: the wet mix of a device, the gain of a branch, the mix of a split"
    or "The second value: the output gain of a device, the pan of a branch, the gain of a split"
  map(lhs, value_key(main, sign), desc, {role = role, mode = {"n", "x"}, nowait = not main or nil})
end

--- The ids of the selected branches when they are two or more of one
--- split, in the order of the split, and the split; else nil.
local function selected_branches(sel: contracts.Selection): {integer}, integer
  local split: integer
  local chosen: {integer: boolean} = {}
  for _, id in ipairs(view:chosen(sel)) do
    local place = view:places()[id]
    if not is_branch(place) or (split and place.split ~= split) then
      return nil
    end
    split, chosen[id] = place.split, true
  end
  local s = split and split_now(split)
  if not s then
    return nil
  end
  local out: {integer} = {}
  for _, b in ipairs(s.branches) do
    if chosen[b.id] then
      out[#out + 1] = b.id
    end
  end
  return #out >= 2 and out or nil, split
end

--- Put the nodes of the branches `ids` of `split` in series in the first
--- of them, and remove the others.
local function join_branches(split: integer, ids: {integer})
  local into = ids[1]
  for i = 2, #ids do
    for _, b in ipairs(split_now(split).branches) do
      if b.id == ids[i] then
        for _, node in ipairs(b.nodes) do
          api.chain_move(owner(), node.split and node.split.id or node.device, {branch = into})
        end
      end
    end
    api.chain_remove(owner(), ids[i])
  end
end

map(
  "J",
  function()
    local sel = selection.get()
    paw.keymap.set_mode("n")
    local ids, split = selected_branches(sel)
    if not ids then
      return paw.notify("`J` joins two or more branches of one split: select them with `V`", "warn")
    end
    if try(function() join_branches(split, ids) end) then
      view.cursor = ids[1]
      paw.notify("joined " .. #ids .. " branches into one series")
    end
  end,
  "Join the selected branches of a split into one series",
  {mode = "x"}
)

-- States that change what you hear ---------------------------------------------------

--- The branch of the cursor: its own on a head, else the one that holds it.
local function cursor_branch(): Place
  local place = view:node()
  if not place then
    return nil
  end
  if is_branch(place) then
    return place
  end
  return place.branch and view:places()[place.branch]
end

--- Solo the branch `b` alone in its split, or (`off`) no branch.
local function solo(b: Place, off: boolean)
  local up = view:places()[b.split]
  for _, other in ipairs(up.node.branches) do
    api.chain_set(owner(), other.id, {solo = (not off) and other.id == b.node.id})
  end
end

--- The parts whose solo follows the cursor (`\S`).
local follows: {integer: boolean} = {}

--- The undo group of the solo that follows the cursor, and its part:
--- `\S` and the moves of its solo are one undo step. The kernel closes the
--- group at a step of another edit, and the next move opens a new one. One
--- group is open at a time, so `\S` on another part closes it first.
local follow_group: integer
local follow_part: integer

local function close_follow_group()
  if follow_group then
    api.undo_group_close(follow_group)
  end
  follow_group, follow_part = nil, nil
end

--- While another tool has a group open, the moves make steps of their own.
local function open_follow_group(part: integer)
  close_follow_group()
  local ok, id = pcall(api.undo_group_open) as (boolean, integer)
  if ok then
    follow_group, follow_part = id, part
  end
end

local function join_follow_group(part: integer)
  if not (follow_part == part and api.undo_group_join(follow_group)) then
    open_follow_group(part)
  end
end

map(
  "<localleader>s",
  function()
    local b = cursor_branch()
    if not b or view:places()[b.split].node.kind == "rack" then
      return paw.notify("the cursor is in no branch of a split", "warn")
    end
    local on = paw.chain.find(api.chain_get(owner()), b.node.id).branch.solo
    solo(b, on)
    paw.notify(on and "no branch solo" or ("solo " .. b.node.name))
  end,
  "Solo the branch alone; again: no solo"
)
map(
  "<localleader>S",
  function()
    local part = view:part_id()
    follows[part] = not follows[part] or nil
    if follows[part] then
      open_follow_group(part)
    elseif follow_part == part then
      close_follow_group()
    end
    local b = cursor_branch()
    if follows[part] and b and view:places()[b.split].node.kind ~= "rack" then
      solo(b, false)
    end
    paw.notify(follows[part] and "the solo follows the cursor: `j` `k` compare the branches" or "the solo stays")
  end,
  "The solo follows the cursor across the branches; again: it stays"
)

--- The solo that follows the cursor moves when the cursor goes to another branch.
local go = view.go
view.go = function(self: devices.Devices, id: integer)
  local before = cursor_branch()
  go(self, id)
  local b = cursor_branch()
  local part = view:part_id()
  if follows[part] and b and b ~= before and view:places()[b.split].node.kind ~= "rack" then
    join_follow_group(part)
    solo(b, false)
  end
end

--- A hidden view moves no solo: its group closes.
local on_hide = view.on_hide
view.on_hide = function(self: devices.Devices) close_follow_group(); on_hide(self) end

view.chips_of = function(part: integer): {string}
  local out: {string} = {}
  if part and follows[part] then
    out[#out + 1] = "SOLO follows"
  end
  for _, word in ipairs(part and ab.chips(part) or {}) do
    out[#out + 1] = word
  end
  return out
end

-- Insert mode keys ---------------------------------------------------------------

local kinds = paw.insert.view_kinds("devices")

--- Ask for the name of the rack `id` on the command line, with `first`
--- in it. `Enter` keeps the name typed, or `first` when the line is
--- empty, and `Esc` keeps `first`. The prompt keeps the insert, its caret
--- and its one undo step. It says what it inserted once, when it closes.
local function ask_rack_name(id: integer, first: string)
  local function said()
    paw.notify("inserted " .. name_of(id))
  end
  paw.ui.input(
    {
      prompt = "Rack name: ",
      text = first,
      on_key = function(key: string, text: string): boolean | string
        if key == "<Esc>" or key == "<C-c>" or (key == "<BS>" and text == "") then
          said()
        end
        return nil
      end,
    },
    function(text: string)
      if text ~= "" and text ~= first then
        try(function() api.chain_set(owner(), id, {name = text}) end)
      end
      said()
    end
  )
end

--- What the key `key` inserts at the caret, as many as the count (for a
--- split: the count of its branches).
local function press(key: string)
  local spec = kinds:get(key)
  local count = typed_count
  typed_count = nil
  if not (spec and view.wire_caret) then
    return paw.notify("`" .. key .. "` inserts nothing: `K` lists the keys", "warn")
  end
  try(
    function()
      if spec.split then
        local name = spec.split == "chain" and ("Rack " .. (#made + 1)) or nil
        local id = add_split(spec.split, caret_place(), {branches = count, name = name})
        inserted(id, true)
        if name then
          return ask_rack_name(id, name)
        end
        paw.notify("inserted " .. name_of(id))
        return
      end
      for _ = 1, count or 1 do
        local id = add_device(spec.device, caret_place())
        if spec.preset then
          api.device_load(id, {name = spec.preset})
        end
        inserted(id, false)
      end
      paw.notify("inserted " .. (count and count > 1 and (count .. " × ") or "") .. name_of(view.cursor))
    end
  )
end

-- The mapping made for each key from its kind, to know which are this
-- module's: those it takes away when the key goes.
local mapped: {string: Kind} = {}

--- Map each key of `paw.opt.graph_insertkeys` in insert mode, and take
--- away the mappings of keys that are no longer there.
local function sync()
  local active: {string: boolean} = {}
  for i, key in ipairs((paw.opt.graph_insertkeys or {}) as {string}) do
    local spec = kinds:get(key)
    if spec then
      active[key] = true
      if mapped[key] ~= spec then
        paw.keymap.set(key, function() press(key) end, {mode = "i", view = "devices", desc = spec.desc, order = i})
        mapped[key] = spec
      end
    end
  end
  for key in pairs(mapped) do
    if not active[key] then
      paw.keymap.del(key, {mode = "i", view = "devices"})
      mapped[key] = nil
    end
  end
end
paw.insert.on_view.devices = sync
local options = require("paw.options")
events.on(
  options.changed,
  function(e: options.Changed)
    if e.name == "graph_insertkeys" then
      sync()
    end
  end,
  {names = {"graph_insertkeys"}}
)

for _, entry in ipairs(
  {
    {"c", "compressor", "A compressor"},
    {"e", "eq", "An EQ"},
    {"s", "saturation", "A saturation"},
    {"g", "gate", "A gate"},
    {"l", "limiter", "A limiter"},
    {"d", "delay", "A delay"},
    {"r", "reverb", "A reverb"},
    {"u", "utility", "A utility"},
    {"m", "meter", "A meter"},
  }
) do
  paw.insert.add(entry[1], {view = "devices", device = entry[2], desc = entry[3], order = 10})
end
for _, entry in ipairs(
  {
    {"R", "chain", "A rack"},
    {"L", "layer", "A layer split; a count gives its branches"},
    {"B", "band", "A band split; a count gives its bands"},
    {"M", "ms", "A mid/side split"},
    {"S", "lr", "A left/right split"},
  }
) do
  paw.insert.add(entry[1], {view = "devices", split = entry[2], desc = entry[3], order = 20})
end
sync()

local function imap(lhs: string, fn: function(ctx: KeyContext), desc: string, opts?: KeymapModule.MapOptions)
  local o: KeymapModule.MapOptions = opts or {}
  o.mode, o.view, o.desc, o.hint = "i", "devices", desc, false
  paw.keymap.set(lhs, fn, o)
end

for d = 0, 9 do
  imap(
    tostring(d),
    function()
      if d > 0 or typed_count then
        typed_count = (typed_count or 0) * 10 + d
      end
    end,
    "A count: as many as it says, or the branches of a split"
  )
end

--- Move the caret `n` nodes along its branch; past the end of a branch it
--- goes out of the split.
local function caret_along(n: integer): function()
  return function()
    local c = view.wire_caret
    local items = view:items_of(c.branch)
    local at = c.at + n
    if at >= 0 and at <= #items then
      view.wire_caret = {branch = c.branch, at = at}
    elseif c.branch then
      local split = view:places()[view:places()[c.branch].split]
      view.wire_caret = caret_of(split)
      if n > 0 then
        view.wire_caret.at = view.wire_caret.at + 1
      end
    end
  end
end

--- Move the caret to the branch below (above when negative) in its split.
local function caret_across(n: integer): function()
  return function()
    local c = view.wire_caret
    local place = c.branch and view:places()[c.branch]
    local split = place and view:places()[place.split]
    if not split then
      return
    end
    for i, b in ipairs(split.node.branches) do
      if b.id == c.branch and split.node.branches[i + n] then
        local to = split.node.branches[i + n]
        view.wire_caret = {branch = to.id, at = math.min(c.at, #to.items)}
      end
    end
  end
end

imap("<Right>", caret_along(1), "The caret past the next node")
imap("<Left>", caret_along(-1), "The caret before the node before")
imap("<Down>", caret_across(1), "The caret into the branch below")
imap("<Up>", caret_across(-1), "The caret into the branch above")
for _, key in ipairs({"h", "j", "k"}) do
  imap(
    key,
    function() paw.notify("use the arrow keys to move the caret, or `<Esc>` and move", "warn") end,
    "Not a move here"
  )
end
imap(
  "|",
  function()
    local c = view.wire_caret
    try(
      function()
        local place = c.branch and view:places()[c.branch]
        local split = place and view:places()[place.split]
        if split and split.node.kind == "split" then
          local id = api.chain_branch_add(owner(), split.node.id)
          view.wire_caret = {branch = id, at = 0}
          return paw.notify("added a branch to " .. split.node.name)
        end
        -- Out of a split: what is before the caret goes into a layer.
        local before = view:items_of(c.branch)[c.at]
        if not before then
          return paw.notify("no node before the caret to put in a layer", "warn")
        end
        local id = paw.chain.wrap(owner(), {before.id}, "layer", {branches = 2}).id
        view.wire_caret = {branch = split_now(id).branches[2].id, at = 0}
      end
    )
  end,
  "A new branch in the split around the caret"
)
imap("<Tab>", function() pick_at(caret_place(), true) end, "Choose a device at the caret from the picker")
imap(
  "<C-o>",
  function()
    paw.keymap.insert_once(
      function(resumed: boolean)
        if resumed then
          local place = view:node()
          view.wire_caret = place and caret_of(place) or {at = #view:items_of(nil)}
        end
      end
    )
  end,
  "One command of normal mode, then insert again before the node of the cursor"
)
imap(
  "<C-r>",
  function(ctx: KeyContext)
    local copies = copies_in(paw.keymap.getreg(ctx.char))
    if not copies then
      return paw.notify("no node in the register", "warn")
    end
    try(
      function()
        for _, id in ipairs(paste_list(copies, caret_place())) do
          inserted(id, false)
        end
      end
    )
  end,
  "The nodes of a register, at the caret",
  {char = true}
)
imap(
  "<BS>",
  function()
    local last = table.remove(made)
    if not last then
      return paw.notify("nothing inserted to take back", "warn")
    end
    remove({last.id})
    view.wire_caret = last.caret
    paw.notify("took back the last node")
  end,
  "Take back the node inserted last"
)
imap(
  "<C-u>",
  function()
    local n = #made
    while #made > 0 do
      local last = table.remove(made)
      remove({last.id})
      view.wire_caret = last.caret
    end
    paw.notify("took back " .. count_of(n, "node", "nodes"))
  end,
  "Take back all that this insert added"
)
imap(
  "<CR>",
  function()
    local last = made[#made]
    paw.keymap.set_mode("n")
    if last then
      view:go(last.id)
      paw.ui.focus("inspector")
    end
  end,
  "Go to the inspector of the node inserted last"
)
imap(
  "K",
  function()
    local lines: {string} = {"Insert mode: each key adds a node at the caret; <Esc> ends"}
    for _, key in ipairs((paw.opt.graph_insertkeys or {}) as {string}) do
      local spec = kinds:get(key)
      if spec then
        lines[#lines + 1] = string.format("  %-3s %s", key, spec.desc)
      end
    end
    lines[#lines + 1] = "  |   a new branch    Tab the picker    <BS> take back    <C-o> one normal command"
    paw.notify(table.concat(lines, "\n"))
  end,
  "Say what each key adds"
)

-- The end of insert mode says what it added.
events.on(
  paw.keymap.mode_changed,
  function(e: KeymapModule.ModeChanged)
    if e.insert ~= "end" or not view.wire_caret then
      return
    end
    view.wire_caret = nil
    local nodes, splits = 0, 0
    for _, m in ipairs(made) do
      if m.split then
        splits = splits + 1
      else
        nodes = nodes + 1
      end
    end
    made = {}
    if nodes + splits > 0 then
      local words: {string} = {}
      if nodes > 0 then
        words[#words + 1] = count_of(nodes, "device", "devices")
      end
      if splits > 0 then
        words[#words + 1] = count_of(splits, "container", "containers")
      end
      paw.notify("inserted " .. table.concat(words, ", "))
    end
  end
)
view.insert_hints = true

-- Ex commands ----------------------------------------------------------------------

--- A frequency as text: `120`, `2k`, `2.5kHz`.
local function hertz(word: string): number
  local n, k = tostring(word):lower():match("^([%d%.]+)%s*(k?)")
  local value = tonumber(n)
  return value and (k == "k" and value * 1000 or value)
end

--- The nodes that an Ex command acts on: the selection of `'<,'>`, else the node.
local function command_targets(ctx: contracts.CommandContext): {integer}
  local sel = ctx.range and selection.last()
  if sel then
    return view:chosen(sel)
  end
  local place = view:node()
  return place and {place.node.id} or {}
end

local function word_args(ctx: contracts.CommandContext): {string}
  local out: {string} = {}
  for i, a in ipairs(ctx.args) do
    out[i] = tostring(a)
  end
  return out
end

paw.command(
  "wrap",
  function(ctx: contracts.CommandContext)
    local args = word_args(ctx)
    local kind = args[1]
    if not kind then
      return paw.notify("usage: :wrap <kind> [branches | crossovers]: `:wrap band 120 2k`, `:wrap layer 3`", "warn")
    end
    local opts: types.ChainWrapOptions = {}
    if kind == "band" and args[2] then
      local xover: {number} = {}
      for i = 2, #args do
        xover[#xover + 1] = hertz(args[i])
      end
      opts.branches, opts.values = #xover + 1, {xover = xover} as types.Meta
    elseif args[2] then
      opts.branches = math.tointeger(tonumber(args[2]))
    end
    local ids = command_targets(ctx)
    try(function() paw.chain.wrap(owner(), ids, kind, opts) end)
  end,
  {desc = "Wrap the node or the selection in a split: `:wrap band 120 2k`, `:wrap layer 3`", range = true}
)
paw.command(
  "unwrap",
  function(ctx: contracts.CommandContext)
    local place = container()
    if not place then
      return paw.notify("no split around the cursor", "warn")
    end
    local keep: integer
    if word_args(ctx)[1] ~= "all" then
      local b = cursor_branch()
      keep = b and b.split == place.node.id and b.node.id or nil
    end
    try(function() paw.chain.unwrap(owner(), place.node.id, keep) end)
  end,
  {
    desc = "Unwrap the split around the cursor and keep the branch of the cursor; `:unwrap all` puts all the branches in series",
  }
)
paw.command(
  "branch",
  function(ctx: contracts.CommandContext)
    local args = word_args(ctx)
    local b = cursor_branch()
    local place = container()
    if args[1] == "add" then
      if not place then
        return paw.notify("no split here", "warn")
      end
      try(function() paw.chain.add_branch(owner(), place.node.id, {name = args[2]}) end)
      return
    elseif args[1] == "remove" and b then
      try(function() paw.chain.remove(owner(), b.node.id) end)
      return
    elseif args[1] == "solo" and b then
      local on = paw.chain.find(api.chain_get(owner()), b.node.id).branch.solo
      solo(b, on)
      return paw.notify(on and "no branch solo" or ("solo " .. b.node.name))
    end
    paw.notify("usage: :branch add [name], :branch remove, :branch solo (with the cursor in a branch)", "warn")
  end,
  {desc = "Branches of the split: `:branch add Name`, `:branch remove`, `:branch solo`"}
)
paw.command(
  "xover",
  function(ctx: contracts.CommandContext)
    local place = container()
    if not (place and place.chain_split.kind == "band") then
      return paw.notify("no band split here", "warn")
    end
    local xover: {number} = {}
    for _, word in ipairs(word_args(ctx)) do
      xover[#xover + 1] = hertz(word)
    end
    try(function() paw.chain.set(owner(), place.node.id, {values = {xover = xover} as types.Meta}) end)
  end,
  {desc = "Set the crossovers of the band split: `:xover 120 2k`"}
)
paw.command(
  "zone",
  function(ctx: contracts.CommandContext)
    local b = cursor_branch()
    local text = word_args(ctx)[1] or ""
    local low, high = text:match("^(%w+)%-(%w+)$")
    local function note(word: string): integer
      return math.tointeger(tonumber(word)) or (word and paw.music.pitch(word))
    end
    local lo, hi = note(low), note(high)
    if not (b and lo and hi) then
      return paw.notify("usage: :zone C1-B2 or :zone 64-127, with the cursor in a branch", "warn")
    end
    try(function() paw.chain.set(owner(), b.node.id, {zone = {low = lo, high = hi}}) end)
  end,
  {desc = "Set the notes or velocities that the branch hears: `:zone C1-B2`, `:zone 64-127`"}
)
paw.command(
  "macro",
  function(ctx: contracts.CommandContext)
    local place = container()
    local name = word_args(ctx)[1]
    if not name then
      return paw.notify("usage: :macro <name>", "warn")
    end
    local home = place and place.chain_split or source_home(nil)
    try(function() paw.chain.add_macro(owner(), home and home.id, name) end)
  end,
  {desc = "Add a macro to the split or rack around the cursor, or to the chain: `:macro Drive`"}
)

--- The words of a value in a message and a prompt: `rate=2`.
local function value_words(values: types.Meta): string
  local keys: {string} = {}
  for k in pairs(values or {}) do
    keys[#keys + 1] = k
  end
  table.sort(keys)
  local words: {string} = {}
  for _, k in ipairs(keys) do
    words[#words + 1] = k .. "=" .. tostring(values[k])
  end
  return table.concat(words, " ")
end

--- The values that the words `key=value` give: a number where the value
--- is one.
local function pairs_of(words: {string}, into: types.Meta): types.Meta
  for _, word in ipairs(words) do
    local k, v = word:match("^([%w_]+)=(.*)$")
    if k then
      into[k] = tonumber(v) or v
    end
  end
  return into
end

local LFO_SHAPES: {string: boolean} = {sine = true, triangle = true, square = true, saw = true}
local MIDI_SOURCES: {string: boolean} = {velocity = true, key = true, pressure = true, bend = true}

--- The values of a new modulator of `kind` from the words after it in
--- `:mod`: a note length or a rate and a shape for an LFO, a rate for a
--- random source, what a MIDI source reads, and `key=value` for any value.
local function new_values(kind: string, words: {string}): types.Meta
  local values: types.Meta = {}
  for _, word in ipairs(words) do
    local hz = tonumber((word:gsub("[Hh][Zz]$", "")))
    if kind == "lfo" and word:match("^%d+/%d+[t.]?$") then
      values.sync = word
    elseif kind == "lfo" and LFO_SHAPES[word] then
      values.shape = word
    elseif kind == "midi" and MIDI_SOURCES[word] then
      values.source = word
    elseif kind == "midi" and word:match("^cc%d+$") then
      values.source, values.cc = "cc", tonumber(word:sub(3))
    elseif (kind == "lfo" or kind == "random") and hz then
      values.rate = hz
    end
  end
  return pairs_of(words, values)
end

--- Ask for new values of the source `source` and set them, as one undo
--- step: `value=50` for a macro (in %), `key=value` words for a modulator.
local function edit_source(source: ChainModule.Source)
  local now = source.macro and ("value=" .. math.floor(source.macro.value * 100 + 0.5))
    or value_words(source.modulator.values)
  paw.ui.input(
    {prompt = source.name .. ": ", text = now},
    function(text: string)
      if not text then
        return
      end
      local words: {string} = {}
      for word in text:gmatch("%S+") do
        words[#words + 1] = word
      end
      local values = pairs_of(words, {})
      try(
        function()
          if source.macro then
            local value = tonumber(values.value)
            if not value then
              error("say the value of a macro in %: value=50", 0)
            end
            paw.chain.set(owner(), source.id, {value = util.clamp(value / 100, 0, 1)})
          else
            paw.chain.set(owner(), source.id, {values = values})
          end
        end
      )
    end
  )
end

--- The links of the devices of the chain that the source `id` moves.
local function links_of(id: integer): integer
  local n = 0
  local function walk(split: types.ChainSplit)
    for _, link in ipairs(split.links or {}) do
      if link.source == id then
        n = n + 1
      end
    end
    for _, b in ipairs(split.branches) do
      for _, node in ipairs(b.nodes) do
        if node.split then
          walk(node.split)
        end
      end
    end
  end
  local chain = api.chain_get(owner())
  if chain then
    walk(chain.root)
  end
  return n
end

--- Link a source of the container around the device under the cursor to
--- its parameter `param` at `depth`.
local function mod_link(param: string, depth: number)
  local place = view:node()
  local home = place and place.device and source_home(place.node.id)
  local sources = sources_of(home)
  if not (place and place.device and param) or #sources == 0 then
    return paw.notify("usage: :mod link <param> [depth %], on a device in a container with a source", "warn")
  end
  choose_source(
    sources,
    "Link: ",
    function(source: ChainModule.Source)
      try(function() paw.chain.link(owner(), source.id, place.node.id, param, depth) end)
    end
  )
end

local MOD_KINDS: {string: boolean} = {lfo = true, follower = true, midi = true, random = true}

paw.command(
  "mod",
  function(ctx: contracts.CommandContext)
    local args = word_args(ctx)
    local around = container()
    local home = around and around.chain_split or source_home(nil)
    if args[1] == "link" then
      return mod_link(args[2], (tonumber(args[3]) or 100) / 100)
    elseif args[1] and (MOD_KINDS[args[1]] or args[1]:find(".", 1, true)) then
      local rest = {table.unpack(args, 2)}
      try(function() paw.chain.add_modulator(owner(), home and home.id, args[1], new_values(args[1], rest)) end)
      return
    elseif args[1] then
      return paw.notify(
        "usage: :mod, :mod lfo 1/4, :mod random 4, :mod follower, :mod midi velocity, :mod link <param> [depth %]",
        "warn"
      )
    end
    local all = paw.chain.sources(owner())
    if #all == 0 then
      return paw.notify("the chain has no macro or modulator: add one with :mod lfo 1/4 or gM", "warn")
    end
    paw.pick(
      {
        prompt = "Modulators: ",
        items = all,
        format = function(source: ChainModule.Source): string
          local text = source.macro
            and string.format("macro %s %d %%", source.name, math.floor(source.macro.value * 100 + 0.5))
            or (source.name .. " " .. value_words(source.modulator.values))
          return string.format(
            "%s · %s · %s", text, split_name(source.split), count_of(links_of(source.id), "link", "links")
          )
        end,
        on_choose = edit_source,
      } as contracts.PickSource<ChainModule.Source>
    )
  end,
  {
    desc = "The macros and modulators of the chain: `:mod` lists and edits them, `:mod lfo 1/4` adds one, `:mod link <param> [depth %]` links one",
  }
)

paw.command(
  "mod.bake",
  function(ctx: contracts.CommandContext)
    local args = word_args(ctx)
    local place = view:node()
    local t = api.transport_get()
    local from, to = tonumber(args[1]), tonumber(args[2])
    if not (from and to) and t.loop_end > t.loop_start then
      from, to = paw.time.local_beat(t.loop_start), paw.time.local_beat(t.loop_end)
    end
    if not (place and place.device and from and to) then
      return paw.notify("usage: :mod.bake [from to] in beats, on a device; with no beats, the loop", "warn")
    end
    local baked, params, order = 0, {}, {}
    for _, source in ipairs(paw.chain.sources(owner())) do
      for _, link in ipairs(source.split.links or {}) do
        if link.source == source.id and link.device == place.node.id then
          baked = baked + 1
          if not params[link.param] then
            params[link.param] = true
            order[#order + 1] = link.param
          end
        end
      end
    end
    for _, param in ipairs(order) do
      if not try(function() paw.chain.bake(owner(), place.node.id, param, from, to) end) then
        return
      end
    end
    if baked == 0 then
      return paw.notify("no macro or modulator moves " .. place.node.name, "warn")
    end
    paw.notify(string.format("baked %s of %s into lanes", count_of(baked, "link", "links"), place.node.name))
  end,
  {desc = "Write the links that move the device into its automation lanes, over the loop or `:mod.bake 0 16`"}
)

return {}
