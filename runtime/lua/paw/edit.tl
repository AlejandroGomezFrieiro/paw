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
local written = require("paw.written")
local modifiers = require("paw.modifiers")
local timegrid = require("paw.timegrid")
local motion = require("paw.motion")
local note_data = require("paw.note_data")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type registers = require("paw.keymap.registers")
local type objects = require("paw.objects")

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

--- Note ids by clip id: the notes of a selection of notes.
local type Only = {integer: {integer: boolean}}

local record M
  type Region = Region
  type Yanked = Yanked
  type Piece = Piece
  type Pieces = Pieces
  type YankedNote = YankedNote
  type Portion = Portion
  type Target = Target
  type Only = Only
  arrange: A
  roll: R
  pieces_span: function(value: Pieces): number
  say_pieces: function(landed: integer, total: integer, span: number)
end
M.arrange, M.roll = A, R

--- The beats from the start of the first piece of `value` to the end of
--- its last piece: the stretch that a paste of the pieces fills.
function M.pieces_span(value: Pieces): number
  return api.pieces_span(value as types.RegisterPieces)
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

--- A region of the window as the beats of the part `id` hold it. A part
--- open in place shows the beats of its subproject later by the shift of
--- its block, and only inside the block: the region is moved by the shift
--- of the block at its start and cut to the block. A region that starts
--- outside each block of the part is empty. Any other part keeps the region.
local function in_part(id: integer, region: Region): Region
  local shown = false
  for _, block in ipairs(paw.groups.row_map().places) do
    if block.part == id then
      shown = true
      if region.c0 >= block.from and region.c0 < block.to then
        return with(
          region, {c0 = (region.c0 - block.shift) as Value, c1 = (math.min(region.c1, block.to) - block.shift) as Value}
        )
      end
    end
  end
  return shown and with(region, {c1 = region.c0 as Value}) or region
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
    ids = util.sorted_ids(only)
  end
  api.arrange_clear(part, from, to, ids, paw.time.window())
end

--- Move every clip of a part that starts at or after `from` by `by` beats,
--- and the points of its automation lanes. With `by` below 0, the points
--- from `from + by` up to `from` go, and the last of them moves to
--- `from + by`, so that the value after the cut stays.
function A.ripple(part: integer, from: number, by: number)
  api.arrange_ripple(part, from, by)
end

--- `paw.opt.ripple` as a mode: "off", "parts" or "all".
function A.ripple_mode(): types.RippleMode
  return options.opt.ripple as types.RippleMode
end

--- After `A.ripple` moved the parts `parts` of an edit, move the rest of
--- the timeline of the window as `mode` (else `paw.opt.ripple`) says. With
--- "all", or when `parts` are every part of the timeline, the other parts,
--- the marks, the regions, the tempo changes and the time signatures move
--- too. Gives whether they moved.
function A.ripple_timeline(parts: {integer}, from: number, by: number, mode?: types.RippleMode): boolean
  local win = paw.scope and paw.scope.window()
  return api.arrange_ripple_timeline(win and win.id or 0, parts, from, by, mode or A.ripple_mode())
end

--- What stays behind when an edit of time cuts the clips of `parts` at the
--- beats `edges`, as the end of a message, or "" when nothing does. The
--- core does not know the times in the data that extensions keep on a clip
--- (its `meta`, such as the marks of a score), so a piece cut from the
--- clip does not get it. Ask before the edit.
function A.left_words(parts: {integer}, edges: {number}): string
  local count = 0
  for _, part in ipairs(parts) do
    for _, c in ipairs(api.clip_list(part)) do
      local cut = false
      for _, edge in ipairs(edges) do
        cut = cut or (edge > c.start + EPS and edge < c.start + c.length - EPS)
      end
      if cut and c.meta and next(c.meta) then
        count = count + 1
      end
    end
  end
  if count == 0 then
    return ""
  end
  return string.format(
    ". What extensions store on %s, such as the marks of a score, did not go to the pieces cut from %s",
    util.amount(count, "clip"),
    count == 1 and "it" or "them"
  )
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
      local inside = in_part(id, region)
      for _, c in ipairs(starting_in(id, inside, only)) do
        local p = api.clip_piece(c.id, c.start, c.start + c.length, false, paw.time.window()) as ClipSnapshot
        p.start = p.start - inside.c0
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
    local inside = in_part(id, region)
    rows[i] = A.copy(id, inside.c0, inside.c1)
  end
  return {kind = "range", length = region.c1 - region.c0, rows = rows}
