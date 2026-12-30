-- Scopes: a view of a part of the song, as REAPER's subprojects let a large
-- project be worked on one section at a time, but with one project and one
-- undo tree. A scope is a set of parts, a stretch of time, or both:
--
--   paw.scope.narrow("Strings")   -- a group and every part in it
--   paw.scope.narrow("Bridge")    -- a region: every part, in its time
--   paw.scope.enter({ kind = "range", parts = { 3, 4 }, from = 64, to = 96 })
--   paw.scope.widen()             -- up one level; `widen(true)` up to the song
--   paw.scope.next(1)             -- the next scope beside this one (`]z`)
--   paw.scope.current()           -- the scope shown, or nil for the song
--   paw.scope.parts()            -- the parts it shows, in order
--   paw.scope.span()              -- its time, `from, to` in beats, or nil for all of it
--
-- A scope belongs to a window, as Vim's folds do: the kernel keeps the
-- scope stack of each window of each seat (`paw.api.scope_get`), and this
-- module reads it as a chain of levels, each naming its parent, so that a
-- split shows the song beside the bridge. A split starts with the scope of the
-- window it is split from. What a view shows while it draws is the scope
-- of the window it draws (`paw.ui.drawing_win`); everything else reads the
-- scope of the current window. The tab is named after the scope of its
-- current window. The project's screen (`screen.json`) keeps the stacks.
--
-- Scopes nest: a scope entered inside another is its child, and shows only
-- what both show (the strings in the bridge). What a scope shows is always
-- its own part intersected with its parent's, so that a group or a region
-- that changes changes the scopes made of it at once.
--
-- The scope is view state: entering and leaving change nothing in the
-- project and make no undo step. The kernel tells a listener of
-- `scope.changed` at the end of the turn, and with no listener it calls no
-- Lua. Entering, leaving and `]z` are jumps: `<C-o>` comes back into the
-- scope and to the place (paw/keymap.tl).
--
-- In a scope with time, bars count from 1 at its start (`scopebars`); the
-- loop is its time while its window is in front (`scopeloop`); the cursor
-- stays in it. What the parts outside do is `paw.opt.scope_rest`: "play"
-- (the default), "mute", or "frozen": each part of the rest is rendered in
-- the background and played from its file, so that its devices rest (see
-- paw/freeze.lua). None of it touches the project.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local fs = require("paw.fs")
local consts = require("paw.types.consts")
local util = require("paw.util")
local songmaster = require("paw.songmaster")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local options = require("paw.options")
local command = require("paw.command")
local derived = require("paw.derived")
local timegrid = require("paw.timegrid")
local seats = require("paw.seats")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type KeymapModule = require("paw.keymap")
local type LayoutModule = require("paw.layout")
local type GroupsModule = require("paw.groups")
local type RegionsModule = require("paw.regions")
local type TextbufModule = require("paw.textbuf")

local type Scope = contracts.Scope
local type Kind = contracts.ScopeKind
local type Window = contracts.Window
local type Node = LayoutModule.Node

--- The loop that was set before a scope set its own.
local record Loop
  start: number
  stop: number
  enabled: boolean
end

--- A part, by its id or itself.
local type PartRef = integer | contracts.PartHandle

--- What `paw.ui.input` takes.
local record InputOptions
  prompt: string
  text: string
  label: string
end

--- An entry of the scope picker (`<leader>zz`): a scope to enter, or a
--- level of the window's stack to go back up to (`level`, nil `scope` for
--- the song). `fold` is the window's fold that the scope is made of.
local record Item
  scope: Scope
  level: boolean
  fold: contracts.Fold
  kind: string
  label: string
end

local record M
  type Scope = Scope
  type Kind = Kind
  type Item = Item
  source: contracts.PickSource<Item>
  --- The event `scope.changed`: a window shows a different scope
  --- (`paw.scope`), or the whole song. `levels` is the scope stack of the
  --- window, outermost first, and empty for the song. `group` is the
  --- innermost group of the scope, if any. The kernel gives it at the end
  --- of the turn, and only to a listener of `scope.changed` or `scope.*`.
  changed: events.Event<kernel.ScopeChanged>
  --- Called with the window and its new scope (nil for the song) each
  --- time an action shows another scope in a window, before the frame:
  --- the subprojects follow it (paw/nest.tl).
  shown: {function(win: integer, level: Scope)}
  --- True if two scope stacks have the same levels.
  same: function(a: Scope, b: Scope): boolean
  local_beat: function(song_beat: number, s?: Scope): number
end

local opt = options.opt
options.define(
  "scope_rest", "play", {values = {"play", "mute", "frozen"}}
) -- what the parts outside a scope do: "play", "mute" or "frozen"
-- The ruler has one numbering: the status line shows the song's place
-- next to the scope's, so a second row of the song's bars only mixed two
-- numberings under one another.
options.define(
  "scopebars", "local", {values = {"local", "song"}}
) -- bar numbers in a scope with time: "local" (from 1 at its start) or "song"
options.define("scopeloop", true) -- entering a scope with time loops its time while its window is in front

M.changed = kernel.scope_changed
M.shown = {}
--- `part.added`, which says whether undo or a load put the part back.
local record Added
  id: integer
  restored: boolean
end
local added: events.Event<Added> = events.event("part.added")
local tab_enter: events.Event<events.Payload> = events.event("tab.enter")
local record WinEvent
  win: integer
end
local win_enter: events.Event<WinEvent> = events.event("win.enter")
local win_closed: events.Event<WinEvent> = events.event("win.closed")

local function L(): LayoutModule
  return paw.layout
end
local function groups(): GroupsModule
  return paw.groups
end
local function keymap(): KeymapModule
  return paw.keymap
end

local function id_of(part: PartRef): integer
  if part is contracts.PartHandle then
    return part.id
  end
  return part
end

local function exists(id: integer): boolean
  return util.exists(api.part_get, id)
end

local function name_of(id: integer): string
  return (api.part_get as function(integer, string): string)(id, "name")
end

--- A part's subproject, or nil for a part of the song (one field: quick).
local nest_field = api.part_get as function(id: integer, key: string): integer
local function nest_of(id: integer): integer
  local ok, nest = pcall(nest_field, id, "nest") as (boolean, integer)
  return ok and nest or nil
end

local nest_get = api.nest_get as function(id: integer, key: string): string | number
local function nest_exists(id: integer): boolean
  for _, other in ipairs(api.nest_list()) do
    if other == id then
      return true
    end
  end
  return false
end

-- The regions asked for by id, kept until the project or an event changes.
-- `span` asks for its region for each lane and each bar of the ruler in a
-- frame. The tree of regions (`paw.regions.node`) is a value of
-- `paw.derived` that an edit of a note does not make stale, but each read
-- of it asks the kernel whether the project changed. The key is
-- `paw.events.stamp()`, as for the kept windows of the screen and the
-- marks of paw/groups.tl. `false`: no region has that id.
local regions_read: {integer: RegionsModule.Region | boolean} = {}
local regions_stamp = -1

local function region(id: integer): RegionsModule.Region
  local now = events.stamp()
  if now ~= regions_stamp then
    regions_read, regions_stamp = {}, now
  end
  local kept = regions_read[id]
  if kept == nil then
    local node = paw.regions and paw.regions.node(id)
    kept = node and node.region or false
    regions_read[id] = kept
  end
  return kept ~= false and kept as RegionsModule.Region or nil
end

--- Whether the source of one level is still there.
local function valid(s: Scope): boolean
  if s.kind == "group" then
    return exists(s.id) and groups().is_group(s.id)
  end
  if s.kind == "part" then
    return exists(s.id)
  end
  if s.kind == "region" then
    return region(s.id) ~= nil
  end
  if s.kind == "nest" then
    return nest_exists(s.id)
  end
  return true
end

--- The views whose windows keep a scope stack of their own. A window of
--- another view (the mixer, the devices view, the piano roll) shows the
--- scope of the arrange window of its tab that had the keyboard last.
local own_views: {string: boolean} = {arrange = true}

