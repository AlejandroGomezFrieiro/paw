--- The written time of a note, beside the time that it plays at. An
--- extension that writes notes on a page (notation) keeps both in one key of
--- `note.meta`, and declares the names of the fields here. The core then says
--- what a command did with a note. It does not know the extension:
---
---   written.define("notation", { at = "at", from = "from", ... })
---   change.meta = written.plays(note, start, length)  -- a nudge, a groove
---   change.meta = written.goes(note, by, start)       -- a step of the grid
---   change.meta = written.ends(note, finish, length)  -- an end on a line
---
--- Each function gives the new `meta` of the note, or its `meta` as it is
--- when no declared key holds a written place. A change of a note that says
--- nothing here (a script, a paste) leaves the fields alone, and the
--- extension finds what happened from the times.
---
--- The written place of a note is its start less `from - at - by`: how late
--- it plays. The notes of a clip that is cut, joined or moved keep it so.
local type types = require("paw.types")
local type util_types = require("paw.util")
local registry = require("paw.registry")
local util = require("paw.util")

local type Data = util_types.Data
local type Value = {string: Data}

--- The names of the fields of one key of `note.meta`, each in beats.
local record Fields
  --- Where the note was written, in beats of the clip of that time.
  at: string
  --- How far it was moved on the page since then.
  by: string
  --- The start that plays at that place. Not there when it is `at`.
  from: string
  --- How long the note is written.
  length: string
  --- How long the extension made it (a staccato), when not as written.
  sounding: string
  --- How long the note plays at that length, when it is another.
  held: string
end

local record M
  type Fields = Fields

  --- The keys of `note.meta` that hold a written place, by key.
  keys: registry.Registry<Fields>
end

M.keys = registry.new("written", "written places of notes")

--- A nudge stays a nudge up to this many beats, or half of the written
--- length: a note played farther away was moved.
local FAR = 1

--- Declare that `note.meta[key]` keeps the written time of a note.
function M.define(key: string, fields: Fields)
  M.keys:put(key, fields)
end

local function number_of(value: Value, name: string): number
  return tonumber(value[name] as number)
end

--- The value of `key` in the `meta` of a note that holds a written place, or
--- nil.
local function value_at(meta: types.Meta, key: string, f: Fields): Value
  local value = meta and (meta as Value)[key]
  if type(value) ~= "table" or not number_of(value as Value, f.at) then
    return nil
  end
  return value as Value
end

--- The written place now, in beats of the clip of the note.
local function place_of(note: types.Note, value: Value, f: Fields): number
  local at = number_of(value, f.at)
  return note.start - ((number_of(value, f.from) or at) - at - (number_of(value, f.by) or 0))
end

local type Change = function(value: Value, f: Fields)

--- The `meta` of `note` with `change` made in a copy of each declared value.
local function changed(note: types.Note, change: Change): types.Meta
  local meta = note.meta
  if not meta then
    return nil
  end
  for key, f in pairs(M.keys:entries()) do
    local value = value_at(meta, key, f)
    if value then
      local copy = util.merge(value, {}) as Value
      change(copy, f)
      meta = util.merge(meta as Value, {[key] = copy as Data}) as types.Meta
    end
  end
  return meta
end

--- Keep that the note starts `shift` beats later than before.
local function follow(value: Value, f: Fields, shift: number)
  if shift ~= 0 then
    value[f.from] = (number_of(value, f.from) or number_of(value, f.at)) + shift
  end
end

--- Keep that the written place goes `by` beats on.
local function move(value: Value, f: Fields, by: number)
  local all = (number_of(value, f.by) or 0) + by
  value[f.by] = math.abs(all) > 1e-9 and all or nil
end

--- The written place of a note in the beats of its clip, or its start when
--- it has none.
function M.place(note: types.Note): number
  for key, f in pairs(M.keys:entries()) do
    local value = value_at(note.meta, key, f)
    if value then
      return place_of(note, value, f)
    end
  end
  return note.start
end

--- The note plays at `start` for `length` beats from now on, and its written
--- time stays. A note that then plays more than a beat away, and more than
--- half of its written length, goes on by half beats.
function M.plays(note: types.Note, start: number, length?: number): types.Meta
  return changed(
    note,
    function(value: Value, f: Fields)
      local place = place_of(note, value, f)
      follow(value, f, start - note.start)
      local len = number_of(value, f.length)
      local late = start - place
      if math.abs(late) >= math.max(FAR, (len or 0) / 2) then
        move(value, f, math.floor(late * 2 + 0.5) / 2)
      end
      if len and length and length ~= note.length then
        local held = number_of(value, f.held) or number_of(value, f.sounding) or len
        value[f.held] = held * length / note.length
      end
    end
  )
end

--- The note was moved: its written place goes `by` beats on, and it plays at
--- `start` from now on.
function M.goes(note: types.Note, by: number, start: number): types.Meta
  return changed(note, function(value: Value, f: Fields) follow(value, f, start - note.start); move(value, f, by) end)
end

--- The note was made longer or shorter: it is written up to `finish`, in
--- beats of its clip, and plays for `length` beats from now on. A note that
--- the extension made shorter than it is written keeps its fields.
function M.ends(note: types.Note, finish: number, length: number): types.Meta
  return changed(
    note,
    function(value: Value, f: Fields)
      local len = finish - place_of(note, value, f)
      if number_of(value, f.length) and not number_of(value, f.sounding) and len > 0 then
        value[f.length] = len
        value[f.held] = math.abs(length - len) > 1e-9 and length or nil
      end
    end
  )
end

--- Where a note is written up to, in the beats of its clip, or the end that
--- plays when it keeps no written length.
function M.finish(note: types.Note): number
  for key, f in pairs(M.keys:entries()) do
    local value = value_at(note.meta, key, f)
    if value and number_of(value, f.length) then
      return place_of(note, value, f) + number_of(value, f.length)
    end
  end
  return note.start + note.length
end

--- The note was drawn again by hand at `start` for `length` beats: its
--- written place goes as far as its start, and its written end as its end.
function M.redrawn(note: types.Note, start: number, length: number): types.Meta
  local by = start - note.start
  local meta = math.abs(by) > 1e-9 and M.goes(note, by, start) or note.meta
  if math.abs(length - note.length) < 1e-9 then
    return meta
  end
  local moved: types.Note = {start = start, length = note.length, meta = meta}
  return M.ends(moved, start + length, length)
end

--- Give each note of `after` the `meta` of a note that plays as `after`
--- says, and is written as the note of `before` with its id. Gives `after`.
--- A command that changes how notes play (humanize, a groove) calls it.
function M.played(before: {types.Note}, after: {types.Note}): {types.Note}
  local was: {integer: types.Note} = {}
  for _, n in ipairs(before) do
    if n.id and n.meta then
      was[n.id] = n
    end
  end
  for _, n in ipairs(after) do
    local old = was[n.id]
    if old and (old.start ~= n.start or old.length ~= n.length) then
      n.meta = M.plays(old, n.start, n.length)
    end
  end
  return after
end

return M
