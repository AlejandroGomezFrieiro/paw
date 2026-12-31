-- The full score and its parts: every part with MIDI as an instrument,
-- in orchestral order, and each instrument's part to play from.
--
-- The score has every instrument's staves in the order of an orchestra
-- (woodwinds, brass, percussion, keyboards and harp, voices, strings: by
-- the group a part is in, `paw.groups`, else by its name), a bracket over
-- each family with the barlines through it, a brace over an instrument of
-- two staves, the names in full on the first system and short after. It
-- is written at concert pitch. Condensed (`:staff.condense`), two players
-- of an instrument share a staff: `a2` where they play the same, `1.` or
-- `2.` where one rests, two voices where they part.
--
-- A part is one instrument written for its player: transposed (a part's
-- `meta.notation.transpose`, or "in Bb" in its name), bars of rest as
-- multi-measure rests, the score's rehearsal marks and tempo marks, cues
-- from other instruments (`:staff.cue`), systems that end in rests where a
-- page turns, and system breaks of its own. What a part keeps is the
-- part's `meta.notation.part`; what it shows is made from the MIDI each
-- time (`notation.files`' parts, one aligned score per part), so a part
-- is never out of date and never owns music of its own.
local api = paw.api
local util = paw.util
local view = require("notation")
local D = require("notation.doc")
local L = require("notation.layout")
local texts = require("notation.texts")
local midi = require("notation.midi")
local blank = require("notation.blank")
local instruments = require("notation.instruments")
local model = require("notation.model")
local roster = require("notation.roster")
local sign_page = require("notation.sign_page")
local times = require("notation.times")

local floor, abs = math.floor, math.abs
local EPS = 1e-6

local P = {}

-- Instruments ------------------------------------------------------------------------------------

--- The families in score order.
P.FAMILIES = {}
for i, family in ipairs(instruments.families) do
  P.FAMILIES[i] = family.name
end

--- A short name for an instrument, "Fl. 1".
P.short = instruments.short

--- What a part keeps for its printed part: `meta.notation.part`.
function P.own(part_id)
  local ok, t = pcall(api.part_get, part_id)
  local meta = ok and type(t.meta) == "table" and type(t.meta.notation) == "table" and t.meta.notation or {}
  return type(meta.part) == "table" and meta.part or {}, meta
end

--- Keep something for a printed part: `fn(part, notation)` changes copies
--- of `meta.notation.part` and `meta.notation`, written back as one edit.
function P.keep(part_id, fn)
  local t = api.part_get(part_id)
  local meta = util.merge(t.meta or {}, {})
  local own = type(meta.notation) == "table" and util.merge(meta.notation, {}) or {}
  local part = type(own.part) == "table" and util.merge(own.part, {}) or {}
  fn(part, own)
  own.part = next(part) and part or nil
  meta.notation = next(own) and own or nil
  api.part_set(part_id, "meta", meta)
  api.undo_checkpoint()
end

-- Transposition ----------------------------------------------------------------------------------

local LETTER = { C = 0, D = 1, E = 2, F = 3, G = 4, A = 5, B = 6 }
local PC = { [0] = 0, 2, 4, 5, 7, 9, 11 }
local SIGNS = { { "♭", -1, "b" }, { "♯", 1, "#" }, { "b", -1, "b" }, { "#", 1, "#" } }

--- A key's letter and sign at the start of `text`: the letter, the
--- sign's alteration and how it is typed, and what follows.
local function key_of(text)
  local letter, rest = tostring(text):match("^%s*([A-Ga-g])(.*)$")
  if not letter then return nil end
  for _, sign in ipairs(SIGNS) do
    if rest:sub(1, #sign[1]) == sign[1] then return letter:upper(), sign[2], sign[3], rest:sub(#sign[1] + 1) end
  end
  return letter:upper(), 0, "", rest
end

--- The fifths an interval moves a key by: `f` with `4f` steps and `7f`
--- semitones, the nearest to none.
local function fifths_of(steps, semis)
  local best
  for f = -11, 11 do
    if (4 * f - steps) % 7 == 0 and (7 * f - semis) % 12 == 0 and (not best or abs(f) < abs(best)) then best = f end
  end
  return best or 0
end

--- The interval a part is written at from how it sounds, `{ steps,
--- semis, fifths, name }`, from what a part says: `Bb` (an instrument in
--- B flat, sounding that far below C: written a major second up), `Eb up`
--- (sounding above: an E flat clarinet, written a minor third down),
--- `octave` after either for an octave more (`Bb octave`, a tenor sax;
--- `C up octave`, a piccolo; `C up 2 octaves`, a glockenspiel), `off`. Nil for none.
function P.interval(spec)
  local letter, alter, acc, rest = key_of(spec or "")
  if not letter then return nil end
  rest = rest:match("^%s*(.-)%s*$")
  local l = LETTER[letter]
  local pc = (PC[l] + alter) % 12
  local up = rest:find("up", 1, true) ~= nil
  local steps, semis
  if up then
    steps, semis = -l, -pc
  else
    steps, semis = (7 - l) % 7, (12 - pc) % 12
  end
  if rest:find("octave", 1, true) then
    local octaves = (up and -1 or 1) * (tonumber(rest:match("(%d+) octaves")) or 1)
    steps, semis = steps + 7 * octaves, semis + 12 * octaves
  end
  if steps == 0 and semis == 0 then return nil end
  return {
    steps = steps,
    semis = semis,
    fifths = fifths_of(steps, semis),
    name = letter .. acc .. (rest ~= "" and (" " .. rest) or ""),
  }
end

--- What a part says (see `P.interval`) to be written `steps` and `semis`
--- above how it sounds, or nil when no word of that kind says it.
function P.spec(steps, semis)
  for letter in pairs(LETTER) do
    for _, acc in ipairs({ "", "b", "#" }) do
      for _, rest in ipairs({ "", " up", " octave", " 2 octaves", " up octave", " up 2 octaves" }) do
        local iv = P.interval(letter .. acc .. rest)
        if iv and iv.steps == steps and iv.semis == semis then return iv.name end
      end
    end
  end
end

--- The interval a printed part is written at: its `meta.notation.transpose`,
--- else that of its instrument, in the key that its name gives.
function P.transposition(part_id) return P.interval(roster.written(part_id)) end

--- The steps, semitones and fifths a part is written at from a key of
--- `fifths`: the interval's, or the enharmonic interval where the key would
--- pass seven sharps or flats (a diminished third for a major second).
function P.written(iv, fifths)
  local steps, semis, f = iv.steps, iv.semis, iv.fifths
  local new = (fifths or 0) + f
  if abs(new) > 7 then
    f = f - 12 * (new > 0 and 1 or -1)
    local delta = (4 * f - steps) % 7
    if delta > 3 then delta = delta - 7 end
    steps = steps + delta
  end
  return steps, semis, f
end

--- A score written at an interval (in place): each note moved by its
--- steps and spelled to sound its semitones away, and the keys moved by
--- its fifths (see `P.written`). Returns the fifths the keys moved by.
function P.transpose_score(sc, iv, fifths)
  local steps, semis, f = P.written(iv, fifths)
  local function move(n)
    local d = D.diatonic(n) + steps
    local pitch = D.pitch(n) + semis
    n.octave, n.step = floor(d / 7) - 1, d % 7
    n.alter = pitch - D.pitch({ octave = n.octave, step = n.step, alter = 0 })
  end
  for mi, m in ipairs(sc.measures) do
    for _, entry in ipairs(m.voices or {}) do
      for _, ev in ipairs(entry.events) do
        for _, n in ipairs(ev.notes or {}) do
          move(n)
        end
      end
    end
    if m.key then m.key = { fifths = m.key.fifths + f } end
    D.touch(sc, mi)
  end
  return f
end

-- The instruments and their scores ---------------------------------------------------------------

--- Whether the notation keeps signs with a clip: a cut can leave a clip
--- that has no note and has a dynamic or a tempo mark.
local function has_signs(c)
  local own = times.kept(c)
  return next(own.marks or {}) ~= nil or next(own.bars or {}) ~= nil or next(own.slurs or {}) ~= nil
end

--- The clips that the staff of a part shows, in the order they start, and
--- the first with notes: its MIDI clips with notes or signs. A part whose
--- instrument is known shows its staff before it has music: its clips with
--- no notes, else a blank one (`notation.blank`). Nil when the part has no
--- staff. `opts.from` and `opts.to` as in `P.instruments`.
local function clips_of(seat, opts)
  if seat.own.hidden then return nil end
  local clips, clip, empty, sound = {}, nil, {}, false
  for _, c in ipairs(paw.part(seat.id):clips()) do
    local g = c:get()
    local inside = not opts.from or (g.start < opts.to and g.start + g.length > opts.from)
    if g.kind ~= "midi" then
      sound = true
    elseif inside then
      table.insert((g.note_count > 0 or has_signs(g)) and clips or empty, c)
    end
  end
  local function by_start(a, b) return a:get().start < b:get().start end
  table.sort(clips, by_start)
  for _, c in ipairs(clips) do
    clip = clip or c:get().note_count > 0 and c or nil
  end
  if clip then return clips, clip end
  if not (seat.said or seat.own.clef or seat.sure and not sound) then return nil end
  if #clips == 0 then clips = #empty > 0 and empty or { blank.open(blank.of(seat.id)) } end
  table.sort(clips, by_start)
  return clips, clips[1]
end

--- Every instrument of the score in its order (`notation.roster`): each part
--- that has a staff, `{ id, part, clips, clip, name, short, family,
--- transpose, group, with }`, `clips` and `clip` as `clips_of` gives them,
--- and `with` the part that shares its staff. `opts.parts` (ids) keeps those
--- parts alone; `opts.from`, `opts.to` (beats of the song) take each
--- part's clips that reach into that stretch.
function P.instruments(opts)
  opts = opts or {}
  local wanted
  if opts.parts then
    wanted = {}
    for _, id in ipairs(opts.parts) do
      wanted[id] = true
    end
  end
  local out = {}
  local seats, with = roster.score()
  for _, seat in ipairs(seats) do
    local shown = (not wanted or wanted[seat.id]) and not (paw.groups and paw.groups.is_group(seat.id))
    local clips, clip
    if shown then
      clips, clip = clips_of(seat, opts)
    end
    if clip then
      local own = P.own(seat.id)
      out[#out + 1] = {
        id = seat.id,
        part = paw.part(seat.id),
        clip = clip,
        clips = clips,
        name = own.name or seat.name,
        short = own.short or seat.short,
        family = seat.family,
        transpose = P.transposition(seat.id),
        group = seat.group,
        with = with[seat.id],
      }
    end
  end
  return out
end

--- The instrument of a part, from a list, or nil.
local function find(list, id)
  for i, e in ipairs(list) do
    if e.id == id then return e, i end
  end
end

--- A part's clips written on staves of one shape: where its clips would
--- choose different clefs, all of them on the staves that their notes
--- together choose, a grand staff for one high and one low
--- (`view.part_clefs`, which the view's own layouts take too).
local function one_clef(e)
  view.part_clefs[e.id] = nil
  if #e.clips < 2 then return end
  local shapes, pitches = {}, {}
  for _, clip in ipairs(e.clips) do
    local c, shape = clip:get(), {}
    for k, st in ipairs(view.score_of(c).staves) do
      shape[k] = tostring(st.clef)
    end
    shapes[table.concat(shape, "+")] = true
    for _, n in ipairs(view.notes_of(c)) do
      pitches[#pitches + 1] = n.pitch
    end
  end
  if next(shapes) and next(shapes, (next(shapes))) then
    local clefs = model.choose_clef(pitches)
    view.part_clefs[e.id] = #clefs == 2 and "grand" or clefs[1]
  end
end

--- Prefix the ids of a measure's events (and their tuplets'), so that
--- measures of several clips' scores stand together in one.
local function own_ids(m, prefix)
  m.id = prefix .. m.id
  for _, entry in ipairs(m.voices or {}) do
    for _, ev in ipairs(entry.events) do
      ev.id = prefix .. ev.id
      if ev.tuplet then ev.tuplet = util.merge(ev.tuplet, { id = prefix .. tostring(ev.tuplet.id) }) end
    end
  end
end

--- The level that a dynamic says from then on: an fp says p.
local function level_of(mk)
  local moment = midi.MOMENTS[mk.value]
  return moment and moment.after or midi.DYNAMICS[mk.value] and mk.value or nil
end

--- The level that holds on a staff before measure `mi`, of `marks` in
--- measures with the places `index`.
local function level_before(marks, index, mi, staff)
  local level, last = nil, -1
  for _, mk in ipairs(marks) do
    local at = mk.kind == "dynamic" and mk.staff == staff and mk.from and index[mk.from.measure]
    local place = at and at < mi and level_of(mk) and at * D.W * 64 + D.ticks(mk.from.at or { 0, 1 })
    if place and place >= last then
      level, last = level_of(mk), place
    end
  end
  return level
end

--- The clip of each measure, by its place in `group`: the one that plays
--- then (the one starting latest, where clips overlap, and one with notes
--- before one with none), or the first one that starts in the measure. A
--- measure that no clip plays has none.
local function owners_of(group, first)
  local owners, f = {}, D.frame(group[1].score)
  for mi in ipairs(group[1].score.measures) do
    local at = first + f.starts[mi] / D.Q
    local finish, later = at + f.lengths[mi] / D.Q, nil
    for k, p in ipairs(group) do
      local c = p.clip:get()
      local plays = at >= c.start - EPS and at < c.start + c.length - EPS
      if plays and (not owners[mi] or c.note_count > 0) then owners[mi] = k end
      if c.start > at and c.start < finish - EPS then later = later or k end
    end
    owners[mi] = owners[mi] or later
  end
  return owners
end

--- Whether the item of the bar where the page of a clip starts says `field`
--- itself: what holds there from a bar before is not kept at that place.
local function said_at_start(c, field, staff)
  local from = times.page(c)
  for _, b in ipairs(times.kept(c).bars or {}) do
    if abs(b.at - from) < 1e-3 and b[field] and (not staff or b[field][staff] or b[field][tostring(staff)]) then
      return true
    end
  end
  return false
end

--- Take the key and the clefs that a clip only holds from before it off its
--- first measure `mi`, where the score `sc` has them in force already.
local function drop_held(sc, mi, c)
  local m = sc.measures[mi]
  local key
  for i = 1, mi - 1 do
    key = sc.measures[i].key or key
  end
  if m.key and key and m.key.fifths == key.fifths and not said_at_start(c, "key") then m.key = nil end
  for k, st in ipairs(sc.staves) do
    local clef = st.clef
    for i = 1, mi - 1 do
      clef = sc.measures[i].clef and sc.measures[i].clef[st.id] or clef
    end
    if m.clef and m.clef[st.id] == clef and not said_at_start(c, "clef", k) then m.clef[st.id] = nil end
  end
  if m.clef and not next(m.clef) then m.clef = nil end
end

--- The marks of a group of clips in the score `sc`, whose measures are
--- taken from them. `placed(ref, k)` gives a place in the score of clip `k`
--- as one of `sc`, and whether the clip says what is there. What a cut left in
--- two clips, a slur or a level that holds, is there once.
local function join_marks(group, sc, first, placed)
  local marks, index = {}, {}
  for mi, m in ipairs(sc.measures) do
    index[m.id] = mi
  end
  -- The spans of the clip before by their ids, with the beat of the song
  -- where each starts. When bars were taken out between two clips that touch,
  -- the pieces of a span start at two beats, and the first goes on to the end
  -- of its clip.
  local before, reached = {}, nil
  for k, p in ipairs(group) do
    local c, mine = p.clip:get(), {}
    local start = c.start
    local touches = reached and abs(reached - start) < 1e-3
    reached = start + c.length
    local after = group[k + 1] and abs(group[k + 1].clip:get().start - reached) < 1e-3
    local function beat_of(ref) return start + (midi.beat_of(p.score, ref) or 0) - (p.beat - first) end
    -- A span that ends where the next clip starts has its end there. The page
    -- of the clip alone stops it just before.
    local function end_of(mk, at)
      for _, own in ipairs(after and times.kept(c).marks or {}) do
        if own.id == mk.id and own.to and abs(own.at + start - at) < 1e-3 and abs(own.to - c.length) < EPS then
          local mi, ticks = D.locate(sc, D.from_beats(reached - first))
          if sc.measures[mi] then return { measure = sc.measures[mi].id, at = D.ratio(ticks) } end
        end
      end
      return (placed(mk.to, k))
    end
    for _, mk in ipairs(p.score.marks or {}) do
      local from, owned = nil, false
      if mk.from then
        from, owned = placed(mk.from, k)
      end
      local at = mk.to and (mk.past and start + mk.past or beat_of(mk.from))
      local to = mk.to and end_of(mk, at)
      local span = to and { at = at, goes_on = beat_of(mk.to) > reached - 2e-3 }
      local one = mk.past and to and before[mk.id]
      local held = mk.past
        and mk.kind == "dynamic"
        and level_before(marks, index, index[from.measure], mk.staff) == level_of(mk)
      if
        one
        and one.mark.kind == mk.kind
        and one.mark.value == mk.value
        and (abs(one.at - at) < 1e-3 or touches and one.goes_on)
      then
        one.mark.to = to
        span.mark = one.mark
      elseif owned and not held then
        local copy = k == 1 and mk or D.copy(mk)
        copy.id = k == 1 and mk.id or "c" .. k .. "." .. tostring(mk.id)
        copy.from, copy.to = from, to
        marks[#marks + 1] = copy
        if span then span.mark = copy end
      end
      if span and span.mark then mine[mk.id] = span end
    end
    before = mine
  end
  return marks
end

--- One score of a part's clips, each aligned on the timeline (their
--- `notation.files` parts): each measure from its clip (`owners_of`), with
--- its marks; a measure no clip plays is a bar of rest. `owners[mi]` is the
--- clip of measure mi.
local function compose(group, first)
  local base = group[1]
  local owners = owners_of(group, first)
  if #group > 1 then
    local sc = base.score
    for _, p in ipairs(group) do
      if p.clip:get().note_count > 0 then
        sc.staves = p.score.staves
        break
      end
    end
    local places = {}
    for k, p in ipairs(group) do
      places[k] = {}
      for mi, m in ipairs(p.score.measures) do
        places[k][m.id] = mi
      end
    end
    for mi = 1, #sc.measures do
      local k = owners[mi]
      if k and k > 1 then
        sc.measures[mi] = D.copy(group[k].score.measures[mi])
        own_ids(sc.measures[mi], "c" .. k .. ".")
        if owners[mi - 1] ~= k then drop_held(sc, mi, group[k].clip:get()) end
      end
    end
    sc._frame = nil
    -- The measures taken and their events have new ids. A place in a measure
    -- of no clip is of clip `k`: a level can stand at the end of the last bar.
    sc.marks = join_marks(group, sc, first, function(ref, k)
      local mi = places[k][ref.measure]
      if not mi then return ref, true end
      local mine = (owners[mi] or k) == k
      if mine and k == 1 then return ref, true end
      local out = { measure = sc.measures[mi].id, at = ref.at }
      if owners[mi] == k and ref.event then out.event = "c" .. k .. "." .. ref.event end
      return out, mine
    end)
    sc._frame = nil
  end
  local out = base
  out.owners, out.held = {}, {}
  for mi in ipairs(base.score.measures) do
    out.owners[mi] = group[owners[mi] or 1].clip
    out.held[mi] = owners[mi] ~= nil
  end
  return out
end

--- Barlines, repeats, endings and key changes belong to the whole score:
--- what one instrument has at a bar, every instrument has there. Where two
--- differ, the one higher in the score decides. The scores are at concert
--- pitch.
local function share_bars(parts)
  for mi in ipairs(parts[1] and parts[1].score.measures or {}) do
    for _, key in ipairs({ "barline", "repeat_start", "volta", "key" }) do
      local value
      for _, p in ipairs(parts) do
        local m = p.score.measures[mi]
        value = value or (m and m[key])
      end
      for _, p in ipairs(value and parts or {}) do
        local m = p.score.measures[mi]
        if m then m[key] = value end
      end
    end
  end
end

--- Each instrument's score, all on one timeline and as many bars long
--- (`notation.files`' parts), made of every clip of its part (see
--- `compose`): concert pitch, or as each is written with `written`, and as
--- a file has them with `for_file`. Each score is a copy, its measures laid
--- out afresh.
local function scores(list, written, for_file)
  local clips, of = {}, {}
  for i, e in ipairs(list) do
    one_clef(e)
    for _, c in ipairs(e.clips) do
      clips[#clips + 1] = c
      of[#clips] = i
    end
  end
  local all = view.files.parts(clips, for_file)
  local first = math.huge
  for _, p in ipairs(all) do
    first = math.min(first, p.beat)
  end
  local groups = {}
  for k, p in ipairs(all) do
    p.clip = clips[k]
    groups[of[k]] = groups[of[k]] or {}
    table.insert(groups[of[k]], p)
  end
  local parts = {}
  for i, group in ipairs(groups) do
    local p = compose(group, first)
    parts[i] = p
    p.entry = list[i]
  end
  share_bars(parts)
  for i, p in ipairs(parts) do
    for mi in ipairs(p.score.measures) do
      D.touch(p.score, mi)
    end
    if written and list[i].transpose then
      p.fifths = (p.fifths or 0) + P.transpose_score(p.score, list[i].transpose, p.fifths)
    end
  end
  return parts, first
end
P.scores = scores

--- The clef of a part at concert pitch, on a staff whose first clef is
--- `first`: a low part that sounds an octave below its notes has the 8 of
--- that octave under the clef, after a change of clef too.
function P.concert_clef(transpose, clef, first)
  local octave = transpose and transpose.steps == 7 and transpose.semis == 12
  local eighth = octave and (first or clef) == "bass" and (clef == "bass" or clef == "treble")
  return eighth and clef .. "8" or clef
end

local function at_concert(p, transpose)
  local first = {}
  for i, staff in ipairs(p.score.staves) do
    first[staff.id] = staff.clef
    p.score.staves[i] = util.merge(staff, { clef = P.concert_clef(transpose, staff.clef) })
  end
  for _, m in ipairs(p.score.measures) do
    local clefs = m.clef and {}
    for id, clef in pairs(m.clef or {}) do
      clefs[id] = P.concert_clef(transpose, clef, first[id])
    end
    m.clef = clefs
  end
end

--- Every part of the score in its order, as the writers of files take them:
--- made of all its clips, with its names and the bracket of its family.
--- With `written`, each is as it is played, with what takes it to concert
--- pitch.
function P.file_parts(written)
  local list = P.instruments()
  if #list == 0 then error("no part has MIDI", 0) end
  local parts, number = scores(list, false, true), 0
  for i, p in ipairs(parts) do
    local e = list[i]
    p.name, p.short = e.name, e.short
    if written and e.transpose then
      p.transpose = e.transpose
      p.fifths = (p.fifths or 0) + P.transpose_score(p.score, e.transpose, p.fifths)
    else
      at_concert(p, e.transpose)
    end
    local family = instruments.families[e.family]
    local first = not (list[i - 1] and list[i - 1].family == e.family)
    local last = not (list[i + 1] and list[i + 1].family == e.family)
    if family and family.bracket and not (first and last) then
      if first then
        number = number + 1
        p.group = { name = family.name:gsub("^%l", string.upper), number = number, through = family.through }
      end
      if last then p.group_end = number end
    end
  end
  return parts
end

--- A part's score laid out over the whole timeline, its marks on it. Each
--- written note knows the note that plays it by its place among its
--- clip's notes (`index`), as the view's own layout does, so that a staff
--- of the score is edited as its clip is.
local function lay(p, number)
  local sc = p.score
  local f = D.frame(sc)
  local layout = L.layout(
    sc,
    { length = (D.origin(sc) + f.finish) / D.Q, fifths = p.fifths or 0, grid = paw.opt.notation_grid, number = number }
  )
  -- Each measure's notes are its clip's (`p.owners`), and say so (`clip`).
  local places = {}
  for mi, m in ipairs(layout.measures) do
    local clip = p.owners and p.owners[mi] or p.entry.clip
    local place = places[clip.id]
    if not place then
      place = {}
      for i, n in ipairs(view.notes_of(clip:get())) do
        if n.id then place["n" .. n.id] = i end
      end
      places[clip.id] = place
    end
    for _, evs in ipairs(m.staves) do
      for _, ev in ipairs(evs) do
        ev.clip = clip.id
        for _, n in ipairs(ev.notes or {}) do
          n.index = place[n.head or n.id]
        end
        for _, n in ipairs(ev.grace or {}) do
          n.index = place[n.id]
        end
      end
    end
  end

  view.decorate(layout, p.entry.clip)
  return layout
end

--- The bar number the timeline starts at.
local function first_number(beat)
  local bars = view.bars(beat, 1)
  return bars[1] and bars[1].number or 1
end

--- Rehearsal marks and tempo marks belong to the whole score: what any
--- instrument has is given to every layout, on its top staff.
local function share(layouts)
  for i = 1, #layouts[1].measures do
    local rehearsal, tempos, seen = nil, {}, {}
    for _, lay_ in ipairs(layouts) do
      local mm = lay_.measures[i]
      rehearsal = rehearsal or (mm and mm.rehearsal)
      for _, mk in ipairs(mm and mm.marks or {}) do
        local key = mk.kind == "tempo" and (mk.at .. ":" .. tostring(mk.value))
        if key and not seen[key] then
          seen[key] = true
          tempos[#tempos + 1] = mk
        end
      end
    end
    for _, lay_ in ipairs(layouts) do
      local mm = lay_.measures[i]
      if mm then
        mm.rehearsal = rehearsal
        local list = {}
        for _, mk in ipairs(mm.marks or {}) do
          if mk.kind ~= "tempo" then list[#list + 1] = mk end
        end
        for _, mk in ipairs(tempos) do
          list[#list + 1] = util.merge(mk, { staff = 1 })
        end
        mm.marks = list
      end
    end
  end
end

-- Multi-measure rests and page turns -------------------------------------------------------------

--- Whether a measure is only rests, with nothing but a tempo mark
--- written in it.
local function resting(m)
  for _, mk in ipairs(m.marks or {}) do
    if mk.kind ~= "tempo" then return false end
  end
  for _, evs in ipairs(m.staves) do
    for _, ev in ipairs(evs) do
      if ev.kind ~= "rest" or ev.art then return false end
    end
  end
  return true
end
P.resting = resting

--- Whether something is written at a measure's start that a player must
--- see: a multi-measure rest starts again there.
local function starts(m)
  return m.rehearsal or m.key_change or m.clef_change or m.repeat_start or m.volta or #(m.marks or {}) > 0
end

--- Bars of rest in a row as one measure that counts them (`multirest`),
--- broken where a rehearsal mark, a tempo mark, a key, clef or time
--- signature, a repeat or another barline is written. Returns the layout,
--- its measures numbered again.
function P.multirests(layout)
  local list, out = layout.measures, {}
  local i, n = 1, #layout.measures
  local function same_meter(a, b) return a.meter.num == b.meter.num and a.meter.den == b.meter.den end
  while i <= n do
    local m = list[i]
    local j = i
    if resting(m) then
      while
        j < n
        and not (list[j].repeat_end or list[j].barline)
        and resting(list[j + 1])
        and not starts(list[j + 1])
        and same_meter(list[j + 1], m)
      do
        j = j + 1
      end
    end
    local index = #out + 1
    if j > i then
      local length = list[j].start + list[j].length - m.start
      local count = j - i + 1
      m.multirest, m.length, m.staves = count, length, {}
      m.repeat_end, m.barline = list[j].repeat_end, list[j].barline
      for k = 1, #layout.staves do
        m.staves[k] = {
          {
            kind = "rest",
            whole = true,
            multirest = count,
            start = m.start,
            length = length,
            base = 4,
            dots = 0,
            voice = 1,
            staff = k,
            measure = index,
          },
        }
      end
    else
      for _, evs in ipairs(m.staves) do
        for _, ev in ipairs(evs) do
          ev.measure = index
        end
      end
    end
    m.index = index
    out[index] = m
    i = j + 1
  end
  layout.measures = out
  return layout
end

-- Cues -------------------------------------------------------------------------------------------

--- Another instrument's notes written small in a part's bars of rest over
--- a stretch, to come in by: as this part is written, on its clef, the
--- other's short name over them. `cue = { from = part id, at, to }` in
--- beats of the timeline.
local function put_cue(layout, cue, source)
  local named = false
  for i, m in ipairs(layout.measures) do
    local sm = source.measures[i]
    if sm and m.start >= cue.at - EPS and m.start < cue.to - EPS and resting(m) then
      local evs = {}
      for _, ev in ipairs(sm.staves[1] or {}) do
        if ev.voice == 1 and not ev.whole then
          evs[#evs + 1] = setmetatable(
            { cue = true, beam = false, stem = ev.stem and 1 or nil, shift = ev.kind == "rest" and 2 or nil },
            { __index = ev }
          )
        end
      end
      if #evs > 0 then
        -- The bar's own rest stays, out of the way under the cue.
        local own = m.staves[1][1]
        evs[#evs + 1] = setmetatable({ shift = -4 }, { __index = own })
        m.staves[1] = evs
        if not named then
          m.marks = m.marks or {}
          table.insert(m.marks, { at = m.start, kind = "text", value = source.cue_name, staff = 1 })
          named = true
        end
      end
    end
  end
end

--- Give a source's score the clef and key changes of the part it cues in,
--- which its player reads.
local function read_as(source, part)
  local staff = part.staves[1].id
  for i, m in ipairs(source.measures) do
    local own = part.measures[i]
    local clef = own and own.clef and own.clef[staff]
    m.key, m.clef = own and own.key, clef and { [source.staves[1].id] = clef } or nil
    D.touch(source, i)
  end
end

-- Laying out ------------------------------------------------------------------------------------

--- The bar numbers a part asks to start a system at, as measure indices.
local function part_breaks(layout, own)
  local by_number = {}
  for i, m in ipairs(layout.measures) do
    by_number[m.number] = i
  end
  local breaks, joins = {}, {}
  for _, b in ipairs(own.breaks or {}) do
    if by_number[b] then breaks[by_number[b]] = true end
  end
  for _, b in ipairs(own.joins or {}) do
    if by_number[b] then joins[by_number[b]] = true end
  end
  return breaks, joins
end

--- The printed part of a part, as its player reads it. `opts.concert` leaves it
--- at concert pitch.
function P.part_layout(part_id, opts)
  opts = opts or {}
  local list = P.instruments()
  local entry = find(list, part_id)
  if not entry then return nil, "no MIDI on that part" end
  local parts, first = scores(list, not opts.concert)
  local number = first_number(first)
  local layouts, mine = {}, nil
  for i, p in ipairs(parts) do
    layouts[i] = lay(p, number)
    if p.entry == entry then mine = i end
  end
  share(layouts)
  local layout = layouts[mine]
  local own = P.own(part_id)
  local concert = #(own.cues or {}) > 0 and scores(list, false)
  for _, cue in ipairs(own.cues or {}) do
    local src, si = find(list, cue.from)
    if src then
      -- The other instrument written as this one is, on this one's clef.
      local sc = D.copy(concert[si].score)
      if not opts.concert and entry.transpose then P.transpose_score(sc, entry.transpose, concert[si].fifths) end
      sc.staves = { { id = sc.staves[1].id, clef = layout.staves[1] } }
      read_as(sc, parts[mine].score)
      local source =
        L.layout(sc, { length = (D.origin(sc) + D.frame(sc).finish) / D.Q, fifths = layout.fifths, number = number })
      source.cue_name = src.short
      put_cue(layout, { at = cue.at - first, to = cue.to - first }, source)
    end
  end
  P.multirests(layout)
  local turns = {}
  for i, m in ipairs(layout.measures) do
    if m.multirest or resting(m) then turns[i] = true end
  end
  local breaks, joins = part_breaks(layout, own)
  layout.turns = turns
  layout.asked = { breaks = breaks, joins = joins, per = own.per_system, rests = turns }
  layout.parts = { part_id }
  -- How far the written notes stand from the sounding ones, for the
  -- cursor, which goes by the clip's.
  if not opts.concert and entry.transpose then
    local steps, _, f = P.written(entry.transpose, (view.key()))
    layout.written = { steps = steps, fifths = f }
  end
  local ids = {}
  for k, c in ipairs(entry.clips) do
    ids[k] = c.id
  end
  layout.units = {
    {
      first = 1,
      last = #layout.staves,
      parts = { part_id },
      clips = ids,
      players = { ids },
      family = entry.family,
      group = entry.group,
      name = entry.name,
    },
  }
  -- "Clarinet in B♭" over the part, unless its name says so already.
  local key = entry.transpose and entry.transpose.name:match("^%S+"):gsub("^(%u)b$", "%1♭"):gsub("^(%u)#$", "%1♯")
  layout.part_name = entry.name .. ((key and not entry.name:find(" in ", 1, true)) and (" in " .. key) or "")
  layout.start_beat, layout.look_of = first, part_id
  return layout
end

--- The families whose players share a staff in a condensed score. Strings
--- and voices of one name play in sections, each on a staff.
local CONDENSED = { woodwinds = true, brass = true }

--- Two players of one name ("Flute 1" and "Flute 2") share a staff in a
--- condensed score, and two that the project puts together (`with`) always do.
local function same_instrument(a, b)
  local base, number = instruments.without_player(a.name)
  return number and a.family == b.family and base == instruments.without_player(b.name)
end
local function pairs_with(a, b, condensed)
  if a.with or b.with then return a.with == b.id end
  return condensed and CONDENSED[P.FAMILIES[a.family]] and same_instrument(a, b)
end

--- The full and the short name of a staff of two players: "Flute 1.2".
local function pair_names(a, b)
  if not same_instrument(a, b) then return a.name .. " / " .. b.name, a.short .. " / " .. b.short end
  local before, first, after = instruments.player(a.name)
  local _, second = instruments.player(b.name)
  local players = first .. (second and "." .. second or "")
  local full = (before .. " " .. players .. " " .. after):match("^%s*(.-)%s*$")
  return full, P.short((instruments.without_player(a.name))) .. " " .. players
end

--- Whether the scores of two players are one staff each on the same clef in
--- every bar. In a bar where one of them has no clip, only the other reads:
--- they then get the clef change of the other too.
local function one_staff(a, b)
  local sa, sb = a.score, b.score
  if #sa.staves ~= 1 or #sb.staves ~= 1 then return false end
  local ka, kb = sa.staves[1].id, sb.staves[1].id
  local ca, cb = sa.staves[1].clef, sb.staves[1].clef
  local given = {}
  for mi, ma in ipairs(sa.measures) do
    local mb = sb.measures[mi]
    local na, nb = ma.clef and ma.clef[ka], mb.clef and mb.clef[kb]
    if a.held[mi] and not b.held[mi] then
      nb = na
    elseif b.held[mi] and not a.held[mi] then
      na = nb
    end
    ca, cb = na or ca, nb or cb
    if ca ~= cb then return false end
    given[mi] = na or nb
  end
  for mi, clef in pairs(given) do
    sa.measures[mi].clef, sb.measures[mi].clef = { [ka] = clef }, { [kb] = clef }
  end
  return true
end

--- Whether two staves' events in a bar are the same: rhythm, pitches and signs.
local function same(ea, eb)
  if #ea ~= #eb then return false end
  for i, a in ipairs(ea) do
    local b = eb[i]
    if
      a.kind ~= b.kind
      or abs(a.start - b.start) > EPS
      or abs(a.length - b.length) > EPS
      or #(a.notes or {}) ~= #(b.notes or {})
    then
      return false
    end
    for k, n in ipairs(a.notes or {}) do
      if n.pitch ~= b.notes[k].pitch or n.pos ~= b.notes[k].pos then return false end
    end
    if a.arpeggio ~= b.arpeggio or sign_page.signature(a) ~= sign_page.signature(b) then return false end
  end
  return true
end

local function only_rests(evs)
  for _, ev in ipairs(evs) do
    if ev.kind ~= "rest" then return false end
  end
  return true
end

--- Two players' events as two voices of a staff: the first's stems up,
--- the second's down, rests out of each other's way.
local function voices(ea, eb)
  local out = {}
  for k, list in ipairs({ ea, eb }) do
    local dir = k == 1 and 1 or -1
    for _, ev in ipairs(list) do
      out[#out + 1] = setmetatable({
        voice = k,
        player = k,
        under = k == 2,
        stem = ev.stem and dir or nil,
        beam = ev.beam and (k .. ":" .. tostring(ev.beam)) or nil,
        shift = ev.kind == "rest" and 2 * dir or nil,
      }, { __index = ev })
    end
  end
  table.sort(
    out,
    function(a, b) return a.start < b.start - EPS or (abs(a.start - b.start) < EPS and a.voice < b.voice) end
  )
  return out
end

--- The second player's events, said to be theirs.
local function seconds(list)
  local out = {}
  for i, ev in ipairs(list) do
    out[i] = setmetatable({ player = 2 }, { __index = ev })
  end
  return out
end

--- The bars (by number) a condensed pair is written apart in, though they
--- play the same there: `:score.split`, kept with the first player's part
--- (`meta.notation.part.split`).
function P.split_bars(part_id)
  local set = {}
  for _, n in ipairs(P.own(part_id).split or {}) do
    set[n] = true
  end
  return set
end

--- What two marks have in common that one of them stands for both.
local function mark_key(mk)
  local shown = mk.shown or {}
  return table.concat({ mk.kind, mk.at, mk.to or "", tostring(mk.value), shown.value or "", shown.second or "" }, ":")
end

local LOUD = { dyn = true, cresc = true, dim = true }

--- Whether two players read the marks of a bar as one: the same lines and
--- techniques, and no loudness of one against that of the other.
local function agree(ma, mb)
  local function own(a, b)
    local known, loud, other = {}, false, false
    for _, mk in ipairs(b.marks or {}) do
      known[mark_key(mk)] = true
    end
    for _, mk in ipairs(a.marks or {}) do
      local alone = not known[mark_key(mk)]
      loud = loud or alone and LOUD[mk.kind] ~= nil
      other = other or alone and (mk.kind == "line" or mk.kind == "technique")
    end
    return loud, other
  end
  local loud_a, other_a = own(ma, mb)
  local loud_b, other_b = own(mb, ma)
  return not (other_a or other_b or loud_a and loud_b)
end

--- The marks of a bar of two players on one staff, each that both have one
--- time. Where they play apart, a mark of one says whose it is (`player`), a
--- line and a technique of the second go under the staff (`below`), and where
--- both have a loudness of their own, that of the first goes over it (`over`).
local function shared_marks(ma, mb, apart)
  local seen, second, marks = {}, {}, {}
  for _, mk in ipairs(ma.marks or {}) do
    seen[mark_key(mk)] = false
  end
  local loud = false
  for _, mk in ipairs(mb.marks or {}) do
    if seen[mark_key(mk)] == nil then
      second[#second + 1] = mk
      loud = loud or LOUD[mk.kind]
    else
      seen[mark_key(mk)] = true
    end
  end
  for _, mk in ipairs(ma.marks or {}) do
    local own = apart and not seen[mark_key(mk)]
    local over = loud and LOUD[mk.kind] ~= nil
    marks[#marks + 1] = own and setmetatable({ player = 1, over = over }, { __index = mk }) or mk
  end
  for _, mk in ipairs(second) do
    local below = mk.kind == "line" or mk.kind == "technique"
    marks[#marks + 1] = apart and setmetatable({ player = 2, below = below }, { __index = mk }) or mk
  end
  return marks
end

--- Two players condensed onto one staff, bar by bar: the same music once
--- (`a2`), one player's alone (`1.` or `2.`), or both as two voices; the
--- label written where it changes. The bars numbered in `split` are two
--- voices even where they are the same. Each event says whose it is
--- (`player`, 1 or 2; an `a2` event is the first's and stands for both).
function P.condense(la, lb, split)
  split = split or {}
  local out = setmetatable({ measures = {} }, { __index = la })
  local state
  for i, ma in ipairs(la.measures) do
    local mb = lb.measures[i] or ma
    local ea, eb = ma.staves[1] or {}, mb.staves[1] or {}
    local ra, rb = only_rests(ea), only_rests(eb)
    local evs, now
    if ra and rb then
      evs = ea
    elseif rb then
      evs, now = ea, "1."
    elseif ra then
      evs, now = seconds(eb), "2."
    elseif same(ea, eb) and agree(ma, mb) and not split[ma.number] then
      evs, now = ea, "a2"
    else
      evs, now = voices(ea, eb), "div."
    end
    local marks = shared_marks(ma, mb, now == "div.")
    if now and now ~= state and now ~= "div." then
      marks[#marks + 1] = { at = ma.start, kind = "text", value = now, staff = 1 }
    end
    if now then state = now end
    out.measures[i] = setmetatable({ staves = { evs }, marks = marks, condensed = now }, { __index = ma })
  end
  return out
end

--- Put staff `k` of an instrument's measure in a measure of the score, as
--- its staff `at`: what is written on it and its own clef, `clef` unless the
--- measure has another.
local function put_staff(measure, at, m, k, clef)
  measure.staves[at] = m.staves[k]
  measure.clefs[at] = m.clefs and m.clefs[k] or clef
  local change = m.clef_change and m.clef_change[k]
  if change then
    measure.clef_change = measure.clef_change or {}
    measure.clef_change[at] = change
  end
end

--- Whether two parts can share a staff: one staff each, with the same clef in
--- every bar.
function P.fits(a, b)
  local list = P.instruments({ parts = { a, b } })
  if #list < 2 then return false end
  local parts = scores(list, false)
  return one_staff(parts[1], parts[2])
end

--- The full score at concert pitch: every instrument's staves in order,
--- named, bracketed by family. `opts.condensed` puts two players of a
--- woodwind or a brass instrument on one staff, and two that the project
--- puts together always share one; `opts.parts`, `opts.from` and `opts.to` say
--- which instruments, as for `P.instruments`. `units` lists what stands
--- on the page, in order: `{ first, last, parts, clips, players, family,
--- group, name, condensed }`, its staves and the parts and clips they show
--- (every MIDI clip of its parts, and each player's, two on a condensed
--- staff, which says how each bar is written, by measure).

function P.score_layout(opts)
  opts = opts or {}
  local list = P.instruments(opts)
  if #list == 0 then return nil, opts.parts and "none of those parts has MIDI" or "no part has MIDI" end
  local parts, first = scores(list, false)
  local number = first_number(first)
  local layouts, paired, after = {}, {}, 0
  for i, p in ipairs(parts) do
    local b = i > after and parts[i + 1]
    if b and pairs_with(list[i], list[i + 1], opts.condensed) and one_staff(p, b) then
      paired[i], after = true, i + 1
    elseif i > after then
      at_concert(p, list[i].transpose)
    end
  end
  for i, p in ipairs(parts) do
    layouts[i] = lay(p, number)
  end
  share(layouts)
  -- What goes on the page: an instrument, or two condensed.
  local units = {}
  local i = 1
  while i <= #list do
    local a, b = list[i], list[i + 1]
    if paired[i] then
      local full, short = pair_names(a, b)
      units[#units + 1] = {
        layout = P.condense(layouts[i], layouts[i + 1], P.split_bars(a.id)),
        entry = a,
        entries = { a, b },
        parts = { a.id, b.id },
        full = full,
        short = short,
      }
      i = i + 2
    else
      units[#units + 1] =
        { layout = layouts[i], entry = a, entries = { a }, parts = { a.id }, full = a.name, short = a.short }
      i = i + 1
    end
  end
  local top = layouts[1]
  local out = setmetatable({
    staves = {},
    parts = {},
    labels = {},
    brackets = {},
    braces = {},
    spans = {},
    units = {},
    asked = { breaks = {}, joins = {} },
  }, { __index = top })
  out.measures = {}
  for mi, m in ipairs(top.measures) do
    out.measures[mi] = setmetatable(
      { staves = {}, marks = {}, rehearsal = m.rehearsal, clefs = {}, clef_change = false },
      { __index = m }
    )
  end
  local run
  for _, u in ipairs(units) do
    local base = #out.staves
    for k, clef in ipairs(u.layout.staves) do
      out.staves[base + k] = clef
      out.parts[base + k] = u.parts[1]
      for mi, m in ipairs(u.layout.measures) do
        put_staff(out.measures[mi], base + k, m, k, clef)
      end
    end
    local count = #u.layout.staves
    for mi, m in ipairs(u.layout.measures) do
      for _, mk in ipairs(m.marks or {}) do
        -- Tempo marks once, over the score.
        if mk.kind ~= "tempo" or base == 0 then
          out.measures[mi].marks[#out.measures[mi].marks + 1] = setmetatable(
            { staff = base + (mk.staff or 1) },
            { __index = mk }
          )
        end
      end
    end
    out.labels[#out.labels + 1] = { first = base + 1, last = base + count, full = u.full, short = u.short }
    -- Every clip of the staff's parts, and each player's own.
    local clips, players = {}, {}
    for k, e in ipairs(u.entries) do
      players[k] = {}
      for _, c in ipairs(e.clips) do
        clips[#clips + 1] = c.id
        table.insert(players[k], c.id)
      end
    end
    -- A condensed staff says how each bar is written: "a2", "1.", "2.", "div.".
    local condensed
    if #u.parts > 1 then
      condensed = {}
      for mi, m in ipairs(u.layout.measures) do
        condensed[mi] = m.condensed or false
      end
    end
    out.units[#out.units + 1] = {
      first = base + 1,
      last = base + count,
      parts = u.parts,
      clips = clips,
      players = players,
      family = u.entry.family,
      group = u.entry.group,
      name = u.full,
      condensed = condensed,
    }
    if count == 2 then out.braces[#out.braces + 1] = { base + 1, base + 2 } end
    -- A bracket goes over two or more instruments of a family, and the
    -- barlines run through a family that has them so (`instruments.families`).
    local family = u.entry.family
    local signs = instruments.families[family] or { through = true }
    if run and run.family == family then
      run.last[2] = base + count
      if signs.bracket then
        if run.count == 1 then out.brackets[#out.brackets + 1] = run.last end
        run.count = run.count + 1
      end
    else
      run = { family = family, last = { base + 1, base + count }, count = 1 }
    end
    if signs.through and run.span then
      run.span[2] = base + count
    else
      run.span = { base + 1, base + count }
      out.spans[#out.spans + 1] = run.span
    end
  end
  out.start_beat = first
  return out
end

-- In the notation view ---------------------------------------------------------------------------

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

--- What `meta` holds besides the look of the pages, which no layout reads:
--- the style, and the texts of the first page.
local function without_look(meta)
  local out = util.merge(meta or {}, {})
  for _, field in ipairs(texts.fields) do
    out[field.name] = nil
  end
  if out.notation then
    local mine = util.merge(out.notation, {})
    mine.style = nil
    if mine.part then
      local part = util.merge(mine.part, {})
      part.style = nil
      mine.part = next(part) and part or nil
    end
    out.notation = next(mine) and mine or nil
  end
  return out
end

--- What the view shows instead of its clip: `view.parts` is `{ kind =
--- "score" | "part", part, condensed }`. Made again when a clip, a part
--- or the song changes, with the one before it, which a preview taken back
--- and an undo show again.
function P.view_layout(v)
  local shown = v.parts
  -- A score that follows the scope shows the parts of the scope of the window.
  local parts = shown.parts
  local scope = shown.scope and rawget(paw, "scope")
  if scope and scope.limits_parts() then parts = scope.parts() end
  local p = api.project_get()
  local stamp = {
    shown.kind,
    tostring(shown.part),
    tostring(shown.condensed),
    tostring(paw.opt.notation_grid),
    tostring(paw.opt.score_bars),
    table.concat(parts or {}, ","),
    tostring(shown.from),
    tostring(shown.to),
  }
  -- The view asks for its layout many times a key: while nothing was
  -- edited or undone since, it is the one made last.
  local quick = table.concat(stamp, ":") .. ":" .. tostring(p.edits) .. ":" .. tostring(api.undo_current())
  if v.score_cache and v.score_cache.quick == quick then return v.score_cache.layout end
  local finish = 0
  for _, t in ipairs(paw.parts()) do
    local tt = t:get()
    stamp[#stamp + 1] = tt.id .. "/" .. tostring(tt.name) .. "/" .. serial(without_look(tt.meta))
    for _, c in ipairs(t:clips()) do
      local g = c:get()
      finish = math.max(finish, g.start + g.length)
      stamp[#stamp + 1] = table.concat({ g.id, tostring(g.stamp), g.start, g.length, serial(times.kept(g)) }, "/")
    end
  end
  stamp[#stamp + 1] = serial(without_look(p.meta)) .. tostring(p.tempo) .. tostring((view.key()))
  stamp[#stamp + 1] = serial(view.bars(0, finish))
  stamp = table.concat(stamp, ":")
  local last, before = v.score_cache, v.score_cache and v.score_cache.before
  if last and last.stamp == stamp then
    last.quick = quick
    return last.layout
  end
  if before and before.stamp == stamp then
    last.before = nil
    v.score_cache = { stamp = stamp, layout = before.layout, quick = quick, before = last }
    return before.layout
  end

  local layout, err
  if shown.kind == "part" then
    layout, err = P.part_layout(shown.part)
  else
    layout, err = P.score_layout({ condensed = shown.condensed, parts = parts, from = shown.from, to = shown.to })
  end
  if not layout then
    paw.notify(err, "warn")
    v.parts = nil
    return nil
  end
  if last then last.before = nil end
  v.score_cache = { stamp = stamp, layout = layout, quick = quick, before = last }
  return layout
end

local staff_list = require("notation.staff_list")
staff_list.has_staff = function(seat)
  return seat.own.hidden or not (paw.groups and paw.groups.is_group(seat.id)) and clips_of(seat, {}) ~= nil
end
staff_list.open = function(part)
  local own = P.instruments({ parts = { part } })[1]
  if own then view:edit(own.clip) end
end

view.parts_of = P
return P
