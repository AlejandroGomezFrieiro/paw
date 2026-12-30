-- MusicXML files and the project: scores brought in and taken out.
--
--   :open song.musicxml            -- a new project: a part and a MIDI clip for each part
--   :import song.mxl               -- the parts on new parts below the cursor's, at the cursor
--   :import song.mxl tempo=yes     -- and its tempo marks and time signatures from there on
--   :notation.import song.xml      -- the same as :import
--   :notation.export song.musicxml -- the clip's score (`all`: every part's), `.mxl` zipped, `.ly` LilyPond
--
-- A file opens as `paw.midifile` opens a MIDI file: a project of its own
-- with no file (saving asks for a name, never writing over the score), the
-- song's tempo map from the tempo marks (each mark's `sound tempo`), its
-- time signatures from the bars, a mark at each rehearsal mark, the
-- title and composer in the project's `meta`, and the key that most parts
-- start in. A part keeps its clef, its transposition and its short name. A
-- part on channel 10 or in a percussion clef gets the drum kit; a part's
-- MIDI program goes in its clip as a program change. What could not be kept
-- is counted and said.
local api = paw.api
local util = paw.util
local view = require("notation")
local D = require("notation.doc")
local mx = require("notation.musicxml")
local instruments = require("notation.instruments")
local roster = require("notation.roster")

local F = {}

local EPS = 1e-6

local function stem(path) return ((path:match("([^/]+)$") or path):gsub("%.[^.]+$", "")) end

