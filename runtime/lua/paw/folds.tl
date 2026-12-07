-- Folds: parts of the song drawn in place, as Vim's folds hide lines. A
-- fold of parts draws its rows as one row with its name; a group is a
-- fold by itself, folded into its own row. A time fold draws a region or
-- a range of bars as one narrow column with its name and its bars
-- (`Bridge ▸ 8`); every region is a fold by itself, closed by its level
-- (`zm`, `zr`, as the `foldlevel` option of Vim). A block fold (some
-- parts for some bars, from a visual block) draws one frame over its rows
-- and its time; the other parts show that time as usual.
--
--   paw.folds.make({ kind = "parts", parts = { 3, 4, 5 } })  -- `Vjjzf`: "Fold 1"
--   paw.folds.make({ kind = "region", id = 7 })               -- `zfar`
--   paw.folds.make({ kind = "range", parts = { 3, 4 }, from = 0, to = 16 })  -- a block
--   paw.folds.toggle()      -- `za` at the cursor
--   paw.folds.delete()      -- `zd`: the fold goes, never a part
--   paw.folds.all(true)     -- `zM`; `all(false)` is `zR`
--   paw.folds.level(-1)     -- `zm`; `level(1)` is `zr`
--
-- The song plays through a time fold unchanged: only the views draw it.
-- `time_spans` gives a view the folded spans, which its axis (paw/axis.tl)
-- draws as narrow columns.
--
-- Folds are view state, as in Vim: each window keeps its own (the
-- kernel keeps them, paw/view_state.tl), a split starts with those of
-- the window it comes from, a fold is never an undo step, and the
-- project's screen (`screen.json`) keeps them. A view reads the folds
-- of the window it draws, through `paw.scope.window`: the mixer and the
-- other views of a tab show those of its arrange window.
--
-- A fold that holds every part of the scope the window shows is open
-- there: `znn` on a fold enters it, and `zw` comes back to it, closed as
-- it was.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local util = require("paw.util")
local songmaster = require("paw.songmaster")
local events = require("paw.events")
local timegrid = require("paw.timegrid")
local type axis = require("paw.axis")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local view_state = require("paw.view_state")
local type partial = require("paw.partial")
local type CursorModule = require("paw.cursor")
local type objects = require("paw.objects")

local type Fold = contracts.Fold
local type Window = contracts.Window

-- paw/scope.tl and paw/groups.tl name this module's types, so this one
-- declares only the parts of them that it reads.
local record Scopes
  window: function(win?: Window): Window
  holder: function(win?: Window): Window
  current: function(win?: Window): contracts.Scope
  parts: function(s?: contracts.Scope): {integer}
  limits_parts: function(s?: contracts.Scope): boolean
  span: function(s?: contracts.Scope): number, number
  bar_offset: function(s?: contracts.Scope): integer
end
local record Groups
  is_group: function(id: integer): boolean
  of: function(id: integer): integer
  members: function(id: integer): {integer}
  rows: function(): {integer}
end
-- paw/regions.tl reaches this module through paw/ruler.tl: the part of
-- it that this one reads, the regions and their tree.
local record Region
  id: integer
  beat: number
  name: string
  length: number
end
local record RegionNode
  region: Region
  depth: integer
end
local record ById
  id: integer
end
local record RegionsPart
  find: function(which: ById): Region
  walk: function(): {RegionNode}
  path: function(beat: number): {Region}
end
local record Paw is partial.Paw
  scope: Scopes
  groups: Groups
  cursor: CursorModule
  regions: RegionsPart
  time: objects.Time
end
local paw = (_G as {string: Paw}).paw

--- A closed stretch of time in a view: its beats, the fold, its label,
--- and the columns it takes (`cells`: its label and two more, from 3 to
--- 24). A view's axis (paw/axis.tl) draws it as that many columns.
local record TimeSpan is axis.Folded
  fold: Fold
  label: string
end

local record M
  type Fold = Fold
  type TimeSpan = TimeSpan
  time_at: function(beat: number, win?: Window): TimeSpan
  --- One more each time a window's folds change: what caches of drawn
  --- rows are kept by.
  generation: integer
