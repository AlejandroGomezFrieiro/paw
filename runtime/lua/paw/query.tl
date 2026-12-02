-- `paw.query`: find things by where they sit in the project, as a
-- Tree-sitter query or a CSS selector finds nodes in a tree.
--
--   clip[name~=pizz] > note[pitch>=C5]     the high notes of the pizzicato clips
--   group[name=Strings] part              every part inside the Strings group
--   note[lyric^=la], note[art=staccato]    two kinds of note at once
--   clip:has(note[vel>120])                clips with a very loud note
--
-- The tree: the project holds its parts (a group holds its members),
-- marks and regions; a part holds its clips, devices and automation
-- lanes; a MIDI clip holds its notes and controller moves (`cc`); a lane
-- holds its points. A step names a kind (`part` `group` `clip` `note`
-- `cc` `device` `lane` `point` `mark` `region`, or `*` for any), then
-- tests in brackets. `a > b` is a `b` right inside an `a`, `a b` one
-- anywhere inside it, and `,` joins two queries.
--
-- A test is `field op value`: `=` `!=` `<` `<=` `>` `>=`, `~=` a regular
-- expression (`paw.regex`) holds, `^=` starts with, `$=` ends with, `*=`
-- holds the words. `value|value` is either. A field alone holds when it is
-- set (`[mute]`), `!field` when it is not. Pitches are written `c4`, `c#4`
-- or `60`, `c` meaning any octave; lengths in beats or as a note value
-- (`len<1/8`); text is compared without case.
--
-- In Lua, the same as text or as a table of steps, each a string or a table
-- of the kind and its tests, with `">"` between two for a step right inside:
--
--   paw.query("clip[name~=pizz] > note[pitch>=C5]")
--   paw.query({ { "clip", name = "~= pizz" }, ">", { "note", pitch = ">= C5", function(n) return n.data.velocity > 90 end } })
--
-- Each result is a node (`paw.contracts.QueryNode`): `{ kind, id, data,
-- parent, part, clip, location, text }`, `data` the thing as `paw.api`
-- gives it. `paw.query.field(kind, name, get)` adds a field; the fields of
-- `paw.ex.field` are fields here as well.
--
-- The kernel runs the tests of notes and clips that a field of the
-- project answers (`paw.api.note_find`, `paw.api.clip_find`), so this
-- module makes nodes only for what they find, and keeps no notes from one
-- query to the next. A field that an extension adds, a test of `art` and a
-- regular expression run here, on what the kernel found.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local util = require("paw.util")
local A = require("paw.address")
local music = require("paw.music")
local registry = require("paw.registry")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type partial = require("paw.partial")
local type objects = require("paw.objects")
local type MarksModule = require("paw.marks")
local type RegionsModule = require("paw.regions")
local type MusicModule = require("paw.music")
local type AttrModule = require("paw.attr")
local type LanesModule = require("paw.lanes")
local type RegexModule = require("paw.regex")
local type QfModule = require("paw.qf")
local type ExModule = require("paw.ex")

local type Node = contracts.QueryNode
local type Data = contracts.QueryData
local type Value = contracts.QueryValue
local type Field = contracts.QueryField

--- A value that a test compares: one of a field's, or the field's own.
local type Scalar = number | string | boolean

--- A test of a node.
local type Test = function(node: Node): boolean

--- A test as the kernel runs it (`paw.api.note_find`), when the kernel can.
local type FieldTest = types.FieldTest

--- A test of a step that is a query of its own: `:has(query)`.
local record Has
  has: {Step}
end

--- One step of a query: a kind (or `*`), its tests, and how it joins the
--- step before it (`>` right inside, ` ` anywhere inside).
local record Step
  kind: string
  tests: {Test | Has}
  comb: string
end

--- A step in the table form: the kind first, then tests as fields
--- (`name = "~= pizz"`) or functions.
local record TableStep is {string | Test}
  metamethod __index: function(TableStep, string): Scalar
end

--- A query in the table form (steps, with `">"` between two for a step
--- right inside), or a query that `paw.query.parse` read: its chains of
--- steps, and its text.
local record QueryTable is {string | TableStep}
  selectors: {{Step}}
  text: string
end

--- A query: text, or the table form.
local type Query = string | QueryTable

--- What `paw.query.select` takes: the title of the list, `loc` for the
--- window's location list, and `choose = false` to choose nothing.
local record SelectOptions
  title: string
  loc: boolean
  choose: boolean
end

--- What `run` takes: `clips`, the ids of the only clips that the query
--- reads (the other clips and their notes are not there).
local record RunOptions
  clips: {integer: boolean}
end

--- A mark or a region, as the data of its node: a region has a `length`.
local record Pinned
  beat: number
  length: number
  name: string
  letter: string
  kind: string
  note: string
  seconds: number
end

--- A point of a lane, as the data of its node.
local record Point
  beat: number
  value: number
end

--- What `paw.ex` reads its fields from (paw/ex.tl).
local type ExItem = contracts.ExItem

--- paw/scope.tl, the piece of it that this module reads: the parts of the scope shown.
local record Scope
  parts: function(): {integer}
end

--- A note's meta, as far as this module reads it.
local record NoteMeta
  comment: string
  channel: integer
  articulation: string | {string}
end

--- paw/frontend.tl, as far as this module calls it: the frontend names
--- the types of this module, and two modules cannot name each other's types.
local record Frontend
  choose: function(kind: string, refs: {contracts.ObjectRef})
end
local record Paw is partial.Paw
  frontend: Frontend
  ex: ExModule
  scope: Scope
  marks: MarksModule
  regions: RegionsModule
  music: MusicModule
  attr: AttrModule
  lanes: LanesModule
  regex: RegexModule
  time: objects.Time
  qf: QfModule
end
local paw = (_G as {string: Paw}).paw

