-- `paw.roll_draw`: the piano roll's insert mode, a pencil that draws notes
-- with the cursor and knows the note under it.
--
-- Insert mode in the roll has three variants. INSERT: `i` on an empty
-- place starts a new note there, one note length long. GRAB: `i` on a
-- note holds that note at its start, and `a` at its end (`3a` the note
-- and the next two of its voice, visual `I` `A` the notes that start in
-- the selection). STEP: step input (`I`). The pencil has an edge, the
-- start or the end of its notes, where the cursor is: `l` and `h` move
-- that edge a grid step right and left, so at the end `l` lengthens and
-- at the start `l` shortens. `o` goes to the other edge. `k` `j` and `+`
-- `-` move the pitch, `<A-k>` `<A-j>` bend the note (its own MIDI 2.0
-- pitch bend), `<` `>` move it in time, `c` makes it a chord. `<CR>`
-- keeps it and starts the next where it ends, and takes up a note that
-- starts there. `<Esc>` writes them all and leaves.
--
-- Nothing reaches the project until insert mode ends: then every note
-- drawn is written at once, which makes the whole of it one undo step and
-- lets `.` in normal mode draw the same shape again at the cursor, as Vim
-- repeats an insert.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local events = require("paw.events")
local options = require("paw.options")
local seats = require("paw.seats")
local stepin = require("paw.step")
local util = require("paw.util")
local registry = require("paw.registry")
local music = require("paw.music")
local timegrid = require("paw.timegrid")
local motion = require("paw.motion")
local note_data = require("paw.note_data")
local note_objects = require("paw.note_objects")
local written = require("paw.written")
local clip_moves = require("paw.clip_moves")
local singers = require("paw.editor.controls")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type KeymapModule = require("paw.keymap")
local type objects = require("paw.objects")
local type HarmonyModule = require("paw.harmony")
local type ChordsModule = require("paw.chords")
local type CommandsModule = require("paw.commands")
local type RollClipsModule = require("paw.roll_clips")
local type Roll = require("paw.views.pianoroll")

--- The edge of the note being drawn that the cursor is on.
local enum Edge
  "start"
  "end"
end

--- A note of a clip that the pencil took up: where it was, to change it
--- in its place (and the controllers that are its own with it).
local record Source
  clip: integer
  id: integer
  pitch: integer
  --- Project beats.
  start: number
  length: number
  velocity: integer
end

--- What a key of an extension sets on a note (an articulation): its MIDI
--- 2.0 attribute, or its meta (where the core does not keep attributes).
local record ArtFields
  attr: types.NoteAttr
  meta: types.Meta
end

--- Candidates that `<C-n>` `<C-p>` step through in place: their pitches,
--- their names, the one shown, and the pitches before.
local record Suggest
  list: {{integer}}
  names: {string}
  at: integer
  before: {integer}
end

--- A note's own pitch bend as the pencil draws it: `semis` at its end,
--- reached by a ramp that starts `ramp` beats before the end (half the
--- note when nil).
local record Bend
  semis: number
  ramp: number
end

--- A note drawn or kept, in project beats: what stays put when the active
--- clip changes. `source` is the clip's note it changes, nil for a new one.
local record Drawn
  pitch: integer
  start: number
  length: number
  velocity: integer
  source: Source
  bend: Bend
  --- Bent with `j` `k`: its bend is written again.
  bent: boolean
  --- The note being drawn, not one kept (for the look).
  pending: boolean
  --- What a key of an extension gives the note (an articulation): its
  --- attribute or meta.
  fields: ArtFields
end

--- The pen and its edge before one key of grab mode, for `<BS>`.
local record Before
  pen: {Drawn}
  edge: Edge
end

--- What grab mode holds besides the pen: the held notes as they were when
--- the grab began, in the order of the pen, and the state before each key
--- that changed them, the last key last.
local record Grab
  held: {Drawn}
  keys: {Before}
end

--- What insert mode holds: the notes kept so far, the notes being drawn
--- (`pen[1]` the one the cursor is on; more for a chord), the edge, the
--- digits typed for the next key, the notes taken up and erased, the
--- length being typed after `=`, and where it all began.
local record Session
  notes: {Drawn}
  pen: {Drawn}
  edge: Edge
  count: integer
  removed: {Source}
  reading: string
  --- The value typed after `<A-=>` in step input: it sets the length of
  --- the note or chord just entered too, not only of the notes to come.
  reading_pen: boolean
  named: boolean
  first: Drawn
  last: {Drawn}
  --- The name of the chord being drawn, nil for a note.
  chord: string
  --- The undo state when the drawing began: what it edits joins one step.
  undo: integer
  --- The notes being drawn are a strum: they end together.
  strum: boolean
  --- What `<C-n>` `<C-p>` offer now.
  suggest: Suggest
  --- Step input is on (`I`): the keys of a MIDI controller enter notes.
  step: boolean
  --- Grab mode: the pencil holds notes of the clips. Nil when it draws.
  grab: Grab
end

-- The piano roll (paw/views/pianoroll.tl) and the clips it edits
-- (paw/roll_clips.tl).
local type PianoRoll = Roll.PianoRoll
local type Layer = Roll.Layer
local type NoteMark = Roll.NoteMark
local type Portion = RollClipsModule.Portion
local type RollNote = RollClipsModule.Note

local record Theme
  palette: {string: string}
end

local opt = options.opt

--- The payload of `mode.changed` (paw/keymap.tl).
local type ModeChanged = KeymapModule.ModeChanged

--- A key an extension adds to the pencil (`M.key`): `run(count, char)`.
local record PencilKey is contracts.OwnedEntry
  char: boolean
  run: function(count: integer, char: string)
end

local record M
  type Drawn = Drawn
  type ArtFields = ArtFields
  type Bend = Bend
  type PencilKey = PencilKey
  type Edge = Edge
  --- The keys extensions added, by their keys (`M.key`), with the
  --- extension that added each one: its unload takes them away (the
  --- registry of the keys takes their mappings away).
  keys: registry.Registry<PencilKey>
  --- A clip's controller moves, none read when it has none. The keys of a
  --- note's own moves are at the pitches that the handle gives.
  controls_of: function(clip: objects.Clip): {types.Control}
  --- Every move of a clip, kept and changed in place with each change of
  --- the clip (`paw.clip_moves`): the list is shared, so a caller does not
  --- change it. `info` is the clip as `clip:get()` gives it.
  all_controls: function(clip: objects.Clip, info?: types.Clip): {types.Control}
  owners_of: function(clip: objects.Clip, info?: types.Clip): {types.Control: integer}
  moves_of: function(clip: objects.Clip, info?: types.Clip): clip_moves.Moves
end
M.keys = registry.new(
  "pencil",
  "keys of the pencil",
  {
    label = function(key: string): string return key .. " (pencil)" end,
  }
)

-- Semitones each `<A-k>` `<A-j>` bends the note being drawn.
local bend_step = options.define("bend_step", 1 as number)
-- Beats between the notes of a strum (`C`): a 64th note.
local strum_step = options.define("strum", 1 / 16 as number)
-- Which way a strum goes: "up" from the lowest note, "down" from the
-- highest, or "updown": up through every other note and down through the rest.
local strum_dir = options.define("strum_dir", "up", {values = {"up", "down", "updown"}})

local EPS = 1e-9
-- How far a note's own bend reaches each way (MIDI 2.0's default, the engine's NOTE_BEND_RANGE).
local BEND_RANGE = note_data.BEND_RANGE
-- The finest step of a bend's ramp, in beats, and the most steps it takes.
local RAMP_STEP, RAMP_STEPS = 1 / 32, 32

local session: Session
local count_next: integer
local how_next: string -- how the next insert mode takes up a note: "a" at its end
--- The notes that the next insert mode holds, at the edge `held_edge`
--- (visual `I` `A`): nil for the note under the cursor.
local held_next: {RollNote}
local held_edge: Edge
local record Seat
  session: Session
end
seats.keep(
  "roll_draw",
  function(): Seat return {session = session} end,
  function(s: Seat) session = s.session end,
  function(): Seat return {} end
)

local function roll(): PianoRoll
  return paw.ui.views:get("pianoroll") as PianoRoll
end
local function clips(): RollClipsModule
  return paw.roll_clips
end

--- Whether the singer of the clip of the roll sings one note at a time.
local function one_voice(): boolean
  local clip = roll():clip()
  return clip ~= nil and singers.voices(api.clip_get(clip.id)) == 1
end

local function changed()
  if paw.frontend then
    paw.frontend.refresh()
  else
    api.ui_redraw()
  end
end

--- Where the active clip starts in the project, or nil with none open.
local function origin(): number
  local clip = roll():clip()
  return clip and clip.start
end

--- True if you draw a note now: insert mode in the piano roll, the kind that draws.
function M.active(): boolean
  return session ~= nil and paw.keymap.mode == "i"
end

local function finish_of(d: Drawn): number
  return d.start + d.length
end

local function key_of(clip: integer, id: integer): string
  return clip .. ":" .. id
end

--- The notes of clips that the pencil holds: taken up, kept or erased.
local function taken(): {string: boolean}
  local out: {string: boolean} = {}
  if not session then
    return out
  end
  for _, list in ipairs({session.notes, session.pen}) do
    for _, d in ipairs(list) do
      if d.source then
        out[key_of(d.source.clip, d.source.id)] = true
      end
    end
  end
  for _, s in ipairs(session.removed) do
    out[key_of(s.clip, s.id)] = true
  end
  return out
end

--- A note's own bend, as its clip holds it: the per-note pitch bend moves
--- on its key from its start to its end. Nil for none.
local function bend_in(moves: clip_moves.Moves, note: types.Note): Bend
  local start, length = note.start, note.length
  local first: number
  local last: number
  for _, c in ipairs(clip_moves.own_bends(moves, note)) do
    if not first and math.abs(c.value) > EPS then
      first = c.start
    end
    last = c.value
  end
  if not first or not last or math.abs(last) <= EPS then
    return nil
  end
  return {semis = last * BEND_RANGE, ramp = start + length - first}
end

--- Per-note bends of a clip, read once for each frame that shows it. On
--- a part's handle (`Clip:shifted`), each key is at the pitch that the
--- note on it plays, as the part's notes are.
local function controls_of(clip: objects.Clip): {types.Control}
  if (clip:get().control_count or 0) == 0 then
    return {}
  end
  return clip:controls()
end

--- Every move of a clip, kept and changed in place with the clip
--- (`paw.clip_moves`). The list is shared: a caller does not change it.
local function all_controls(clip: objects.Clip, info?: types.Clip): {types.Control}
  return clip_moves.of(clip, info).list
end

--- The moves of a clip with their owners, for `bend_of`: kept and changed
--- in place with the clip (`paw.clip_moves`).
local function moves_of(clip: objects.Clip, info?: types.Clip): clip_moves.Moves
  return clip_moves.of(clip, info)
end

--- The note that owns each move of `all_controls(clip)`, by its id, kept
--- and changed in place with that list: for `note_data.own`.
local function owners_of(clip: objects.Clip, info?: types.Clip): {types.Control: integer}
  return clip_moves.of(clip, info).owners
end

--- The bend of a note of a clip in the clip's beats, or nil: `semis` at
--- its end and where its ramp starts, as a fraction of its length. The
--- piano roll shows it on the note, `K` says it.
function M.bend_of(moves: clip_moves.Moves, note: types.Note): number, number
  local b = bend_in(moves, note)
  if not b then
    return nil
  end
  return b.semis, note.length > EPS and util.clamp(1 - b.ramp / note.length, 0, 1) or 0
end

