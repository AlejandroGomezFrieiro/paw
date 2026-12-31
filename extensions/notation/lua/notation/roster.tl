--- Who plays each part of the project, and the order of the score. A part
--- says its instrument (`meta.notation.instrument`), or its name does. The
--- project keeps the order of the staves (`meta.notation.order`): the ids
--- of the parts, and two of them in a list for two players on one staff.
---
---   roster.of(part)       the seat of a part: its instrument, and how sure that is
---   roster.score()        every seat in the order of the score, and who sits with whom
---   roster.clef(part)     its clef: the one it was given, else its instrument's
---   roster.written(part)  how its page is written: "Bb", "C octave", or nil

local instruments = require("notation.instruments")
local kernel = require("paw.events.kernel")
local type types = require("paw.types")
local api = paw.api
local edit_count = api.project_get as function(key: string): integer

--- What the notation keeps with a part, of what is read here.
local record Own
  instrument: string
  --- The key of the instrument, where its name does not give one.
  key: string
  clef: string
  transpose: string
  hidden: boolean
end

--- What the notation keeps with the project, of what is read here.
local record Song
  order: {integer | {integer}}
end

local record Seat
  id: integer
  name: string
  --- Its instrument, or nil when nothing says one. `key` is the one that the
  --- name gives, else the one that the part keeps.
  row: instruments.Row
  key: string
  --- The part says its instrument, or its whole name is that of one alone.
  sure: boolean
  --- The part says its instrument.
  said: boolean
  --- The places of its family and of its instrument in a score. An unknown
  --- one comes after the last family.
  family: integer
  place: integer
  own: Own
  group: integer
  --- Its short name in a score, that no other part has.
  short: string
end

local record M
  type Seat = Seat
  type Own = Own
end

--- The project and its extensions' data: `notation` is what is read here.
local type Songs = {string: Song}

local function song_meta(): Songs
  return (api.project_get().meta or {}) as Songs
end

local function own_of(meta: types.Meta): Own
  local own = meta and (meta as {string: Own}).notation
  return type(own) == "table" and own or {}
end

--- The groups that a part can be in: `paw.groups`, which is nil in a paw
--- with no groups.
local function group_of(id: integer): integer
  return paw.groups and paw.groups.of(id) as integer
end

local function seats_now(): {Seat}
  local out: {Seat} = {}
  local names: {string} = {}
  for i, id in ipairs(api.part_list()) do
    local part = api.part_get(id)
    out[i] = {id = id, name = part.name, own = own_of(part.meta), group = group_of(id)}
    names[i] = part.name
  end
  local known: {integer: instruments.Known} = {}
  for i, seat in ipairs(out) do
    known[i] = {row = instruments.get(seat.own.instrument)}
  end
  local read, guessed = instruments.read_all(names, known), instruments.read_all(names, known, true)
  local families: {integer: integer} = {}
  for i, seat in ipairs(out) do
    local row = known[i].row
    seat.said = row ~= nil
    seat.sure = seat.said or read[i] ~= nil and not read[i].shared
    seat.row = row or read[i] and read[i].row or guessed[i] and guessed[i].row
    seat.key = read[i] and read[i].key or guessed[i] and guessed[i].key or seat.own.key
    seat.family, seat.place = #instruments.families + 1, 0
    if seat.row then
      seat.place, seat.family = instruments.place(seat.row)
    end
    if seat.group and not seat.said then
      if not families[seat.group] then
        local named = instruments.guess(api.part_get(seat.group).name)
        families[seat.group] = named and select(2, instruments.place(named.row)) as integer or 0
      end
      local family = families[seat.group]
      if family > 0 and family ~= seat.family then
        seat.family, seat.place = family, 0
      end
    end
  end
  local rows: {integer: instruments.Row} = {}
  local taken: {string: boolean} = {}
  for i, seat in ipairs(out) do
    rows[i] = seat.row
    local own = (seat.own as {string: {string: string}}).part
    if own and own.short then
      taken[own.short] = true
    end
  end
  for i, short in ipairs(instruments.shorts(names, rows, taken)) do
    out[i].short = short
  end
  return out
end

--- The seats read last, and the count of edits of the project then.
local kept: {Seat}
local seats_by: {integer: Seat} = {}
local edits = -1

local function seats(): {Seat}
  local now = edit_count("edits")
  if now ~= edits or not kept then
    kept, seats_by, edits = seats_now(), {}, now
    for _, seat in ipairs(kept) do
      seats_by[seat.id] = seat
    end
  end
  return kept
