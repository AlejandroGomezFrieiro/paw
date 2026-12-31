local api = require("paw.api")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local util = require("paw.util")
local command = require("paw.command")
local derived = require("paw.derived")
local marks = require("paw.marks")

--- A region: a named time of the song, from `beat` for `length` beats.
--- `id` is its own for good, `color` a color of the theme or nil, and
--- `key` the key of the harmony over its time (such as "E minor").
local type Region = types.Region

--- What `paw.regions.add` takes besides the time and the name.
local record AddOptions
  color: string
  key: string
end

--- What `paw.regions.set` changes: `color = false` and `key = false`
--- take them away.
local record Fields
  beat: number
  name: string
  length: number
  color: string | boolean
  key: string | boolean
end

--- A region given by its id: `paw.regions.find({ id = 3 })`.
local record ById
  id: integer
end

--- What `paw.ui.input` takes.
local record InputOptions
  prompt: string
  text: string
  label: string
end

--- A range that a render can use: where it starts and ends, in beats.
local type Range = function(): number, number

--- paw/render.tl, as far as this module reads it.
local record Render
  ranges: {string: Range}
end

--- A region in the tree (`paw.regions.tree`): the region, its level (1 at
--- the top), its place among its siblings (1 for the first), the region
--- around it (nil at the top) and the regions inside it, in order of time.
local record Node
  region: Region
  depth: integer
  place: integer
  parent: Node
  children: {Node}
end