M.controls_of = controls_of
M.all_controls = all_controls
M.moves_of = moves_of
M.owners_of = owners_of

--- The note of a clip edited in the roll that `fits(start, finish)` on a
--- pitch, in project beats, and its part. Notes the pencil holds are left out.
local function find(pitch: integer, fits: function(start: number, finish: number): boolean): types.Note, Portion
  local held = taken()
  for _, portion in ipairs(clips().portions()) do
    local notes = portion.clip:notes({low = pitch, high = pitch})
    for _, n in ipairs(notes) do
      local start = n.start + portion.start
      if not held[key_of(portion.id, n.id)] and fits(start, start + n.length) then
        return n, portion
      end
    end
  end
end

--- Where the soonest note of `pitch` after `start` begins, in project beats,
--- or infinity. The notes the pencil holds are left out.
local function next_start(pitch: integer, start: number): number
  local held, soonest = taken(), math.huge
  for _, portion in ipairs(clips().portions()) do
    local notes = portion.clip:notes({low = pitch, high = pitch})
    for _, n in ipairs(notes) do
      local at = n.start + portion.start
      if not held[key_of(portion.id, n.id)] and at > start + EPS then
        soonest = math.min(soonest, at)
      end
    end
  end
  return soonest
end

--- A new note at `start` (project beats) on `pitch`: `steps` times the
--- roll's note length, cut at the next note of its pitch. With `steps` nil it
--- has no length, as the caret of step input has.
local function fresh(pitch: integer, start: number, steps?: integer): Drawn
  local length: number = 0
  if steps then
    length = math.min(steps * roll():step_length(), next_start(pitch, start) - start)
  end
  return {pitch = pitch, start = start, length = length, velocity = opt.velocity}
end

--- A clip's note as the pencil holds it, with its bend.
local function took(n: types.Note, portion: Portion): Drawn
  local start = n.start + portion.start
  return {
    pitch = n.pitch,
    start = start,
    length = n.length,
    velocity = n.velocity,
    source = {clip = portion.id, id = n.id, pitch = n.pitch, start = start, length = n.length, velocity = n.velocity},
    bend = bend_in(moves_of(portion.clip), n),
  }
end

--- The pencil at `beat` (project) on `pitch`: on the note there, or a new
--- one. `how` "i" takes the note under it at its start, "a" the note
--- under it or ending at the beat at its end (else a new one a step on),
--- "next" a note that starts at the beat, at its start. A new note is
--- `steps` note lengths of the roll long, or has no length when nil.
local function take(beat: number, pitch: integer, how: string, steps?: integer)
  local n, portion: types.Note, Portion
  if how ~= "next" then
    n, portion = find(pitch, function(s: number, f: number): boolean return s <= beat + EPS and f > beat + EPS end)
  end
  if n then
    session.pen, session.edge = {took(n, portion)}, how == "a" and "end" or "start"
    return
  end
  if how == "next" then
    n, portion = find(pitch, function(s: number): boolean return math.abs(s - beat) < EPS end)
    if n then
      session.pen, session.edge = {took(n, portion)}, "start"
      return
    end
  elseif how == "a" then
    n, portion = find(pitch, function(_: number, f: number): boolean return math.abs(f - beat) < EPS end)
    if n then
      session.pen, session.edge = {took(n, portion)}, "end"
      return
    end
  end
  if how == "a" then
    beat = timegrid.beat(motion.grid(1, 1, timegrid.tick(beat), roll():time_grid()))
  end
  session.pen, session.edge = {fresh(pitch, beat, steps)}, "end"
end

--- A note as the pencil holds it, apart from the note: the same values.
local function clone(d: Drawn): Drawn
  return {
    pitch = d.pitch,
    start = d.start,
    length = d.length,
    velocity = d.velocity,
    source = d.source,
    bend = d.bend and {semis = d.bend.semis, ramp = d.bend.ramp},
    bent = d.bent,
    fields = d.fields,
  }
end

--- A note of the roll (`paw.roll_clips.notes`) as the pencil holds it, or
--- nil when its clip is not edited.
local function took_roll(n: RollNote): Drawn
  for _, portion in ipairs(clips().portions()) do
    if portion.id == n.clip then
      local note: types.Note = {
        id = n.id, pitch = n.pitch, start = n.start - n.offset, length = n.length, velocity = n.velocity
      }
      return took(note, portion)
    end
  end
end