--- The tempo marks of every part (each tick once), in ticks from measure 1.
local function tempos_of(file)
  local seen, out = {}, {}
  for _, part in ipairs(file.parts) do
    for _, t in ipairs(part.tempos) do
      local key = math.floor(t.t + 0.5)
      if not seen[key] then
        seen[key] = true
        out[#out + 1] = t
      end
    end
  end
  table.sort(out, function(a, b) return a.t < b.t end)
  return out
end

--- The song's tempo map from the file's, from beat `at` on; the project's
--- before it.
local function put_tempo_map(file, at)
  local sc = file.parts[1].score
  local f = D.frame(sc)
  local tempos, signatures = {}, {}
  for _, t in ipairs(tempos_of(file)) do
    tempos[#tempos + 1] = { beat = at + t.t / D.Q, bpm = math.max(1, math.min(960, t.bpm)) }
  end
  for i, m in ipairs(sc.measures) do
    if i == 1 or m.meter then
      local mt = f.meters[i]
      signatures[#signatures + 1] = { beat = at + f.starts[i] / D.Q, num = mt[1], den = mt[2] }
    end
  end
  local keep_t, keep_s = {}, {}
  for _, t in ipairs(paw.tempo.points()) do
    if t.beat < at - EPS then keep_t[#keep_t + 1] = { beat = t.beat, bpm = t.bpm, ramp = t.ramp } end
  end
  for _, s in ipairs(paw.tempo.signatures()) do
    if s.beat < at - EPS then keep_s[#keep_s + 1] = { beat = s.beat, num = s.num, den = s.den } end
  end
  if not tempos[1] or tempos[1].beat > at + EPS then table.insert(tempos, 1, { beat = at, bpm = paw.tempo.at(at) }) end
  for _, t in ipairs(tempos) do
    keep_t[#keep_t + 1] = t
  end
  for _, s in ipairs(signatures) do
    keep_s[#keep_s + 1] = s
  end
  paw.tempo.set_points(keep_t, keep_s)
end

--- What a part keeps of its part of the file in `meta.notation`: its
--- instrument (`read` says it), its staves, what it is written at, and its
--- short name where it is not the one that paw gives. The file is right
--- where the instrument would be written in another way.
local function notation_of(file, xpart, read)
  local P = require("notation.parts")
  local sc = xpart.score
  local out = { clef = #sc.staves == 2 and "grand" or sc.staves[1].clef, instrument = read and read.row.id }
  if xpart.transpose then
    out.transpose = P.spec(-xpart.transpose.diatonic, -xpart.transpose.chromatic)
    if not out.transpose then mx.skip(file, "transpositions of more than two octaves (written at concert pitch)") end
  end
  if not out.transpose and read and instruments.written(read.row, read.key) then out.transpose = "off" end
  if xpart.short and xpart.short ~= P.short(xpart.name) then out.part = { short = xpart.short } end
  return out
end

--- The instrument of each part of the file: what its name says, and a voice
--- for another name with words under its notes, as that of a character.
local function instruments_of(file)
  local names = {}
  for i, xpart in ipairs(file.parts) do
    names[i] = xpart.name
  end
  local read = instruments.read_all(names)
  for i, xpart in ipairs(file.parts) do
    if not read[i] and mx.has_words(xpart.score) then read[i] = { row = instruments.get("voice") } end
  end
  return read
end

--- Keep the order that the file has its parts in, in the places that a score
--- gives them.
local function keep_order(parts)
  local new, at, moved = {}, 0, false
  for _, part in ipairs(parts) do
    new[part.id] = true
  end
  local order = roster.order()
  for i, id in ipairs(order) do
    if new[id] then
      at = at + 1
      moved = moved or parts[at].id ~= id
      order[i] = parts[at].id
    end
  end
  if moved then roster.keep_order(order) end
end

--- A part for each part of the score below `index` (nil: at the end), each with a
--- MIDI clip of what the part plays whose first bar starts at beat `at`,
--- with what its score says kept as notation data. The part keeps the
--- part's staves (its clef, or a grand staff). Returns the parts and how
--- many notes they play.
local function add_parts(file, at, index, name)
  local parts, notes, read = {}, 0, instruments_of(file)
  for i, xpart in ipairs(file.parts) do
    local sc = xpart.score
    local f = D.frame(sc)
    local origin = D.origin(sc)
    local part = paw.add_part({ name = xpart.name, index = index and index + i or nil })
    if xpart.drums then part:add_device("drums") end
    local meta = part.meta or {}
    meta.notation =
      util.merge(type(meta.notation) == "table" and meta.notation or {}, notation_of(file, xpart, read[i]))
    part.meta = meta
    local controls = xpart.program and { { start = 0, type = "program", program = xpart.program, value = 0 } } or nil
    local clip = part:add_clip({
      start = at - origin / D.Q,
      length = math.max(1, (origin + f.finish) / D.Q),
      name = #file.parts == 1 and name or xpart.name,
      controls = controls,
    })
    view.store(clip, view.score_of(clip:get()), sc)
    notes = notes + #clip:notes()
    parts[#parts + 1] = part
  end
  keep_order(parts)
  view.cache = nil
  return parts, notes
end

--- A mark in the song at each rehearsal mark (each place once).
local function add_markers(file, at)
  local seen = {}
  for _, part in ipairs(file.parts) do
    for _, r in ipairs(part.rehearsals) do
      local beat = at + r.t / D.Q
      local key = string.format("%.6f", beat)
      if not seen[key] then
        seen[key] = true
        paw.marks.add(beat, { name = r.name })
      end
    end
  end
end

--- The key that most parts of a file start in, or nil: a part with no
--- signature of its own (timpani, horns) does not give the song its key.
local function key_of(file)
  local times, best = {}, nil
  for _, part in ipairs(file.parts) do
    local first = part.score.measures[1]
    local name = first and first.key and first.key.name
    if name then
      times[name] = (times[name] or 0) + 1
      if not best or times[name] > times[best] then best = name end
    end
  end
  return best
end

local function read(path)
  local file, why = mx.read(path)
  if not file then error(why, 0) end
  return file
end

--- Open a MusicXML file as a new project with no file of its own (see
--- the top of this file). Returns { parts, notes, skipped }; errors when
--- the file cannot be read, leaving the open project alone.
function F.open(path)
  local file = read(path)
  api.project_new()
  api.project_set("name", stem(path))
  local meta = api.project_get().meta or {}
  meta.title, meta.composer = file.title, file.composer
  api.project_set("meta", meta)
  local key = key_of(file)
  if key then pcall(paw.harmony.set_key, key) end
  put_tempo_map(file, 0)
  local parts, notes = add_parts(file, 0, nil, stem(path))
  add_markers(file, 0)
  -- It opens as a project file does: nothing to undo, nothing changed yet.
  api.undo_reset()
  if parts[1] then paw.cursor.set_part(parts[1]) end
  return { parts = parts, notes = notes, skipped = mx.skipped_text(file) }
end

--- Bring a MusicXML file into the project: its parts on new paw parts below
--- the cursor's, the first bar at the cursor (or `opts.start`). The tempo
--- map is left alone unless `opts.tempo`. Returns { parts, clips, notes, skipped }.
function F.import(path, opts)
  opts = opts or {}
  local file = read(path)
  local at = opts.start or paw.cursor.beat
  if opts.tempo then put_tempo_map(file, at) end
  local parts, notes = add_parts(file, at, paw.cursor.index(), stem(path))
  add_markers(file, at)
  local clips = {}
  for _, t in ipairs(parts) do
    clips[#clips + 1] = t:clips()[1]
  end
  if parts[1] then paw.cursor.set_part(parts[1]) end
  return { parts = parts, clips = clips, notes = notes, skipped = mx.skipped_text(file) }
end

--- What a file brought in or opened came to, said.
function F.said(path, done)
  local name = path:match("([^/]+)$") or path
  local text = string.format("%s: %d notes on %d part%s", name, done.notes, #done.parts, #done.parts == 1 and "" or "s")
  if done.skipped then text = text .. "; left out: " .. done.skipped end
  return text
end

-- Taking scores out ---------------------------------------------------------------------------

--- The score of a clip: what its notes are written as. `one_staff` puts
--- the notes of a drum part, high and low, on one staff.
local function score_of_clip(clip, one_staff)
  local c = clip:get()
  if not one_staff or view.part_clef(c.part) then return view.score_of(c) end
  local opts = view.layout_opts(c)
  opts.clef = "treble"
  return require("notation.midi").derive(view.notes_of(c), view.own(c), opts)
end

--- The MIDI program a clip's controls set first, or nil.
local function program(clip)
  if (clip:get().control_count or 0) == 0 then return nil end
  for _, k in ipairs(clip:controls()) do
    if k.type == "program" then return k.program end
  end
end

--- Parts for the clips (one a part), on one timeline: a part whose first
--- bar starts later than the first part's has empty bars before it, and
--- every part as many bars as the longest. Returns the parts, and how
--- many bars could not be lined up. `for_file`: as a file has them, a drum
--- part on one percussion staff.
function F.parts(clips, for_file)
  local fifths = view.key()
  local _, stored = view.key()
  local key_name = stored and stored.root and (stored.root .. " " .. (stored.scale or "major")) or nil
  local parts, first = {}, math.huge
  for _, clip in ipairs(clips) do
    local c = clip:get()
    local drums = paw.harmony.is_drums(clip:part().id)
    local sc = D.copy(score_of_clip(clip, for_file and drums))
    local beat = c.start + D.origin(sc) / D.Q
    parts[#parts + 1] = {
      name = clip:part().name,
      score = sc,
      beat = beat,
      fifths = fifths,
      key_name = key_name,
      program = program(clip),
      drums = drums,
    }
    first = math.min(first, beat)
  end
  local most, off, last = 0, 0, first
  for _, p in ipairs(parts) do
    local sc = p.score
    local f = D.frame(sc)
    last = math.max(last, p.beat + f.finish / D.Q)
    local pads = p.beat > first + EPS and view.bars(first, p.beat - first) or {}
    local finish = pads[1] and pads[#pads].start + pads[#pads].num * 4 / pads[#pads].den or 0
    if math.abs(p.beat - first - finish) > 1e-4 then off = off + 1 end
    if #pads > 0 then
      -- The empty bars have the time signatures of the song. The first bar's
      -- own goes to where it starts to hold. A key starts where the clip says it.
      local m1, meter = sc.measures[1], f.meters[1]
      local before, head = {}, nil
      for i, bar in ipairs(pads) do
        local m = { id = D.id(sc, "m"), voices = {}, v = D.token() }
        local last = pads[i - 1]
        if not last or last.num ~= bar.num or last.den ~= bar.den then
          m.meter = { bar.num, bar.den }
          head = bar.num == meter[1] and bar.den == meter[2] and m or nil
        end
        before[i] = m
      end
      if head then
        head.groups, head.meter_symbol = meter.groups, m1.meter_symbol
        m1.meter, m1.groups, m1.meter_symbol = nil, nil, nil
      end
      sc.measures = table.move(sc.measures, 1, #sc.measures, #before + 1, before)
      sc._frame = nil
    end
    most = math.max(most, #sc.measures)
  end
  -- The empty bars after a part have the time signatures of the song too.
  local bars = last > first and view.bars(first, last - first) or {}
  for _, p in ipairs(parts) do
    local measures = p.score.measures
    local meters, count = D.frame(p.score).meters, #measures
    local meter = meters[count]
    D.ensure(p.score, most)
    for i = count + 1, most do
      local bar = bars[i]
      if bar and not (meter and meter[1] == bar.num and meter[2] == bar.den) then
        meter = { bar.num, bar.den }
        measures[i].meter = meter
      end
    end
    p.score._frame = nil
  end
  return parts, off
end

--- Write the clips, or without them every part of the score in its order, as
--- a MusicXML (or .mxl, or LilyPond) file. `opts`: `title`, `composer`.
--- Returns how many parts went in.
function F.export(path, clips, opts)
  opts = opts or {}
  local ext = (path:match("%.(%w+)$") or ""):lower()
  local parts = clips and F.parts(clips, true) or view.parts_of.file_parts(ext ~= "ly")
  local text
  if ext == "ly" then
    text = require("notation.lilypond").write(parts, opts)
  else
    text = mx.write(parts, opts)
    if ext == "mxl" then text = mx.mxl(text, stem(path)) end
  end
  local ok, err = paw.util.write_file(path, text)
  if not ok then error(err, 0) end
  return #parts
end

-- Commands ---------------------------------------------------------------------------------------

local function import_command(path, tempo)
  local ok, done = pcall(F.import, path, { tempo = tempo == true or tempo == "yes" or tempo == "on" })
  if not ok then
    return paw.notify("could not import " .. path .. ": " .. tostring(done):gsub("^[^:]*:%d+: ", ""), "error")
  end
  paw.notify("imported " .. F.said(path, done))
  return done
end

--- The path of a raw command line, and a `tempo=` at its end.
local function path_and_tempo(line)
  local path, tempo = tostring(line or ""), nil
  local rest, word = path:match("^(.-)%s+tempo=(%S+)%s*$")
  if rest then
    path, tempo = rest, word
  end
  return paw.util.expand_path(path), tempo
end

paw.command("notation.import", function(ctx)
  local path, tempo = path_and_tempo(ctx.args[1])
  if path == "" then return paw.notify("usage: notation.import <score.musicxml|.mxl> [tempo=yes]", "warn") end
  return import_command(path, tempo or ctx.args.tempo)
end, {
  raw = true,
  desc = "Bring a MusicXML score in: a part for each part of the score at the cursor, each a MIDI clip with its notation: `notation.import song.musicxml`, `song.mxl tempo=yes` (its tempo marks and time signatures too)",
  complete = "files",
})

-- MusicXML is a format of `paw.formats`: `:import song.musicxml` brings
-- its parts in at the cursor (`tempo=yes`: its tempo marks too), `:open`
-- makes a new project of it, `:export song.musicxml` writes every part of
-- the score. LilyPond is written only.
local function heading() return require("notation.page").heading(paw.project.get().name or "score") end

paw.formats.register({
  name = "musicxml",
  desc = "MusicXML scores (MuseScore, Dorico, Sibelius, Finale)",
  extensions = mx.extensions,
  import = function(path, opts)
    local tempo = opts.args.tempo
    if opts.merge then
      return "imported " .. F.said(path, F.import(path, { tempo = tempo == true or tempo == "yes" or tempo == "on" }))
    end
    return "opened " .. F.said(path, F.open(path)) .. " (`:w` asks where to save it)"
  end,
  export = function(path)
    local title, composer = heading()
    local n = F.export(path, nil, { title = title, composer = composer })
    return string.format("wrote %d part%s to %s", n, n == 1 and "" or "s", path)
  end,
})

paw.formats.register({
  name = "lilypond",
  desc = "LilyPond scores",
  extensions = { "ly" },
  export = function(path)
    local title, composer = heading()
    local n = F.export(path, nil, { title = title, composer = composer })
    return string.format("wrote %d part%s to %s", n, n == 1 and "" or "s", path)
  end,
})

view.files = F
return F
