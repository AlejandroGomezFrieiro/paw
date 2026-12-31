--- The written time of a note, beside the time that it plays at. An
--- extension that writes notes on a page (notation) keeps both in one key of
--- `note.meta`, and says in `written` of that key which fields hold them
--- (`paw.meta.define`, or `meta` in the manifest, so that they are known
--- before the extension loads). A command says what it did with a note, and
--- the kernel keeps the fields. The core does not know the extension:
---
---   written.settle(clip)                                -- first, when notes go
---   change.meta = written.plays(note, start, length)    -- a nudge, a groove
---   change.meta = written.goes(note, by, start)         -- a step of the grid
---   change.meta = written.ends(note, longer, length)    -- an end on a line
---   note.meta = written.put(note, start)                -- a paste
---   start, finish = written.stands(note)                -- the lines to count from
---   change.meta = written.varies(note, velocity)        -- a little louder
---   notes = written.played(before, after)               -- a list that plays anew
---   notes = written.moved(before, change)               -- a list that is another music
---
--- Each function gives the new `meta` of the note, or its `meta` as it is
--- when it holds no written time.
---
--- A change that says nothing here (a script, `:note.set`) leaves the fields
--- alone, and what it meant is not known. The core does not guess. Before a
--- command counts from the written places of a clip, `settle` asks the
--- extension to say where the notes stand, with the event `notes.unsettled`.
--- A key that no extension settles stays as it is.
local api = require("paw.api")
local type types = require("paw.types")
local events = require("paw.events")

local record M
  --- What `moved` calls: the notes to change, and whether they are the
  --- written ones.
  type Change = function(notes: {types.Note}, page: boolean): {types.Note}
  --- The clip of `notes.unsettled`.
  record Unsettled
    clip: integer
  end
  --- The event `notes.unsettled`: a command must know where the notes of a
  --- clip are written, and something changed their time and said nothing. The
  --- extension that wrote them settles them.
  unsettled: events.Event<Unsettled>
end
M.unsettled = events.event("notes.unsettled")

local EPS = 1e-9

--- What a note keeps of its written time, or nil.
local function time_of(note: types.Note): types.WrittenTime
  local meta = note.meta
  return meta and next(meta) ~= nil and api.note_written(meta, note.start) or nil
end

--- The `meta` of `note` after a change of its time.
local function retimed(note: types.Note, change: types.WrittenChange): types.Meta
  local meta = note.meta
  return meta and next(meta) ~= nil and api.note_retime(meta, note.start, note.length, change) or meta
end

--- Have the written places of the notes of a clip known: when something
--- moved a note and said nothing, the extension that wrote them says where
--- they stand now. Gives true when the notes of the clip changed.
function M.settle(clip: integer): boolean
  if not api.clip_unsettled(clip) then
    return false
  end
  events.emit(M.unsettled, {clip = clip})
  return true
end

--- The written place of a note in the beats of its clip, or its start when
--- it has none.
function M.place(note: types.Note): number
  local time = time_of(note)
  return time and time.place or note.start
end

--- Where a note is written up to, in the beats of its clip, or the end that
--- plays when it keeps no written length.
function M.finish(note: types.Note): number
  local time = time_of(note)
  return time and time.length and time.place + time.length or note.start + note.length
end

--- Where a note starts and ends for a command that counts the lines of a grid
--- from it or takes notes by the time: at its written time when it plays less
--- than an eighth of a beat from it, else where it plays. The regions of the
--- piano roll use the same rule.
function M.stands(note: types.Note): number, number
  local meta = note.meta
  if not meta or next(meta) == nil then
    return note.start, note.start + note.length
  end
  return api.note_stands(meta, note.start, note.length)
end

--- The note plays at `start` for `length` beats from now on, and its written
--- time stays. A note that then plays a beat or more away, and at least half
--- of its written length, goes on by half beats.
function M.plays(note: types.Note, start: number, length?: number): types.Meta
  return retimed(note, {start = start, length = length or note.length})
end

--- The note is played a little louder or softer from now on, at `velocity`:
--- what the marks of the page add to its velocity stays in it. A command that
--- gives a note a velocity of its own does not call this.
function M.varies(note: types.Note, velocity: integer): types.Meta
  return retimed(note, {start = note.start, length = note.length, louder = velocity - note.velocity})
end

--- What makes a note `by` louder, for the commands that step a velocity.
function M.louder(by: integer): function(types.Note)
  return function(note: types.Note)
    local velocity = math.floor(math.max(1, math.min(127, note.velocity + by)))
    note.meta, note.velocity = M.varies(note, velocity), velocity
  end
end