end
M.generation = 0

local changed: events.Event<events.Payload> = events.event("fold.changed")

local function exists(id: integer): boolean
  return util.exists(api.part_get, id)
end

local function name_of(id: integer): string
  return (api.part_get as function(integer, string): string)(id, "name")
end

--- The folds of a window as the kernel keeps them: a table that no one
--- changes. Empty when it has none.
local function folds_of(w: Window): {Fold}
  local kept = w and view_state.folds(w.id)
  return kept and kept.folds or {}
end

--- How many levels of regions stay open in a window, or nil for all.
local function level_of(w: Window): integer
  local kept = w and view_state.folds(w.id)
  return kept and kept.level
end

--- The folds of a window that a view shows (the one being drawn, else the
--- current one).
local function shown_folds(win?: Window): {Fold}
  return folds_of(paw.scope.window(win))
end

local function copy_fold(f: Fold): Fold
  local parts: {integer}
  if f.parts then
    parts = {}
    for i, id in ipairs(f.parts) do
      parts[i] = id
    end
  end
  return {kind = f.kind, id = f.id, parts = parts, from = f.from, to = f.to, name = f.name, closed = f.closed}
end

--- A copy of the folds of a window that a view shows (the one being
--- drawn, else the current one). Empty when it has none.
function M.list(win?: Window): {Fold}
  local out: {Fold} = {}
  for i, f in ipairs(shown_folds(win)) do
    out[i] = copy_fold(f)
  end
  return out
end

--- A copy of the folds and the level of a window.
local function copy_of(w: Window): types.WindowFolds
  local out: types.WindowFolds = {folds = M.list(w), level = level_of(w)}
  return out
end

--- A copy of the folds of the window that an action changes, and the
--- window. The action changes the copy and then writes it with `touched`.
local function own(win?: Window): types.WindowFolds, Window
  local w = paw.scope.holder(win)
  if not w then
    error("no window to fold in", 0)
  end
  return copy_of(w), w
end

--- Whether two folds are the same fold: the same kind, id, beats and
--- parts. A copy of a fold that an older read gave is the same fold.
local function same(a: Fold, b: Fold): boolean
  if a.kind ~= b.kind or a.id ~= b.id or a.from ~= b.from or a.to ~= b.to then
    return false
  end
  local pa, pb = a.parts or {}, b.parts or {}
  if #pa ~= #pb then
    return false
  end
  for i, id in ipairs(pa) do
    if pb[i] ~= id then
      return false
    end
  end
  return true
end

--- The place of the fold `f` in the folds `folds`, or nil.
local function index_of(folds: {Fold}, f: Fold): integer
  for i, other in ipairs(folds) do
    if same(other, f) then
      return i
    end
  end
end

local function touched()
  M.generation = M.generation + 1
  events.emit(changed, {})
  -- The cursor does not stay inside a time fold: it goes to its column.
  local s = M.time_at(paw.cursor.beat)
  if s and paw.cursor.beat > s.from then
    paw.cursor.set_beat(s.from)
  end
  api.ui_redraw()
end

local function group_entry(folds: {Fold}, group: integer): Fold, integer
  for i, f in ipairs(folds) do
    if f.kind == "group" and f.id == group then
      return f, i
    end
  end
end

-- Time folds ----------------------------------------------------------------------------

--- A fold of time takes every part: a region, or a range of bars with
--- no list of parts. A range with a list of parts is a block.
local function is_time(f: Fold): boolean
  return f.kind == "region" or (f.kind == "range" and f.parts == nil)
end

--- A block fold: some parts for some bars, one frame over them.
local function is_block(f: Fold): boolean
  return f.kind == "range" and f.parts ~= nil
end

local function region_entry(folds: {Fold}, id: integer): Fold, integer
  for i, f in ipairs(folds) do
    if f.kind == "region" and f.id == id then
      return f, i
    end
  end
end

--- Whether a region is closed in a window: as its entry says, else by its
--- level (`foldlevel`: the regions deeper than it are closed).
local function region_closed(id: integer, depth: integer, w: Window): boolean
  local entry = w and region_entry(folds_of(w), id)
  if entry then
    return entry.closed == true
  end
  local level = level_of(w)
  return level ~= nil and depth > level