--- The regions of the song: named times, which nest by time. A region
--- inside the time of another is its child, so nothing is saved for the
--- tree. They belong to the project, are saved with it and undone as each
--- edit is.
---
---   :region Verse           a region over the selection, or over the loop
---   ]r and [r               the next region at the same level, the one before
---   :region.loop Verse      loop a region
---   :region.move Chorus +8  8 bars later, with the regions, marks and key changes inside
---
--- In scripts: `paw.regions.add(0, 16, "Intro")`, `paw.regions.list()`,
--- `paw.regions.find("Chorus")`, `paw.regions.tree()`, `paw.regions.path(beat)`.
local record M
  type Region = Region
  type Node = Node
  type AddOptions = AddOptions
  type Fields = Fields
  type ById = ById
end

local EPS = 1e-9

local project_regions = api.project_get as function(string): {Region}

--- Each region, in order of time.
function M.list(): {Region}
  local out: {Region} = {}
  for _, r in ipairs(project_regions("regions") or {}) do
    r.name = r.name or ""
    out[#out + 1] = r
  end
  table.sort(
    out,
    function(a: Region, b: Region): boolean
      if a.beat ~= b.beat then
        return a.beat < b.beat
      end
      return a.id < b.id
    end
  )
  return out
end

local function save(list: {Region})
  local out: {Region} = {}
  for i, r in ipairs(list) do
    out[i] = {
      id = r.id, beat = r.beat, length = r.length, name = r.name ~= "" and r.name or nil, color = r.color, key = r.key
    }
  end
  api.project_set({regions = out} as types.ProjectChanges)
end

local record Tree
  roots: {Node}
  order: {Node}
  by_id: {integer: Node}
end

--- True when region `a` holds region `b` (and is not it). Of two with the
--- same time, the one made first (the smaller id) holds the other.
local function holds(a: Region, b: Region): boolean
  if a.id == b.id then
    return false
  end
  local a1, b1 = a.beat + a.length, b.beat + b.length
  if a.beat > b.beat + EPS or a1 < b1 - EPS then
    return false
  end
  if math.abs(a.beat - b.beat) <= EPS and math.abs(a1 - b1) <= EPS then
    return a.id < b.id
  end
  return true
end

--- Earlier first; of two that start together, the longer (the outer) first.
local function in_order(a: Node, b: Node): boolean
  local x, y = a.region, b.region
  if math.abs(x.beat - y.beat) > EPS then
    return x.beat < y.beat
  end
  if math.abs(x.length - y.length) > EPS then
    return x.length > y.length
  end
  return x.id < y.id
end

--- The regions that the tree is made of, with a text of all their fields:
--- the same text gives the same tree.
local record Regions
  text: string
  list: {Region}
end

local function read_regions(ctx: derived.Ctx): Regions
  ctx:source("project")
  local list = M.list()
  local parts: {string} = {}
  for i, r in ipairs(list) do
    parts[i] = string.format("%d:%.17g:%.17g:%s:%s", r.id, r.beat, r.length, r.name, r.color or "")
  end
  return {text = table.concat(parts, "\n"), list = list}
end

--- The tree of `regions`: the parent of a region is the smallest region
--- that holds it, and of two as small, the later. Two regions that
--- overlap and do not nest are siblings.
local function make_tree(regions: {Region}): Tree
  local t: Tree = {roots = {}, order = {}, by_id = {}}
  for _, r in ipairs(regions) do
    t.by_id[r.id] = {region = r, children = {}}
  end
  for _, r in ipairs(regions) do
    local best: Region
    for _, o in ipairs(regions) do
      if holds(o, r) then
        local better = not best or o.length < best.length - EPS
        if not better and math.abs(o.length - best.length) <= EPS then
          better = o.beat > best.beat + EPS or (math.abs(o.beat - best.beat) <= EPS and o.id > best.id)
        end
        if better then
          best = o
        end
      end
    end
    local node = t.by_id[r.id]
    if best then
      node.parent = t.by_id[best.id]
      table.insert(node.parent.children, node)
    else
      t.roots[#t.roots + 1] = node
    end
  end
  local function walk(list: {Node}, depth: integer)
    table.sort(list, in_order)
    for i, node in ipairs(list) do
      node.depth, node.place = depth, i
      t.order[#t.order + 1] = node
      walk(node.children, depth + 1)
    end
  end
  walk(t.roots, 1)
  return t
end

--- The tree is a value of `paw.derived` that reads only the source
--- `project`: an edit of a note, a clip or a part does not make it stale,
--- the same regions keep the same tree, and an undo gives back the tree of
--- before without a make.
local tree_spec: derived.Spec<boolean, Tree, Regions> = {
  name = "regions.tree",
  kind = "memo",
  inputs = read_regions,
  same_inputs = function(a: Regions, b: Regions): boolean return a.text == b.text end,
  make = function(_: derived.Ctx, _: boolean, _: Tree, regions: Regions): Tree return make_tree(regions.list) end,
  undo = true,
  limit = 1,
}
local tree_node = derived.node(tree_spec)

local function tree(): Tree
  return (tree_node:get(true, true))
end

--- The regions as a tree: the top-level regions, each a node with
--- `region`, `depth` (1 at the top), `place` (among its siblings),
--- `parent` and `children`, in order of time. Flat regions are a tree of
--- depth 1.
function M.tree(): {Node}
  return tree().roots
end

--- Every region's node in the order of the tree: each region, then the
--- regions inside it.
function M.walk(): {Node}
  return tree().order
end

--- The node of a region by its id, or nil.
function M.node(id: integer): Node
  return tree().by_id[id]
end

--- The regions one level inside a region, in order of time; with no id, the
--- regions at the top.
function M.children(id?: integer): {Region}
  local list: {Node}
  if id then
    local node = tree().by_id[id]
    list = node and node.children or {}
  else
    list = tree().roots
  end
  local out: {Region} = {}
  for i, node in ipairs(list) do
    out[i] = node.region
  end
  return out
end

--- The level of a region: 1 at the top, 2 inside one region, and so on.
function M.depth(id: integer): integer
  local node = tree().by_id[id]
  return node and node.depth
end

--- The regions around a beat, the outermost first. Where two siblings
--- overlap, the one that starts later is taken.
function M.path(beat: number): {Region}
  local out: {Region} = {}
  local level = tree().roots
  while true do
    local pick: Node
    for _, node in ipairs(level) do
      local r = node.region
      if beat >= r.beat - EPS and beat < r.beat + r.length - EPS and (not pick or r.beat >= pick.region.beat - EPS) then
        pick = node
      end
    end
    if not pick then
      return out
    end
    out[#out + 1] = pick.region
    level = pick.children
  end
end

--- What a region is called on screen: its name, or its number in the song.
function M.label(region: Region): string
  if region.name and region.name ~= "" then
    return region.name
  end
  for i, r in ipairs(M.list()) do
    if r.id == region.id then
      return tostring(i)
    end
  end
  return "?"
end

--- A region's names from the top down, joined by `/`: `Chorus 2/Verse A`.
--- `:export in=` and `paw.regions.find` take it when names repeat.
function M.pathname(region: Region): string
  local names: {string} = {}
  local node = tree().by_id[region.id]
  if not node then
    return M.label(region)
  end
  while node do
    table.insert(names, 1, M.label(node.region))
    node = node.parent
  end
  return table.concat(names, "/")
end

--- The next free id: the song's marks and regions share one set of ids.
local function next_id(list: {Region}): integer
  local id = 1
  for _, r in ipairs(list) do
    id = math.max(id, r.id + 1)
  end
  for _, m in ipairs(marks.list({nest = 0, owned = true})) do
    id = math.max(id, m.id + 1)
  end
  return id
end

--- Add a region from `beat` for `length` beats. Its `opts.key` (such as
--- "E minor") is the key of the harmony over its time. Returns it.
function M.add(beat: number, length: number, name?: string | number, opts?: AddOptions): Region
  opts = opts or {}
  assert(beat is number and beat >= 0, "a region starts at a beat from 0 up")
  assert(length is number and length > 0, "a region has a length above 0")
  local list = M.list()
  local region: Region = {
    id = next_id(list),
    beat = beat,
    length = length,
    name = name and tostring(name) or "",
    color = opts.color,
    key = opts.key,
  }
  list[#list + 1] = region
  save(list)
  return region
end

--- A region by its path of names, `Chorus 2/Verse A`: each name is looked
--- for among the regions inside the one before (a whole name first, then
--- the start of one).
local function by_path(text: string): Region
  local level = tree().roots
  local found: Node
  for part in text:gmatch("[^/]+") do
    local want = part:match("^%s*(.-)%s*$"):lower()
    local pick: Node
    for _, node in ipairs(level) do
      if M.label(node.region):lower() == want then
        pick = node
        break
      end
    end
    if not pick then
      for _, node in ipairs(level) do
        if node.region.name:lower():find(want, 1, true) == 1 then
          pick = node
          break
        end
      end
    end
    if not pick then
      return nil
    end
    found, level = pick, pick.children
  end
  return found and found.region
end

--- A region by its number in the song, its id given as `{ id = n }`, its
--- name, or its path of names (`Chorus 2/Verse A`). Nil if there is none.
function M.find(which: number | string | ById): Region
  local list = M.list()
  if which is ById then
    for _, r in ipairs(list) do
      if r.id == which.id then
        return r
      end
    end
    return nil
  end
  if which is string and which:find("/", 1, true) then
    local r = by_path(which)
    if r then
      return r
    end
  end
  local n = tonumber(which) as integer
  if n and list[n] then
    return list[n]
  end
  local name = tostring(which):lower()
  for _, r in ipairs(list) do
    if r.name:lower() == name then
      return r
    end
  end
  for _, r in ipairs(list) do
    if r.name ~= "" and r.name:lower():find(name, 1, true) == 1 then
      return r
    end
  end
end

--- Change a region: `fields` may hold beat, name, length, color and key.
function M.set(id: integer, fields: Fields): Region
  local list, found: {Region}, Region = M.list(), nil
  for _, r in ipairs(list) do
    if r.id == id then
      found = r
      if fields.beat then
        r.beat = math.max(0, fields.beat)
      end
      if fields.name then
        r.name = tostring(fields.name)
      end
      if fields.length then
        r.length = math.max(1e-6, fields.length)
      end
      if fields.color ~= nil then
        r.color = fields.color as string or nil
      end
      if fields.key ~= nil then
        r.key = fields.key as string or nil
      end
    end
  end
  if not found then
    error("no region " .. tostring(id), 2)
  end
  save(list)
  return found
end

--- The ids of the regions inside a region, at every level below it.
local function inside(id: integer): {integer: boolean}
  local out: {integer: boolean} = {}
  local function add(node: Node)
    for _, child in ipairs(node.children) do
      out[child.region.id] = true
      add(child)
    end
  end
  local node = tree().by_id[id]
  if node then
    add(node)
  end
  return out
end

--- Move a region so that it starts at `beat`. It takes the regions, the
--- marks and the key changes inside it along, in one undo step, unless
--- `alone`. Returns it, how many regions and marks moved with it, and how
--- many key changes.
function M.move(id: integer, beat: number, alone?: boolean): Region, integer, integer
  local list = M.list()
  local found: Region
  for _, r in ipairs(list) do
    if r.id == id then
      found = r
    end
  end
  if not found then
    error("no region " .. tostring(id), 2)
  end
  local from, stop = found.beat, found.beat + found.length
  local by = math.max(0, beat) - from
  local along: {integer: boolean} = alone and {} or inside(id)
  local function within(at: number): boolean
    return not alone and at >= from - EPS and at < stop - EPS
  end
  local moved = 0
  for _, r in ipairs(list) do
    if r.id == id then
      r.beat = r.beat + by
    elseif along[r.id] then
      r.beat = math.max(0, r.beat + by)
      moved = moved + 1
    end
  end
  save(list)
  for _, m in ipairs(marks.list({nest = 0, owned = true})) do
    if within(m.beat) then
      marks.move(m.id, m.beat + by, 0)
      moved = moved + 1
    end
  end
  local changes = (api.project_get as function(string): {types.KeyChange})("key_changes") or {}
  local keys = 0
  for _, k in ipairs(changes) do
    if within(k.beat) then
      k.beat, keys = math.max(0, k.beat + by), keys + 1
    end
  end
  if keys > 0 then
    api.project_set({key_changes = changes} as types.ProjectChanges)
  end
  return found, moved, keys
end

--- Remove a region by id. With `with_inside`, the regions inside it go
--- too (never clips, nor marks); without, they move up one level.
function M.remove(id: integer, with_inside?: boolean): boolean
  local list, gone: {Region}, boolean = {}, false
  local also = with_inside and inside(id) or {}
  for _, r in ipairs(M.list()) do
    if r.id == id or also[r.id] then
      gone = true
    else
      list[#list + 1] = r
    end
  end
  if gone then
    save(list)
  end
  return gone
end

--- The region a beat is in: the innermost of those that hold it, or nil.
--- With `level` 2, the region around that one, and so on out (the
--- outermost when there are fewer).
function M.around(beat: number, level?: integer): Region
  local path = M.path(beat)
  return path[math.max(1, #path - (level or 1) + 1)]
end

--- The region around a region (the smallest that holds it). Nil at the top.
function M.parent(id: integer): Region
  local node = tree().by_id[id]
  return node and node.parent and node.parent.region
end

do
  local ranges = (require as function(string): Render)("paw.render").ranges
  setmetatable(
    ranges,
    {
      __index = function(_: {string: Range}, name: string): Range
        local region = M.find(name)
        if region then
          return function(): number, number return region.beat, region.beat + region.length end
        end
      end,
    } as metatable<{string: Range}>
  )
end

--- The region that the cursor of the window is in, as `paw.regions.around`
--- gives it: the innermost, or with `level` 2 the region around that one.
function M.at_cursor(level?: integer): Region
  return M.around(paw.time.song_beat(paw.cursor.beat), level)
end

--- Where a region starts and ends in the time of the window: a region has
--- beats of the song, and a subproject counts its own.
function M.window_span(r: Region): number, number
  return paw.time.local_beat(r.beat), paw.time.local_beat(r.beat + r.length)
end

--- What a message says of a region: `region “Verse” at 5.1.00`.
function M.describe(r: Region): string
  return "region “" .. M.label(r) .. "” at " .. paw.time.format((M.window_span(r)))
end

local function names(): {string}
  local out: {string} = {}
  for _, r in ipairs(M.list()) do
    if r.name ~= "" then
      out[#out + 1] = r.name
    end
  end
  return out
end

local function words(args: command.Args): string
  return table.concat(args as {string}, " ")
end

local type Context = command.Context
local type Result = command.Result

--- The region a command is about: the one named, the one given as `id=`
--- (as a frontend's menus do), or the one the cursor is in.
local function wanted(ctx: Context): Region
  if ctx.args.id then
    local r = M.find({id = tonumber(ctx.args.id) as integer})
    if not r then
      paw.notify("that region is gone", "warn")
    end
    return r
  end
  local word = ctx.args[1] and words(ctx.args)
  if word then
    local r = M.find(word)
    if not r then
      paw.notify("no region `" .. word .. "`", "warn")
    end
    return r
  end
  local r = M.at_cursor()
  if not r then
    paw.notify("no region at the cursor", "warn")
  end
  return r
end

local function input(opts: InputOptions, on_submit: function(text: string))
  (paw.ui.input as function(InputOptions, function(string)))(opts, on_submit)
end

--- The stretch a new region covers, in beats of the song: the time of
--- `range` when a range came before the command, else the selection, else
--- the loop.
local function region_span(range?: contracts.CommandRange): number, number
  if range and range.from then
    return paw.time.song_beat(range.from), paw.time.song_beat(range.to)
  end
  local ranges = (require as function(string): Render)("paw.render").ranges
  for _, name in ipairs({"selection", "loop"}) do
    local from, to = ranges[name]()
    if from then
      return from, to
    end
  end
  paw.notify("a region is made over the selection or the loop: select a stretch of time first", "warn")
  return nil, nil
end

local function add_region(from: number, to: number, name: string)
  local r = M.add(from, to - from, name)
  local start, finish = M.window_span(r)
  paw.notify(M.describe(r) .. ", " .. util.amount(finish - start, "beat"))
end

command.define(
  "region",
  function(ctx: Context): Result
    local from, to = region_span(ctx.range)
    if from then
      add_region(from, to, words(ctx.args))
    end
  end,
  {
    range = true,
    desc = "Make a region over a range of bars, the selection or the loop: `:5,8region Verse`, `:region Verse`",
  }
)

command.define(
  "region.new",
  function(): Result
    local from, to = region_span()
    if not from then
      return
    end
    input({prompt = "Region name: ", label = "Make a region"}, function(name: string) add_region(from, to, name) end)
  end,
  {
    desc = "Make a region over the selection, or over the loop, asking for its name",
    key = "<leader>rn",
    mode = {"n", "x"},
    hint = "Make a region over the selection or the loop: type its name",
  }
)

command.define(
  "region.rename",
  function(ctx: Context): Result
    local r: Region
    if ctx.args.id then
      r = M.find({id = tonumber(ctx.args.id) as integer})
    else
      r = M.at_cursor()
    end
    if not r then
      paw.notify("no region at the cursor", "warn")
      return
    end
    if ctx.args[1] then
      M.set(r.id, {name = words(ctx.args)})
      return
    end
    input({prompt = "Region name: ", text = r.name}, function(name: string) M.set(r.id, {name = name}) end)
  end,
  {desc = "Name the region at the cursor: `region.rename Bridge`; alone, asks"}
)

command.define(
  "region.set",
  function(ctx: Context): Result
    local id = tonumber(ctx.args.id) as integer
    if not (id and M.find({id = id})) then
      paw.notify("that region is gone", "warn")
      return
    end
    local beat = tonumber(ctx.args.beat)
    local was = M.children(id)
    if beat then
      M.move(id, beat)
    end
    local length = tonumber(ctx.args.length)
    local name: string = ctx.args.name and tostring(ctx.args.name) or nil
    local r = (length ~= nil or name ~= nil) and M.set(id, {length = length, name = name}) or M.find({id = id})
    local out: {string} = {}
    for _, child in ipairs(was) do
      local parent = M.parent(child.id)
      if not (parent and (parent.id == id or inside(id)[parent.id])) and M.find({id = child.id}) then
        out[#out + 1] = M.label(child)
      end
    end
    if #out > 0 then
      paw.notify(table.concat(out, ", ") .. (#out == 1 and " is" or " are") .. " no longer inside " .. M.label(r))
    end
  end,
  {
    desc = "Move or change a region by its id: `region.set id=3 beat=16 length=8`; it takes the regions, marks and key changes inside it along",
  }
)

local function remove_region(ctx: Context, with_inside: boolean)
  local r = wanted(ctx)
  if not r then
    return
  end
  local within = M.children(r.id)
  local text = "removed the " .. M.describe(r)
  local n = 0
  for _ in pairs(inside(r.id)) do
    n = n + 1
  end
  M.remove(r.id, with_inside)
  if with_inside and n > 0 then
    text = text .. string.format(" and the %d region%s inside it", n, n == 1 and "" or "s")
  elseif #within > 0 then
    text = text
      .. string.format(
        "; the %d region%s inside it move%s up a level", #within, #within == 1 and "" or "s", #within == 1 and "s" or ""
      )
  end
  paw.notify(text .. "; its clips stay")
end

command.define(
  "region.remove",
  function(ctx: Context): Result remove_region(ctx, false) end,
  {
    desc = "Remove the region the cursor is in, or the one named: `region.remove Verse`; its clips, the marks and the regions inside it stay",
    key = "<leader>rX",
    hint = "Remove the region the cursor is in; its clips stay",
    complete = names,
  }
)

command.define(
  "region.remove!",
  function(ctx: Context): Result remove_region(ctx, true) end,
  {
    desc = "Remove the region the cursor is in, or the one named, and the regions inside it: `region.remove! Chorus 2`; the clips and the marks stay",
    complete = names,
  }
)

--- What a move says: where it went, what went with it, and what stays.
--- A region is a label of a time: the clips, the tempo and the meter stay
--- (`:section.move` moves a section with them).
local function moved_text(r: Region, along: integer, keys: integer, alone: boolean): string
  local text = "moved the " .. M.describe(r)
  local stays = ". The clips, the tempo and the meter do not move."
  if alone then
    return text .. ", alone" .. stays
  end
  local with: {string} = {}
  if along > 0 then
    with[#with + 1] = string.format("%d mark%s and region%s", along, along == 1 and "" or "s", along == 1 and "" or "s")
  end
  if keys > 0 then
    with[#with + 1] = string.format("%d key change%s", keys, keys == 1 and "" or "s")
  end
  if #with > 0 then
    text = text .. ", with " .. table.concat(with, " and ") .. " inside"
  end
  return text .. stays
end

--- `:region.move Chorus 2 +8`: the region named (or the one the cursor is
--- in) N bars later or earlier; with no count of bars, to the cursor.
local function move_region(ctx: Context, alone: boolean)
  local text = tostring(ctx.args[1] or ""):match("^%s*(.-)%s*$")
  local name, bars = text:match("^(.-)%s*([+-]%d+)$")
  if not name then
    name = text
  end
  local r: Region
  if name ~= "" then
    r = M.find(name)
    if not r then
      paw.notify("no region `" .. name .. "`", "warn")
      return
    end
  else
    r = M.at_cursor()
    if not r then
      paw.notify("no region at the cursor: `region.move Chorus +8` names one", "warn")
      return
    end
  end
  local to = paw.cursor.beat
  if bars then
    local start = M.window_span(r)
    local bar = paw.time.bar_of(start)
    to = paw.time.bar_start(math.max(1, bar + math.tointeger(tonumber(bars)))) + (start - paw.time.bar_start(bar))
  elseif name == "" then
    paw.notify("say how far: `region.move +8` moves it 8 bars later", "warn")
    return
  end
  local _, along, keys = M.move(r.id, paw.time.song_beat(to), alone)
  paw.notify(moved_text(M.find({id = r.id}), along, keys, alone))
end

command.define(
  "region.move",
  function(ctx: Context): Result move_region(ctx, false) end,
  {
    desc = "Move a region with the regions, marks and key changes inside it: `region.move Chorus 2 +8` 8 bars later, `-2` earlier; `region.move Chorus 2` to the cursor; alone, the region the cursor is in",
    raw = true,
    complete = names,
  }
)

command.define(
  "region.move!",
  function(ctx: Context): Result move_region(ctx, true) end,
  {
    desc = "Move a region alone, without the regions, marks and key changes inside it: `region.move! Chorus 2 +8`",
    raw = true,
    complete = names,
  }
)

--- The next region (`dir` 1) or the one before (-1) at the level of the
--- innermost region at the cursor; at the top level when it is in none.
local function step_region(ctx: Context, dir: integer)
  local beat = paw.time.song_beat(paw.cursor.beat)
  local here = M.around(beat)
  local level = here and M.depth(here.id) or 1
  local list: {Region} = {}
  for _, node in ipairs(M.walk()) do
    if node.depth == level then
      list[#list + 1] = node.region
    end
  end
  table.sort(list, function(a: Region, b: Region): boolean return a.beat < b.beat end)
  local found: Region
  for _ = 1, ctx.count or 1 do
    local pick: Region
    for _, r in ipairs(list) do
      if dir > 0 and r.beat > beat + EPS then
        pick = r
        break
      elseif dir < 0 and r.beat < beat - EPS then
        pick = r
      end
    end
    if not pick then
      break
    end
    found, beat = pick, pick.beat
  end
  if not found then
    paw.notify(dir > 0 and "no region after this at this level" or "no region before this at this level", "warn")
    return
  end
  paw.cursor.set_beat((M.window_span(found)))
end

command.define(
  "region.next",
  function(ctx: Context): Result step_region(ctx, 1) end,
  {desc = "Go to the next region at the level of the one the cursor is in (`]r`)"}
)

command.define(
  "region.prev",
  function(ctx: Context): Result step_region(ctx, -1) end,
  {desc = "Go to the region before, at the level of the one the cursor is in (`[r`)"}
)

command.define(
  "region.goto",
  function(ctx: Context): Result
    local r = wanted(ctx)
    if r then
      paw.cursor.set_beat((M.window_span(r)))
    end
  end,
  {desc = "Go to a region by number, name or path: `region.goto Chorus 2/Verse A`", complete = names}
)

command.define(
  "region.loop",
  function(ctx: Context): Result
    local r = wanted(ctx)
    if not r then
      return
    end
    local t = paw.transport
    t.loop_start, t.loop_end, t.loop_enabled = r.beat, r.beat + r.length, true
    paw.notify("loop: " .. paw.ruler.loop_text(t.loop_start, t.loop_end, true) .. " (" .. M.describe(r) .. ")")
  end,
  {
    desc = "Set the playback loop to the region at the cursor, or to the one named, and turn looping on: `region.loop Verse`",
    key = "<leader>rl",
    hint = "Set the playback loop to the region the cursor is in",
    complete = names,
  }
)

return M