--- The note was moved: its written place goes `by` beats on, and it plays at
--- `start` from now on.
function M.goes(note: types.Note, by: number, start: number): types.Meta
  return retimed(note, {start = start, length = note.length, by = by})
end

--- The note was made longer or shorter: it is written `longer` beats
--- longer, and plays for `length` beats from now on. A note that the
--- extension made shorter than it is written (a staccato) keeps its fields,
--- and the extension reads the new length.
function M.ends(note: types.Note, longer: number, length: number): types.Meta
  local time = time_of(note)
  if not time or time.sounding then
    return note.meta
  end
  return retimed(note, {start = note.start, length = length, longer = longer})
end

--- Whether a hand went `by` beats by steps of a grid: 32nds of a beat, or
--- parts of a tuplet.
local function by_steps(by: number): boolean
  for _, parts in ipairs({32, 24, 20, 28}) do
    if math.abs(by * parts - math.floor(by * parts + 0.5)) < 1e-3 then
      return true
    end
  end
  return false
end

--- The note was drawn again by hand at `start` for `length` beats: its
--- written place and its written end go as far as its start and its end went.
--- What went to a line of the grid, and not by steps, is written on the line.
function M.redrawn(note: types.Note, start: number, length: number): types.Meta
  local by, longer = start - note.start, length - note.length
  local meta = note.meta
  if math.abs(by) > EPS then
    meta = M.goes(note, by_steps(by) and by or start - M.place(note), start)
  end
  if math.abs(longer) < EPS then
    return meta
  end
  local moved: types.Note = {start = start, length = note.length, meta = meta}
  return M.ends(moved, by_steps(longer) and longer or start + length - M.finish(moved), length)
end

--- A note of a register, put at `start` of a clip, at a line of a grid: it
--- plays as late there as when it was yanked. The paste of the piano roll does
--- the same.
function M.put(note: types.Note, start: number): types.Meta
  local meta = note.meta
  return meta and next(meta) ~= nil and api.note_put(meta, start) or meta
end

--- The notes of a list by their ids, those that keep something.
local function by_id(notes: {types.Note}): {integer: types.Note}
  local out: {integer: types.Note} = {}
  for _, note in ipairs(notes) do
    if note.id and note.meta and next(note.meta) ~= nil then
      out[note.id] = note
    end
  end
  return out
end

--- Give each note of `after` the `meta` of a note that plays as `after`
--- says, and is written as the note of `before` with its id. Gives `after`.
--- A command that changes how notes play (humanize, a groove) calls it.
function M.played(before: {types.Note}, after: {types.Note}): {types.Note}
  local was = by_id(before)
  for _, note in ipairs(after) do
    local old = was[note.id]
    if old and (old.start ~= note.start or old.length ~= note.length or old.velocity ~= note.velocity) then
      local louder = note.velocity - old.velocity
      note.meta = retimed(old, {start = note.start, length = note.length, louder = louder ~= 0 and louder or nil})
    end
  end
  return after
end

--- The notes of a list by their id and how many notes before it have that
--- id: a change can make several notes of one.
local function named(notes: {types.Note}): {string: types.Note}
  local out: {string: types.Note} = {}
  local count: {integer: integer} = {}
  for _, note in ipairs(notes) do
    local id = note.id or 0
    count[id] = (count[id] or 0) + 1
    out[id .. ":" .. count[id]] = note
  end
  return out
end

--- What `change` makes of the notes `before`, where it changes the music and
--- not only the playing (a reverse, a double time). It is called with the
--- notes as they play, and with the notes as they are written. A note goes
--- where its written one went, plays as late there as before, and lasts as
--- long as its played one.
function M.moved(before: {types.Note}, change: M.Change): {types.Note}
  local was = by_id(before)
  local page: {types.Note} = {}
  local any = false
  for i, note in ipairs(before) do
    local copy: types.Note = {}
    for key, value in pairs(note as {string: types.Meta}) do
      (copy as {string: types.Meta})[key] = value
    end
    local time = was[note.id] and time_of(note)
    if time then
      any = true
      copy.start, copy.length = time.place, time.length or note.length
    end
    page[i] = copy
  end
  local plays = change(before, false)
  if not any then
    return plays
  end
  local lasts, after = named(plays), change(page, true)
  for name, note in pairs(named(after)) do
    local old = was[note.id]
    local time = old and time_of(old)
    if time then
      local place, length = note.start, note.length
      note.start = math.max(0, place + old.start - time.place)
      note.length = lasts[name] and lasts[name].length or length
      note.meta = retimed(
        old,
        {
          start = note.start,
          length = note.length,
          by = place - time.place,
          longer = time.length and length - time.length,
        }
      )
    end
  end
  return after
end

return M