end
paw.on(kernel.project_loaded, function() kept = nil end)

--- The seat of a part, or nil for a part that is not there.
function M.of(id: integer): Seat
  seats()
  return seats_by[id]
end

--- The order of the staves that the project keeps.
function M.kept_order(): {integer | {integer}}
  local own = song_meta().notation
  return type(own) == "table" and own.order or {}
end

--- Keep the order of the staves with the project: ids of parts, and lists
--- of two ids.
function M.keep_order(order: {integer | {integer}})
  local meta = paw.util.merge(song_meta(), {})
  local own = paw.util.merge((type(meta.notation) == "table" and meta.notation or {}) as Songs, {}) as Song
  own.order = #order > 0 and order or nil
  meta.notation = next(own as Songs) and own or nil
  api.project_set({meta = meta as {string: types.Meta}})
end

local function comes_before(a: Seat, b: Seat): boolean
  return a.family < b.family or a.family == b.family and a.place < b.place
end

--- The place of a part among the parts of the project, from 1.
function M.index(id: integer): integer
  for i, part in ipairs(api.part_list()) do
    if part == id then
      return i
    end
  end
end

--- Every seat in the order of the score, and the second player that sits
--- with a first one, by the first one's id. A part that the kept order does
--- not name stands where its instrument does in a score.
function M.score(): {Seat}, {integer: integer}
  local all = seats()
  local out: {Seat} = {}
  local with: {integer: integer} = {}
  local placed: {integer: boolean} = {}
  local function put(id: integer): boolean
    if seats_by[id] and not placed[id] then
      placed[id] = true
      out[#out + 1] = seats_by[id]
      return true
    end
  end
  for _, item in ipairs(M.kept_order()) do
    if item is integer then
      put(item)
    else
      local first, second = put(item[1]), put(item[2])
      if first and second then
        with[item[1]] = item[2]
      end
    end
  end
  for _, seat in ipairs(all) do
    if not placed[seat.id] then
      local at = 1
      for i, other in ipairs(out) do
        if not comes_before(seat, other) then
          at = i + 1
        end
      end
      while at > 1 and at <= #out and with[out[at - 1].id] == out[at].id do
        at = at + 1
      end
      table.insert(out, at, seat)
    end
  end
  return out, with
end

--- The order as it is kept: the ids of the parts, and two that share a
--- staff in a list.
function M.order(): {integer | {integer}}
  local all, with = M.score()
  local out: {integer | {integer}} = {}
  local second: {integer: boolean} = {}
  for _, seat in ipairs(all) do
    local other = with[seat.id]
    if other then
      second[other] = true
      out[#out + 1] = {seat.id, other}
    elseif not second[seat.id] then
      out[#out + 1] = seat.id
    end
  end
  return out
end

--- Put a part on the staff of another, or with `apart` on its own again.
--- The other pairs of the score stay.
function M.pair(first: integer, second: integer, apart: boolean)
  local out: {integer | {integer}} = {}
  for _, item in ipairs(M.order()) do
    local ids: {integer} = item is integer and {item} or item as {integer}
    local split = ids[1] == first or ids[1] == second or ids[2] == first or ids[2] == second
    if not split then
      out[#out + 1] = item
    else
      for _, id in ipairs(ids) do
        if apart or id ~= first and id ~= second then
          out[#out + 1] = id
        elseif id == first then
          out[#out + 1] = {first, second}
        end
      end
    end
  end
  M.keep_order(out)
end

--- The clef of a part's staff: the one that it was given, else that of its
--- instrument. An instrument that only the name says gives a part one staff
--- and never two: the notes of a "Piano" can all stand on one. Nil when the
--- notes decide.
function M.clef(id: integer): string
  local seat = M.of(id)
  if not seat then
    return nil
  end
  local clefs = seat.sure and seat.row and seat.row.clefs
  return seat.own.clef or clefs and (#clefs == 1 and clefs[1] or seat.said and "grand") or nil
end

--- How a part's own page is written (see `instruments.written`), or nil
--- when it is written as it sounds. The part can say it, or "off".
function M.written(id: integer): string
  local seat = M.of(id)
  if not seat or seat.own.transpose == "off" then
    return nil
  end
  if seat.own.transpose then
    return seat.own.transpose
  end
  if seat.sure and seat.row then
    return instruments.written(seat.row, seat.key)
  end
  return seat.key
end

return M
