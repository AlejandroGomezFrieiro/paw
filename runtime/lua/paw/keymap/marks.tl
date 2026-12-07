-- The jump list, the change list and the automatic marks of the keymap
-- (paw/keymap.tl gives their functions as `paw.keymap.goto_mark`,
-- `push_jump`, `jump`, `change`, `set_auto` and the others). The marks of
-- the song are in paw/marks.tl. The kernel keeps the automatic marks of
-- each seat (`paw.api.mark_auto` and `mark_auto_set`).
--
-- A place is what the focused view's grid gives: `grid.mark()` when the
-- view keeps places that move with what is there, else the row and the
-- column of the cursor. A place on the jump list also keeps the scope of
-- the window (paw/scope.tl), so that `<C-o>` comes back into the scope.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local type contracts = require("paw.contracts")
local type registry = require("paw.registry")
local type partial = require("paw.partial")
local type SeatsModule = require("paw.seats")
local type UtilModule = require("paw.util")
local type types = require("paw.types")
local api = require("paw.api")

local type Place = contracts.GridMark

--- The automatic marks of one timeline (`[`, `]`, `<`, `>`, `^`, `"`): a
--- place each, `{ beat, part }`.
local type Autos = {string: Place}

--- The places of one view, oldest first. `at` is where `<C-o>` or `g;`
--- stands while it walks the list (nil at the end).
local record Places is {Place}
  at: integer
end

--- What belongs to a project: the automatic marks by timeline (`song`, or
--- the id of a subproject), and the jump lists and the places of the edits
--- by view (`paw.shada` keeps them).
local interface ProjectPlaces
  auto: {string: Autos}
  jumps: {string: {Place}}
  changes: {string: {Place}}
end

--- What each seat has its own of, besides its automatic marks.
local record Kept
  jumps: {string: Places}
end

-- paw/ui.tl and paw/scope.tl name the types of paw/keymap.tl, so this
-- module declares only the parts of them that it reads.
local record Ui
  focused: string
  views: registry.Registry<contracts.View>
end
local record Scope
  current: function(): contracts.Scope
  restore: function(s: contracts.Scope)
  same: function(a: contracts.Scope, b: contracts.Scope): boolean
end
local record Marks
  timeline: function(): integer
end
local record Paw is partial.Paw
  ui: Ui
  scope: Scope
  seats: SeatsModule
  util: UtilModule
  marks: Marks
end
local paw = (_G as {string: Paw}).paw

local record M
  type Place = Place
  type Places = Places
  type ProjectPlaces = ProjectPlaces
  type Autos = Autos
  --- Called on each jump that goes into the jump list: paw/keymap.tl sets
  --- it, to count the jumps (`paw.keymap.jump_serial`).
  on_jump: function()
end

local jumps: {string: Places} = {} -- view -> the places jumped from
local changes: {string: Places} = {} -- view -> places where the project was edited, newest last

-- Each seat has jumps of its own; the places of the edits are the
-- project's, the same for every seat.
paw.seats.keep(
  "keymap.marks",
  function(): Kept return {jumps = jumps} end,
  function(k: Kept) jumps = k.jumps end,
  function(): Kept return {jumps = {}} end
)

--- The grid of the focused view: the cursor that keys move, if the view has one.
function M.grid(): contracts.Grid
  local view = paw.ui.views:get(paw.ui.focused)
  return view and view.grid
end

local function position(g: contracts.Grid): Place
  if g.mark then
    return g.mark()
  end
  local row, col = g.get()
  return {row, col}
end

--- A place on the jump list: where the cursor is, with the scope of the
--- window, so that `<C-o>` comes back into the scope.
local function spot(g: contracts.Grid): Place
  local pos = position(g)
  if paw.scope then
    pos.scoped, pos.scope = true, paw.scope.current()
  end
  return pos
end

local function go(g: contracts.Grid, pos: Place)
  if pos.scoped and paw.scope then
    paw.scope.restore(pos.scope)
  end
  if g.jump then
    return g.jump(pos)
  end
  g.set(pos[1] as number, pos[2] as number)
end

