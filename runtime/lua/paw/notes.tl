-- `paw.notes`: pure transforms of lists of notes. A transform takes a list
-- of notes and options, and gives a new list in the same order: one copy of
-- each note, with all of its fields. It changes no clip, so the key, the
-- gesture, the Ex command and an extension all use the same rule.
--
--   local moved = paw.notes.quantize(clip:notes(), { grid = 0.25, strength = 0.5 })
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local type types = require("paw.types")
local type util = require("paw.util")

local record M
  --- The options of `quantize`.
  record QuantizeOptions
    --- The step of the grid in beats (0.25 when not given).
    grid: number
    --- How far a note moves to the grid, from 0 to 1 (1 when not given).
    strength: number
    --- How much later every second grid line is, as a fraction of a step.
    swing: number
    --- Snap the lengths to the grid too, never shorter than one step.
    lengths: boolean
    --- Beats to add to a start to find its place on the grid: the start of
    --- the clip, for a grid of the song and not of the clip.
    offset: number
    --- The length of the clip: a note starts at least one step before its
    --- end and stops at its end.
    within: number
  end

  --- The options of `humanize`.
  record HumanizeOptions
    --- How far each start moves either way, in beats (0.02 when not given).
    time: number
    --- How far each velocity moves either way (8 when not given).
    velocity: number
    --- How far each length changes, as a fraction of it (0 when not given).
    length: number
    --- The seed of the numbers: the same seed gives the same notes (1 when
    --- not given).
    seed: integer
  end

  --- The options of `arpeggiate`.
  record ArpeggiateOptions
    --- The beats from one note to the next (0.25 when not given).
    step: number
    --- The length of each note as a fraction of a step (1 when not given).
    gate: number
    --- `up` (the default), `down`, `updown` or `played`.
    mode: string
    --- A chord is the notes that start within this many beats of its
    --- first note (1/16 when not given).
    together: number
  end
end

--- A copy of a note with all of its fields (`meta` too, not copied deep).
local function copy(note: types.Note): types.Note
  local out: {string: util.Data} = {}
  for k, v in pairs(note as {string: util.Data}) do
    out[k] = v
  end
  return out as types.Note
end

--- Beats under which a start counts as on an edge of a clip.
local EDGE = 1e-9

--- The options of `quantize` as the kernel takes them: the values given.
local function quantize_options(opts: M.QuantizeOptions): types.Meta
  return {
    grid = opts.grid,
    strength = opts.strength,
    swing = opts.swing,
    lengths = opts.lengths,
    offset = opts.offset,
    within = opts.within,
  }
end

--- The start that `quantize` gives a note that starts at `start`, with
--- the same options (`lengths` changes no start).
function M.snap(start: number, opts?: M.QuantizeOptions): number
  local placed = api.notes_quantize({start = {start}, length = {1}}, quantize_options(opts or {}))
  return placed.start[1]
end

--- The starts that `quantize` gives notes that start at `starts`, each with
--- its own offset on the grid in `offsets`. It makes no copy of a note,
--- for code that snaps thousands of notes of many clips and keeps only
--- their starts.
function M.snap_all(starts: {number}, offsets: {number}, opts?: M.QuantizeOptions): {number}
  local lengths: {number} = {}
  for i = 1, #starts do
    lengths[i] = 1
  end
  return api.notes_quantize({start = starts, length = lengths, offset = offsets}, quantize_options(opts or {})).start
end

--- Snap the starts of the notes to a grid. `opts.strength` says how far a
--- note moves, `opts.swing` moves every second grid line later, and
--- `opts.lengths` snaps the lengths too. With `opts.within`, a note stays
--- inside a clip of that length. No start goes below 0. The notes stay in
--- their order.
function M.quantize(notes: {types.Note}, opts?: M.QuantizeOptions): {types.Note}
  local starts, lengths: {number}, {number} = {}, {}
  for i, note in ipairs(notes) do
    starts[i], lengths[i] = note.start, note.length
  end
  local placed = api.notes_quantize({start = starts, length = lengths}, quantize_options(opts or {}))
  local out: {types.Note} = {}
  for i, note in ipairs(notes) do
    local n = copy(note)
    n.start, n.length = placed.start[i], placed.length[i]
    out[i] = n
  end
  return out
