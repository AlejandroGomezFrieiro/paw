-- Editing by region: what the operators of the arrange view and the piano
-- roll do. A region comes from `paw.keymap` (a motion, a text object or a
-- visual selection) and has rows `r0` to `r1`, beats `c0` up to `c1`, and a
-- `kind`. Everything here is plain calls on `paw.api`, for use from
-- extensions and scripts as much as from key mappings.
--
-- In the arrange view rows are positions in the part list. "line" regions
-- are whole parts; the other kinds are a stretch of time on some parts,
-- and clips reaching across its ends are cut there. A region with `clips`
-- (a set of clip ids, the clips of a set) is about those
-- clips alone, whole, and nothing else in its stretch.
--
-- In the piano roll rows are pitches and beats count from the start of the
-- clip. A "char" region is a stretch of time at every pitch, a "block" one
-- only between two pitches, a "line" one whole pitches. Notes belong to the
-- region they start in, and are never cut. A region with `notes` (from a
-- text object such as `iv`, the notes of a voice) is about those notes
-- alone, in the block they span. Where the roll edits several
-- clips at once, `yank`, `delete`, `each` and `paste` take the list of them
-- (`paw.roll_clips.portions()`: `{ clip, offset }` each, beats counting from
-- the start of the first) in place of one clip; every note stays in its own.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local util = require("paw.util")
local options = require("paw.options")
local transform = require("paw.notes")
local modifiers = require("paw.modifiers")
local timegrid = require("paw.timegrid")
local motion = require("paw.motion")
local note_data = require("paw.note_data")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type registers = require("paw.keymap.registers")
local type objects = require("paw.objects")
local type CursorModule = require("paw.cursor")
local type ScopeModule = require("paw.scope")

local EPS = 1e-9

--- A value that this module passes on and never reads.
local record Value
end

--- A region of a view (`paw.keymap`): rows `r0` to `r1`, beats `c0` up to
--- `c1`, its `kind` ("char", "line" or "block"), in the arrange view
--- maybe `clips`, a set of clip ids, and in the piano roll maybe `notes`,
--- the ids of notes by the id of their clip.
local type Region = contracts.Region

local type ClipSnapshot = objects.ClipSnapshot

--- A note that a register holds: a note of a clip, the clip it came
--- from when it was yanked from several (`clip`), and its own
--- controllers, each from the note's start (`controls`).
local record YankedNote
  start: number
  length: number
  pitch: integer
  velocity: integer
  id: integer
  lyric: string
  meta: types.Meta
  attr: types.NoteAttr
  clip: integer
  controls: {note_data.Relative}
end

--- What a register holds: whole parts (`kind = "parts"`), a stretch of
--- time with what each part holds in it (`"range"`: `length`, `rows`), or
--- notes of the piano roll (`"notes"`: `shape`, the region's kind, `top`,
--- its highest pitch, `length` and `notes`).
local record Yanked is registers.Register
  parts: {objects.PartSnapshot}
  length: number
  rows: {{ClipSnapshot}}
  shape: string
  top: number
  notes: {YankedNote}
end

--- A clip that the piano roll edits, with how many beats after the first
--- clip it starts.
local record Portion
  clip: objects.Clip
  offset: number
end

--- What the piano roll's operators edit: one clip (a `paw.Clip`, with its
--- `id`), or the clips it edits, as a list of parts.
local record Target is {Portion}
  id: integer
end

-- What this module reads of `paw`, which paw/init.lua makes.
local record Groups
  rows: function(): {integer}
  sounding: function(ids: {integer}): {integer}
end
local record Stretch
  sounding: function(c: types.Clip, notes: {types.Note}, limit?: integer): {types.Note}
end
local record Paw
  cursor: CursorModule
  groups: Groups
  scope: ScopeModule
  stretch: Stretch
  time: objects.Time
  part: function(which: number | string): objects.Part
  clip: function(id: integer): objects.Clip
  notify: function(text: string, level?: string)
end
local paw = (_G as {string: Paw}).paw

local record A
end
local record R
end
--- One member of a yank of a selection of several ranges: what it held
--- (`value`), and where it was from the first member, in rows (`row`) and
--- beats (`beat`).
local record Piece
  value: Yanked
  row: number
  beat: number
end

--- A register of a selection of several ranges: one piece for each member,
--- in the order of the members. `kind` is "pieces".
local record Pieces is registers.Register
  pieces: {Piece}