-- Two places are the same when each of their parts is: the row, the
-- column and what else the view keeps (`grid.mark`), and the scope. A
-- place in the song is not the same place in a scope.
local function same(a: Place, b: Place): boolean
  for i = 1, math.max(#a, #b) do
    if a[i] ~= b[i] then
      return false
    end
  end
  if a.part ~= b.part or a.beat ~= b.beat or a.scoped ~= b.scoped then
    return false
  end
  return a.scope == b.scope or (paw.scope ~= nil and paw.scope.same(a.scope, b.scope))
end

-- Add `here` at the end of a list of places, unless it is there already,
-- and keep the newest 100.
local function append(list: Places, here: Place)
  if list[#list] and same(list[#list], here) then
    return
  end
  list[#list + 1] = here
  if #list > 100 then
    table.remove(list, 1)
  end
end

--- Remember where the cursor is before it goes somewhere far away, or the
--- place `from` of the grid of the focused view (a jump that the kernel
--- made, crates/paw-core/src/keymap.rs).
function M.push_jump(from?: Place)
  local g = M.grid()
  if not g then
    return
  end
  M.on_jump()
  local list = jumps[paw.ui.focused] or {}
  jumps[paw.ui.focused] = list
  if list.at then
    for i = #list, list.at + 1, -1 do
      list[i] = nil
    end
    list.at = nil
  end
  if from and paw.scope then
    from.scoped, from.scope = true, paw.scope.current()
  end
  append(list, from or spot(g))
end

--- Return through the places of the jumps (with a negative `n`, go forward again).
function M.jump(n: integer)
  local g, list = M.grid(), jumps[paw.ui.focused]
  if not (g and list) or #list == 0 then
    return
  end
  if not list.at then
    local here = spot(g)
    if not same(list[#list], here) then
      list[#list + 1] = here
    end
    list.at = #list
  end
  list.at = math.floor(paw.util.clamp(list.at - n, 1, #list))
  go(g, list[list.at])
end

--- Remember where the cursor is after a command that edited the project,
--- or the place `at` where a command of the kernel left it.
function M.push_change(at?: types.AutoPlace)
  local g = M.grid()
  if not g then
    return
  end
  local list = changes[paw.ui.focused] or {}
  changes[paw.ui.focused] = list
  list.at = nil
  append(list, at and {beat = at.beat, part = at.part} as Place or position(g))
end

--- Go to where an earlier edit happened (`n` back, a negative `n` forward
--- again). The first step from the place of the last edit goes to the one before.
function M.change(n: integer)
  local g, list = M.grid(), changes[paw.ui.focused]
  if not (g and list) or #list == 0 then
    return paw.notify("no changes yet in this view", "warn")
  end
  local at = list.at
  if not at then
    at = #list + 1
    if same(list[#list], position(g)) then
      at = at - 1
    end
  end
  local to = at - n
  if to < 1 then
    return paw.notify("at the oldest change", "warn")
  end
  if to > #list then
    return paw.notify("at the newest change", "warn")
  end
  list.at = to
  go(g, list[to])
end

--- The places that the cursor jumped from in a view, oldest first.
function M.jumps(view?: string): Places
  return jumps[view or paw.ui.focused] or {}
end

--- The places edits happened in a view, oldest first.
function M.changes(view?: string): Places
  return changes[view or paw.ui.focused] or {}
end

--- The subproject of the timeline of the window, or nil for the song.
local function timeline(): integer
  return paw.marks and paw.marks.timeline()
end

--- Set the automatic mark `name` (`[`, `]`, `<`, `>`, `^` or `"`) of the
--- timeline of the window to `place`. The project does not keep it.
function M.set_auto(name: string, place: Place)
  api.mark_auto_set(timeline(), name as types.AutoName, place.beat, place.part)
end

--- The place of the automatic mark `name` in the timeline of the window, or nil.
function M.auto(name: string): Place
  local place = api.mark_auto(timeline(), name as types.AutoName)
  return place and {beat = place.beat, part = place.part} as Place
end

--- With `'` or a backtick as the name, return to the start of the last
--- jump. With `.`, go to the place of the last edit.
function M.goto_mark(name: string)
  local g = M.grid()
  if not g then
    return
  end
  if name == "." then
    local list = changes[paw.ui.focused]
    if not list or #list == 0 then
      return paw.notify("no changes yet in this view", "warn")
    end
    M.push_jump()
    return go(g, list[#list])
  end
  if name == "'" or name == "`" then
    local list = jumps[paw.ui.focused]
    if not list or #list == 0 then
      return
    end
    local here = spot(g)
    go(g, list[#list])
    list[#list], list.at = here, nil
    return
  end
end

--- What belongs to a project, for `paw.shada`: the automatic marks, the
--- jump lists (without where `<C-o>` is) and the places of the edits.
function M.shada_project(): ProjectPlaces
  local out: ProjectPlaces = {auto = {}, jumps = {}, changes = {}}
  for _, mark in ipairs(api.marks_auto()) do
    local key = mark.nest and tostring(mark.nest) or "song"
    out.auto[key] = out.auto[key] or {}
    out.auto[key][mark.name as string] = {beat = mark.beat, part = mark.part} as Place
  end
  for view, list in pairs(jumps) do
    out.jumps[view] = {table.unpack(list)}
  end
  for view, list in pairs(changes) do
    out.changes[view] = {table.unpack(list)}
  end
  return out
end

--- The names of the automatic marks, which the shada file may hold.
local AUTO_NAMES: {string: boolean} = {
  ["["] = true,
  ["]"] = true,
  ["<"] = true,
  [">"] = true,
  ["^"] = true,
  ['"'] = true,
}

--- `v` as a whole number, or nil: an id that the shada file holds.
local function whole(v: string | number): integer
  local n = tonumber(v)
  if n and n == math.floor(n) then
    return math.floor(n)
  end
end

--- Put back what `shada_project` gave, in place of the marks and places
--- now. A mark that the file holds with a name or a place that is wrong
--- is left out, and the rest comes back.
function M.shada_set_project(data: ProjectPlaces)
  for view in pairs(jumps) do
    jumps[view] = nil
  end
  for view in pairs(changes) do
    changes[view] = nil
  end
  local autos: {types.AutoMark} = {}
  for key, set in pairs(data.auto or {}) do
    local nest = whole(key)
    if (nest or key == "song") and type(set) == "table" then
      for name, place in pairs(set) do
        local good = AUTO_NAMES[name] and type(place) == "table" and type(place.beat) == "number"
        local part = good and whole(place.part)
        if good and (part or place.part == nil) then
          autos[#autos + 1] = {nest = nest, name = name as types.AutoName, beat = place.beat, part = part}
        end
      end
    end
  end
  api.marks_auto_replace(autos)
  for view, list in pairs(data.jumps or {}) do
    jumps[view] = list as Places
  end
  for view, list in pairs(data.changes or {}) do
    changes[view] = list as Places
  end
end

return M