local record M
  type Node = Node
  type Test = Test
  type Step = Step
  type TableStep = TableStep
  type QueryTable = QueryTable
  type Query = Query
  type SelectOptions = SelectOptions
  type RunOptions = RunOptions
  --- The kinds of node.
  KINDS: {contracts.QueryKind}
  --- The fields that `paw.query.field` added, by `kind name` (kind `*`:
  --- of every kind), with the extension that added each one.
  fields: registry.Registry<Field>
  --- The marks of a note that an extension knows: the marks on it by name
  --- (`staccato`), and the text of the technique that plays it (`pizz.`).
  --- Each may be nil.
  record NoteMarks
    art: {string}
    text: string
  end
  --- What gives the marks of a note of a clip.
  type MarksOf = function(note: types.Note, clip: types.Clip): NoteMarks
  --- The note marks, by the name of what gives them, with the extension
  --- that put each one: the notation extension gives the marks written in
  --- the score, the articulations extension those of a note's articulation.
  --- `paw.query.articulations` and the views that draw marks read them.
  marks: registry.Registry<MarksOf>
  field_names: function(kind: string): {string}
  metamethod __call: function(M, q: Query): {Node}
end

local fail = util.fail

-- The tree -------------------------------------------------------------------------

M.KINDS = {"part", "group", "clip", "note", "cc", "device", "lane", "point", "mark", "region"}
local KIND: {string: boolean} = {}
for _, k in ipairs(M.KINDS) do
  KIND[k] = true
end

-- What each kind can hold, at any depth: where looking for a kind goes.
local HOLDS: {string: {string: boolean}} = {
  project = {
    part = true,
    group = true,
    clip = true,
    note = true,
    cc = true,
    device = true,
    lane = true,
    point = true,
    mark = true,
    region = true,
  },
  part = {part = true, group = true, clip = true, note = true, cc = true, device = true, lane = true, point = true},
  clip = {note = true, cc = true},
  lane = {point = true},
}
HOLDS.group = HOLDS.part

local function holds(node_kind: string, wanted: string): boolean
  local h = HOLDS[node_kind]
  return h and (wanted == "*" or h[wanted]) or false
end

local function try<T, R>(fn: function(T): R, value: T): R
  local ok, v = pcall(fn, value)
  if ok then
    return v
  end
end

--- The parts of the project as a tree: the ones in no group, and each
--- group's members, in the order of the part list.
local record Parts
  data: {integer: types.Part}
  members: {integer: {integer}}
  top: {integer}
  index: {integer: integer}
end

--- The tests of a step of the kind `note` or `clip`, split: those that
--- the kernel runs, and those that run here.
local record Split
  kernel: {FieldTest}
  here: {Test | Has}
end

--- The clips of a part that have notes that a query finds, and those
--- notes by clip.
local record Found
  clips: {Node}
  notes: {integer: {Node}}
end

--- What one run of a query reads once: the parts, the clips that it may
--- read (a set, and the same ids as a list), the split tests of each
--- step, and the notes that the kernel found for each list of tests, by
--- part.
local record Cache
  parts: Parts
  clips: {integer: boolean}
  clip_list: {integer}
  splits: {Step: Split}
  notes: {{FieldTest}: {integer: Found}}
end

--- Whether a part is a group: its head node is a bus, or it has no head
--- (a folder, paw/graph.tl).
local function is_group(t: types.Part): boolean
  if t.graph and t.graph.head == nil then
    return true
  end
  for _, node in ipairs(t.graph and t.graph.nodes or {}) do
    if node.id == t.graph.head then
      return node.role == "bus"
    end
  end
  return false
end