--- The window that keeps the scope stack a window shows.
local function owner(w: Window): Window
  if not w or own_views[w.view] then
    return w
  end
  local u = paw.ui
  local order = {u.tab}
  for i = 1, #u.tabs do
    if i ~= u.tab then
      order[#order + 1] = i
    end
  end
  for _, i in ipairs(order) do
    local t = u.tabs[i]
    if t and L().find_id(t.layout, w.id) then
      local id = t.last and t.last.arrange
      local found: Window = id and L().find_id(t.layout, id)
      if not (found and found.view == "arrange") then
        found = L().find(t.layout, "arrange")
      end
      return found or w
    end
  end
  return w
end

--- The keeper of the window that a draw reads, kept for that draw only
--- (`paw.ui.draws`): a draw reads the scope many times.
local kept_draw: integer
local kept_for, kept_owner: Window, Window

--- The window whose scope is meant when reading: the one given, else the
--- one being drawn, else the current one; its stack's keeper.
local function window_of(win?: Window): Window
  local u = paw.ui
  local drawing = u.drawing_win
  if not drawing or win and win ~= drawing then
    return owner(win or L().current())
  end
  if kept_draw ~= u.draws or kept_for ~= drawing then
    kept_draw, kept_for, kept_owner = u.draws, drawing, owner(drawing)
  end
  return kept_owner
end

--- The window whose scope an action changes: the one given, else the
--- current one; its stack's keeper.
local function holder(win?: Window): Window
  return owner(win or L().current())
end

--- The window whose scope and folds a view shows: the one given, else
--- the one being drawn, else the current one; for a view that keeps no
--- stack of its own (the mixer), the arrange window of its tab.
function M.window(win?: Window): Window
  return window_of(win)
end

--- The window whose scope and folds an action changes: the one given,
--- else the current one; its stack's keeper.
function M.holder(win?: Window): Window
  return holder(win)
end

--- A level, or the first level above it whose source is still there.
local function live(s: Scope): Scope
  while s and not valid(s) do
    s = s.parent
  end
  return s
end

--- The scope stacks of the windows of this seat that were read from the
--- kernel, by the id of the window: `chains` holds the innermost level of
--- each (nil for the song), and `checked` the windows whose chain is that
--- of `revision`. A stack that did not change keeps its table, because
--- callers compare scopes as tables (`follow`, the jump list).
local record Read
  revision: integer
  chains: {integer: Scope}
  checked: {integer: boolean}
end
local read: Read = {revision = -1, chains = {}, checked = {}}
seats.keep(
  "scope.read",
  function(): Read return read end,
  function(r: Read) read = r end,
  function(): Read return {revision = -1, chains = {}, checked = {}} end
)

--- A scope stack as plain data, outermost first, as the kernel keeps it.
local function levels_of(s: Scope): {types.ScopeLevel}
  local out: {types.ScopeLevel} = {}
  while s do
    table.insert(
      out, 1, {kind = s.kind, id = s.id, parts = s.parts, from = s.from, to = s.to, name = s.name, clip = s.clip}
    )
    s = s.parent
  end
  return out
end

--- A scope stack from its plain data: the innermost level, each naming its parent.
local function chain_of(levels: {types.ScopeLevel}): Scope
  local s: Scope
  for _, level in ipairs(levels or {}) do
    s = {
      kind = level.kind,
      id = level.id,
      parts = level.parts,
      from = level.from,
      to = level.to,
      name = level.name,
      clip = level.clip,
      parent = s,
    }
  end
  return s
end

--- True if two levels are made of the same source, parts and time.
local function same_level(a: Scope, b: Scope): boolean
  if not (a and b) or a.kind ~= b.kind or a.id ~= b.id or a.from ~= b.from or a.to ~= b.to or a.clip ~= b.clip then
    return false
  end
  return table.concat(a.parts or {}, ",") == table.concat(b.parts or {}, ",")
end

--- True if two scope stacks have the same levels, with the same names.
local function same_stack(a: Scope, b: Scope): boolean
  while a and b do
    if not same_level(a, b) or a.name ~= b.name then
      return false
    end
    a, b = a.parent, b.parent
  end
  return a == b
end
M.same = same_stack

--- The scope stack that the kernel keeps for a window, as a chain.
local function shown(w: Window): Scope
  if not w then
    return nil
  end
  local now = api.scope_revision()
  if now ~= read.revision then
    read.revision, read.checked = now, {}
  end
  if not read.checked[w.id] then
    local kept = read.chains[w.id]
    local got = chain_of(api.scope_get(w.id))
    if not same_stack(kept, got) then
      read.chains[w.id] = got
    end
    read.checked[w.id] = true
  end
  return read.chains[w.id]
end

--- Keep the scope stack `s` of a window in the kernel. With `start`, the
--- window starts now with it, and no listener hears of it.
local function store(w: Window, s: Scope, start?: boolean)
  local levels = levels_of(s)
  local revision: integer
  if start then
    revision = api.scope_start(w.id, levels)
  else
    revision = api.scope_set(w.id, levels)
  end
  if revision ~= read.revision then
    read.revision, read.checked = revision, {}
  end
  read.chains[w.id], read.checked[w.id] = s, true
end

--- Give a window that starts now (a split, a window of a saved screen)
--- the scope stack `levels`, outermost first. No listener hears of it.
function M.start(win: Window, levels: {types.ScopeLevel})
  store(win, chain_of(levels), true)
end

--- The scope stack of a window as plain data, outermost first: what the
--- project's screen keeps.
function M.levels(win: Window): {types.ScopeLevel}
  return levels_of(shown(win))
end

--- The levels of the scope `s` as plain data, outermost first, and empty
--- for the song: the form that the kernel keeps.
function M.levels_of(s: Scope): {types.ScopeLevel}
  return levels_of(s)
end

--- The scope that `levels` (as `levels_of` gives them) make, or nil for
--- the song.
function M.chain(levels: {types.ScopeLevel}): Scope
  return chain_of(levels)
end

--- The scope a window shows, or nil for the song: the window given, else
--- the window being drawn, else the current one. A level whose group,
--- part or region is gone is left out.
function M.current(win?: Window): Scope
  local w = window_of(win)
  return w and live(shown(w))
end

--- The window of a tab that has the keyboard there.
local function tab_window(tab: LayoutModule.Tab): Window
  return tab.win and L().find_id(tab.layout, tab.win) or L().windows(tab.layout)[1]
end

--- The innermost group of a scope's path (the current scope by default):
--- what a narrowed window's parts are shown under. Nil when no level is a group.
function M.group(s?: Scope): integer
  s = s or M.current()
  while s do
    if s.kind == "group" and valid(s) then
      return s.id
    end
    s = s.parent
  end
end

--- Whether one level, alone, shows a part.
local function own_contains(s: Scope, id: integer): boolean
  if s.kind == "group" then
    local at, steps = id, 0
    while at and steps < 32 do
      if at == s.id then
        return true
      end
      at, steps = groups().of(at), steps + 1
    end
    return false
  elseif s.kind == "part" then
    return id == s.id
  elseif s.kind == "nest" then
    return nest_of(id) == s.id
  elseif s.parts then
    for _, other in ipairs(s.parts) do
      if other == id then
        return true
      end
    end
    return false
  end
  return true
end

--- A scope as given: a scope, a group's id, or nil for the current one.
local function resolve(s: Scope | integer): Scope
  if s is integer then
    return {kind = "group", id = s}
  end
  return s or M.current()
end

--- True if a scope (the current one by default; a group's id is a scope
--- of that group) shows a part: it and every level above it do. With no
--- scope, every part is inside.
function M.contains(part: PartRef, s?: Scope | integer): boolean
  local scope = resolve(s)
  local id = id_of(part)
  while scope do
    if valid(scope) and not own_contains(scope, id) then
      return false
    end
    if scope.kind == "nest" and valid(scope) then
      -- A subproject's parts are its own: the levels above it show the song's.
      return true
    end
    scope = scope.parent
  end
  -- The song shows its own parts, not those of a subproject.
  return songmaster.is(id) or nest_of(id) == nil
end

--- The innermost subproject of a scope's path (the current scope by
--- default), or nil when the path is in the song: its parts and its
--- timeline are what the window shows.
function M.nest(s?: Scope | integer): Scope
  local scope = resolve(s)
  while scope do
    if scope.kind == "nest" and valid(scope) then
      return scope
    end
    scope = scope.parent
  end
end

--- True if a scope, or one of the levels above it, limits the parts.
function M.limits_parts(s?: Scope | integer): boolean
  local scope = resolve(s)
  while scope do
    if scope.kind ~= "region" and not (scope.kind == "range" and not scope.parts) then
      return true
    end
    scope = scope.parent
  end
  return false
end

--- The parts of a scope, as the kernel works them out from its lists.
local function parts_of(scope: Scope): {integer}
  return api.scope_parts(levels_of(scope))
end

--- Whether a level of a scope is of a kind.
local function has_level(scope: Scope, kind: Kind): boolean
  while scope do
    if scope.kind == kind then
      return true
    end
    scope = scope.parent
  end
  return false
end

--- A text of every level of a scope: two scopes with the same text show
--- the same parts.
local function scope_text(scope: Scope): string
  local parts: {string} = {}
  while scope do
    parts[#parts + 1] = string.format(
      "%s:%s:%s:%s:%s",
      scope.kind,
      tostring(scope.id),
      tostring(scope.from),
      tostring(scope.to),
      scope.parts and table.concat(scope.parts, ",") or ""
    )
    scope = scope.parent
  end
  return #parts > 0 and table.concat(parts, "/") or "song"
end

--- The levels of a scope, with the fields that choose its parts.
local function copy_levels(scope: Scope): Scope
  if not scope then
    return nil
  end
  local parts: {integer}
  if scope.parts then
    parts = {}
    for i, id in ipairs(scope.parts) do
      parts[i] = id
    end
  end
  return {
    kind = scope.kind,
    id = scope.id,
    parts = parts,
    from = scope.from,
    to = scope.to,
    parent = copy_levels(scope.parent),
  }
end