end

--- How many beats after the start of a MIDI clip its notes play: its
--- length, or for a piece of a comp the end of its run of pieces that
--- touch end to start (`paw.api.clip_notes_reach`). A note that starts in
--- the clip stops at the earlier of its own end and this beat.
function M.reach(clip: types.Clip): number
  return clip.comp and clip.id and api.clip_notes_reach(clip.id) or clip.length
end

--- The notes of a MIDI clip as the clip plays them, with starts counted
--- from the start of the clip. A note that starts before the clip, or at
--- its end or later, is left out. A note that goes past the end of the clip
--- stops there. In a piece of a comp, a note plays on across the edge to
--- the next piece of the comp, and stops at the end of the last piece that
--- touches the one before it (`paw.api.clip_notes_reach`). Playback, MIDI
--- export, notation and the interop exports all read a clip this way.
---
---   local played = paw.notes.as_played(clip:notes(), clip:get())
function M.as_played(notes: {types.Note}, clip: types.Clip): {types.Note}
  local reach = M.reach(clip)
  local out: {types.Note} = {}
  for _, note in ipairs(notes) do
    if note.start >= -EDGE and note.start < clip.length - EDGE then
      local n = copy(note)
      n.length = math.min(note.length, reach - note.start)
      out[#out + 1] = n
    end
  end
  return out
end

--- The notes after the built-in modifier `kind` with `params`: each a copy
--- of the note that it comes from, with its new start, length, pitch and
--- velocity. A note that the kind leaves out is not in the list.
local function run(kind: string, notes: {types.Note}, params: types.Meta): {types.Note}
  local columns: types.ModifierColumns = {start = {}, length = {}, pitch = {}, velocity = {}}
  for i, note in ipairs(notes) do
    columns.start[i], columns.length[i] = note.start, note.length
    columns.pitch[i], columns.velocity[i] = note.pitch, note.velocity
  end
  local after = api.modifier_run(kind, params, columns)
  local out: {types.Note} = {}
  for i, from in ipairs(after.from) do
    local n = copy(notes[math.floor(from)])
    n.start, n.length = after.start[i], after.length[i]
    n.pitch, n.velocity = math.floor(after.pitch[i]), math.floor(after.velocity[i])
    out[i] = n
  end
  return out
end

--- Move the notes as a player would, by numbers from a seed: each start
--- moves by up to `opts.time` beats either way, each velocity by up to
--- `opts.velocity`, each length by up to the fraction `opts.length`. The
--- same seed gives the same notes on each machine. The notes come back in
--- order of start, then pitch. No start goes below 0.
function M.humanize(notes: {types.Note}, opts?: M.HumanizeOptions): {types.Note}
  local o = opts or {}
  return run("humanize", notes, {time = o.time, velocity = o.velocity, length = o.length, seed = o.seed})
end

--- The chords of `notes`: the notes that start within `together` beats of
--- the first note of a chord (1/16 when not given). Each chord is a list
--- of places in `notes`, in order of start; notes that start together keep
--- their order. `arpeggiate` finds its chords by this rule.
function M.chords(notes: {types.Note}, together?: number): {{integer}}
  local starts: {number} = {}
  for i, note in ipairs(notes) do
    starts[i] = note.start
  end
  return api.notes_chords(starts, together or 1 / 16)
end

--- Play each chord (notes that start within `opts.together` beats of its
--- first note) as a broken chord: a note each `opts.step` beats while the chord
--- lasts, each `opts.gate` of a step long, in the order of `opts.mode`. A
--- lone note stays as it is. The notes come back in order of start, then
--- pitch.
function M.arpeggiate(notes: {types.Note}, opts?: M.ArpeggiateOptions): {types.Note}
  local o = opts or {}
  return run("arpeggiate", notes, {step = o.step, gate = o.gate, mode = o.mode, together = o.together})
end

return M
