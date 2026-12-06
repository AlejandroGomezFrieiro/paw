--- The selection: an ordered set of members in one window, with one
--- primary member. A member is a range (rows and a stretch of time, of the
--- shape `char`, `line` or `block`) or an object (a clip, a note, or a kind
--- that an extension declares with `kind`). One set holds one family.
---
--- A set lives on the subject of an editor while `paw.opt.editor_follow`
--- is on (each window of an editor of that clip shows it), else on the
--- window. The last set, for `gv`, lives in the same place. The kernel
--- keeps the sets, for each seat (`paw.api.selection_open` and the other
--- `selection_` functions): this module reads them there and keeps a copy
--- until they change. The project does not save a set, and a change of the
--- set is no undo step. The kernel tells a change of the open set to the
--- listeners of `selection.changed` at the end of the turn, and calls no
--- Lua when there is no listener.
---
--- This module owns the region of visual mode: the range that grows with
--- the cursor, from its fixed end to the cell of the cursor. The keymap
--- asks it for the set that an operator acts on.
local api = require("paw.api")
local events = require("paw.events")
local registry = require("paw.registry")
local options = require("paw.options")
local marks = require("paw.keymap.marks")
local timegrid = require("paw.timegrid")
local type contracts = require("paw.contracts")
local type partial = require("paw.partial")
local type types = require("paw.types")
local type UtilModule = require("paw.util")

local type Region = contracts.Region
local type Selection = contracts.Selection
local type Member = contracts.Member
local type ObjectRef = contracts.ObjectRef
local type Grid = contracts.Grid
local type Window = contracts.Window
local type SelectionKind = contracts.SelectionKind

local record Ui
  focused: string
end
local record Layout
  current: function(): Window
end
local record Editor
  subject_of: function(win: Window): integer
end
local record Keymap
  mode: string
end
local record Paw is partial.Paw
  ui: Ui
  layout: Layout
  editor: Editor
  keymap: Keymap
  util: UtilModule
end
local paw = (_G as {string: Paw}).paw

--- The text object that made the range that grows: the mapping (`key`),
--- its count, where it was asked from (`row`, `col`), where it left the
--- cursor (`at_row`, `at_col`) and where the thing ends (`finish`). The
--- same text object again from there takes in one more.
local record Made
  key: string
  count: integer
  row: number
  col: number
  at_row: number
  at_col: number
  finish: number
end

--- The range that grows with the cursor: its shape (`v`, `V` or `b`) and
--- its fixed end.
local record Grow
  shape: string
  row: number
  col: number
end

--- A set as a place keeps it: the members that stay (`members`, in the
--- order of the view), the primary one among them (nil when the range
--- that grows is the primary member), the range that grows, and the text
--- object that made the set last (`made`). A closed set also keeps where
--- the cursor was (`row`, `col`).
local record Open
  view: string
  family: contracts.SelectionFamily
  kind: string
  members: {Member}
  primary: Member
  grow: Grow
  made: Made
  row: number
  col: number
end

--- The place that holds a set, as the kernel names it (`place`), and as
--- a key of the copies of this module (`key`).
local record Where
  place: types.SelectionPlace
  key: string
end

--- The event `selection.kind`: a kind of object was declared.
local record Declared
  name: string
  view: string
end

local record M
  type Declared = Declared
  type Made = Made
  type Saved = Open
  --- The kinds of objects, by name (`kind`).
  kinds: {string: SelectionKind}
  --- The event `selection.kind`: a kind of object was declared (`name`, and `view` its view).
  declared: events.Event<Declared>
  --- True while `with` runs a function.
  within: function(): boolean
  go: function(member: Member)
  clear: function(win?: Window)
end

M.declared = events.event("selection.kind")
M.kinds = {}

--- The main kind of each view: the first that names it.
local mains: {string: string} = {}
--- The kinds of each view, in the order they were declared.
local by_view: {string: {string}} = {}
--- The extension that declared each kind; nil for the core's.
local owners: {string: string} = {}

--- The set that `with` names while its function runs.
local ranged: Selection

local SHAPES: {string: contracts.MemberShape} = {v = "char", V = "line", b = "block"}

local function focused(): string
  return paw.ui and paw.ui.focused
end

--- The place of the set of `win` (the window with the keys when nil): the
--- clip of an editor while `editor_follow` is on, else the window. A view
--- with no window (a float) is a place of its own.
local function place(win?: Window): Where
  local view = focused()
  if not win then
    local cur = paw.layout and paw.layout.current()
    if not (cur and cur.view == view) then
      return {place = {view = tostring(view)}, key = "view " .. tostring(view)}
    end
    win = cur
  end
  local clip = options.opt.editor_follow and paw.editor and paw.editor.subject_of(win)
  if clip then
    return {place = {clip = clip}, key = "clip " .. clip}
  end
  return {place = {window = win.id}, key = "win " .. tostring(win.id)}
end

--- A set as the kernel gives it, with its primary member as a member.
local function decode(set: types.SelectionSet): Open
  if not set then
    return nil
  end
  local members = set.members as {Member}
  return {
    view = set.view,
    family = set.family as contracts.SelectionFamily,
    kind = set.kind,
    members = members,
    primary = set.primary and members[set.primary],
    grow = set.grow as Grow,
    made = set.made as Made,
    row = set.row,
    col = set.col,
  }
end

--- The place of the primary member of `open` in its members, or nil.
local function primary_at(open: Open): integer
  local primary = open.primary
  if not primary then
    return nil
  end
  for i, m in ipairs(open.members) do
    if m == primary then
      return i
    end
  end
end

--- All of `open` but its members, for the kernel.
local function head_of(open: Open): types.SelectionHead
  return {
    view = open.view,
    family = open.family as types.SelectionFamily,
    kind = open.kind,
    primary = primary_at(open),
    grow = open.grow as types.SelectionGrow,
    made = open.made as types.SelectionMade,
    row = open.row,
    col = open.col,
  }
end

