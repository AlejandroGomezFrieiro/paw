--- The moves of a clip and the note that owns each, kept for the views that
--- read them in each frame: the piano roll, its lanes and the lanes of a
--- note. A change of the moves or of the notes of the clip asks the kernel
--- for what changed since the last read (`api.clip_control_changes`), and
--- the list, the owners and each subset change in place. So an edit of a
--- long clip does not send each move to Lua again. The kernel compares the
--- moves themselves, so an undo, a redo, a take step and an edit of another
--- view or an extension give the right changes too.
local api = require("paw.api")
local type types = require("paw.types")
local type objects = require("paw.objects")

local record M
  --- A move of a subset, and its place in the list of every move.
  record Placed
    c: types.Control
    place: integer
  end

  --- The moves of one clip. `list` is every move, in the order of their
  --- start, `owners` the id of the note that owns each move of a note.
  --- Both change in place with the clip: a caller does not change them.
  interface Moves
    list: {types.Control}
    owners: {types.Control: integer}
  end

  of: function(clip: objects.Clip, info?: types.Clip): Moves
  subset: function(moves: Moves, name: string, match: function(c: types.Control): boolean): {Placed}
end

--- A subset of the moves of a clip (`M.subset`): the moves that `match`
--- takes, in the order of their place.
local record Subset
  match: function(c: types.Control): boolean
  list: {M.Placed}
end

--- What is kept of one clip: the moves as the kernel gave them for the
--- read of `token`, while the clip has the stamps of `key` and the
--- transpose `shift` of its handle.
local record Kept is M.Moves
  key: string
  shift: integer
  token: integer
  subsets: {string: Subset}
end

local EMPTY: M.Moves = {list = {}, owners = {}}
local MOST = 64

local kept: {integer: Kept} = {}
local count = 0

--- Put the items of `added` in place of the `removed` items of `list`
--- from the place `from`.
local function splice<T>(list: {T}, from: integer, removed: integer, added: {T})
  local n = #list
  local delta = #added - removed
  if delta > 0 then
    for i = n, from + removed, -1 do
      list[i + delta] = list[i]
    end
  elseif delta < 0 then
    for i = from + removed, n do
      list[i + delta] = list[i]
    end
    for i = n + delta + 1, n do
      list[i] = nil
    end
  end
  for i = 1, #added do
    list[from + i - 1] = added[i]
  end
end

--- The first entry of `list` at the place `place` or after it.
local function first_at(list: {M.Placed}, place: integer): integer
  local lo, hi = 1, #list + 1
  while lo < hi do
    local mid = (lo + hi) // 2
    if list[mid].place < place then
      lo = mid + 1
    else
      hi = mid
    end
  end
  return lo
end

--- Give a subset the change of the list: the `removed` moves from the
--- place `from` are now the moves `added`.
local function patch(subset: Subset, from: integer, removed: integer, added: {types.Control})
  local list = subset.list
  local first, after = first_at(list, from), first_at(list, from + removed)
  local delta = #added - removed
  if delta ~= 0 then
    for i = after, #list do
      list[i].place = list[i].place + delta
    end
  end
  local placed: {M.Placed} = {}
  for i, c in ipairs(added) do
    if subset.match(c) then
      placed[#placed + 1] = {c = c, place = from + i - 1}
    end
  end
  splice(list, first, after - first, placed)
end

--- Take the changes `changes` into the moves of `entry`.
local function take(entry: Kept, changes: types.ControlChanges)
  local added = changes.added
  if entry.shift ~= 0 then
    for _, c in ipairs(added) do
      if c.key then
        c.key = c.key + entry.shift
      end
    end
  end
  local list, owners = entry.list, entry.owners
  if changes.full then
    list, owners = {}, {}
    entry.list, entry.owners, entry.subsets = list, owners, {}
  end
  local from, removed = changes.from, changes.removed
  for i = from, from + removed - 1 do
    owners[list[i]] = nil
  end
  splice(list, from, removed, added)
  for i, c in ipairs(added) do
    local owner = changes.owners[i]
    if owner ~= 0 then
      owners[c] = owner
    end
  end
  for i, place in ipairs(changes.places) do
    local owner = changes.ids[i]
    owners[list[place]] = owner ~= 0 and owner or nil
  end
  for _, subset in pairs(entry.subsets) do
    patch(subset, from, removed, added)
  end
  entry.token = changes.token
end

--- The moves of `clip` and their owners, kept while its moves and its
--- notes stay the same, and changed in place when they change. `info` is
--- the clip as `clip:get()` gives it.
function M.of(clip: objects.Clip, info?: types.Clip): M.Moves
  info = info or clip:get()
  if (info.control_count or 0) == 0 then
    return EMPTY
  end
  local shift = rawget(clip as {string: integer}, "shift") or 0
  local key = tostring(info.control_stamp) .. ":" .. tostring(info.stamp)
  local entry = kept[clip.id]
  if entry and entry.key == key and entry.shift == shift then
    return entry
  end
  if not entry or entry.shift ~= shift then
    if not entry then
      count = count + 1
      if count > MOST then
        kept, count = {}, 1
      end
    end
    entry = {list = {}, owners = {}, subsets = {}, shift = shift}
    kept[clip.id] = entry
  end
  take(entry, api.clip_control_changes(clip.id, entry.token))
  entry.key = key
  return entry
end

--- The moves of `moves` that `match` takes, each with its place in
--- `moves.list`, kept by `name` and changed in place with the list. Each
--- call with one name gives the same `match`.
function M.subset(moves: M.Moves, name: string, match: function(c: types.Control): boolean): {M.Placed}
  if moves == EMPTY then
    return {}
  end
  local entry = moves as Kept
  local subset = entry.subsets[name]
  if not subset then
    subset = {match = match, list = {}}
    for place, c in ipairs(entry.list) do
      if match(c) then
        subset.list[#subset.list + 1] = {c = c, place = place}
      end
    end
    entry.subsets[name] = subset
  end
  return subset.list
end

return M
