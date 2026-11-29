-- `paw.notes`: pure transforms of lists of notes. A transform takes a list
-- of notes and options, and gives a new list in the same order: one copy of
-- each note, with all of its fields. It changes no clip, so the key, the
-- gesture, the Ex command and an extension all use the same rule.
--
--   local moved = paw.notes.quantize(clip:notes(), { lines = paw.timegrid.window(), strength = 0.5 })
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local timegrid = require("paw.timegrid")
local type types = require("paw.types")
local type util = require("paw.util")

local record M
  --- The options of `quantize`.
  record QuantizeOptions
    --- The grid of time whose lines the notes go to (paw/timegrid.tl): its
    --- setting, meter and swing. The bare grid of the note editors when not
    --- given.
    lines: timegrid.Grid
    --- How far a note moves to the grid, from 0 to 1 (1 when not given).
    strength: number
    --- Put the ends on the grid too, each note one cell long at least.
    lengths: boolean
    --- Beats to add to a start to find its place on the grid: the start of
    --- the clip, for a grid of the song and not of the clip.
    offset: number
    --- The length of the clip: a note starts at least one cell before its
    --- end and stops at its end.
    within: number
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

--- The grid of the options: the one given, else the bare grid of the
--- note editors.
local function lines_of(opts: M.QuantizeOptions): timegrid.Grid
  return opts.lines or timegrid.window({note = true, bare = true})
end

--- A beat of the clip as a tick of the grid's time, and back.
local function song_tick(beat: number, offset: number): integer
  return timegrid.tick(beat + offset)
end
local function clip_beat(tick: integer, offset: number): number
  return timegrid.beat(tick) - offset
end

--- The start that `quantize` gives a note that starts at `start`, with
--- the same options (`lengths` changes no start). It makes no copy of a
--- note, for code that snaps thousands of notes and keeps only their
--- starts.
function M.snap(start: number, opts?: M.QuantizeOptions): number
  opts = opts or {}
  local g = lines_of(opts)
  local strength, offset = opts.strength or 1, opts.offset or 0
  local target = clip_beat(g:nearest(math.max(0, song_tick(start, offset))), offset)
  -- All the way lands on the line exactly, with no error of rounding.
  local at = strength == 1 and target or start + (target - start) * strength
  if opts.within then
    at = math.min(at, clip_beat(g:prev(song_tick(opts.within, offset)), offset))
  end
  return math.max(0, at)
end

--- Snap the starts of the notes to the lines of a grid of time.
--- `opts.strength` says how far a note moves, and `opts.lengths` puts the
--- ends on the lines too. With `opts.within`, a note stays inside a clip of
--- that length. No start goes below 0.
function M.quantize(notes: {types.Note}, opts?: M.QuantizeOptions): {types.Note}
  opts = opts or {}
  local g = lines_of(opts)
  local strength, offset, within = opts.strength or 1, opts.offset or 0, opts.within
  local snap: M.QuantizeOptions = {lines = g, strength = strength, offset = offset, within = within}
  local out: {types.Note} = {}
  for i, note in ipairs(notes) do
    local n = copy(note)
    n.start = M.snap(n.start, snap)
    if opts.lengths then
      local from = song_tick(n.start, offset)
      local finish = g:nearest(song_tick(n.start + n.length, offset))
      if finish <= from then
        finish = g:next(from)
      end
      local want = clip_beat(finish, offset) - n.start
      n.length = n.length + (want - n.length) * strength
    end
    if within then
      n.length = math.min(n.length, within - n.start)
    end
    out[i] = n
  end
  return out
end

return M