-- The parts of a scope of the song are a value of `paw.derived`, one for
-- each scope (`scope_text`). They read the part list, and for a scope
-- with a group, the `meta` (the marks of the groups) and the `parent` of
-- each part.
-- An edit of a note or a clip does not make them stale. A region gives no
-- source: it limits the time, never the parts. A scope in a subproject is
-- not kept: the kernel tells no event when the parts of a subproject
-- change their order.
local parts_spec: derived.Spec<Scope, {integer}, boolean> = {
  name = "scope.parts",
  kind = "memo",
  id = scope_text,
  make = function(ctx: derived.Ctx, scope: Scope): {integer}
    ctx:parts()
    if has_level(scope, "group") then
      for _, id in ipairs(api.part_list()) do
        ctx:source("part:" .. id .. ":meta")
        ctx:source("part:" .. id .. ":parent")
      end
    end
    return parts_of(scope)
  end,
  limit = 64,
}
local parts_node = derived.node(parts_spec)

--- The parts of a scope (the current one by default), in the order of the
--- part list. With no scope, or one that keeps every part, all parts of
--- the song; in a subproject, its parts.
function M.parts(s?: Scope | integer): {integer}
  local scope = resolve(s)
  if has_level(scope, "nest") then
    return parts_of(scope)
  end
  -- The graph keeps a copy of the scope: `enter` sets the parent of a
  -- scope after it asked for its parts. The caller gets a copy of the
  -- list: it may change it.
  local kept = parts_node:get(copy_levels(scope), true)
  local out: {integer} = {}
  for i = 1, #kept do
    out[i] = kept[i]
  end
  return out
end

--- One level's own time, or nil for all of it.
local function own_span(s: Scope): number, number
  if s.kind == "nest" then
    local ok, length = pcall(nest_get, s.id, "length") as (boolean, number)
    if ok and length then
      return 0, length
    end
  elseif s.kind == "region" then
    local m = region(s.id)
    if m then
      return M.local_beat(m.beat, s), M.local_beat(m.beat + m.length, s)
    end
  elseif s.from and s.to then
    return s.from, s.to
  end
end

--- The time a scope shows (the current one by default): `from, to` in
--- beats, its own time intersected with its parent's. Nil when it shows all
--- of the song's time. `from` is `to` when the times do not meet.
function M.span(s?: Scope | integer): number, number
  local scope = resolve(s)
  local from, to: number, number = nil, nil
  while scope do
    local a, b = own_span(scope)
    if a and valid(scope) then
      from = from and math.max(from, a) or a
      to = to and math.min(to, b) or b
    end
    if scope.kind == "nest" and valid(scope) then
      -- A subproject's timeline is its own: the song's time above it is not.
      break
    end
    scope = scope.parent
  end
  if from then
    return from, math.max(from, to)
  end
end

--- The levels of a scope's path (the current one by default), from the
--- outermost to it.
function M.path(s?: Scope): {Scope}
  local out: {Scope} = {}
  local at = s or M.current()
  while at do
    if valid(at) then
      table.insert(out, 1, at)
    end
    at = at.parent
  end
  return out
end

