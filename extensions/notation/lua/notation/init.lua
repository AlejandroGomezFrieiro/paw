-- The notation view's state and what it does to a clip: the cursor, the
-- value chosen for entering notes, and every edit. The clip's MIDI is the
-- truth; the score is a view of it (`notation.midi`): transcribed from the
-- notes with what notation decided, kept on the notes and the clip. Every
-- edit changes that score (`notation.doc`) and is written back as MIDI
-- edits, one undo step. Drawing is in notation.tui (cells) and
-- notation.gui (pixels); keys are in notation.keys.
local api = paw.api
local util = paw.util
local model = require("notation.model")
local score = require("notation.score")
local D = require("notation.doc")
local L = require("notation.layout")
local midi = require("notation.midi")
local older = require("notation.older")
local signs = require("notation.signs")
local sign_rests = require("notation.sign_rests")
local blank = require("notation.blank")
local instruments = require("notation.instruments")
local roster = require("notation.roster")
local tempo = require("notation.tempo")
local times = require("notation.times")

local EPS = 1e-6

--- A note that plays this many beats or more beside its place has a sign.
local NUDGE = 1 / 8

paw.option.define("notation_grid", 0.25) -- the smallest value written, in beats

local view = {
  title = "Notation", -- what its pane and the list of buffers call it
  clip_id = nil,
  beat = 0, -- the cursor, in beats from the start of the clip
  step = 35, -- the cursor's staff position, as a diatonic step (C4 is 35)
  value = 1, -- the value chosen for entering notes: 4 whole ... 0.125 32nd
  dots = 0, -- and its dots, 0 to 2
  voice = 1, -- the voice notes are entered in, on the cursor's staff
  first = 1, -- the first measure on screen
  chord = nil, -- notes entered at one place in insert mode: { beat, pitches }
  last = nil, -- the last note entered in insert mode: { id, step, pitch, beat }
}

--- Where play starts from this view: the cursor, as a beat of the song.
function view:play_beat()
  local clip = self:clip()
  if clip then return clip.start + self.beat end
end

--- The open clip, or the blank one of a part that has none
--- (`notation.blank`).
function view:clip()
  local clip = blank.open(self.clip_id)
  if clip then
    if clip.id ~= self.clip_id then
      self.clip_id, self.cache = clip.id, nil
    end
    return clip
  end
  -- Undone or deleted: kept, so that a redo shows it again.
  if self.clip_id then
    self.gone, self.clip_id, self.cache = self.clip_id, nil, nil
  end
  clip = blank.open(self.gone)
  if clip then
    self.clip_id, self.gone = clip.id, nil
    return clip
  end
end

--- Say that there is no clip to act on: why, when it was undone or deleted.
function view.missing()
  if view.gone then
    return paw.notify("the clip shown here is gone (undone or deleted): <C-r> brings it back", "warn")
  end
  paw.notify("no clip open: put the cursor on a MIDI clip in the arrange view and open it", "warn")
end

-- What the layout is made from ---------------------------------------------------------

--- The project's key (`paw.harmony.project_key`) as sharps or flats, and as
--- `{ root = "D", scale = "minor" }`; 0 and nil when none is set.
function view.key()
  local key = paw.harmony.project_key()
  if not key then return 0, nil end
  local stored = { root = paw.harmony.key_name(key):match("^%S+"), scale = key.scale }
  return model.fifths_of(stored.root, stored.scale), stored
end

--- The key's name, for the title: the project's when one is set; else the
--- key the music is read in (`paw.harmony.key` at `beat`) when it is the
--- minor key of the signature in force, so a song in A minor is called so
--- rather than C major; else the signature's major key.
local MAJORS = {
  [-7] = "Cb",
  [-6] = "Gb",
  [-5] = "Db",
  [-4] = "Ab",
  [-3] = "Eb",
  [-2] = "Bb",
  [-1] = "F",
  [0] = "C",
  "G",
  "D",
  "A",
  "E",
  "B",
  "F#",
  "C#",
}

-- Reading the song's keys again after an edit takes a while on a long
-- song (most of a second for 10000 notes): the title is drawn on every
-- key, so in a song of more than `READ_NOW` notes it reads them only once
-- the edits have paused for `READ_AFTER` ms, and draws again then.
local READ_NOW, READ_AFTER = 2000, 600
local stale_at, waiting

local function song_notes()
  local n = 0
  for _, id in ipairs(api.part_list()) do
    for _, c in ipairs(api.clip_list(id)) do
      n = n + (c.note_count or 0)
    end
  end
  return n
end

--- The key read at `beat` (`paw.harmony.key`) when the reading is up to
--- date or quick, else nil, with a reading asked for once the edits pause.
function view.read_key(beat)
  if paw.harmony.fresh() or song_notes() <= READ_NOW then return paw.harmony.key(beat) end
  stale_at = api.now()
  if waiting then return nil end
  waiting = true
  local function later()
    local idle = api.now() - stale_at
    if idle < READ_AFTER then return paw.defer(later, READ_AFTER - idle) end
    waiting = false
    if not paw.harmony.fresh() then
      pcall(paw.harmony.key, 0)
      api.ui_redraw()
    end
  end
  paw.defer(later, READ_AFTER)
  return nil
end

function view.key_name(fifths, stored, beat)
  if stored and stored.root then return stored.root .. " " .. (stored.scale or "major") end
  local ok, read = pcall(view.read_key, beat)
  if ok and type(read) == "table" and read.mode == "minor" and read.name then
    local root = read.name:match("^(%S+)")
    if root and model.fifths_of(root, "minor") == fifths then return read.name end
  end
  return (MAJORS[fifths] or "C") .. " major"
end

--- The staves a part's clips are all written on, where they would choose
--- different ones (`notation.parts`, which puts them on one staff in a
--- score), by part.
view.part_clefs = {}

--- The clef of a part: the one it was given, else its instrument's. Nil to
--- choose by the notes.
view.part_clef = roster.clef

-- Bars and the score layer's settings --------------------------------------------------

--- The time signature in force at a beat of the project: from the kernel's
--- signature map when it has one, else the project's signature.
function view.signature_at(beat)
  local t = paw.time
  local f = t.signature_at or t.sig_at or t.meter_at
  if f then
    local a, b = f(beat)
    if type(a) == "table" then return a.num or a[1], a.den or a[2] end
    if a and b then return a, b end
  end
  local p = api.project_get()
  return p.sig_num, p.sig_den
end

-- The bars of the stretches asked for last, and a key for each list made:
-- a clip's bars are asked for on every look at its score.
local bars_made, bars_count, bars_keys = {}, 0, setmetatable({}, { __mode = "k" })

