-- Takes: several versions of what a clip plays, one of them playing.
--
-- Recording with the loop on goes round it, and every time round becomes a
-- take of one clip over the loop; the last is the one that plays. Sound
-- recorded over sound clips becomes their newest take (`M.record_over`).
-- Any clip can be given takes by hand as well (`:take.new`).
--
--   ]t and [t             -- the next take of the clip under the cursor, the one before
--   :take 2               -- play the second; over a stretch, comp it on each part (see below)
--   :take.list            -- choose from a list
--   :take.new             -- keep what the clip plays as a take and carry on in a copy
--   :take.remove          -- throw the playing take away
--   :take.keep            -- throw the others away
--   :take.explode         -- every take as a clip on a part of its own
--
-- All but `:take.new` and `:take.explode` act on every clip with takes of a
-- visual selection, in one undo step.
--
-- Comping, choosing the best of each take: cut the clip where the choice
-- changes (`S`, or select a stretch of time and say `:take 2`, which cuts
-- at its ends) and choose a take for each piece. Every piece keeps all the
-- takes, lined up, so a cut can be moved and a choice changed later.
-- `M.comp(part, take, from, to)` does it in one go, and joins pieces side
-- by side that then play the same take back into one where that is exact.
--
-- Take lanes: a part can show its takes as rows under its clips
-- (`:take.lanes`, `zt`), row k holding take k of every clip of the part
-- that has takes, each over the clip's own stretch of time, so that the
-- pieces of a comp line up into lanes. In the window a drag across row k
-- makes take k play over that stretch (`paw.frontend.act.comp`). Which
-- parts show them is kept for the session, like open automation lanes,
-- not in the project.
--
--   :take.lanes, zt       -- show or hide the take lanes of the cursor's part
--   za                    -- the same on a clip with takes in no fold; on a take lane, hide them
--   j k                   -- go onto a take lane and off it, as onto other rows
--   ] [ on a take lane    -- the next take plays the piece under the cursor, the one before
--   \c on a take lane     -- the take of the lane plays over the selection, or in the piece
--   :take.comp 2          -- the same with take 2
--   K                     -- the take that plays, its seed and the pieces of the comp
--
-- The pieces that a comp cuts of a MIDI clip keep the id of the comp
-- (`comp`, `M.start_comp`). A note that goes across an edge where a piece
-- meets the next piece of the same comp plays whole, from the take where
-- it starts, to the end of the run of pieces that touch
-- (`paw.notes.as_played`, `paw.api.clip_notes_reach`). A gap, a trim, a
-- delete and the outer end of a comp cut it. Its own moves (those with its
-- key that the kernel's owner rule gives it, `paw.api.control_owners`) stay
-- in its piece and play as far as it does.
--
-- A derived take is one that a producer made (`M.derive`): its entry has a
-- `provenance` (the producer, its version and params, the clips that it
-- read, the hash of their content then, and the seed). The kernel refuses
-- each edit of its content; `M.render` makes a source take of it. Whether
-- it is fresh, stale or absent is computed (`M.freshness`), never saved.
--
-- Where they are kept: in the kernel (`Clip::takes`, `crates/paw-core/src/model/takes.rs`).
-- `paw.api.clip_get` gives the names of the takes and which plays
-- (`clip.takes`), without what they hold; `paw.api.clip_take` gives what one
-- take holds, and `paw.api.clip_take_select` makes another take play by a
-- swap in the kernel, so a clip of many notes changes take at once.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local songmaster = require("paw.songmaster")
local command = require("paw.command")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type partial = require("paw.partial")
local type KeymapModule = require("paw.keymap")
local type SelectionModule = require("paw.selection")
local type LanesModule = require("paw.lanes")
local objects = require("paw.objects")
local type CursorModule = require("paw.cursor")
local type EditModule = require("paw.edit")
local producers = require("paw.producers")
local util = require("paw.util")

--- How a producer made a derived take: the producer, its version and
--- params, the clips that it read (`inputs`), the hash of their content
--- then (`source`), and the seed. A derived take is kept, not edited:
--- `:lane.render` makes a source take of it.
local type Provenance = types.TakeProvenance

--- A take of a clip as `paw.api.clip_get` gives it: its name, and its
--- provenance when a producer made it.
local type Take = types.TakeEntry

--- The takes of a clip as `paw.api.clip_get` gives them: which plays, and
--- the list.
local type Takes = types.ClipTakes

--- What a take plays, as the clip would hold it (`paw.api.clip_take`):
--- `notes` and `controls` for notes, `file`, `offset` and `gain` for sound.
local type Content = types.TakeContent

--- A clip: its id, or the clip (`paw.api.clip_get`, `paw.clip`).
local type ClipRef = integer | types.Clip

--- A part: its id, or the part itself (`paw.part`).
local type PartRef = integer | contracts.PartHandle

--- A value that `copy` passes on and never reads.
local record Value
end

--- A note or a controller move: what `same_moved` compares of each.
local record Item
  start: number
  pitch: integer
  length: number
  velocity: integer
  type: types.ControlType
  number: integer
  value: number
end

-- What this module reads of `paw`, which paw/init.lua makes.
local record Moved
  offset: number
  loop_start: number
  shift: number
end
local record Stretch
  carry: function(c: types.Clip, snap: objects.ClipSnapshot, by: number): Moved
  moved: function(c: types.Clip, by: number): Moved
  file_seconds: function(c: types.Clip, beats: number, at?: number): number
  file_at: function(c: types.Clip, by: number): number
end

--- `paw.pick` (paw/pick.tl), the part of it that this module calls: opening
--- a picker.
local record Pick
  metamethod __call: function<T>(self: Pick, spec: contracts.PickSource<T>)
end

local record Paw is partial.Paw
  selection: SelectionModule
  keymap: KeymapModule
  pick: Pick
  lanes: LanesModule
  stretch: Stretch
  edit: EditModule
  cursor: CursorModule
  time: objects.Time
  add_part: function(opts?: objects.PartInput): objects.Part
  restore_clip: function(snap: objects.ClipSnapshot, part: integer | objects.Part): objects.Clip
end
local paw = (_G as {string: Paw}).paw

local type Context = command.Context
local type Result = command.Result

local record M
  type Take = Take
  type Provenance = Provenance
  --- What `M.derive` takes besides the clip, the producer and the params:
  --- `from`, the clip or the clips that the producer reads, `seed`, and
  --- `name`, the name of the new take.
  record DeriveOptions
    from: integer | {integer}
    seed: integer
    name: string
  end
  type Takes = Takes
  type Content = Content
  --- Keys as the user types them, for the messages: the keymap sets it
  --- (paw/defaults/keys.lua), as this module is under it.
  key_name: function(keys: string): string
  type ClipRef = ClipRef
end

local EPS = 1e-9

local function copy<T>(t: T): T
  local out: {string: Value} = {}
  for k, v in pairs(t as {string: Value}) do
    out[k] = v
  end
  return out as T
end

local function clip_of(clip: ClipRef): types.Clip
  if clip is types.Clip then
    return clip
  end
  return objects.read_clip(clip)
end

--- The takes of a clip: { active, list = { { name }, ... } }, or nil for a
--- clip that has only what it plays.
function M.of(clip: ClipRef): Takes
  return clip_of(clip).takes
end

--- How many takes a clip has (1 without any others), and which plays.
function M.count(clip: ClipRef): integer, integer
  local takes = M.of(clip)
  if not takes then
    return 1, 1
  end
  return #takes.list, takes.active
end

--- True if the name of a clip comes from its takes: the name of the take
--- that plays, or of the recording ("take 1" for "take 1.2").
function M.named_by_take(c: types.Clip, takes?: Takes): boolean
  takes = takes or M.of(c)
  local name = takes and takes.list[takes.active] and takes.list[takes.active].name
  if not name then
    return false
  end
  return c.name == name or c.name == (name:gsub("%.%d+$", "")) or c.name == (name:gsub(" %d+$", ""))
end

--- Play take `index` of a clip. One undo step. Returns the take's name.
function M.select(id: integer, index: integer): string
  local c = api.clip_get(id)
  local takes = M.of(c)
  if not takes then
    error("the clip has no other takes", 2)
  end
  index = math.floor(index)
  if not takes.list[index] then
    error("the clip has " .. #takes.list .. " takes", 2)
  end
  if index == takes.active then
    return takes.list[index].name
  end
  api.clip_take_select(id, index)
  -- A clip named after its recording ("take 1", its takes "take 1.1" and
  -- "take 1.2") or after the take it played is named after the take it
  -- plays now: a piece of a comp says which take it is. A name of the
  -- user's own stays.
  if takes.list[index].name and M.named_by_take(c, takes) then
    api.clip_set(id, {name = takes.list[index].name})
  end
  return takes.list[index].name
end

--- Step through a clip's takes, round and round.
function M.step(id: integer, by: integer): string
  local n, active = M.count(id)
  if n < 2 then
    return nil
  end
  return M.select(id, (active - 1 + by) % n + 1)
end

--- Keep the sound of the clip as a take, and continue in a copy of it. The
--- copy becomes the take that plays. Use it to try a variation. Returns its number.
function M.new(id: integer, name?: string): integer
  local c = api.clip_get(id)
  local n = M.count(c)
  return api.clip_take_new(id, c.name .. " 1", name or (c.name .. " " .. (n + 1)))
end

--- Discard a take: by default the take that plays. Then the take before it
--- plays. With one take left, the clip becomes a clip without takes again.
function M.remove(id: integer, index?: integer)
  local takes = M.of(api.clip_get(id))
  if not takes then
    error("the clip has no other takes", 2)
  end
  index = index or takes.active
  if not takes.list[index] then
    error("the clip has " .. #takes.list .. " takes", 2)
  end
  if index == takes.active then
    M.select(id, index > 1 and index - 1 or 2)
  end
  api.clip_take_remove(id, index)
end

--- Throw away every take but the one that plays.
function M.keep(id: integer)
  if M.of(api.clip_get(id)) then
    api.clip_takes_set(id, nil)
  end
end

--- Move the notes of a clip's other takes by `by` beats, as its own are
--- moved when its start is trimmed or its content slipped.
function M.shift(id: integer, by: number)
  if M.of(api.clip_get(id)) then
    api.clip_takes_shift(id, by)
  end
end

--- The provenance of take `index` of a clip (by default the take that
--- plays): how a producer made it, as the kernel keeps it. Nil for a
--- source take, and for a clip that has no other takes.
function M.provenance(clip: ClipRef, index?: integer): Provenance
  local takes = M.of(clip)
  local entry = takes and takes.list[index or takes.active]
  return entry and entry.provenance or nil
end

--- Whether take `index` of a clip (by default the take that plays) is what
--- its producer makes now: "fresh", "stale" when a clip that it read
--- changed or is gone, or "absent" when its producer is not defined. Nil
--- for a source take, and for a clip that has no other takes.
function M.freshness(clip: ClipRef, index?: integer): types.TakeFreshness
  local c = clip_of(clip)
  local takes = M.of(c)
  local at = takes and (index or takes.active)
  if not (at and takes.list[at] and takes.list[at].provenance) then
    return nil
  end
  return api.clip_take_freshness(c.id, at)
end

--- True when take `index` of a clip (by default the take that plays) is a
--- derived take whose inputs changed since its producer read them.
function M.stale(clip: ClipRef, index?: integer): boolean
  return M.freshness(clip, index) == "stale"
end

--- Make a source take of the derived take that a clip plays: a copy of it
--- that plays and can be edited, and that keeps the provenance of the
--- derived take as `rendered`. The derived take stays. One undo step.
--- Returns the number of the new take.
function M.render(id: integer): integer
  local takes = M.of(id)
  local entry = takes and takes.list[takes.active]
  if not (entry and entry.provenance) then
    error("the clip plays a source take: only a derived take is rendered", 0)
  end
  return api.clip_take_render(id, (entry.name or ("take " .. takes.active)) .. " render")
end

--- Cut the provenance of take `index` of a clip (by default the take that
--- plays): a derived take becomes a source take, and a rendered take
--- forgets where it came from. One undo step. Returns the kind of the
--- producer that made it.
function M.detach(id: integer, index?: integer): string
  local takes = M.of(id)
  return api.clip_take_detach(id, index or (takes and takes.active) or 1)
end

--- A clip's takes in a few characters, for its label: "2/4", or nil.
function M.badge(c: types.Clip): string
  local takes = M.of(c)
  return takes and (takes.active .. "/" .. #takes.list) or nil
end

--- What take `index` of a clip plays, as the clip would have it if that
--- take were selected. For sound, it is `{ file, offset, gain }`, with the
--- offset of the start of the clip in the file. For notes, it is
--- `{ notes, controls }`, counted from the start of the clip. The take that
--- plays is the content of the clip.
function M.content(clip: ClipRef, index: integer): Content
  local c = clip_of(clip)
  local takes = M.of(c)
  if not takes or index == takes.active or not takes.list[index] then
    if c.kind == "audio" then
      return {file = c.file, offset = c.offset, gain = c.gain}
    end
    return {notes = api.clip_notes(c.id), controls = c.control_count > 0 and api.clip_controls(c.id) or {}}
  end
  local content = api.clip_take(c.id, index).content
  if c.kind ~= "audio" then
    content.notes, content.controls = content.notes or {}, content.controls or {}
  end
  return content
end

--- Make a derived take of clip `clip` with the producer `producer` (of
--- tier kernel), from the clips of `opts.from` and the values `params`.
--- The job starts in the next turn and runs in the steps of the turns
--- (`paw.producers`). When it ends, the clip gets the new take, which
--- plays, as one undo step. Gives the job.
function M.derive(clip: ClipRef, producer: string, params?: types.Meta, opts?: M.DeriveOptions): producers.Job
  local c = clip_of(clip)
  local spec = producers.get(producer)
  if not spec then
    error(string.format("no producer `%s` is defined", tostring(producer)), 2)
  end
  opts = opts or {}
  local from = opts.from
  local inputs: {integer} = {}
  if from is integer then
    inputs[1] = from
  elseif from then
    inputs = from
  end
  local contents: {types.TakeContent} = {}
  for i, id in ipairs(inputs) do
    contents[i] = M.content(id, nil)
  end
  local made: Provenance = {
    producer = producer,
    version = spec.version,
    params = params,
    inputs = inputs,
    source = api.clips_hash(inputs),
    seed = opts.seed,
  }
  local run: contracts.ProducerRun = {inputs = contents, input = contents[1], params = params or {}, seed = opts.seed}
  return producers.start(
    producer,
    run,
    function(output: types.TakeContent)
      local now = api.clip_get(c.id)
      local takes = M.of(now)
      local list: {types.TakeData} = {}
      if takes then
        for i, entry in ipairs(takes.list) do
          list[i] = {name = entry.name, provenance = entry.provenance, rendered = entry.rendered, from = i}
        end
      else
        list[1] = {name = now.name, from = 1}
      end
      output.kind = output.kind or now.kind
      list[#list + 1] = {
        name = opts.name or string.format("%s %d", producer, #list + 1), provenance = made, content = output
      }
      api.clip_takes_set(c.id, {active = #list, list = list})
    end
  )
end

--- Each take as a separate clip, on new parts below the part of the clip,
--- one take on each part. The clip keeps the take that plays. Returns the parts.
function M.explode(id: integer): {contracts.PartHandle}
  local c = api.clip_get(id)
  local takes = M.of(c)
  if not takes then
    error("the clip has no other takes", 2)
  end
  local part = api.part_get(c.part)
  local out, at: {contracts.PartHandle}, integer = {}, part.index
  for i, entry in ipairs(takes.list) do
    if i ~= takes.active then
      at = at + 1
      local t = paw.add_part({name = entry.name or (part.name .. " take " .. i), index = at})
      local snap: objects.ClipSnapshot = {
        name = entry.name or c.name, start = c.start, length = c.length, kind = c.kind
      }
      -- Each plays as the clip does: stretched, shifted, looped.
      paw.stretch.carry(c, snap, 0)
      local content = M.content(c, i)
      if c.kind == "audio" then
        snap.file, snap.offset, snap.gain = content.file, content.offset, content.gain or 0
        snap.fade_in, snap.fade_out = c.fade_in, c.fade_out
      else
        snap.notes, snap.controls = content.notes, content.controls
      end
      paw.restore_clip(snap, t)
      out[#out + 1] = t
    end
  end
  M.keep(id)
  return out
end

local SILENT: types.Peak = {0, 0, 0}

--- Whether the file time of a clip is a straight line of its beats from
--- `from` to `to`, as it is where no tempo change or warp marker is inside.
local function straight(c: types.Clip, from: number, to: number): boolean
  local first = paw.stretch.file_at(c, from)
  local step = (paw.stretch.file_at(c, to) - first) / 4
  for i = 1, 3 do
    if math.abs(paw.stretch.file_at(c, from + (to - from) * i / 4) - first - step * i) > 1e-9 then
      return false
    end
  end
  return true
end

--- `count` peaks of `file` over `seconds` from `offset`. A part before the
--- start of the file is silent, so the peaks of a take whose offset is before
--- the clip's start do not move earlier.
local function file_peaks(file: string, offset: number, seconds: number, count: integer): {types.Peak}
  local silent = 0
  if offset < 0 then
    silent = math.min(count, math.floor(count * -offset / seconds + 1e-9))
  end
  local out: {types.Peak} = {}
  for i = 1, silent do
    out[i] = SILENT
  end
  if silent == count then
    return out
  end
  local from = math.max(0, offset)
  local rest = seconds * (count - silent) / count
  local ok, got = pcall(api.media_peaks, file, from, rest, count - silent)
  local sound = ok and got as {types.Peak} or {}
  if #sound == 0 then
    return {}
  end
  for i, p in ipairs(sound) do
    out[silent + i] = p
  end
  return out
end

--- The sound of file `content` for the beats `from` to `to` of clip `c`, as
--- `n` equal stretches of them: the file time of each stretch is the
--- clip's own (`paw.stretch.file_at`), moved to the take's offset. The range
--- is split where the file time is not a straight line of the beats (a tempo
--- change or a warp marker), and each straight part is one call.
local function take_stretches(c: types.Clip, content: Content, from: number, to: number, n: integer): {types.Peak}
  local lead = content.offset - c.offset
  local width = (to - from) / n
  local out: {types.Peak} = {}
  local function segment(i: integer, j: integer)
    local a, b = from + (i - 1) * width, from + j * width
    if i < j and not straight(c, a, b) then
      local middle = math.floor((i + j) / 2)
      segment(i, middle)
      segment(middle + 1, j)
      return
    end
    local start = paw.stretch.file_at(c, a) + lead
    local got = file_peaks(content.file, start, paw.stretch.file_at(c, b) + lead - start, j - i + 1)
    for k = i, j do
      out[k] = got[k - i + 1] or SILENT
    end
  end
  segment(1, n)
  return out
end

--- The waveform of take `index` of an audio clip, as `n` `{ min, max, rms }`
--- across the beats `from` to `to` of the clip (all of it when not given),
--- as `paw.api.clip_peaks` gives the clip's. The take that plays is the
--- clip's own waveform, stretched. Another take is its file, stretched in
--- time as the clip stretches it, and repeated as a looped clip repeats. A
--- point is the sound that starts in its stretch of beats, and silence
--- outside the clip. Nothing for a missing file.
function M.peaks(clip: ClipRef, index: integer, n: integer, from?: number, to?: number): {types.Peak}
  local c = clip_of(clip)
  local takes = M.of(c)
  if not takes or index == takes.active then
    local ok, peaks = pcall(api.clip_peaks, c.id, n, from, to)
    return ok and peaks as {types.Peak} or {}
  end
  from, to = from or 0, to or c.length
  if n < 1 or to <= from then
    return {}
  end
  local content = M.content(c, index)
  local gain = 10 ^ ((content.gain or 0) / 20)
  local width = (to - from) / n
  local peaks: {types.Peak} = {}
  if c.loop and c.loop_length then
    local seconds = paw.stretch.file_seconds(c, to - from, c.start + from)
    local period = paw.stretch.file_seconds(c, c.loop_length)
    local lead = c.loop_start / c.loop_length * period
    local per = math.max(1, math.min(4096, math.ceil(n * period / seconds)))
    local repeat_peaks = file_peaks(content.file, content.offset + lead, period, per)
    if #repeat_peaks == 0 then
      return {}
    end
    for i = 1, n do
      local middle = from + (i - 0.5) * width
      if middle < 0 or middle > c.length then
        peaks[i] = SILENT
      else
        local at = paw.stretch.file_seconds(c, middle)
        local phase = ((at - lead) % period) / period
        peaks[i] = repeat_peaks[math.min(#repeat_peaks, math.floor(phase * #repeat_peaks) + 1)]
      end
    end
  else
    local first = math.max(1, math.ceil((0 - from) / width - 1e-9) + 1)
    local last = math.min(n, math.floor((c.length - from) / width + 1e-9))
    for i = 1, n do
      peaks[i] = SILENT
    end
    local function fill(i: integer, j: integer)
      local lo, hi = math.max(from + (i - 1) * width, 0), math.min(from + j * width, c.length)
      if hi > lo then
        for k, p in ipairs(take_stretches(c, content, lo, hi, j - i + 1)) do
          peaks[i + k - 1] = p
        end
      end
    end
    if first > last then
      for i = 1, n do
        fill(i, i)
      end
    else
      for i = 1, first - 1 do
        fill(i, i)
      end
      fill(first, last)
      for i = last + 1, n do
        fill(i, i)
      end
    end
  end
  local out: {types.Peak} = {}
  for i, p in ipairs(peaks) do
    out[i] = {p[1] * gain, p[2] * gain, p[3] * gain}
  end
  return out
end

-- Comping --------------------------------------------------------------------------

--- Whether two lists of notes or controller moves are the same, the first
--- moved by `by` beats.
local function same_moved(xs: {Item}, ys: {Item}, by: number): boolean
  local x, y = xs or {}, ys or {}
  if #x ~= #y then
    return false
  end
  local function key(item: Item, shift: number): string
    return string.format(
      "%.6f|%s|%s|%s|%s|%s",
      item.start + shift,
      tostring(item.pitch),
      tostring(item.length),
      tostring(item.velocity),
      tostring(item.type or item.number),
      tostring(item.value)
    )
  end
  local a, b: {string}, {string} = {}, {}
  for i, item in ipairs(x) do
    a[i] = key(item, by)
  end
  for i, item in ipairs(y) do
    b[i] = key(item, 0)
  end
  table.sort(a)
  table.sort(b)
  for i = 1, #a do
    if a[i] ~= b[i] then
      return false
    end
  end
  return true
end

--- Whether looped clip `b` carries on `a`'s repeats where `a` ends: the
--- same loop, turned on as far as `a` is long (see `paw.stretch.moved`),
--- and for notes the same notes, every take's too.
local function loop_continues(a: types.Clip, b: types.Clip, ta: Takes): boolean
  if not (a.loop and b.loop) or math.abs(a.loop_length - b.loop_length) > 1e-9 then
    return false
  end
  local m = paw.stretch.moved(a, a.length)
  if math.abs(m.loop_start - b.loop_start) > 1e-6 then
    return false
  end
  if a.kind == "audio" then
    for i = 1, #ta.list do
      local x, y = M.content(a, i), M.content(b, i)
      if x.file ~= y.file or math.abs((x.gain or 0) - (y.gain or 0)) > 1e-9 then
        return false
      end
    end
    return math.abs(m.offset - b.offset) < 1e-6
  end
  if not same_moved(api.clip_notes(a.id) as {Item}, api.clip_notes(b.id) as {Item}, m.shift) then
    return false
  end
  if
    (a.control_count > 0 or b.control_count > 0)
    and not same_moved(api.clip_controls(a.id) as {Item}, api.clip_controls(b.id) as {Item}, m.shift)
  then
    return false
  end
  for i = 1, #ta.list do
    if i ~= ta.active then
      local x, y = M.content(a, i), M.content(b, i)
      if not same_moved(x.notes as {Item}, y.notes as {Item}, m.shift) then
        return false
      end
      if not same_moved(x.controls as {Item}, y.controls as {Item}, m.shift) then
        return false
      end
    end
  end
  return true
end

--- Whether clip `b` carries straight on from clip `a`: side by side on the
--- part, alike in kind, name and mute, playing the same take of the same
--- list, stretched, shifted and looped alike, and for sound every take
--- lined up across the join (the same file, gain and place in it), so that
--- one clip in their place plays just what the two did. Looped clips join
--- where the second carries on the first's repeats.
local function continues(a: types.Clip, b: types.Clip): boolean
  if math.abs(a.start + a.length - b.start) > 1e-6 or a.kind ~= b.kind then
    return false
  end
  local ta, tb = M.of(a), M.of(b)
  -- Names that only say the take (pieces of a comp) do not keep them apart.
  local same_name = a.name == b.name or (ta and tb and M.named_by_take(a, ta) and M.named_by_take(b, tb))
  if not same_name or (a.muted or false) ~= (b.muted or false) then
    return false
  end
  if not (ta and tb) or ta.active ~= tb.active or #ta.list ~= #tb.list then
    return false
  end
  for i = 1, #ta.list do
    if ta.list[i].name ~= tb.list[i].name then
      return false
    end
  end
  if
    a.stretch ~= b.stretch
    or a.pitch ~= b.pitch
    or a.stretch_mode ~= b.stretch_mode
    or a.source_tempo ~= b.source_tempo
    or a.timebase ~= b.timebase
    or a.loop ~= b.loop
    or a.loop_length ~= b.loop_length
    or a.formants ~= b.formants
    or a.comp ~= b.comp
  then
    return false
  end
  -- Warp markers alike, the same moments of the file in the same places.
  local wa, wb = a.warp or {}, b.warp or {}
  if #wa ~= #wb then
    return false
  end
  for i = 1, #wa do
    if wa[i].source ~= wb[i].source or wa[i].target ~= wb[i].target then
      return false
    end
  end
  if a.loop then
    if a.kind == "audio" and ((a.fade_out or 0) > EPS or (b.fade_in or 0) > EPS) then
      return false
    end
    return loop_continues(a, b, ta)
  end
  if a.kind == "midi" then
    return api.clip_takes_within(a.id) and api.clip_takes_within(b.id)
  end
  if (a.fade_out or 0) > EPS or (b.fade_in or 0) > EPS then
    return false
  end
  local seconds = paw.stretch.file_seconds(a, a.length)
  for i = 1, #ta.list do
    local x, y = M.content(a, i), M.content(b, i)
    if x.file ~= y.file or math.abs((x.gain or 0) - (y.gain or 0)) > 1e-9 then
      return false
    end
    if math.abs(x.offset + seconds - y.offset) > 1e-6 then
      return false
    end
  end
  return true
end

--- What `shifted` moves: a note or a controller move.
local interface Moving
  start: number
end

local function shifted<T>(list: {T}, by: number): {T}
  local out: {T} = {}
  for i, item in ipairs(list or {}) do
    out[i] = copy(item)
    (out[i] as Moving).start = (item as Moving).start + by
  end
  return out
end

local function append<T>(into: {T}, more: {T}): {T}
  for _, item in ipairs(more) do
    into[#into + 1] = item
  end
  return into
end

--- The name of the clip that two pieces make: the name of `a`, except
--- when `a` has the exact name of the take that it plays and `b` has
--- another name. That name of `b` is the user's, and it stays.
local function joined_name(a: types.Clip, b: types.Clip): string
  local takes = M.of(a)
  local take_name = takes and takes.list[takes.active].name
  if take_name and a.name == take_name and b.name ~= take_name then
    return b.name
  end
  return a.name
end

--- Make clip `b` part of clip `a`, which `continues` has found it carries on.
--- A looped clip already holds what the other repeats.
local function join(a: types.Clip, b: types.Clip)
  local name = joined_name(a, b)
  if name ~= a.name then
    api.clip_set(a.id, {name = name})
  end
  if a.loop then
    if a.kind == "audio" then
      api.clip_set(a.id, {fade_out = b.fade_out or 0})
    end
  elseif a.kind == "midi" then
    local mine = a.control_count > 0 and api.clip_controls(a.id) or {}
    api.clip_set_notes(a.id, append(api.clip_notes(a.id), shifted(api.clip_notes(b.id), a.length)))
    if a.control_count > 0 or b.control_count > 0 then
      local theirs = b.control_count > 0 and api.clip_controls(b.id) or {}
      api.clip_set_controls(a.id, append(mine, shifted(theirs, a.length)))
    end
    api.clip_takes_join(a.id, b.id)
  else
    api.clip_set(a.id, {fade_out = b.fade_out or 0})
  end
  api.clip_set(a.id, {length = a.length + b.length})
  api.clip_remove(b.id)
end

--- Join the pieces of a part that continue exactly from one another (see
--- `continues`). This applies to the pieces from beat `from` to `to`, with
--- the pieces that touch each end. Returns the number of joins.
function M.join_pieces(part: integer, from: number, to: number): integer
  local joins = 0
  local again = true
  while again do
    again = false
    local list = api.clip_list(part)
    table.sort(list, function(x: types.Clip, y: types.Clip): boolean return x.start < y.start end)
    for i = 1, #list - 1 do
      local a, b = list[i], list[i + 1]
      if a.start + a.length >= from - 1e-6 and b.start <= to + 1e-6 and continues(a, b) then
        join(a, b)
        joins, again = joins + 1, true
        break
      end
    end
  end
  return joins
end

--- True if clips `a` and `b` are pieces of one comp (`comp`).
local function same_comp(a: types.Clip, b: types.Clip): boolean
  return a.comp ~= nil and a.comp == b.comp
end

--- Make clip `c` a comp of its own if it is a piece of none, so that the
--- pieces that a cut makes of it are one comp (`comp`, the id of the clip).
--- A note that crosses an edge between pieces of one comp that touch plays
--- whole (`paw.notes.as_played`).
function M.start_comp(c: types.Clip)
  if c.kind == "midi" and not c.comp then
    api.clip_set(c.id, {comp = c.id})
  end
end

-- The pieces of a comp say the take they play, not the recording.
local function name_pieces(part: integer)
  for _, c in ipairs(api.clip_list(part)) do
    local takes = M.of(c)
    local name = takes and takes.list[takes.active].name
    if name and c.name ~= name and M.named_by_take(c, takes) then
      api.clip_set(c.id, {name = name})
    end
  end
end

--- Make take `take` play on a part from beat `from` to `to`. paw cuts
--- each clip there with that number of takes at the two ends where it goes
--- across them. paw selects take `take` for each piece between them. Then
--- it joins again the adjacent pieces that play the same take, where that
--- is exact (`M.join_pieces`). Clips without takes do not change. Returns
--- the number of pieces that got the take, or 0 when no clip there has it.
--- A piece named after its recording or its take is named after the take
--- that it plays.
function M.comp(part: integer, take: integer, from: number, to: number): integer
  take = math.floor(take)
  from, to = math.max(0, math.min(from, to)), math.max(from, to)
  local function has(c: types.Clip): boolean
    local n = M.count(c)
    return n > 1 and take >= 1 and take <= n
  end
  local function cut(at: number)
    local only: {integer: boolean} = {}
    for _, c in ipairs(api.clip_list(part)) do
      if has(c) then
        only[c.id] = true
      end
    end
    paw.edit.arrange.clear(part, at, at, only)
  end
  local some = false
  for _, c in ipairs(api.clip_list(part)) do
    some = some or (has(c) and c.start < to - EPS and c.start + c.length > from + EPS)
  end
  if not some then
    return 0
  end
  for _, c in ipairs(api.clip_list(part)) do
    if has(c) and c.start < to - EPS and c.start + c.length > from + EPS then
      M.start_comp(c)
    end
  end
  cut(from)
  cut(to)
  local n = 0
  for _, c in ipairs(api.clip_list(part)) do
    if c.start >= from - EPS and c.start + c.length <= to + EPS and has(c) then
      M.select(c.id, take)
      n = n + 1
    end
  end
  name_pieces(part)
  M.join_pieces(part, from, to)
  return n
end

--- The clip of a part at `beat` that has a take `take`, or nil.
local function piece_at(part: integer, take: integer, beat: number): types.Clip
  for _, c in ipairs(api.clip_list(part)) do
    local n = M.count(c)
    if beat >= c.start - EPS and beat < c.start + c.length - EPS and n > 1 and take <= n then
      return c
    end
  end
end

--- Make take `take` play in the piece of a part at `beat`, and join it to
--- the pieces next to it where that is exact. Returns the clip, or nil if
--- no piece there has such a take.
function M.choose_at(part: integer, take: number, beat: number): types.Clip
  local c = piece_at(part, math.floor(take), beat)
  if not c then
    return nil
  end
  M.select(c.id, math.floor(take))
  name_pieces(part)
  M.join_pieces(part, c.start, c.start + c.length)
  return c
end

-- Recording over clips --------------------------------------------------------------

--- Give clip `c` more takes, `sounds` (each a name and what it plays from
--- the clip's start), and play the take `playing` of them. What the clip
--- plays now stays as a take. A clip named after its recording or its take
--- is named after the take that it plays.
local function add_sounds(c: types.Clip, sounds: {types.TakeData}, playing: integer)
  local takes = M.of(c)
  local renamed = takes and M.named_by_take(c, takes) or (not takes and c.name:match("^take %d+$") ~= nil)
  local list: {types.TakeData} = {}
  if takes then
    for i, entry in ipairs(takes.list) do
      list[i] = {name = entry.name, provenance = entry.provenance, rendered = entry.rendered, from = i}
    end
  else
    list[1] = {name = c.name, from = 1}
  end
  local first = #list
  for i, sound in ipairs(sounds) do
    list[first + i] = sound
  end
  local active = first + playing
  api.clip_takes_set(c.id, {active = active, list = list})
  if renamed and list[active].name then
    api.clip_set(c.id, {name = list[active].name})
  end
end

--- Make a new audio recording, clip `id`, the newest take of the audio
--- clips under it on its lane, instead of a clip on top of them. paw cuts
--- those clips where the recording starts and ends. Each piece gets all the
--- takes of the recording, lined up, and plays the take that the recording
--- plays. What the piece played before stays as a take. The part of the
--- recording where no clip was stays a clip. Returns the number of clips
--- that got takes.
function M.record_over(id: integer): integer
  local r = api.clip_get(id)
  if r.kind ~= "audio" then
    return 0
  end
  local part, from, to = r.part, r.start, r.start + r.length
  local function lane_id(take: integer): integer
    local lane = take and paw.lanes.lane_of_take(part, take)
    return lane and lane.id
  end
  local lane = lane_id(r.take)
  local function on_lane(c: types.Clip): boolean
    return not lane or lane_id(c.take) == lane
  end
  local function under(): {integer: boolean}, boolean
    local set: {integer: boolean} = {}
    local any = false
    for _, c in ipairs(api.clip_list(part, from, to)) do
      if c.id ~= id and c.kind == "audio" and on_lane(c) and c.start < to - EPS and c.start + c.length > from + EPS then
        set[c.id], any = true, true
      end
    end
    return set, any
  end
  local set, any = under()
  if not any then
    return 0
  end
  -- Each take of the recording, from its start.
  local takes = M.of(r)
  local n, playing = M.count(r)
  local sounds: {Content} = {}
  local names: {string} = {}
  for i = 1, n do
    local content = M.content(r, i)
    sounds[i] = {kind = "audio", file = content.file, offset = content.offset, gain = content.gain or 0}
    names[i] = takes and takes.list[i].name or r.name
  end
  paw.edit.arrange.clear(part, from, from, set)
  set = under()
  paw.edit.arrange.clear(part, to, to, set)
  local covered: {{number}} = {}
  for _, c in ipairs(api.clip_list(part, from, to)) do
    if c.id ~= id and c.kind == "audio" and on_lane(c) and c.start >= from - EPS and c.start + c.length <= to + EPS then
      local by = paw.stretch.file_seconds(r, c.start - from)
      local lined: {types.TakeData} = {}
      for i, sound in ipairs(sounds) do
        local content = copy(sound)
        content.offset = sound.offset + by
        lined[i] = {name = names[i], content = content}
      end
      add_sounds(c, lined, playing)
      covered[#covered + 1] = {c.start, c.start + c.length}
    end
  end
  -- The recording keeps only what lies where no clip was: from the last
  -- stretch back, so that what is left of it before keeps its id.
  table.sort(covered, function(a: {number}, b: {number}): boolean return a[1] > b[1] end)
  for _, span in ipairs(covered) do
    paw.edit.arrange.clear(part, span[1], span[2], {[id] = true})
  end
  return #covered
end

-- Take lanes -----------------------------------------------------------------------

local lanes_open: {integer: boolean} = {}
do
  local saved = api.state_get("take_lanes_open")
  if type(saved) == "table" then
    for key, on in pairs(saved as {string: boolean}) do
      local id = tonumber(key)
      if on and id then
        lanes_open[id as integer] = true
      end
    end
  end
end

local function save_lanes()
  local out: {string: boolean} = {}
  for id, on in pairs(lanes_open) do
    if on then
      out[tostring(id)] = true
    end
  end
  api.state_set("take_lanes_open", out)
  api.ui_redraw()
  -- A graphical frontend draws them too.
  events.emit(paw.lanes.changed, {})
end

local function id_of(part: PartRef): integer
  if part is contracts.PartHandle then
    return part.id
  end
  return part
end

--- True if a part shows its take lanes.
function M.lanes_shown(part: PartRef): boolean
  return lanes_open[id_of(part)] == true
end

--- Show a part's take lanes, or hide them (`on` false). When they hide, a
--- cursor on one of them moves to the row of the part.
function M.show_lanes(part: PartRef, on?: boolean)
  local id = id_of(part)
  if on == false and paw.cursor.part_id() == id and paw.cursor.take() then
    paw.cursor.set_part(id)
  end
  lanes_open[id] = on ~= false or nil
  save_lanes()
end

--- Show the take lanes of a part, or hide them. Returns true if they show.
function M.toggle_lanes(part: PartRef): boolean
  M.show_lanes(part, not M.lanes_shown(part))
  return M.lanes_shown(part)
end

--- The number of take lanes that a part shows: the highest number of takes
--- of its clips. None while they are hidden or when no clip has takes.
function M.lane_count(part: PartRef): integer
  local id = id_of(part)
  if not lanes_open[id] then
    return 0
  end
  local most = 0
  local ok, clips = pcall(api.clip_list, id)
  for _, c in ipairs(ok and clips or {}) do
    local n = M.count(c)
    if n > 1 then
      most = math.max(most, n)
    end
  end
  return most
end

--- True if some part shows its take lanes.
function M.any_lanes_shown(): boolean
  return next(lanes_open) ~= nil
end

-- A part that goes away takes its take lanes with it.
events.on(
  kernel.part_removed,
  function(event: kernel.PartId)
    if lanes_open[event.id] then
      lanes_open[event.id] = nil
      save_lanes()
    end
  end
)

-- Commands -----------------------------------------------------------------------

local function need_clip(): objects.Clip
  local clip = paw.cursor.clip()
  if not clip then
    paw.notify("no clip under the cursor", "warn")
    return nil
  end
  if not M.of(clip.id) then
    paw.notify("the clip has no other takes: record with the loop on, or `:take.new`", "warn")
    return nil
  end
  return clip
end

local function said(id: integer)
  local n, active = M.count(id)
  local takes = M.of(id)
  paw.notify(string.format("take %d of %d plays: %s", active, n, takes and takes.list[active].name or ""))
end

--- The clips with takes in the visual selection of the arrange view, and
--- the selection itself. Nil when no selection is open there.
local function selected_takes(): {integer}, contracts.Region
  local sel = paw.selection.extent()
  if not (sel and sel.view == "arrange") then
    return nil
  end
  local ids: {integer} = {}
  for _, c in ipairs(paw.edit.arrange.clips(sel)) do
    if M.of(c) then
      ids[#ids + 1] = c.id
    end
  end
  return ids, sel
end

--- The parts and the stretch of time that a charwise or blockwise selection
--- covers, or nil for another selection or none.
local function selected_stretch(): {integer}, number, number
  local sel = paw.selection.extent()
  if not (sel and sel.view == "arrange" and (sel.kind == "char" or sel.kind == "block") and sel.c1 > sel.c0) then
    return nil
  end
  local parts = paw.edit.arrange.parts(sel)
  if #parts == 0 then
    return nil
  end
  return parts, sel.c0, sel.c1
end

--- Leave visual mode, run `one` on each clip of `ids` and say what was done
--- as `what` and the count of the clips it worked on. `one` tells whether it
--- worked on the clip. One command is one undo step.
local function on_each(ids: {integer}, what: string, one: function(id: integer): boolean): Result
  paw.keymap.set_mode("n")
  local done = 0
  for _, id in ipairs(ids) do
    if one(id) then
      done = done + 1
    end
  end
  if done == 0 then
    return paw.notify("no clip in the selection can do that", "warn")
  end
  paw.notify(string.format("%s %s", what, util.amount(done, "clip")))
end

--- The key that comps, as the user's local leader spells it.
local function comp_key(): string
  return M.key_name and M.key_name("<localleader>c") or "<localleader>c"
end

--- Make take `take` play over the selected stretch on each part of the
--- selection, or with no stretch in the piece under the cursor, and say where.
local function comp_here(take: integer): Result
  local parts, from, to = selected_stretch()
  if parts then
    paw.keymap.set_mode("n")
    local comped = 0
    for _, part in ipairs(parts) do
      if M.comp(part, take, from, to) > 0 then
        comped = comped + 1
      end
    end
    if comped == 0 then
      return paw.notify(string.format("no clip in the selection has a take %d", take), "warn")
    end
    return paw.notify(
      string.format(
        "take %d plays from %s to %s%s",
        take,
        paw.time.format(from),
        paw.time.format(to),
        comped > 1 and " on " .. util.amount(comped, "part") or ""
      )
    )
  end
  local part = paw.cursor.part_id()
  local under = paw.cursor.clip()
  local piece = under and under:get()
  if not (part and piece and M.choose_at(part, take, paw.cursor.beat)) then
    return paw.notify(string.format("no clip under the cursor has a take %d", take), "warn")
  end
  paw.notify(
    string.format(
      "take %d plays from %s to %s", take, paw.time.format(piece.start), paw.time.format(piece.start + piece.length)
    )
  )
end

--- `za` on takes: on a take lane, fold the take lanes of the part and
--- return to the part's row. On a clip with takes, show its part's take
--- lanes or fold them. False when the cursor is on neither.
function M.fold_at_cursor(): boolean
  local part = paw.cursor.part_id()
  if not part or songmaster.is(part) or paw.cursor.lane_id() then
    return false
  end
  if paw.cursor.take() then
    M.show_lanes(part, false)
    paw.notify("take lanes folded")
    return true
  end
  local clip = paw.cursor.clip()
  if not (clip and M.of(clip.id)) then
    return false
  end
  if not M.toggle_lanes(part) then
    paw.notify("take lanes folded")
    return true
  end
  paw.notify(
    string.format(
      "%d take lanes: `j` goes down to one, `]` `[` change the take that plays, %s comps a selection to it",
      M.lane_count(part),
      comp_key()
    )
  )
  return true
end

local function range_text(c: types.Clip): string
  return paw.time.format(c.start) .. " to " .. paw.time.format(c.start + c.length)
end

--- What `K` tells of the takes of a clip, in lines: the take that plays,
--- the take of the take lane `row` when the cursor is on one, the seed of
--- that take, and the pieces of the comp that the clip is part of. Empty
--- for a clip without takes.
function M.describe(clip: types.Clip, row?: integer): {string}
  local takes = M.of(clip)
  if not takes then
    return {}
  end
  local function name(k: integer): string
    return takes.list[k].name or ("take " .. k)
  end
  local lines = {string.format("take %d of %d plays: %s", takes.active, #takes.list, name(takes.active))}
  local k = row and takes.list[row] and row or takes.active
  if k ~= takes.active then
    lines[#lines + 1] = string.format("take lane %d: %s, which does not play here", k, name(k))
  end
  local made = takes.list[k].provenance
  local seed = made and made.seed
  lines[#lines + 1] = seed and string.format("seed %d", seed) or "no seed: a recorded take"
  local pieces: {types.Clip} = {}
  for _, c in ipairs(api.clip_list(clip.part)) do
    if same_comp(c, clip) then
      pieces[#pieces + 1] = c
    end
  end
  if #pieces > 1 then
    table.sort(pieces, function(a: types.Clip, b: types.Clip): boolean return a.start < b.start end)
    lines[#lines + 1] = string.format("a comp of %d pieces:", #pieces)
    for _, c in ipairs(pieces) do
      local active = M.of(c).active
      lines[#lines + 1] = string.format("  %s  take %d%s", range_text(c), active, c.id == clip.id and "  (here)" or "")
    end
  end
  return lines
end

--- A take in the list of `:take.list`.
local record Choice
  text: string
  index: integer
end

--- The take that `ctx` names in a clip: a number, or the name of a take.
local function take_named(id: integer, ctx: Context): integer
  local word = ctx.args[1] as string
  local index = tonumber(word) as integer
  if index then
    return index
  end
  for i, entry in ipairs(M.of(id).list) do
    if entry.name == table.concat(ctx.args as {string}, " ") then
      return i
    end
  end
end

--- The warning for a selection that holds no clip with takes. It leaves
--- visual mode.
local function no_takes_selected(): Result
  paw.keymap.set_mode("n")
  return paw.notify("no clip in the selection has takes: record with the loop on, or `:take.new`", "warn")
end

--- `:take` on the clips with takes of a selection.
local function take_selected(ids: {integer}, ctx: Context): Result
  local word = ctx.args[1] as string
  if word == "next" or not word then
    return on_each(
      ids, "played the next take of", function(id: integer): boolean return M.step(id, ctx.count or 1) ~= nil end
    )
  elseif word == "prev" then
    return on_each(
      ids, "played the take before of", function(id: integer): boolean return M.step(id, -(ctx.count or 1)) ~= nil end
    )
  end
  local lacking = 0
  local function pick_take(id: integer): boolean
    local index = take_named(id, ctx)
    if index and index >= 1 and M.of(id).list[index] then
      M.select(id, index)
      return true
    end
    lacking = lacking + 1
    return false
  end
  on_each(ids, "played take " .. word .. " in", pick_take)
  if lacking > 0 then
    paw.notify(string.format("%s has no take %s", util.amount(lacking, "clip"), word), "warn")
  end
end

command.define(
  "take",
  function(ctx: Context): Result
    local word = ctx.args[1] as string
    -- Comping: this take over the selected stretch, whatever plays around it.
    if word and tonumber(word) and selected_stretch() then
      return comp_here(tonumber(word) as integer)
    end
    local ids = selected_takes()
    if ids then
      if #ids == 0 then
        return no_takes_selected()
      end
      return take_selected(ids, ctx)
    end
    local clip = need_clip()
    if not clip then
      return
    end
    if word == "next" or not word then
      M.step(clip.id, ctx.count or 1)
    elseif word == "prev" then
      M.step(clip.id, -(ctx.count or 1))
    else
      local index = take_named(clip.id, ctx)
      if not index then
        return paw.notify("take: a number, `next` or `prev`", "warn")
      end
      M.select(clip.id, index)
    end
    said(clip.id)
  end,
  {
    desc = "Play another take of the clip: `take 2`, `take next`, `take prev`; over a selection, of each clip with takes, and a stretch is comped on each part",
  }
)

command.define(
  "take.list",
  function(): Result
    local ids = selected_takes()
    if ids then
      if #ids == 0 then
        return no_takes_selected()
      end
      local most = 0
      local counts: {integer: integer} = {}
      for _, id in ipairs(ids) do
        local n = M.count(id)
        most = math.max(most, n)
        for k = 1, n do
          counts[k] = (counts[k] or 0) + 1
        end
      end
      local items: {Choice} = {}
      for k = 1, most do
        items[k] = {text = string.format("  %d  in %s", k, util.amount(counts[k], "clip")), index = k}
      end
      paw.keymap.set_mode("n")
      return paw.pick(
        {
          title = "Takes of " .. util.amount(#ids, "clip"),
          items = items,
          on_choose = function(item: Choice)
            local lacking = 0
            for _, id in ipairs(ids) do
              if item.index <= M.count(id) then
                M.select(id, item.index)
              else
                lacking = lacking + 1
              end
            end
            paw.notify(
              string.format(
                "take %d plays in %s%s",
                item.index,
                util.amount(#ids - lacking, "clip"),
                lacking > 0 and string.format(", and %s has no take %d", util.amount(lacking, "clip"), item.index) or ""
              )
            )
          end,
        }
      )
    end
    local clip = need_clip()
    if not clip then
      return
    end
    local takes = M.of(clip.id)
    local items: {Choice} = {}
    for i, entry in ipairs(takes.list) do
      items[i] = {text = string.format("%s %d  %s", i == takes.active and "●" or " ", i, entry.name or ""), index = i}
    end
    paw.pick(
      {
        title = "Takes",
        items = items,
        on_choose = function(item: Choice) M.select(clip.id, item.index); said(clip.id) end,
      }
    )
  end,
  {desc = "Choose the take that plays from a list; over a selection, one take number for each clip with takes"}
)

command.define(
  "take.new",
  function(ctx: Context): Result
    local clip = paw.cursor.clip()
    if not clip then
      return paw.notify("no clip under the cursor", "warn")
    end
    local n = M.new(clip.id, ctx.args[1] and table.concat(ctx.args as {string}, " "))
    paw.notify("take " .. n .. ": a copy to change, with what was there kept as take " .. (n - 1))
  end,
  {desc = "Keep what the clip plays as a take and carry on in a copy"}
)

command.define(
  "take.remove",
  function(ctx: Context): Result
    local index = tonumber(ctx.args[1]) as integer
    local ids = selected_takes()
    if ids then
      if #ids == 0 then
        return no_takes_selected()
      end
      return on_each(
        ids,
        index and "threw away take " .. index .. " of" or "threw away the playing take of",
        function(id: integer): boolean
          if index and index > M.count(id) then
            return false
          end
          M.remove(id, index)
          return true
        end
      )
    end
    local clip = need_clip()
    if not clip then
      return
    end
    M.remove(clip.id, index)
    if M.of(clip.id) then
      said(clip.id)
    else
      paw.notify("one take left: the clip is a clip again")
    end
  end,
  {
    desc = "Throw away the playing take, or the one numbered: `take.remove 1`; over a selection, in each clip with takes",
  }
)

command.define(
  "take.keep",
  function(): Result
    local ids = selected_takes()
    if ids then
      if #ids == 0 then
        return no_takes_selected()
      end
      return on_each(ids, "kept the playing take of", function(id: integer): boolean M.keep(id); return true end)
    end
    local clip = need_clip()
    if not clip then
      return
    end
    M.keep(clip.id)
    paw.notify("kept the playing take alone")
  end,
  {desc = "Throw away every take but the one that plays; over a selection, in each clip with takes"}
)

command.define(
  "take.lanes",
  function(ctx: Context): Result
    local part = paw.cursor.part_id()
    if not part then
      return paw.notify("no part selected", "warn")
    end
    local word = ctx.args[1]
    local on: boolean
    if word == "on" or word == "off" then
      M.show_lanes(part, word == "on")
      on = word == "on"
    else
      on = M.toggle_lanes(part)
    end
    if not on then
      return paw.notify("take lanes hidden")
    end
    local n = M.lane_count(part)
    if n == 0 then
      return paw.notify("take lanes shown: no clip of this part has takes yet")
    end
    paw.notify(
      string.format(
        "%d take lanes: `j` goes down to one, `]` `[` change the take that plays, %s comps a selection to it",
        n,
        comp_key()
      )
    )
  end,
  {desc = "Show the part's takes as lanes under its clips, or hide them: `take.lanes`, `take.lanes on`"}
)

command.define(
  "take.comp",
  function(ctx: Context): Result
    local take = tonumber(ctx.args[1]) as integer or paw.cursor.take()
    if not take then
      return paw.notify(
        comp_key() .. " comps on a take lane: `za` on a clip with takes shows them, and `j` goes down to one", "warn"
      )
    end
    return comp_here(take)
  end,
  {
    desc = "Make the take of the take lane under the cursor play over the selection, or in the piece under the cursor: `take.comp`, `take.comp 2`",
  }
)

command.define(
  "take.explode",
  function(): Result
    local clip = need_clip()
    if not clip then
      return
    end
    local parts = M.explode(clip.id)
    paw.notify(#parts .. " takes are clips on parts of their own now")
  end,
  {desc = "Put every other take on a part of its own"}
)

return M