end

--- The beats of a time fold, or nil when its region is gone.
local function span_of(f: Fold): number, number
  if f.kind == "region" then
    local r = paw.regions and paw.regions.find({id = f.id})
    if r and r.length then
      return r.beat, r.beat + r.length
    end
    return nil
  end
  return f.from, f.to
end

--- How many bars a stretch of time covers.
local function bars(from: number, to: number): integer
  local time = paw.time
  return time.bar_of(math.max(from, to - 1e-6)) - time.bar_of(from) + 1
end

--- True if a group is folded into its row in a window (the one a view
--- shows by default).
function M.group_closed(group: integer, win?: Window): boolean
  local f = group_entry(shown_folds(win), group)
  return f ~= nil and f.closed == true
end

--- Whether a fold holds a part: a group holds itself and every part
--- inside it, at any depth.
local function holds(f: Fold, id: integer): boolean
  if f.kind == "group" then
    local at, steps = id, 0
    while at and steps < 32 do
      if at == f.id then
        return true
      end
      at, steps = paw.groups.of(at), steps + 1
    end
    return false
  end
  for _, other in ipairs(f.parts or {}) do
    if other == id then
      return true
    end
  end
  return false
end

--- How many parts a fold holds.
local function size(f: Fold): integer
  if f.kind == "group" then
    local n = 1
    for _, id in ipairs(paw.groups.members(f.id)) do
      n = n + size({kind = "group", id = id})
    end
    return n
  end
  local n = 0
  for _, id in ipairs(f.parts or {}) do
    if exists(id) then
      n = n + 1
    end
  end
  return n
end

--- Whether a fold of parts or a block holds every part of the scope a
--- window shows, and a block all its time too: then it is open there, as
--- the window shows its inside.
local function is_whole_scope(f: Fold, win?: Window): boolean
  local s = paw.scope.current(win)
  if not (s and (f.kind == "parts" or is_block(f)) and paw.scope.limits_parts(s)) then
    return false
  end
  for _, id in ipairs(paw.scope.parts(s)) do
    if not holds(f, id) then
      return false
    end
  end
  if is_block(f) then
    local from, to = paw.scope.span(s)
    return from ~= nil and f.from <= from + 1e-9 and f.to >= to - 1e-9
  end
  return true
end