--- The held note `d` and the notes after it in its voice, `count` in all
--- (`3a`), as `3x` takes them.
local function voice_from(d: Drawn, count: integer): {Drawn}
  local out: {Drawn} = {d}
  local notes = clips().notes()
  local of: RollNote
  for _, n in ipairs(notes) do
    if n.clip == d.source.clip and n.id == d.source.id then
      of = n
    end
  end
  if not of then
    return out
  end
  local after = false
  for _, n in ipairs(note_objects.voice(notes as {note_objects.Note}, of as note_objects.Note)) do
    if after and #out < count then
      out[#out + 1] = took_roll(n as RollNote)
    end
    after = after or n == of as note_objects.Note
  end
  return out
end

--- The notes of the pen as they are now, apart from the pen.
local function pen_now(): {Drawn}
  local out: {Drawn} = {}
  for i, d in ipairs(session.pen) do
    out[i] = clone(d)
  end
  return out
end

--- Grab mode holds the notes of the pen as they are now.
local function hold()
  session.grab = {held = pen_now(), keys = {}}
end

--- Grab mode keeps the pen as it is before a key changes it, for `<BS>`.
local function remember()
  local grab = session.grab
  if grab then
    grab.keys[#grab.keys + 1] = {pen = pen_now(), edge = session.edge}
  end
end

--- Where the cursor goes: the edge of the note being drawn.
local function edge_beat(): number
  local d = session.pen[1]
  return session.edge == "start" and d.start or finish_of(d)
end

--- The cursor goes to the edge of the note being drawn. It may go past the
--- end of the clip, which grows when the note is written.
local function place()
  local r = roll()
  if not origin() then
    return
  end
  r.pitch = session.pen[1].pitch
  r.tick = timegrid.tick(edge_beat())
  r.want = r.tick
  changed()
end

--- Take up what is at the cursor, if something else moved it (a click, a
--- suggestion accepted): the pencil starts afresh there.
local function sync()
  if not session or not origin() then
    return
  end
  local r = roll()
  if r.pitch == session.pen[1].pitch and r.tick == timegrid.tick(edge_beat()) then
    return
  end
  if session.grab then
    r.pitch, r.tick = session.pen[1].pitch, timegrid.tick(edge_beat())
    r.want = r.tick
  else
    take(timegrid.beat(r.tick), r.pitch, "i")
  end
end

--- Start drawing at the cursor. `how` as `take` has it: "i" or "a"; or
--- "step", step input with a caret (a pen with no length) at the cursor.
--- `count` is the length of a new note in steps; nil gives it no length.
--- On a note, grab mode holds it and the next `count - 1` notes of its
--- voice. The notes of `M.grab_next` come first.
function M.start(how?: string, count?: integer)
  if not origin() then
    return
  end
  local r = roll()
  local at = timegrid.beat(r.tick)
  session = {notes = {}, pen = {}, edge = "end", removed = {}, undo = api.undo_current()}
  local held = held_next
  held_next = nil
  if how == "step" then
    session.pen, session.step = {fresh(r.pitch, at)}, true
  elseif held then
    for _, n in ipairs(held) do
      session.pen[#session.pen + 1] = took_roll(n)
    end
    session.edge = held_edge
  else
    take(at, r.pitch, how or "i", count)
    if session.pen[1].source and (count or 1) > 1 then
      session.pen = voice_from(session.pen[1], count)
    end
  end
  if #session.pen == 0 then
    session = nil
    return
  end
  if session.pen[1].source then
    hold()
    local n = #session.pen
    paw.notify(
      n == 1 and ("holding the " .. session.edge .. " of " .. music.name(session.pen[1].pitch))
        or string.format("holding the %ss of %d notes", session.edge, n)
    )
  end
  local d = session.pen[1]
  session.first = {pitch = d.pitch, start = d.start, length = 0, velocity = d.velocity}
  place()
end

--- The next insert mode takes up the note under the cursor at its end, or
--- starts a step on (`a`).
function M.append()
  how_next = "a"
end

--- The next insert mode draws a new note of `count` steps (`i` is 1, `4i` is 4).
function M.length_next(count?: integer)
  count_next = count
end

--- The next insert mode is grab mode on `notes` (as `paw.roll_clips.notes`
--- gives them, the first one under the cursor) at `edge`: visual `I` `A`.
function M.grab_next(notes: {RollNote}, edge: Edge)
  held_next, held_edge = notes, edge
end

--- True in grab mode: the pencil holds notes of the clips.
function M.grabbing(): boolean
  return M.active() and session.grab ~= nil
end

--- The count typed so far, taken: 1 when there is none.
--- The largest count of a pencil key. A larger count is cut to it, and
--- paw says so.
local MOST_COUNT = 256

local function take_count(): integer
  local n = session.count or 1
  session.count = nil
  if n > MOST_COUNT then
    paw.notify(string.format("a count of the pencil is at most %d: %d is cut to %d", MOST_COUNT, n, MOST_COUNT), "warn")
    return MOST_COUNT
  end
  return n
end

--- True if a count was typed for the key that takes it now.
local function counted(): boolean
  local given = session.count ~= nil
  return given
end

--- Ends the note value typed after `=` (`length_key`): false when the
--- keys made no value, and the key that ends it then does nothing.
local end_reading: function(): boolean

--- What every key of the pencil does first: the cursor's note, the count;
--- the length typed after `=` and a pitch named by `r` end here. False
--- when the key does nothing.
local function begin(): boolean
  if not session then
    return false
  end
  sync()
  local valued = end_reading()
  session.named, session.suggest = nil, nil
  return valued
end

--- A strum's notes end together, where the one that starts first ends.
local function align()
  if not session.strum then
    return
  end
  local first = session.pen[1]
  for _, d in ipairs(session.pen) do
    if d.start < first.start then
      first = d
    end
  end
  local finish = first.start + first.length
  for _, d in ipairs(session.pen) do
    d.length = math.max(0, finish - d.start)
  end
end

--- What the drawing edits after its first edit joins that step: the
--- marks of the song (asked on a prompt, outside insert mode's keys) and
--- the notes written at the end.
local function join()
  if session.undo and api.undo_current() ~= session.undo then
    api.undo_join(api.undo_current())
  end
end

--- Where the notes of the clips that the pencil does not hold are, read
--- once for one key, so that a key on many held notes reads each pitch
--- once: by pitch, `{start, finish}` in project beats, by start. Only the
--- notes that sound from `from` to `to` (project beats) count, or all when
--- they are nil: a key that moves notes by a known amount reads no more.
local record Spans
  from: number
  to: number
  held: {integer: {integer: boolean}}
  pitches: {integer: {{number}}}
end

--- The spans of one key: the notes that sound from `from` to `to`, or all.
local function spans_near(from?: number, to?: number): Spans
  local held: {integer: {integer: boolean}} = {}
  local function hold_source(s: Source)
    held[s.clip] = held[s.clip] or {}
    held[s.clip][s.id] = true
  end
  for _, list in ipairs({session.notes, session.pen}) do
    for _, d in ipairs(list) do
      if d.source then
        hold_source(d.source)
      end
    end
  end
  for _, s in ipairs(session.removed) do
    hold_source(s)
  end
  return {from = from, to = to, held = held, pitches = {}}
end

local function spans_of(pitch: integer, spans: Spans): {{number}}
  local list = spans.pitches[pitch]
  if list then
    return list
  end
  list = {}
  for _, portion in ipairs(clips().portions()) do
    local held = spans.held[portion.id] or {}
    local notes = portion.clip:notes(
      {
        low = pitch,
        high = pitch,
        from = spans.from and spans.from - portion.start,
        to = spans.to and spans.to - portion.start,
      }
    )
    for _, n in ipairs(notes) do
      if not held[n.id] then
        list[#list + 1] = {n.start + portion.start, n.start + portion.start + n.length}
      end
    end
  end
  table.sort(list, function(a: {number}, b: {number}): boolean return a[1] < b[1] end)
  spans.pitches[pitch] = list
  return list
end

--- The place in `list` (sorted by start) of the first span that starts
--- after `beat`, or one past the last.
local function first_after(list: {{number}}, beat: number): integer
  local lo, hi = 1, #list + 1
  while lo < hi do
    local mid = (lo + hi) // 2
    if list[mid][1] > beat + EPS then
      hi = mid
    else
      lo = mid + 1
    end
  end
  return lo
end

--- The notes on `pitch` around a note, in project beats: where the one
--- before it ends and where the one after it starts. The notes the pencil
--- holds count where it holds them. `spans` keeps what one key read.
local function room(d: Drawn, spans?: Spans): number, number
  local before, after = -math.huge, math.huge
  local function see(s: number, f: number)
    if s < d.start - EPS then
      before = math.max(before, f)
    end
    if s > d.start + EPS then
      after = math.min(after, s)
    end
  end
  local near = spans_of(d.pitch, spans or spans_near())
  local next_one = first_after(near, d.start)
  if near[next_one] then
    see(near[next_one][1], near[next_one][2])
  end
  for i = next_one - 1, 1, -1 do
    if near[i][1] < d.start - EPS then
      see(near[i][1], near[i][2])
      break
    end
  end
  for _, list in ipairs({session.notes, session.pen}) do
    for _, o in ipairs(list) do
      if o ~= d and o.pitch == d.pitch and o.length > EPS then
        see(o.start, finish_of(o))
      end
    end
  end
  return before, after
end

--- The spans of a key that moves the notes of the pen by `delta` beats at
--- most: the notes that sound that far from them.
local function near_pen(delta: number): Spans
  local from, to = math.huge, -math.huge
  for _, d in ipairs(session.pen) do
    from, to = math.min(from, d.start), math.max(to, finish_of(d))
  end
  local reach = math.abs(delta) + EPS
  return spans_near(from - reach, to + reach)
end

--- Where the clips edited start, in project beats: no note goes before.
local function lowest(): number
  local lo = clips().span()
  return (origin() or 0) + (lo or 0)
end

--- Say that a note stops at a neighbour of the same pitch. In grab mode
--- the other held notes stop with it.
local function blocked(d: Drawn)
  local others = session.grab and #session.pen > 1 and ", and the held notes stop with it" or ""
  paw.notify(
    music.name(d.pitch)
      .. " stops at the next "
      .. music.name(d.pitch)
      .. ": notes of one pitch do not overlap"
      .. others,
    "warn"
  )
end

--- The least length of a note of the pen: in grab mode a held note keeps
--- one grid step, or its own length when that is shorter. Else none.
local function least(d: Drawn): number
  if not session.grab or not d.source then
    return 0
  end
  return math.min(roll():grid_step(), d.source.length)
end

--- Move the edge of the pen to the tick `to`: at the end, the notes grow
--- or shrink; at the start, they shrink or grow. No note grows over the
--- next note of its pitch, and each note of the pen moves the same.
local function move_edge(to: integer)
  local first = session.pen[1]
  local edge = session.edge == "end" and finish_of(first) or first.start
  local delta = timegrid.beat(to) - edge
  local hit: Drawn
  local short: Drawn
  local spans = near_pen(delta)
  for _, d in ipairs(session.pen) do
    local before, after = room(d, spans)
    if session.edge == "end" then
      if delta > after - finish_of(d) then
        delta, hit = math.max(0, after - finish_of(d)), d
      end
      if delta < least(d) - d.length then
        delta, short = math.min(0, least(d) - d.length), d
      end
    else
      if delta > d.length - least(d) then
        delta, short = math.max(0, d.length - least(d)), d
      end
      local floor = math.max(before, lowest())
      if delta < floor - d.start then
        delta = math.min(0, floor - d.start)
        hit = before > lowest() and d or nil
      end
    end
  end
  for _, d in ipairs(session.pen) do
    if session.edge == "start" then
      d.start = d.start + delta
    end
    d.length = math.max(0, d.length + (session.edge == "end" and delta or -delta))
  end
  if session.edge == "end" then
    align()
  end
  if hit then
    blocked(hit)
  elseif short and session.grab then
    paw.notify(music.name(short.pitch) .. " is as short as the grid lets it be", "warn")
  end
  place()
end

--- Move the edge under the cursor `steps` lines of the grid right, or
--- left with a negative count: at the end, the note grows; at its start,
--- it shrinks. No note grows over the next note of its pitch, and all the
--- notes of the pen move by the same amount.
function M.grow(steps: integer)
  if not begin() then
    return
  end
  remember()
  local first, n = session.pen[1], steps * take_count()
  local edge = session.edge == "end" and finish_of(first) or first.start
  move_edge(motion.edge(timegrid.tick(edge), n > 0 and 1 or -1, math.abs(n), roll():time_grid()))
end

--- Move the edge under the cursor to the tick `to` of the song, where a
--- motion of normal mode (`w`, `B`) or a typed place (`:+1/16`) lands,
--- as far as the notes let it, as `grow` does.
function M.edge_to(to: integer)
  if not begin() then
    return
  end
  session.count = nil
  remember()
  move_edge(to)
end

--- Move the notes being drawn `steps` grid steps later, or earlier: `>` `<`.
--- They keep their distance from the grid.
function M.nudge(steps: integer)
  if not begin() then
    return
  end
  remember()
  local start = timegrid.tick(session.pen[1].start)
  local delta = timegrid.beat(motion.relative(start, steps * take_count(), roll():time_grid()) - start)
  local hit: Drawn
  local spans = near_pen(delta)
  for _, d in ipairs(session.pen) do
    local before, after = room(d, spans)
    if delta > after - finish_of(d) then
      delta, hit = math.max(0, after - finish_of(d)), d
    end
    local floor = math.max(before, lowest())
    if delta < floor - d.start then
      delta = math.min(0, floor - d.start)
      hit = before > lowest() and d or nil
    end
  end
  for _, d in ipairs(session.pen) do
    d.start = d.start + delta
  end
  if hit then
    blocked(hit)
  end
  place()
end

--- Shorten a note that now runs over the next note of its pitch.
local function fit(d: Drawn)
  local _, after = room(d)
  if finish_of(d) > after + EPS then
    d.length = math.max(0, after - d.start)
    blocked(d)
  end
end

--- Hear the note under the cursor.
local function audition()
  local at = origin()
  local portion = at and clips().target(session.pen[1].start - at)
  if portion then
    portion.clip:part():play_note(session.pen[1].pitch, opt.velocity, 180)
  end
end

--- Move the notes being drawn to the pitches `to`, in the order of the
--- pen, and hear the first. A note drawn is cut at a note of its new pitch.
--- In grab mode a held note keeps its length: when one would meet a note
--- at its new pitch, no note moves, and paw names that pitch.
local function repitch(to: {integer})
  if session.grab then
    for i, d in ipairs(session.pen) do
      local start, finish = d.start, finish_of(d)
      if find(to[i], function(s: number, f: number): boolean return s < finish - EPS and f > start + EPS end) then
        return paw.notify(music.name(to[i]) .. " has a note there: nothing moved", "warn")
      end
    end
    remember()
  end
  for i, d in ipairs(session.pen) do
    d.pitch = to[i]
    if not session.grab then
      fit(d)
    end
  end
  place()
  audition()
end

--- Move the last note entered in step input by `semitones` (times the
--- count), and hear it: in a chord, the note added last.
function M.last_pitch(semitones: integer)
  if not begin() then
    return
  end
  local n = take_count()
  session.chord = nil
  local to: {integer} = {}
  for i, d in ipairs(session.pen) do
    to[i] = d.pitch
  end
  to[#to] = util.clamp(to[#to] + semitones * n, 0, 127) as integer
  repitch(to)
end

--- Move the notes being drawn by `semitones` (times the count), and hear
--- the new pitch. `step(pitch, n)`, if given, says where `n` such moves go
--- instead: by steps of a scale, say.
function M.pitch(semitones: integer, step?: function(pitch: integer, n: integer): integer)
  if not begin() then
    return
  end
  local n = take_count()
  session.chord = nil
  local to: {integer} = {}
  for i, d in ipairs(session.pen) do
    to[i] = util.clamp(step and step(d.pitch, n) or d.pitch + semitones * n, 0, 127) as integer
  end
  repitch(to)
end

--- The key signature at the pencil in fifths (`paw.harmony.fifths`): of
--- the key there, else of C major.
local function fifths_here(): integer
  local key = paw.harmony.key(session.pen[1].start, true)
  return key and paw.harmony.fifths(key) or 0
end

--- Set the pitch by its name (`r` then a letter): the nearest of that
--- name in the key (`paw.music.nearest`), the chord with it. `#` and `b`
--- next make it sharp or flat.
function M.name(letter: string)
  if not begin() then
    return
  end
  session.count = nil
  if not (letter or ""):match("^[a-gA-G]$") then
    return paw.notify("r takes a note's name: c d e f g a b", "warn")
  end
  local root = session.pen[1].pitch
  local delta = music.nearest(letter, root, fifths_here()) - root
  local to: {integer} = {}
  for i, d in ipairs(session.pen) do
    to[i] = util.clamp(d.pitch + delta, 0, 127) as integer
  end
  repitch(to)
  session.named = true
end

--- `#` or `b` right after `r` and a name: a semitone up or down.
function M.accidental(semitones: integer): boolean
  if not session or not session.named then
    return false
  end
  M.pitch(semitones)
  return true
end

--- Bend the notes being drawn by `dir` steps of `bend_step` semitones
--- (times the count): their own pitch bend rises (or falls) to that at
--- their end, from half of each.
function M.bend(dir: integer)
  if not begin() then
    return
  end
  remember()
  local n = take_count()
  for _, d in ipairs(session.pen) do
    local b = d.bend or {semis = 0}
    b.semis = util.clamp(b.semis + dir * n * bend_step:get(), -BEND_RANGE, BEND_RANGE)
    b.ramp = nil
    d.bend, d.bent = b, true
  end
  changed()
end

--- Go to the other edge of the note (`o`), or to `edge`.
function M.edge(edge?: Edge)
  if not begin() then
    return
  end
  session.count = nil
  remember()
  session.edge = edge or (session.edge == "start" and "end" or "start")
  place()
end

--- The velocity of the notes being drawn and of the next, by `dir` tens.
--- Grab mode leaves the velocity of the next notes as it is.
function M.velocity(dir: integer)
  if not begin() then
    return
  end
  remember()
  local n = take_count()
  if not session.grab then
    opt.velocity = util.clamp(opt.velocity + 10 * dir * n, 1, 127) as integer
  end
  for _, d in ipairs(session.pen) do
    d.velocity = util.clamp(d.velocity + 10 * dir * n, 1, 127) as integer
  end
  changed()
end

--- Keep the notes being drawn among those to write, replacing new ones
--- kept before at the same pitch and start. One of no length is kept only
--- when it was a clip's note: it goes, then.
local function put()
  for _, d in ipairs(session.pen) do
    if d.length > EPS or d.source then
      for i = #session.notes, 1, -1 do
        local n = session.notes[i]
        if not n.source and not d.source and n.pitch == d.pitch and math.abs(n.start - d.start) < EPS then
          table.remove(session.notes, i)
        end
      end
      if d.length <= EPS then
        session.removed[#session.removed + 1] = d.source
      else
        session.notes[#session.notes + 1] = d
      end
    end
  end
end

--- A new note with the values of `d`: no note of a clip, and its bend
--- is written.
local function copy(d: Drawn): Drawn
  local c = clone(d)
  c.source, c.bent = nil, d.bend ~= nil
  return c
end

--- A key that draws, in grab mode: the held notes are kept, and the pencil
--- draws on after the held note that ends last, in INSERT. `how` "note"
--- starts a new note there, "caret" a caret (step input), and "keep"
--- leaves the held notes in the pen for the key to keep.
local function draw_on(how: string)
  if not session.grab then
    return
  end
  session.grab = nil
  local last = 1
  for i, d in ipairs(session.pen) do
    if finish_of(d) > finish_of(session.pen[last]) + EPS then
      last = i
    end
  end
  local lead = table.remove(session.pen, last)
  table.insert(session.pen, 1, lead)
  session.edge = "end"
  if how ~= "keep" then
    put()
    session.last = session.pen
    session.pen = {fresh(lead.pitch, finish_of(lead), how == "note" and 1 or nil)}
  end
end

--- Keep the notes and go on. "legato" starts the next note at the end
--- (count notes, one after the other), "rest" a step (the note length, or
--- count steps) after it. A note of the clip that starts there is taken
--- up, and a new note has one note length (none in step input). "chord"
--- draws another note at the same start and as long (`chord`'s count
--- stacks).
function M.next(how: string)
  if session and session.suggest and how == "legato" then
    session.suggest = nil
    paw.notify("taken")
    return place()
  end
  if not begin() then
    return
  end
  draw_on("keep")
  local n = take_count()
  local d = session.pen[1]
  put()
  session.last = session.pen
  if how == "chord" then
    session.pen = {copy(d)}
    session.pen[1].bend, session.pen[1].bent = nil, nil
    return place()
  end
  local steps = not session.step and 1 or nil
  if how == "rest" then
    take(finish_of(d) + n * roll():step_length(), d.pitch, "next", steps)
    return place()
  end
  take(finish_of(d), d.pitch, "next", steps)
  for _ = 2, steps and n or 1 do
    put()
    session.last = session.pen
    local pen = session.pen[1]
    take(finish_of(pen), pen.pitch, "next", steps)
  end
  place()
end

--- Keep the notes being drawn and draw them again where they end (`.`),
--- count times.
function M.again()
  if not begin() then
    return
  end
  draw_on("keep")
  local n = take_count()
  local shape = session.pen
  if shape[1].length <= EPS and session.last then
    shape = session.last
  end
  if shape[1].length <= EPS then
    return paw.notify("nothing to draw again yet", "warn")
  end
  for _ = 1, n do
    put()
    local from = finish_of(session.pen[1])
    local list: {Drawn} = {}
    for i, d in ipairs(shape) do
      list[i] = copy(d)
      list[i].start = from + (d.start - shape[1].start)
    end
    session.pen = list
  end
  session.edge = "end"
  place()
end

--- Make the notes being drawn these pitches, the first under the cursor:
--- a chord at the same start and as long.
function M.chord(pitches: {integer}, name?: string)
  if not begin() then
    return
  end
  draw_on("note")
  session.count = nil
  session.chord = name
  session.strum = nil
  local d = session.pen[1]
  local list: {Drawn} = {d}
  for i = 2, #pitches do
    list[i] = {
      pitch = util.clamp(pitches[i], 0, 127) as integer, start = d.start, length = d.length, velocity = d.velocity
    }
  end
  d.pitch = util.clamp(pitches[1], 0, 127) as integer
  session.pen = list
  for _, n in ipairs(list) do
    fit(n)
  end
  place()
end

--- The key the pencil's chords are in: `paw.harmony.key` at the pencil
--- (a key change of `mk`, else the project's, else the one read); C major,
--- said, when no key is written anywhere.
local function key_here(): HarmonyModule.Key
  local beat = session.pen[1].start
  if not paw.harmony.marked_key(beat) and not paw.harmony.project_key() then
    paw.notify("no key set: the chords are those of C major (:key sets one, mk a change)")
    return paw.harmony.parse_key("C major")
  end
  return paw.harmony.key(beat)
end

local KEY_NAMES: {string} = {}
for _, root in ipairs({"C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"}) do
  KEY_NAMES[#KEY_NAMES + 1] = root .. " major"
  KEY_NAMES[#KEY_NAMES + 1] = root .. " minor"
end

--- What a mark asks, its prompt, and what it does with the answer at the
--- pencil's beat: true when done, or false and why not.
local record MarkKind
  prompt: string
  text: function(beat: number): string
  complete: {string}
  put: function(beat: number, text: string): boolean, string
end

local MARKS: {string: MarkKind} = {
  k = {
    prompt = "Key from here: ",
    complete = KEY_NAMES,
    text = function(_: number): string return "" end,
    put = function(beat: number, text: string): boolean, string
      local ok, key = pcall(paw.harmony.parse_key, text) as (boolean, HarmonyModule.Key)
      if not ok then
        return false, "not a key: " .. text
      end
      if beat <= EPS and not paw.harmony.project_key() then
        paw.harmony.set_key(key)
      else
        paw.harmony.set_key(key, beat)
      end
      return true
    end,
  },
  t = {
    prompt = "Tempo from here (96, or 96~ to ramp to the next): ",
    text = function(beat: number): string return string.format("%g", paw.time.tempo_at(beat)) end,
    put = function(beat: number, text: string): boolean, string
      local bpm, ramp = text:match("^%s*([%d%.]+)%s*(~?)%s*$")
      local n = tonumber(bpm)
      if not n or n < 1 or n > 960 then
        return false, "a tempo is 1 to 960 BPM"
      end
      paw.tempolane.add(beat, n)
      paw.tempolane.ramp(beat, ramp == "~")
      return true
    end,
  },
  s = {
    prompt = "Time signature from this bar: ",
    text = function(beat: number): string local num, den = paw.time.signature_at(beat); return num .. "/" .. den end,
    put = function(beat: number, text: string): boolean, string
      local num, den = text:match("^%s*(%d+)%s*/%s*(%d+)%s*$")
      local a, b = math.tointeger(tonumber(num)), math.tointeger(tonumber(den))
      if not a or not b or a < 1 or b < 1 then
        return false, "a time signature is like 6/8"
      end
      local bar = paw.time.bar_of(beat)
      if not paw.tempo.is_bar_line(beat) then
        bar = bar + 1
      end
      paw.tempolane.signature_set(paw.time.bar_start(bar), a, b)
      return true
    end,
  },
  r = {
    prompt = "Region from here to the end of the note (a name, or none): ",
    text = function(_: number): string return "" end,
    put = function(beat: number, text: string): boolean, string
      local d = session and session.pen[1]
      local length = d and d.length > 1e-9 and (d.start + d.length - beat)
        or paw.time.bar_start(paw.time.bar_of(beat) + 1) - beat
      local from = paw.time.song_beat(beat)
      paw.regions.add(from, paw.time.song_beat(beat + length) - from, text)
      return true
    end,
  },
  ["'"] = {
    prompt = "Mark here: ",
    text = function(_: number): string return "Mark " .. (#paw.marks.list() + 1) end,
    put = function(beat: number, text: string): boolean, string
      paw.marks.set(beat, {name = text ~= "" and text or false})
      return true
    end,
  },
}

-- The controllers `e` names: modulation, expression, breath, the sustain pedal.
local EXPRESSIONS: {string: integer} = {m = 1, e = 11, b = 2, s = 64}

--- Put the value of a controller at the pencil's start in its clip, as one
--- edit of the insert's undo step: a point of `number` at `value` (0 to 127).
local function put_control(number: integer, value: integer)
  local at = origin()
  if not at then
    return
  end
  local d = session.pen[1]
  local portion = clips().target(d.start - at)
  if not portion then
    return
  end
  local start = d.start - portion.start
  local list: {types.Control} = {}
  for _, c in ipairs(controls_of(portion.clip)) do
    if not (c.type == "cc" and c.number == number and not c.key and math.abs(c.start - start) < EPS) then
      list[#list + 1] = c
    end
  end
  list[#list + 1] = {start = start, type = "cc", number = number, value = util.clamp(value, 0, 127) / 127}
  table.sort(list, function(a: types.Control, b: types.Control): boolean return a.start < b.start end)
  join()
  portion.clip:set_controls(list as {objects.ControlInput})
  paw.notify(string.format("CC %d at %d from %s", number, value, music.name(d.pitch)))
  changed()
end

--- A point of expression at the pencil (`e` then what): `em` the
--- modulation wheel, `ee` expression, `eb` breath, `es` the sustain pedal,
--- `e` and a number any controller. A count first is the value (`100em`);
--- else paw asks it.
function M.expression(what: string)
  if not begin() then
    return
  end
  local given = counted()
  local value = take_count()
  local number = EXPRESSIONS[what or ""]
  local function ask(n: integer)
    if given then
      return put_control(n, value)
    end
    paw.ui.input(
      {prompt = string.format("CC %d value (0 to 127): ", n), mode = "i"},
      function(text: string)
        local v = math.tointeger(tonumber(text))
        if not v or v < 0 or v > 127 then
          return paw.notify("a value is 0 to 127", "warn")
        end
        if session then
          put_control(n, v)
        end
      end
    )
  end
  if number then
    return ask(number)
  end
  if what and what:match("^%d$") then
    paw.ui.input(
      {prompt = "Controller number: ", text = what, mode = "i"},
      function(text: string)
        local n = math.tointeger(tonumber(text))
        if not n or n < 0 or n > 127 then
          return paw.notify("a controller is 0 to 127", "warn")
        end
        if session then
          ask(n)
        end
      end
    )
    return
  end
  paw.notify("e then m modulation, e expression, b breath, s sustain, or a controller's number", "warn")
end

--- Put a mark of the song at the pencil's start (`m` then its kind): `k`
--- a key change, `t` a tempo, `s` a time signature from the bar, `'` a
--- marker. Each asks its value, and is in the insert's undo step.
function M.mark(kind: string)
  if not begin() then
    return
  end
  session.count = nil
  local spec = MARKS[kind]
  if not spec then
    return paw.notify("m then k a key, t a tempo, s a time signature, r a region, ' a marker", "warn")
  end
  local beat = session.pen[1].start
  local complete: function(string): {string | CommandsModule.Entry}
  if spec.complete then
    complete = function(typed: string): {string | CommandsModule.Entry}
      local out: {string | CommandsModule.Entry} = {}
      for _, k in ipairs(spec.complete) do
        if k:lower():find(typed:lower(), 1, true) == 1 then
          out[#out + 1] = k
        end
      end
      return out
    end
  end
  paw.ui.input(
    {prompt = spec.prompt, text = spec.text(beat), mode = "i", complete = complete},
    function(text: string)
      if session then
        join()
      end
      local ok, why = spec.put(beat, text)
      if not ok then
        return paw.notify(why, "warn")
      end
      paw.notify(string.format("from beat %g: %s", beat + 1, text))
    end
  )
end

--- What a strum's picker reads at the end of what is typed: the words `up`,
--- `down` or `updown` and `@N`, the gap in 64ths. Gives the rest of the text,
--- the way (nil when none) and the gap in beats (nil when none).
local function strum_words(query: string): string, string, number
  local way: string
  local gap: number
  local text = query
  while true do
    local rest, word = text:match("^(.-)%s*(%S+)$")
    if not word then
      break
    end
    local n = word:match("^@(%d+%.?%d*)$")
    if word == "up" or word == "down" or word == "updown" then
      way = way or word
    elseif n then
      gap = gap or tonumber(n) / 16
    else
      break
    end
    text = rest
  end
  return text, way, gap
end

--- The order of a strum's notes, as indexes of the notes from the lowest
--- up: "up", "down", or "updown", which rises through the first, third,
--- fifth note and so on and falls through the others.
local function strum_order(count: integer, way: string): {integer}
  local out: {integer} = {}
  if way == "down" then
    for i = count, 1, -1 do
      out[#out + 1] = i
    end
  elseif way == "updown" then
    for i = 1, count, 2 do
      out[#out + 1] = i
    end
    for i = count - (count % 2 == 0 and 0 or 1), 1, -2 do
      out[#out + 1] = i
    end
  else
    for i = 1, count do
      out[i] = i
    end
  end
  return out
end

--- Choose a chord to draw at the pencil (`c`): the diatonic chord on the
--- pencil's pitch first (`4c` its seventh, `5c` its ninth), the others of
--- the key, then common chords on the pitch. Typing searches them; a
--- symbol typed (`V7/V`, `F#m9/C#`, `C4maj7`) is drawn as typed. The
--- chord takes the note's place, its start and length, and the keys shape
--- it as one note until Enter or Escape.
function M.pick_chord(strum?: boolean)
  if not begin() then
    return
  end
  if one_voice() then
    return paw.notify("the singer of the clip sings one note at a time: no chord", "warn")
  end
  draw_on("note")
  local given = counted()
  local n = take_count()
  -- `C` takes a count as the 64ths between the notes of its strum.
  local lag = strum and (given and n / 16 or strum_step:get()) or 0
  if strum then
    n = 3
  end
  local key = key_here()
  local root = session.pen[1].pitch
  local items: {ChordsModule.Voiced} = {}
  items[1] = paw.chords.diatonic(root, n >= 3 and n or 3, key)
  for _, v in ipairs(paw.chords.offer(key, root)) do
    items[#items + 1] = v
  end
  local function draw(v: ChordsModule.Voiced, way?: string, gap?: number)
    M.chord(v.pitches, v.name ~= "diatonic" and v.name or nil)
    if not session then
      return
    end
    if v.name == "diatonic" then
      session.chord = nil
    end
    if strum then
      -- Each note a lag after the one before, in the order of the way.
      local low: {Drawn} = {}
      for i, d in ipairs(session.pen) do
        low[i] = d
      end
      table.sort(low, function(a: Drawn, b: Drawn): boolean return a.pitch < b.pitch end)
      local base = session.pen[1].start
      for k, i in ipairs(strum_order(#low, way or strum_dir:get())) do
        low[i].start = base + (k - 1) * (gap or lag)
      end
      session.strum = true
      align()
      place()
    end
  end
  local function line(v: ChordsModule.Voiced): string
    return string.format("%-10s %-8s %s", v.symbol, v.roman or "", table.concat(paw.chords.spell(v), " "))
  end
  paw.pick(
    {
      title = strum and "Strum" or "Chord",
      prompt = strum and "strum (a symbol, up down updown, @64ths) > " or "chord (a symbol, or search) > ",
      items = items,
      format = line,
      search = function(v: ChordsModule.Voiced): string
        return v.symbol .. " " .. (v.name or "") .. " " .. (v.roman or "")
      end,
      -- A strum reads its way and its gap at the end of the text typed.
      rank = strum
        and function(v: ChordsModule.Voiced, query: string, _: string): number
          return (
            require("paw.pick").match(strum_words(query), v.symbol .. " " .. (v.name or "") .. " " .. (v.roman or ""))
          )
        end or nil,
      on_choose = function(v: ChordsModule.Voiced) draw(v) end,
      choose = "draw it",
      actions = {
        -- A symbol typed is drawn as typed; else the line chosen.
        ["<CR>"] = {
          desc = "draw it",
          fn = function(v: ChordsModule.Voiced, typed_query: string)
            local query, way, gap = typed_query, nil as string, nil as number
            if strum then
              query, way, gap = strum_words(typed_query)
            end
            local typed = query ~= "" and paw.chords.parse(query, key, root)
            if typed then
              return draw(typed, way, gap)
            end
            if v then
              return draw(v, way, gap)
            end
            local _, why = paw.chords.parse(query, key, root)
            paw.notify(why or "no chord", "warn")
          end,
        },
      },
    }
  )
end

--- Tie the note being drawn to the next note (`~`): its end goes to where
--- the next note of the clips, or the next note kept, starts.
function M.tie()
  if not begin() then
    return
  end
  remember()
  session.count = nil
  local finish = finish_of(session.pen[1])
  for _, d in ipairs(session.pen) do
    finish = math.max(finish, finish_of(d))
  end
  local best = math.huge
  local held = taken()
  for _, portion in ipairs(clips().portions()) do
    local all = portion.clip:notes()
    for _, n in ipairs(all) do
      local start = n.start + portion.start
      if start > finish + EPS and start < best and not held[key_of(portion.id, n.id)] then
        best = start
      end
    end
  end
  for _, n in ipairs(session.notes) do
    if n.start > finish + EPS and n.start < best then
      best = n.start
    end
  end
  if best == math.huge then
    return paw.notify("no later note to tie to", "warn")
  end
  for _, d in ipairs(session.pen) do
    d.length = best - d.start
  end
  session.edge = "end"
  place()
  paw.notify(string.format("tied to the next note, %s on", util.amount(best - finish, "beat")))
end

--- Put the notes of a register at the pencil (`<C-r>` and its name), count
--- times one after another, as `p` pastes them. The pencil goes on where the
--- last one ends. A stretch of time keeps its pitches, and the rest go with
--- their top at the pitch of the pencil. Notes always start from the pencil.
function M.put_register(name: string)
  if not begin() then
    return
  end
  draw_on("keep")
  local value = paw.keymap.getreg(name) as {string: any}
  local notes = value and value.kind == "notes" and value.notes as {types.Note}
  if not notes then
    return paw.notify(
      value and ("register " .. name .. " holds " .. tostring(value.kind) .. ", not notes")
        or "register " .. name .. " is empty",
      "warn"
    )
  end
  local n = take_count()
  local shape = value.shape as string
  local top = value.top as number
  local length = value.length as number
  -- Whole pitches have no stretch of their own: they count from their first note.
  local from: number = 0
  if shape == "line" then
    from, length = math.huge, 0
    for _, note in ipairs(notes) do
      from = math.min(from, note.start)
    end
    for _, note in ipairs(notes) do
      length = math.max(length, note.start + note.length - from)
    end
  end
  put()
  local d = session.pen[1]
  local at, pitch = edge_beat(), d.pitch
  local list: {Drawn} = {}
  for _ = 1, n do
    for _, note in ipairs(notes) do
      local p = shape == "char" and note.pitch or note.pitch + pitch - top
      local start = at + note.start - from
      if p >= 0 and p <= 127 and note.length > EPS then
        list[#list + 1] = {pitch = p as integer, start = start, length = note.length, velocity = note.velocity}
      end
    end
    at = at + length
  end
  if #list == 0 then
    return paw.notify("nothing to put", "warn")
  end
  session.pen = list
  session.strum, session.chord = nil, nil
  put()
  session.last = session.pen
  take(at, pitch, "next")
  session.edge = "end"
  place()
  paw.notify(string.format("put %d note%s from register %s", #list, #list == 1 and "" or "s", name))
end

--- Choose a snippet to expand at the pencil (`<Tab>`), count times.
function M.snippet()
  if not begin() then
    return
  end
  draw_on("note")
  paw.snippet.pick({count = take_count()})
end

--- Pitches in words: "C4 E4 G4".
local function pitches_text_of(list: {Drawn}): string
  local names: {string} = {}
  for i, d in ipairs(list) do
    names[i] = music.name(d.pitch)
  end
  return table.concat(names, " ")
end

--- The part the pencil draws for: the active clip's.
local function part_here(): integer
  local clip = roll():clip()
  return clip and api.clip_get(clip.id).part
end

-- Suggestions -----------------------------------------------------------------

-- The degrees (0 the tonic) a chord on each degree goes to most, first.
local NEXT_DEGREE: {{integer}} = {
  {3, 4, 5, 1, 2},
  {4, 6, 0},
  {5, 3, 1},
  {4, 0, 1},
  {0, 5, 3},
  {3, 1, 4},
  {0, 2},
}

--- What may come next at the pencil: after a chord, chords of the key that
--- often follow it (the chord kept last, or the one paw.harmony reads
--- before the pencil); after a note, notes of the key near it.
local function candidates(): {{integer}}, {string}
  local key = key_here()
  local pen = session.pen[1]
  local list: {{integer}} = {}
  local names: {string} = {}
  local last = session.last
  local before: {integer}
  if last and #last > 0 then
    before = {}
    for i, d in ipairs(last) do
      before[i] = d.pitch
    end
  end
  local chordal = (before and #before > 1) or #session.pen > 1
  if not before then
    local c = paw.harmony.at(pen.start - 1e-6)
    if c then
      chordal = true
    end
    before = {c and (pen.pitch + ((c.root - pen.pitch) % 12)) or pen.pitch}
  end
  local low = before[1]
  for _, p in ipairs(before) do
    low = math.min(low, p)
  end
  local degree = paw.harmony.degree(key, low) % #key.steps
  if chordal then
    local romans = {"I", "II", "III", "IV", "V", "VI", "VII"}
    for _, step in ipairs(NEXT_DEGREE[degree + 1] or {0}) do
      local root = paw.harmony.degree_pitch(key, step)
      root = root + 12 * math.floor((pen.pitch - root + 6) / 12)
      local pitches = paw.chords.stack(root, 3, key)
      list[#list + 1] = pitches
      local minor = (pitches[2] - pitches[1]) % 12 == 3
      local roman = minor and romans[step + 1]:lower() or romans[step + 1]
      if (pitches[3] - pitches[1]) % 12 == 6 then
        roman = roman .. "o"
      end
      local notes: {string} = {}
      for i, q in ipairs(pitches) do
        notes[i] = music.name(q)
      end
      names[#names + 1] = roman .. " " .. table.concat(notes, " ")
    end
  else
    for _, step in ipairs({1, -1, 2, -2, 0, 4, -3}) do
      local p = paw.harmony.step(key, before[1], step)
      list[#list + 1] = {p}
      names[#names + 1] = music.name(p)
    end
  end
  return list, names
end

--- Show the next (`dir` 1, `<C-n>`) or the previous (-1, `<C-p>`)
--- suggestion in place of the notes being drawn. Any key that edits takes
--- it; `<C-e>` puts back what was there.
function M.suggest(dir: integer)
  if not session then
    return
  end
  sync()
  draw_on("note")
  local s = session.suggest
  if not s then
    local list, names = candidates()
    if #list == 0 then
      return paw.notify("nothing to suggest here", "warn")
    end
    local before: {integer} = {}
    for i, d in ipairs(session.pen) do
      before[i] = d.pitch
    end
    s = {list = list, names = names, at = dir > 0 and 0 or #list + 1, before = before}
  end
  s.at = (s.at + dir - 1) % #s.list + 1
  local pitches = s.list[s.at]
  M.chord(pitches)
  session.suggest = s
  paw.notify(string.format("%d/%d %s · <CR> takes it, <C-e> puts back", s.at, #s.list, s.names[s.at]))
  audition()
end

--- Put back the notes that were there before the suggestions (`<C-e>`).
function M.unsuggest(): boolean
  if not session or not session.suggest then
    return false
  end
  local before = session.suggest.before
  M.chord(before)
  session.suggest = nil
  return true
end

--- The notes being drawn now, as `{ pitch, start, length, velocity }` in
--- project beats, the one under the cursor first. An extension's key
--- changes them in place, then calls `paw.roll_draw.shown()`.
function M.pen(): {Drawn}
  if not begin() then
    return {}
  end
  return session.pen
end

--- Show what an extension's key changed in the notes being drawn.
function M.shown()
  if session then
    place()
  end
end

--- Erase the notes being drawn (`x`): a clip's note goes when insert mode
--- writes; the pencil stays, with nothing long, and draws (INSERT).
function M.erase()
  if not begin() then
    return
  end
  session.count, session.grab = nil, nil
  local d = session.pen[1]
  for _, p in ipairs(session.pen) do
    if p.source then
      session.removed[#session.removed + 1] = p.source
    end
  end
  session.pen, session.edge = {fresh(d.pitch, d.start)}, "end"
  place()
end

--- The notes kept last that start together (a note, or a chord), taken
--- out of those kept; nil when none is kept.
local function pop_group(): {Drawn}
  local last = session.notes[#session.notes]
  if not last then
    return nil
  end
  local group: {Drawn} = {}
  while #session.notes > 0 and math.abs(session.notes[#session.notes].start - last.start) < EPS do
    local d = table.remove(session.notes)
    d.pending = nil
    table.insert(group, 1, d)
  end
  return group
end

--- `<BS>` in step input: the pen (what was entered last) goes, and what
--- was entered before it is the pen again. After a rest, the caret goes
--- back a step.
local function step_back()
  local d = session.pen[1]
  if d.length > EPS and not d.source then
    session.pen = pop_group() or {fresh(d.pitch, d.start)}
  else
    local last = session.notes[#session.notes]
    local floor = last and finish_of(last) or session.first.start
    if d.start > floor + EPS then
      session.pen = {fresh(d.pitch, math.max(floor, d.start - roll():step_length()))}
    else
      session.pen = pop_group() or session.pen
    end
  end
  session.edge = "end"
  place()
end

--- Grab mode: the pen as it was before the last key that changed it.
local function grab_back()
  local before = table.remove(session.grab.keys)
  if not before then
    return paw.notify("nothing to take back: the held notes are as they were")
  end
  session.pen, session.edge = before.pen, before.edge
  place()
end

--- Take back the last note kept: it is the one being drawn again. In grab
--- mode, take back the last key.
function M.back()
  if not begin() then
    return
  end
  session.count = nil
  if session.grab then
    return grab_back()
  end
  if session.step then
    return step_back()
  end
  local last = table.remove(session.notes)
  if not last then
    return
  end
  last.pending = nil
  session.pen, session.edge = {last}, "end"
  place()
end

--- Take back all that this insert drew (`Ctrl-u`): the pencil is where it
--- began. In grab mode, the held notes are as they were, and stay held.
function M.back_all()
  if not begin() then
    return
  end
  session.count = nil
  if session.grab then
    remember()
    for i, d in ipairs(session.grab.held) do
      session.pen[i] = clone(d)
    end
    paw.notify("put back: the held notes are as they were")
    return place()
  end
  local f = session.first
  session.notes, session.removed = {}, {}
  session.pen, session.edge = {fresh(f.pitch, f.start)}, "end"
  place()
end

local length_of = music.note_value
local can_grow = music.note_value_grows
local VALUE_HELP = "= takes a note value: 1 2 4 8 16 32 64 128, then . for a dot or t for a triplet"

--- The notes being drawn `beats` long, and the note value of the roll:
--- the next notes, rests and inserts are that long.
local function set_length(beats: number)
  roll():set_step(beats)
  local caret = session.step and session.pen[1].length <= EPS and not session.pen[1].source
  if caret or (session.step and not session.reading_pen) then
    changed()
    return
  end
  remember()
  for _, d in ipairs(session.pen) do
    d.length = beats
    fit(d)
  end
  align()
  session.edge = "end"
  place()
end

end_reading = function(): boolean
  local text = session.reading
  if not text then
    return true
  end
  session.reading, session.reading_pen = nil, nil
  local value = text
  while value ~= "" and not length_of(value) do
    value = value:sub(1, -2)
  end
  if value == "" then
    paw.notify(VALUE_HELP, "warn")
    return false
  end
  local rest = math.tointeger(tonumber(text:sub(#value + 1)))
  if rest then
    session.count = math.min(rest, 999999)
  end
  return true
end

--- Start typing a note value (`=`), or add a key to it: each key that
--- makes one sets the roll that long at once, and the notes being drawn
--- too. In step input the notes entered keep their length, as in a score
--- editor: the value is for the notes to come, and with `pen` (`<A-=>`)
--- for the last note or chord too. The value ends at the first key that
--- cannot make it longer: that key does its own work, with the digits
--- after the value as its count. False when no value is being typed.
function M.length_key(char?: string, pen?: boolean): boolean
  if not session then
    return false
  end
  if not char then
    if begin() then
      session.count = nil
      session.reading, session.reading_pen = "", pen
      paw.notify(
        (pen and "<A-=> a note value for the last note and the next: " or "= a note value: ")
          .. "1 2 4 8 16 32 64 128, . dotted, t triplet"
      )
    end
    return true
  end
  if not session.reading then
    return false
  end
  local text = session.reading .. char
  if not can_grow(text) then
    return not end_reading()
  end
  session.reading = text
  local beats = length_of(text)
  if beats then
    set_length(beats)
  end
  return true
end

--- A digit of the count for the next key, or of a value after `=`.
function M.digit(d: integer)
  if not session or M.length_key(tostring(d)) then
    return
  end
  sync()
  if d == 0 and not session.count then
    return M.edge("start")
  end
  session.count = math.min((session.count or 0) * 10 + d, 999999)
end

--- Every note drawn and kept, the ones being drawn last (with `pending`)
--- if they have a length.
local function drawn(): {Drawn}
  local list: {Drawn} = {}
  for _, n in ipairs(session.notes) do
    n.pending = nil
    list[#list + 1] = n
  end
  for _, d in ipairs(session.pen) do
    if d.length > EPS then
      d.pending = true
      list[#list + 1] = d
    end
  end
  return list
end

--- The ids of a clip's notes that the pencil holds, which the roll does not
--- draw where they were: they show where the pencil has them.
function M.hidden(clip: integer): {integer: boolean}
  if not M.active() then
    return nil
  end
  local out: {integer: boolean} = {}
  for k in pairs(taken()) do
    local c, id = k:match("^(%d+):(%d+)$")
    if tonumber(c) == clip then
      out[math.floor(tonumber(id))] = true
    end
  end
  return out
end

--- The ramp of a bend, as the clip holds it: steps of the per-note pitch
--- bend on the note's key from where the ramp starts, the last at the bend.
local function ramp(d: Drawn, start: number): {types.Control}
  local out: {types.Control} = {}
  local b = d.bend
  if not b or math.abs(b.semis) <= EPS or d.length <= EPS then
    return out
  end
  local length = util.clamp(b.ramp or d.length / 2, 0, d.length)
  local steps = math.max(1, math.min(RAMP_STEPS, math.floor(length / RAMP_STEP + 0.5)))
  local from = start + d.length - length
  for i = 0, steps - 1 do
    out[#out + 1] = {
      start = from + i * length / steps, type = "bend", key = d.pitch, value = b.semis * (i + 1) / steps / BEND_RANGE
    }
  end
  return out
end

--- True when a note of the pen or kept is new, or differs from the note of
--- the clip that it holds.
local function differs(d: Drawn): boolean
  local s = d.source
  return not s
    or d.bent
    or d.fields ~= nil
    or d.pitch ~= s.pitch
    or d.velocity ~= s.velocity
    or math.abs(d.start - s.start) > EPS
    or math.abs(d.length - s.length) > EPS
end

--- What one clip gets: the changes of its notes, the notes it gains and
--- loses, and its own controllers to change.
local record Edit
  portion: Portion
  clip: objects.Clip
  set: {types.NoteChange}
  add: {types.Note}
  remove: {integer}
  moves: {Drawn}
  finish: number
end

--- The notes of the clip of `portion` that a note drawn at `start` on
--- `pitch` replaces, and their places in the clip.
local function replaced(portion: Portion, pitch: integer, start: number): {types.Note}, {integer}
  local found, spots = portion.clip:notes({from = start - EPS, to = start + 2 * EPS, low = pitch, high = pitch})
  local notes, places: {types.Note}, {integer} = {}, {}
  for k, old in ipairs(found) do
    if math.abs(old.start - start) < EPS and not taken()[key_of(portion.id, old.id)] then
      notes[#notes + 1], places[#places + 1] = old as types.Note, spots[k]
    end
  end
  return notes, places
end

--- True when `notes` is one note that sounds as `note` and keeps no data
--- that `note` would take away.
local function same_note(notes: {types.Note}, note: types.Note): boolean
  local old = notes[1]
  return #notes == 1
    and math.abs(old.length - note.length) < EPS
    and old.velocity == note.velocity
    and old.attr == note.attr
    and old.meta == nil
    and note.meta == nil
end

--- Write what was drawn into the clips, all at once: one undo step. A new
--- note of the same pitch that starts where one is drawn is replaced, a
--- note taken up is changed in its place (with its own controllers), and
--- a clip grows by whole bars to hold what runs past its end. Returns
--- whether it wrote anything, and whether notes came or went.
local function write(): boolean, boolean
  local at = origin()
  if not at then
    return false
  end
  local list: {Drawn} = {}
  for _, d in ipairs(drawn()) do
    if differs(d) then
      list[#list + 1] = d
    end
  end
  if #list == 0 and #session.removed == 0 then
    return false
  end
  local portions = clips().portions()
  local by_id: {integer: Portion} = {}
  for _, p in ipairs(portions) do
    by_id[p.id] = p
  end
  local edits: {integer: Edit} = {}
  local function edit_of(portion: Portion): Edit
    local e = edits[portion.id]
    if not e then
      e = {portion = portion, clip = portion.clip, set = {}, add = {}, remove = {}, moves = {}, finish = 0}
      edits[portion.id] = e
    end
    return e
  end
  -- Where each note of a clip is now, by its id.
  local places: {integer: {integer: integer}} = {}
  local notes_of: {integer: {types.Note}} = {}
  local function place_of(clip: integer, id: integer): integer
    if not places[clip] then
      places[clip] = {}
      written.settle(clip)
      local notes = api.clip_notes(clip)
      notes_of[clip] = notes
      for i, n in ipairs(notes) do
        places[clip][n.id] = i
      end
    end
    return places[clip][id]
  end
  local added, changed_n, removed = 0, 0, 0
  for _, s in ipairs(session.removed) do
    local portion = by_id[s.clip]
    local i = portion and place_of(s.clip, s.id)
    if i then
      local e = edit_of(portion)
      e.remove[#e.remove + 1] = i
      e.moves[#e.moves + 1] = {pitch = s.pitch, start = s.start, length = 0, velocity = 0, source = s}
      removed = removed + 1
    end
  end
  for _, n in ipairs(list) do
    local portion = n.source and by_id[n.source.clip] or clips().target(n.start - at, portions)
    local start = n.start - portion.start
    local i = n.source and place_of(n.source.clip, n.source.id)
    if portion and start > -EPS then
      if i then
        local e = edit_of(portion)
        local change: types.NoteChange = {
          index = i, pitch = n.pitch, start = start, length = n.length, velocity = n.velocity
        }
        if n.fields then
          change.attr, change.meta = n.fields.attr, n.fields.meta
        end
        local old = notes_of[portion.id][i]
        old.meta = change.meta or old.meta
        change.meta = written.redrawn(old, start, n.length)
        e.set[#e.set + 1] = change
        changed_n = changed_n + 1
        if n.bent or n.source then
          e.moves[#e.moves + 1] = n
        end
        e.finish = math.max(e.finish, start + n.length)
      else
        -- The roll's modules change the note (`entering`); the kernel takes it.
        local note = roll().new_note(
          portion.clip, {pitch = n.pitch, start = math.max(0, start), length = n.length, velocity = n.velocity}
        ) as types.Note
        if n.fields then
          if n.fields.attr then
            note.attr = n.fields.attr
          end
          if n.fields.meta then
            note.meta = n.fields.meta
          end
        end
        local under, spots = replaced(portion, n.pitch, start)
        -- A note drawn as the one it replaces changes nothing.
        if n.bent or n.source or not same_note(under, note) then
          local e = edit_of(portion)
          e.add[#e.add + 1] = note
          added = added + 1
          for _, spot in ipairs(spots) do
            e.remove[#e.remove + 1] = spot
          end
          if n.bent or n.source then
            e.moves[#e.moves + 1] = n
          end
          e.finish = math.max(e.finish, start + n.length)
        end
      end
    end
  end
  join()
  for _, e in pairs(edits) do
    if e.finish > e.portion.length + EPS then
      e.clip.length = paw.time.bar_ceil(e.portion.start + e.finish - EPS) - e.portion.start
    end
    -- Through the part's handle: the pitches drawn are those the clip
    -- plays, and the handle stores them back without its transpose.
    e.clip:edit_notes({set = e.set as {objects.NoteChangeInput}, remove = e.remove, add = e.add as {objects.NoteInput}})
    -- The kernel moves a note's own controllers with it; a bend drawn
    -- replaces its bend.
    local moved = false
    local controls = controls_of(e.clip)
    local owner_of: {types.Control: integer}
    for _, n in ipairs(e.moves) do
      local new_start = n.start - e.portion.start
      if n.bent then
        owner_of = owner_of or note_data.owners(e.clip.id, controls)
        local id: integer
        for _, found in ipairs(
          (e.clip:notes({from = new_start, to = new_start + EPS, low = n.pitch, high = n.pitch}))
        ) do
          if math.abs(found.start - new_start) < EPS then
            id = found.id
          end
        end
        local kept: {types.Control} = {}
        for _, c in ipairs(controls) do
          if not (c.type == "bend" and id and owner_of[c] == id) then
            kept[#kept + 1] = c
          end
        end
        for _, c in ipairs(ramp(n, new_start)) do
          kept[#kept + 1] = c
        end
        controls, moved = kept, true
      end
    end
    if moved then
      table.sort(controls, function(a: types.Control, b: types.Control): boolean return a.start < b.start end)
      e.clip:set_controls(controls as {objects.ControlInput})
    end
  end
  paw.ui.poke()
  return added + changed_n + removed > 0, added + removed > 0
end

--- A change of grab mode in steps of the grid: "+2 steps".
local function steps_text(beats: number): string
  local steps = beats / roll():grid_step()
  return string.format("%+g step%s", steps, math.abs(steps) == 1 and "" or "s")
end

--- What grab mode changed, in words, from the first held note: "changed 3
--- notes: end +2 steps", or "grab: nothing changed".
local function grab_said(): string
  local held = session.grab.held
  local count = 0
  for _, d in ipairs(session.pen) do
    if differs(d) then
      count = count + 1
    end
  end
  if count == 0 then
    return "grab: nothing changed"
  end
  local d, was = session.pen[1], held[1]
  local parts: {string} = {}
  local moved_start, moved_end = d.start - was.start, finish_of(d) - finish_of(was)
  if math.abs(moved_start) > EPS and math.abs(moved_start - moved_end) < EPS then
    parts[#parts + 1] = "moved " .. steps_text(moved_start)
  else
    if math.abs(moved_start) > EPS then
      parts[#parts + 1] = "start " .. steps_text(moved_start)
    end
    if math.abs(moved_end) > EPS then
      parts[#parts + 1] = "end " .. steps_text(moved_end)
    end
  end
  if d.pitch ~= was.pitch then
    parts[#parts + 1] = string.format("pitch %+d", d.pitch - was.pitch)
  end
  if d.velocity ~= was.velocity then
    parts[#parts + 1] = string.format("velocity %+d", d.velocity - was.velocity)
  end
  if d.bent then
    parts[#parts + 1] = string.format("bend %+g", d.bend and d.bend.semis or 0)
  end
  local words = #parts > 0 and (": " .. table.concat(parts, ", ")) or ""
  return string.format("changed %d note%s%s", count, count == 1 and "" or "s", words)
end

--- What the whole step changes, as `u` will say it.
local function step_said(): string
  return table.concat(api.step_words(), ", ")
end

--- Name the step `words`, unless they are empty: a step that changed
--- nothing that has words keeps the name it has.
local function name_step(words: string): string
  if words == "" then
    return nil
  end
  api.undo_name_step(words)
  return words
end

--- End the drawing: write it, and forget it. Returns what it did, in words,
--- which also name the undo step.
function M.finish(): string
  if not session then
    return nil
  end
  sync()
  local said: string
  if session.grab then
    said = grab_said()
    local wrote, recounted = write()
    if wrote then
      said = name_step(recounted and step_said() or said)
    end
  elseif write() then
    said = name_step(step_said())
  end
  session = nil
  stepin.refresh()
  changed()
  return said
end

-- Step input -------------------------------------------------------------------

--- True while step input is on: insert mode in the piano roll, with the
--- keys of a MIDI controller entering notes (`I`).
function M.stepping(): boolean
  return M.active() and session.step == true
end

--- The next insert mode is step input (`I` in normal mode).
function M.step_next()
  how_next = "step"
end

local STEP_HELP = "step input: type c d e f g a b, or play a MIDI key. Esc writes the notes"

--- Step input on or off (`I` in insert mode). The pen stays as it is.
function M.toggle_step()
  if not begin() then
    return
  end
  draw_on("caret")
  session.count = nil
  session.step = not session.step or nil
  stepin.refresh()
  paw.notify(session.step and STEP_HELP or "step input off: drawing")
  changed()
end

--- The Step button of the window: step input on or off, from normal mode too.
function M.click_step()
  if M.active() then
    return M.toggle_step()
  end
  paw.ui.focus("pianoroll")
  M.step_next()
  paw.keymap.set_mode("i")
end

--- A key of the controller in step input. The first key of a chord keeps
--- the pen if it has a length and enters the note at its end (at the caret
--- if it has none), one step long; a count typed before it enters it that
--- many times. A key played while another is held joins its chord.
local function step_note(e: contracts.StepNote)
  if not begin() then
    return
  end
  local fields: ArtFields = e.attr and {attr = e.attr} or nil
  local d = session.pen[1]
  if e.chord and d.length > EPS and one_voice() then
    if e.pitch > d.pitch then
      d.pitch = e.pitch
      fit(d)
    end
    return place()
  end
  if e.chord and d.length > EPS then
    for _, p in ipairs(session.pen) do
      if p.pitch == e.pitch then
        return
      end
    end
    local n: Drawn = {pitch = e.pitch, start = d.start, length = d.length, velocity = e.velocity, fields = fields}
    session.pen[#session.pen + 1] = n
    fit(n)
    return changed()
  end
  local count = take_count()
  local length = roll():step_length()
  local start = d.start
  if d.length > EPS then
    put()
    session.last = session.pen
    start = finish_of(d)
  end
  session.chord, session.strum = nil, nil
  for i = 1, count do
    if i > 1 then
      put()
      session.last = session.pen
      start = start + length
    end
    local n: Drawn = {pitch = e.pitch, start = start, length = length, velocity = e.velocity, fields = fields}
    session.pen = {n}
    fit(n)
  end
  session.edge = "end"
  place()
end

--- The highest pitch of the notes being drawn.
local function top_pitch(): integer
  local top = session.pen[1].pitch
  for _, d in ipairs(session.pen) do
    top = math.max(top, d.pitch)
  end
  return top
end

--- Add `pitch` to the last note or chord of step input, or say why not.
local function add_to_chord(pitch: integer)
  if session.pen[1].length <= EPS then
    return paw.notify("a capital or Alt and a digit adds to the last note: type its letter first", "warn")
  end
  step_note({pitch = pitch, velocity = opt.velocity, chord = true})
end

--- A note name typed in step input (`d`): a note of that name at the
--- caret, one note value long, nearest the note before in the key
--- (`paw.music.nearest`), count times. With `chord` (`D`), the name added
--- to the last note or chord, above its top note.
function M.enter_name(letter: string, chord?: boolean)
  if not session then
    return
  end
  sync()
  local fifths = fifths_here()
  if not chord then
    return step_note({pitch = music.nearest(letter, session.pen[1].pitch, fifths), velocity = opt.velocity})
  end
  local top = top_pitch()
  local pitch = music.nearest(letter, top, fifths)
  while pitch <= top do
    pitch = pitch + 12
  end
  if pitch > 127 then
    return paw.notify(
      string.format("no %s fits above %s: G9 is the highest note", letter:upper(), music.name(top)), "warn"
    )
  end
  add_to_chord(pitch)
end

--- Add the interval `n` in the key above the lowest note of the last
--- note or chord of step input: `<A-3>` a third, `<A-8>` an octave. So
--- `d <A-3> <A-5>` is the chord D F A.
function M.add_interval(n: integer)
  if not session then
    return
  end
  sync()
  local low = session.pen[1].pitch
  for _, d in ipairs(session.pen) do
    low = math.min(low, d.pitch)
  end
  local pitch = music.above(low, n - 1, fifths_here())
  if not pitch then
    return paw.notify(
      string.format("no interval of %d fits above %s: G9 is the highest note", n, music.name(low)), "warn"
    )
  end
  add_to_chord(pitch)
end

--- The step as a note value typed after `=` ("4", "8.", "8t"), or nil.
local function step_name(): string
  local beats = roll():step_length()
  for _, whole in ipairs({1, 2, 4, 8, 16, 32, 64}) do
    for _, mark in ipairs({"", ".", "t", "..", ".t"}) do
      local text = tostring(whole) .. mark
      if math.abs((length_of(text) or -1) - beats) < EPS then
        return text
      end
    end
  end
  return nil
end

--- The step in words: "1 beat (=4)", "0.5 beats (=8)".
local function step_text(): string
  local beats = roll():step_length()
  local name = step_name()
  local words = string.format("%g beat%s", beats, beats == 1 and "" or "s")
  return name and (words .. " (=" .. name .. ")") or words
end

--- Make the notes being drawn `count` steps longer (the pedal
--- pressed while keys are held, in step input).
function M.extend(count?: integer)
  if not begin() then
    return
  end
  session.count = nil
  if session.pen[1].length <= EPS then
    return paw.notify("nothing to tie yet: play a note first", "warn")
  end
  local more = roll():step_length() * (count or 1)
  for _, d in ipairs(session.pen) do
    d.length = d.length + more
    fit(d)
  end
  align()
  session.edge = "end"
  place()
end

--- Set the step (and the notes being drawn) to a note value, as `=`
--- then `value` does: "8", "8.", "8t". `dot` and `triplet` turn the dot
--- or the triplet of the step on and off.
function M.value(value: string)
  if not begin() then
    return
  end
  session.count = nil
  local text = value
  if value == "dot" or value == "triplet" then
    local whole, dots, triplet = (step_name() or ""):match("^(%d+)(%.*)(t?)$")
    if not whole then
      return paw.notify("the step is not a note value: set one first (=4)", "warn")
    end
    if value == "dot" then
      dots = dots == "" and "." or ""
    else
      triplet = triplet == "" and "t" or ""
    end
    text = whole .. dots .. triplet
  end
  local beats = length_of(text)
  if not beats then
    return paw.notify("not a note value: " .. text, "warn")
  end
  set_length(beats)
end

--- What the title says in step input: "STEP C4 E4 · 1 beat (=4) · vel key
--- · from Keystation 49"; "STEP holding C4 E4" while keys are held.
local function step_label(): string
  local paused = stepin.paused()
  if paused then
    return "STEP (paused: " .. paused .. ")"
  end
  local holding = stepin.held_text()
  if holding ~= "" then
    return "STEP holding " .. holding
  end
  local source = stepin.source(part_here())
  local from = source and (source .. " and the keys") or "the keys"
  local key = paw.harmony.key(session.pen[1].start, true)
  local key_text = key and (paw.harmony.key_name(key) .. " · ") or ""
  local first = session.pen[1]
  local pen = (first.length > EPS and pitches_text_of(session.pen) or "at " .. music.name(first.pitch)) .. " · "
  local count = session.count and (session.count .. " ") or session.reading and ("=" .. session.reading .. " ") or ""
  -- What a control of the controller did a moment ago: "rest", "back".
  local said = stepin.said()
  count = said and (said .. " · " .. count) or count
  return string.format("STEP %s%s%s · %svel %s · from %s", count, pen, step_text(), key_text, stepin.velocity(), from)
end

-- What each control of the controller does here: the pencil's own keys.
local function times(fn: function()): contracts.StepAction
  return function(count: integer)
    for _ = 1, math.max(1, count or 1) do
      fn()
    end
  end
end
local actions: {string: contracts.StepAction} = {
  rest = times(function() M.next("rest") end), -- <Space>
  tie = function(count: integer) M.extend(count) end,
  back = times(M.back), -- <BS>
  erase = times(M.erase), -- x
  again = times(M.again), -- .
  legato = times(function() M.next("legato") end), -- <CR>
  dot = function() M.value("dot") end,
  triplet = function() M.value("triplet") end,
  ["octave.up"] = times(function() M.pitch(12) end), -- K
  ["octave.down"] = times(function() M.pitch(-12) end), -- J
  finish = function() paw.keymap.set_mode("n") end, -- Esc
}
for _, whole in ipairs({1, 2, 4, 8, 16, 32}) do
  actions["dur." .. whole] = function() M.value(tostring(whole)) end -- =N
end

stepin.target(
  "pianoroll",
  {
    active = M.stepping,
    part = function(): integer return M.stepping() and part_here() or nil end,
    note = step_note,
    release = function() changed() end,
    status = function(): string return M.stepping() and step_label() or nil end,
    actions = actions,
  }
)

--- A key of the pencil from an extension: `lhs` in the piano roll's
--- insert mode, `spec.run(count, char)` with the count typed before it
--- (and the key typed after it, with `spec.char`). It reads and changes
--- `paw.roll_draw.pen()`, then calls `paw.roll_draw.shown()`. The key bar
--- shows it after the pencil's own keys, by `spec.order` (50 when not
--- given), then by key. Step input takes the letters of note names. A
--- key that is one such letter alone (`a`, `C`) is also Alt and that
--- letter in step input (`<A-a>`, `<A-C>`). A key of more letters (`gs`)
--- gets no Alt copy: in step input its first letter is a note name.
---   paw.roll_draw.key("gs", { desc = "Staccato: half as long", order = 10, run = function(n) ... end })
function M.key(lhs: string, spec: PencilKey)
  spec.key = lhs
  spec.order = spec.order or 50
  spec.ext = spec.ext or paw.ext.caller()
  M.keys:put(lhs, spec)
  local function run(ctx: contracts.KeyContext)
    if not begin() then
      return
    end
    spec.run(take_count(), ctx.char)
  end
  paw.keymap.set(lhs, run, {view = "pianoroll", mode = "i", desc = spec.desc, char = spec.char or nil})
  if lhs:match("^[a-gA-G]$") then
    paw.keymap.set(
      "<A-" .. lhs .. ">", run, {view = "pianoroll.step", mode = "i", desc = spec.desc, char = spec.char or nil}
    )
  end
end

--- The keys that extensions added to the pencil, by `order`, then by key.
function M.list(): {PencilKey}
  local out: {PencilKey} = {}
  for _, spec in pairs(M.keys:entries()) do
    out[#out + 1] = spec
  end
  table.sort(out, util.by_order)
  return out
end

-- Entering insert mode in the piano roll starts a note at the cursor;
-- leaving it writes what was drawn. A prompt asked from insert mode (a
-- chord's name) leaves the drawing as it is.
local record Entered
  clip: objects.Clip
  notes: integer
end
local entered: Entered
events.on(
  paw.keymap.mode_changed,
  function(e: ModeChanged)
    if e.insert == "hold" then
      return
    end
    if e.insert == "resume" then
      if session then
        changed()
      end
      return
    end
    if e.insert == "end" then
      local said = M.finish()
      -- Whatever was entered, drawn or typed, is said once it is in.
      local from = entered
      entered = nil
      if not said and from then
        local ok, notes = pcall(function(): integer return #from.clip:notes() end) as (boolean, integer)
        local added = ok and notes - from.notes or 0
        if added > 0 then
          said = string.format("wrote %d note%s", added, added == 1 and "" or "s")
        end
      end
      if said then
        paw.notify(said)
      end
      return
    end
    if e.insert == "begin" and paw.ui.focused == "pianoroll" and roll():clip() then
      local clip = roll():clip()
      entered = {clip = clip, notes = #clip:notes()}
      local how = how_next
      how_next = nil
      local count = count_next
      count_next = nil
      M.start(how, count)
      if session and session.step then
        stepin.refresh()
        paw.notify(STEP_HELP)
      end
    end
  end
)

-- What shows ------------------------------------------------------------------

--- A length in grid steps and in beats: "2 steps · 0.5 beats".
local function length_text(length: number): string
  local steps = length / roll():grid_step()
  return string.format("%g step%s · %g beat%s", steps, steps == 1 and "" or "s", length, length == 1 and "" or "s")
end

--- A bend in words: "bend +2", or "" for none.
local function bend_text(d: Drawn): string
  if not d.bend or math.abs(d.bend.semis) <= EPS then
    return ""
  end
  return string.format(" · bend %+g", d.bend.semis)
end

--- The pitches being drawn: "C4", or "C4 E4 G4" for a chord.
local function pitches_text(): string
  if session.chord and #session.pen > 1 then
    return session.chord .. (session.strum and " strum" or "")
  end
  if session.grab and #session.pen > 1 then
    return music.name(session.pen[1].pitch) .. " and " .. (#session.pen - 1) .. " more"
  end
  local names: {string} = {}
  for i, d in ipairs(session.pen) do
    names[i] = music.name(d.pitch)
  end
  return table.concat(names, " ")
end

--- How many notes grab mode holds: "1 note", "3 notes".
local function held_text(): string
  local n = #session.pen
  return string.format("%d note%s", n, n == 1 and "" or "s")
end

--- The note being drawn, in words: `C4 · end · 2 steps · 0.5 beats`, or nil.
function M.describe(): string
  if not M.active() then
    return nil
  end
  sync()
  local d = session.pen[1]
  return pitches_text() .. " · " .. session.edge .. " · " .. length_text(d.length) .. bend_text(d)
end

--- What the piano roll's title says in insert mode.
function M.label(): string
  if M.stepping() then
    sync()
    return step_label()
  end
  if not M.active() then
    return string.format("INS  step %g  vel %d", roll():step_length(), opt.velocity)
  end
  sync()
  local d = session.pen[1]
  local what = session.reading and ("=" .. session.reading .. " ") or session.count and (session.count .. " ") or ""
  if session.grab then
    return string.format(
      "GRAB %s%s %s  %s%s  %s  vel %d",
      what,
      pitches_text(),
      session.edge,
      length_text(d.length),
      bend_text(d),
      held_text(),
      d.velocity
    )
  end
  return string.format(
    "DRAW %s%s %s  %s%s  vel %d", what, pitches_text(), session.edge, length_text(d.length), bend_text(d), d.velocity
  )
end

--- What the window says while in insert mode.
function M.status(): string
  if M.stepping() then
    sync()
    return step_label() .. " · I draws · <Esc> writes"
  end
  if not M.active() then
    return string.format("insert mode · step %g · <Esc> to stop", roll():step_length())
  end
  if session.grab then
    sync()
    return "holding "
      .. held_text()
      .. " · l h move the "
      .. session.edge
      .. " · o the other edge · <C-u> puts back · <Esc> writes"
  end
  return "drawing "
    .. M.describe()
    .. " · l h move the "
    .. session.edge
    .. " · o the other edge · <CR> next · <Esc> writes"
end

--- The notes that you drew and kept, as "60@1+0.5 64@1+0.5" in the beats of
--- the roll. The second value is the notes that you draw now, "67@1.5+0".
function M.text(): string, string
  if not session then
    return "", nil
  end
  sync()
  local at = origin() or 0
  local out, pen: {string}, {string} = {}, {}
  for _, n in ipairs(session.notes) do
    out[#out + 1] = string.format("%d@%g+%g", n.pitch, n.start - at, n.length)
  end
  for _, n in ipairs(session.pen) do
    pen[#pen + 1] = string.format("%d@%g+%g", n.pitch, n.start - at, n.length)
  end
  return table.concat(out, " "), table.concat(pen, " ")
end

--- The edge the cursor is on: "start" or "end", nil when not drawing.
function M.edge_now(): Edge
  return M.active() and session.edge or nil
end

local styles: {string: string} = {}

--- The terminal's look for the note being drawn: the insert mode's colour,
--- faint behind and bright in front, unlike any clip's notes.
local function pending_style(): string
  local palette = (require("paw.theme") as Theme).palette
  local key = palette.bg .. palette.insert
  if not styles[key] then
    paw.ui.hl("NoteDrawing", {fg = palette.insert, bg = paw.draw.mix(palette.bg, palette.insert, 0.3), bold = true})
    styles[key] = "NoteDrawing"
  end
  return styles[key]
end

-- Above the clips' notes and below a snippet's marks and suggestions: the notes kept, as they
-- will look once written, and the ones being drawn in the insert colour.
roll().layer(
  "draw",
  35,
  function(L: Layer)
    if not M.active() then
      return
    end
    sync()
    local at = L.data.start
    local insert = (require("paw.theme") as Theme).palette.insert
    local colour = paw.draw.part_colour(api.part_get(L.data.part))
    for i, n in ipairs(drawn()) do
      local row = L.row(n.pitch)
      local x0, x1 = L.x(n.start - at), L.x(n.start + n.length - at)
      if row and x1 > 0 and x0 < L.width then
        local b = n.bend and math.abs(n.bend.semis) > EPS and n.bend or nil
        local mark: NoteMark = {
          label = music.name(n.pitch),
          style = n.pending and pending_style() or paw.draw.note_style(L.hue, n.velocity),
          color = n.pending and insert or colour,
          velocity = n.velocity,
          pending = n.pending,
          key = "drawn:" .. i,
          bend = b and b.semis,
          bend_at = b and util.clamp(1 - (b.ramp or n.length / 2) / n.length, 0, 1),
        }
        L.plane:mark("note", n.start - at, L.rank(n.pitch), n.length, 1, mark)
      end
    end
  end
)

return M
