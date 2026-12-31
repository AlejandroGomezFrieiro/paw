--- The signs that a rest has: a pause or a breath that no note plays. A score keeps
--- one as a mark of its staff and voice, of the kind `sign`, because a rest is no
--- note of the clip. A note keeps its signs itself (`event.art`), so a sign has one
--- place:
---
--- - A note that fills the rest takes its sign (`settle`), in the same undo step.
---   Of two signs of one ladder, the note keeps its own.
--- - What is taken out goes with its signs: a stretch of rests as a note
---   (`take`), and a register gives them back (`put`).
---
--- `view.store` and `notation.midi` settle each score that they write and read,
--- so nothing else has to look for the mark of a rest on a note.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.signs")

--- A place in the score.
local record Ref
  measure: string
  at: {integer}
end

--- A mark of the score. `voice` is nil for the first voice.
local record Mark
  id: string
  kind: string
  value: string
  staff: string
  voice: integer
  from: Ref
  set: signs.Setting
end

local record Note
  id: string
  tie: boolean
end

local record Event
  id: string
  kind: string
  grace: string
  notes: {Note}
  art: {string: signs.Kept}
end

--- A voice of a staff in a measure.
local record Entry
  staff: string
  voice: integer
  events: {Event}
end

local record Measure
  id: string
  voices: {Entry}
end

local record Staff
  id: string
end

local record Score
  measures: {Measure}
  staves: {Staff}
  marks: {Mark}
end

local record Frame
  index: {string: integer}
end

--- An event of a voice in a sequence, from tick `s`.
local record Placed
  ev: Event
  mi: integer
  s: number
  e: number
end

local record Documents
  frame: function(Score): Frame
  id: function(Score, string): string
  locate: function(Score, number): integer, number
  ensure: function(Score, integer)
  ratio: function(number): {integer}
  length: function(Event): number
  pitch: function(Note): integer
  peek: function(Measure, string): {Entry}
  copy: function({Entry}): {Entry}
  sequence: function(Score, string, integer, integer, integer): {Placed}
  find_in: function(Score, integer, string): integer, Entry, integer, number, Event
  staff_index: function(Score, string): integer
  touch: function(Score, integer)
end

local record Midi
  at_of: function(Score, Frame, Ref): number
end

--- The sign of a rest that is taken out: its place among the staves, its voice, and
--- the ticks from the start of what is taken out.
local record Taken
  staff: integer
  voice: integer
  at: number
  value: string
  set: signs.Setting
end

local record M
  type Taken = Taken
  type Score = Score
end

local function documents(): Documents
  return package.loaded["notation.doc"] as Documents
end

--- The ticks of a mark from measure 1, or nil.
local function place(sc: Score, mk: Mark): number
  return (package.loaded["notation.midi"] as Midi).at_of(sc, documents().frame(sc), mk.from)
end

--- What a score has at the sign of a rest: the event of its voice there, else a
--- rest of another voice, else a chord. Gives the event, its measure and its voice.
--- The event is nil in a bar with nothing in it.
function M.owner(sc: Score, mk: Mark): Event, integer, Entry
  local t = place(sc, mk)
  if not t then
    return nil, nil, nil
  end
  local D = documents()
  local mi, at = D.locate(sc, t)
  local m = sc.measures[mi]
  local best: Event = nil
  local voice: Entry = nil
  local rank = 0
  for _, entry in ipairs(m and D.peek(m, "voices") or {}) do
    local x = 0.0
    for _, ev in ipairs(entry.staff == mk.staff and entry.events or {}) do
      local stop = x + D.length(ev)
      if not ev.grace and at >= x and at < stop then
        local mine = entry.voice == (mk.voice or 1) and 3 or ev.kind == "rest" and 2 or 1
        if mine > rank then
          best, voice, rank = ev, entry, mine
        end
      end
      x = stop
    end
  end
  return best, mi, voice
end