--- The bars a stretch of the project covers, `{ start, num, den, number }`
--- with `start` in beats from `start`, where the signature changes along
--- the song. To read: the same list is given again while the stretch and
--- the song's signatures are the same.
function view.bars(start, length)
  local t = paw.time
  if not (t.signature_at or t.sig_at or t.meter_at) then
    local p = api.project_get()
    return model.even_bars(start, length, p.sig_num, p.sig_den)
  end
  local sigs = {}
  for _, p in ipairs(api.tempo_points().signatures or {}) do
    sigs[#sigs + 1] = table.concat({ p.beat, p.num, p.den }, "/")
  end
  -- And what reads them, should something stand in for the song's.
  local key =
    table.concat({ start, length, table.concat(sigs, ","), tostring(t.signature_at or t.sig_at or t.meter_at) }, ":")
  if bars_made[key] then return bars_made[key] end
  local out = view.count_bars(start, length)
  if bars_count > 16 then
    bars_made, bars_count = {}, 0
  end
  bars_made[key], bars_count, bars_keys[out] = out, bars_count + 1, key
  return out
end

--- The key `view.bars` knows a list of bars by, if it made it.
function view.bars_key(bars) return bars_keys[bars] end

--- The bars of a stretch, counted one by one from the song's start.
function view.count_bars(start, length)
  local out, at, n = {}, 0, 1
  local finish = start + math.max(length, EPS)
  while at < finish - EPS and n < 100000 do
    local num, den = view.signature_at(at)
    local len = num * 4 / den
    if at + len > start + EPS then out[#out + 1] = { start = at - start, num = num, den = den, number = n } end
    at, n = at + len, n + 1
  end
  return out
end

--- The tempo at a beat, for the transcription's windows in milliseconds.
function view.tempo_at(beat)
  local f = paw.time.tempo_at
  if f then
    local ok, v = pcall(f, beat)
    if ok and tonumber(v) then return tonumber(v) end
  end
  return api.project_get("tempo")
end

--- What the notation keeps with a clip, as its page shows it: `{ settings,
--- tuplets, marks }` (`notation.times`).
view.own = times.own

--- The transcription's settings for a clip: the defaults under its own.
function view.settings_of(c)
  local set = score.settings(view.own(c).settings)
  set.grid = (view.own(c).settings or {}).grid or paw.opt.notation_grid
  return set
end

--- Where the last controller of a clip is, in its beats, or nil.
function view.controls_end(c)
  local last
  for _, control in ipairs(c.control_count > 0 and api.clip_controls(c.id) or {}) do
    last = math.max(last or 0, control.start)
  end
  return last
end

--- Keep something with the clip, under `meta.notation`: `fn(own)` changes
--- a copy, which is written back as one undoable edit.
function view.keep(clip, fn)
  local c = clip:get()
  local meta = util.merge(c.meta or {}, {})
  local own = type(meta.notation) == "table" and util.merge(meta.notation, {}) or {}
  fn(own)
  meta.notation = next(own) and own or nil
  clip.meta = meta
end

local function serial(v)
  if type(v) ~= "table" then return tostring(v) end
  local keys = {}
  for k in pairs(v) do
    keys[#keys + 1] = k
  end
  table.sort(keys, function(a, b) return tostring(a) < tostring(b) end)
  local out = {}
  for _, k in ipairs(keys) do
    out[#out + 1] = tostring(k) .. "=" .. serial(v[k])
  end
  return "{" .. table.concat(out, ",") .. "}"
end

--- Whether the open clip is shown note for note, as played.
function view.raw_view()
  local clip = view:clip()
  return clip and view.settings_of(clip:get()).mode == "raw" or false
end

--- The options a clip is laid out with (`own` in place of what it keeps).
function view.layout_opts(c, own)
  local fifths = view.key()
  own = own or view.own(c)
  local settings = score.settings(own.settings)
  settings.grid = (own.settings or {}).grid or paw.opt.notation_grid
  -- The part's clef, else the staves the clip was written on in notation.
  local staves = type(own.staves) == "table" and own.staves or nil
  local clef = view.part_clef(c.part) or view.part_clefs[c.part] or (staves and (#staves == 2 and "grand" or staves[1]))
  return {
    length = c.length,
    offset = c.start,
    bars = view.bars(c.start, c.length),
    fifths = fifths,
    clef = clef,
    grid = paw.opt.notation_grid,
    tempo = view.tempo_at(c.start),
    settings = settings,
    tuplets = own.tuplets,
  }
end

--- Marks the score keeps besides the notes, put on a layout's events:
--- filled in by the editor's features (dynamics, articulations, lyrics).
view.decorators = {}
function view.decorate(layout, clip)
  for _, fn in ipairs(view.decorators) do
    fn(layout, clip)
  end
  return layout
end

--- Whether the view shows what is only to be read: the score's pages
--- checked before they are exported (`:score.check`). Says so.
function view:readonly()
  if self.parts and self.parts.check then
    paw.notify("the pages are shown to check before export, to read: :score.check again (or zp) to edit", "warn")
    return true
  end
  return false
end

--- What the view shows: the open clip's own layout, or the score (or a
--- part) the clip is a staff of (`notation.parts`), the open clip being
--- the staff the cursor is on, the active one. `{ layout, off, base,
--- count, unit, player, start, dstep, dfifths }`: `off` beats are added
--- to the clip's for the score's, `base` staves to the clip's for the
--- score's, `count` staves are the clip's there, `unit` is its place in
--- `layout.units` (`player` its clip's on a condensed staff), `start` is
--- the song's beat at the score's beat 0, and a transposed part is
--- written `dstep` staff steps and `dfifths` fifths from the clip's notes,
--- which the cursor and every edit go by.
function view:frame()
  local clip = self:clip()
  if not clip then return nil end
  local c = clip:get()
  if self.parts then
    local layout = require("notation.parts").view_layout(self)
    if layout then
      local found, player
      for k, u in ipairs(layout.units) do
        for p, ids in ipairs(u.players) do
          for _, id in ipairs(ids) do
            if id == c.id then
              found, player = k, p
            end
          end
        end
      end
      if not found then
        -- The open clip is not shown: the first staff is the active one.
        found, player = 1, 1
        self.clip_id = layout.units[1].clips[1]
        clip = self:clip()
        c = clip:get()
      end
      local u = layout.units[found]
      local start = layout.start_beat or c.start
      local written = layout.written or { steps = 0, fifths = 0 }
      return {
        layout = layout,
        off = c.start - start,
        base = u.first - 1,
        count = u.last - u.first + 1,
        unit = found,
        player = player,
        start = start,
        multi = true,
        dstep = written.steps,
        dfifths = written.fifths,
      }
    end
  end
  local layout = self:layout()
  return {
    layout = layout,
    off = 0,
    base = 0,
    count = layout and #layout.staves or 1,
    unit = 1,
    player = 1,
    start = c.start,
    dstep = 0,
    dfifths = 0,
  }
end

--- How many octaves higher than written the notes at a beat of a layout sound,
--- on staff `staff` of the frame `F`, for the player of the cursor.
function view:octaves(F, layout, staff, beat)
  local own = F and staff > F.base and staff <= F.base + F.count
  return signs.octaves(layout, staff, beat, own and F.player or 1)
end

-- How far the heap may grow past what is live before Lua collects again
-- (`collectgarbage("setpause")`, in percent), while a score is derived and
-- laid out: writing a clip of thousands of notes makes some hundred
-- megabytes of short-lived tables, and collecting them at the usual pace
-- (200) takes a third of the time.
local ROOM = 400

--- `fn(...)` with the collector at that pace, and the pace as it was after.
local function roomy(fn, ...)
  local pause = collectgarbage("setpause", ROOM)
  local ok, a = pcall(fn, ...)
  collectgarbage("setpause", pause)
  if not ok then error(a, 0) end
  return a
end

--- The layout of the open clip, made fresh when the clip or the project
--- has changed since the last one.
local function make_layout(self)
  local clip = blank.open(self.clip_id)
  if not clip then
    self.clip_id = nil
    return nil
  end
  local c = clip:get()
  local opts = view.layout_opts(c)
  -- Laid out from the score the clip's notes are written as.
  local sc = view.score_of(c)
  -- The score is compared as a table, not by its address in a string: once
  -- the score is collected, a new one can have the same address.
  local stamp = table.concat({
    c.length,
    opts.fifths,
    paw.opt.notation_grid,
    tostring(opts.bars[1] and opts.bars[1].number),
    serial(view.part_meta(c.part)),
  }, ":")
  if self.cache and self.cache.score == sc and self.cache.stamp == stamp then return self.cache.layout end
  local layout = L.layout(sc, {
    length = c.length,
    fifths = opts.fifths,
    grid = paw.opt.notation_grid,
    number = opts.bars[1] and opts.bars[1].number,
  })
  -- Each written note knows the note that plays it, by its place among the clip's.
  local place = {}
  for i, n in ipairs(view.notes_of(c)) do
    if n.id then place["n" .. n.id] = i end
  end
  layout.places = {}
  for _, m in ipairs(layout.measures) do
    for _, evs in ipairs(m.staves) do
      for _, ev in ipairs(evs) do
        for _, n in ipairs(ev.notes or {}) do
          n.index = place[n.head or n.id]
          layout.places[n.id] = n.index
        end
        for _, n in ipairs(ev.grace or {}) do
          n.index = place[n.id]
        end
      end
    end
  end
  view.decorate(layout, clip)
  self.cache = { score = sc, stamp = stamp, layout = layout }
  return layout
end

function view:layout()
  if not self.clip_id then return nil end
  return roomy(make_layout, self)
end

-- The scores derived last, by clip: enough for each staff of a large score.
local DERIVED_KEPT = 256
local derived, derived_count = {}, 0

--- The score a clip's notes are written as (see `notation.midi`), to read:
--- it must not be changed. Kept until the clip, what notation keeps with
--- it, or the song's bars or key change.
function view.score_of(c)
  if not (c and c.kind == "midi") then return nil end
  local own = view.own(c)
  local old = type(c.meta) == "table" and type(c.meta.score) == "table" and c.meta.score or nil
  local opts = view.layout_opts(c, own)
  local music = table.concat({
    c.id,
    tostring(c.stamp),
    tostring(c.note_count),
    c.length,
    c.start,
    opts.fifths,
    tostring(opts.tempo),
    tostring(opts.clef),
    serial(own.settings),
    serial(own.tuplets),
    view.bars_key(opts.bars) or serial(opts.bars),
    paw.opt.notation_grid,
    old and tostring(old.rev) or "",
  }, ":")
  local key = music .. ":" .. serial(own)
  local hit = derived[c.id]
  if hit and hit.key == key then return hit.score end
  local notes = blank.notes(c.id)
  if old then
    -- Kept as a score the old way: read as the notes and marks it means.
    notes, own = midi.legacy_notes(c, notes)
    opts = view.layout_opts(c, own)
  end
  older.look(c, notes)
  local sc, _, plain = midi.derive(notes, own, opts, not old and hit and hit.music == music and hit.plain or nil)
  if not hit and derived_count >= DERIVED_KEPT then
    derived, derived_count = {}, 0
  end
  derived[c.id], derived_count =
    { key = key, music = music, score = sc, notes = notes, plain = plain }, derived_count + (hit and 0 or 1)
  return sc
end

--- The clip's notes as its score (`view.score_of`) was written from, to
--- read: they must not be changed.
function view.notes_of(c)
  view.score_of(c)
  local hit = derived[c.id]
  return hit and hit.notes or blank.notes(c.id)
end

-- A command counts from the written places of a clip, and something moved its
-- notes and said nothing: they are where the page has them now.
paw.on(require("paw.written").unsettled, function(what)
  local c = api.clip_get(what.clip)
  if c.kind == "midi" then midi.settle(c.id, view.score_of(c)) end
end)

--- Those of the notes `far` of a clip, whose score is `hit`, that are not
--- where the grid `g`, which swings, has the line that they are written on.
local function off_lines(far, hit, g, origin)
  local tick, out = paw.timegrid.tick, {}
  for i, how in pairs(far) do
    if how.late then
      local at = tick(origin + hit.notes[i].start)
      local late = paw.timegrid.beat(at - g:swung(at - tick(how.late)))
      if math.abs(late) >= NUDGE then out[i] = { late = late } end
    else
      out[i] = how
    end
  end
  return out
end

--- How each note of a clip plays that is far from what is written, by the
--- note's place, as the page drawn last read them: `{ late }`, beats after its
--- written place (less than 0: before it), or `{ longer }`, beats past its
--- written end. On a grid that swings, a note is late from the line of its
--- written place in that grid.
function view.far_of(clip_id)
  local hit = derived[clip_id]
  local tr = hit and hit.score._transcribed
  local far = tr and tr.places.far or {}
  if not next(far) or paw.opt.swing <= 50 then return far end
  if hit.far_at ~= paw.ui.draws or hit.far_from ~= far then
    local g = paw.timegrid.swinging()
    hit.far_at, hit.far_from = paw.ui.draws, far
    hit.far = g and off_lines(far, hit, g, api.clip_get(clip_id).start) or far
  end
  return hit.far
end

--- What the part keeps for notation (its clef, its tablature).
function view.part_meta(part_id)
  local ok, t = pcall(api.part_get, part_id)
  return ok and t.meta and t.meta.notation or nil
end

-- The cursor ------------------------------------------------------------------------------

--- The tuplet notes are entered in, `{ actual, normal }`, or nil.
function view:chosen_tuplet() return self.tuplet or ((self.triplets or self.triplet_value) and { 3, 2 }) or nil end

--- Whether a voice is silent from `t` for `len` ticks (from measure 1).
local function silent(sc, staff, v, t, len)
  for _, it in ipairs(D.sequence(sc, staff, v)) do
    if it.ev.kind == "chord" and not it.ev.grace and it.s < t + len and it.e > t then return false end
  end
  return true
end

--- The tuplet that rests entered just before began (`view.begun`), which a
--- score of silence does not keep, when the ticks `at` of measure `mi` are in
--- it and it is still silent.
function view:begun_span(sc, mi, staff, v, at)
  local b = self.begun
  if not (b and b.clip == self.clip_id and b.staff == staff and b.voice == v) then return nil end
  local from, s = view.where(sc, b.beat)
  local span = { s = s, e = s + b.width, tuplet = { actual = b.actual, normal = b.normal } }
  if from ~= mi or at <= s or at >= span.e then return nil end
  return silent(sc, staff, v, D.frame(sc).starts[mi] + s, b.width) and span or nil
end

--- The ticks of a 64th: plain values start at multiples of it.
local SHORTEST = D.Q / 16

--- The tuplet that a note entered at a beat of a staff goes in, as
--- `D.tuplet_at` gives it, and the ticks of the beat in its measure: the one
--- that is there, which entering fills and does not break. At its start,
--- only when what is entered is of its kind, or plain and shorter than all
--- of it. When entering pushes, a value stays as long as it is: it goes in
--- only when the rest of the tuplet has room for it, a plain one only from a
--- place that no plain value reaches, and a tuplet's at the start only over
--- rests. The third value is true when it goes over the end of the tuplet
--- that the beat is in.
function view:span_at(sc, beat, staff)
  local v = self.voice or 1
  local mi, at = view.where(sc, beat)
  if not sc.measures[mi] then return nil, at end
  local span = D.tuplet_at(sc, mi, staff, v, at) or self:begun_span(sc, mi, staff, v, at)
  if not span then return nil, at end
  local value, chosen = D.from_beats(self:written_length()), self:chosen_tuplet()
  local tp = span.tuplet
  if self.push then
    local fits = at + value * tp.normal / tp.actual <= span.e + 1
    if not fits then return nil, at, at > span.s end
    if not chosen and at % SHORTEST == 0 then return nil, at end
  end
  if at > span.s then return span, at end
  if not chosen then return value < span.e - span.s and span or nil, at end
  local fits = chosen[1] == tp.actual and chosen[2] == tp.normal
  if fits and self.push then
    local _, len = D.tuplet_room(span, at, value)
    fits = silent(sc, staff, v, D.frame(sc).starts[mi] + at, len)
  end
  return fits and span or nil, at
end

--- The tuplet at the cursor that notes are entered in (`span_at`).
function view:entry_span()
  local layout = paw.keymap.mode == "i" and self:layout()
  local sc = layout and layout.doc
  if sc then return self:span_at(sc, self.beat, self:entry_staff(sc)) end
end

--- The tuplet that is entered at the cursor, `{ actual, normal }`: the one it
--- is in, else the one chosen.
function view:entry_tuplet()
  local span = self:entry_span()
  return span and { span.tuplet.actual, span.tuplet.normal } or self:chosen_tuplet()
end

--- The chosen value as it is written, in beats, with its dots.
function view:written_length() return self.value * (2 - 0.5 ^ self.dots) end

--- The chosen value in words: "dotted quarter", "double dotted half".
function view:value_name() return (({ "dotted ", "double dotted " })[self.dots] or "") .. model.NAMES[self.value] end

--- The value chosen, in beats, with its dot, and as a tuplet's (a
--- triplet's) when entering in one, up to the end of the one the cursor is in.
function view:entry_length()
  local span, at = self:entry_span()
  if span then
    local _, len = D.tuplet_room(span, at, D.from_beats(self:written_length()))
    return len / D.Q
  end
  local tp = self:entry_tuplet()
  return self:written_length() * (tp and tp[2] / tp[1] or 1)
end

--- The beat the view keeps on screen: the playhead while playing in the
--- clip, the cursor otherwise.
function view:follow_beat()
  local clip = self:clip()
  local t = api.transport_get()
  if clip and t.playing then
    local at = paw.time.local_beat(t.position) - clip.start
    if at >= 0 and at < clip.length then return at end
  end
  return self.beat
end

--- A command `fn(ctx)` that works on a range of bars: on the clip of the
--- staff that holds them, when a score is shown. No clip holds them: it says
--- so and does nothing.
function view.on_bars(fn)
  return function(ctx)
    local clip, range = view:clip(), ctx and ctx.range
    if not (clip and range and range.bars) then return fn(ctx) end
    local function holds(c) return range.from < c.start + c.length - EPS and range.to > c.start + EPS end
    if holds(clip:get()) then return fn(ctx) end
    for _, other in ipairs(view.parts and clip:part():clips() or {}) do
      if other.kind == "midi" and holds(other:get()) then
        return view.staves.within(other.id, function() fn(ctx) end)
      end
    end
    local list = view:layout().measures
    paw.notify(
      string.format(
        "bar %s is outside the clip, which has bars %d to %d",
        tostring(range.bars[1]),
        list[1].number,
        list[#list].number
      ),
      "warn"
    )
  end
end

--- Add an Ex command of notation. One that takes a range works on the clip
--- that holds the bars of the range (`view.on_bars`).
function view.command(name, fn, opts) paw.command(name, opts.range and view.on_bars(fn) or fn, opts) end

--- The first and the last measure of a region, whose end is not in it.
function view:measures_of(region)
  local first, a = self:measure_at(math.max(0, region.c0))
  local list = self:layout().measures
  local last = first
  for i = a + 1, #list do
    if list[i].start < region.c1 - EPS then last = list[i] end
  end
  return first, last
end

--- The measure a beat of the clip is in.
function view:measure_at(beat, layout)
  layout = layout or self:layout()
  if not layout then return nil end
  local list = layout.measures
  for i, m in ipairs(list) do
    if beat < m.start + m.length - EPS then return m, i end
  end
  return list[#list], #list
end

--- The staff a step is written on: the bass staff of a grand staff for
--- anything below middle C.
function view:staff_of_step(step, layout)
  layout = layout or self:layout()
  if layout and #layout.staves == 2 and step < 35 then return 2 end
  return 1
end

--- The staff that the cursor is kept on (`view.staff`, by its place among
--- the clip's staves): the one that note entry, a key or a click chose. Nil
--- when the line of the cursor decides.
function view:kept_staff(layout)
  layout = layout or self:layout()
  local count = layout and #layout.staves or 1
  if count > 1 and self.staff and self.staff <= count then return self.staff end
end

--- The written event under a place: the note (with the event it is in) at
--- `step` sounding at `beat`, or else the event there on the staff. On the
--- cursor's line, only the staff that the cursor is kept on is read.
function view:event_at(beat, step)
  local layout = self:layout()
  if not layout then return nil end
  local m = self:measure_at(beat, layout)
  if not m then return nil end
  local kept = (step == nil or step == self.step) and self:kept_staff(layout) or nil
  for st = kept or 1, kept or #layout.staves do
    for _, ev in ipairs(m.staves[st] or {}) do
      if beat >= ev.start - EPS and beat < ev.start + ev.length - EPS then
        for _, n in ipairs(ev.notes or {}) do
          if n.step == (step or self.step) then return ev, n end
        end
      end
    end
  end
  local staff = kept or self:staff_of_step(step or self.step, layout)
  for _, ev in ipairs(m.staves[staff] or {}) do
    if beat >= ev.start - EPS and beat < ev.start + ev.length - EPS then
      for _, n in ipairs(ev.notes or {}) do
        if n.step == (step or self.step) then return ev, n end
      end
      return ev, nil
    end
  end
end

--- The staff the cursor is on: the one it is kept on, else its note's,
--- else by its line.
function view:cursor_staff(layout)
  layout = layout or self:layout()
  local kept = self:kept_staff(layout)
  if kept then return kept end
  local ev, written = self:event_at(self.beat, self.step)
  if written and ev then return ev.staff end
  return self:staff_of_step(self.step, layout)
end

--- Keep the cursor on the staff it is on, whatever line it goes to: what
--- note entry writes on. Returns the staff.
function view:keep_staff()
  self.staff = self:cursor_staff()
  return self.staff
end

--- The clip's note under the cursor: the note, its place, and how it is written.
function view:note()
  local _, written = self:event_at(self.beat, self.step)
  if not written then return nil end
  local clip = self:clip()
  -- From the notes the score was written from, which the layout's places
  -- count in, not all of the clip's fetched again on every draw.
  local note = clip and view.notes_of(clip:get())[written.index]
  if note then return note, written.index, written end
end

--- The staff of the open clip for `K`: its part, its instrument and
--- whether it has a clip.
local function describe_staff(c)
  local seat = roster.of(c.part)
  local out = { { text = "Staff  " .. seat.name, style = "Title" } }
  if seat.row then
    out[2] = "  " .. instruments.name(seat.row) .. ", of the " .. instruments.family(seat.row)
    local written = roster.written(c.part)
    out[3] = "  its part is written " .. (written and "in " .. written or "as it sounds")
  end
  if c.id < 0 then out[#out + 1] = "  no clip yet: the first note makes it" end
  return out
end

--- What `K` shows: the note under the cursor as it is written and the MIDI
--- note it is, and in a score the staff. The part of the arrange view
--- comes after them when it is the part of that staff.
function view:describe()
  local out = self:describe_note()
  local clip = self.parts and self:clip()
  local c = clip and clip:get()
  if not c then return out end
  out = out or {}
  for _, line in ipairs(describe_staff(c)) do
    out[#out + 1] = line
  end
  local at = paw.cursor.part()
  out.only = not at or at.id ~= c.part
  if not out.only then out[#out + 1] = "" end
  return out
end

--- The note under the cursor and the signs of its bar for `K`, or nil.
function view:describe_note()
  local bar = self:sign_lines() or {}
  for _, line in ipairs(self:describe_bar()) do
    bar[#bar + 1] = line
  end
  local note, _, written = self:note()
  if not note then return #bar > 0 and bar or nil end
  local ev = self:event_at(self.beat, self.step)
  local how = {}
  local value = ev and model.NAMES[ev.base]
  if value then how[#how + 1] = (({ "dotted ", "double dotted " })[ev.dots] or "") .. value end
  if ev and ev.tuplet then how[#how + 1] = "in a tuplet of " .. ev.tuplet.n end
  if ev then how[#how + 1] = "voice " .. (ev.voice or 1) end
  local names = {}
  for _, shown in ipairs(ev and signs.shown(ev) or {}) do
    names[#names + 1] = signs.title(shown)
  end
  if #names > 0 then how[#how + 1] = table.concat(names, ", ") end
  local dynamic
  for _, m in ipairs(self:layout().measures) do
    for _, mk in ipairs(m.marks or {}) do
      if mk.kind == "dyn" and mk.at <= note.start + EPS then dynamic = mk.value end
    end
  end
  if dynamic then how[#how + 1] = "under " .. dynamic end
  local c = self:clip():get()
  return {
    { text = "Note  " .. model.name(written), style = "Title" },
    "  written " .. table.concat(how, ", "),
    "  " .. self:describe_lateness(note, written),
    string.format(
      "  played at %s, %g beats long, velocity %d (MIDI note %d, n%s)",
      paw.time.format(c.start + note.start),
      note.length,
      note.velocity,
      note.pitch,
      tostring(note.id)
    ),
    "",
    unpack(bar),
  }
end

--- How far a note plays from what is written, for `K`: its start in time and
--- in beats, its length when it is not the written one, and the keys that
--- bring the two together.
function view:describe_lateness(note, written)
  local c = self:clip():get()
  local late = 0
  local function look(list, start)
    for _, n in ipairs(list or {}) do
      if n.index == written.index then late = note.start - start end
    end
  end
  local tr = view.score_of(c)._transcribed
  for _, ev in ipairs(tr and tr.events or {}) do
    look(ev.notes, ev.start)
  end
  local here = tr and tr.places.notes[written.index]
  local kept = here and here.written and tr.places.kept[written.index]
  local asked = kept and (kept.sounding or kept.len)
  local longer = asked and note.length - asked or 0
  local where = "plays where it is written"
  if math.abs(late) >= 5e-4 then
    where = string.format(
      "plays %.0f ms (%.2f beat) %s its written place, %s",
      math.abs(paw.time.seconds(late, c.start + note.start - late)) * 1000,
      math.abs(late),
      late > 0 and "after" or "before",
      paw.time.format(c.start + note.start - late)
    )
  end
  if math.abs(longer) >= 5e-3 then where = string.format("%s, for %.2f of %.2f beats", where, note.length, asked) end
  if where == "plays where it is written" then return where end
  return where .. ": `=` plays it as written, `g=` writes it as it plays"
end

--- The signs over the cursor's bar in full, for `K`: the page can cut them.
function view:describe_bar()
  local F = self:frame()
  local m = F and F.layout and self:measure_at(self.beat + F.off, F.layout)
  if not m then return {} end
  local out = {}
  local unit = F.multi and F.layout.units[F.unit]
  if unit and unit.condensed and unit.condensed[m.index] == "a2" then
    out[1] = "  a2: an edit here is for both players"
  end
  if m.rehearsal then out[#out + 1] = "  rehearsal mark [" .. m.rehearsal .. "]" end
  if m.volta then out[#out + 1] = "  ending " .. m.volta .. "." end
  for _, mk in ipairs(m.marks or {}) do
    if mk.kind == "tempo" then out[#out + 1] = "  tempo " .. view.tempo_label(mk) end
  end
  if #out == 0 then return out end
  table.insert(out, 1, { text = "Bar  " .. m.number, style = "Title" })
  out[#out + 1] = ""
  return out
end

--- The pitch the cursor stands for: the note's there, or the key's at that line or space.
function view:cursor_pitch()
  local note = self:note()
  if note then return note.pitch end
  return model.key_pitch(self.step, (view.key()))
end

--- Where a written note starts and how long it is written, ties included.
function view:written_span(index)
  local layout = self:layout()
  local start, finish
  for _, ev in ipairs(model.events(layout)) do
    for _, n in ipairs(ev.notes or {}) do
      if n.index == index then
        start = start and math.min(start, ev.start) or ev.start
        finish = finish and math.max(finish, ev.start + ev.length) or ev.start + ev.length
      end
    end
  end
  return start, finish
end

--- Put the cursor on a line or space (`step`) and a beat, each kept when
--- nil. With `staff` the cursor is kept on that staff. Without it, a new
--- line decides the staff again, but not while notes are entered.
function view:set(step, beat, staff)
  local clip = self:clip()
  if not clip then return end
  self.sign = nil
  if staff then
    self.staff = staff
  elseif step and step ~= self.step and paw.keymap.mode ~= "i" then
    self.staff = nil
  end
  if step then self.step = util.clamp(step, 0, 74) end
  if beat then
    beat = paw.timegrid.beat(paw.timegrid.tick(util.clamp(beat, 0, clip.length)))
    local layout = self:layout()
    self.beat = (D.origin(layout.doc) + D.place(layout.doc, beat)) / D.Q
  end
  api.ui_redraw()
end

--- Sound a pitch on the clip's part.
function view:audition(pitch)
  -- A controller plays its own sound.
  if self.quiet then return end
  local clip = self:clip()
  pitch = pitch or self:cursor_pitch()
  if clip and pitch >= 0 and pitch <= 127 then clip:part():play_note(pitch, paw.opt.velocity, 220) end
end

--- Move the cursor by beats and staff positions.
function view:move(dbeat, dstep)
  local clip = self:clip()
  if not clip then return end
  local was = self.step
  self:set(self.step + dstep, util.clamp(self.beat + dbeat, 0, clip.length))
  if self.step ~= was then self:audition() end
end

--- A grid motion (`h`, `l`): `count` lines later (`dir` 1) or earlier
--- (-1) on the grid of the entry value. The lines start again at each bar
--- of the song, and the start and the end of the clip are lines. In a
--- score of a part's clips (`parts`), the clip is no bound: the cursor goes
--- on into the clip before or after (`notation.staves`). From off the
--- grid, the first step goes to the line next to the cursor.
function view:move_time(dir, count)
  local clip = self:clip()
  if not clip then return end
  local timegrid = paw.timegrid
  local origin = timegrid.tick(clip.start)
  local scope = not self.parts and { from = origin, to = origin + timegrid.tick(clip.length) } or nil
  local grid = timegrid.window({ note = true, bare = true, setting = self:entry_length(), scope = scope })
  local at = paw.motion.grid(dir, count, origin + timegrid.tick(self.beat), grid)
  self:set(nil, timegrid.beat(at - origin))
end

--- Every place something is written, in time order: starts of notes and
--- rests. Where several start together, the one on the cursor's staff.
function view:starts()
  local layout = self:layout()
  local staff = self:cursor_staff(layout)
  local out, places = {}, {}
  for _, ev in ipairs(model.events(layout)) do
    local key = string.format("%.4f", ev.start)
    local place = places[key]
    if ev.start >= -EPS and not place then
      out[#out + 1] = ev
      places[key] = #out
    elseif place and out[place].staff ~= staff and ev.staff == staff then
      out[place] = ev
    end
  end
  return out
end

--- To the next (1) or previous (-1) note or rest.
function view:to_event(dir, count)
  for _ = 1, count or 1 do
    local found
    local list = self:starts()
    if dir > 0 then
      for _, ev in ipairs(list) do
        if ev.start > self.beat + EPS then
          found = ev
          break
        end
      end
    else
      for i = #list, 1, -1 do
        if list[i].start < self.beat - EPS then
          found = list[i]
          break
        end
      end
    end
    if not found then return end
    local step = self.step
    -- Onto the note there, if there is one, nearest the cursor's line.
    if found.notes then
      local best
      for _, n in ipairs(found.notes) do
        if not best or math.abs(n.step - self.step) < math.abs(best - self.step) then best = n.step end
      end
      step = best
    end
    self:set(step, math.max(0, found.start), found.staff)
  end
end

--- To the last cell of the note under the cursor, or of the next to end:
--- its end less one entry step, or its start when it is shorter. Gives where
--- that note ends (the latest end of the notes that share the cell), or nil
--- when no note has its last cell at the cursor or after it.
function view:to_event_end()
  local step = self:entry_length()
  local best, finish
  local function take(last, ends)
    if not best or last < best - EPS then
      best, finish = last, ends
    elseif last < best + EPS then
      finish = math.max(finish, ends)
    end
  end
  for _, ev in ipairs(model.events(self:layout())) do
    local ends = ev.start + ev.length
    local last = math.max(ev.start, ends - step)
    if ev.kind == "note" and last > self.beat + EPS then take(last, ends) end
  end
  if best then
    self:set(nil, best)
    return finish
  end
  for _, ev in ipairs(model.events(self:layout())) do
    local ends = ev.start + ev.length
    if ev.kind == "note" and math.abs(math.max(ev.start, ends - step) - self.beat) < EPS then
      finish = math.max(finish or 0, ends)
    end
  end
  return finish
end

function view:to_bar(n)
  local layout = self:layout()
  if not layout then return end
  local _, i = self:measure_at(self.beat, layout)
  local m = layout.measures[i]
  local at = n > 0 and i + n or ((self.beat > m.start + EPS) and i + n + 1 or i + n)
  at = util.clamp(at, 1, #layout.measures + 1)
  local target = at > #layout.measures and (m.start + (#layout.measures - i + 1) * layout.meter.bar)
    or layout.measures[at].start
  self:set(nil, math.max(0, target))
end

--- To the highest (1) or lowest (-1) note's line.
function view:to_extreme(dir)
  local best
  for _, ev in ipairs(model.events(self:layout())) do
    for _, n in ipairs(ev.notes or {}) do
      if not best or (n.step - best) * dir > 0 then best = n.step end
    end
  end
  if best then self:set(best, nil) end
end

-- Writing ---------------------------------------------------------------------------------------

--- The open clip, to edit: nil while the pages are shown to check.
function view:editable()
  if self:readonly() then return nil end
  return self:clip()
end

--- Write a change of a clip's score as MIDI: `before` is the score derived
--- from the clip, `sc` what an edit made of it (see `notation.midi`). The
--- clip grows to hold every measure with something written in it. One
--- undoable step with whatever else this turn changes.
function view.store(clip, before, sc)
  sc._frame = nil
  sign_rests.settle(sc)
  clip = blank.make(clip)
  midi.settle(clip.id, before)
  local c = clip:get()
  local named = midi.sync(clip.id, before, sc, view.own(c), view.part_clef(c.part))
  local f = D.frame(sc)
  local last = 0
  for i, m in ipairs(sc.measures) do
    for _, entry in ipairs(D.peek(m, "voices")) do
      if #entry.events > 0 then last = i end
    end
  end
  if last > 0 then
    local finish = (D.origin(sc) + f.starts[last] + f.lengths[last]) / D.Q
    if finish > clip:get().length + EPS then api.clip_set(clip.id, "length", finish) end
  end
  view.cache = nil
  -- New notes are named by their MIDI notes from now on.
  view.renamed = {}
  for id, k in pairs(named) do
    view.renamed[id] = "n" .. k
  end
  return named
end

--- The id a written note has now, after the last write named new notes.
function view.now_id(id) return view.renamed and view.renamed[id] or id end

--- Change the open clip's score with `fn(score, clip)` (unless the pages
--- are shown to check), and write what changed as MIDI edits, one undo
--- step. `fn` returning false changes nothing.
function view:write(fn)
  local clip = self:editable()
  if not clip then return end
  return self:write_in(clip, fn)
end

--- Change the score of any clip, as `write` does with the open one.
function view:write_in(clip, fn)
  -- A clip kept as a score the old way is kept as MIDI and notation data
  -- first, in the same step.
  if clip.id > 0 and midi.migrate(clip.id) then self.cache = nil end
  local before = view.score_of(clip:get())
  local sc = D.copy(before, true)
  local ok, result = pcall(fn, sc, clip)
  if not ok then error(result, 0) end
  self.tempo_left = nil
  if result ~= false then
    clip = blank.make(clip)
    local marks = tempo.marks(clip:get())
    view.store(clip, before, sc)
    self.tempo_left = tempo.follow(clip, marks)
    if self.tempo_left then paw.notify(self.tempo_left) end
  end
  paw.ui.poke()
  return result
end

--- The measure and ticks into it of a beat of the clip.
local function where(sc, beat) return D.locate(sc, D.place(sc, beat)) end
view.where = where

--- A note spelled as the key has it, or as `sp` (a model spelling) says.
local function spelled(pitch, sp) return D.spelled(sp or model.spell(pitch, (view.key()))) end

--- The written event under the cursor and the note there, from the layout
--- (whose events name the score's: `source`, `mi`, `at`, `staff_id`), to
--- edit.
function view:here()
  if not self:editable() then return nil end
  local ev, n = self:event_at(self.beat, self.step)
  if ev and ev.source and ev.source.id ~= "" then return ev, n end
end

--- The events a chord's ties join, from it on: `{ { ev, mi, entry, at } }`.
local function chain(sc, eid)
  local mi, entry, _, at, ev = D.find(sc, eid)
  if not ev then return {} end
  local out = { { ev = ev, mi = mi, entry = entry, at = at } }
  local seq = D.sequence(sc, entry.staff, entry.voice)
  local k
  for i, it in ipairs(seq) do
    if it.ev == ev then k = i end
  end
  while k and seq[k + 1] do
    local cur, nxt = seq[k].ev, seq[k + 1].ev
    local tied = false
    if nxt.kind == "chord" and not nxt.grace then
      for _, n in ipairs(cur.notes or {}) do
        if n.tie then
          for _, o in ipairs(nxt.notes) do
            if D.pitch(o) == D.pitch(n) then tied = true end
          end
        end
      end
    end
    if not tied then break end
    local f = D.frame(sc)
    out[#out + 1] = {
      ev = nxt,
      mi = seq[k + 1].mi,
      entry = D.voice(sc.measures[seq[k + 1].mi], entry.staff, entry.voice),
      at = seq[k + 1].s - f.starts[seq[k + 1].mi],
    }
    k = k + 1
  end
  return out
end
view.chain = chain

--- The grace events just before an event of a voice.
local function graces_before(entry, ev)
  local out = {}
  for k, x in ipairs(entry.events) do
    if x == ev then
      local j = k - 1
      while entry.events[j] and entry.events[j].grace do
        table.insert(out, 1, entry.events[j])
        j = j - 1
      end
    end
  end
  return out
end

--- Silence where a chord and what its ties join were, its grace notes
--- gone with it. Returns what it was: `{ notes, art, arpeggio, beam, id,
--- staff, voice, mi, at, len, graces }`.
local function lift(sc, eid)
  local links = chain(sc, eid)
  if #links == 0 then return nil end
  local head = links[1]
  local f = D.frame(sc)
  local first = f.starts[head.mi] + head.at
  local last = links[#links]
  local was = {
    notes = head.ev.notes,
    art = head.ev.art,
    arpeggio = head.ev.arpeggio,
    beam = head.ev.beam,
    id = head.ev.id,
    lyric = head.ev.lyric,
    lyrics = head.ev.lyrics,
    staff = head.entry.staff,
    voice = head.entry.voice,
    mi = head.mi,
    at = head.at,
    len = f.starts[last.mi] + last.at + D.length(last.ev) - first,
    graces = graces_before(head.entry, head.ev),
  }
  for _, g in ipairs(was.graces) do
    for k, x in ipairs(head.entry.events) do
      if x == g then
        table.remove(head.entry.events, k)
        break
      end
    end
  end
  for _, link in ipairs(links) do
    local ev = link.ev
    -- A rest of its own: the chord's id goes with the chord.
    ev.id, ev.kind, ev.notes, ev.art, ev.arpeggio, ev.beam, ev.stem = D.id(sc, "e"), "rest", nil, nil, nil, nil, nil
    ev.lyric, ev.lyrics = nil, nil
    D.normalize(sc, link.mi, link.entry.staff, link.entry.voice)
    D.touch(sc, link.mi)
  end
  D.fix_ties(sc, was.staff, was.voice, math.max(1, head.mi - 1), head.mi)
  return was
end
view.lift = lift

--- Put a lifted chord back at a place (ticks from measure 1) with a length,
--- keeping its ids, marks and grace notes; what is there gives way.
local function drop(sc, was, t, len, staff, voice)
  local mi, at = D.locate(sc, math.max(0, t))
  local ev = D.put_chord(sc, mi, staff or was.staff, voice or was.voice, at, len, was.notes, {
    id = was.id,
    art = was.art,
    arpeggio = was.arpeggio,
    beam = was.beam,
    lyric = was.lyric,
    lyrics = was.lyrics,
  })
  if #was.graces > 0 then
    local _, entry, k = D.find(sc, ev.id)
    for g = #was.graces, 1, -1 do
      table.insert(entry.events, k, was.graces[g])
    end
  end
  D.fix_ties(sc, staff or was.staff, voice or was.voice, math.max(1, mi - 1), mi)
  return ev
end
view.drop = drop

--- Add a note to a chord and to what its ties join, tied on as they are.
local function join_chord(sc, eid, note)
  local links = chain(sc, eid)
  local pitch = D.pitch(note)
  for _, n in ipairs(links[1] and links[1].ev.notes or {}) do
    if D.pitch(n) == pitch then return n.id end
  end
  local id
  for k, link in ipairs(links) do
    local n = {
      id = (k == 1 and note.id) or D.id(sc, "n"),
      step = note.step,
      alter = note.alter,
      octave = note.octave,
      tie = k < #links or nil,
    }
    id = id or n.id
    table.insert(link.ev.notes, n)
    table.sort(link.ev.notes, function(a, b) return D.pitch(a) < D.pitch(b) end)
    D.touch(sc, link.mi)
  end
  return id
end
view.join_chord = join_chord

--- The chord of a voice starting exactly at `at` ticks into measure `mi`.
local function chord_at(sc, mi, staff, v, at)
  local m = sc.measures[mi]
  local entry = m and D.voice(m, staff, v)
  local t = 0
  for _, ev in ipairs(entry and entry.events or {}) do
    if t == at and ev.kind == "chord" and not ev.grace then return ev end
    t = t + D.length(ev)
  end
end

--- A note added by its sound, as the piano roll adds one: it joins a chord
--- of the same start and length, else fills silence in voice 1, else in
--- voice 2, 3 or 4, on the staff its pitch belongs to. Returns its id, or
--- nil when every voice is busy there.
function view.add_sounding(sc, note, t, len, staff)
  for v = 1, 4 do
    local mi, at = D.locate(sc, t)
    D.ensure(sc, mi)
    local ev = chord_at(sc, mi, staff, v, at)
    if ev then
      local links = chain(sc, ev.id)
      local f = D.frame(sc)
      local last = links[#links]
      local span = f.starts[last.mi] + last.at + D.length(last.ev) - (f.starts[mi] + at)
      if span == len then return join_chord(sc, ev.id, note) end
    end
  end
  for v = 1, 4 do
    if silent(sc, staff, v, t, len) then
      local mi, at = D.locate(sc, t)
      local ev = D.put_chord(sc, mi, staff, v, at, len, { note })
      D.fix_ties(sc, staff, v, math.max(1, mi - 1), mi)
      return ev.notes[1].id
    end
  end
end

--- A single staff whose clef the part leaves to the notes becomes a
--- grand staff when the user puts the cursor more than three ledger lines
--- outside it and enters a note there (a bass under a melody, a melody over
--- a bass). The cursor goes on to the new staff. Only the line of the cursor
--- makes a staff: a note that `continues` a line, a key of a controller far
--- from the cursor and an octave on the last note stay on ledger lines.
--- `mi` is the measure. The lines are those of the page: of the clef in force
--- there and of the written pitch. Where another clef than the staff's own is
--- in force, the user chose it, and it stays one staff.
function view:make_room(sc, mi, note, continues)
  if #sc.staves ~= 1 or continues then return end
  local clip = self:clip()
  if not clip or view.part_clef(clip:get().part) then return end
  local clef = sc.staves[1].clef
  for i = mi, 1, -1 do
    local change = sc.measures[i].clef and sc.measures[i].clef[sc.staves[1].id]
    if change and change ~= clef then return end
    if change then break end
  end
  local up = self:frame().dstep
  local written, line = D.diatonic(note) + up, self.step + up
  local under = clef == "treble" and written < 31 and line < 31
  local over = clef == "bass" and written > 39 and line > 39
  if not (under or over) then return end
  local upper = under and sc.staves[1] or { id = D.id(sc, "s"), clef = "treble" }
  local lower = over and sc.staves[1] or { id = D.id(sc, "s"), clef = "bass" }
  sc.staves = { upper, lower }
  for i in ipairs(sc.measures) do
    D.touch(sc, i)
  end
  self.staff = under and 2 or 1
end

--- The id of the staff that notes are entered on: the cursor's.
function view:entry_staff(sc)
  if #sc.staves == 1 then return sc.staves[1].id end
  local kept = self.staff and sc.staves[self.staff] and self.staff or self:keep_staff()
  return (sc.staves[kept] or sc.staves[1]).id
end

--- The tuplet that is entered at a beat of a staff: the one that is there
--- (`span_at`, or nil) and its kind, `{ actual, normal }` (nil for plain
--- values of `len` ticks). When entering pushes, what comes later in the
--- voice moves along first, so that nothing is written over: rests of a
--- tuplet are filled, and a tuplet moves what follows by all of its length.
function view:make_way(sc, beat, staff, len)
  local span, at, over = self:span_at(sc, beat, staff)
  local tp = span and { span.tuplet.actual, span.tuplet.normal } or (not over and self:chosen_tuplet() or nil)
  if not (self.push and view.push_on) then return span, tp end
  local v, start = self.voice or 1, D.frame(sc).starts[(view.where(sc, beat))]
  local value = D.from_beats(self:written_length())
  if not span then
    view.push_on(sc, staff, v, start + at, tp and value * tp[2] or len)
  else
    local _, room = D.tuplet_room(span, at, value)
    if not silent(sc, staff, v, start + at, room) then
      view.push_on(sc, staff, v, start + at, span.e - span.s, start + span.s)
    end
  end
  return span, tp
end

--- Write a note at the cursor's beat (or `beat`), `length` beats long, in
--- the entry voice of the cursor's staff: what was written there in that
--- voice gives way (in no other voice or staff). With `chord`, it joins the chord the
--- voice has starting there. Entering triplets makes or fills a tuplet.
--- `continues`: the note goes on a line entered just before (see `make_room`).
--- Returns the note's id, or nil and why not.
function view:put(sc, note, beat, length, chord, continues)
  local mi, at = where(sc, beat)
  D.ensure(sc, mi)
  self:make_room(sc, mi, note, continues)
  local staff = self:entry_staff(sc)
  local v = self.voice or 1
  if chord then
    local ev = chord_at(sc, mi, staff, v, at)
    if ev then return join_chord(sc, ev.id, note) end
  end
  local span, tp = self:make_way(sc, beat, staff, D.from_beats(length))
  if tp then
    local value = D.from_beats(self:written_length())
    local ev, why = D.put_tuplet_chord(sc, mi, staff, v, at, value, tp[1], tp[2], { note }, span)
    if not ev then return nil, why end
    return ev.notes[1].id
  end
  local ev = D.put_chord(sc, mi, staff, v, at, D.from_beats(length), { note })
  D.fix_ties(sc, staff, v, math.max(1, mi - 1), mi)
  -- A grace note typed before there was a note here leads to this one.
  local grace = self.pending_grace
  if grace and math.abs(grace.beat - beat) < EPS then
    self.pending_grace = nil
    require("notation.operators").put_grace(sc, mi, staff, v, at, grace.kind, grace.sp)
  end
  return ev.notes[1].id
end

--- Silence a stretch of a voice of a staff (by its index), from `beat` for `length`.
function view:clear(sc, beat, length, staff_index, v)
  local staff = (sc.staves[staff_index or 1] or sc.staves[1]).id
  v = v or self.voice or 1
  local t, finish = D.place(sc, beat), D.place(sc, beat + length)
  while t < finish do
    local mi, at = D.locate(sc, t)
    D.ensure(sc, mi)
    local f = D.frame(sc)
    local b = math.min(f.lengths[mi], at + finish - t)
    D.splice(sc, mi, staff, v, at, b, nil)
    D.fix_ties(sc, staff, v, math.max(1, mi - 1), mi)
    t = t + (b - at)
  end
end

--- Make the room for the clip to reach `finish`, a bar at a time.
function view:grow(clip, finish)
  if finish > clip.length + EPS then
    local bar = paw.time.bar()
    clip.length = math.ceil((clip.start + finish - EPS) / bar) * bar - clip.start
  end
end

--- Put a note in as it is written, `length` long from `beat`, in the entry
--- voice: what is written there in that voice gives way. `keep` (a chord
--- being built) makes it join the chord there. `spell` is how to write it.
--- `continues` as `put` takes it. Returns the note's id.
function view:place(pitch, beat, length, keep, spell, continues)
  local id
  self:write(function(sc)
    local why
    id, why = self:put(sc, spelled(util.clamp(pitch, 0, 127), spell), beat, length, keep, continues)
    if not id then
      paw.notify(why or "nothing written", "warn")
      return false
    end
  end)
  return id and view.now_id(id)
end

--- Clear a stretch of one staff (by its index) in the entry voice: a rest written there.
function view:rest(beat, length, staff)
  self:write(function(sc)
    D.ensure(sc, (where(sc, beat)))
    local id = (sc.staves[staff or 1] or sc.staves[1]).id
    local span, tp = self:make_way(sc, beat, id, D.from_beats(length))
    if tp and not span then
      local mi, at = where(sc, beat)
      local width = D.from_beats(self:written_length()) * tp[2]
      if at + width <= D.frame(sc).lengths[mi] then
        self.begun = {
          clip = self.clip_id,
          staff = id,
          voice = self.voice or 1,
          beat = beat,
          width = width,
          actual = tp[1],
          normal = tp[2],
        }
        length = width / D.Q
      end
    end
    self:clear(sc, beat, length, staff)
  end)
end

--- Change the note under the cursor with `fn(score, note, written)`:
--- `note` is the score's, `written` the layout's. Returns whether there was one.
function view:change(fn)
  local _, n = self:here()
  if not n then return false end
  self:keep_staff()
  local id = n.head or n.id
  local done = false
  self:write(function(sc)
    local note = D.find_note(sc, id)
    if not note then return false end
    done = fn(sc, note, n) ~= false
    return done
  end)
  return done
end

--- Respell (and so repitch) a written note and what is tied on from it.
local function respell(sc, note, sp) D.respell(sc, note.id, sp.letter, sp.alter, sp.octave) end

--- The score's chord under the cursor: the score event, and the written
--- event (the piece of it) the cursor is on.
function view:score_chord()
  local ev, written = self:here()
  if ev and ev.kind == "note" then return ev.source, ev, written end
end

--- The id of the chord whose tie a written event `ev` (of the chord
--- `source`) goes on, which holds its marks: its own when a note starts there.
function view:tie_head(ev, source)
  for _, n in ipairs(ev.notes) do
    if not n.tied then return source.id end
  end
  local _, head = D.find_note(self:layout().doc, ev.notes[1].head)
  return head and head.id or source.id
end

--- Change the written length of the chord under the cursor, ties included,
--- with `fn(length in beats)`: it is written again from its start, and
--- what it now reaches over in its voice gives way.
function view:relength(fn)
  local source = self:score_chord()
  if not source then return false end
  return self:write(function(sc)
    local was = lift(sc, source.id)
    if not was then return false end
    local f = D.frame(sc)
    local t = f.starts[was.mi] + was.at
    local len = D.from_beats(math.max(paw.opt.notation_grid / 2, fn(was.len / D.Q)))
    drop(sc, was, t, len)
    self.beat = math.max(0, (D.origin(sc) + t) / D.Q)
  end) ~= false
end

function view:lengthen(by)
  return self:relength(function(l) return l + by end)
end

--- Lengthen (or with `by` below 0, shorten) every chord of a region by `by` beats.
function view:relength_region(region, by)
  if not self:editable() then return end
  local layout = self:layout()
  if not layout then return end
  local ids = {}
  for _, ev in ipairs(model.events(layout)) do
    if ev.kind == "note" and ev.source and not ev.notes[1].tied then
      local inside = region.kind == "line" or (ev.start >= region.c0 - EPS and ev.start < region.c1 - EPS)
      if inside and region.kind == "block" then
        inside = false
        for _, n in ipairs(ev.notes) do
          inside = inside or (n.pitch >= region.r0 and n.pitch <= region.r1)
        end
      end
      if inside then ids[#ids + 1] = ev.source.id end
    end
  end
  if #ids == 0 then return end
  self:write(function(sc)
    -- From the last, so that one chord's new length does not take the next before it is changed.
    for k = #ids, 1, -1 do
      local was = lift(sc, ids[k])
      if was then
        local f = D.frame(sc)
        drop(
          sc,
          was,
          f.starts[was.mi] + was.at,
          math.max(D.from_beats(paw.opt.notation_grid / 2), was.len + D.from_beats(by))
        )
      end
    end
  end)
end

--- Add or take away the dot of the chord under the cursor.
function view:toggle_dot()
  local source = self:score_chord()
  if source and (source.dots or 0) > 0 then
    return self:relength(function() return D.ticks(source.dur) / D.Q end)
  end
  return self:relength(function(l)
    local base, dots = model.value_of(l, 2)
    if base and dots > 0 then return base end
    return l * 1.5
  end)
end

--- Move the chord under the cursor by `by` beats as written: it is written
--- there (what is there in its voice gives way), with its grace notes and
--- its marks; its notes move by as much, however they were played.
function view:move_chord(by)
  local source = self:score_chord()
  if not source then return false end
  return self:write(function(sc)
    local was = lift(sc, source.id)
    if not was then return false end
    local f = D.frame(sc)
    local t = math.max(-D.origin(sc), f.starts[was.mi] + was.at + D.from_beats(by))
    t = math.max(0, t)
    drop(sc, was, t, was.len)
    self.beat = math.max(0, (D.origin(sc) + t) / D.Q)
  end) ~= false
end

--- Delete the chord under the cursor: a rest where it was.
function view:delete_chord()
  local source = self:score_chord()
  if not source then return false end
  return self:write(function(sc) return lift(sc, source.id) ~= nil end) ~= false
end

--- The clip's notes written from `from` to `to` (clip beats), `low` to
--- `high` (pitches), all optional: `{ { index, note, w } }`, `w` how each
--- is written (`notation.midi.written`), with the score.
local function written_in(clip, from, to, low, high)
  local sc = view.score_of(clip:get())
  local origin = D.origin(sc)
  local place = {}
  for i, n in ipairs(clip:notes()) do
    if n.id then place[n.id] = { index = i, note = n } end
  end
  local out = {}
  for id, w in pairs(midi.written(sc)) do
    local at = (origin + w.s) / D.Q
    local hit = place[midi.midi_id(id) or -1]
    if
      hit
      and (not from or at >= from - EPS)
      and (not to or at < to - EPS)
      and (not low or w.pitch >= low)
      and (not high or w.pitch <= high)
    then
      out[#out + 1] = { index = hit.index, note = hit.note, w = w, at = at }
    end
  end
  table.sort(out, function(a, b) return a.index < b.index end)
  return out, sc
end

--- Quantize to the notation: the notes written from `from` to `to` (clip
--- beats), `low` to `high` (pitches), all optional, made to start where
--- they are written and last as long, as marked (a staccato half). A MIDI
--- edit, one undo step. Returns how many notes changed.
function view:quantize(from, to, low, high)
  local clip = self:editable()
  if not clip then return 0 end
  midi.settle(clip.id, view.score_of(clip:get()))
  local set = {}
  for _, x in ipairs(written_in(clip, from, to, low, high)) do
    local gate = midi.gate(x.w.ev.art)
    local length = math.max(1 / 64, x.w.len / D.Q * (gate or 1))
    if math.abs(x.note.start - x.at) > EPS or math.abs(x.note.length - length) > EPS then
      set[#set + 1] = {
        index = x.index,
        start = math.max(0, x.at),
        length = length,
        meta = midi.as_written(x.note, gate and length),
      }
    end
  end
  if #set > 0 then api.clip_notes_edit(clip.id, { set = set, remove = {}, add = {} }) end
  paw.ui.poke()
  return #set
end

--- Change the notes written from `from` to `to` (clip beats), `low` to `high`
--- (pitches), all optional, as `fn(res, list)` says (`midi.marked`,
--- `midi.evened`). A MIDI edit, one undo step. Returns how many changed.
local function by_marks(fn, from, to, low, high)
  local clip = view:editable()
  if not clip then return 0 end
  midi.settle(clip.id, view.score_of(clip:get()))
  local list, sc = written_in(clip)
  for _, x in ipairs(list) do
    x.chosen = (not from or x.at >= from - EPS)
      and (not to or x.at < to - EPS)
      and (not low or x.w.pitch >= low)
      and (not high or x.w.pitch <= high)
  end
  local set, changed = fn(midi.resolve(sc), list), 0
  for _, change in ipairs(set) do
    if change.velocity or change.length then changed = changed + 1 end
  end
  if #set > 0 then api.clip_notes_edit(clip.id, { set = set, remove = {}, add = {} }) end
  paw.ui.poke()
  return changed
end

--- Make the notes play as the marks along the clip say: each phrase at the
--- level of its dynamic, with its differences, the hairpin's ramp, a
--- staccato's length. For MIDI that has drifted from them (the piano roll was
--- used since). The notes are chosen as for `quantize`.
function view:apply_marks(from, to, low, high) return by_marks(midi.marked, from, to, low, high) end

--- Make the notes equal: each as loud as its marks say, with no difference of
--- its own. The notes are chosen as for `quantize`.
function view:even(from, to, low, high) return by_marks(midi.evened, from, to, low, high) end

--- Write again from the playing: forget what notation decided about the
--- notes written from `from` to `to` (clip beats; all of them without):
--- voices, hands, spellings, grace notes, chords, articulations, tuplets.
--- They are transcribed afresh from how they play; marks along the clip
--- stay. Returns how many notes were written again.
function view:retranscribe(from, to)
  local clip = self:editable()
  if not clip or clip.id < 0 then return 0 end
  if midi.migrate(clip.id) then self.cache = nil end
  midi.settle(clip.id, view.score_of(clip:get()))
  local set = {}
  local list = written_in(clip, from, to)
  for _, x in ipairs(list) do
    local own = x.note.meta and x.note.meta.notation
    if type(own) == "table" then
      local keep = { string = own.string, loud = own.loud, push = own.push, phrase = own.phrase, went = own.went }
      local meta = util.merge(x.note.meta, {})
      meta.notation = next(keep) and keep or nil
      set[#set + 1] = { index = x.index, meta = meta }
    end
  end
  if #set > 0 then api.clip_notes_edit(clip.id, { set = set, remove = {}, add = {} }) end
  -- The tuplets said there go too.
  local own = view.own(clip:get())
  if own.tuplets then
    view.keep(clip, function(mine)
      local kept = {}
      for _, tp in ipairs(mine.tuplets or {}) do
        if (from and tp.start + tp.length <= from + EPS) or (to and tp.start >= to - EPS) then kept[#kept + 1] = tp end
      end
      mine.tuplets = #kept > 0 and kept or nil
    end)
  end
  self.cache = nil
  paw.ui.poke()
  return #list
end

--- The ids of the notes of the chord under the cursor's events, or of a
--- selection: the events marks go on.
function view:chord_indices()
  local source, ev = self:score_chord()
  return source and { self:tie_head(ev, source) } or {}
end

--- The events of the notes of a region (the clip's notes there, by place).
function view:events_of(places)
  local layout = self:layout()
  local by = {}
  for _, m in ipairs(layout.measures) do
    for _, evs in ipairs(m.staves) do
      for _, ev in ipairs(evs) do
        for _, n in ipairs(ev.notes or {}) do
          if n.index and ev.source and not n.tied then by[n.index] = ev.source.id end
        end
      end
    end
  end
  local out, seen = {}, {}
  for _, p in ipairs(places) do
    local id = by[p]
    if id and not seen[id] then
      seen[id] = true
      out[#out + 1] = id
    end
  end
  return out
end

--- The note under the cursor (or the chord, when the cursor is on none of
--- its notes) into the other voice of its staff, where that voice is silent
--- or has a chord of the same start and length to join; a rest is left
--- where it was. Returns the voice, or nil when it has no room.
function view:toggle_voice()
  local source, ev, n = self:score_chord()
  if not source then return false end
  local to = ev.voice == 1 and 2 or 1
  local moved = self:write(function(sc)
    local f = D.frame(sc)
    local links = chain(sc, source.id)
    local head, last = links[1], links[#links]
    if not head then return false end
    local staff = head.entry.staff
    local t = f.starts[head.mi] + head.at
    local len = f.starts[last.mi] + last.at + D.length(last.ev) - t
    local whole = not n or #source.notes == 1
    local notes = {}
    if whole then
      for _, x in ipairs(head.ev.notes) do
        notes[#notes + 1] = { id = x.id, step = x.step, alter = x.alter, octave = x.octave }
      end
    else
      local note = D.find_note(sc, n.head or n.id)
      notes[1] = { id = note.id, step = note.step, alter = note.alter, octave = note.octave }
    end
    -- Where it goes: a chord of the same start and length, or silence.
    local mi, at = D.locate(sc, t)
    local target = chord_at(sc, mi, staff, to, at)
    if target then
      local tl = chain(sc, target.id)
      local tlast = tl[#tl]
      if f.starts[tlast.mi] + tlast.at + D.length(tlast.ev) - t ~= len then target = nil end
    end
    if not target and not silent(sc, staff, to, t, len) then
      paw.notify("voice " .. to .. " has other notes there", "warn")
      return false
    end
    if whole then
      lift(sc, source.id)
    else
      for _, c in ipairs(D.tied_on(sc, staff, head.entry.voice, notes[1].id)) do
        D.remove_note(sc, c.note.id)
      end
      D.remove_note(sc, notes[1].id)
    end
    if target then
      for _, x in ipairs(notes) do
        join_chord(sc, target.id, x)
      end
    else
      drop(sc, {
        notes = notes,
        graces = {},
        staff = staff,
        voice = to,
        id = whole and source.id or nil,
        art = whole and source.art or nil,
        arpeggio = whole and source.arpeggio or nil,
      }, t, len, staff, to)
    end
  end)
  if moved == false then return nil end
  self.voice = to
  return to
end

--- The chord under the cursor onto the other staff of a grand staff, in
--- whichever voice is free there.
function view:toggle_staff()
  local source, ev = self:score_chord()
  local layout = self:layout()
  if not (source and #layout.staves == 2) then return false end
  local to = ev.staff == 1 and 2 or 1
  self:write(function(sc)
    local was = lift(sc, source.id)
    if not was then return false end
    local f = D.frame(sc)
    local t = f.starts[was.mi] + was.at
    local staff = sc.staves[to].id
    local first
    for _, note in ipairs(was.notes) do
      first = first
        or view.add_sounding(sc, { step = note.step, alter = note.alter, octave = note.octave }, t, was.len, staff)
    end
  end)
  self.staff = to
  return to
end

--- The chord under the cursor rolled up, down, or not marked.
function view:cycle_strum()
  local source = self:score_chord()
  if not source then return false end
  local next_mark = ({ up = "down", down = nil })[source.arpeggio or ""]
  if not source.arpeggio then next_mark = "up" end
  self:write(function(sc)
    local mi, _, _, _, ev = D.find(sc, source.id)
    if not ev then return false end
    ev.arpeggio = next_mark
    D.touch(sc, mi)
  end)
  return next_mark
end

--- The chord under the cursor a grace note of the next one (its written
--- time goes to the chord before it, or is a rest), or the chord's grace
--- notes not grace notes again (written before it, in the time of the
--- chord before). Returns whether it is now a grace note.
function view:toggle_grace()
  local source = self:score_chord()
  if not source then return false end
  local made = false
  self:write(function(sc)
    local mi, entry, _, at, ev = D.find(sc, source.id)
    if not ev then return false end
    local graces = graces_before(entry, ev)
    local f = D.frame(sc)
    if #graces > 0 then
      -- Back to notes, before the chord, in the time of what was before it.
      local value = D.ticks(graces[#graces].dur)
      for _, g in ipairs(graces) do
        for j, x in ipairs(entry.events) do
          if x == g then
            table.remove(entry.events, j)
            break
          end
        end
      end
      local t = f.starts[mi] + at - value * #graces
      for gi, g in ipairs(graces) do
        local gm, gat = D.locate(sc, math.max(0, t + (gi - 1) * value))
        D.put_chord(sc, gm, entry.staff, entry.voice, gat, value, g.notes)
      end
      return
    end
    -- A grace note of the next chord.
    local seq = D.sequence(sc, entry.staff, entry.voice)
    local here, nxt, before
    for i, it in ipairs(seq) do
      if it.ev == ev then
        here, nxt, before = it, seq[i + 1], seq[i - 1]
      end
    end
    if not (nxt and nxt.ev.kind == "chord") then return false end
    local len = here.e - here.s
    local grace =
      { id = D.id(sc, "e"), kind = "chord", grace = "acciaccatura", dur = { 1, 8 }, dots = 0, notes = ev.notes }
    ev.kind, ev.notes, ev.art, ev.arpeggio = "rest", nil, nil, nil
    local _, nentry, nk = D.find(sc, nxt.ev.id)
    table.insert(nentry.events, nk, grace)
    if before and before.ev.kind == "chord" and not before.ev.grace and before.e == here.s then
      local was = lift(sc, before.ev.id)
      drop(sc, was, before.s, before.e - before.s + len)
    else
      D.normalize(sc, mi, entry.staff, entry.voice)
    end
    D.touch(sc, mi)
    made = true
  end)
  return made
end

--- Break the beam before the chord under the cursor, or join it again.
function view:toggle_beam()
  local source = self:score_chord()
  if not source then return false end
  local broken = source.beam == "break"
  self:write(function(sc)
    local mi, _, _, _, ev = D.find(sc, source.id)
    if not ev then return false end
    ev.beam = (not broken) and "break" or nil
    D.touch(sc, mi)
  end)
  return not broken
end

--- The beat under the cursor in triplets (in 6/8, a duplet), in the voice
--- under the cursor (or the entry voice): its chords take the tuplet's
--- places in order, rests the places left. Or, on a tuplet, plain values
--- again: each chord where the nearest sixteenth puts it. Returns whether
--- the beat is a tuplet now.
function view:toggle_tuplet()
  if not self:editable() then return end
  local layout = self:layout()
  if not layout then return end
  local m = self:measure_at(self.beat, layout)
  local beats = model.score.beats_of({ start = m.start, num = m.meter.num, den = m.meter.den })
  local b
  for _, x in ipairs(beats) do
    if self.beat >= x.s - EPS and self.beat < x.e - EPS then b = x end
  end
  if not b then return end
  local ev = self:event_at(self.beat, self.step)
  local v = ev and ev.voice or self.voice or 1
  local staff_index = ev and ev.staff or self:cursor_staff(layout)
  local on
  self:write(function(sc)
    local staff = (sc.staves[staff_index] or sc.staves[1]).id
    local mi, a = where(sc, b.s)
    local blen = D.from_beats(b.len)
    local finish = a + blen
    local span = D.tuplet_at(sc, mi, staff, v, a)
    local chords = {}
    for _, it in ipairs(D.line(sc, mi, staff, v)) do
      if it.ev.kind == "chord" and not it.ev.grace and it.s < finish and it.e > a then
        if it.s < a or (it.e > finish and not (span and span.s == a)) then
          paw.notify("a note goes over the edge of the beat: shorten it first", "warn")
          return false
        end
        chords[#chords + 1] = it
      end
    end
    if #chords == 0 then
      paw.notify("no notes on this beat", "warn")
      return false
    end
    local function keep(it, extra)
      local out = {
        id = it.ev.id,
        kind = "chord",
        notes = it.ev.notes,
        art = it.ev.art,
        arpeggio = it.ev.arpeggio,
        beam = it.ev.beam,
      }
      for _, n in ipairs(out.notes) do
        n.tie = nil
      end
      for k, x in pairs(extra) do
        out[k] = x
      end
      return out
    end
    if span and span.s == a then
      -- Plain again: each chord at the nearest sixteenth, in order.
      local step = D.Q / 4
      local places, last = {}, -1
      for i, it in ipairs(chords) do
        local p = math.max(last + 1, math.floor((it.s - a) / step + 0.5))
        places[i], last = p, p
      end
      D.splice(sc, mi, staff, v, span.s, span.e, nil)
      local units = math.floor(blen / step + 0.5)
      for i, it in ipairs(chords) do
        local p = math.min(places[i], units - 1)
        local q = places[i + 1] and math.min(places[i + 1], units) or units
        if q > p then
          D.put_chord(
            sc,
            mi,
            staff,
            v,
            a + p * step,
            (q - p) * step,
            it.ev.notes,
            { id = it.ev.id, art = it.ev.art, arpeggio = it.ev.arpeggio }
          )
        end
      end
      on = false
    else
      local actual = b.compound and 2 or 3
      local normal = b.compound and 3 or 2
      if #chords > actual then
        paw.notify("more notes on the beat than the tuplet has places", "warn")
        return false
      end
      local value = blen / normal
      local tp = { id = D.id(sc, "t"), actual = actual, normal = normal }
      local evs = {}
      for k = 1, actual do
        local it = chords[k]
        evs[k] = it and keep(it, { dur = D.ratio(value), dots = 0, tuplet = tp })
          or { id = D.id(sc, "e"), kind = "rest", dur = D.ratio(value), dots = 0, tuplet = tp }
      end
      D.splice(sc, mi, staff, v, a, finish, evs)
      on = true
    end
    D.fix_ties(sc, staff, v, math.max(1, mi - 1), mi)
  end)
  return on
end

--- Respell the note under the cursor: the next letter that can name its pitch (G sharp, A flat).
function view:respell()
  return self:change(function(sc, note)
    local pitch = D.pitch(note)
    local options = {}
    for letter = 0, 6 do
      for alter = -2, 2 do
        local sp = model.spelled(letter, alter, pitch)
        if model.pitch_of(sp.step, alter) == pitch then options[#options + 1] = sp end
      end
    end
    table.sort(options, function(a, b)
      if math.abs(a.alter) ~= math.abs(b.alter) then return math.abs(a.alter) < math.abs(b.alter) end
      return a.step < b.step
    end)
    local pick = options[1]
    for i, sp in ipairs(options) do
      if sp.letter == note.step and sp.alter == note.alter then pick = options[i % #options + 1] end
    end
    respell(sc, note, pick)
    self.step = pick.step
  end)
end

--- A semitone up (1) or down (-1), written as a sharp or a flat of the
--- same letter where that reads naturally.
function view:inflect(dir)
  local fifths = view.key()
  return self:change(function(sc, note)
    local pitch = util.clamp(D.pitch(note) + dir, 0, 127)
    local alter = note.alter + dir
    local sp = math.abs(alter) <= 1 and model.spelled(note.step, alter, pitch) or model.spell(pitch, fifths)
    respell(sc, note, sp)
    self.step = sp.step
  end)
end

--- Up or down by lines and spaces, in the key.
function view:transpose_steps(steps)
  local fifths = view.key()
  return self:change(function(sc, note)
    local step = D.diatonic(note) + steps
    local pitch = model.key_pitch(step, fifths)
    if pitch < 0 or pitch > 127 then return false end
    respell(sc, note, model.spelled(step % 7, model.key_alter(step % 7, fifths), pitch))
    self.step = step
  end)
end

--- Up or down octaves, spelled as before.
function view:transpose_octaves(octaves)
  return self:change(function(sc, note)
    local pitch = D.pitch(note) + 12 * octaves
    if pitch < 0 or pitch > 127 then return false end
    local step = D.diatonic(note) + 7 * octaves
    respell(sc, note, model.spelled(note.step, note.alter, pitch))
    self.step = step
  end)
end

--- Delete the note under the cursor (and what its tie joins); a chord left
--- with none is a rest.
function view:delete()
  local _, n = self:here()
  if not n then return false end
  local id = n.head or n.id
  return self:write(function(sc)
    local note, _, _, entry = D.find_note(sc, id)
    if not note then return false end
    for _, c in ipairs(D.tied_on(sc, entry.staff, entry.voice, id)) do
      D.remove_note(sc, c.note.id)
    end
    D.remove_note(sc, id)
  end) ~= false
end

--- The voice notes are entered in from the cursor: the voice of the note
--- under it, or else the one chosen.
function view:cursor_voice()
  local ev, n = self:event_at(self.beat, self.step)
  return (ev and n and ev.voice) or self.voice or 1
end

--- Transpose the notes of chords of the score (by event id) by semitones,
--- respelled by the key, or with `steps` by steps of the key. Returns how
--- many notes moved.
function view:transpose_events(ids, by, steps)
  local fifths = view.key()
  local count = 0
  if #ids == 0 then return 0 end
  self:write(function(sc)
    for _, id in ipairs(ids) do
      local _, _, _, _, ev = D.find(sc, id)
      for _, note in ipairs(ev and ev.notes or {}) do
        if not note.tied then
          local sp
          if steps then
            local step = D.diatonic(note) + by
            sp = model.spelled(step % 7, model.key_alter(step % 7, fifths), model.key_pitch(step, fifths))
          else
            sp = model.spell(D.pitch(note) + by, fifths)
          end
          if sp.pitch >= 0 and sp.pitch <= 127 then
            respell(sc, note, sp)
            count = count + 1
          end
        end
      end
    end
    return count > 0
  end)
  return count
end

--- Add a note of the chosen value at the cursor, or take away the one there.
function view:toggle_note()
  local clip = self:clip()
  if not clip then return end
  if self:delete() then return end
  local fifths = view.key()
  local pitch = model.key_pitch(self.step, fifths)
  self:place(pitch, self.beat, self:entry_length(), false)
  self:audition(pitch)
end

--- Chords of the score (by id, the first first) made one: the first takes
--- the others' notes, and where they were is silence. Returns how many
--- notes the chord has.
function view:merge_chords(ids)
  if #ids < 2 then return nil end
  local count
  self:write(function(sc)
    local notes = {}
    for k = 2, #ids do
      local was = lift(sc, ids[k])
      for _, n in ipairs(was and was.notes or {}) do
        notes[#notes + 1] = n
      end
    end
    for _, n in ipairs(notes) do
      join_chord(sc, ids[1], { id = n.id, step = n.step, alter = n.alter, octave = n.octave })
    end
    local _, _, _, _, ev = D.find(sc, ids[1])
    count = ev and #ev.notes
  end)
  return count
end

-- Insert mode -----------------------------------------------------------------------------

--- Enter a note by its letter at the cursor, in the octave nearest the
--- note before it, as the key alters it; then step on, or stay for a chord.
function view:enter(letter, advance)
  local step = paw.music.nearest_step(letter, self.last and self.last.step or self.step)
  self:enter_step(step, model.key_pitch(step, (view.key())), advance)
end

--- Enter a note of a MIDI controller at the cursor: the pitch played, spelled
--- as the key of the music spells it. Step on, or stay for a chord.
function view:enter_pitch(pitch, advance) self:enter_step(model.spell(pitch, (view.key())).step, pitch, advance) end

--- Enter the note at a step of the staff and a pitch (the same note).
function view:enter_step(step, pitch, advance)
  local clip = self:clip()
  if not clip then return end
  local continues = self.last ~= nil
  -- MIDI ends at G9 and starts at C-1: past them the cursor stays.
  if pitch > 127 or pitch < 0 then
    return paw.notify(
      pitch > 127 and "no note that high: MIDI ends at G9" or "no note that low: MIDI starts at C-1",
      "warn"
    )
  end
  local building = self.chord and math.abs(self.chord.beat - self.beat) < EPS
  if not building then self.chord = { beat = self.beat, pitches = {} } end
  self.chord.pitches[pitch] = true
  local length = self:entry_length()
  local id = self:place(pitch, self.beat, length, building, nil, continues)
  if not id then return end
  self:audition(pitch)
  self.last = { id = id, step = step, pitch = pitch, beat = self.beat }
  self.step = step
  self:remember_chord()
  if advance then
    self.chord = nil
    self:step_on(1, length)
  else
    api.ui_redraw()
  end
end

--- Keep the chord being entered, for `R` to enter again.
function view:remember_chord()
  if not self.chord then return end
  local pitches = {}
  for p in pairs(self.chord.pitches) do
    pitches[#pitches + 1] = p
  end
  table.sort(pitches)
  self.again = { pitches = pitches, step = self.last and self.last.step }
end

--- Add a note an interval above the note just entered, in the key, to its
--- chord: `interval` 2 a second, 3 a third ... 8 an octave.
function view:add_interval(interval)
  local clip = self:clip()
  local last = self.last
  if not (clip and last) then return end
  local fifths = view.key()
  local step = last.step + interval - 1
  local pitch = model.key_pitch(step, fifths)
  if pitch > 127 then return paw.notify("no note that high", "warn") end
  if not (self.chord and math.abs(self.chord.beat - last.beat) < EPS) then
    self.chord = { beat = last.beat, pitches = { [last.pitch] = true } }
  end
  self.chord.pitches[pitch] = true
  local id = self:place(pitch, last.beat, self:entry_length(), true)
  self:audition(pitch)
  self.last = { id = id, step = step, pitch = pitch, beat = last.beat }
  self:remember_chord()
  api.ui_redraw()
end

--- Enter the chord entered last again at the cursor, and step on.
function view:repeat_chord()
  local again = self.again
  if not (again and #again.pitches > 0) then return paw.notify("nothing entered yet to repeat", "warn") end
  local id
  local length = self:entry_length()
  self:write(function(sc)
    for k, p in ipairs(again.pitches) do
      id = self:put(sc, spelled(p), self.beat, length, k > 1, true)
    end
  end)
  self.last = {
    id = id and view.now_id(id),
    step = again.step or self.step,
    pitch = again.pitches[#again.pitches],
    beat = self.beat,
  }
  self.chord = nil
  self:step_on(1, length)
end

--- Hold the chord just entered on by the chosen value, tied to a chord of
--- the same notes after it (over the barline if need be), and step on.
function view:tie_last()
  local last = self.last
  if not (self:clip() and last and last.id) then return end
  local finish
  self:write(function(sc)
    local note, ev, _, entry = D.find_note(sc, last.id)
    if not note then return false end
    local links = chain(sc, ev.id)
    local tail = links[#links]
    local f = D.frame(sc)
    local t = f.starts[tail.mi] + tail.at + D.length(tail.ev)
    local value = D.from_beats(self:written_length())
    local mi, at = D.locate(sc, t)
    D.ensure(sc, mi)
    local len
    local chosen = self:chosen_tuplet()
    local length = chosen and math.floor(value * chosen[2] / chosen[1] + 0.5) or value
    local span, tp = self:make_way(sc, (D.origin(sc) + t) / D.Q, entry.staff, length)
    local notes = {}
    for i, n in ipairs(tail.ev.notes) do
      notes[i] = { step = n.step, alter = n.alter, octave = n.octave }
    end
    if tp then
      local put, why = D.put_tuplet_chord(sc, mi, entry.staff, entry.voice, at, value, tp[1], tp[2], notes, span)
      if not put then
        paw.notify(why, "warn")
        return false
      end
      len = D.length(put)
    else
      len = length
      D.put_chord(sc, mi, entry.staff, entry.voice, at, len, notes)
    end
    for _, n in ipairs(tail.ev.notes) do
      n.tie = true
    end
    D.touch(sc, tail.mi)
    D.fix_ties(sc, entry.staff, entry.voice, tail.mi, mi)
    finish = (D.origin(sc) + t + len) / D.Q
  end)
  if not finish then return end
  self.chord = nil
  self:set(nil, finish)
end

--- Move by `n` times `length` beats (the chosen value), growing the clip
--- when it runs out. After a note, `length` is what it was entered with.
function view:step_on(n, length)
  local clip = self:clip()
  if not clip then return end
  local to = math.max(0, self.beat + n * (length or self:entry_length()))
  self:grow(clip, to + (n > 0 and EPS or 0))
  self:set(nil, to)
end

--- A rest of the chosen value at the cursor, then on.
function view:enter_rest()
  local length = self:entry_length()
  self:rest(self.beat, length, self:keep_staff())
  self.chord = nil
  self:step_on(1, length)
end

--- Change the last note entered, and what `.` enters again: `fn(note)`
--- gives its new spelling. Returns whether it changed.
function view:change_last(fn)
  local last = self.last
  if not (self:clip() and last and last.id) then return false end
  local pitch
  self:write(function(sc)
    local note = D.find_note(sc, last.id)
    if not note then return false end
    local sp = fn(note)
    if not sp then return false end
    respell(sc, note, sp)
    pitch = sp.pitch
  end)
  if not pitch then return false end
  if self.chord then
    self.chord.pitches[last.pitch] = nil
    self.chord.pitches[pitch] = true
  end
  for k, p in ipairs(self.again and self.again.pitches or {}) do
    if p == last.pitch then self.again.pitches[k] = pitch end
  end
  last.pitch = pitch
  self:audition(pitch)
  return true
end

--- Sharpen (1) or flatten (-1) the note just entered.
function view:inflect_last(dir)
  local fifths = view.key()
  self:change_last(function(note)
    local pitch = util.clamp(D.pitch(note) + dir, 0, 127)
    local alter = note.alter + dir
    return math.abs(alter) <= 1 and model.spelled(note.step, alter, pitch) or model.spell(pitch, fifths)
  end)
end

--- An octave up (1) or down (-1) for the note just entered.
function view:octave_last(dir)
  local changed = self:change_last(function(note)
    local pitch = D.pitch(note) + 12 * dir
    if pitch < 0 or pitch > 127 then return nil end
    return model.spelled(note.step, note.alter, pitch)
  end)
  if not changed then return end
  self.last.step = self.last.step + 7 * dir
  self.step = self.last.step
  if self.again then self.again.step = self.last.step end
end

--- Step back and remove what starts there in the entry voice of the cursor's staff.
function view:backspace()
  local clip = self:clip()
  if not clip or self.beat <= 0 then return end
  local staff_index = self:keep_staff()
  self:step_on(-1)
  self:write(function(sc)
    local mi, at = where(sc, self.beat)
    local staff = (sc.staves[staff_index] or sc.staves[1]).id
    local ev = chord_at(sc, mi, staff, self.voice or 1, at)
    if not ev then return false end
    lift(sc, ev.id)
  end)
  self.chord, self.last = nil, nil
end

--- Choose the value for entering notes: 4 a whole note, 1 a quarter.
function view:choose(value)
  self.value = value
  api.ui_redraw()
end

-- Opening ---------------------------------------------------------------------------------

local function open(self, clip)
  self.clip_id, self.beat, self.first, self.chord, self.last, self.cache = clip.id, 0, 1, nil, nil, nil
  -- Entry starts in voice 1, as it does on another staff (`view:activate`):
  -- the voice of the clip before is no voice of this one.
  self.parts, self.gone, self.voice, self.staff = nil, nil, 1, nil
  self.triplets, self.triplet_value, self.tuplet, self.again, self.push, self.repitch, self.grace, self.pending_grace =
    false, false, nil, nil, nil, nil, nil, nil
  local layout = self:layout()
  local first = model.events(layout)[1]
  self.step = 35
  for _, ev in ipairs(model.events(layout)) do
    if ev.notes then
      first = ev
      break
    end
  end
  if first and first.notes then
    self.step = first.notes[#first.notes].step
  else
    local start = paw.harmony.start_key(clip:get().part)
    if start then self.step = model.spell(start, (view.key())).step end
  end
  if first then self.beat = math.max(0, first.notes and first.start or 0) end
end

--- Open a MIDI clip as notation, in the terminal and in a window.
function view:edit(clip)
  if type(clip) == "number" then clip = paw.clip(clip) end
  if not clip then return paw.notify("no clip here", "warn") end
  if clip.kind ~= "midi" then return paw.notify("only MIDI clips can be shown as notation", "warn") end
  open(self, clip)
  paw.ui.edit("notation")
  if paw.canvas then paw.canvas.open("notation", { title = "Notation", width = 1100, height = 560 }) end
end

--- Open the clip a window's name gives (`:e notation://riff`, `:vs
--- notation://7`): by its name, its number or its address.
function view:open_target(target)
  local clip = paw.layout.clip_named(target)
  if not clip then return false, "no clip `" .. tostring(target) .. "`" end
  if clip.kind ~= "midi" then return false, "only MIDI clips can be shown as notation" end
  open(self, clip)
end

--- What a saved layout keeps of the window: the number of its clip, if
--- the clip is there (not undone or deleted).
function view:window_target()
  if self.clip_id and pcall(api.clip_get, self.clip_id) then return self.clip_id end
end

--- The clip to open: the clip of the note editor that has the keyboard,
--- else the one under the arrange cursor.
function view.target()
  local focused = paw.ui.focused
  local note = paw.editor.focused()
  if note then
    local c = note:clip()
    if c then return c end
  end
  if focused == "notation" and view:clip() then return view:clip() end
  return paw.cursor.clip()
end

return view