end

local record M
  type Region = Region
  type Yanked = Yanked
  type Piece = Piece
  type Pieces = Pieces
  type YankedNote = YankedNote
  type Portion = Portion
  type Target = Target
  arrange: A
  roll: R
  pieces_span: function(value: Pieces): number
  pieces_words: function(n: integer): string
  say_pieces: function(landed: integer, total: integer, span: number)
end
M.arrange, M.roll = A, R

--- The beats from the start of the first piece of `value` to the end of
--- its last piece: the stretch that a paste of the pieces fills.
function M.pieces_span(value: Pieces): number
  return api.pieces_span(value as types.Meta)
end

--- What a paste says of `n` pieces.
function M.pieces_words(n: integer): string
  return n == 1 and "1 piece" or n .. " pieces"
end

--- Say what a paste of `total` pieces over `span` beats did: a warning
--- when only `landed` of them fit.
function M.say_pieces(landed: integer, total: integer, span: number)
  local said = api.pieces_said(landed, total, span)
  paw.notify(said.text, said.warn and "warn" or nil)
end

-- Arrange ---------------------------------------------------------------------

--- The ids of the parts a region covers.
function A.parts(region: Region): {integer}
  local list, out: {integer}, {integer} = paw.groups.rows(), {}
  for row = math.max(1, region.r0) as integer, region.r1 as integer do
    if list[row] then
      out[#out + 1] = list[row]
    end
  end
  return out
end

-- A copy of a record with some of its fields changed.
local function with<T>(t: T, changes: {string: Value}): T
  return util.merge(t as {string: Value}, changes) as T
end

--- What a part holds between two beats: clip snapshots that start counting
--- from `from`. The cut of a clip is the kernel's
--- (crates/paw-core/src/session/cut.rs).
function A.copy(part: integer, from: number, to: number): {ClipSnapshot}
  return api.arrange_copy(part, from, to, paw.time.window()) as {ClipSnapshot}
end

--- Empty a part between two beats, cutting the clips that reach across
--- either end. With `from` equal to `to` it only cuts there. With `only`,
--- a set of clip ids, the other clips are left alone.
function A.clear(part: integer, from: number, to: number, only?: {integer: boolean})
  local ids: {integer}
  if only then
    ids = {}
    for id in pairs(only) do
      ids[#ids + 1] = id
    end
  end
  api.arrange_clear(part, from, to, ids, paw.time.window())
end

--- Move every clip of a part that starts at or after `from`.
function A.ripple(part: integer, from: number, by: number)
  api.arrange_ripple(part, from, by)
end

--- The clips of a part that start inside a region, or all of them for
--- whole parts. With `only`, the clips of that set alone.
local function starting_in(part: integer, region: Region, only?: {integer: boolean}): {types.Clip}
  local out: {types.Clip} = {}
  for _, c in ipairs(api.clip_list(part)) do
    if only then
      if only[c.id] then
        out[#out + 1] = c
      end
    elseif region.kind == "line" or (c.start >= region.c0 - EPS and c.start < region.c1 - EPS) then
      out[#out + 1] = c
    end
  end
  return out
end

--- The clips of a part that reach into a region. With `only`, the clips
--- of that set alone.
local function touching(part: integer, region: Region, only?: {integer: boolean}): {types.Clip}
  local out: {types.Clip} = {}
  for _, c in ipairs(api.clip_list(part)) do
    if only then
      if only[c.id] then
        out[#out + 1] = c
      end
    elseif region.kind == "line" or (c.start < region.c1 - EPS and c.start + c.length > region.c0 + EPS) then
      out[#out + 1] = c
    end
  end
  return out
end

--- The clips that a region covers, part by part: those that reach into its
--- stretch of time, all of them for whole parts, or the clips of the set
--- `only` (a selection of clips).
function A.clips(region: Region, only?: {integer: boolean}): {types.Clip}
  local out: {types.Clip} = {}
  for _, id in ipairs(A.parts(region)) do
    for _, c in ipairs(touching(id, region, only)) do
      out[#out + 1] = c
    end
  end
  return out
end

--- A region as a value for a register: whole parts, a stretch of time
--- with what each part holds in it, or the clips of the set `only`.
function A.yank(region: Region, only?: {integer: boolean}): Yanked
  if only then
    -- A selection of clips: each of them whole, where it is.
    local rows: {{ClipSnapshot}} = {}
    for i, id in ipairs(A.parts(region)) do
      rows[i] = {}
      for _, c in ipairs(starting_in(id, region, only)) do
        local p = api.clip_piece(c.id, c.start, c.start + c.length, false, paw.time.window()) as ClipSnapshot
        p.start = p.start - region.c0
        rows[i][#rows[i] + 1] = p
      end
    end
    return {kind = "range", length = region.c1 - region.c0, rows = rows}
  end
  if region.kind == "line" then
    local parts: {objects.PartSnapshot} = {}
    for i, id in ipairs(A.parts(region)) do
      parts[i] = paw.part(id):snapshot()
    end
    return {kind = "parts", parts = parts}
  end
  local rows: {{ClipSnapshot}} = {}
  for i, id in ipairs(A.parts(region)) do
    rows[i] = A.copy(id, region.c0, region.c1)
  end
  return {kind = "range", length = region.c1 - region.c0, rows = rows}
end

--- Remove a region and return what it held. Whole parts go; a stretch of
--- time leaves a gap, or with `paw.opt.ripple` what follows moves up. With
--- `only`, the clips of that set go.
function A.delete(region: Region, only?: {integer: boolean}): Yanked
  local value = A.yank(region, only)
  for _, id in ipairs(A.parts(region)) do
    if only then
      for _, c in ipairs(starting_in(id, region, only)) do
        api.clip_remove(c.id)
      end
    elseif region.kind == "line" then
      api.part_remove(id)
    else
      A.clear(id, region.c0, region.c1)
      if options.opt.ripple then
        A.ripple(id, region.c1, region.c0 - region.c1)
      end
    end
  end
  return value
end

--- Put a register's value at the cursor, `count` times one after another.
--- Parts go below the cursor's part, or above it with `before`. A stretch
--- of time goes after the clip under the cursor, or right at the cursor with
--- `before`; it replaces what is there, or with `paw.opt.ripple` pushes it
--- along. The pieces of a yank of a set go each at its offset from the
--- first piece, so the gaps between them stay. Pasting again right after a
--- paste carries on where that one ended.
function A.paste(value: Yanked, before?: boolean, count?: integer)
  local cursor = paw.cursor
  local inside = paw.scope and paw.scope.nest()
  local spot: types.PasteSpot = {
    rows = paw.groups.rows(),
    part = not cursor.on_master() and cursor.part_id() or nil,
    on_master = cursor.on_master(),
    beat = cursor.beat,
    nest = inside and inside.id,
    ripple = options.opt.ripple,
    time = paw.time.window(),
  }
  local pasted = api.arrange_paste(value as types.Meta, before or false, count or 1, spot)
  if pasted.part then
    cursor.set_part(pasted.part)
  elseif pasted.beat then
    cursor.set_beat(pasted.beat)
  end
  for _, said in ipairs(pasted.said) do
    paw.notify(said.text, said.warn and "warn" or nil)
  end
end

--- Move the clips that start in a region by `steps` lines of the grid,
--- each by the same ticks. The first of them moves by whole lines and
--- keeps its distance from the grid. Returns the beats that they moved,
--- or 0 when no clip starts in the region.
function A.shift(region: Region, steps: integer, only?: {integer: boolean}): number
  local moving: {types.Clip} = {}
  local anchor: integer
  for _, id in ipairs(A.parts(region)) do
    for _, c in ipairs(starting_in(id, region, only)) do
      moving[#moving + 1] = c
      local at = timegrid.tick(c.start)
      anchor = anchor and math.min(anchor, at) or at
    end
  end
  if not anchor then
    return 0
  end
  local by = motion.relative(anchor, steps) - anchor
  for _, c in ipairs(moving) do
    api.clip_set(c.id, {start = timegrid.beat(timegrid.tick(c.start) + by)})
  end
  return timegrid.beat(by)
end

--- Snap the clips that start in a region to the nearest lines of the
--- grid, and the notes in them to the lines of the piano roll's grid on
--- the song's time. It's the one edit that puts a clip that's between two
--- lines back on the grid.
function A.quantize(region: Region, only?: {integer: boolean})
  local note_lines = timegrid.window({note = true, bare = true})
  for _, id in ipairs(A.parts(region)) do
    for _, c in ipairs(starting_in(id, region, only)) do
      local start = motion.nearest(timegrid.tick(c.start))
      local finish = motion.nearest(timegrid.tick(c.start + c.length))
      -- A clip keeps one cell at least.
      if finish <= start then
        finish = motion.edge(start, 1)
      end
      api.clip_set(c.id, {start = timegrid.beat(start), length = timegrid.beat(finish - start)})
      if c.kind == "midi" then
        local snap: transform.QuantizeOptions = {time_grid = note_lines, offset = timegrid.beat(start)}
        api.clip_set_notes(c.id, transform.quantize(api.clip_notes(c.id), snap))
      end
    end
  end
end

--- Mute what a region covers, or unmute it if all of it is muted already:
--- whole parts (the parts in a folder for a folder), or the clips reaching
--- into a stretch of time.
function A.mute(region: Region, only?: {integer: boolean})
  -- A part's `mute` or a clip's `muted`, read and written by its name.
  local things: {{string: boolean}} = {}
  local field = "muted"
  local whole = region.kind == "line" and not only
  local ids = whole and paw.groups.sounding(A.parts(region)) or A.parts(region)
  for _, id in ipairs(ids) do
    if whole then
      things[#things + 1], field = paw.part(id) as {string: boolean}, "mute"
    else
      for _, c in ipairs(touching(id, region, only)) do
        things[#things + 1] = paw.clip(c.id) as {string: boolean}
      end
    end
  end
  local all = #things > 0
  for _, thing in ipairs(things) do
    all = all and thing[field]
  end
  for _, thing in ipairs(things) do
    thing[field] = not all
  end
end

--- The places in `notes` of the notes of a clip that a region covers: each
--- note for whole parts or a selection of clips (`whole`), else the notes
--- that start in its stretch of time. A note of a looped clip is in it
--- when one of its repeats starts there.
local function notes_covered(c: types.Clip, notes: {types.Note}, region: Region, whole: boolean): {integer: boolean}
  local places: {integer: boolean} = {}
  if whole or region.kind == "line" then
    for i = 1, #notes do
      places[i] = true
    end
    return places
  end
  -- Each note with its place as its id (a note can have no id), so that
  -- each repeat of a looped clip names the note that it plays.
  local placed: {types.Note} = {}
  for i, n in ipairs(notes) do
    placed[i] = with(n, {id = i as Value})
  end
  for _, n in ipairs(paw.stretch.sounding(c, placed)) do
    local start = c.start + n.start
    if start >= region.c0 - EPS and start < region.c1 - EPS then
      places[n.id] = true
    end
  end
  return places
end

--- The names of the clips that changed in words: "Bass", "Bass and Keys",
--- "Bass, Keys and Lead"; more than three names as the count of clips.
local function clips_in_words(names: {string}, count: integer): string
  if #names > 3 then
    return count .. " clips"
  elseif #names == 1 then
    return names[1]
  end
  return table.concat(names, ", ", 1, #names - 1) .. " and " .. names[#names]
end

--- Move the notes that a region covers in the MIDI clips reaching into it
--- up or down, and say how many moved, how far and in which clips. With
--- `only`, every note of the clips of that set.
function A.transpose(region: Region, semitones: integer, only?: {integer: boolean})
  local moved, changed: integer, integer = 0, 0
  -- The names of the clips that changed, each once.
  local names, named: {string}, {string: boolean} = {}, {}
  for _, id in ipairs(A.parts(region)) do
    for _, c in ipairs(touching(id, region, only)) do
      if c.kind == "midi" then
        local notes = api.clip_notes(c.id)
        local covered = notes_covered(c, notes, region, only ~= nil)
        local here = 0
        for i, n in ipairs(notes) do
          local pitch = util.clamp(n.pitch + semitones, 0, 127) as integer
          -- A note at the end of the MIDI range stays there and is not counted.
          if covered[i] and pitch ~= n.pitch then
            n.pitch, here = pitch, here + 1
          end
        end
        if here > 0 then
          api.clip_set_notes(c.id, notes)
          moved, changed = moved + here, changed + 1
          if not named[c.name] then
            named[c.name], names[#names + 1] = true, c.name
          end
        end
      end
    end
  end
  if moved == 0 then
    return paw.notify("no notes to move there", "warn")
  end
  local steps = math.abs(semitones)
  paw.notify(
    string.format(
      "moved %d note%s %s %d semitone%s in %s",
      moved,
      moved == 1 and "" or "s",
      semitones > 0 and "up" or "down",
      steps,
      steps == 1 and "" or "s",
      clips_in_words(names, changed)
    )
  )
end

--- Make one clip of the MIDI clips a part has between two beats (of those
--- in the set `only`, if given). Returns whether there was more than one
--- to join.
function A.join(part: integer, from: number, to: number, only?: {integer: boolean}): boolean
  local clips = touching(part, {c0 = from, c1 = to}, only)
  if #clips < 2 then
    return false
  end
  local same = modifiers.key(clips[1].modifiers)
  for _, c in ipairs(clips) do
    if c.kind ~= "midi" then
      error("only MIDI clips can be joined", 0)
    end
    -- A clip with another stack keeps its sound only when the stack is a
    -- transpose and a velocity change: the difference goes into its notes.
    if modifiers.key(c.modifiers) ~= same and not modifiers.reversible(c.modifiers) then
      error(c.name .. " has modifiers that a join cannot keep: :clip.render puts them into its notes", 0)
    end
  end
  -- Clips over each other (a take over a clip) join as well as clips side
  -- by side: from the first start to the last end.
  table.sort(clips, function(a: types.Clip, b: types.Clip): boolean return a.start < b.start end)
  local first, finish: types.Clip, number = clips[1], 0
  for _, c in ipairs(clips) do
    finish = math.max(finish, c.start + c.length)
  end
  local notes, controls = api.clip_notes(first.id), api.clip_controls(first.id)
  for i = 2, #clips do
    local by = clips[i].start - first.start
    -- The notes of a clip with another stack than the first's keep their
    -- sound: the difference goes into them. A note that does not play
    -- stays out.
    local up, louder = 0, function(v: integer): integer return v end
    if modifiers.key(clips[i].modifiers) ~= same then
      up = modifiers.shift(clips[i].modifiers) - modifiers.shift(first.modifiers)
      local quieter = 0
      for _, add in ipairs(modifiers.prefix(first.modifiers).velocities) do
        quieter = quieter + add
      end
      louder = function(v: integer): integer
        return util.clamp(modifiers.velocity(clips[i].modifiers, v) - quieter, 1, 127) as integer
      end
    end
    for _, n in ipairs((api.clip_notes(clips[i].id))) do
      n.start, n.pitch = n.start + by, n.pitch + up
      n.velocity = louder(n.velocity)
      if n.pitch >= 0 and n.pitch <= 127 then
        notes[#notes + 1] = n
      end
    end
    for _, move in ipairs(api.clip_controls(clips[i].id)) do
      move.start = move.start + by
      move.key = move.key and move.key + up
      if not move.key or (move.key >= 0 and move.key <= 127) then
        controls[#controls + 1] = move
      end
    end
    api.clip_remove(clips[i].id)
  end
  api.clip_set(first.id, {length = finish - first.start})
  api.clip_set_notes(first.id, notes)
  if #controls > 0 then
    api.clip_set_controls(first.id, controls)
  end
  return true
end

--- How far a region reaches in time: its own stretch, or for whole parts
--- from the start to the end of their last clip.
function A.span(region: Region): number, number
  if region.kind ~= "line" then
    return region.c0, region.c1
  end
  local finish = 0.0
  for _, id in ipairs(A.parts(region)) do
    for _, c in ipairs(api.clip_list(id)) do
      finish = math.max(finish, c.start + c.length)
    end
  end
  return 0, finish
end

-- Piano roll ------------------------------------------------------------------

--- Note ids by clip id: the notes of a selection of notes.
local type Only = {integer: {integer: boolean}}

--- Whether `only` names a note of a clip, when it names notes at all.
--- Without the clip, a note of any clip with the note's id is named.
local function named(note: types.Note, by_clip: Only, clip?: integer): boolean
  if not by_clip then
    return true
  end
  if clip then
    return by_clip[clip] ~= nil and by_clip[clip][note.id] == true
  end
  for _, ids in pairs(by_clip) do
    if ids[note.id] then
      return true
    end
  end
  return false
end

--- Whether a note (of the clip `clip`, an id) belongs to a region, and to
--- the notes `only` when they are given (a selection of notes).
function R.inside(note: types.Note, region: Region, clip?: integer, only?: Only): boolean
  if not named(note, only, clip) then
    return false
  end
  local rows = note.pitch >= region.r0 and note.pitch <= region.r1
  local time = note.start >= region.c0 - EPS and note.start < region.c1 - EPS
  if region.kind == "line" then
    return rows
  end
  if region.kind == "block" then
    return rows and time
  end
  return time
end

--- The notes of a region and the place of each among the clip's notes.
--- Only the part of the clip the region covers is asked for.
function R.notes(clip: objects.Clip, region: Region, only?: Only): {types.Note}, {integer}
  local range: objects.NoteRangeInput = {}
  if region.kind ~= "line" then
    range.from, range.to = region.c0 - 2 * EPS, region.c1
  end
  if region.kind ~= "char" then
    range.low, range.high = util.clamp(region.r0, 0, 127) as integer, util.clamp(region.r1, 0, 127) as integer
  end
  local notes, places: {types.Note}, {integer} = {}, {}
  local found, at = clip:notes(range)
  for i, n in ipairs(found) do
    if R.inside(n, region, clip.id, only) then
      notes[#notes + 1], places[#places + 1] = n, at[i]
    end
  end
  return notes, places
end

--- One clip, or the clips the roll edits, as a list of `{ clip, offset }`;
--- and whether it is one clip alone.
local function portions_of(target: Target): {Portion}, boolean
  if target.id then
    return {{clip = target as objects.Clip, offset = 0}}, true
  end
  return target as {Portion}, #target <= 1
end

--- A region in the beats of a clip `offset` beats after the first.
local function shifted(region: Region, offset: number): Region
  if offset == 0 or region.kind == "line" then
    return region
  end
  return with(region, {c0 = (region.c0 - offset) as Value, c1 = (region.c1 - offset) as Value})
end

--- A region of a clip's notes as a value for a register. Taken from
--- several clips, each note says which it came from (`clip`).
function R.yank(target: Target, region: Region, only?: Only): Yanked
  local portions, single = portions_of(target)
  local notes: {YankedNote} = {}
  for _, portion in ipairs(portions) do
    local controls = note_data.controls_of(portion.clip)
    local owner_of = #controls > 0 and note_data.owners(portion.clip.id, controls) or {}
    for _, n in ipairs((R.notes(portion.clip, shifted(region, portion.offset), only))) do
      local start = n.start + portion.offset
      local own = #controls > 0 and note_data.relative(controls, n, owner_of) or {}
      -- Whole pitches keep their place in time; anything else counts from
      -- where the region starts.
      notes[#notes + 1] = with(
        n as YankedNote,
        {
          start = (region.kind == "line" and start or start - region.c0) as Value,
          clip = (not single and portion.clip.id or nil) as Value,
          controls = (#own > 0 and own or nil) as Value,
        }
      )
    end
  end
  if not single then
    table.sort(
      notes,
      function(a: YankedNote, b: YankedNote): boolean
        if math.abs(a.start - b.start) > EPS then
          return a.start < b.start
        end
        return a.pitch < b.pitch
      end
    )
  end
  return {kind = "notes", shape = region.kind, top = region.r1, length = region.c1 - region.c0, notes = notes}
end

--- Remove a region's notes (of `only`, when given) and return them.
function R.delete(target: Target, region: Region, only?: Only): Yanked
  local value = R.yank(target, region, only)
  for _, portion in ipairs((portions_of(target))) do
    local _, places = R.notes(portion.clip, shifted(region, portion.offset), only)
    if #places > 0 then
      portion.clip:edit_notes({remove = places})
    end
  end
  return value
end

--- Where the first note of a region starts, in the beats of the first
--- clip, or nil when the region holds no note.
function R.first(target: Target, region: Region, only?: Only): number
  local first: number
  for _, portion in ipairs((portions_of(target))) do
    for _, n in ipairs((R.notes(portion.clip, shifted(region, portion.offset), only))) do
      local start = n.start + portion.offset
      if not first or start < first then
        first = start
      end
    end
  end
  return first
end

--- Change the notes of a region with `fn(note, offset)`, each note's start
--- in its own clip's beats, and `offset` how far its clip starts after the
--- first clip.
function R.each(target: Target, region: Region, fn: function(note: types.Note, offset: number), only?: Only)
  for _, portion in ipairs((portions_of(target))) do
    local notes, places = R.notes(portion.clip, shifted(region, portion.offset), only)
    local set: {objects.NoteChangeInput} = {}
    for i, n in ipairs(notes) do
      fn(n, portion.offset)
      set[i] = {
        index = places[i],
        start = n.start,
        length = n.length,
        pitch = n.pitch,
        velocity = n.velocity,
        meta = n.meta or {},
      }
    end
    if #set > 0 then
      portion.clip:edit_notes({set = set})
    end
  end
end

--- Put notes into a clip, where notes already sounding where they land give
--- way, growing it to reach `finish` (its own beats) in whole steps of
--- `note_grid` beats.
local function put(clip: objects.Clip, add: {YankedNote}, finish: number, note_grid: number)
  local remove: {integer} = {}
  local olds, places = clip:notes()
  for k, old in ipairs(olds) do
    for _, new in ipairs(add) do
      if
        old.pitch == new.pitch and old.start < new.start + new.length - EPS and old.start + old.length > new.start + EPS
      then
        remove[#remove + 1] = places[k]
        break
      end
    end
  end
  if finish > clip.length + EPS then
    clip.length = math.ceil(finish / note_grid - EPS) * note_grid
  end
  local own: {types.Control} = {}
  for _, n in ipairs(add) do
    for _, c in ipairs(note_data.placed(n.controls, n.start, n.pitch)) do
      own[#own + 1] = c
    end
    n.controls = nil
  end
  if #add > 0 or #remove > 0 then
    clip:edit_notes({remove = remove, add = add as {objects.NoteInput}})
  end
  if #own > 0 then
    local list = clip:controls()
    for _, c in ipairs(own) do
      list[#list + 1] = c
    end
    table.sort(list, function(a: types.Control, b: types.Control): boolean return a.start < b.start end)
    clip:set_controls(list as {objects.ControlInput})
  end
end

--- Put yanked notes into a clip at a beat. A stretch of time keeps its
--- pitches; a block or whole pitches go with their top at `pitch`. Notes
--- already sounding where the new ones land give way, and the clip grows if
--- they reach past its end. Returns the beat where the pasted stretch ends.
--- Given the clips the roll edits, notes yanked from one of them go back
--- into it and the rest into `into` (one of them; the first by default).
--- A clip grows in whole steps of `step` beats: the step of the editor's
--- note grid (the grid of the note editors at `paw.opt.note_zoom` when
--- not given). The second result is the count of notes pasted.
function R.paste(
  target: Target, value: Yanked, pitch: integer, beat: number, into?: Portion, step?: number
): number, integer
  if not value then
    paw.notify("nothing to paste yet", "warn")
    return
  end
  if value.kind ~= "notes" then
    paw.notify("that register holds " .. value.kind .. ", not notes", "warn")
    return
  end
  local portions, single = portions_of(target)
  into = not single and into or portions[1]
  local by_clip: {integer: Portion} = {}
  for _, portion in ipairs(portions) do
    by_clip[portion.clip.id] = portion
  end
  local adds: {Portion: {YankedNote}} = {}
  local finish: {Portion: number} = {}
  for _, n in ipairs(value.notes) do
    local portion = not single and by_clip[n.clip] or into
    local note = with(n, {})
    -- What is pasted is a note of its own, whatever it was copied from.
    note.clip, note.id = nil, nil
    if value.shape ~= "line" then
      note.start = beat + n.start
    end
    note.start = note.start - portion.offset
    if value.shape ~= "char" then
      note.pitch = (n.pitch + pitch - value.top) as integer
    end
    if note.pitch >= 0 and note.pitch <= 127 then
      adds[portion] = adds[portion] or {}
      table.insert(adds[portion], note)
      finish[portion] = math.max(finish[portion] or 0, note.start + note.length)
    end
  end
  -- Room for the whole stretch that was yanked, not only the notes in it.
  if value.shape ~= "line" and adds[into] then
    finish[into] = math.max(finish[into], beat - into.offset + value.length)
  end
  local pasted = 0
  for _, portion in ipairs(portions) do
    if adds[portion] then
      put(portion.clip, adds[portion], finish[portion], step or timegrid.step("note"))
      pasted = pasted + #adds[portion]
    end
  end
  paw.notify(pasted == 1 and "pasted 1 note" or "pasted " .. pasted .. " notes")
  return value.shape == "line" and beat or beat + value.length, pasted
end

return M