--- The rows that a window draws, from the rows of its parts without
--- its folds of parts: each closed fold of parts keeps its first row,
--- which stands for all of it.
function M.collapse(rows: {integer}, win?: Window): {integer}
  local closed: {Fold} = {}
  for _, f in ipairs(shown_folds(win)) do
    if f.kind == "parts" and f.closed and not is_whole_scope(f, win) then
      closed[#closed + 1] = f
    end
  end
  if #closed == 0 then
    return rows
  end
  local seen: {Fold: boolean} = {}
  local out: {integer} = {}
  for _, id in ipairs(rows) do
    local keep = true
    for _, f in ipairs(closed) do
      if holds(f, id) then
        keep = not seen[f]
        seen[f] = true
        break
      end
    end
    if keep then
      out[#out + 1] = id
    end
  end
  return out
end

--- The closed fold of parts that the row of a part stands for in a
--- window (the one a view shows by default), or nil: the part is the
--- first row of that fold.
function M.row(id: integer, win?: Window): Fold
  for _, f in ipairs(shown_folds(win)) do
    if f.kind == "parts" and f.closed and holds(f, id) and not is_whole_scope(f, win) then
      -- Its first part drawn, in the order of the parts of the scope.
      for _, other in ipairs(paw.scope.parts(paw.scope.current(win))) do
        if holds(f, other) then
          if other == id then
            return f
          end
          break
        end
      end
    end
  end
end

--- The name a fold shows: its own, else its group's.
function M.name(f: Fold): string
  if f.name then
    return f.name
  end
  if f.kind == "group" and exists(f.id) then
    return name_of(f.id)
  end
  if f.kind == "region" then
    local r = paw.regions and paw.regions.find({id = f.id})
    return r and r.name or "Region"
  end
  return "Fold"
end

--- What a fold holds, in words: `3 parts`, `8 bars`, `2 parts, 4 bars`.
function M.describe(f: Fold): string
  local n = size(f)
  local parts = string.format("%d part%s", n, n == 1 and "" or "s")
  if is_time(f) or is_block(f) then
    local from, to = span_of(f)
    local b = from and bars(from, to) or 0
    local time = string.format("%d bar%s", b, b == 1 and "" or "s")
    return is_block(f) and (parts .. ", " .. time) or time
  end
  return parts
end

--- How many parts of a fold are there.
function M.count(f: Fold): integer
  return size(f)
end

--- The closed time folds of a window (the one a view shows by default),
--- in order of time: the outermost of folds inside each other, and folds
--- that overlap as one. A fold that holds all the time of the window's
--- scope is open there.
function M.time_spans(win?: Window): {TimeSpan}
  local w = paw.scope.window(win)
  if not w then
    return {}
  end
  local list: {TimeSpan} = {}
  local function add(f: Fold, from: number, to: number, name: string)
    if from and to > from then
      list[#list + 1] = {from = from, to = to, cells = 3, fold = f, label = name .. " ▸ " .. bars(from, to)}
    end
  end
  if view_state.folds(w.id) then
    for _, node in ipairs(paw.regions and paw.regions.walk() or {}) do
      local r = node.region
      if region_closed(r.id, node.depth, w) then
        local f = region_entry(folds_of(w), r.id) or {kind = "region", id = r.id, closed = true}
        add(f, r.beat, r.beat + r.length, f.name or r.name)
      end
    end
  end
  for _, f in ipairs(folds_of(w)) do
    if f.kind == "range" and not is_block(f) and f.closed then
      add(f, f.from, f.to, f.name or "Fold")
    end
  end
  if #list == 0 then
    return list
  end
  local s_from, s_to = paw.scope.span(paw.scope.current(w))
  table.sort(
    list,
    function(a: TimeSpan, b: TimeSpan): boolean
      if a.from ~= b.from then
        return a.from < b.from
      end
      return a.to > b.to
    end
  )
  local out: {TimeSpan} = {}
  for _, s in ipairs(list) do
    local whole = s_from and s.from <= s_from + 1e-9 and s.to >= s_to - 1e-9
    local last = out[#out]
    if whole then
      -- The window shows its inside.
    elseif last and s.from < last.to - 1e-9 then
      last.to = math.max(last.to, s.to)
    else
      out[#out + 1] = s
    end
  end
  for _, s in ipairs(out) do
    s.cells = math.max(3, math.min(24, api.str_width(s.label) + 2))
  end
  return out
end

--- The closed time fold that a beat is on (`from` up to `to`), in a window.
function M.time_at(beat: number, win?: Window): TimeSpan
  for _, s in ipairs(M.time_spans(win)) do
    if beat >= s.from - 1e-9 and beat < s.to - 1e-9 then
      return s
    end
  end
end

-- Block folds ---------------------------------------------------------------------------

--- The closed block folds that a window draws (the one a view shows by
--- default), in the order they were made: each draws one frame over the
--- rows of its parts and its time. A block that holds all of the scope
--- the window shows is open there.
function M.blocks(win?: Window): {Fold}
  local out: {Fold} = {}
  for _, f in ipairs(shown_folds(win)) do
    if is_block(f) and f.closed and not is_whole_scope(f, win) then
      out[#out + 1] = f
    end
  end
  return out
end

--- The block fold at a part and a beat in a window, open or closed (a
--- closed one first), or nil.
local function block_at(id: integer, beat: number, win?: Window): Fold
  local found: Fold
  for _, f in ipairs(shown_folds(win)) do
    if is_block(f) and holds(f, id) and beat >= f.from - 1e-9 and beat < f.to - 1e-9 and not is_whole_scope(f, win) then
      if f.closed then
        return f
      end
      found = found or f
    end
  end
  return found
end

--- The closed block fold at a part and a beat in a window, or nil.
local function closed_block_at(id: integer, beat: number, win?: Window): Fold
  local f = id and not songmaster.is(id) and block_at(id, beat, win)
  return f and f.closed and f or nil
end

--- The closed block fold at the cursor in a window, or nil.
function M.block_at_cursor(win?: Window): Fold
  return closed_block_at(paw.cursor.part_id(), paw.cursor.beat, win)
end

--- Where a move from beat `old` to `new` stops in a stretch that is one
--- step (`from` up to `to`): its start, or its end when the move goes on
--- from its start. A beat outside the stretch stays as it is.
local function one_step(old: number, new: number, from: number, to: number): number
  if new > from + 1e-9 and new < to - 1e-9 then
    if old and new > old and old >= from - 1e-9 then
      return to
    end
    return from
  end
  return new
end

--- Where the cursor goes when it moves from beat `old` to `new`: a beat
--- inside a closed time fold is its start, or its end when the cursor
--- moves on from its start, so that a motion takes a fold as one step. A
--- closed block fold on the cursor's part is one step in the same way.
function M.over(old: number, new: number): number
  for _, s in ipairs(M.time_spans()) do
    local to = one_step(old, new, s.from, s.to)
    if to ~= new then
      return to
    end
  end
  local id = paw.cursor.part_id()
  for _, f in ipairs(M.blocks()) do
    if holds(f, id) then
      local to = one_step(old, new, f.from, f.to)
      if to ~= new then
        return to
      end
    end
  end
  return new
end

--- The row that stands for a part at a beat when the cursor moves by
--- rows: the first row of the closed block fold that holds the part
--- there, or nil when no closed block holds it. A closed block is one row
--- for `j` and `k`, as a closed fold is one line in Vim.
function M.row_stop(id: integer, beat: number): integer
  local f = closed_block_at(id, beat)
  if not f then
    return nil
  end
  for _, row in ipairs(paw.groups.rows()) do
    if holds(f, row) then
      return row
    end
  end
  return id
end

--- How many bars a block or a time fold covers (0 when its region is gone).
function M.bars(f: Fold): integer
  local from, to = span_of(f)
  return from and bars(from, to) or 0
end

--- The names of the parts of a block fold, in the order it holds them
--- (the order of the rows of the selection it came from): `Piano, Pad`.
--- With more than three, the first and how many more: `Piano +4`.
local function part_names(parts: {integer}): string
  local list: {string} = {}
  for _, id in ipairs(parts) do
    if exists(id) then
      list[#list + 1] = name_of(id)
    end
  end
  if #list > 3 then
    return list[1] .. " +" .. (#list - 1)
  end
  return table.concat(list, ", ")
end

--- The names of the parts of a block fold: `Piano, Pad`, or with more
--- than three, the first and how many more: `Piano +4`.
function M.part_names(f: Fold): string
  return part_names(f.parts or {})
end

--- The regions at a beat as folds, the innermost first, in a window: each
--- with its entry when it has one, and whether it is closed.
local function regions_around(beat: number, win?: Window): {Fold}
  local w = paw.scope.window(win)
  local out: {Fold} = {}
  local path = paw.regions and paw.regions.path(beat) or {}
  for i = #path, 1, -1 do
    local r = path[i]
    if r.length then
      local entry = w and region_entry(folds_of(w), r.id)
      out[#out + 1] = entry or {kind = "region", id = r.id, closed = region_closed(r.id, i, w)}
    end
  end
  return out
end

--- The folds at a part, in a window: the groups it is in (or is) and the
--- folds of parts that hold it, the smallest first.
local function around(id: integer, win?: Window): {Fold}
  local out: {Fold} = {}
  local folds = shown_folds(win)
  local at = paw.groups.is_group(id) and id or paw.groups.of(id)
  local steps = 0
  while at and steps < 32 do
    out[#out + 1] = group_entry(folds, at) or {kind = "group", id = at}
    at, steps = paw.groups.of(at), steps + 1
  end
  for _, f in ipairs(folds) do
    if f.kind == "parts" and holds(f, id) and not is_whole_scope(f, win) then
      out[#out + 1] = f
    end
  end
  table.sort(out, function(a: Fold, b: Fold): boolean return size(a) < size(b) end)
  return out
end

--- The fold at a part (the cursor's by default), in a window: the
--- largest closed one, which its row stands for, else the smallest. Nil
--- when the part is in none. At the cursor, a closed time fold or a
--- block that the cursor is in comes first.
function M.at(id?: integer, win?: Window): Fold
  if not id then
    -- At the cursor: a closed time fold it is on comes first, then a block.
    local s = M.time_at(paw.cursor.beat, win)
    if s then
      return s.fold
    end
    local part = paw.cursor.part_id()
    local block = part and not songmaster.is(part) and block_at(part, paw.cursor.beat, win)
    if block then
      return block
    end
  end
  id = id or paw.cursor.part_id()
  local list = (id and not songmaster.is(id)) and around(id, win) or {}
  for i = #list, 1, -1 do
    if list[i].closed then
      return list[i]
    end
  end
  if list[1] and (list[1].kind ~= "group" or #paw.groups.members(list[1].id) > 0) then
    return list[1]
  end
  -- Else the innermost region at the cursor.
  return regions_around(paw.cursor.beat, win)[1]
end

--- The closed fold at the cursor, in a window: the time fold that the
--- cursor is in, else the closed block that it is in, else the fold that
--- the cursor's row stands for. Nil when the cursor is on no closed fold.
function M.closed_at(win?: Window): Fold
  local s = M.time_at(paw.cursor.beat, win)
  if s then
    return s.fold
  end
  local f = M.at(nil, win)
  if f and f.closed and not is_time(f) then
    return f
  end
end

--- Whether a part is drawn in the rows of the current window.
local function shown(id: integer): boolean
  for _, row in ipairs(paw.groups.rows()) do
    if row == id then
      return true
    end
  end
  return false
end

--- The cursor does not stay on a part that is folded away: it goes to the
--- row that stands for it.
function M.reveal()
  local id = paw.cursor.part_id()
  if not id or songmaster.is(id) or shown(id) then
    return
  end
  for _, row in ipairs(paw.groups.rows()) do
    local f = M.row(row)
    if f and holds(f, id) then
      return paw.cursor.set_part(row)
    end
    if paw.groups.is_group(row) and M.group_closed(row) and holds({kind = "group", id = row}, id) then
      return paw.cursor.set_part(row)
    end
  end
end

--- Close or open a fold of a window: `on` nil flips it. A group that is
--- opened keeps no entry.
local function set(f: Fold, on: boolean, win?: Window, made?: types.WindowFolds): boolean
  local kept, w = own(win)
  kept = made or kept
  local folds = kept.folds
  if on == nil then
    on = not f.closed
  end
  if f.kind == "group" then
    local entry, i = group_entry(folds, f.id)
    if not on then
      if i then
        table.remove(folds, i)
      end
    elseif entry then
      entry.closed = true
    else
      folds[#folds + 1] = {kind = "group", id = f.id, closed = true}
    end
  elseif f.kind == "region" then
    local entry = region_entry(folds, f.id)
    if not entry then
      entry = {kind = "region", id = f.id}
      folds[#folds + 1] = entry
    end
    entry.closed = on
  else
    local i = index_of(folds, f)
    if i then
      folds[i].closed = on
    end
  end
  view_state.set_folds(w.id, kept)
  f.closed = on
  -- The cursor goes to the start of a time fold that it is in, its column.
  local from, to = span_of(f)
  if on and is_time(f) and from and paw.cursor.beat > from and paw.cursor.beat < to then
    paw.cursor.set_beat(from)
  end
  touched()
  M.reveal()
  return on
end

--- Fold a group into its row, or open it, in a window: `on` nil flips it.
function M.set_group(group: integer, on?: boolean, win?: Window)
  if not paw.groups.is_group(group) then
    return
  end
  set({kind = "group", id = group, closed = M.group_closed(group, paw.scope.holder(win))}, on, win)
end

--- Toggle the fold at a part (the cursor's by default), as `za`.
--- Returns it, or nil and the reason.
function M.toggle(id?: integer, win?: Window): Fold, string
  local f = M.at(id, win)
  if not f then
    return nil, "no fold here: `zf` makes one"
  end
  f.closed = set(f, nil, win)
  return f
end

--- Close the fold at the cursor, as `zc`; on a closed fold, the one
--- around it. Returns it, or nil and the reason.
function M.close(id?: integer, win?: Window): Fold, string
  -- An open block at the cursor closes first.
  if not id then
    local block = M.at(nil, win)
    if block and is_block(block) and not block.closed then
      set(block, true, win)
      return block
    end
  end
  id = id or paw.cursor.part_id()
  local list = id and around(id, win) or {}
  for _, f in ipairs(list) do
    if not f.closed and size(f) > 1 then
      set(f, true, win)
      return f
    end
  end
  for _, f in ipairs(regions_around(paw.cursor.beat, win)) do
    if not f.closed then
      set(f, true, win)
      return f
    end
  end
  return nil, #list == 0 and "no fold here: `zf` makes one" or "every fold here is closed"
end

--- Open the fold at the cursor (the one its row stands for). Returns it,
--- or nil and the reason.
function M.open(id?: integer, win?: Window): Fold, string
  local f = M.at(id, win)
  if not (f and f.closed) then
    return nil, "no closed fold here"
  end
  set(f, false, win)
  return f
end

--- The names of the folds of a window.
local function used_names(folds: {Fold}): {string: boolean}
  local used: {string: boolean} = {}
  for _, f in ipairs(folds) do
    if f.name then
      used[f.name] = true
    end
  end
  return used
end

--- A name for a new fold: `Fold 1`, or the next number free in the window.
local function new_name(folds: {Fold}): string
  local used = used_names(folds)
  local n = 1
  while used["Fold " .. n] do
    n = n + 1
  end
  return "Fold " .. n
end

--- A name for a new block fold: its parts and its bars, in the bars the
--- window counts (`Piano, Pad 9-24`), and a number after it when the
--- window has a fold of that name (`Piano, Pad 9-24 2`).
local function block_name(folds: {Fold}, parts: {integer}, from: number, to: number): string
  local offset = paw.scope.bar_offset()
  local first = paw.time.bar_of(from) - offset
  local last = paw.time.bar_of(math.max(from, to - 1e-6)) - offset
  local name = part_names(parts) .. " " .. (first == last and tostring(first) or (first .. "-" .. last))
  local used = used_names(folds)
  local n = 1
  local free = name
  while used[free] do
    n = n + 1
    free = name .. " " .. n
  end
  return free
end

--- Make a fold of what a scope covers (`zf{motion}`), closed, in a
--- window: a group folds into its row (`zfag`), parts into one row named
--- `Fold 1` (`Vjjzf`), a region or bars on every part into a column
--- (`zfar`), and some parts for some bars into one frame (a visual block,
--- then `zf`). Returns it, or nil and the reason.
function M.make(spec: contracts.Scope, win?: Window): Fold, string
  if not spec then
    return nil, "nothing to fold"
  end
  local kept, w = own(win)
  local folds = kept.folds
  if spec.kind == "group" then
    if not paw.groups.is_group(spec.id) then
      return nil, "not a group"
    end
    M.set_group(spec.id, true, win)
    return (group_entry(folds_of(w), spec.id))
  end
  if spec.kind == "part" then
    spec = {kind = "parts", parts = {spec.id}}
  end
  if spec.kind == "parts" or (spec.kind == "range" and spec.parts and not spec.from) then
    if not spec.parts or #spec.parts < 2 then
      return nil, "a fold of parts holds two or more"
    end
    local f: Fold = {kind = "parts", parts = {}, name = spec.name or new_name(folds), closed = true}
    for i, id in ipairs(spec.parts) do
      f.parts[i] = id
    end
    folds[#folds + 1] = f
    view_state.set_folds(w.id, kept)
    touched()
    M.reveal()
    return f
  end
  if spec.kind == "region" then
    local from = span_of({kind = "region", id = spec.id})
    if not from then
      return nil, "no region there"
    end
    local f: Fold = {kind = "region", id = spec.id}
    set(f, true, win)
    return (region_entry(folds_of(w), spec.id))
  end
  if spec.kind == "range" and spec.from and spec.to and spec.to > spec.from then
    -- Time on every part of the window: a time fold. On some parts only:
    -- a block, which keeps its list of parts.
    local all = paw.scope.parts(paw.scope.current(paw.scope.holder(win)))
    local f: Fold = {kind = "range", from = spec.from, to = spec.to, name = spec.name}
    if spec.parts and #spec.parts < #all then
      f.parts = {}
      for i, id in ipairs(spec.parts) do
        f.parts[i] = id
      end
    end
    -- A block is named by what it covers; a time fold `Fold 1`.
    f.name = f.name or (f.parts and block_name(folds, f.parts, f.from, f.to) or new_name(folds))
    folds[#folds + 1] = f
    set(f, true, win, kept)
    return f
  end
  return nil, "nothing to fold there: `zfar` a region, `zfag` a group, `Vjzf` parts"
end

--- Delete the fold at a part (the cursor's by default), as `zd`: the
--- fold goes, its parts stay, drawn as before. Returns it, or nil and the
--- reason.
function M.delete(id?: integer, win?: Window): Fold, string
  local f = M.at(id, win)
  local kept, w = own(win)
  local i = f and index_of(kept.folds, f)
  if i then
    table.remove(kept.folds, i)
    view_state.set_folds(w.id, kept)
    touched()
    return f
  end
  if f and f.kind == "region" then
    return nil, "a region folds by its level: `zr` opens a level, `zR` all"
  end
  return nil, "no fold here"
end

--- Delete every fold of a window, as `zE`. Returns how many there were.
function M.clear(win?: Window): integer
  local w = paw.scope.holder(win)
  if not w then
    error("no window to fold in", 0)
  end
  local n = #folds_of(w)
  view_state.set_folds(w.id, nil)
  touched()
  return n
end

--- Close every fold of a window, every group too (`zM`), or open them
--- all (`zR`).
function M.all(on: boolean, win?: Window)
  local kept, w = own(win)
  local folds = kept.folds
  -- The regions follow the level: all of them closed, or all open.
  for i = #folds, 1, -1 do
    if folds[i].kind == "region" then
      table.remove(folds, i)
    end
  end
  kept.level = on and 0 or nil
  if on then
    for _, id in ipairs(paw.scope.parts(paw.scope.current(w))) do
      if paw.groups.is_group(id) and #paw.groups.members(id) > 0 and not group_entry(folds, id) then
        folds[#folds + 1] = {kind = "group", id = id, closed = true}
      end
    end
    for _, f in ipairs(folds) do
      f.closed = true
    end
  else
    local keep: {Fold} = {}
    for _, f in ipairs(folds) do
      if f.kind ~= "group" then
        f.closed = false
        keep[#keep + 1] = f
      end
    end
    kept.folds = keep
  end
  view_state.set_folds(w.id, kept)
  touched()
  M.reveal()
end

--- The deepest level of regions.
local function deepest(): integer
  local n = 0
  for _, node in ipairs(paw.regions and paw.regions.walk() or {}) do
    n = math.max(n, node.depth)
  end
  return n
end

--- Close one more level of regions in a window (`zm`, `delta` -1: the
--- deepest open level first), or open one (`zr`, 1), as the `foldlevel`
--- option of Vim. The regions that `za` or `zf` opened or closed follow
--- the level again. Returns the level: how many levels stay open.
function M.level(delta: integer, win?: Window): integer
  local kept, w = own(win)
  local folds = kept.folds
  local max = deepest()
  local now = kept.level or max
  local new = math.max(0, math.min(max, math.min(now, max) + delta))
  for i = #folds, 1, -1 do
    if folds[i].kind == "region" then
      table.remove(folds, i)
    end
  end
  kept.level = new < max and new or nil
  view_state.set_folds(w.id, kept)
  local s = M.time_at(paw.cursor.beat, win)
  if s then
    paw.cursor.beat = s.from
  end
  touched()
  return new
end

-- The cursor takes a folded span and a closed block as one step (`l`,
-- `w`, `b`, `e`), and a closed block as one row (`j`, `k`).
paw.cursor.over = M.over
--- The closed time folds of the window: the grid takes each as one cell.
timegrid.spans = function(): {axis.Folded} return M.time_spans() end
paw.cursor.stop = M.row_stop

return M