--- A set for the kernel: its primary member as a place in `members`.
local function encode(open: Open): types.SelectionSet
  if not open then
    return nil
  end
  return {
    view = open.view,
    family = open.family as types.SelectionFamily,
    kind = open.kind,
    members = open.members as {types.SelectionMember},
    primary = primary_at(open),
    grow = open.grow as types.SelectionGrow,
    made = open.made as types.SelectionMade,
    row = open.row,
    col = open.col,
  }
end

--- What this module read of the sets of the kernel, by the key of the
--- place, at the revision `revision` of the sets: the open set (`opens`,
--- and `open_read` for a place without one) and the last sets. A table is
--- in one of the two caches only, and never in a set that `get` or `last`
--- gives: a put of one kind forgets the cache of the other kind, so a
--- change of a set in place cannot reach a set that the kernel keeps
--- apart.
local revision = -1
local opens: {string: Open} = {}
local open_read: {string: boolean} = {}
local lasts: {string: Open} = {}
local last_read: {string: boolean} = {}

--- Forget the copies when the sets changed in the kernel.
local function fresh()
  local now = api.selection_revision()
  if now ~= revision then
    revision, opens, open_read, lasts, last_read = now, {}, {}, {}, {}
  end
end

--- The open set, when `at` holds it.
local function open_at(at: Where): Open
  fresh()
  if not open_read[at.key] then
    opens[at.key], open_read[at.key] = decode(api.selection_open(at.place)), true
  end
  return opens[at.key]
end

--- The last set of `at`.
local function last_at(at: Where): Open
  fresh()
  if not last_read[at.key] then
    lasts[at.key], last_read[at.key] = decode(api.selection_last(at.place)), true
  end
  return lasts[at.key]
end

--- Make `open` the open set, in `at`: a set open in another place closes.
--- A nil `open` closes the set of `at`.
local function put_open(at: Where, open: Open)
  revision = api.selection_put(at.place, encode(open))
  opens, open_read = {[at.key] = open}, {[at.key] = true}
  lasts, last_read = {}, {}
end

--- Tell the kernel of a change of the open set `open` of `at` that keeps
--- its members, or changes them only by `splice`: a key of visual mode
--- sends what it changed, not each member of a large set.
local function put_change(at: Where, open: Open, splice?: types.MemberSplice)
  revision = api.selection_change(at.place, head_of(open), splice)
  opens, open_read = {[at.key] = open}, {[at.key] = true}
  lasts, last_read = {}, {}
end

--- Make `set` the last set of `at`, or forget it.
local function put_last(at: Where, set: Open)
  revision = api.selection_last_put(at.place, encode(set))
  lasts[at.key], last_read[at.key] = set, true
  opens, open_read = {}, {}
end

--- A copy of the member `m` that shares no table with it.
local function copy_member(m: Member): Member
  local r, ref = m.region, m.ref
  return {
    region = r
      and {
        view = r.view,
        kind = r.kind,
        r0 = r.r0,
        r1 = r.r1,
        c0 = r.c0,
        c1 = r.c1,
        made = r.made,
        scope = paw.util.copy(r.scope),
        entire = r.entire,
      },
    ref = ref and {kind = ref.kind, id = ref.id, owner = ref.owner},
  }
end

local function copy_members(members: {Member}): {Member}
  local out: {Member} = {}
  for i, m in ipairs(members) do
    out[i] = copy_member(m)
  end
  return out
end

--- A copy of the set `open` that shares no table with it.
local function cloned(open: Open): Open
  if not open then
    return nil
  end
  local members = copy_members(open.members)
  local primary: Member
  for i, m in ipairs(open.members) do
    if m == open.primary then
      primary = members[i]
    end
  end
  local grow = open.grow
  return {
    view = open.view,
    family = open.family,
    kind = open.kind,
    members = members,
    primary = primary,
    grow = grow and {shape = grow.shape, row = grow.row, col = grow.col},
    made = paw.util.copy(open.made),
    row = open.row,
    col = open.col,
  }
end

--- The region from the corner `r`, `c` to the corner `r2`, `c2` in the
--- focused view, of the shape `kind`.
function M.region(r: number, c: number, r2: number, c2: number, kind: string): Region
  return {
    view = focused(),
    kind = kind,
    r0 = math.min(r, r2),
    r1 = math.max(r, r2),
    c0 = math.min(c, c2),
    c1 = math.max(c, c2),
  }
end

--- The region that the range `grow` covers with the cursor at `row`,
--- `col`. The cell of the later end is in it, as Vim takes in the
--- character under the cursor: the region ends at the end of that cell
--- (`grid.cell`), or one step of the grid later. When the view tells the
--- size of the thing there (`grid.extent`), the region ends at the later of
--- the two. A text object that the cursor did not leave ends the region
--- where the object ends.
local function grown(grow: Grow, made: Made, view: string, g: Grid, row: number, col: number): Region
  local out = M.region(grow.row, grow.col, row, col, SHAPES[grow.shape])
  out.view, out.made = view, "selection"
  if out.kind == "line" then
    return out
  end
  local later = math.max(grow.col, col)
  if made and row == made.at_row and col == made.at_col then
    out.c1, out.made = math.max(later, made.finish), "object"
    return out
  end
  local finish = g.cell and g.cell(later)
  out.c1 = finish and finish > later and finish or later + g.step()
  if g.extent then
    local last_row = col >= grow.col and row or grow.row
    out.c1 = math.max(out.c1, g.extent(last_row, later) or out.c1)
  end
  return out
end

--- The order of the members of a set, which the kernel keeps too: by
--- start, then row, then the thing (its kind, id and owner). Two things
--- at one place keep one order, so a splice names the same member on
--- both sides.
local function before(a: Member, b: Member): boolean
  local x, y = a.region, b.region
  if x.c0 ~= y.c0 then
    return x.c0 < y.c0
  end
  if x.r0 ~= y.r0 then
    return x.r0 < y.r0
  end
  local p, q = a.ref, b.ref
  if not (p and q) then
    return q ~= nil and p == nil
  end
  if p.kind ~= q.kind then
    return p.kind < q.kind
  end
  if p.id ~= q.id then
    return p.id < q.id
  end
  return (p.owner or 0) < (q.owner or 0)
end

local function same_ref(a: ObjectRef, b: ObjectRef): boolean
  return a.kind == b.kind and a.id == b.id and a.owner == b.owner