--- The parts of the project as a tree: the ones in no group, and each
--- group's members, in the order of the part list. In a narrowed
--- window, the parts of its scope, as Ex ranges see them.
local function part_tree(cache: Cache): Parts
  if cache.parts then
    return cache.parts
  end
  local ids = paw.scope and paw.scope.parts() or api.part_list()
  local data: {integer: types.Part} = {}
  local members: {integer: {integer}} = {}
  local top: {integer} = {}
  for _, id in ipairs(ids) do
    data[id] = api.part_get(id)
  end
  for _, id in ipairs(ids) do
    local g = data[id].parent
    if g and data[g] and is_group(data[g]) then
      members[g] = members[g] or {}
      members[g][#members[g] + 1] = id
    else
      top[#top + 1] = id
    end
  end
  local index: {integer: integer} = {}
  for i, id in ipairs(ids) do
    index[id] = i
  end
  cache.parts = {data = data, members = members, top = top, index = index}
  return cache.parts
end

local function part_node(cache: Cache, id: integer, parent: Node): Node
  local t = part_tree(cache)
  local d = t.data[id]
  local group = is_group(d)
  return {
    kind = (group and "group" or "part") as contracts.QueryKind,
    id = id,
    data = d as Data,
    parent = parent,
    part = id,
    index = t.index[id],
  }
end

local function part_of(node: Node): types.Part
  return node.data as types.Part
end
local function clip_data(node: Node): types.Clip
  return node.data as types.Clip
end

--- The clips of a part that have notes that pass the tests `tests`, as
--- nodes under `part`, and those notes as nodes, by clip.
local function find_notes(cache: Cache, part: Node, tests: {FieldTest}): Found
  local by_part = cache.notes[tests]
  if not by_part then
    by_part = {}
    cache.notes[tests] = by_part
  end
  if by_part[part.id] then
    return by_part[part.id]
  end
  local found: Found = {clips = {}, notes = {}}
  for _, f in ipairs(api.note_find(part.id, tests, cache.clip_list)) do
    local c = f.clip
    local clip: Node = {kind = "clip", id = c.id, data = c as Data, parent = part, part = c.part, clip = c.id}
    local nodes: {Node} = {}
    local notes, places = f.notes, f.places
    for i = 1, #notes do
      local n = notes[i]
      nodes[i] = {
        kind = "note",
        id = n.id,
        data = n as Data,
        parent = clip,
        part = c.part,
        clip = c.id,
        place = places[i],
      }
    end
    found.clips[#found.clips + 1] = clip
    found.notes[c.id] = nodes
  end
  by_part[part.id] = found
  return found
end

local NO_TESTS: {FieldTest} = {}

--- The children of a node, those of `wanted` kind or that may hold one.
--- `tests` are the tests that the kernel runs on the children of `wanted`
--- kind.
local function children(cache: Cache, node: Node, wanted: string, tests: {FieldTest}, out?: {Node}): {Node}
  out = out or {}
  local function want(kind: string): boolean
    return wanted == "*" or kind == wanted or holds(kind, wanted)
  end
  local k = node.kind
  if k == "project" then
    local t = part_tree(cache)
    if want("part") or want("group") then
      for _, id in ipairs(t.top) do
        out[#out + 1] = part_node(cache, id, node)
      end
    end
    if (wanted == "*" or wanted == "mark") and paw.marks then
      for _, m in ipairs(paw.marks.list()) do
        out[#out + 1] = {kind = "mark", id = m.id, data = m as Data, parent = node}
      end
    end
    if (wanted == "*" or wanted == "region") and paw.regions then
      for _, r in ipairs(paw.regions.list()) do
        out[#out + 1] = {kind = "region", id = r.id, data = r as Data, parent = node}
      end
    end
  elseif k == "part" or k == "group" then
    local t = part_tree(cache)
    if k == "group" and (want("part") or want("group")) then
      for _, id in ipairs(t.members[node.id] or {}) do
        out[#out + 1] = part_node(cache, id, node)
      end
    end
    if wanted == "note" then
      for _, c in ipairs(find_notes(cache, node, tests).clips) do
        out[#out + 1] = c
      end
    elseif want("clip") then
      local list = wanted == "clip" and api.clip_find(node.id, tests) or api.clip_list(node.id)
      local only = cache.clips
      for _, c in ipairs(list) do
        if not only or only[c.id] then
          out[#out + 1] = {kind = "clip", id = c.id, data = c as Data, parent = node, part = c.part, clip = c.id}
        end
      end
    end
    if want("device") then
      for i, id in ipairs(part_of(node).devices or {}) do
        local d = try(api.device_get, id)
        if d then
          out[#out + 1] = {kind = "device", id = id, data = d as Data, parent = node, part = node.id, index = i}
        end
      end
    end
    if want("lane") then
      for _, l in ipairs(try(api.lane_list, node.id) or {}) do
        out[#out + 1] = {kind = "lane", id = l.id, data = l as Data, parent = node, part = node.id}
      end
    end
  elseif k == "clip" then
    if clip_data(node).kind ~= "midi" then
      return out
    end
    if wanted == "*" or wanted == "note" then
      local notes = find_notes(cache, node.parent, wanted == "note" and tests or NO_TESTS).notes[node.id] or {}
      if wanted == "note" and #out == 0 then
        return notes
      end
      for i = 1, #notes do
        out[#out + 1] = notes[i]
      end
    end
    if wanted == "*" or wanted == "cc" then
      for i, c in ipairs(try(api.clip_controls, node.id) or {}) do
        out[#out + 1] = {
          kind = "cc", id = i, data = c as Data, parent = node, part = node.part, clip = node.id, place = i
        }
      end
    end
  elseif k == "lane" then
    for i, p in ipairs(try(api.lane_points, node.id) or {}) do
      local point: Point = {beat = p[1] or (p as Point).beat, value = p[2] or (p as Point).value}
      out[#out + 1] = {kind = "point", id = i, data = point as Data, parent = node, part = node.part, place = i}
    end
  end
  return out
end

--- Every node of `wanted` kind inside `node`, in the order of the tree.
local function descendants(cache: Cache, node: Node, wanted: string, tests: {FieldTest}, out?: {Node}): {Node}
  out = out or {}
  local list = children(cache, node, wanted, tests)
  local n = #out
  -- Whether the kind of the child before holds `wanted`: the children are
  -- mostly of one kind.
  local kind_before: string
  local inside: boolean
  for i = 1, #list do
    local child = list[i]
    local kind = child.kind as string
    if kind ~= kind_before then
      kind_before, inside = kind, holds(kind, wanted)
    end
    if wanted == "*" or kind == wanted or (wanted == "part" and kind == "group") then
      n = n + 1
      out[n] = child
    end
    if inside then
      descendants(cache, child, wanted, tests, out)
      n = #out
    end
  end
  return out
end

-- Where a node is, as an address --------------------------------------------------

local function clip_of(node: Node): Node
  local at = node
  while at and at.kind ~= "clip" do
    at = at.parent
  end
  return at
end

--- What a note and a controller move have: where they start in the clip.
local record Timed
  start: number
end

--- What a mark or a region is called on screen.
local function label(node: Node): string
  if node.kind == "mark" then
    return paw.marks.label(node.data as MarksModule.Mark)
  end
  return paw.regions.label(node.data as RegionsModule.Region)
end

--- The beat of the song a node starts at, or nil.
local function song_beat(node: Node): number
  local k = node.kind
  if k == "note" or k == "cc" then
    local c = clip_of(node)
    return c and clip_data(c).start + ((node.data as Timed).start or 0)
  elseif k == "clip" then
    return clip_data(node).start
  elseif k == "mark" or k == "region" then
    return (node.data as Pinned).beat
  elseif k == "point" then
    return (node.data as Point).beat
  end
end

--- A node's location, as the quickfix list and `paw.qf.go` take them.
function M.location(node: Node): contracts.Location
  local k = node.kind
  if k == "part" or k == "group" then
    return {uri = A.part(node.id)}
  end
  if k == "clip" then
    return {uri = A.clip(node.id)}
  end
  if k == "note" then
    local d = node.data as types.Note
    if d.id then
      return {uri = A.note(node.clip, d.id)}
    end
    return {uri = A.clip(node.clip), selector = {time = {d.start, d.start}, pitch = {d.pitch, d.pitch}}}
  end
  if k == "cc" then
    local d = node.data as types.Control
    return {
      uri = A.clip(node.clip) .. "/control/" .. tostring(d.type or "cc") .. (d.number and "/" .. d.number or ""),
      selector = {time = {d.start, d.start}},
    }
  end
  if k == "device" then
    return {uri = A.device(node.id)}
  end
  if k == "lane" then
    return {uri = A.lane(node.id)}
  end
  if k == "point" then
    local d = node.data as Point
    return {uri = A.lane(node.parent.id), selector = {time = {d.beat, d.beat}}}
  end
  if k == "mark" or k == "region" then
    local d = node.data as Pinned
    return {
      uri = k == "mark" and A.mark(node.id) or A.region(node.id), selector = {time = {d.beat, d.beat + (d.length or 0)}}
    }
  end
  return {uri = A.project()}
end

local function part_name(node: Node): string
  local at = node
  while at and at.kind ~= "part" and at.kind ~= "group" do
    at = at.parent
  end
  return at and at.data.name or ""
end

--- A node in a few words, for the quickfix list: `C5 vel 100 at 5.1.00 · Violins pizz`.
function M.describe(node: Node): string
  local k = node.kind
  local at = song_beat(node)
  local when = at and paw.time.format(at) or ""
  if k == "note" then
    local d = node.data as types.Note
    local c = clip_of(node)
    local lyric = d.lyric and " “" .. d.lyric .. "”" or ""
    return string.format(
      "%s vel %d len %g%s at %s · %s",
      paw.music.name(d.pitch),
      d.velocity or 0,
      d.length or 0,
      lyric,
      when,
      c and c.data.name or ""
    )
  elseif k == "cc" then
    local d = node.data as types.Control
    return string.format(
      "%s %s = %g at %s · %s",
      tostring(d.type or "cc"),
      tostring(d.number or ""),
      d.value or 0,
      when,
      clip_of(node).data.name
    )
  elseif k == "clip" then
    return string.format("clip %s at %s on %s", node.data.name, when, part_name(node))
  elseif k == "part" or k == "group" then
    return k .. " " .. node.data.name
  elseif k == "device" then
    return string.format("device %s on %s", node.data.name, part_name(node))
  elseif k == "lane" then
    local d = node.data as types.Lane
    return string.format("lane %s on %s", paw.lanes and paw.lanes.name(d) or tostring(d.target), part_name(node))
  elseif k == "point" then
    return string.format("point %g at %s on %s", (node.data as Point).value, when, part_name(node))
  elseif k == "mark" or k == "region" then
    return string.format("%s %s at %s", k, label(node), when)
  end
  return k
end

-- Fields ----------------------------------------------------------------------------

M.fields = registry.new("query_fields", "query fields")
M.marks = registry.new("note_marks", "note marks")

--- Add a field to a kind of node: `get(node)` returns its value (a number,
--- text, a boolean, or a list of texts any of which may match).
---   paw.query.field("note", "channel", function(node) return node.data.meta.channel end)
function M.field(kind: string, name: string, get: Field)
  assert(KIND[kind] or kind == "*", "no kind of node `" .. tostring(kind) .. "`")
  M.fields:put(kind .. " " .. name:lower(), get)
end

local function meta(node: Node): NoteMeta
  local m = node.data.meta
  return type(m) == "table" and m as NoteMeta or {}
end

--- A note's articulations: its attribute's (`paw.attr`: the tag, the name
--- and the code, so `pz`, `pizzicato` and `11.A` all find a pizzicato),
--- the marks that `paw.query.marks` gives (the score's, when the notation
--- extension is loaded) and any named in `meta.articulation` (a name or a
--- list of them). Each name once, sorted.
function M.articulations(node: Node): {string}
  local out: {string} = {}
  local m = meta(node)
  local attr = (node.data as types.Note).attr
  local d = attr and paw.attr.describe(attr)
  if d then
    out[#out + 1] = d.tag
    if d.code then
      -- "Staccato off the string" is found as that and as `staccato`.
      local name = (d.name:match("^[^,]*")):lower()
      out[#out + 1] = d.code
      out[#out + 1] = name
      if name:match("^%S+") ~= name then
        out[#out + 1] = name:match("^%S+")
      end
    end
  end
  local clip = node.parent and node.parent.data as types.Clip
  for source, marks_of in pairs(M.marks:entries()) do
    local ok, marks = pcall(marks_of, node.data as types.Note, clip) as (boolean, M.NoteMarks)
    if not ok then
      api.log("the note marks of " .. source .. ": " .. tostring(marks), "warn")
    end
    for _, name in ipairs(ok and marks and marks.art or {}) do
      out[#out + 1] = name
    end
  end
  local own = m.articulation
  if own is string then
    out[#out + 1] = own
  end
  if own is {string} then
    for _, name in ipairs(own) do
      out[#out + 1] = tostring(name)
    end
  end
  table.sort(out)
  -- The same name from two sources once.
  local once: {string} = {}
  for i, name in ipairs(out) do
    if name ~= out[i - 1] then
      once[#once + 1] = name
    end
  end
  return once
end
local articulations = M.articulations

local function note(n: Node): types.Note
  return n.data as types.Note
end
local function pinned(n: Node): Pinned
  return n.data as Pinned
end

local note_fields: {string: Field} = {
  -- As `paw.ex` reads it, without the item `paw.ex` reads it from.
  pitch = function(n: Node): Value return note(n).pitch end,
  vel = function(n: Node): Value return note(n).velocity end,
  len = function(n: Node): Value return note(n).length end,
  ["end"] = function(n: Node): Value return note(n).start + note(n).length end,
  at = function(n: Node): Value return song_beat(n) end,
  bar = function(n: Node): Value return paw.time.bar_of(song_beat(n)) end,
  lyric = function(n: Node): Value return (n.data as types.Note).lyric end,
  art = function(n: Node): Value return articulations(n) end,
  channel = function(n: Node): Value return meta(n).channel or 1 end,
}
--- The fields that the kernel can read in place of a function here, by
--- `kind name`, with what they hold. The kernel reads one only while its
--- function is the one of this module (`CORE`), or, for a field of the
--- kernel's table (`velocity`), while no function reads it.
local KERNEL_FIELD: {string: string} = {
  ["note pitch"] = "number",
  ["note vel"] = "number",
  ["note velocity"] = "number",
  ["note len"] = "number",
  ["note length"] = "number",
  ["note start"] = "number",
  ["note end"] = "number",
  ["note at"] = "number",
  ["note lyric"] = "text",
  ["clip name"] = "text",
  ["clip start"] = "number",
  ["clip length"] = "number",
  ["clip end"] = "number",
  ["clip kind"] = "text",
  ["clip notes"] = "number",
  ["clip muted"] = "truth",
}
--- The functions of this module for the fields of `KERNEL_FIELD`.
local CORE: {string: Field} = {}

for name, get in pairs(note_fields) do
  M.field("note", name, get)
  CORE["note " .. name] = get
end
local clip_fields: {string: Field} = {
  name = function(n: Node): Value return clip_data(n).name end,
  ["end"] = function(n: Node): Value return clip_data(n).start + clip_data(n).length end,
  bar = function(n: Node): Value return paw.time.bar_of(clip_data(n).start) end,
  notes = function(n: Node): Value return clip_data(n).note_count end,
  muted = function(n: Node): Value return clip_data(n).muted end,
  part = function(n: Node): Value return part_name(n) end,
}
for name, get in pairs(clip_fields) do
  M.field("clip", name, get)
  CORE["clip " .. name] = get
end
for _, kind in ipairs({"part", "group"}) do
  M.field(kind, "index", function(n: Node): Value return n.index end)
  M.field(kind, "group", function(n: Node): Value return n.kind == "group" end)
  M.field(kind, "devices", function(n: Node): Value return #(part_of(n).devices or {}) end)
end
for _, kind in ipairs({"mark", "region"}) do
  M.field(kind, "name", function(n: Node): Value return label(n) end)
  M.field(kind, "start", function(n: Node): Value return pinned(n).beat end)
  M.field(kind, "end", function(n: Node): Value return pinned(n).beat + (pinned(n).length or 0) end)
  M.field(kind, "bar", function(n: Node): Value return paw.time.bar_of(pinned(n).beat) end)
end
M.field("mark", "letter", function(n: Node): Value return pinned(n).letter end)
M.field("mark", "kind", function(n: Node): Value return pinned(n).kind end)
M.field("mark", "note", function(n: Node): Value return pinned(n).note end)
M.field("mark", "held", function(n: Node): Value return pinned(n).seconds ~= nil end)
M.field("device", "index", function(n: Node): Value return n.index end)
M.field("device", "part", function(n: Node): Value return part_name(n) end)
M.field(
  "lane",
  "name",
  function(n: Node): Value
    local l = n.data as types.Lane
    return paw.lanes and paw.lanes.name(l) or tostring(l.target)
  end
)
M.field("lane", "points", function(n: Node): Value return (n.data as types.Lane).point_count end)
M.field("cc", "at", function(n: Node): Value return song_beat(n) end)
M.field("point", "at", function(n: Node): Value return song_beat(n) end)
M.field("*", "comment", function(n: Node): Value return meta(n).comment end)

-- The level `paw.ex` gives its fields.
local EX_LEVEL: {string: contracts.ExLevel} = {note = "note", clip = "clip", part = "part", group = "part"}

-- What `paw.ex` reads of each node, made when first asked for, and kept
-- in the node for the other tests of the query.
local record Kept
  ex_item: ExItem
end

--- What `paw.ex` reads its fields from: `{ kind, part, clip, note, place, at }`.
local function ex_item(node: Node): ExItem
  local kept = node as Kept
  if kept.ex_item then
    return kept.ex_item
  end
  local level = EX_LEVEL[node.kind]
  local item: ExItem = {kind = level, part = node.part}
  if level == "note" then
    item.clip, item.note, item.place, item.at = clip_data(clip_of(node)), note(node), node.place, song_beat(node)
  elseif level == "clip" then
    item.clip, item.at = clip_data(node), clip_data(node).start
  else
    item.at = 0
  end
  kept.ex_item = item
  return item
end

--- How a field of a kind of node is read: `name` in lower case.
local function getter(kind: string, name: string): Field
  local own = M.fields:get(kind .. " " .. name) or (kind == "group" and M.fields:get("part " .. name))
  if own then
    return own
  end
  local ex = paw.ex and paw.ex.fields:get(name)
  if ex and ex.level == EX_LEVEL[kind] then
    local ex_get = ex.get
    return function(node: Node): Value return ex_get(ex_item(node)) end
  end
  local any_kind = M.fields:get("* " .. name)
  if any_kind then
    return any_kind
  end
  return function(node: Node): Value
    local v = (node.data as {string: Value})[name]
    if type(v) == "table" then
      return nil
    end
    return v
  end
end

--- The fields that `paw.api` gives each kind, for the names of `field_names`.
local API_FIELDS: {string: {string}} = {
  note = {"pitch", "velocity", "start", "length"},
  clip = {"name", "start", "length", "kind", "file"},
  part = {"name", "volume", "pan", "mute", "solo"},
  group = {"name", "volume", "pan", "mute", "solo"},
}

--- The names of the fields that a test of the kind `kind` can read,
--- sorted: those that `paw.api` gives, those of `paw.query.field`, and
--- those of `paw.ex.field` at the level of the kind.
function M.field_names(kind: string): {string}
  local seen: {string: boolean} = {}
  for _, name in ipairs(API_FIELDS[kind] or {}) do
    seen[name] = true
  end
  for key in pairs(M.fields:entries()) do
    local of, name = key:match("^(%S+) (.+)$")
    if of == kind or of == "*" or (kind == "group" and of == "part") then
      seen[name] = true
    end
  end
  local level = EX_LEVEL[kind]
  local ex = paw.ex and paw.ex.fields
  if level and ex then
    for name, spec in pairs(ex:entries()) do
      if spec.level == level then
        seen[name] = true
      end
    end
  end
  local out: {string} = {}
  for name in pairs(seen) do
    out[#out + 1] = name
  end
  table.sort(out)
  return out
end

--- What the field `name` of the kind `kind` holds, when the kernel reads
--- it as a test here would: "number", "text" or "truth".
local function kernel_field(kind: string, name: string): string
  local key = kind .. " " .. name
  local value_kind = KERNEL_FIELD[key]
  if not value_kind then
    return nil
  end
  local own = M.fields:get(key)
  if own then
    return own == CORE[key] and value_kind or nil
  end
  local ex = paw.ex and paw.ex.fields:get(name)
  if (ex and ex.level == EX_LEVEL[kind]) or M.fields:get("* " .. name) then
    return nil
  end
  return value_kind
end

--- A node's field, or nil: `name` in lower case.
local function get(node: Node, name: string): Value
  return getter(node.kind, name)(node)
end

--- A node's field, or nil.
function M.get(node: Node, name: string): Value
  return get(node, name:lower())
end

-- Reading a query -------------------------------------------------------------------

local pitch_word = music.pitch_word

local OPS = {"!=", "<=", ">=", "~=", "^=", "$=", "*=", "=", "<", ">"}

local function number_of(text: string): number | boolean
  local n = tonumber(text)
  if n then
    return n
  end
  local a, b = text:match("^(%d+)/(%d+)$")
  if a and tonumber(b) > 0 then
    return 4 * tonumber(a) / tonumber(b)
  end
  if text == "true" or text == "yes" then
    return true
  end
  if text == "false" or text == "no" then
    return false
  end
end

local function compare(op: string, got: number, want: number): boolean
  if op == "=" then
    return math.abs(got - want) < 1e-6
  end
  if op == "!=" then
    return math.abs(got - want) >= 1e-6
  end
  if op == "<" then
    return got < want - 1e-6
  end
  if op == "<=" then
    return got <= want + 1e-6
  end
  if op == ">" then
    return got > want + 1e-6
  end
  if op == ">=" then
    return got >= want - 1e-6
  end
end

--- A test of one value against what a field holds.
local type ValueTest = function(v: Scalar): boolean

--- The names that the kernel gives the operators (`types.TestOp`).
local KERNEL_OP: {string: types.TestOp} = {
  ["="] = "eq",
  ["!="] = "ne",
  ["<"] = "lt",
  ["<="] = "le",
  [">"] = "gt",
  [">="] = "ge",
  ["^="] = "prefix",
  ["$="] = "suffix",
  ["*="] = "contains",
}
local TEXT_OP: {string: boolean} = {["^="] = true, ["$="] = true, ["*="] = true}

--- A test of one value against what a field holds, and the value as the
--- kernel reads it (nil for a regular expression).
local function value_test(field: string, op: string, text: string, whole: string): ValueTest, types.TestValue
  if op == "~=" then
    local re, err = paw.regex.try(text)
    if not re then
      fail("%s", err)
    end
    return function(v: Scalar): boolean return v ~= nil and re:find(tostring(v)) ~= nil end
  end
  local low = text:lower()
  local value: types.TestValue = {text = low}
  if TEXT_OP[op] then
    return function(v: Scalar): boolean
      if v == nil then
        return false
      end
      local s = tostring(v):lower()
      if op == "^=" then
        return s:sub(1, #low) == low
      end
      if op == "$=" then
        return #low <= #s and s:sub(-#low) == low
      end
      return s:find(low, 1, true) ~= nil
    end, value
  end
  if field == "pitch" then
    local p = pitch_word(text)
    if not p then
      fail("`%s`: `%s` is not a pitch (`c4`, `c#4`, `c`, `60`)", whole, text)
    end
    if p.class then
      if op ~= "=" and op ~= "!=" then
        fail("`%s`: compare a pitch in any octave with `=` or `!=`", whole)
      end
      value.class = p.class
      return function(v: Scalar): boolean return v is number and ((v % 12 == p.class) == (op == "=")) end, value
    end
    value.pitch = p.pitch
    return function(v: Scalar): boolean return v is number and compare(op, v, p.pitch) end, value
  end
  local n = number_of(text)
  if n is boolean then
    if op ~= "=" and op ~= "!=" then
      fail("`%s`: compare true or false with `=` or `!=`", whole)
    end
    value.truth = n
    return function(v: Scalar): boolean return ((v and v ~= 0) and true or false) == n == (op == "=") end, value
  end
  local num = n as number
  value.number = num
  return function(v: Scalar): boolean
    if v is number and num then
      return compare(op, v, num)
    end
    if op == "=" or op == "!=" then
      return (v ~= nil and tostring(v):lower() == low) == (op == "=")
    end
    -- Text compared in order, as a dictionary would.
    if v == nil or num then
      return false
    end
    local s = tostring(v):lower()
    if op == "<" then
      return s < low
    elseif op == "<=" then
      return s <= low
    elseif op == ">" then
      return s > low
    end
    return s >= low
  end, value
end

--- What a test reads and compares, for the kernel: its field, its
--- operator, and its values (none for a regular expression).
local record Described
  field: string
  op: string
  values: {types.TestValue}
end

--- Each test of `test_of` with what it reads, for the kernel. The keys go
--- with the tests.
local DESCRIBED: {Test: Described} = setmetatable({}, {__mode = "k"} as metatable<{Test: Described}>)

--- Whether the kernel can run a test of a field that holds a value of
--- `value_kind`: it reads no number as text, and runs no regular
--- expression.
local function kernel_can(d: Described, value_kind: string): boolean
  if d.op == "~=" then
    return false
  end
  if value_kind ~= "number" or d.op == "set" or d.op == "unset" then
    return true
  end
  if TEXT_OP[d.op] then
    return false
  end
  for _, v in ipairs(d.values) do
    if not (v.number or v.truth ~= nil or v.pitch or v.class) then
      return false
    end
  end
  return true
end

--- The test `d` as the kernel runs it on a node of the kind `kind`, or nil
--- when it must run here.
local function kernel_test(d: Described, kind: string): FieldTest
  local value_kind = d and kernel_field(kind, d.field)
  if not value_kind or not kernel_can(d, value_kind) then
    return nil
  end
  local op = (d.op == "set" or d.op == "unset") and d.op as types.TestOp or KERNEL_OP[d.op]
  return {field = d.field as types.TestField, op = op, values = d.values}
end

--- A test of a node: `field`, `!field`, or `field op value|value`.
local function test_of(text: string, whole: string): Test
  text = text:match("^%s*(.-)%s*$")
  if text == "" then
    fail("`%s`: an empty test", whole)
  end
  local neg, bare = text:match("^(!?)([%a_][%w_]*)$")
  if bare then
    local function bare_test(node: Node): boolean
      local got = M.get(node, bare)
      local v: Scalar
      if got is {string} then
        v = #got > 0
      else
        v = got
      end
      local set = v ~= nil and v ~= false and v ~= 0 and v ~= ""
      return set ~= (neg == "!")
    end
    DESCRIBED[bare_test] = {field = bare:lower(), op = neg == "!" and "unset" or "set", values = {}}
    return bare_test
  end
  local name, rest = text:match("^([%a_][%w_]*)%s*(.*)$")
  if not name then
    fail("`%s`: a test is a field, an operator and a value: `pitch>=c5`", whole)
  end
  local op: string
  for _, o in ipairs(OPS) do
    if rest:sub(1, #o) == o then
      op = o
      break
    end
  end
  if not op then
    fail("`%s`: `%s` needs an operator: = != < <= > >= ~= ^= $= *=", whole, name)
  end
  local value = rest:sub(#op + 1):match("^%s*(.-)%s*$")
  local quoted = value:match('^"(.*)"$') or value:match("^'(.*)'$")
  -- `a|b` is either, but inside quotes and in a regular expression `|` is its own.
  local alts: {ValueTest} = {}
  local values: {types.TestValue} = {}
  if quoted or op == "~=" then
    alts[1], values[1] = value_test(name:lower(), op, quoted or value, whole)
  else
    for part in value:gmatch("[^|]+") do
      alts[#alts + 1], values[#values + 1] = value_test(name:lower(), op, part, whole)
    end
  end
  if #alts == 0 then
    fail("`%s`: `%s` needs a value", whole, name)
  end
  -- With `!=` every value must differ; else any one may match.
  local all = op == "!="
  local lower = name:lower()
  local function one(v: Scalar): boolean
    for i = 1, #alts do
      local ok = alts[i](v)
      if all and not ok then
        return false
      end
      if not all and ok then
        return true
      end
    end
    return all
  end
  -- How the field is read, found again only for another kind of node: a
  -- query tests the many notes of a project one after the other.
  local kind_now: string
  local read: Field
  local function field_test(node: Node): boolean
    if (node.kind as string) ~= kind_now then
      kind_now, read = node.kind, getter(node.kind, lower)
    end
    local v = read(node)
    if v is {string} then
      if all then
        for _, x in ipairs(v) do
          if not one(x) then
            return false
          end
        end
        return true
      end
      for _, x in ipairs(v) do
        if one(x) then
          return true
        end
      end
      return false
    end
    return one(v)
  end
  DESCRIBED[field_test] = {field = lower, op = op, values = values}
  return field_test
end

--- Split `text` at `sep` (a character) where it is not inside brackets,
--- parentheses or quotes.
local function split_top(text: string, sep: string): {string}
  local out: {string} = {}
  local depth, at = 0, 1
  local quote: string = nil
  for i = 1, #text do
    local c = text:sub(i, i)
    if quote then
      if c == quote then
        quote = nil
      end
    elseif c == '"' or c == "'" then
      quote = c
    elseif c == "[" or c == "(" then
      depth = depth + 1
    elseif c == "]" or c == ")" then
      depth = depth - 1
    elseif c == sep and depth == 0 then
      out[#out + 1] = text:sub(at, i - 1)
      at = i + 1
    end
  end
  out[#out + 1] = text:sub(at)
  return out
end

local parse_selector: function(text: string, whole: string): {Step}

--- One step: `kind[test][test]:has(query)`.
local function parse_step(text: string, whole: string): Step
  local kind, rest = text:match("^([%a_%*][%w_]*)(.*)$")
  if not kind then
    fail("`%s`: a step starts with a kind: %s or *", whole, table.concat(M.KINDS, " "))
  end
  kind = kind:lower()
  if kind ~= "*" and not KIND[kind] then
    fail("`%s`: no kind `%s` (%s, or *)", whole, kind, table.concat(M.KINDS, " "))
  end
  local tests: {Test | Has} = {}
  while rest ~= "" do
    if rest:sub(1, 1) == "[" then
      local depth = 0
      local close: integer = nil
      local quote: string = nil
      for i = 1, #rest do
        local c = rest:sub(i, i)
        if quote then
          if c == quote then
            quote = nil
          end
        elseif c == '"' or c == "'" then
          quote = c
        elseif c == "[" then
          depth = depth + 1
        elseif c == "]" then
          depth = depth - 1
          if depth == 0 then
            close = i
            break
          end
        end
      end
      if not close then
        fail("`%s`: a `[` is not closed", whole)
      end
      for _, part in ipairs(split_top(rest:sub(2, close - 1), ",")) do
        tests[#tests + 1] = test_of(part, whole)
      end
      rest = rest:sub(close + 1)
    elseif rest:sub(1, 5) == ":has(" then
      local depth = 0
      local close: integer = nil
      for i = 5, #rest do
        local c = rest:sub(i, i)
        if c == "(" then
          depth = depth + 1
        elseif c == ")" then
          depth = depth - 1
          if depth == 0 then
            close = i
            break
          end
        end
      end
      if not close then
        fail("`%s`: `:has(` is not closed", whole)
      end
      local inner = parse_selector(rest:sub(6, close - 1), whole)
      tests[#tests + 1] = {has = inner}
      rest = rest:sub(close + 1)
    else
      fail("`%s`: after `%s`, `[test]` or `:has(query)`, not `%s`", whole, kind, rest)
    end
  end
  return {kind = kind, tests = tests}
end

--- A chain of steps joined by `>` (right inside) and spaces (anywhere inside).
parse_selector = function(text: string, whole: string): {Step}
  local steps: {Step} = {}
  local comb = " "
  local i, n = 1, #text
  while i <= n do
    local c = text:sub(i, i)
    if c:match("%s") then
      i = i + 1
    elseif c == ">" then
      if #steps == 0 then
        fail("`%s`: `>` with nothing before it", whole)
      end
      comb = ">"
      i = i + 1
    else
      -- A step runs to the next space or `>` outside brackets and quotes.
      local depth, j = 0, i
      local quote: string = nil
      while j <= n do
        local ch = text:sub(j, j)
        if quote then
          if ch == quote then
            quote = nil
          end
        elseif ch == '"' or ch == "'" then
          quote = ch
        elseif ch == "[" or ch == "(" then
          depth = depth + 1
        elseif ch == "]" or ch == ")" then
          depth = depth - 1
        elseif depth == 0 and (ch:match("%s") or ch == ">") then
          break
        end
        j = j + 1
      end
      local step = parse_step(text:sub(i, j - 1), whole)
      step.comb = comb
      steps[#steps + 1] = step
      comb = " "
      i = j
    end
  end
  if #steps == 0 then
    fail("`%s`: an empty query", whole)
  end
  if comb == ">" then
    fail("`%s`: `>` with nothing after it", whole)
  end
  return steps
end

--- A step from the table form: `{ "clip", name = "~= pizz", function(node) end }`.
local function table_step(t: TableStep, whole: string): Step
  local step = parse_step(tostring(t[1] or "*"), whole)
  for key, v in pairs(t as {string | integer: Scalar | Test}) do
    if key is string then
      local text = tostring(v)
      local op: string = nil
      for _, o in ipairs(OPS) do
        if text:sub(1, #o) == o then
          op = o
          break
        end
      end
      if v is boolean or v is number or not op then
        text = "=" .. text
      end
      step.tests[#step.tests + 1] = test_of(key .. text, whole)
    elseif v is Test then
      step.tests[#step.tests + 1] = v
    end
  end
  return step
end

--- Read a query (text or the table form) once, to run it often. Raises an
--- error that says what is wrong with it.
function M.parse(q: Query): QueryTable
  if q is QueryTable and q.selectors then
    return q
  end
  local selectors: {{Step}} = {}
  if q is string then
    for _, part in ipairs(split_top(q, ",")) do
      if part:match("%S") then
        selectors[#selectors + 1] = parse_selector(part, q)
      end
    end
    if #selectors == 0 then
      fail("an empty query")
    end
  elseif q is QueryTable then
    local steps: {Step} = {}
    local comb = " "
    for _, s in ipairs(q) do
      if s == ">" then
        comb = ">"
      else
        local step = s is TableStep and table_step(s, "query") or parse_step(tostring(s), tostring(s))
        step.comb, comb = comb, " "
        steps[#steps + 1] = step
      end
    end
    if #steps == 0 then
      fail("an empty query")
    end
    selectors[1] = steps
  else
    fail("a query is text or a table")
  end
  return {selectors = selectors, text = q is string and q or nil}
end

-- Running a query --------------------------------------------------------------------

local function key_of(node: Node): string
  return node.kind
    .. ":"
    .. tostring(node.clip or node.part or "")
    .. ":"
    .. tostring(node.id)
    .. ":"
    .. tostring(node.place or "")
end

local run_steps: function(cache: Cache, steps: {Step}, from: {Node}, first?: boolean): {Node}

--- The tests of a step of notes or clips, split once a run: the kernel
--- runs those it can on the notes and clips it gives (`children`), and
--- the others run here. A step of another kind runs all here.
local function split(cache: Cache, step: Step): Split
  local s = cache.splits[step]
  if s then
    return s
  end
  s = {kernel = {}, here = {}}
  for _, t in ipairs(step.tests) do
    local test: FieldTest
    if (step.kind == "note" or step.kind == "clip") and not (t is Has) then
      test = kernel_test(DESCRIBED[t as Test], step.kind)
    end
    if test then
      s.kernel[#s.kernel + 1] = test
    else
      s.here[#s.here + 1] = t
    end
  end
  cache.splits[step] = s
  return s
end

local function passes(cache: Cache, step: Step, node: Node): boolean
  if step.kind ~= "*" and (node.kind as string) ~= step.kind and not (step.kind == "part" and node.kind == "group") then
    return false
  end
  local tests = split(cache, step).here
  for i = 1, #tests do
    local t = tests[i]
    if t is Has then
      if #run_steps(cache, t.has, {node}, true) == 0 then
        return false
      end
    elseif not t(node) then
      return false
    end
  end
  return true
end

--- Run a chain of steps from the nodes `from`; with `first`, stop at the first found.
run_steps = function(cache: Cache, steps: {Step}, from: {Node}, first?: boolean): {Node}
  local set = from
  for _, step in ipairs(steps) do
    -- What is inside one node is found once; from several, a node inside
    -- two of them (a group and its member) would be found twice.
    local out: {Node} = {}
    local seen: {string: boolean} = #set > 1 and {} or nil
    for i_node = 1, #set do
      local node = set[i_node]
      local tests = split(cache, step).kernel
      local found = step.comb == ">" and children(cache, node, step.kind, tests)
        or descendants(cache, node, step.kind, tests)
      for i_child = 1, #found do
        local child = found[i_child]
        local key = seen and key_of(child)
        if not (seen and seen[key]) and passes(cache, step, child) then
          if seen then
            seen[key] = true
          end
          out[#out + 1] = child
          if first and step == steps[#steps] then
            return out
          end
        end
      end
    end
    set = out
    if #set == 0 then
      break
    end
  end
  return set
end

-- A node's location is made when it is first asked for: most of a hundred
-- thousand notes found are never gone to.
local lazy: metatable<Node> = {
  __index = function(node: Node, key: string): contracts.Location
    if key == "location" then
      local loc = M.location(node)
      rawset(node as {string: contracts.Location}, "location", loc)
      return loc
    end
  end,
}

--- Every node a query finds, in the order of the tree (each query of a
--- list of them in turn, none twice). `opts.clips` (a set of ids) keeps
--- the query to those clips and their notes, as a selection does.
---   for _, n in ipairs(paw.query("note[pitch>=c6]")) do print(n.data.pitch) end
function M.run(q: Query, opts?: RunOptions): {Node}
  local parsed = M.parse(q)
  local only = opts and opts.clips
  local cache: Cache = {clips = only, splits = {}, notes = {}}
  if only then
    cache.clip_list = {}
    for id in pairs(only) do
      cache.clip_list[#cache.clip_list + 1] = id
    end
  end
  local root: Node = {kind = "project", data = {}}
  local out: {Node} = {}
  local seen: {string: boolean} = #parsed.selectors > 1 and {} or nil
  for _, steps in ipairs(parsed.selectors) do
    for _, node in ipairs(run_steps(cache, steps, {root})) do
      local key = seen and key_of(node)
      if not (seen and seen[key]) then
        if seen then
          seen[key] = true
        end
        out[#out + 1] = setmetatable(node, lazy)
      end
    end
  end
  return out
end

--- The nodes as quickfix entries.
function M.entries(nodes: {Node}): {QfModule.Item}
  local out: {QfModule.Item} = {}
  for i, node in ipairs(nodes) do
    out[i] = {location = node.location or M.location(node), text = M.describe(node)}
  end
  return out
end

--- Select the items that a query finds, where paw can select them. These
--- are its clips in the arrange view, and its notes in the piano roll (the
--- notes of each clip). Put all found items in the quickfix list (the location list
--- of the window with `opts.loc`). Returns the nodes.
function M.select(q: Query, opts?: SelectOptions): {Node}
  opts = opts or {}
  local nodes = M.run(q)
  local title = (opts.title or "select") .. " " .. (q is string and q or "")
  paw.qf.set(M.entries(nodes), {title = title, win = opts.loc or nil, source = "query"})
  if opts.choose == false then
    return nodes
  end
  local clips: {contracts.ObjectRef} = {}
  local notes: {contracts.ObjectRef} = {}
  local first_note: Node
  for _, node in ipairs(nodes) do
    if node.kind == "clip" then
      clips[#clips + 1] = {kind = "clip", id = node.id, owner = node.part}
    elseif node.kind == "note" then
      notes[#notes + 1] = {kind = "note", id = (node.data as types.Note).id, owner = node.clip}
      first_note = first_note or node
    end
  end
  if #notes > 0 then
    paw.qf.go({location = first_note.location})
    paw.frontend.choose("note", notes)
  elseif #clips > 0 then
    paw.frontend.choose("clip", clips)
  end
  api.ui_redraw()
  return nodes
end

return setmetatable(M, {__call = function(_: M, q: Query): {Node} return M.run(q) end} as metatable<M>)