--- The scopes one level inside a scope (the current one by default): for
--- a region scope, the regions one level inside its region (paw/regions.tl), in
--- order of time; for a group scope, its members (a group or a part), in
--- order. Each has that scope as its parent. Other kinds have none.
function M.children(s?: Scope): {Scope}
  local scope = s or M.current()
  local out: {Scope} = {}
  if scope and scope.kind == "region" and paw.regions then
    for _, m in ipairs(paw.regions.children(scope.id)) do
      out[#out + 1] = {kind = "region", id = m.id, name = m.name, parent = scope}
    end
  elseif scope and scope.kind == "group" and valid(scope) then
    for _, id in ipairs(groups().members(scope.id)) do
      local kind: Kind = groups().is_group(id) and "group" or "part"
      out[#out + 1] = {kind = kind, id = id, name = name_of(id), parent = scope}
    end
  end
  return out
end

--- The path in words: `Song › Bridge › Strings`; a subproject is marked
--- `⧉`: `Song › ⧉Ballad › Strings`.
function M.breadcrumb(s?: Scope): string
  local names = {"Song"}
  for _, level in ipairs(M.path(s)) do
    names[#names + 1] = (level.kind == "nest" and "⧉" or "") .. level.name
  end
  return table.concat(names, " › ")
end

--- Where a window is, in words, for its window bar and the status line:
--- the path without the song, which is always there (`Verse › Keys`,
--- `⧉Bridge`), or `Song` with no scope.
function M.where(s?: Scope): string
  local names: {string} = {}
  for _, level in ipairs(M.path(s)) do
    names[#names + 1] = (level.kind == "nest" and "⧉" or "") .. level.name
  end
  return #names == 0 and "Song" or table.concat(names, " › ")
end

--- What is read of the time of a scope: the blocks that its subprojects
--- were entered through, from the song inwards (empty in the song), and,
--- once asked for, its own time and the song's beat of its beat 0.
local record Time
  path: {integer}
  asked: boolean
  own: types.NestTime
  origin: number
end

--- The times that `M.steady` read, by scope, or nil outside of it.
local steady: {Scope: Time}
--- The time that `M.through` counts in, or nil.
local given: Time

--- The time of a scope (the current one by default).
local function time_of(s?: Scope): Time
  if given and not s then
    return given
  end
  local scope = resolve(s)
  if not scope then
    return {path = {}}
  end
  local t = steady and steady[scope]
  if not t then
    local nest = M.nest(scope)
    t = {path = nest and api.scope_path(levels_of(nest)) or {}}
    if steady then
      steady[scope] = t
    end
  end
  return t
end

--- What `fn` gives. It only reads the project, as a draw does, so the time
--- of each scope is read once for all of it.
function M.steady<T>(fn: function(): T): T
  local was = steady
  steady = was or {}
  local ok, out = pcall(fn) as (boolean, T)
  steady = was
  if not ok then
    error(out, 0)
  end
  return out
end

local function path_of(s?: Scope): {integer}
  return time_of(s).path
end

--- The blocks that the subprojects of a scope (the current one by default)
--- were entered through, from the song inwards: empty in the song.
function M.blocks(s?: Scope): {integer}
  return path_of(s)
end

--- The song's beat of a beat of a scope (the current one by default), by
--- the tempo of the song and of each subproject on the way.
function M.song_beat(beat: number, s?: Scope): number
  local path = path_of(s)
  return #path > 0 and api.nest_song_beat(path, beat) or beat
end

--- The beat of a scope (the current one by default) at a beat of the
--- song: the inverse of `song_beat`.
function M.local_beat(song_beat: number, s?: Scope): number
  local path = path_of(s)
  return #path > 0 and api.nest_beat(path, song_beat) or song_beat
end

--- The song's beat of beat 0 of the time the window shows (the window
--- being drawn, else the current one): in a subproject, where its block
--- starts; else 0. `paw.time` adds it, so that a subproject's bars are the
--- song's bars at its place.
function M.origin(): number
  -- While the layout is being made (a start layout), there is no tab yet.
  local u = paw.ui
  if not (u.drawing_win or u.tabs[u.tab]) then
    return 0
  end
  local t = time_of()
  if not t.origin then
    t.origin = #t.path > 0 and api.nest_song_beat(t.path, 0) or 0
  end
  return t.origin
end

-- The own time of a subproject: a table for each path of blocks, whose methods
-- ask the kernel (`paw.api.nest_tempo_*`). The kernel keeps the map.
--- The bar and beat lines of an own map from beat `from` up to `to`, at
--- most `limit` of them: `paw.api.tempo_lines` in that map. The kernel has
--- no `nest_tempo_lines`, so the lines come from its bars and signatures:
--- a line on each unit of the signature (an eighth in 6/8), `index` 0 on
--- the bar line, bars from 1.
local function own_lines(t: types.NestTime, from: number, to: number, limit: integer): {types.TempoLine}
  local eps = 1e-9
  local out: {types.TempoLine} = {}
  local bar = t:bar_of(math.max(0, from))
  while #out < limit do
    local start, finish = t:bar_start(bar), t:bar_start(bar + 1)
    -- Past `to`, or past the last bar the map can count.
    if start >= to or finish <= start then
      break
    end
    local _, den = t:signature(start)
    local unit = 4 / den
    local index = 0
    local beat = start
    while beat < finish - eps and beat < to and #out < limit do
      if beat >= from - eps then
        out[#out + 1] = {beat = beat, bar = bar + 1, index = index}
      end
      index = index + 1
      beat = start + index * unit
    end
    bar = bar + 1
  end
  return out
end

local own_methods: types.NestTime = {
  song_beat = function(self: types.NestTime, beat: number): number return api.nest_song_beat(self.path, beat) end,
  nest_beat = function(self: types.NestTime, beat: number): number return api.nest_beat(self.path, beat) end,
  seconds = function(self: types.NestTime, beat: number): number return api.nest_tempo_seconds(self.path, beat) end,
  tempo = function(self: types.NestTime, beat: number): number return api.nest_tempo_at(self.path, beat) end,
  signature = function(self: types.NestTime, beat: number): (integer, integer)
    return api.nest_tempo_signature(self.path, beat)
  end,
  bar_of = function(self: types.NestTime, beat: number): integer return api.nest_tempo_bar_of(self.path, beat) end,
  bar_start = function(self: types.NestTime, bar: integer): number return api.nest_tempo_bar_start(self.path, bar) end,
  bar_length = function(self: types.NestTime, beat: number): number
    return api.nest_tempo_bar_length(self.path, beat)
  end,
  is_bar_line = function(self: types.NestTime, beat: number): boolean
    return api.nest_tempo_is_bar_line(self.path, beat)
  end,
  bbt = function(self: types.NestTime, beat: number): (integer, integer, number)
    return api.nest_tempo_bbt(self.path, beat)
  end,
  from_bbt = function(self: types.NestTime, bar: integer, beat: integer, fraction?: number): number
    return api.nest_tempo_from_bbt(self.path, bar, beat, fraction)
  end,
  points = function(self: types.NestTime): types.TempoPoints return api.nest_tempo_points(self.path) end,
  lines = function(self: types.NestTime, from: number, to: number, limit?: integer): {types.TempoLine}
    return own_lines(self, from, to, limit or 10000)
  end,
}
local own_meta: metatable<types.NestTime> = {__index = own_methods}
-- By path. Weak: a table no window holds goes, and is made again.
local own_times: {string: types.NestTime} = setmetatable({}, {__mode = "v"})

--- The own time of the subproject at the end of `path`, the blocks from
--- the song inwards, or nil when it follows the song's tempo and meter.
function M.nest_time(path: {integer}): types.NestTime
  local own_tempo = api.nest_own_tempo(path)
  if own_tempo == nil then
    return nil
  end
  local key = table.concat(path as {number}, ",")
  local t = own_times[key]
  if not t then
    t = setmetatable({path = path, clip = path[#path]} as types.NestTime, own_meta)
    own_times[key] = t
  end
  t.own_tempo = own_tempo
  return t
end

--- The own time of the subproject that the window (the one being drawn,
--- else the current one) is in, when it has its own tempo or meter
--- (`paw.api.nest_own_tempo` of the blocks it was entered through); else nil.
--- `paw.time` counts in it then.
function M.own_time(): types.NestTime
  local u = paw.ui
  if not (u.drawing_win or u.tabs[u.tab]) then
    return nil
  end
  local t = time_of()
  if not t.asked then
    t.asked, t.own = true, #t.path > 0 and M.nest_time(t.path) or nil
  end
  return t.own
end

--- Call `fn` with the time of the subproject at the end of `path` (blocks
--- from the song inwards, empty for the song) as the time of the window,
--- whatever the window shows. An edit of a part that the window may not
--- show, such as a take that ends, counts in the time of the part.
function M.through(path: {integer}, fn: function())
  local was = given
  given = {path = path}
  local ok, err = pcall(fn) as (boolean, string)
  given = was
  if not ok then
    error(err, 0)
  end
end

--- The time that `M.through` gives now, as the kernel's edits take it, or
--- nil.
function M.given_time(): types.WindowTime
  return given and {path = given.path, origin = M.origin(), folds = false} or nil
end

--- A function of the window's time (`paw.time`), called as if `win` were
--- the window being drawn.
local function in_window(win: Window, fn: function(number): number, beat: number): number
  local u = paw.ui
  local was = u.drawing_win
  u.drawing_win = win as Node
  local ok, out = pcall(fn, beat) as (boolean, number)
  u.drawing_win = was
  if not ok then
    error(out, 0)
  end
  return out
end

--- The cursor's beat in the time of window `win` (the one being drawn,
--- else the current one). The cursor counts in the time of the current
--- window, so another window that shows another timeline (a split with
--- one window inside a subproject) has it at the same place of the song,
--- in its own beats. Nil when that place is outside the time the window
--- shows: such a window keeps its place.
function M.cursor_beat(win?: Window): number
  local beat = paw.cursor.beat
  local here, there = holder(), window_of(win)
  if not (here and there) or here == there then
    return beat
  end
  local song = in_window(here, paw.time.song_beat, beat)
  local at = in_window(there, paw.time.local_beat, song)
  local from, to: number, number
  local stack = shown(there)
  if stack then
    from, to = M.span(stack)
  end
  if from and (at < from - 1e-9 or at > to + 1e-9) then
    return nil
  end
  return at
end

-- Bars --------------------------------------------------------------------------------

--- How many bars of the song come before the first bar of a scope (the
--- current one by default) when its bars are numbered from 1: 0 with no
--- time, or with `scopebars=song`. A scope's bars are the song's (its meter
--- map), counted from the bar its time starts in.
function M.bar_offset(s?: Scope): integer
  if opt.scopebars == "song" then
    return 0
  end
  local from = M.span(s)
  if not from then
    return 0
  end
  return paw.time.bar_of(from) - 1
end

--- The bar the current scope shows for a bar of the song.
function M.local_bar(song_bar: integer): integer
  return song_bar - M.bar_offset()
end

--- The bar of the song for a bar as the current scope shows it.
function M.song_bar(local_bar: integer): integer
  return local_bar + M.bar_offset()
end

--- A place as the scope numbers it: `bar.beat.hundredths`, as `paw.time.format`.
function M.format(beat: number): string
  local own = M.own_time()
  local bar, b, frac: integer, integer, number
  if own then
    bar, b, frac = own:bbt(beat)
  else
    bar, b, frac = api.tempo_bbt(beat + M.origin())
  end
  local part = math.floor(frac * 100 + 0.5)
  if part >= 100 then
    part = 99
  end
  return string.format("%d.%d.%02d", bar + 1 - M.bar_offset(), b + 1, part)
end

--- A place of the window being drawn (else the current one), as its
--- window bar and the status line give it: `bar.beat` as the scope
--- numbers it, then the song's with `@` where they differ (`1.2 @9.2`),
--- as a bar typed with `@` is the song's.
function M.place(beat: number): string
  local here = M.format(beat):match("^(%d+%.%d+)")
  local bar, unit = api.tempo_bbt(paw.time.song_beat(beat))
  local song = string.format("%d.%d", bar + 1, unit + 1)
  return here == song and here or (here .. " @" .. song)
end

-- Finding scopes ---------------------------------------------------------------------

--- A group by its id, its part, or its name (or some of it).
function M.find(which: PartRef | string): integer
  if which == nil then
    return nil
  end
  local id: integer
  if which is string then
    id = math.tointeger(tonumber(which))
  else
    id = id_of(which)
  end
  if id then
    return groups().is_group(id) and id or nil
  end
  local wanted = (which as string):lower()
  local partial_match: integer
  for _, other in ipairs(api.part_list()) do
    if groups().is_group(other) then
      local name = name_of(other):lower()
      if name == wanted then
        return other
      end
      if not partial_match and name:find(wanted, 1, true) then
        partial_match = other
      end
    end
  end
  return partial_match
end

--- The group of a part when you narrow: the part itself if it is a group.
--- If not, the group that contains it.
function M.group_at(part: PartRef): integer
  if not part then
    return nil
  end
  local id = id_of(part)
  if groups().is_group(id) then
    return id
  end
  return groups().of(id)
end

--- The scopes named with `:scope.name`, the latest last. View state: the
--- project's screen keeps them.
local named_scopes: {Scope} = {}

--- A scope by name: a named scope (`:scope.name`), else a group of that
--- name, else a region of that name, else a group or a region whose name
--- starts with it. A number is a group's id.
function M.named(which: string | integer): Scope
  if which is integer then
    return groups().is_group(which) and {kind = "group", id = which, name = name_of(which)} or nil
  end
  local wanted = (which as string):lower()
  for i = #named_scopes, 1, -1 do
    if named_scopes[i].name:lower() == wanted then
      return named_scopes[i]
    end
  end
  -- A path of regions, `Chorus 2/Verse A`, when names repeat.
  if wanted:find("/", 1, true) and paw.regions then
    local r = paw.regions.find(which as string)
    if r then
      return {kind = "region", id = r.id, name = r.name}
    end
  end
  -- Of two regions of one name, the one inside the current scope's time.
  local regions: {RegionsModule.Region} = {}
  local later: {RegionsModule.Region} = {}
  local from, to = M.span()
  for _, m in ipairs(paw.regions and paw.regions.list() or {}) do
    local start, finish = paw.regions.window_span(m)
    if not from or (start >= from - 1e-9 and finish <= to + 1e-9) then
      regions[#regions + 1] = m
    else
      later[#later + 1] = m
    end
  end
  for _, m in ipairs(later) do
    regions[#regions + 1] = m
  end
  for _, id in ipairs(api.part_list()) do
    if groups().is_group(id) and name_of(id):lower() == wanted then
      return {kind = "group", id = id, name = name_of(id)}
    end
  end
  for _, m in ipairs(regions) do
    if m.name:lower() == wanted then
      return {kind = "region", id = m.id, name = m.name}
    end
  end
  local g = M.find(which)
  if g then
    return {kind = "group", id = g, name = name_of(g)}
  end
  for _, m in ipairs(regions) do
    if m.name:lower():find(wanted, 1, true) == 1 then
      return {kind = "region", id = m.id, name = m.name}
    end
  end
end

--- The name a scope shows when it has none.
local function name_for(s: Scope): string
  if s.name then
    return s.name
  end
  if (s.kind == "group" or s.kind == "part") and exists(s.id) then
    return name_of(s.id)
  end
  if s.kind == "region" then
    local m = region(s.id)
    return m and m.name
  end
  if s.kind == "nest" then
    local ok, name = pcall(nest_get, s.id, "name") as (boolean, string)
    return ok and name or ("Subproject " .. tostring(s.id))
  end
  if s.from and s.to and paw.time then
    local a, b = paw.time.bar_of(s.from), paw.time.bar_of(math.max(s.from, s.to - 1e-6))
    return a == b and ("Bar " .. a) or string.format("Bars %d-%d", a, b)
  end
  return s.parts and (#s.parts .. " parts") or "Range"
end

--- What a subproject's clip places.
local clip_field = api.clip_get as function(id: integer): types.Clip

--- The scope of a subproject's clip (`znn` or `<CR>` on it enters it), or
--- nil when the clip places no subproject.
function M.of_clip(id: integer): Scope
  local ok, c = pcall(clip_field, id) as (boolean, types.Clip)
  if ok and c and c.nest then
    return {kind = "nest", id = c.nest, clip = id}
  end
end

--- A fold of a window (paw/folds.tl) as a scope to enter: its group, its
--- region, its parts or its bars, with the name it shows.
function M.of_fold(f: contracts.Fold): Scope
  local s: Scope = {kind = f.kind, id = f.id, from = f.from, to = f.to, name = paw.folds.name(f)}
  if f.parts then
    -- A copy: the fold's list changes with the fold, the scope's must not.
    s.parts = {}
    for i, t in ipairs(f.parts) do
      s.parts[i] = t
    end
  end
  return s
end

--- The scope that `znn` enters at the cursor: the innermost not entered
--- yet. On a closed time fold (paw/folds.tl), its region or its bars; on
--- a closed block fold, its parts in its bars; a subproject's clip at
--- the cursor; in a region scope, the region one level inside it at the
--- cursor; else the closed fold of parts whose row the cursor is on
--- (paw/folds.tl), else the group at the cursor (its header or one of its
--- parts), else the part. Nil when the window shows
--- that part already.
function M.at_cursor(): Scope
  -- A closed time fold at the cursor: its region, or its range of bars.
  local span = paw.folds.time_at(paw.cursor.beat)
  if span then
    local f = span.fold
    if f.kind == "region" then
      return {kind = "region", id = f.id}
    end
    return {kind = "range", from = span.from, to = span.to, name = f.name}
  end
  -- A closed block fold at the cursor: its parts in its bars.
  local block = paw.folds.block_at_cursor()
  if block then
    return M.of_fold(block)
  end
  local clip = paw.cursor.clip()
  local nest = clip and M.of_clip(clip.id)
  if nest then
    return nest
  end
  local here = M.current()
  if here and here.kind == "region" and paw.regions then
    local path = paw.regions.path(paw.time.song_beat(paw.cursor.beat))
    for i, m in ipairs(path) do
      if m.id == here.id and path[i + 1] then
        return {kind = "region", id = path[i + 1].id}
      end
    end
  end
  local id = paw.cursor.part_id()
  if not id or songmaster.is(id) then
    return nil
  end
  local fold = paw.folds.row(id)
  if fold then
    return M.of_fold(fold)
  end
  local entered: {integer: boolean} = {}
  for _, level in ipairs(M.path()) do
    if level.kind == "group" or level.kind == "part" then
      entered[level.id] = true
    end
  end
  local g = M.group_at(id)
  if g and not entered[g] then
    return {kind = "group", id = g}
  end
  if here and here.kind == "part" and here.id == id then
    return nil
  end
  return {kind = "part", id = id}
end

--- The scope an operator's region covers (`zn{motion}`, `{Visual}zn`):
--- the region, group or part its text object names (`ar`, `ag`, `it`),
--- else a block of its parts, with its time when it has some. Nil for the
--- whole of what the window shows (`ie`).
function M.of_region(r: contracts.Region): Scope
  if r.scope then
    return r.scope
  end
  if r.entire then
    return nil
  end
  local rows, ids = groups().rows(), {}
  for row = math.max(1, math.floor(r.r0)), math.floor(r.r1) do
    if rows[row] then
      ids[#ids + 1] = rows[row]
    end
  end
  if #ids == 0 then
    return nil
  end
  local from, to = math.min(r.c0, r.c1), math.max(r.c0, r.c1)
  if r.kind == "line" or to - from < 1e-9 then
    return {kind = "parts", parts = ids}
  end
  return {kind = "range", parts = ids, from = from, to = to}
end

-- Entering and leaving -------------------------------------------------------------------

--- Put the cursor inside the current scope: on its first part when it is
--- on one outside, and in its time.
local function cursor_inside(s: Scope)
  if not s then
    return
  end
  local cursor = paw.cursor
  local at = cursor.part_id()
  if not (at and M.contains(at, s)) then
    local first = M.parts(s)[1]
    if first then
      cursor.set_part(first)
    end
  end
  local from, to = M.span(s)
  if from and (cursor.beat < from or cursor.beat > to) then
    cursor.set_beat(from)
  end
end

--- The loop that was set before a scope with time set its own.
local loop_was: Loop

--- The loop is the time of the scope of the window in front (`scopeloop`);
--- out of it, the loop that was set before comes back.
local function sync_loop(s: Scope)
  local from, to: number, number
  if s then
    from, to = M.span(s)
    if from then
      from, to = M.song_beat(from, s), M.song_beat(to, s)
    end
  end
  local tr = paw.transport
  if from and to > from and opt.scopeloop then
    loop_was = loop_was or {start = tr.loop_start, stop = tr.loop_end, enabled = tr.loop_enabled}
    if not (tr.loop_start == from and tr.loop_end == to and tr.loop_enabled) then
      tr.loop_start, tr.loop_end, tr.loop_enabled = from, to, true
    end
  elseif loop_was then
    local was = loop_was
    loop_was = nil
    tr.loop_start, tr.loop_end, tr.loop_enabled = was.start, was.stop, was.enabled
  end
end

local follow: function(force?: boolean, win?: Window)

--- Show a scope in a window, in place of the one it shows. What shows
--- parts follows it at once (`follow`, the folds, `M.shown`). A listener
--- of `scope.changed` hears of it at the end of the turn. Back from a
--- scope, the cursor goes to the row of the fold that it is in.
local function set(win: Window, s: Scope)
  store(win, s)
  follow(true)
  paw.folds.reveal()
  for _, fn in ipairs(M.shown) do
    fn(win.id, s)
  end
  api.ui_redraw()
end

--- Before a window in front changes its scope: where the cursor is, with
--- the scope, goes on the jump list.
local function jump(win: Window)
  if win == holder() then
    keymap().push_jump()
  end
end

--- Why a scope inside another would show nothing, or nil.
local function empty_inside(s: Scope): string
  local parts = M.parts(s)
  if #parts == 0 then
    return string.format("no part of %s is in %s", s.name, s.parent.name)
  end
  local from, to = M.span(s)
  if from and to <= from then
    return string.format("%s and %s have no time in common", s.name, s.parent.name)
  end
end

--- A new level from what `enter` takes, checked, with its name.
local function level(spec: Scope, parent: Scope): Scope
  assert(spec and spec.kind, "a scope has a kind")
  local s: Scope = {
    kind = spec.kind,
    id = spec.id,
    parts = spec.parts,
    from = spec.from,
    to = spec.to,
    name = spec.name,
    clip = spec.clip,
  }
  if not valid(s) then
    error("no " .. s.kind .. " " .. tostring(s.id), 0)
  end
  if s.kind == "range" and s.from and not (s.to and s.to > s.from) then
    error("a range ends after it starts", 0)
  end
  s.name = name_for(s)
  s.parent = parent
  -- A subproject shows its own parts and time, whatever the parent shows.
  if parent and s.kind ~= "nest" then
    local why = empty_inside(s)
    if why then
      error(why, 0)
    end
  end
  return s
end

--- Enter a scope (`{ kind, id, parts, from, to, name }`) in a window (the
--- current one by default). In a window that shows a scope, it becomes its
--- child: it shows what both show, and an empty one is refused with the
--- reason. Changes nothing in the project; a jump. Returns the scope.
function M.enter(spec: Scope, win?: Window): Scope
  local w = holder(win)
  if not w then
    error("no window to show a scope in", 0)
  end
  local here = M.current(w)
  if here and same_level(here, spec) then
    return here
  end
  local s = level(spec, here)
  jump(w)
  set(w, s)
  return s
end

--- Narrow to a group or a region, by its id, its part or its name (see
--- `named`): `enter` of that scope in the current window. Returns the scope.
function M.narrow(which: PartRef | string): Scope
  local s: Scope
  if which is string then
    s = M.named(which)
  elseif which ~= nil then
    local g = M.find(which)
    s = g and {kind = "group", id = g, name = name_of(g)} or nil
  end
  if not s then
    error(which == nil and "not in a group" or ("no group or region `" .. tostring(which) .. "`"), 0)
  end
  return M.enter(s)
end

--- Leave the scope of a window (the current one by default): up one level,
--- or with `top` to the song. False when it shows the song.
function M.widen(top?: boolean, win?: Window): boolean
  local w = holder(win)
  local s = w and M.current(w)
  if not s then
    return false
  end
  jump(w)
  set(w, (not top) and live(s.parent) or nil)
  return true
end

--- Show a scope in a window as it was (a jump back, `<C-o>`): no jump of
--- its own, no check. Nil is the song.
function M.restore(s: Scope, win?: Window)
  local w = holder(win)
  if w and not same_stack(shown(w), s) then
    set(w, s)
  end
end

--- The scopes beside the current one, in order, and its place among them:
--- regions by time, groups with the same parent group, parts of the
--- parent scope. Nil and the reason when it has none.
local function siblings(s: Scope): {Scope}, integer
  local out: {Scope} = {}
  local at: integer
  if s.kind == "region" then
    -- The regions of the same parent region (paw/regions.tl's tree).
    local parent = paw.regions.parent(s.id)
    for _, m in ipairs(paw.regions.children(parent and parent.id)) do
      out[#out + 1] = {kind = "region", id = m.id}
      if m.id == s.id then
        at = #out
      end
    end
  elseif s.kind == "group" then
    local parent = groups().of(s.id)
    for _, id in ipairs(api.part_list()) do
      if groups().is_group(id) and groups().of(id) == parent then
        out[#out + 1] = {kind = "group", id = id}
        if id == s.id then
          at = #out
        end
      end
    end
  elseif s.kind == "nest" then
    -- The clips of subprojects on the parts of the parent, by time: the
    -- next block of this subproject, or the next subproject.
    local clips: {types.Clip} = {}
    for _, part in ipairs(M.parts(s.parent)) do
      for _, c in ipairs(api.clip_list(part)) do
        if c.kind == "nest" then
          clips[#clips + 1] = c
        end
      end
    end
    table.sort(
      clips,
      function(a: types.Clip, b: types.Clip): boolean
        if a.start ~= b.start then
          return a.start < b.start
        end
        return a.id < b.id
      end
    )
    for _, c in ipairs(clips) do
      out[#out + 1] = {kind = "nest", id = c.nest, clip = c.id}
      if c.id == s.clip then
        at = #out
      end
    end
  elseif s.kind == "part" then
    for _, id in ipairs(M.parts(s.parent or {kind = "range"})) do
      out[#out + 1] = {kind = "part", id = id}
      if id == s.id then
        at = #out
      end
    end
  end
  return out, at
end

--- The scope `n` places after the current one (before it, with a negative
--- `n`), beside it in the same parent: the next region, group or part; a
--- block's next stretch of the same length. Nil and the reason when there
--- is none.
function M.sibling(n: integer): Scope, string
  local s = M.current()
  if not s then
    return nil, "the song has nothing beside it: `zn` enters a scope"
  end
  if s.kind == "range" or s.kind == "parts" then
    if not (s.from and s.to) then
      return nil, "a scope of parts has no next: `zw` goes up"
    end
    local length = s.to - s.from
    local from = s.from + n * length
    if from < -1e-9 then
      return nil, "no stretch before " .. s.name
    end
    return {kind = s.kind, parts = s.parts, from = from, to = from + length}
  end
  local list, at = siblings(s)
  local found = at and list[at + n]
  if not found then
    return nil, string.format("no %s %s %s", s.kind, n > 0 and "after" or "before", s.name)
  end
  return found
end

--- Go to the scope `n` places beside the current one (`]z`, `3]z`, `[z`),
--- in the same parent. A jump. Returns the scope.
function M.next(n?: integer): Scope
  local s = M.current()
  local spec, why = M.sibling(n or 1)
  if not spec then
    error(why, 0)
  end
  local w = holder()
  local new = level(spec, live(s.parent))
  jump(w)
  set(w, new)
  return new
end

--- Open a scope (the one at the cursor by default) in a new window:
--- `how` is "split", "vsplit" or "tab". The new window starts with the
--- scope of the one it comes from, and enters this one inside it.
function M.open(how: string, spec?: Scope): Scope
  local from = holder()
  spec = spec or M.at_cursor() or M.current(from)
  if how == "tab" then
    L().tab_copy()
  else
    local win, why = L().split({win = from as Node, view = "arrange", vertical = how == "vsplit"})
    if not win then
      error(why, 0)
    end
  end
  local w = holder()
  if spec and not same_level(M.current(w), spec) then
    local ok, err = pcall(M.enter, spec, w) as (boolean, string)
    if not ok then
      -- Not inside the scope it came from: from the song.
      store(w, nil)
      M.enter(spec, w)
      paw.notify(tostring(err) .. ": opened from the song", "warn")
    end
  end
  return M.current(w)
end

--- Name the current scope, so that the picker and `:narrow` find it
--- again. View state, kept with the project's screen. Returns it.
function M.name(name: string, win?: Window): Scope
  local w = holder(win)
  local s = w and M.current(w)
  if not s then
    error("the song has its name: `zn` enters a scope to name", 0)
  end
  local named: Scope = {
    kind = s.kind, id = s.id, parts = s.parts, from = s.from, to = s.to, name = name, parent = s.parent
  }
  for i = #named_scopes, 1, -1 do
    if named_scopes[i].name == name then
      table.remove(named_scopes, i)
    end
  end
  named_scopes[#named_scopes + 1] = named
  set(w, named)
  return named
end

--- The named scopes, the latest last.
function M.names(): {Scope}
  return named_scopes
end

-- A scope follows its group's or part's name. A part added in a scope of
-- a group goes into the group, so that it stays in sight (undo and opening
-- a project put parts back where they were).
local function renamed(id: integer)
  if not exists(id) then
    return
  end
  local name = name_of(id)
  for _, tw in ipairs(L().all_windows()) do
    local stack = shown(tw.win)
    local s, changed = stack, false
    while s do
      if (s.kind == "group" or s.kind == "part") and s.id == id and s.name ~= name then
        s.name, changed = name, true
      end
      s = s.parent
    end
    if changed then
      store(tw.win, stack)
    end
  end
end
events.on(
  kernel.changes,
  function(list: kernel.Changes)
    for i = 1, #list.name do
      if list.name[i] == kernel.part_changed.name then
        local change = list.payload[i] as kernel.PartChange
        for _, field in ipairs(change.fields) do
          if field == "name" then
            renamed(change.id)
          end
        end
      end
    end
  end
)
events.on(
  added,
  function(event: Added)
    if event.restored or not exists(event.id) then
      return
    end
    local g = M.group()
    if g and not M.contains(event.id) and not paw.vca.is_vca(event.id) then
      pcall(groups().add, event.id, g)
    end
  end
)

-- The rest of the song ---------------------------------------------------------------

--- A part of the rest rendered in the background: its file, and the
--- generation of the edits it was made from.
local record Held
  file: string
  gen: integer
end
local record Pending
  id: integer
  gen: integer
end
local record Applied
  scope: Scope
  audible: string
  hold: {integer: string}
end
local held: {integer: Held} = {}
local pending: {string: Pending} = {}
-- Edits since the start, by part: a part of the rest whose parts are
-- edited is rendered again.
local gens: {integer: integer} = {}
local applied: Applied = {hold = {}} -- what the engine was last told
local made = 0 -- files rendered, for their names

local function held_dir(): string
  local dir = api.env().data_dir .. "/paw/held"
  local ready, why = fs.ensure_dir(dir)
  if not ready then
    api.log("held renders: " .. why, "warn")
  end
  return dir
end

--- The parts of the rest of the song that paw can freeze for a scope. They
--- are the parts outside it at the top of their branch (a whole group, not
--- its members). They are not the parts that the sound of the scope goes
--- through (its groups, and a bus that its sends reach). They are not empty.
function M.rest_parts(s?: Scope | integer): {integer}
  local scope = resolve(s)
  if not (scope and M.limits_parts(scope)) then
    return {}
  end
  local inside: {integer: boolean} = {}
  for _, id in ipairs(M.parts(scope)) do
    inside[id] = true
  end
  -- The scope's groups and wherever its sound goes carry it: they play live.
  local carries: {integer: boolean} = {}
  local lineage: {integer: boolean} = {}
  for id in pairs(inside) do
    for to in pairs(paw.routes.reached(id)) do
      carries[to] = true
    end
    local at = groups().of(id)
    while at and not inside[at] do
      lineage[at] = true
      at = groups().of(at)
    end
  end
  local function sounds(id: integer): boolean
    if #api.clip_list(id) > 0 then
      return true
    end
    for _, member in ipairs(groups().members(id)) do
      if sounds(member) then
        return true
      end
    end
    return false
  end
  local out: {integer} = {}
  for _, id in ipairs(api.part_list()) do
    local parent = groups().of(id)
    local top = parent == nil or lineage[parent]
    if
      top
      and not inside[id]
      and not lineage[id]
      and not carries[id]
      and not paw.vca.is_vca(id)
      and not paw.freeze.state(id)
      and sounds(id)
    then
      out[#out + 1] = id
    end
  end
  return out
end

local function gen_of(part: integer): integer
  -- A part's generation counts the edits of every part inside it.
  local n = gens[part] or 0
  for _, member in ipairs(groups().members(part)) do
    n = n + gen_of(member)
  end
  return n
end

--- Render a part of the rest in the background, unless it is being rendered.
local function render_part(id: integer)
  for _, p in pairs(pending) do
    if p.id == id then
      return
    end
  end
  made = made + 1
  local path = string.format("%s/%d-%d-%d.wav", held_dir(), api.env().pid, id, made)
  pending[path] = {id = id, gen = gen_of(id)}
  local opts = paw.freeze.render_opts(id, {background = true})
  opts.internal = true
  local ok, err = pcall(paw.render.render, path, opts) as (boolean, string)
  if not ok then
    pending[path] = nil
    paw.notify("could not freeze " .. name_of(id) .. " for the scope: " .. tostring(err), "warn")
  end
end

--- Tell the engine what the rest of the song does for a scope. It is the
--- scope of the tab in front, which the last seat to change tabs (a
--- terminal or a window) selected.
function M.apply(s?: Scope | integer)
  local scope: Scope = s is integer and resolve(s) or s as Scope
  if scope and not valid(scope) then
    scope = nil
  end
  applied.scope = scope
  local rest = opt.scope_rest
  local narrowed = scope and M.limits_parts(scope)
  local parts = narrowed and M.parts(scope) or nil
  local audible = parts and rest == "mute" and table.concat(parts, ",") or nil
  if audible ~= applied.audible then
    api.engine_audible(audible and parts or nil)
    applied.audible = audible
  end
  local want: {integer: string} = {}
  if narrowed and rest == "frozen" then
    for _, id in ipairs(M.rest_parts(scope)) do
      local h = held[id]
      if h and h.gen == gen_of(id) then
        want[id] = h.file
      else
        render_part(id)
      end
    end
  end
  for id, file in pairs(applied.hold) do
    if want[id] ~= file then
      if exists(id) then
        pcall(api.engine_hold, id, nil)
      end
      applied.hold[id] = nil
    end
  end
  for id, file in pairs(want) do
    if applied.hold[id] ~= file then
      api.engine_hold(id, file)
      applied.hold[id] = file
    end
  end
end

--- The parts of the rest the engine plays from files now.
function M.held(): {integer}
  local out: {integer} = {}
  for id in pairs(applied.hold) do
    out[#out + 1] = id
  end
  table.sort(out)
  return out
end

events.on(
  kernel.render_done,
  function(info: types.RenderResult)
    local p = pending[info.path]
    if not p then
      return
    end
    pending[info.path] = nil
    local old = held[p.id]
    if old and old.file ~= info.path then
      os.remove(old.file)
    end
    held[p.id] = {file = info.path, gen = p.gen}
    M.apply(applied.scope)
  end
)
for _, ev in ipairs({kernel.render_failed, kernel.render_cancelled}) do
  events.on(
    ev,
    function(info: kernel.RenderEnd)
      if info.path then
        pending[info.path] = nil
      else
        pending = {}
      end
    end
  )
end

-- An edit to a part makes what was rendered of it out of date.
local TOUCHES: {string: boolean} = {}
for _, ev in ipairs(
  {
    kernel.clip_added,
    kernel.clip_changed,
    kernel.clip_removed,
    kernel.device_added,
    kernel.device_changed,
    kernel.device_removed,
    kernel.lane_added,
    kernel.lane_changed,
    kernel.lane_removed,
  }
) do
  TOUCHES[ev.name] = true
end
events.on(
  kernel.changes,
  function(list: kernel.Changes)
    for i = 1, #list.name do
      if TOUCHES[list.name[i]] then
        local id = list.part[i] ~= consts.NO_ITEM and list.part[i] or list.id[i]
        gens[id] = (gens[id] or 0) + 1
      end
    end
  end
)

--- Lists edited as text read what the window in front sees: read them again
--- (one with changes not written is marked as behind instead).
local function reread()
  for _, buf in pairs(L().buffers) do
    local tb = buf as TextbufModule.TextBuffer
    if tb.type == "textbuf" and tb.state and tb.state.kind then
      tb.state.seen = nil
      paw.textbuf.sync(tb)
    end
  end
end

--- What the rest of the program last followed: the scope of the window in
--- front (nil: the song, as at the start).
local followed: Scope

--- Everything that shows parts catches up with the window in front when
--- its scope is another: lists edited as text, a graphical frontend's
--- state, the engine, the loop, the cursor.
follow = function(force?: boolean, win?: Window)
  local s = M.current(holder(win))
  if s == followed and not force then
    return
  end
  -- Into or out of a subproject, the cursor keeps its place in the song:
  -- its beat is now one of the other timeline.
  local function root(at: Scope): Scope
    return at and M.nest(at) or nil
  end
  if root(followed) ~= root(s) and paw.cursor.beat then
    local song = followed and M.song_beat(paw.cursor.beat, followed) or paw.cursor.beat
    paw.cursor.set_beat(math.max(0, s and M.local_beat(song, s) or song))
  end
  followed = s
  cursor_inside(s)
  sync_loop(s)
  reread()
  paw.frontend.refresh()
  M.apply(s)
end
events.on(tab_enter, function() follow(false, tab_window(L().tab())) end)
-- The window entered, from the event: while it is entered, the focused
-- view is not yet its view.
events.on(win_enter, function(e: WinEvent) follow(false, (L().get(e.win))) end)
--- Forget the scope of a window that closed for good, here and in the kernel.
local function forget(e: WinEvent)
  read.chains[e.win], read.checked[e.win] = nil, nil
  api.scope_start(e.win, {})
end
events.on(win_closed, forget)
events.on(
  options.changed,
  function(e: options.Changed)
    if e.name == "scope_rest" then
      M.apply(M.current(holder()))
    elseif e.name == "scopeloop" then
      sync_loop(M.current(holder()))
    end
  end,
  {names = {"scope_rest", "scopeloop"}}
)
-- Parts that come, go or change places change what the rest is.
local function again()
  if applied.scope and opt.scope_rest ~= "play" then
    M.apply(applied.scope)
  end
end
local MOVES_THE_REST: {string: boolean} = {
  [kernel.part_added.name] = true,
  [kernel.part_removed.name] = true,
  [kernel.part_moved.name] = true,
  [kernel.clip_added.name] = true,
  [kernel.clip_removed.name] = true,
}
events.on(
  kernel.changes,
  function(list: kernel.Changes)
    for i = 1, #list.name do
      if MOVES_THE_REST[list.name[i]] then
        return again()
      end
    end
  end
)
-- Another project: nothing of the last one is held, and its named scopes
-- come back (paw/layout.tl gives the windows theirs).
events.on(
  kernel.project_loaded,
  function()
    held, pending, gens = {}, {}, {}
    loop_was, followed = nil, nil
    applied = {hold = {}}
    api.engine_audible(nil)
    for _, id in ipairs(api.engine_held()) do
      pcall(api.engine_hold, id, nil)
    end
    named_scopes = {}
    local screen = api.project_screen()
    for _, levels in ipairs(screen and screen.scopes or {}) do
      local s = chain_of(levels)
      if s then
        named_scopes[#named_scopes + 1] = s
      end
    end
  end
)

--- The time the cursor and the grid stay in: the current scope's.
timegrid.bounds = function(): number, number return M.span() end

-- Describing a scope ------------------------------------------------------------------

--- Whether a scope is one that `:scope.name` named.
local function is_named(s: Scope): boolean
  for _, named in ipairs(named_scopes) do
    if named == s or (named.name == s.name and same_level(named, s)) then
      return true
    end
  end
  return false
end

--- A scope's bars, `bars 1-8 (song @17-24)`, and its meter at its start,
--- `6/8`; nil for a scope with all the time of the song. Bars count from 1
--- at the scope's start, as the ruler counts them by default (`scopebars=local`).
local function bars_and_meter(s: Scope): string, string
  local from, to = M.span(s)
  if not from then
    return nil
  end
  local time = paw.time
  local first, last = time.bar_of(from), time.bar_of(math.max(from, to - 1e-6))
  local bars = string.format("bars 1-%d", last - first + 1)
  if first ~= 1 then
    bars = bars .. string.format(" (song @%d-%d)", first, last)
  end
  local upper, lower = time.signature_at(from)
  return bars, string.format("%d/%d", upper, lower)
end

--- What a scope (the current one by default) shows, in words: its path,
--- its bars (its own, and the song's), its meter, its parts, and whether
--- it is named, with `extra` last: `Song › Bridge · bars 1-8 (song @17-24) ·
--- 6/8 · 12 parts · named`.
function M.describe(s?: Scope, extra?: string): string
  s = s or M.current()
  local parts = {M.breadcrumb(s)}
  local bars, meter = bars_and_meter(s)
  if bars then
    parts[#parts + 1] = bars
    parts[#parts + 1] = meter
  end
  local n = #M.parts(s)
  parts[#parts + 1] = string.format("%d part%s", n, n == 1 and "" or "s")
  if s and is_named(s) then
    parts[#parts + 1] = "named"
  end
  parts[#parts + 1] = extra
  return table.concat(parts, " · ")
end

--- A fold of the current window in words, as a scope inside the one the
--- window shows, and whether it is folded: `Song › Strings · 3 parts ·
--- folded`.
function M.describe_fold(f: contracts.Fold): string
  local s = M.of_fold(f)
  s.parent = M.current()
  return M.describe(s, f.closed and "folded" or "open")
end

--- What `K` says in the arrange view before the part: the closed fold
--- under the cursor, else, in a scope and with no clip under the cursor,
--- the scope. Nil when there is neither.
function M.under_cursor(): contracts.Description
  local fold = paw.folds.closed_at()
  if fold then
    return {
      {text = "Fold  " .. paw.folds.name(fold), style = "Title"},
      "  " .. M.describe_fold(fold),
      {text = "  za opens it · znn enters it · zd deletes it", style = "Dim"},
      "",
    }
  end
  local s = M.current()
  if s and not paw.cursor.clip() then
    return {
      {text = "Scope  " .. s.name, style = "Title"},
      "  " .. M.describe(s),
      {text = "  zw up one level · zW the song · ]z the next scope", style = "Dim"},
      "",
    }
  end
end

-- The scope picker ---------------------------------------------------------------------

--- The entries of the scope picker: the levels of the window's stack (and
--- the song) to go up to, the named scopes, the window's folds, the
--- groups, the subprojects and the regions.
local function items(): {Item}
  local out: {Item} = {}
  local path = M.path()
  if #path > 0 then
    out[#out + 1] = {level = true, kind = "up", label = "Song"}
    for i = 1, #path - 1 do
      out[#out + 1] = {level = true, scope = path[i], kind = "up", label = M.breadcrumb(path[i])}
    end
  end
  for i = #named_scopes, 1, -1 do
    local s = named_scopes[i]
    if valid(s) then
      out[#out + 1] = {scope = s, kind = "named", label = s.name}
    end
  end
  for _, f in ipairs(paw.folds.list()) do
    out[#out + 1] = {scope = M.of_fold(f), fold = f, kind = "fold", label = paw.folds.name(f)}
  end
  for _, id in ipairs(api.part_list()) do
    if groups().is_group(id) then
      out[#out + 1] = {scope = {kind = "group", id = id}, kind = "group", label = name_of(id)}
    end
  end
  -- The subprojects, each by the first clip that places it in the song.
  local first: {integer: integer} = {}
  for _, part in ipairs(api.part_list()) do
    for _, c in ipairs(api.clip_list(part)) do
      if c.kind == "nest" and not first[c.nest] then
        first[c.nest] = c.id
      end
    end
  end
  for _, id in ipairs(api.nest_list()) do
    local scope: Scope = {kind = "nest", id = id, clip = first[id]}
    out[#out + 1] = {scope = scope, kind = "nest", label = name_for(scope)}
  end
  -- The regions as their tree: each one indented under its parent.
  for _, node in ipairs(paw.regions and paw.regions.walk() or {}) do
    local m = node.region
    local indent = string.rep("  ", node.depth - 1)
    out[#out + 1] = {scope = {kind = "region", id = m.id}, kind = "region", label = indent .. paw.regions.label(m)}
  end
  return out
end

--- Go to a picker's entry: up the stack to a level, or into a scope (from
--- the song when it is not inside the one shown).
local function choose(item: Item)
  paw.ui.focus("arrange")
  if item.level then
    jump(holder())
    set(holder(), item.scope)
  else
    local ok, err = pcall(M.enter, item.scope) as (boolean, string)
    if not ok then
      local w = holder()
      jump(w)
      store(w, nil)
      ok, err = pcall(M.enter, item.scope) as (boolean, string)
      if not ok then
        paw.notify(tostring(err), "warn")
        return
      end
    end
  end
  paw.notify(M.breadcrumb())
end

M.source = {
  desc = "Enter a scope: a level of this window's, a named scope, a fold, a group, a subproject, a region",
  title = "Scopes",
  empty = "No scope to enter: make a group, a region or a subproject, or name a scope with `:scope.name`.",
  items = items,
  format = function(item: Item): string
    -- A subproject in the words and the mark of the breadcrumb.
    if item.kind == "nest" then
      return "subproject ⧉" .. item.label
    end
    return string.format("%-10s %s", item.kind, item.label)
  end,
  primary = function(item: Item): string return item.label end,
  search = function(item: Item): string return item.label end,
  -- What the entry is, in words (a fold as a scope inside the window's):
  -- its path on a line, the rest under it, as the preview is narrow.
  preview = function(item: Item): {string | contracts.PageLine}
    local text = item.fold and M.describe_fold(item.fold) or item.scope and M.describe(item.scope) or "Song"
    local path, rest = text:match("^(.-) · (.*)$")
    return path and {path, rest} or {text}
  end,
  on_choose = choose,
}

-- Commands -----------------------------------------------------------------------------

local function scope_names(): {string}
  local out: {string} = {}
  for _, s in ipairs(named_scopes) do
    out[#out + 1] = s.name
  end
  for _, id in ipairs(api.part_list()) do
    if groups().is_group(id) then
      out[#out + 1] = name_of(id)
    end
  end
  for _, m in ipairs(paw.regions and paw.regions.list() or {}) do
    if m.name ~= "" then
      out[#out + 1] = m.name
    end
  end
  return out
end

--- A step that changes the scope of a window.
local type Step = function(): Scope

--- Run a step and say what came of it, or why it did not.
local function say(fn: Step, hint?: string)
  local ok, err = pcall(fn) as (boolean, string)
  if not ok then
    paw.notify(tostring(err), "warn")
    return
  end
  paw.notify(M.describe() .. (hint or ""))
end

command.define(
  "narrow",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    local which = ctx.args[1]
    local s: Scope
    if which == nil or which == true then
      s = M.at_cursor()
      if not s then
        paw.notify("nothing smaller to enter at the cursor: `:narrow` takes a group or a region by name", "warn")
        return
      end
    else
      s = M.named(table.concat(ctx.args as {string}, " "))
      if not s then
        paw.notify("no group or region `" .. tostring(which) .. "`", "warn")
        return
      end
    end
    say(function(): Scope return M.enter(s) end, " · `zw` goes back")
  end,
  {
    desc = "Show only a group's parts or a region's time in this window: `narrow Strings`, `narrow Bridge`; alone, the innermost scope at the cursor (as `znn`). Inside a scope, the new one is inside it",
    complete = scope_names,
  }
)

local function widen(top: boolean)
  if not M.widen(top) then
    paw.notify("this window shows the whole song", "warn")
    return
  end
  local s = M.current()
  paw.notify(s and M.breadcrumb(s) or "the whole song")
end
command.define(
  "widen", function(): contracts.CommandResult widen(false) end, {desc = "Up one level of scope in this window"}
)
command.define(
  "widen!",
  function(): contracts.CommandResult widen(true) end,
  {desc = "Leave every level of scope: this window shows the whole song"}
)

for _, dir in ipairs(
  {
    {"scope.next", 1, "The next scope beside this one: the next region, group or part, or a block's next stretch"},
    {"scope.prev", -1, "The scope before this one, beside it"},
  }
) do
  local name, sign, desc = dir[1] as string, dir[2] as integer, dir[3] as string
  command.define(
    name,
    function(ctx: contracts.CommandContext): contracts.CommandResult
      local n = (ctx.count or math.tointeger(tonumber(ctx.args[1])) or 1) * sign
      say(function(): Scope return M.next(n) end)
    end,
    {desc = desc}
  )
end

for _, how in ipairs({{"split", "split"}, {"vsplit", "vertical split"}, {"tab", "tab"}}) do
  command.define(
    "scope." .. how[1],
    function(ctx: contracts.CommandContext): contracts.CommandResult
      local spec: Scope
      if ctx.args[1] then
        spec = M.named(table.concat(ctx.args as {string}, " "))
        if not spec then
          paw.notify("no scope `" .. tostring(ctx.args[1]) .. "`", "warn")
          return
        end
      end
      say(function(): Scope return M.open(how[1], spec) end)
    end,
    {
      desc = "The scope at the cursor, or one by name, in a new " .. how[2] .. ": `scope." .. how[1] .. " Bridge`",
      complete = scope_names,
    }
  )
end

--- Name the current scope.
local function name_it(name: string)
  local ok, err = pcall(M.name, name) as (boolean, string)
  if not ok then
    paw.notify(tostring(err), "warn")
    return
  end
  paw.notify("named " .. M.breadcrumb() .. " · `:scope.list` finds it")
end
command.define(
  "scope.name",
  function(ctx: contracts.CommandContext): contracts.CommandResult
    local name = table.concat(ctx.args as {string}, " "):match("^%s*(.-)%s*$")
    if name ~= "" then
      name_it(name)
      return
    end
    local s = M.current()
    if not s then
      paw.notify("the song has its name: `zn` enters a scope to name", "warn")
      return
    end
    (paw.ui.input as function(InputOptions, function(string)))(
      {prompt = "Scope name: ", text = s.name, label = "Name the scope"},
      function(text: string)
        if text and text ~= "" then
          name_it(text)
        end
      end
    )
  end,
  {
    desc = "Name the scope of this window, so that the picker and `:narrow` find it: `scope.name Strings in bridge`; alone, it asks",
    key = "<leader>zn",
    hint = "Name this window's scope: type its name",
  }
)
command.define(
  "scope.list",
  function(): contracts.CommandResult command.run("pick", {"scopes"}) end,
  {
    desc = "Choose a scope to enter, or a level to go up to, in a picker",
    key = "<leader>zz",
    hint = "Enter a scope, or go up to a level, from a list",
  }
)

return M