end

--- Remove a region and return what it held. Whole parts go; a stretch of
--- time leaves a gap, or with `paw.opt.ripple` what follows moves up
--- (`A.ripple`, `A.ripple_timeline`). With
--- `only`, the clips of that set go.
function A.delete(region: Region, only?: {integer: boolean}): Yanked
  local value = A.yank(region, only)
  local rippled: {integer} = {}
  for _, id in ipairs(A.parts(region)) do
    local inside = in_part(id, region)
    if only then
      for _, c in ipairs(starting_in(id, inside, only)) do
        api.clip_remove(c.id)
      end
    elseif region.kind == "line" then
      api.part_remove(id)
    else
      A.clear(id, inside.c0, inside.c1)
      if A.ripple_mode() ~= "off" then
        A.ripple(id, inside.c1, inside.c0 - inside.c1)
        rippled[#rippled + 1] = id
      end
    end
  end
  if #rippled > 0 then
    A.ripple_timeline(rippled, region.c1, region.c0 - region.c1)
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
  local win = paw.scope and paw.scope.window()
  local spot: types.PasteSpot = {
    window = win and win.id or 0,
    part = not cursor.on_master() and cursor.part_id() or nil,
    on_master = cursor.on_master(),
    beat = cursor.beat,
    ripple = A.ripple_mode(),
  }
  local pasted = api.arrange_paste(value as types.Meta, before or false, count or 1, spot)
  if pasted.part then
    cursor.set_part(pasted.part)
  elseif pasted.beat then
    cursor.set_beat(pasted.beat)
  end
  local at = before and not pasted.part and " at " .. paw.time.at_text(spot.beat) or ""
  for i, said in ipairs(pasted.said) do
    paw.notify(said.text .. (i == 1 and not said.warn and at or ""), said.warn and "warn" or nil)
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
  local note_lines = timegrid.window({note = true, bare = true, exact = true})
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
        written.settle(c.id)
        local snap: transform.QuantizeOptions = {time_grid = note_lines, offset = timegrid.beat(start)}
        local notes = api.clip_notes(c.id)
        api.clip_set_notes(c.id, written.played(notes, transform.quantize(notes, snap)))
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
  return #names > 3 and count .. " clips" or util.listed(names, 3)
end

--- Move the notes that a region covers in the MIDI clips reaching into it
--- up or down, and say how many moved, how far and in which clips. With
--- `only`, every note of the clips of that set.
function A.transpose(region: Region, semitones: integer, only?: {integer: boolean})
  local moved, changed: integer, integer = 0, 0
  -- The names of the clips that changed, each once.
  local names, named: {string}, {string: boolean} = {}, {}
  for _, id in ipairs(A.parts(region)) do
    local inside = in_part(id, region)
    for _, c in ipairs(touching(id, inside, only)) do
      if c.kind == "midi" then
        local notes = api.clip_notes(c.id)
        local covered = notes_covered(c, notes, inside, only ~= nil)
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

--- The notes of a selection of notes as the kernel takes them.
local function chosen(only?: Only): {types.ChosenNotes}
  if not only then
    return nil
  end
  local out: {types.ChosenNotes} = {}
  for _, clip in ipairs(util.sorted_ids(only)) do
    local ids = only[clip]
    local notes: {integer} = {}
    for _, id in ipairs(util.sorted_ids(ids)) do
      if ids[id] then
        notes[#notes + 1] = id
      end
    end
    out[#out + 1] = {clip = clip, notes = notes}
  end
  return out
end

--- For each note of `notes`, in order, whether it belongs to a region (and
--- to the notes `only` when they are given, a selection of notes). `clip`
--- is the id of their clip. One call of the kernel answers for all of them.
--- The rule is the kernel's (`NoteRegion::picks`).
function R.inside_each(notes: {types.Note}, region: Region, clip?: integer, only?: Only): {boolean}
  return api.roll_inside_each(region as types.NoteRegion, notes as {types.NoteAt}, clip, chosen(only))
end

--- A clip as the kernel's edits of notes take it: how many beats after the
--- first clip it starts, and the shift (`Clip:shifted`) and the refusal
--- (`Clip:locked`) of its handle.
local function roll_clip(clip: objects.Clip, offset: number): types.RollClip
  return {
    clip = clip.id,
    offset = offset,
    shift = rawget(clip as {string: integer}, "shift"),
    refusal = rawget(clip as {string: string}, "refusal"),
  }
end

--- One clip, or the clips the roll edits, as a list of `{ clip, offset }`.
local function portions_of(target: Target): {Portion}
  if target.id then
    return {{clip = target as objects.Clip, offset = 0}}
  end
  return target as {Portion}
end

--- The clips of `target` (one clip, or the clips that the roll edits) as
--- the kernel's edits of notes take them: `{ clip, offset, shift,
--- refusal }` each.
function R.clips(target: Target): {types.RollClip}
  local out: {types.RollClip} = {}
  for i, portion in ipairs(portions_of(target)) do
    out[i] = roll_clip(portion.clip, portion.offset)
  end
  return out
end

--- The notes of a region and the place of each among the clip's notes,
--- at the pitches the clip's handle shows (`Clip:shifted`).
function R.notes(clip: objects.Clip, region: Region, only?: Only): {types.Note}, {integer}
  return api.roll_notes(roll_clip(clip, 0), region as types.NoteRegion, chosen(only))
end

--- A region of a clip's notes as a value for a register. Taken from
--- several clips, each note says which it came from (`clip`). Each note
--- keeps its own controller moves (`controls`). The rule is the kernel's
--- (crates/paw-core/src/session/roll_notes.rs).
function R.yank(target: Target, region: Region, only?: Only): Yanked
  return api.roll_yank(R.clips(target), region as types.NoteRegion, chosen(only)) as Yanked
end

--- Remove a region's notes (of `only`, when given) and return them. A clip
--- that refuses the edit (`Clip:locked`) stops it with its reason, and no
--- note goes.
function R.delete(target: Target, region: Region, only?: Only): Yanked
  local value, refused = api.roll_delete(R.clips(target), region as types.NoteRegion, chosen(only))
  if refused then
    error(refused, 0)
  end
  return value as Yanked
end

--- Where the first note of a region starts, in the beats of the first
--- clip, or nil when the region holds no note.
function R.first(target: Target, region: Region, only?: Only): number
  local first: number
  for _, clip in ipairs(R.clips(target)) do
    for _, n in ipairs((api.roll_notes(clip, region as types.NoteRegion, chosen(only)))) do
      local start = n.start + clip.offset
      if not first or start < first then
        first = start
      end
    end
  end
  return first
end

--- Have the written places of the notes of a target known, before a command
--- that moves them or changes their lengths (`paw.written.settle`).
function R.settle(target: Target)
  for _, portion in ipairs(portions_of(target)) do
    written.settle(portion.clip.id)
  end
end

--- Change the notes of a region with `fn(note, offset)`, each note's start
--- in its own clip's beats, and `offset` how far its clip starts after the
--- first clip.
function R.each(target: Target, region: Region, fn: function(note: types.Note, offset: number), only?: Only)
  local ids = chosen(only)
  for _, portion in ipairs(portions_of(target)) do
    local notes, places = api.roll_notes(roll_clip(portion.clip, portion.offset), region as types.NoteRegion, ids)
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

--- Put yanked notes into a clip at a beat. A stretch of time keeps its
--- pitches; a block or whole pitches go with their top at `pitch`. Notes
--- already sounding where the new ones land give way, and the clip grows if
--- they reach past its end. Returns the beat where the pasted stretch ends.
--- Given the clips the roll edits, notes yanked from one of them go back
--- into it and the rest into `into` (one of them; the first by default).
--- A clip grows in whole steps of `step` beats: the step of the editor's
--- note grid (the grid of the note editors at `paw.opt.note_zoom` when
--- not given). The second result is the count of notes pasted. A clip
--- that refuses the edit (`Clip:locked`) stops it with its reason.
function R.paste(
  target: Target, value: Yanked, pitch: integer, beat: number, into?: Portion, step?: number
): number, integer
  local put = api.roll_put(
    R.clips(target), value as types.Meta, pitch, beat, into and into.clip.id, step or timegrid.step("note")
  )
  if put.refused then
    error(put.refused, 0)
  end
  paw.notify(put.said.text, put.said.warn and "warn" or nil)
  if not put.finish then
    return nil
  end
  return put.finish, put.pasted
end

return M