end

--- Two ranges of one shape on the same rows that share time merge, and
--- two that only touch stay apart: a split into bars keeps its bars.
local function overlap(a: Region, b: Region): boolean
  if a.kind ~= b.kind or a.r0 ~= b.r0 or a.r1 ~= b.r1 then
    return false
  end
  return a.c0 < b.c1 and b.c0 < a.c1
end

local function merged(a: Region, b: Region): Region
  local out = paw.util.copy(a)
  out.c0, out.c1 = math.min(a.c0, b.c0), math.max(a.c1, b.c1)
  return out
end

--- Add the range `region` to `members`: it merges with each range that it
--- overlaps. Gives the member that holds it.
local function add_range(members: {Member}, region: Region): Member
  local member: Member = {region = region}
  local i = 1
  while i <= #members do
    if overlap(members[i].region, member.region) then
      member.region = merged(members[i].region, member.region)
      table.remove(members, i)
    else
      i = i + 1
    end
  end
  members[#members + 1] = member
  table.sort(members, before)
  return member
end

--- Declare a kind of object that a selection can hold: `spec.view` the
--- view whose sets hold it, `spec.noun` and `spec.plural` its words,
--- `spec.at()` the thing under the cursor, `spec.regions(refs)` where each
--- thing is (nil for one that is gone), `spec.name(ref, region)` its name
--- in a message, and `spec.go(ref, region)` puts the cursor on it. The
--- first kind of a view is its main kind.
function M.kind(name: string, spec: SelectionKind)
  local known = M.kinds[name] ~= nil
  M.kinds[name] = spec
  owners[name] = registry.owner and registry.owner()
  mains[spec.view] = mains[spec.view] or name
  if not known then
    by_view[spec.view] = by_view[spec.view] or {}
    table.insert(by_view[spec.view], name)
  end
  events.emit(M.declared, {name = name, view = spec.view})
end

--- Take away the kind `name`: the next kind of its view becomes the main.
local function forget(name: string)
  local spec = M.kinds[name]
  M.kinds[name], owners[name] = nil, nil
  local list = by_view[spec.view] or {}
  for i = #list, 1, -1 do
    if list[i] == name then
      table.remove(list, i)
    end
  end
  if mains[spec.view] == name then
    mains[spec.view] = list[1]
  end
end

--- An extension that unloads, and takes its kinds with it.
local record Unloading
  name: string
end
events.on(
  events.event("ext.unloading") as events.Event<Unloading>,
  function(e: Unloading)
    local gone: {string} = {}
    for name, owner in pairs(owners) do
      if owner == e.name then
        gone[#gone + 1] = name
      end
    end
    for _, name in ipairs(gone) do
      forget(name)
    end
  end
)

--- The kinds of the view `view`, in the order they were declared: the
--- main kind first.
function M.kinds_of(view: string): {string}
  return by_view[view] or {}
end

--- The members of the things `refs`, where they are now; the things that
--- are gone are left out.
local function placed(kind: string, refs: {ObjectRef}): {Member}
  local spec = M.kinds[kind]
  local out: {Member} = {}
  if not spec then
    return out
  end
  local regions = spec.regions(refs)
  for i, ref in ipairs(refs) do
    if regions[i] then
      out[#out + 1] = {region = regions[i], ref = {kind = ref.kind, id = ref.id, owner = ref.owner}}
    end
  end
  table.sort(out, before)
  return out
end

--- The members that `placed` gave last, for its kind, its refs, the
--- focused view and the stamp of the kind (else the count of edits of the
--- project): a key that changes nothing places the things of a set at most
--- once, with its paint.
local record Placed
  key: string
  members: {Member}
end
local last_placed: Placed

local project_field = api.project_get as function(key: string): integer

local function placed_once(kind: string, refs: {ObjectRef}): {Member}
  local spec = M.kinds[kind]
  local stamp = spec and spec.stamp and spec.stamp() or tostring(project_field("edits"))
  local parts: {string} = {kind, tostring(focused()), stamp}
  for _, ref in ipairs(refs) do
    parts[#parts + 1] = ref.owner .. ":" .. ref.id
  end
  local key = table.concat(parts, " ")
  if not (last_placed and last_placed.key == key) then
    last_placed = {key = key, members = placed(kind, refs)}
  end
  local out: {Member} = {}
  for i, m in ipairs(last_placed.members) do
    out[i] = m
  end
  return out
end

local function refs_of(members: {Member}): {ObjectRef}
  local out: {ObjectRef} = {}
  for i, m in ipairs(members) do
    out[i] = m.ref
  end
  return out
end

--- The set `sel` for a reader, who may change it: its members share no
--- table with a set that this module keeps. The members of a set of
--- objects are those of `placed`, which hold copies of the refs; the
--- members of a set of ranges are copied here.
local function given(sel: Selection): Selection
  if sel and sel.family == "ranges" then
    sel.members = copy_members(sel.members)
  end
  return sel
end

--- The selection that `open` is now: its members where their things are,
--- and the range that grows up to the cursor of the focused view.
local function build(open: Open, cursor_row?: number, cursor_col?: number): Selection
  local members: {Member}
  local primary: Member = open.primary
  if open.family == "objects" then
    members = placed_once(open.kind, refs_of(open.members))
    for _, m in ipairs(members) do
      if primary and same_ref(m.ref, primary.ref) then
        primary = m
      end
    end
  else
    members = {}
    for i, m in ipairs(open.members) do
      members[i] = m
    end
  end
  if open.grow then
    local g = marks.grid()
    if g and open.view == focused() then
      local row, col: number, number
      if cursor_row then
        row, col = cursor_row, cursor_col
      else
        row, col = g.get()
      end
      primary = {region = grown(open.grow, open.made, open.view, g, row, col)}
      members[#members + 1] = primary
      table.sort(members, before)
    end
  end
  if #members == 0 then
    return nil
  end
  local at = #members
  for i, m in ipairs(members) do
    if m == primary then
      at = i
    end
  end
  return {view = open.view, family = open.family, kind = open.kind, members = members, primary = at}
end

--- The open selection of `win` (the window with the keys when nil), or nil
--- outside visual mode. While `with` runs a function, the set that it names.
function M.get(win?: Window): Selection
  if ranged then
    return ranged
  end
  local open = open_at(place(win))
  if not open then
    return nil
  end
  return given(build(open))
end

--- The last selection of `win`, as `'<,'>` and `gv` name it: the open one,
--- or the one that visual mode closed last there. Nil if there is none.
function M.last(win?: Window): Selection
  local open = M.get(win)
  if open then
    return open
  end
  local last = last_at(place(win))
  if not last then
    return nil
  end
  return given(build(last, last.row, last.col))
end

--- The open set as the keys change it, or nil, and its place. A change
--- of the set reaches the kernel with `store`.
local function current(): Open, Where
  local at = place()
  return open_at(at), at
end

--- Give the kernel the open set of the window with the keys, after a change.
local function store(open: Open)
  put_open(place(), open)
end

--- Open a set of ranges at the cursor in the place of the window with the
--- keys: `shape` "v" a stretch of time, "V" whole rows, "b" a rectangle.
--- In a set that is open, the range that grows takes the new shape, or a
--- new range starts at the cursor when none grows.
function M.start(shape: string): boolean
  local g = marks.grid()
  if not g then
    return false
  end
  local row, col = g.get()
  local open, at = current()
  if open and open.family == "ranges" then
    if open.grow then
      open.grow.shape, open.made = shape, nil
    else
      open.grow = {shape = shape, row = row, col = col}
    end
    put_change(at, open)
    return true
  end
  put_open(at, {view = focused(), family = "ranges", members = {}, grow = {shape = shape, row = row, col = col}})
  return true
end

--- The shape of the open set of ranges: `v`, `V` or `b`, the shape of the
--- range that grows, else of the primary member. Nil for a set of objects
--- and outside visual mode.
function M.shape(): string
  local open = current()
  if not open or open.family ~= "ranges" then
    return nil
  end
  if open.grow then
    return open.grow.shape
  end
  local kind = open.primary and open.primary.region.kind
  return kind == "line" and "V" or kind == "block" and "b" or "v"
end

--- Move the open set of ranges `by` columns later (earlier when
--- negative): its range that grows and its other members, as an operator
--- that moved what they hold does.
function M.shift(by: number)
  local open = current()
  if not open or open.family ~= "ranges" then
    return
  end
  if open.grow then
    open.grow.col = math.max(0, open.grow.col + by)
  end
  for _, m in ipairs(open.members) do
    m.region.c0, m.region.c1 = math.max(0, m.region.c0 + by), math.max(0, m.region.c1 + by)
  end
  store(open)
end

--- The shape of the range that grows, or nil.
function M.growing(): string
  local open = current()
  return open and open.grow and open.grow.shape
end

--- Close the open set: it becomes the last set of its place, with the
--- cursor at `row`, `col` (when the view has the keys). Gives the column of
--- the fixed end of the range that grew, or nil.
function M.close(row?: number, col?: number): number
  fresh()
  local key, held: string, Open
  for k, open in pairs(opens) do
    key, held = k, open
  end
  local focused_view = focused()
  local fixed: number
  local kept: boolean
  if row and focused_view then
    fixed, kept, revision = api.selection_close(focused_view, row, col)
  else
    fixed, kept, revision = api.selection_close()
  end
  opens, open_read = {}, {}
  if held and kept then
    if row and focused_view and held.view == focused_view then
      held.row, held.col = row, col
    end
    lasts[key], last_read[key] = held, true
  end
  return fixed
end

--- The last set of the place of the window with the keys, to put back
--- with `put_last`.
function M.saved(): Open
  return cloned(last_at(place()))
end

--- Put back the last set that `saved` gave.
function M.put_last(saved: Open)
  put_last(place(), saved)
end

--- Make `sel` the last set of the place of `win` (the window with the
--- keys when nil), for `gv` to open: what a window that shows the set of
--- an editor's subject without visual mode (the event list) changes.
function M.set_last(sel: Selection, win?: Window)
  if not sel then
    put_last(place(win), nil)
    return
  end
  local members = copy_members(sel.members)
  put_last(
    place(win),
    {view = sel.view, family = sel.family, kind = sel.kind, members = members, primary = members[sel.primary]}
  )
  api.ui_redraw()
end

--- Whether the things of the set of objects `sel` are the members of
--- `open`, in the same order: none is gone, and none moved past another.
local function same_things(open: Open, sel: Selection): boolean
  if open.family ~= "objects" then
    return true
  end
  if not sel or #sel.members ~= #open.members then
    return false
  end
  for i, m in ipairs(open.members) do
    if not same_ref(m.ref, sel.members[i].ref) then
      return false
    end
  end
  return true
end

--- Open the last set of `at` again, with the cursor where it was. With
--- `old`, the open set of `at`, it becomes the last set. Gives what
--- `restore` gives.
local function reopen(at: Where, old?: Open): Selection, integer
  local last = last_at(at)
  local g = marks.grid()
  if not (g and last and last.view == focused()) then
    return nil
  end
  if last.row then
    g.set(last.row, last.col)
  end
  local sel = build(last)
  local gone = #last.members - (sel and #sel.members - (last.grow and 1 or 0) or 0)
  if same_things(last, sel) then
    last.row, last.col = nil, nil
    revision = api.selection_restore(at.place, head_of(last), old ~= nil)
    opens, open_read = {[at.key] = last}, {[at.key] = true}
    lasts[at.key], last_read[at.key] = old, old ~= nil
    return given(sel), gone
  end
  local open = cloned(last)
  open.row, open.col = nil, nil
  if sel then
    open.members = copy_members(sel.members)
    open.primary = open.members[sel.primary]
  end
  put_open(at, open)
  if old then
    put_last(at, old)
  end
  return given(sel), gone
end

--- Keep the cursor of `win` in the open set `open` when it is the view
--- with the keys, for the set to give it back.
local function keep_cursor(open: Open)
  local g = marks.grid()
  if g and open.view == focused() then
    open.row, open.col = g.get()
  end
end

--- Open the last set of the window with the keys again, with the cursor
--- where it was. Gives the members of the set and how many of its things
--- are gone, or nil when there is no last set.
function M.restore(): Selection, integer
  return reopen(place())
end

--- Keep the open set of the window with the keys as the last set of its
--- place, before a key puts another set in its place: `gv` in visual mode
--- gives it back.
function M.remember()
  local open, at = current()
  if open then
    keep_cursor(open)
    put_change(at, open)
    revision = api.selection_keep(at.place)
    lasts, last_read = {}, {}
  end
end

--- Swap the open set of the window with the keys with the last set of its
--- place, as `gv` in visual mode does. Gives what `restore` gives, or nil
--- when there is no last set to swap with.
function M.exchange(): Selection, integer
  local open = current()
  if not open then
    return nil
  end
  keep_cursor(open)
  local at = place()
  put_change(at, open)
  return reopen(at, open)
end

--- Swap the cursor with the fixed end of the range that grows.
function M.swap()
  local open, g = current(), marks.grid()
  if not (open and open.grow and g) then
    return
  end
  local row, col = g.get()
  g.set(open.grow.row, open.grow.col)
  open.grow.row, open.grow.col = row, col
  put_change(place(), open)
end

--- The text object that made the range that grows, when the cursor is
--- where it left it (`vic` then `ic` takes in one more).
function M.made_by(key: string, row: number, col: number): Made
  local open = current()
  local made = open and open.made
  if made and made.key == key and made.at_row == row and made.at_col == col then
    return made
  end
end

--- A text object made the range `region` in visual mode: the range that
--- grows covers it now, its fixed end at its start and the cursor at its
--- end. `made` tells the object, so that it can take in one more.
function M.object_range(region: Region, made: Made)
  local open = current()
  if not open or open.family ~= "ranges" then
    return
  end
  local shape = region.kind == "line" and "V" or region.kind == "block" and "b" or "v"
  open.grow, open.made = {shape = shape, row = region.r0, col = region.c0}, made
  put_change(place(), open)
end

--- A text object named things (`refs`) in visual mode: the set becomes a
--- set of those things. With `add`, they join the things of the set.
--- `made` tells the object, so that it can take in one more.
function M.object_things(kind: string, refs: {ObjectRef}, add?: boolean, made?: Made)
  local open = current()
  if not open then
    return
  end
  local members: {Member} = {}
  if add and open.family == "objects" and open.kind == kind then
    members = open.members
  end
  for _, ref in ipairs(refs) do
    local known = false
    for _, m in ipairs(members) do
      if same_ref(m.ref, ref) then
        known = true
      end
    end
    if not known then
      members[#members + 1] = {region = {}, ref = ref}
    end
  end
  members = placed(kind, refs_of(members))
  open.family, open.kind, open.members, open.grow, open.made = "objects", kind, members, nil, made
  open.primary = members[#members]
  for _, m in ipairs(members) do
    if same_ref(m.ref, refs[#refs]) then
      open.primary = m
    end
  end
  store(open)
end

--- Tell the selection that the things of a set of objects moved and got
--- new ids. `sel` is a set that `get` gave, with the new ids in its
--- members. The open set of the window with the keys takes them, or its
--- last set when an operator closed the set first, so `gv` finds the
--- things again.
function M.update(sel: Selection)
  if not (sel and sel.family == "objects") then
    return
  end
  local open, at = current()
  local set = open or last_at(at)
  if not (set and set.family == "objects") then
    return
  end
  local members = copy_members(sel.members)
  set.members, set.primary = members, members[sel.primary]
  if open then
    put_open(at, set)
  else
    put_last(at, set)
  end
end

--- The words of a count of members: `3 clips`, `1 range`.
function M.count_words(sel: Selection, n?: integer): string
  n = n or (sel and #sel.members or 0)
  local spec = sel and sel.family == "objects" and M.kinds[sel.kind]
  local noun = spec and spec.noun or "range"
  local plural = spec and spec.plural or "ranges"
  return n .. " " .. (n == 1 and noun or plural)
end

--- The name of a member in a message: the name of its thing, or the
--- region of a range.
function M.member_name(member: Member): string
  local spec = member.ref and M.kinds[member.ref.kind]
  if spec and spec.name then
    return spec.name(member.ref, member.region)
  end
  return "a range"
end

--- `m`: in a set of objects, the thing under the cursor joins the set, or
--- leaves it when it is in it. In a set of ranges, the range that grows
--- stays as a member, and the cursor then moves without a range until `v`.
--- Gives the message, or nil and the reason.
function M.toggle(): string, string
  local open = current()
  if not open then
    return nil, "no selection here: `v` starts one"
  end
  if open.family == "ranges" then
    if not open.grow then
      return nil, "no range grows: `v` starts one at the cursor"
    end
    local sel = build(open)
    local region = sel and sel.members[sel.primary].region
    if not region then
      return nil, "no range grows here"
    end
    local member = add_range(open.members, region)
    open.grow, open.primary = nil, member
    store(open)
    return "kept the range: " .. M.count_words(build(open))
  end
  local spec = M.kinds[open.kind]
  local ref = spec and spec.at()
  if not ref then
    return nil, "no " .. (spec and spec.noun or "thing") .. " under the cursor"
  end
  for i, m in ipairs(open.members) do
    if same_ref(m.ref, ref) then
      table.remove(open.members, i)
      if open.primary == m then
        open.primary = open.members[math.min(i, #open.members)]
      end
      put_change(place(), open, {at = i, remove = 1})
      return "took out " .. spec.name(ref, m.region) .. ": " .. M.count_words(build(open), #open.members)
    end
  end
  local added = placed(open.kind, {ref})[1]
  if not added then
    return nil, "no " .. spec.noun .. " under the cursor"
  end
  local at = #open.members + 1
  for i, m in ipairs(open.members) do
    if before(added, m) then
      at = i
      break
    end
  end
  table.insert(open.members, at, added)
  open.primary = added
  put_change(place(), open, {at = at, insert = {added as types.SelectionMember}})
  return "added " .. spec.name(ref, added.region) .. ": " .. M.count_words(build(open))
end

--- `v` then `m` before any motion, on a thing: a set of that thing.
--- Gives false when the range has grown or no thing is under the cursor.
function M.toggle_first(kind: string): boolean
  local open, g = current(), marks.grid()
  if not (open and open.family == "ranges" and #open.members == 0 and open.grow and g) then
    return false
  end
  local row, col = g.get()
  if open.grow.row ~= row or open.grow.col ~= col or open.made then
    return false
  end
  local spec = M.kinds[kind]
  local ref = spec and spec.view == open.view and spec.at()
  if not ref then
    return false
  end
  M.object_things(kind, {ref})
  return true
end

--- The primary member of the open set, or nil.
local function primary_of(open: Open): Member, Selection
  local sel = build(open)
  if not sel then
    return nil
  end
  return sel.members[sel.primary], sel
end

--- Remove the member `member` (one of `sel`) from `open`. Gives the member
--- that becomes the primary one.
local function take_out(open: Open, sel: Selection, member: Member): Member, integer
  local next_member = sel.members[sel.primary + 1] or sel.members[sel.primary - 1]
  local removed: integer
  if open.grow and member.ref == nil and member == sel.members[sel.primary] and not open.primary then
    open.grow = nil
  else
    for i, m in ipairs(open.members) do
      if m == member or (m.ref and member.ref and same_ref(m.ref, member.ref)) then
        table.remove(open.members, i)
        removed = i
        break
      end
    end
  end
  if next_member and next_member.ref then
    for _, m in ipairs(open.members) do
      if same_ref(m.ref, next_member.ref) then
        next_member = m
      end
    end
  end
  open.primary = next_member
  if next_member and open.grow and open.grow ~= nil and next_member.ref == nil then
    for _, m in ipairs(open.members) do
      if m.region == next_member.region then
        open.primary = m
      end
    end
  end
  return next_member, removed
end

--- `Backspace`: take the primary member out. The next member becomes the
--- primary member. Gives the message and whether the set is empty now.
function M.drop(): string, boolean
  local open = current()
  local member, sel = primary_of(open)
  if not member then
    return nil, true
  end
  local name = M.member_name(member)
  if #sel.members == 1 then
    return "took out " .. name, true
  end
  local next_member, removed = take_out(open, sel, member)
  if next_member and open.grow then
    open.grow = nil
  end
  put_change(place(), open, removed and {at = removed, remove = 1})
  local after = build(open)
  if after and next_member then
    M.go(next_member)
  end
  return "took out " .. name .. ": " .. M.count_words(after) .. " left", false
end

--- `,`: keep only the primary member.
function M.keep_primary(): string
  local open = current()
  local member = primary_of(open)
  if not member then
    return nil
  end
  if member.ref or not open.grow or open.primary then
    local kept = copy_member(member)
    open.members, open.primary, open.grow = {kept}, kept, nil
  else
    open.members = {}
  end
  store(open)
  return "kept the primary: " .. M.member_name(member)
end

--- Put the cursor on `member`: on its thing, or at the start of
--- its range.
function M.go(member: Member)
  local spec = member.ref and M.kinds[member.ref.kind]
  if spec and spec.go then
    spec.go(member.ref, member.region)
    return
  end
  local g = marks.grid()
  if g then
    local r = member.region
    g.set(g.down == -1 and r.r1 or r.r0, r.c0)
  end
end

--- `]m` `[m`: make the member `n` places later (`n` < 0: earlier) the
--- primary member, and move the cursor to it. Gives the message.
function M.step(n: integer): string
  local open = current()
  local _, sel = primary_of(open)
  if not sel or #sel.members < 2 then
    return nil
  end
  local grew = open.grow ~= nil
  if grew then
    add_range(open.members, sel.members[sel.primary].region)
    open.grow = nil
    sel = build(open)
  end
  local at = sel.primary
  for i, m in ipairs(sel.members) do
    if open.primary and (m == open.primary or (m.ref and open.primary.ref and same_ref(m.ref, open.primary.ref))) then
      at = i
    end
  end
  local to = math.max(1, math.min(#sel.members, at + n))
  local member = sel.members[to]
  for _, m in ipairs(open.members) do
    if m == member or (m.ref and member.ref and same_ref(m.ref, member.ref)) then
      open.primary = m
    end
  end
  if grew then
    store(open)
  else
    put_change(place(), open)
  end
  M.go(member)
  return M.member_name(member) .. " " .. to .. "/" .. #sel.members
end

--- Clip ids, or note ids by clip, that a set of objects names: nil for a
--- set of ranges.
function M.ids(sel: Selection): {integer: boolean}
  if not (sel and sel.family == "objects") then
    return nil
  end
  local out: {integer: boolean} = {}
  for _, m in ipairs(sel.members) do
    out[m.ref.id] = true
  end
  return out
end

--- The ids of the things of the kind `kind` in the set of the window with
--- the keys, in order: none when that window is not the view of the kind.
function M.chosen(kind: string): {integer}
  local spec = M.kinds[kind]
  local sel = spec and focused() == spec.view and M.get()
  local out: {integer} = {}
  for id in pairs(sel and sel.kind == kind and M.ids(sel) or {}) do
    out[#out + 1] = id
  end
  table.sort(out)
  return out
end

--- Note ids by clip that a set of objects of the kind `note` names, nil
--- for any other set.
function M.notes(sel: Selection): {integer: {integer: boolean}}
  if not (sel and sel.family == "objects" and sel.kind == "note") then
    return nil
  end
  local out: {integer: {integer: boolean}} = {}
  for _, m in ipairs(sel.members) do
    out[m.ref.owner] = out[m.ref.owner] or {}
    out[m.ref.owner][m.ref.id] = true
  end
  return out
end

--- The region that all the members of `sel` span, in its view. Nil for
--- no selection.
function M.span(sel: Selection): Region
  local out: Region
  if not sel then
    return nil
  end
  for _, m in ipairs(sel.members) do
    local r = m.region
    if not out then
      out = paw.util.copy(r)
    else
      out.r0, out.r1 = math.min(out.r0, r.r0), math.max(out.r1, r.r1)
      if out.c0 and r.c0 then
        out.c0, out.c1 = math.min(out.c0, r.c0), math.max(out.c1, r.c1)
      end
      if out.kind ~= r.kind then
        out.kind = "block"
      end
    end
  end
  if out and sel.family == "objects" then
    out.made = "object"
  end
  return out
end

--- The region that the open selection of `win` (the window with the keys
--- when nil) spans, or nil outside visual mode.
function M.extent(win?: Window): Region
  return M.span(M.get(win))
end

--- Call `fn(member.region, member)` for each member of `sel`, from the last
--- to the first, so that an edit of one member (a delete with
--- `paw.opt.ripple`) does not move a member that waits.
function M.each(sel: Selection, fn: function(region: Region, member: Member))
  for i = #sel.members, 1, -1 do
    local m = sel.members[i]
    fn(m.region, m)
  end
end

--- The fields of a region that a set does not have: an operator that
--- reads one on a set was written for a region.
local REGION_FIELDS: {string: boolean} = {
  r0 = true, r1 = true, c0 = true, c1 = true, clips = true, notes = true, nodes = true, visual = true, object = true
}

local GUARD: metatable<Selection> = {
  __index = function(_: Selection, key: string): Selection
    if REGION_FIELDS[key] then
      error("operator got a selection: pass each = true or read sel.members (it read `" .. key .. "`)", 2)
    end
    return nil
  end,
}

--- A copy of `sel` that gives an error on a read of a field of a region,
--- for an operator without `each`.
function M.guarded(sel: Selection): Selection
  local out: Selection = {
    view = sel.view, family = sel.family, kind = sel.kind, members = sel.members, primary = sel.primary
  }
  return setmetatable(out, GUARD)
end

--- An operator that acts on each member of a selection, from the last to
--- the first: `fn(region, ctx)` for each, with `ctx.member` the member.
function M.for_each(fn: function(region: Region, ctx?: contracts.KeyContext)): function(
  sel: Selection, ctx?: contracts.KeyContext
)
  return function(sel: Selection, ctx?: contracts.KeyContext)
    M.each(
      sel,
      function(region: Region, member: Member)
        if ctx then
          ctx.member = member
        end
        fn(region, ctx)
      end
    )
  end
end

--- The set of one region, or of the ranges `regions`.
function M.ranges(regions: {Region}): Selection
  local members: {Member} = {}
  for _, r in ipairs(regions) do
    members[#members + 1] = {region = r}
  end
  table.sort(members, before)
  if #members == 0 then
    return nil
  end
  return {view = members[1].region.view, family = "ranges", members = members, primary = #members}
end

--- The set of the things `refs` of the kind `kind`, with `primary` (the
--- last of `refs` when nil) the primary member. Nil when none of them is
--- there.
function M.objects(kind: string, refs: {ObjectRef}, primary?: ObjectRef): Selection
  local spec = M.kinds[kind]
  local members = placed(kind, refs)
  if #members == 0 then
    return nil
  end
  local at = #members
  primary = primary or refs[#refs]
  for i, m in ipairs(members) do
    if same_ref(m.ref, primary) then
      at = i
    end
  end
  return {view = spec and spec.view, family = "objects", kind = kind, members = members, primary = at}
end

--- The name of the main kind of `view`: the kind whose sets the view
--- holds, or nil.
function M.main(view: string): string
  return mains[view]
end

--- The members of `sel` that `test(member, index)` keeps, as a set: the
--- primary member stays when it is kept, else the first kept one is the
--- primary member. Nil when none is kept.
function M.keep(sel: Selection, test: function(member: Member, index: integer): boolean): Selection
  local members: {Member} = {}
  local primary = 1
  for i, m in ipairs(sel.members) do
    if test(m, i) then
      members[#members + 1] = m
      if i == sel.primary then
        primary = #members
      end
    end
  end
  if #members == 0 then
    return nil
  end
  return {view = sel.view, family = sel.family, kind = sel.kind, members = members, primary = primary}
end

--- A pattern of steps: `x` keeps a step and `.` drops it.
local function pattern_of(how: string): string
  return how:match("^[x%.]+$") and how:find("x", 1, true) and how or nil
end

--- The ticks where the stretch `from` to `to` is cut by `how` (`bar`,
--- `2bar`, a note value): the lines of the grid inside it, and every
--- `n`th bar line for `n` bars, from the first bar line in it.
local function cuts(how: string, note: boolean, from: integer, to: integer): {integer}, string
  if how:match("^0+%f[^%d]") or how:match("^%d*/0+%f[^%d]") then
    return nil, "`" .. how .. "`: a piece needs a length above 0"
  end
  local bars = tonumber(how:match("^(%d*)bars?$") or nil) or (how:match("^bars?$") and 1)
  if bars then
    local lines = timegrid.window({note = note, setting = "bar"}):lines(from + 1, to)
    local out: {integer} = {}
    local on_line = timegrid.window({note = note, setting = "bar"}):floor(from) == from
    for i, t in ipairs(lines) do
      local n = on_line and i or i - 1
      if n % math.floor(bars) == 0 or (not on_line and i == 1) then
        out[#out + 1] = t
      end
    end
    return out
  end
  local ok, g = pcall(timegrid.window, {note = note, setting = how})
  if not ok or not (g as timegrid.Grid).setting or (g as timegrid.Grid).setting.kind ~= "note" then
    return nil, "`" .. how .. "`: split by bar, 2bar, a note value (1/8, 1/8t) or a pattern (x.)"
  end
  return (g as timegrid.Grid):lines(from + 1, to)
end

--- The cells of the stretch `from` to `to` that the pattern `pattern`
--- keeps, on the grid of the window: the pattern starts again at each bar
--- line.
local function kept_cells(pattern: string, note: boolean, from: integer, to: integer): {{integer}}
  local g = timegrid.window({note = note})
  local bar = timegrid.window({note = note, setting = "bar"})
  local starts = g:lines(from, to)
  if starts[1] ~= from then
    table.insert(starts, 1, from)
  end
  local out: {{integer}} = {}
  for i, t in ipairs(starts) do
    local step = #g:lines(bar:floor(t), t)
    local at = step % #pattern + 1
    if pattern:sub(at, at) == "x" then
      out[#out + 1] = {t, starts[i + 1] or to}
    end
  end
  return out
end

--- Split the ranges of `sel` by `how`: `bar`, `2bar` (bars from each bar
--- line), a note value (`1/8`, `1/8t`: the cells of that grid), or a
--- pattern of steps (`x.`: the cells of the window's grid that `x` keeps,
--- from each bar line). The lines come from `paw.timegrid`, so they obey
--- the meter, the swing and the scope. On a set of objects, a pattern
--- keeps the members by their order and the rest refuse. Gives the new
--- set, or nil and why.
function M.split(sel: Selection, how: string): Selection, string
  how = (how or ""):match("^%s*(.-)%s*$")
  local pattern = pattern_of(how)
  if sel.family == "objects" then
    if not pattern then
      local spec = M.kinds[sel.kind]
      return nil, "split works on ranges; press s first to take the " .. (spec and spec.plural or "things")
    end
    return M.keep(
      sel,
      function(_: Member, i: integer): boolean local at = (i - 1) % #pattern + 1; return pattern:sub(at, at) == "x" end
    )
  end
  local spec = M.kinds[M.main(sel.view) or ""]
  local origin = spec and spec.origin and spec.origin() or 0
  local note = spec and spec.note_grid or false
  local TPQ = timegrid.TPQ
  local members: {Member} = {}
  local primary = 1
  for i, m in ipairs(sel.members) do
    local r = m.region
    if not (r.c0 and r.c1) or r.kind == "line" then
      return nil,
        "split works on stretches of time: "
          .. (#sel.members == 1 and "this range is a whole row" or "these ranges are whole rows")
    end
    local from, to = origin + timegrid.tick(r.c0), origin + timegrid.tick(r.c1)
    local pieces: {{integer}} = {}
    if pattern then
      pieces = kept_cells(pattern, note, from, to)
    else
      local at, why = cuts(how, note, from, to)
      if not at then
        return nil, why
      end
      local start = from
      for _, t in ipairs(at) do
        pieces[#pieces + 1] = {start, t}
        start = t
      end
      pieces[#pieces + 1] = {start, to}
    end
    if i == sel.primary then
      primary = #members + 1
    end
    for _, p in ipairs(pieces) do
      if p[2] > p[1] then
        members[#members + 1] = {
          region = {
            view = r.view,
            kind = r.kind,
            r0 = r.r0,
            r1 = r.r1,
            c0 = (p[1] - origin) / TPQ,
            c1 = (p[2] - origin) / TPQ,
            made = r.made,
          },
        }
      end
    end
  end
  if #members == 0 then
    return nil, "the pattern " .. how .. " keeps no step"
  end
  return {view = sel.view, family = "ranges", members = members, primary = math.min(primary, #members)}
end

--- Make `sel` the open set of `win` (the window with the keys when nil).
--- The keymap goes to visual mode for it when it is the window with the
--- keys. A nil `sel` closes the set.
function M.set(sel: Selection, win?: Window)
  if not sel then
    M.clear(win)
    return
  end
  local members = copy_members(sel.members)
  put_open(
    place(win),
    {view = sel.view, family = sel.family, kind = sel.kind, members = members, primary = members[sel.primary]}
  )
  api.ui_redraw()
end

--- Close the set of `win` without keeping it for `gv`.
function M.clear(win?: Window)
  local at = place(win)
  if open_at(at) then
    put_open(at, nil)
    api.ui_redraw()
  end
end

--- Run `fn(...)` with `sel` as the selection, as `'<,'>` runs a command:
--- each call of `get` meanwhile gives it.
function M.with<A, R>(sel: Selection, fn: function(...: A): (R...), ...: A): R...
  local outer = ranged
  ranged = sel
  local args = table.pack(...)
  local results: {R}
  local n: integer
  local ok, err = pcall(
    function() local packed = table.pack(fn(table.unpack(args, 1, args.n))); results, n = packed, packed.n end
  ) as (boolean, string)
  ranged = outer
  if not ok then
    error(err, 0)
  end
  return table.unpack(results, 1, n)
end

--- True while `with` runs a function.
function M.within(): boolean
  return ranged ~= nil
end

--- The text of a set for the status line: `3 clips 3/3 · bars 4–8`.
function M.chip(sel: Selection): string
  if not sel then
    return nil
  end
  return M.count_words(sel) .. " " .. sel.primary .. "/" .. #sel.members
end

--- The lines that `K` shows for a set: what it holds, its primary member,
--- and the keys of a set.
function M.describe(sel: Selection): {string}
  if not sel then
    return {}
  end
  local member = sel.members[sel.primary]
  return {
    M.count_words(sel) .. " in the " .. tostring(sel.view),
    "primary " .. sel.primary .. "/" .. #sel.members .. "  " .. M.member_name(member),
    "m add · ]m next · [m previous · , primary · Backspace take out · Esc end",
  }
end

local function key_of(sel: Selection): string
  if not sel then
    return ""
  end
  local parts: {string} = {sel.view, sel.family, tostring(sel.primary)}
  for _, m in ipairs(sel.members) do
    local r = m.region
    parts[#parts + 1] = string.format(
      "%s %s %s %s %s %s",
      r.kind,
      r.r0,
      r.r1,
      r.c0,
      r.c1,
      m.ref and (m.ref.kind .. m.ref.owner .. ":" .. m.ref.id) or ""
    )
  end
  return table.concat(parts, "|")
end

--- A text that changes when the set of `win` (the window with the keys
--- when nil) changes: for the stamp of a view.
function M.stamp(win?: Window): string
  return key_of(M.get(win))
end

--- After the keys of a command in visual mode: give the kernel where they
--- left the cursor while a range grows, so that a listener of
--- `selection.changed` hears that the range grew.
function M.follow()
  local open, at = current()
  local g = marks.grid()
  if not (open and open.grow and g and open.view == focused()) then
    return
  end
  local row, col = g.get()
  if open.row ~= row or open.col ~= col then
    revision = api.selection_follow(row, col)
    open.row, open.col = row, col
    opens, open_read = {[at.key] = open}, {[at.key] = true}
  end
end

return M