--- The first of the chords that ties join to a chord: its event and its measure.
local function head(sc: Score, ev: Event, mi: integer, entry: Entry): Event, integer
  local D = documents()
  local first = mi
  while true do
    local list = D.sequence(sc, entry.staff, entry.voice, math.max(1, first - 1), mi)
    local k = 0
    for i, it in ipairs(list) do
      if it.ev.id == ev.id then
        k = i
      end
    end
    local before = list[k - 1]
    local tied = false
    for _, n in ipairs(before and before.ev.kind == "chord" and before.e == list[k].s and before.ev.notes or {}) do
      for _, o in ipairs(n.tie and ev.notes or {}) do
        tied = tied or D.pitch(o) == D.pitch(n)
      end
    end
    if not tied then
      return ev, first
    end
    ev, first = before.ev, before.mi
  end
end

--- Whether a chord has a sign, or one that excludes it.
local function has(ev: Event, sign: signs.Sign): boolean
  for name, kept in pairs(ev.art or {}) do
    local other = kept and signs.get(name)
    if name == sign.name or other and sign.ladder and other.ladder == sign.ladder then
      return true
    end
  end
  return false
end

--- Give each sign of a rest that is now on a chord to the chord. With `shared` the
--- score has the voices of its measures from a store of written measures, which must
--- not change: a measure that changes gets its own. Gives the chords that took a
--- sign, and their measures.
function M.settle(sc: Score, shared?: boolean): {Event}, {integer: boolean}
  local taken: {Event} = {}
  local measures: {integer: boolean} = {}
  local kept: {Mark} = {}
  local D = documents()
  for _, mk in ipairs(sc.marks or {}) do
    local ev: Event = nil
    local mi: integer = nil
    local entry: Entry = nil
    if mk.kind == "sign" then
      ev, mi, entry = M.owner(sc, mk)
    end
    if ev and ev.kind == "chord" then
      ev, mi = head(sc, ev, mi, entry)
      if shared and not measures[mi] then
        sc.measures[mi].voices = D.copy(sc.measures[mi].voices)
      end
      measures[mi] = true
      local _, _, _, _, own = D.find_in(sc, mi, ev.id)
      local shown = signs.mark(mk as signs.Mark)
      if not has(own, shown.sign) then
        signs.write(own as signs.Event, shown)
      end
      taken[#taken + 1] = own
    else
      kept[#kept + 1] = mk
    end
  end
  if #taken > 0 then
    sc.marks = kept
    if not shared then
      for mi in pairs(measures) do
        D.touch(sc, mi)
      end
    end
  end
  return taken, measures
end

--- Take the signs of the rests of a stretch away, in ticks from measure 1: of a
--- staff and a voice, or of all with nil. With `keep` they stay. Gives what was
--- there.
function M.take(sc: Score, staff: string, voice: integer, from: number, to: number, keep?: boolean): {Taken}
  local out: {Taken} = {}
  local kept: {Mark} = {}
  for _, mk in ipairs(sc.marks or {}) do
    local t = mk.kind == "sign" and place(sc, mk)
    local mine = t
      and t >= from
      and t < to
      and (not staff or mk.staff == staff)
      and (not voice or (mk.voice or 1) == voice)
    if mine then
      out[#out + 1] = {
        staff = documents().staff_index(sc, mk.staff),
        voice = mk.voice or 1,
        at = (t as number) - from,
        value = mk.value,
        set = mk.set,
      }
    end
    if keep or not mine then
      kept[#kept + 1] = mk
    end
  end
  if #out > 0 and not keep then
    sc.marks = kept
  end
  return out
end

--- Put a sign on what a staff has at a tick from measure 1.
function M.put(sc: Score, one: Taken, staff: string, voice: integer, t: number)
  local D = documents()
  local mi, at = D.locate(sc, t)
  D.ensure(sc, mi)
  sc.marks[#sc.marks + 1] = {
    id = D.id(sc, "k"),
    kind = "sign",
    value = one.value,
    set = one.set,
    staff = staff,
    voice = voice ~= 1 and voice or nil,
    from = {measure = sc.measures[mi].id, at = D.ratio(at)},
  }
end

return M
