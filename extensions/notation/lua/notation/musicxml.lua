-- MusicXML in and out of score documents (`notation.doc`): what MuseScore,
-- Dorico, Sibelius and Finale write, read into scores, and scores written
-- out so that reading them back gives the same score.
--
--   local file = musicxml.parse(text)  -- { texts, parts, skipped }, or nil and why
--   file.parts[i] = { id, name, short, transpose, program, channel, drums, score, tempos, rehearsals }
--   musicxml.read(path)                -- the same from a .musicxml, .xml or .mxl file
--   musicxml.write(parts, opts)        -- the text of a file: parts = { { name, score, fifths, program, drums } }
--
-- A part is one score: its staves (a grand staff is one part of two),
-- each staff's voices (MuseScore's 1 to 4 and 5 to 8 both become 1 to 4),
-- chords and rests with their written values (dots, tuplets from the time
-- modification), ties, grace notes, spelling, key, clef and time changes,
-- barlines, repeats and endings, rehearsal marks, tempo marks (the sound
-- tempo is the bpm), dynamics, hairpins, slurs, text, techniques, chord
-- symbols, articulations, fermatas, ornaments, arpeggios and lyrics in
-- verses with their hyphens and extenders. A pickup is the score's origin.
-- What a score cannot hold is counted in `skipped`, by element name: by
-- `notation.losses` over the whole file, and here where the reader changes
-- something.
local xml = paw.xml
local style = require("notation.style")
local texts = require("notation.texts")
local D = require("notation.doc")
local engrave = require("notation.engrave")
local model = require("notation.model")
local instruments = require("notation.instruments")
local syllables = require("notation.syllables")
local signs = require("notation.signs")
local sign_files = require("notation.sign_files")

local M = {}

M.extensions = { "musicxml", "mxl", "xml" }

local W, Q = D.W, D.Q
local floor, abs = math.floor, math.abs
local EPS = 1e-6
--- The shortest silence that is written, in ticks.
local SLACK = Q / 256

--- Whether a path names a MusicXML file, by its ending.
function M.is_file(path)
  local ext = (tostring(path):match("%.([^./]+)$") or ""):lower()
  for _, known in ipairs(M.extensions) do
    if ext == known then return true end
  end
  return false
end

local TYPES = {
  maxima = { 8, 1 },
  long = { 4, 1 },
  breve = { 2, 1 },
  whole = { 1, 1 },
  half = { 1, 2 },
  quarter = { 1, 4 },
  eighth = { 1, 8 },
  ["16th"] = { 1, 16 },
  ["32nd"] = { 1, 32 },
  ["64th"] = { 1, 64 },
  ["128th"] = { 1, 128 },
  ["256th"] = { 1, 256 },
}
local TYPE_OF = {}
for name, r in pairs(TYPES) do
  TYPE_OF[D.ticks(r)] = name
end

local STEPS = { C = 0, D = 1, E = 2, F = 3, G = 4, A = 5, B = 6 }
local LETTERS = { [0] = "C", "D", "E", "F", "G", "A", "B" }

local CLEFS = { G2 = "treble", F4 = "bass", C3 = "alto", C4 = "tenor", ["G2-1"] = "treble8", ["F4-1"] = "bass8" }
local CLEF_SIGN = {
  treble = { "G", 2 },
  bass = { "F", 4 },
  alto = { "C", 3 },
  tenor = { "C", 4 },
  treble8 = { "G", 2, -1 },
  bass8 = { "F", 4, -1 },
}

-- Keys: the root by fifths.
local ROOTS =
  { "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#", "G#", "D#", "A#", "E#", "B#" }

--- A key's name as the score keeps it ("Eb major", "D dorian").
function M.key_name(fifths, mode)
  mode = model.MODES[mode or ""] and mode or "major"
  if mode == "ionian" then
    mode = "major"
  elseif mode == "aeolian" then
    mode = "minor"
  end
  local root = ROOTS[fifths + paw.harmony.mode_fifths(mode) + 8]
  return root and (root .. " " .. mode) or nil
end

--- The elements of a note that hold its signs.
local SIGN_GROUPS = { articulations = true, ornaments = true, technical = true }

--- The sign of an element of a file under `parent`, and its values, or nil. One
--- that is only the nearest to what the file says is counted. `after` is the
--- element after it.
local function sign_of(parent, el, count, after)
  local sign, set, near = sign_files.read(parent, el, after)
  if not sign and signs.reads(el.name) then count("<" .. el.name .. ">") end
  if sign and near then
    local word = sign.words[1]
    count(
      "<"
        .. el.name
        .. ">"
        .. (el.name == sign.xml.element and " of other kinds" or "")
        .. " (written as "
        .. (word:match("^[aeiou]") and "an " or "a ")
        .. word
        .. ")"
    )
  end
  return sign, set
end

--- The dynamic paw writes for a `<dynamics>` child, or nil. What it does not
--- know is counted.
local function dynamic_of(el, count)
  local named = el.name == "other-dynamics" and { name = (el.text or ""), attr = {} } or el
  local sign = sign_files.read("dynamics", named)
  if not sign then count("dynamics of other kinds") end
  return sign and sign.name
end

local UNITS = { whole = "w", half = "h", quarter = "q", eighth = "e" }
-- Words that change the tempo, as the tempo popover reads them.
local CHANGES = {
  ["rit."] = "rit.",
  rit = "rit.",
  ritardando = "rit.",
  ["rall."] = "rit.",
  rall = "rit.",
  rallentando = "rit.",
  ["accel."] = "accel.",
  accel = "accel.",
  accelerando = "accel.",
  ["a tempo"] = "a tempo",
  ["tempo i"] = "a tempo",
  ["tempo primo"] = "a tempo",
}
local UNIT_XML = { w = "whole", h = "half", q = "quarter", e = "eighth" }

-- Chord symbols: MusicXML's kinds and the suffixes written for them.
local KINDS = {
  major = "",
  minor = "m",
  augmented = "aug",
  diminished = "dim",
  dominant = "7",
  ["major-seventh"] = "maj7",
  ["minor-seventh"] = "m7",
  ["diminished-seventh"] = "dim7",
  ["augmented-seventh"] = "aug7",
  ["half-diminished"] = "m7b5",
  ["major-minor"] = "m(maj7)",
  ["major-sixth"] = "6",
  ["minor-sixth"] = "m6",
  ["dominant-ninth"] = "9",
  ["major-ninth"] = "maj9",
  ["minor-ninth"] = "m9",
  ["dominant-11th"] = "11",
  ["major-11th"] = "maj11",
  ["minor-11th"] = "m11",
  ["dominant-13th"] = "13",
  ["major-13th"] = "maj13",
  ["minor-13th"] = "m13",
  ["suspended-second"] = "sus2",
  ["suspended-fourth"] = "sus4",
  power = "5",
  ["Neapolitan"] = "",
  ["Italian"] = "",
  ["French"] = "",
  ["German"] = "",
  pedal = "",
  Tristan = "",
}
local KIND_OF = {}
for kind, suffix in pairs(KINDS) do
  if not KIND_OF[suffix] or #kind < #KIND_OF[suffix] then KIND_OF[suffix] = kind end
end
KIND_OF[""] = "major"

--- The MusicXML kind closest to a chord symbol's suffix.
local function kind_of(suffix)
  if KIND_OF[suffix] then return KIND_OF[suffix] end
  local s = suffix:gsub("%(.*%)", "")
  if KIND_OF[s] then return KIND_OF[s] end
  if s:match("^m7b5") or s:match("^ø") then return "half-diminished" end
  if s:match("^dim7") or s:match("^°7") then return "diminished-seventh" end
  if s:match("^dim") or s:match("^°") then return "diminished" end
  if s:match("^aug") or s:match("^%+") then return "augmented" end
  if s:match("^maj") or s:match("^M") or s:match("^Δ") then return "major-seventh" end
  if s:match("^m") or s:match("^min") or s:match("^%-") then return "minor" end
  if s:match("^sus2") then return "suspended-second" end
  if s:match("^sus") then return "suspended-fourth" end
  if s:match("^13") then return "dominant-13th" end
  if s:match("^11") then return "dominant-11th" end
  if s:match("^9") then return "dominant-ninth" end
  if s:match("^7") then return "dominant" end
  if s:match("^6") then return "major-sixth" end
  return "major"
end

local function gcd(a, b)
  a, b = abs(a), abs(b)
  while b ~= 0 do
    a, b = b, a % b
  end
  return a
end

-- Reading ------------------------------------------------------------------------------------------

local function int(v) return v and floor(v + 0.5) end

--- The clef a `<clef>` element names, or nil.
local function clef_of(el)
  local sign, line, oct = xml.text(el, "sign"), xml.number(el, "line"), xml.number(el, "clef-octave-change")
  if sign == "G" and not line then line = 2 end
  if sign == "F" and not line then line = 4 end
  if sign == "C" and not line then line = 3 end
  local key = tostring(sign) .. tostring(line) .. ((oct and oct ~= 0) and tostring(oct) or "")
  return CLEFS[key], sign
end

--- The syllable of a `<lyric>` as paw writes it, "" when it has none, and
--- where its line is: "start", "continue", "stop" or nil.
local function read_lyric(ly)
  local text, syllabic, line = "", nil, nil
  for _, el in ipairs(ly.children) do
    if el.name == "text" then
      text = text .. (el.text or "")
    elseif el.name == "elision" then
      text = text .. "_"
    elseif el.name == "syllabic" then
      syllabic = el.text
    elseif el.name == "extend" then
      line = el.attr.type or "start"
    end
  end
  text = text:gsub("‿", "_"):gsub("^_+", ""):gsub("_+$", "")
  if text ~= "" and (syllabic == "begin" or syllabic == "middle") then text = text .. "-" end
  return text, line
end

--- A chord symbol's text from a `<harmony>` element, or nil.
local function harmony_text(h, count)
  local root = xml.child(h, "root")
  local kind = xml.child(h, "kind")
  local kind_name = kind and (kind.text or ""):match("^%s*(.-)%s*$") or "major"
  if kind_name == "none" then return "N.C." end
  if not root then
    count(xml.child(h, "function") and "<function>" or "<harmony> without a root")
    return nil
  end
  local function named(step, alter)
    local a = tonumber(alter or "") or 0
    return step .. (a > 0 and string.rep("#", a) or a < 0 and string.rep("b", -a) or "")
  end
  local text = named(xml.text(root, "root-step") or "C", xml.text(root, "root-alter"))
  if kind and kind.attr.text then
    text = text .. kind.attr.text
  else
    text = text .. (KINDS[kind_name] or "")
    if KINDS[kind_name] == nil then count("<kind>" .. kind_name) end
    for _, dg in ipairs(xml.children(h, "degree")) do
      local value, alter, typ =
        xml.text(dg, "degree-value"), tonumber(xml.text(dg, "degree-alter") or "") or 0, xml.text(dg, "degree-type")
      local acc = alter > 0 and "#" or alter < 0 and "b" or ""
      if typ == "add" then
        text = text .. "add" .. acc .. value
      elseif typ == "subtract" then
        text = text .. "no" .. value
      else
        text = text .. acc .. value
      end
    end
  end
  local bass = xml.child(h, "bass")
  if bass then text = text .. "/" .. named(xml.text(bass, "bass-step") or "C", xml.text(bass, "bass-alter")) end
  return text
end

--- The interval from a part's written notes to its sounding ones, or nil.
local function transpose_of(el)
  local c, d, o =
    xml.number(el, "chromatic") or 0, xml.number(el, "diatonic") or 0, xml.number(el, "octave-change") or 0
  return (c ~= 0 or d ~= 0 or o ~= 0) and { chromatic = c + 12 * o, diatonic = d + 7 * o } or nil
end

--- Take a part's transposition, which its keys and notes are read at: it
--- comes after the key in a file. What the part is written at is its first
--- one.
local function read_transpose(attributes, st, count)
  for _, el in ipairs(xml.children(attributes, "transpose")) do
    if (el.attr.number or "1") ~= "1" then
      count("transpositions of one staff")
    else
      local before = st.transpose
      st.transpose = transpose_of(el)
      if not st.transpose_read then
        st.transpose_read, st.written_at = true, st.transpose
      elseif
        (before and before.chromatic) ~= (st.transpose and st.transpose.chromatic)
        or (before and before.diatonic) ~= (st.transpose and st.transpose.diatonic)
      then
        count("changes of a part's transposition (written at its first)")
      end
    end
  end
end

--- The pitch of an `<unpitched>` note: the MIDI note of its instrument, by
--- the number the file gives, by its name, or by its place on the staff.
local function drum_pitch(note, st, count)
  local instrument = xml.child(note, "instrument")
  local place = xml.child(note, "unpitched")
  local step, octave = STEPS[xml.text(place, "display-step") or "E"] or 2, int(xml.number(place, "display-octave") or 4)
  local head = xml.text(note, "notehead")
  local key = instrument and st.unpitched[instrument.attr.id or ""]
    or st.drum
    or instruments.drum_at(step, octave, head == "x" and head or nil)
  if not key then
    count("unpitched notes of no known drum (kept where they stand)")
    return { step = step, alter = 0, octave = octave }
  end
  local sp = model.spell(key, 0)
  return { step = sp.letter, alter = sp.alter, octave = sp.octave }
end

--- The value of a note that lasts `len` ticks in a file whose division has
--- `tick` ticks: `dur`, `dots` and the ticks of what is written, or nil when no
--- value fits. A file counts in whole divisions, so the length of a value that
--- is not a whole number of them, as in most tuplets, is up to a division away
--- from it. The note's own type is taken where it fits, else the nearest value.
local function fitting(n, len, tick)
  local function away(dur, dots)
    local written = D.length({ dur = dur, dots = dots, tuplet = n.tm })
    local off = abs(written - len)
    local rounded = off < tick and abs(written / tick - floor(written / tick + 0.5)) > 1e-3
    if off <= SLACK or rounded then return off, written end
  end
  if n.type then
    local _, written = away(n.type, n.dots)
    if written then return n.type, n.dots, written end
  end
  local best, least
  for _, dur in pairs(TYPES) do
    for dots = 0, 2 do
      local off, written = away(dur, dots)
      if off and off <= written / 8 and (not least or off < least) then
        best, least = { dur, dots, written }, off
      end
    end
  end
  if best then return best[1], best[2], best[3] end
end

--- Say what a note is written as, `dur` and `dots`, and how long that is.
--- `n.misfit` tells what the file said that is not kept.
local function settle(n, tick)
  local dur, dots, written = fitting(n, n.len, tick)
  if not dur then
    n.dur, n.dots, n.misfit =
      D.ratio(int(n.len * (n.tm and n.tm.actual / n.tm.normal or 1))), 0, "values no single note shows"
    return
  end
  if n.type and not n.pair and (D.ticks(n.type) ~= D.ticks(dur) or n.dots ~= dots) then
    n.misfit = "notes whose type and duration differ (the duration kept)"
  end
  n.dur, n.dots, n.len = dur, dots, written
end

--- How finely a beat is divided to have a place on it.
local function fineness(at)
  local a, b = int(at), Q
  while b ~= 0 do
    a, b = b, a % b
  end
  return Q / a
end

--- Where a measure is read at: `raw` in the file's own count, whose rounding
--- adds up from note to note, and `at` as the written values give it.
local Cursor = {}
Cursor.__index = Cursor

function Cursor.new() return setmetatable({ raw = 0, at = 0, known = { [0] = 0 } }, Cursor) end

--- Go past a note that the file counts as `raw` ticks and that is written
--- as `written`.
function Cursor:pass(raw, written)
  self.raw, self.at = self.raw + raw, self.at + written
  self.known[int(self.raw)] = self.known[int(self.raw)] or self.at
end

--- Move by `raw` ticks, as `<backup>` and `<forward>` do: to where a note
--- began or ended at that count, else to the plainer place of the count and of
--- the same way from the written place. The start of the bar is always plain.
function Cursor:move(raw)
  local to, way = math.max(0, self.raw + raw), math.max(0, self.at + raw)
  self.raw = to
  self.at = way > 0 and self.known[int(to)] or (fineness(to) < fineness(way) and to or way)
end

--- Read what value a `<note>` says it has: `type`, `dots` and `tm`, its
--- place in a tuplet.
local function read_value(k, n, count)
  n.type = TYPES[xml.text(k, "type") or ""]
  if xml.child(k, "type") and not n.type then count("<type>" .. tostring(xml.text(k, "type"))) end
  n.dots = #xml.children(k, "dot")
  local tm = xml.child(k, "time-modification")
  if tm then
    n.tm = {
      actual = int(xml.number(tm, "actual-notes") or 1),
      normal = int(xml.number(tm, "normal-notes") or 1),
      normal_type = TYPES[xml.text(tm, "normal-type") or ""],
      normal_dots = #xml.children(tm, "normal-dot"),
    }
    if n.tm.actual == n.tm.normal then n.tm = nil end
  end
end

--- One `<measure>` read: its notes, directions, chord symbols, barlines and
--- attributes, at places in ticks from its start. `st` is what holds from
--- the measures before (divisions, staves, transposition, instruments).
local function read_measure(el, st, count)
  local rec = {
    notes = {},
    dirs = {},
    harmonies = {},
    barlines = {},
    clefs = {},
    implicit = el.attr.implicit == "yes",
    number = el.attr.number,
  }
  local cursor, reach = Cursor.new(), 0
  local last
  local crossing
  local function ticks(d) return (d or 0) * Q / st.divisions end
  for _, k in ipairs(el.children) do
    local name = k.name
    if name == "attributes" then
      read_transpose(k, st, count)
      for _, a in ipairs(k.children) do
        local an = a.name
        if an == "divisions" then
          st.divisions = math.max(1, tonumber(a.text or "") or 1)
        elseif an == "key" and (a.attr.number or "1") == "1" then
          if xml.child(a, "fifths") then
            local fifths = int(xml.number(a, "fifths") or 0)
            -- A transposing part's written key, at concert pitch.
            if st.transpose then fifths = fifths + 7 * st.transpose.chromatic - 12 * st.transpose.diatonic end
            while fifths > 7 do
              fifths = fifths - 12
            end
            while fifths < -7 do
              fifths = fifths + 12
            end
            local mode = xml.text(a, "mode")
            local key = { fifths = fifths, mode = model.MODES[mode or ""] and mode or "major" }
            if cursor.at < EPS then
              rec.key = key
            else
              rec.next_key = { key = key, t = cursor.at }
            end
          else
            count("<key> without fifths")
          end
        elseif an == "time" then
          if xml.child(a, "senza-misura") then
            count("<senza-misura>")
          else
            local beats, kinds = xml.children(a, "beats"), xml.children(a, "beat-type")
            if #beats > 1 then count("<time> of several signatures") end
            local top, den = (beats[1] and beats[1].text or "4"), tonumber(kinds[1] and kinds[1].text or "4") or 4
            local groups, num = {}, 0
            for g in top:gmatch("%d+") do
              groups[#groups + 1] = tonumber(g)
              num = num + tonumber(g)
            end
            if num > 0 then
              local time = {
                num = num,
                den = den,
                groups = #groups > 1 and groups or nil,
                symbol = (a.attr.symbol == "common" or a.attr.symbol == "cut") and a.attr.symbol or nil,
              }
              if cursor.at < EPS then
                rec.time = time
              else
                rec.next_time = { time = time, t = cursor.at }
              end
            end
          end
        elseif an == "measure-style" then
          local sign = xml.child(a, "measure-repeat")
          if sign then st.repeats = sign.attr.type == "start" and (tonumber(sign.text or "") or 1) or nil end
        elseif an == "staves" then
          st.staves = math.max(st.staves, tonumber(a.text or "") or 1)
        elseif an == "clef" then
          local staff = tonumber(a.attr.number or "1") or 1
          local clef, sign = clef_of(a)
          if sign == "TAB" then
            st.tab[staff] = true
          elseif sign == "percussion" then
            if not st.percussion then count("percussion staves (written in the treble clef)") end
            st.percussion = true
            rec.clefs[#rec.clefs + 1] = { staff = staff, clef = "treble", t = cursor.at }
          elseif clef then
            rec.clefs[#rec.clefs + 1] = { staff = staff, clef = clef, t = cursor.at }
          else
            count("clefs of other kinds")
          end
        end
      end
    elseif name == "note" then
      local n =
        { staff = tonumber(xml.text(k, "staff") or "1") or 1, voice = xml.text(k, "voice") or "1", order = #rec.notes }
      read_value(k, n, count)
      if xml.child(k, "cue") then
        count("cue notes")
        if not xml.child(k, "chord") and not xml.child(k, "grace") then
          local raw = ticks(xml.number(k, "duration"))
          n.len = raw
          settle(n, ticks(1))
          cursor:pass(raw, n.len)
          reach = math.max(reach, cursor.at)
        end
      else
        local grace = xml.child(k, "grace")
        local chord = xml.child(k, "chord") ~= nil
        local dur = ticks(tonumber(xml.text(k, "duration") or "") or 0)
        if grace then
          n.grace = grace.attr.slash == "yes" and "acciaccatura" or "appoggiatura"
          dur = 0
        end
        if chord and last then
          n.start, n.chord, n.len = last.start, true, last.len
        else
          n.start, n.len = cursor.at, dur
        end
        local rest = xml.child(k, "rest")
        if rest then
          n.rest, n.measure_rest = true, rest.attr.measure == "yes"
        else
          local p, un = xml.child(k, "pitch"), xml.child(k, "unpitched")
          if p then
            local step, alter, octave =
              STEPS[xml.text(p, "step") or "C"] or 0,
              tonumber(xml.text(p, "alter") or "") or 0,
              int(xml.number(p, "octave") or 4)
            if alter ~= floor(alter) then
              count("microtonal alterations (rounded)")
              alter = int(alter)
            end
            n.pitch = { step = step, alter = alter, octave = octave }
            local tp = st.transpose
            if tp then
              local written = D.pitch(n.pitch)
              local diatonic = D.diatonic(n.pitch) + tp.diatonic
              local s = diatonic % 7
              local o = floor(diatonic / 7) - 1
              n.pitch =
                { step = s, alter = written + tp.chromatic - D.pitch({ step = s, alter = 0, octave = o }), octave = o }
            end
          elseif un then
            n.pitch = drum_pitch(k, st, count)
          else
            n.rest = true
          end
        end
        if n.pitch then
          if crossing and crossing.voice == n.voice and crossing.staff ~= n.staff and not rec.crosses then
            rec.crosses = true
            count("bars with a voice over two staves (a voice on each)")
          end
          crossing = n
        end
        local tied_on = false
        for _, t in ipairs(xml.children(k, "tie")) do
          if t.attr.type == "start" then n.tie = true end
          if t.attr.type == "stop" then tied_on = true end
        end
        local beam = xml.child(k, "beam")
        for _, b in ipairs(xml.children(k, "beam")) do
          if (b.attr.number or "1") == "1" then beam = b end
        end
        n.beam = beam and (beam.text or ""):match("^%s*(.-)%s*$") or nil
        st.beams = st.beams or beam ~= nil
        local nots = xml.children(k, "notations")
        n.slurs, n.dyns, n.starts, n.stops = {}, {}, {}, {}
        local head = xml.child(k, "notehead")
        local own_head = head and sign_files.read("note", head)
        if own_head then signs.keep(n, own_head, {}) end
        for _, no in ipairs(nots) do
          for _, x in ipairs(no.children) do
            local xn = x.name
            if xn == "tied" then
              if x.attr.type == "start" then n.tie = true end
            elseif xn == "slur" then
              n.slurs[#n.slurs + 1] = { type = x.attr.type, number = x.attr.number or "1" }
            elseif xn == "tuplet" then
              if x.attr.type == "start" then n.tuplet_starts = (n.tuplet_starts or 0) + 1 end
              if x.attr.type == "stop" then n.tuplet_stops = (n.tuplet_stops or 0) + 1 end
            elseif SIGN_GROUPS[xn] then
              local wave, second
              for j, a in ipairs(x.children) do
                if a == second then
                  second = nil
                elseif
                  xn == "ornaments"
                  and a.name == "tremolo"
                  and (a.attr.type == "start" or a.attr.type == "stop")
                then
                  n.pair = true
                elseif a.attr.type == "stop" then
                  n.stops[#n.stops + 1] = { element = a.name, number = a.attr.number or "1" }
                elseif a.attr.type ~= "continue" then
                  local after = x.children[j + 1]
                  local sign, set = sign_of(xn, a, count, after)
                  if sign and after and after.name == sign.xml.second then second = after end
                  if sign and sign.form == "span" then
                    wave = { element = a.name, number = a.attr.number or "1", sign = sign, set = set }
                    n.starts[#n.starts + 1] = wave
                  elseif sign then
                    signs.keep(n, sign, set)
                  end
                end
              end
              -- The sign that a line has at its start is of the line.
              local with = wave and wave.sign.xml.with
              local own = with and sign_files.read(xn, { name = with, attr = {} })
              if own and n.art then
                local kept = n.art[own.name]
                if type(kept) == "table" then wave.set.second = kept.second end
                n.art[own.name] = nil
              end
            elseif xn == "dynamics" then
              for _, d in ipairs(x.children) do
                n.dyns[#n.dyns + 1] = dynamic_of(d, count)
              end
            elseif x.attr.type == "stop" then
              n.stops[#n.stops + 1] = { element = xn, number = x.attr.number or "1" }
            else
              local sign, set = sign_of("notations", x, count)
              if sign and sign.form == "span" then
                n.starts[#n.starts + 1] = { element = xn, number = x.attr.number or "1", sign = sign, set = set }
              elseif sign then
                signs.keep(n, sign, set)
              end
            end
          end
        end
        if n.pair then n.tm = nil end
        n.lyrics = {}
        for _, ly in ipairs(xml.children(k, "lyric")) do
          local number = ly.attr.number or ly.attr.name or "1"
          local verse = st.verses[number]
          if not verse then
            verse = tonumber(number) and floor(tonumber(number)) or nil
            if not verse or verse < 1 then
              st.verse_count = st.verse_count + 1
              verse = st.verse_count
            end
            st.verses[number] = verse
            st.verse_count = math.max(st.verse_count, verse)
          end
          local text, line = read_lyric(ly)
          if text ~= "" and tied_on then
            count("syllables on tied notes")
          else
            n.lyrics[#n.lyrics + 1] = { verse = verse, text = text, line = line }
          end
        end
        if not chord and not n.grace then
          if not n.measure_rest then settle(n, ticks(1)) end
          cursor:pass(dur, n.len)
        end
        rec.notes[#rec.notes + 1] = n
        last = n
        reach = math.max(reach, cursor.at, n.start + n.len)
      end
    elseif name == "backup" then
      crossing = nil
      cursor:move(-ticks(xml.number(k, "duration")))
    elseif name == "forward" then
      cursor:move(ticks(xml.number(k, "duration")))
      reach = math.max(reach, cursor.at)
    elseif name == "direction" then
      local t = cursor.at + ticks(xml.number(k, "offset") or 0)
      local dir =
        { t = t, words = {}, dyns = {}, starts = {}, stops = {}, staff = tonumber(xml.text(k, "staff") or "1") or 1 }
      for _, dt in ipairs(xml.children(k, "direction-type")) do
        for _, x in ipairs(dt.children) do
          local xn = x.name
          if xn == "words" then
            local w = (x.text or ""):match("^%s*(.-)%s*$")
            if w ~= "" then dir.words[#dir.words + 1] = w end
          elseif xn == "dynamics" then
            for _, d in ipairs(x.children) do
              dir.dyns[#dir.dyns + 1] = dynamic_of(d, count)
            end
          elseif xn == "wedge" then
            dir.wedges = dir.wedges or {}
            dir.wedges[#dir.wedges + 1] =
              { type = x.attr.type, number = x.attr.number or "1", niente = x.attr.niente == "yes" }
          elseif signs.reads(xn) and xn ~= "metronome" and xn ~= "rehearsal" then
            local change = x.attr.type == "change"
            if x.attr.type == "stop" or change then
              dir.stops[#dir.stops + 1] = { element = xn, number = x.attr.number or "1", again = change }
            elseif x.attr.type ~= "continue" and x.attr.type ~= "resume" then
              local sign, set = sign_of("direction", x, count)
              if sign and sign.form == "span" then
                dir.starts[#dir.starts + 1] = { element = xn, number = x.attr.number or "1", sign = sign, set = set }
              end
            end
          elseif xn == "metronome" then
            local unit = xml.text(x, "beat-unit")
            if xml.child(x, "per-minute") and #xml.children(x, "beat-unit") == 1 then
              dir.unit = UNITS[unit or ""] and (UNITS[unit] .. (xml.child(x, "beat-unit-dot") and "." or "")) or nil
              dir.per = tonumber((xml.text(x, "per-minute") or ""):match("[%d%.]+") or "")
              dir.unit_beats = TYPES[unit or ""]
                  and D.ticks(TYPES[unit]) / Q * (xml.child(x, "beat-unit-dot") and 1.5 or 1)
                or 1
            end
          elseif xn == "rehearsal" then
            if rec.rehearsal then
              count("second rehearsal marks of a bar")
            elseif t > EPS then
              count("rehearsal marks inside a bar (written at its start)")
            end
            rec.rehearsal = rec.rehearsal or (x.text or ""):match("^%s*(.-)%s*$")
          end
        end
      end
      local sound = xml.child(k, "sound")
      dir.tempo = sound and tonumber(sound.attr.tempo or "")
      if dir.staff > 1 and (dir.words[1] or dir.dyns[1] or dir.wedges and dir.wedges[1].type ~= "stop") then
        count("marks of a second staff (written for the whole part)")
      end
      rec.dirs[#rec.dirs + 1] = dir
    elseif name == "harmony" then
      local text = harmony_text(k, count)
      if text then
        rec.harmonies[#rec.harmonies + 1] = { t = cursor.at + ticks(xml.number(k, "offset") or 0), value = text }
      end
    elseif name == "barline" and k.attr.location ~= "middle" then
      rec.barlines[#rec.barlines + 1] = k
    elseif name == "sound" then
      if tonumber(k.attr.tempo or "") then
        rec.dirs[#rec.dirs + 1] = {
          t = cursor.at,
          words = {},
          dyns = {},
          starts = {},
          stops = {},
          tempo = tonumber(k.attr.tempo),
          silent = true,
        }
      end
    elseif name == "print" then
      if k.attr["new-system"] == "yes" or k.attr["new-page"] == "yes" then rec.new_system = true end
    end
  end
  if rec.next_key and rec.next_key.t < reach - SLACK then count("key changes inside a bar (moved to the next)") end
  if rec.next_time and rec.next_time.t < reach - SLACK then
    count("time signatures inside a bar (moved to the next)")
  end
  rec.length, rec.repeats = reach, st.repeats
  return rec
end

--- How a part's voices on each staff are numbered in the score: MuseScore's
--- 5 to 8 on a second staff are 1 to 4 there, as are Finale's 1 to 4 on
--- every staff; any other numbering is taken in order.
local function voice_maps(recs, count)
  local seen = {}
  for _, rec in ipairs(recs) do
    for _, n in ipairs(rec.notes) do
      seen[n.staff] = seen[n.staff] or {}
      seen[n.staff][n.voice] = true
    end
  end
  local maps = {}
  for staff, set in pairs(seen) do
    local list = {}
    for v in pairs(set) do
      list[#list + 1] = v
    end
    table.sort(list, function(a, b)
      local x, y = tonumber(a), tonumber(b)
      if x and y then return x < y end
      return tostring(a) < tostring(b)
    end)
    local map, used, plain = {}, {}, true
    for _, v in ipairs(list) do
      local n = tonumber(v)
      local local_v = n and ((floor(n) - 1) % 4) + 1
      if not local_v or used[local_v] then plain = false end
      if local_v then used[local_v] = true end
      map[v] = local_v
    end
    if not plain or not used[1] then
      map = {}
      for i, v in ipairs(list) do
        if i <= 4 then
          map[v] = i
        else
          count("voices past the fourth on a staff")
        end
      end
    end
    maps[staff] = map
  end
  return maps
end

--- The written value of a note: `dur`, `dots`, with what is not kept of it
--- counted.
local function value_of(n, count)
  if n.grace then
    if n.type and (D.ticks(n.type) ~= D.ticks({ 1, 8 }) or n.dots > 0) then
      count("grace notes of other values (written as eighths)")
    end
    return { 1, 8 }, 0
  end
  if n.misfit then count(n.misfit) end
  return n.dur, n.dots
end

--- The written values, longest first, that `parts` equal parts of `unit`
--- ticks take: one, or several tied.
local function values_of(parts, unit)
  local out = {}
  while parts > 0 do
    local best
    for ticks, name in pairs(TYPE_OF) do
      for dots = 0, 1 do
        local n = ticks * (1 + dots / 2) / unit
        if n == floor(n) and n <= parts and (not best or n > best.n) then
          best = { n = n, dur = TYPES[name], dots = dots }
        end
      end
    end
    if not best then return nil end
    out[#out + 1] = best
    parts = parts - best.n
  end
  return out
end

--- The equal parts of a stretch that each of the places in it (0 to 1)
--- falls on, or nil when no tuplet of up to 64 has them all.
local function parts_of(places)
  for n = 2, 64 do
    local all = true
    for _, x in ipairs(places) do
      all = all and abs(x * n - floor(x * n + 0.5)) < 0.01
    end
    if all then return n end
  end
end

--- Write the events `first` to `last` of a voice, which tuplets inside a
--- tuplet hold, as one tuplet of equal parts: each keeps its place and its
--- length. Returns false when no such tuplet has them all.
local function one_tuplet(sc, evs, first, last)
  local a = evs[first].start
  local span = evs[last].start + evs[last].srcs[1].len - a
  local places = {}
  for i = first, last do
    places[#places + 1] = (evs[i].start - a) / span
  end
  local actual = parts_of(places)
  local normal, unit
  for k = (actual or 1) - 1, 1, -1 do
    unit = floor(span / k + 0.5)
    if TYPE_OF[unit] and abs(unit - span / k) <= SLACK then
      normal = k
      break
    end
  end
  if not normal then return false end
  local tuplet = { id = D.id(sc, "t"), actual = actual, normal = normal }
  local out = {}
  for i = first, last do
    local it = evs[i]
    local values = it.grace and {} or values_of(floor(it.srcs[1].len / span * actual + 0.5), unit)
    if not values then return false end
    for k, value in ipairs(values) do
      local piece = it
      if k > 1 then
        local ev = { id = D.id(sc, "e"), kind = it.ev.kind }
        if it.ev.notes then
          ev.notes = {}
          for j, n in ipairs(it.ev.notes) do
            ev.notes[j] = { id = D.id(sc, "n"), step = n.step, alter = n.alter, octave = n.octave, tie = n.tie }
          end
        end
        piece =
          { ev = ev, start = it.start, rest = it.rest, srcs = { { staff = it.srcs[1].staff, beam = "continue" } } }
      end
      piece.value, piece.last = value, k == #values
      out[#out + 1] = piece
    end
    if it.grace then out[#out + 1] = it end
  end
  local at = a
  for _, it in ipairs(out) do
    if it.value then
      it.ev.dur, it.ev.dots, it.ev.tuplet, it.start = it.value.dur, it.value.dots, tuplet, at
      at = at + it.value.n * span / actual
      for _, n in ipairs(not it.last and it.ev.notes or {}) do
        n.tie = true
      end
    end
  end
  for _ = first, last do
    table.remove(evs, first)
  end
  for i, it in ipairs(out) do
    table.insert(evs, first + i - 1, it)
  end
  return true
end

--- Build the voices of one measure of the score from its notes.
local function build_voices(sc, m, rec, staves, maps, len, meter, out)
  local groups = {}
  local by_key = {}
  for _, n in ipairs(rec.notes) do
    local staff = staves[n.staff]
    local v = maps[n.staff] and maps[n.staff][n.voice]
    if staff and v and not out.tab[n.staff] then
      local key = staff .. ":" .. v
      local g = by_key[key]
      if not g then
        g = { staff = staff, voice = v, notes = {} }
        by_key[key] = g
        groups[#groups + 1] = g
      end
      g.notes[#g.notes + 1] = n
    end
  end
  table.sort(groups, function(a, b)
    if a.staff ~= b.staff then return a.staff < b.staff end
    return a.voice < b.voice
  end)
  for _, g in ipairs(groups) do
    -- Events in time, a chord's notes joined, grace notes before their note.
    table.sort(g.notes, function(a, b)
      if abs(a.start - b.start) > EPS then return a.start < b.start end
      if (a.grace ~= nil) ~= (b.grace ~= nil) then return a.grace ~= nil end
      return a.order < b.order
    end)
    local evs = {}
    local open -- the tuplet being filled: { tp, filled, span }
    local depth, nests = 0, {}
    for _, n in ipairs(g.notes) do
      local prev = evs[#evs]
      local starts = n.tuplet_starts or 0
      if starts > 0 and depth == 0 then nests[#nests + 1] = { first = #evs + 1, nested = 0 } end
      if starts > 0 and depth + starts > 1 then nests[#nests].nested = nests[#nests].nested + depth + starts - 1 end
      depth = math.max(0, depth + starts - (n.tuplet_stops or 0))
      if
        n.chord
        and prev
        and not prev.rest
        and abs(prev.start - n.start) < EPS
        and (prev.grace ~= nil) == (n.grace ~= nil)
        and n.pitch
      then
        prev.ev.notes[#prev.ev.notes + 1] =
          { id = D.id(sc, "n"), step = n.pitch.step, alter = n.pitch.alter, octave = n.pitch.octave, tie = n.tie }
        prev.srcs[#prev.srcs + 1] = n
      elseif
        n.measure_rest
        or (n.rest and not n.grace and not n.tm and abs(n.start) < EPS and abs(n.len - len) <= SLACK and not n.type)
      then
        -- A whole bar's rest is the voice's silence.
        open = nil
      else
        local dur, dots = value_of(n, out.count)
        local ev = { id = D.id(sc, "e"), kind = n.rest and "rest" or "chord", dur = dur, dots = dots > 0 and dots or 0 }
        if n.grace then ev.grace = n.grace end
        if n.tm and not n.grace then
          local fresh = starts > 0
            or not open
            or open.tp.actual ~= n.tm.actual
            or open.tp.normal ~= n.tm.normal
            or open.filled >= open.span - SLACK
          if fresh then
            local unit = n.tm.normal_type and D.ticks(n.tm.normal_type) * (n.tm.normal_dots > 0 and 1.5 or 1)
              or D.ticks(dur) * (dots > 0 and 1.5 or 1)
            open = {
              tp = { id = D.id(sc, "t"), actual = n.tm.actual, normal = n.tm.normal },
              filled = 0,
              span = n.tm.normal * unit,
            }
          end
          ev.tuplet = open.tp
        elseif not n.grace then
          open = nil
        end
        if n.pitch and not n.rest then
          ev.notes =
            { { id = D.id(sc, "n"), step = n.pitch.step, alter = n.pitch.alter, octave = n.pitch.octave, tie = n.tie } }
        end
        local item = { ev = ev, start = n.start, rest = n.rest, grace = n.grace, srcs = { n } }
        evs[#evs + 1] = item
        if depth == 0 and n.tuplet_stops and nests[1] then nests[#nests].last = #evs end
        if ev.tuplet then
          open.filled = open.filled + D.length(ev)
          if n.tuplet_stops then open = nil end
        end
      end
    end
    for k = #nests, 1, -1 do
      local nest = nests[k]
      if nest.nested > 0 then
        local one = nest.last and one_tuplet(sc, evs, nest.first, nest.last)
        for _ = 1, nest.nested do
          out.count(one and "nested tuplets (written as one)" or "nested tuplets (written one after the other)")
        end
      end
    end
    -- Rests where nothing is written, and what overlaps dropped.
    local list, t = {}, 0
    local any = false
    local function rests_to(b)
      for _, p in ipairs(D.values(t, b, meter, true)) do
        list[#list + 1] = { id = D.id(sc, "e"), kind = "rest", dur = p.dur, dots = p.dots }
      end
      t = b
    end
    for _, it in ipairs(evs) do
      local s = int(it.start)
      if s < t - SLACK then
        out.count("notes overlapping others in their voice")
      else
        if s > t + SLACK then rests_to(s) end
        list[#list + 1] = it.ev
        it.at = t
        t = t + D.length(it.ev)
        any = any or it.ev.kind == "chord"
        out.placed[#out.placed + 1] = it
      end
    end
    if any then
      if t < len - SLACK then rests_to(len) end
      m.voices[#m.voices + 1] = { staff = g.staff, voice = g.voice, events = list }
    end
  end
end

--- Give the bars that a file leaves empty under a measure repeat sign the
--- notes that they repeat.
local function write_out_repeats(recs)
  for i, rec in ipairs(recs) do
    local source = rec.repeats and recs[i - rec.repeats]
    local empty = true
    for _, n in ipairs(rec.notes) do
      empty = empty and n.rest
    end
    if source and empty then
      rec.notes, rec.length = {}, source.length
      for k, n in ipairs(source.notes) do
        rec.notes[k] = paw.util.merge(n, {})
      end
    end
  end
end

--- The time signature of a bar of `length` ticks, in units of `den` or finer:
--- of the first bar that holds it where none is as long.
local function meter_of_length(length, den)
  local function num(d) return math.ceil((length - SLACK) * d / W) end
  while den < 64 and abs(num(den) * W / den - length) > SLACK do
    den = den * 2
  end
  while den > 1 and num(den) > 64 do
    den = den / 2
  end
  return num(den), den
end

--- Whether another staff of a bar has the note `n` of a tablature staff.
local function on_other_staff(rec, n, tab)
  for _, other in ipairs(rec.notes) do
    if
      other.pitch
      and not tab[other.staff]
      and abs(other.start - n.start) < SLACK
      and D.pitch(other.pitch) == D.pitch(n.pitch)
    then
      return true
    end
  end
  return false
end

--- Leave out the tablature staves that say again what another staff has, and
--- make the others ordinary staves in the clef of a guitar.
local function settle_tablature(recs, st, clefs, count)
  for staff = 1, st.staves do
    local all, again = 0, 0
    for _, rec in ipairs(st.tab[staff] and recs or {}) do
      for _, n in ipairs(rec.notes) do
        if n.staff == staff and n.pitch then
          all = all + 1
          if on_other_staff(rec, n, st.tab) then again = again + 1 end
        end
      end
    end
    if st.tab[staff] and all > 0 and again * 2 < all then
      st.tab[staff], clefs[staff] = nil, clefs[staff] or "treble8"
      count("tablature staves (written as notes)")
    elseif st.tab[staff] then
      count("tablature staves (the staff above has their notes)")
      for _ = again + 1, all do
        count("notes only on a tablature staff")
      end
    end
  end
end

--- Put the notes that the file holds a syllable over in the score, as `-`:
--- those after it with none of their own, where its word goes on or its line
--- (`lines[ev][verse]`) reaches, up to a rest. Many files do not say where a
--- line stops, so the last one of a later verse ends where another verse goes
--- on alone.
local function hold_syllables(chords, verses, lines, count)
  local function goes_on_alone(i, verse)
    if verse == 1 then return false end
    for k = i, #chords do
      if syllables.at(chords[k].ev, verse) then return false end
    end
    for other = 1, verses do
      local text = syllables.at(chords[i].ev, other)
      if text and text ~= syllables.HOLD then return true end
    end
    return false
  end
  for verse = 1, verses do
    local function line_of(ev) return (lines[ev] or {})[verse] end
    local holding = false
    for i, c in ipairs(chords) do
      local text, line, after = syllables.at(c.ev, verse), line_of(c.ev), chords[i + 1]
      if text then
        holding = line == "start" or text:sub(-1) == "-"
        local held = #c.tied > 0 or (after and after.joined and not syllables.at(after.ev, verse))
        if line == "start" and not held then count("lines after a syllable on one note") end
      elseif line or (holding and c.joined and not goes_on_alone(i, verse)) then
        syllables.put(c.ev, verse, syllables.HOLD)
        holding = line ~= "stop"
      else
        holding = false
      end
      for _, ev in ipairs(c.tied) do
        holding = holding and line_of(ev) ~= "stop"
      end
    end
  end
end

--- Read one part's measures into a score.
local function read_part(part_el, info, count_in)
  local bar
  local function count(what, of) count_in(what, of or bar) end
  local st = {
    divisions = 1,
    staves = 1,
    tab = {},
    unpitched = info.unpitched or {},
    verses = {},
    verse_count = 0,
    drum = info.drum,
  }
  local recs = {}
  for _, mel in ipairs(xml.children(part_el, "measure")) do
    recs[#recs + 1] = read_measure(mel, st, function(what) count(what, mel.attr.number) end)
  end
  write_out_repeats(recs)
  local maps = voice_maps(recs, count)
  local sc = { version = 1, staves = {}, measures = {}, marks = {}, style = {}, next = 1 }
  -- Staves and their clefs where the part starts.
  local first_clef = {}
  for _, c in ipairs(recs[1] and recs[1].clefs or {}) do
    if c.t < EPS and not first_clef[c.staff] then first_clef[c.staff] = c.clef end
  end
  settle_tablature(recs, st, first_clef, count)
  local staves, count_staves = {}, 0
  for s = 1, st.staves do
    if not st.tab[s] then
      count_staves = count_staves + 1
      local id = "s" .. count_staves
      sc.staves[count_staves] = { id = id, clef = first_clef[s] or (s == 2 and "bass" or "treble") }
      staves[s] = id
    end
  end
  if count_staves == 0 then
    sc.staves[1] = { id = "s1", clef = "treble" }
    staves[1] = "s1"
  end
  sc.next = count_staves + 1
  for i in ipairs(recs) do
    sc.measures[i] = { id = D.id(sc, "m"), voices = {}, v = D.token() }
  end
  -- Each measure's length: its time signature's, or a pickup's (the
  -- score's origin), or one of its own for a bar shorter or longer.
  local meter, written, key_now, clefs_now = { num = 4, den = 4 }, nil, nil, {}
  for s, id in pairs(staves) do
    clefs_now[s] = first_clef[s] or (s == 2 and "bass" or "treble")
  end
  local origin = 0
  local out = { count = count, placed = {}, tab = st.tab }
  local pending_clefs = {}
  local tempos, rehearsals = {}, {}
  local wedges, slurs, lines = {}, {}, {}
  -- The lines of the staves that have a start and no end yet: octave lines,
  -- pedals, long trills, slides.
  local lines_open = {}
  local function open_line(key, start, staff, from, voice)
    lines_open[key] = { sign = start.sign, set = start.set, staff = staff, voice = voice, from = from }
  end
  --- The key of what is open under `name` on a staff, else on another staff of the
  --- part, where a line that ends on this one starts.
  local function key_of(open, staff, name)
    if open[staff .. ":" .. name] then return staff .. ":" .. name end
    for _, other in ipairs(sc.staves) do
      if open[other.id .. ":" .. name] then return other.id .. ":" .. name end
    end
  end
  local function close_line(staff, name, to_of)
    local key = key_of(lines_open, staff, name)
    if not key then return end
    local line = lines_open[key]
    lines_open[key] = nil
    sc.marks[#sc.marks + 1] = {
      id = D.id(sc, "k"),
      kind = line.sign.mark,
      value = line.sign.text or line.sign.name,
      set = signs.setting(signs.with(line.sign, line.set)),
      staff = line.staff,
      voice = line.sign.page.at == "slope" and line.voice or nil,
      to_staff = line.staff ~= staff and line.sign.page.at == "slope" and staff or nil,
      from = line.from,
      to = to_of(line),
    }
  end
  local at = 0
  for i, rec in ipairs(recs) do
    local m = sc.measures[i]
    bar = rec.number
    local before = recs[i - 1] or {}
    rec.key = rec.key or (before.next_key and before.next_key.key)
    rec.time = rec.time or (before.next_time and before.next_time.time)
    if rec.time then
      meter = rec.time
      if rec.time.symbol then m.meter_symbol = rec.time.symbol end
    end
    local nominal = meter.num * W / meter.den
    local len, num, den = nominal, meter.num, meter.den
    local shift = 0
    if rec.length > EPS and abs(rec.length - nominal) > SLACK then
      if i == 1 and rec.length < nominal then
        -- A pickup: the bar starts before the clip.
        shift = nominal - int(rec.length)
        origin = -shift
      elseif not (i == #recs and rec.length < nominal) then
        num, den = meter_of_length(rec.length, meter.den)
        len = num * W / den
        count("bars of other lengths than their time signature's, given their own")
      end
    end
    local want = { num, den, groups = (num == meter.num and den == meter.den) and meter.groups or nil }
    if
      not written
      or written[1] ~= want[1]
      or written[2] ~= want[2]
      or tostring(written.groups and table.concat(written.groups, "+"))
        ~= tostring(want.groups and table.concat(want.groups, "+"))
    then
      m.meter, m.groups = { num, den }, want.groups
      written = want
    end
    sc._frame = nil
    local mt = { num, den, groups = want.groups }
    -- Everything in the bar moves by a pickup's empty start.
    if shift > 0 then
      for _, n in ipairs(rec.notes) do
        n.start = n.start + shift
      end
      for _, d in ipairs(rec.dirs) do
        d.t = d.t + shift
      end
      for _, h in ipairs(rec.harmonies) do
        h.t = h.t + shift
      end
      for _, c in ipairs(rec.clefs) do
        c.t = c.t + shift
      end
    end
    if rec.key then
      if i == 1 or not key_now or key_now.fifths ~= rec.key.fifths or key_now.mode ~= rec.key.mode then
        m.key = { fifths = rec.key.fifths, name = M.key_name(rec.key.fifths, rec.key.mode) }
      end
      key_now = rec.key
    end
    for _, c in ipairs(pending_clefs) do
      local id = staves[c.staff]
      if id and clefs_now[c.staff] ~= c.clef then
        m.clef = m.clef or {}
        m.clef[id], clefs_now[c.staff] = c.clef, c.clef
      end
    end
    pending_clefs = {}
    for _, c in ipairs(rec.clefs) do
      if c.t >= len - SLACK and i < #recs then
        -- A clef at the end of a bar is the next one's.
        pending_clefs[#pending_clefs + 1] = c
      elseif i > 1 or c.t > shift + EPS then
        if c.t > shift + EPS then count("clef changes inside a bar (written at its start)") end
        local id = staves[c.staff]
        if id and clefs_now[c.staff] ~= c.clef then
          m.clef = m.clef or {}
          m.clef[id], clefs_now[c.staff] = c.clef, c.clef
        end
      end
    end
    -- Barlines, repeats and endings.
    for _, b in ipairs(rec.barlines) do
      local loc = b.attr.location or "right"
      local style = xml.text(b, "bar-style")
      local rep = xml.child(b, "repeat")
      local ending = xml.child(b, "ending")
      if rep and rep.attr.direction == "forward" then m.repeat_start = true end
      if rep and rep.attr.direction == "backward" then
        m.barline = ":|"
      elseif loc == "right" and style == "light-light" then
        m.barline = "||"
      elseif loc == "right" and style == "light-heavy" then
        m.barline = "|."
      elseif
        style
        and style ~= "regular"
        and not (loc == "left" and style == "heavy-light")
        and not (loc == "right" and style == "light-heavy")
      then
        count("barlines of style " .. style)
      end
      if ending then
        local number = tonumber((ending.attr.number or ""):match("%d+") or "")
        if (ending.attr.number or ""):match("%d+%D+%d") then count("endings of several numbers (the first kept)") end
        if ending.attr.type == "start" and number then
          out.volta = { from = i, number = number }
        elseif (ending.attr.type == "stop" or ending.attr.type == "discontinue") and out.volta then
          for k = out.volta.from, i do
            sc.measures[k].volta = out.volta.number
          end
          out.volta = nil
        end
      end
    end
    if rec.rehearsal and rec.rehearsal ~= "" then
      m.rehearsal = rec.rehearsal
      rehearsals[#rehearsals + 1] = { t = at, name = rec.rehearsal }
    end
    if rec.new_system and i > 1 then
      sc.layout = sc.layout or { breaks = {} }
      sc.layout.breaks[#sc.layout.breaks + 1] = { id = D.id(sc, "l"), measure = m.id, kind = "break" }
    end
    out.placed = {}
    build_voices(sc, m, rec, staves, maps, len, mt, out)
    local function ref(t) return { measure = m.id, at = D.ratio(math.max(0, math.min(len, int(t)))) } end
    for _, it in ipairs(out.placed) do
      local n0 = it.srcs[1]
      local staff = staves[n0.staff]
      local ev = it.ev
      local voice = maps[n0.staff][n0.voice] ~= 1 and maps[n0.staff][n0.voice] or nil
      local lyrics, found = {}, {}
      -- The signs of a chord are those of its notes, the digits from the lowest up.
      local srcs = { unpack(it.srcs) }
      table.sort(srcs, function(a, b) return a.pitch and b.pitch and D.pitch(a.pitch) < D.pitch(b.pitch) or false end)
      for _, n in ipairs(srcs) do
        for _, shown in ipairs(signs.of(n)) do
          signs.keep(found, shown.sign, shown)
        end
        for _, stop in ipairs(n.stops or {}) do
          close_line(staff, stop.element .. ":" .. stop.number, function(line)
            local slopes = line.sign.page.at == "slope"
            return ref(slopes and it.at or it.at + (it.len or D.length(ev)))
          end)
        end
        for _, start in ipairs(n.starts or {}) do
          open_line(staff .. ":" .. start.element .. ":" .. start.number, start, staff, ref(it.at), voice)
        end
        for _, ly in ipairs(n.lyrics or {}) do
          if ly.text ~= "" then lyrics[ly.verse] = lyrics[ly.verse] or ly.text end
          if ly.line then
            lines[ev] = lines[ev] or {}
            lines[ev][ly.verse] = ly.line
          end
        end
        for _, d in ipairs(n.dyns or {}) do
          sc.marks[#sc.marks + 1] = { id = D.id(sc, "k"), kind = "dynamic", from = ref(it.at), value = d }
        end
        for _, sl in ipairs(n.slurs or {}) do
          local key = sl.type == "stop" and key_of(slurs, staff, sl.number)
          if sl.type == "start" then
            slurs[staff .. ":" .. sl.number] = {
              staff = staff,
              voice = voice,
              from = ref(it.at),
              grace = it.grace and true or nil,
            }
          elseif key then
            sc.marks[#sc.marks + 1] = {
              id = D.id(sc, "k"),
              kind = "slur",
              staff = slurs[key].staff,
              voice = slurs[key].voice,
              to_staff = slurs[key].staff ~= staff and staff or nil,
              from = slurs[key].from,
              to = ref(it.at),
              grace = slurs[key].grace,
            }
            slurs[key] = nil
          elseif sl.type == "stop" then
            count("slurs with no start")
          end
        end
      end
      if ev.kind == "chord" then
        ev.art, ev.arpeggio = found.art, found.arpeggio
        local most = 0
        for verse in pairs(lyrics) do
          most = math.max(most, verse)
        end
        if lyrics[1] then ev.lyric = lyrics[1] end
        if most > 1 then
          ev.lyrics = {}
          for verse = 2, most do
            ev.lyrics[verse - 1] = lyrics[verse] or ""
          end
        end
        -- The beam the file gives it, for `beam_breaks`.
        if not it.grace then it.ev._xbeam = n0.beam or "none" end
      end
    end
    for _, n in ipairs(rec.notes) do
      for _, shown in ipairs(n.rest and staves[n.staff] and signs.of(n) or {}) do
        if shown.sign.rest then
          sc.marks[#sc.marks + 1] = {
            id = D.id(sc, "k"),
            kind = "sign",
            value = shown.sign.name,
            set = signs.setting(shown),
            staff = staves[n.staff],
            voice = maps[n.staff][n.voice] ~= 1 and maps[n.staff][n.voice] or nil,
            from = ref(n.start),
          }
        else
          count("signs on rests")
        end
      end
    end
    -- Directions: dynamics, hairpins, text, techniques, tempo.
    local write_cmds = require("notation.write")
    for _, d in ipairs(rec.dirs) do
      local words = table.concat(d.words, " ")
      local lower = words:lower()
      local subito = false
      for _, dy in ipairs(d.dyns) do
        subito = lower == "subito" or lower == "sub." or lower == "sub"
        sc.marks[#sc.marks + 1] =
          { id = D.id(sc, "k"), kind = "dynamic", from = ref(d.t), value = dy, subito = subito or nil }
      end
      if subito then words = "" end
      for _, w in ipairs(d.wedges or {}) do
        local key = w.number
        if w.type == "crescendo" or w.type == "diminuendo" then
          wedges[key] = { from = ref(d.t), value = w.type == "crescendo" and "cresc" or "dim", niente = w.niente }
        elseif w.type == "stop" and wedges[key] then
          local h = wedges[key]
          sc.marks[#sc.marks + 1] = {
            id = D.id(sc, "k"),
            kind = "hairpin",
            from = h.from,
            to = ref(d.t),
            value = h.value,
            niente = (h.niente or w.niente) or nil,
          }
          wedges[key] = nil
        end
      end
      local line_staff = staves[d.staff] or staves[1]
      for _, stop in ipairs(d.stops) do
        local name = stop.element .. ":" .. stop.number
        local open = lines_open[line_staff .. ":" .. name]
        close_line(line_staff, name, function() return ref(d.t) end)
        if stop.again and open then open_line(line_staff .. ":" .. name, open, line_staff, ref(d.t)) end
      end
      for _, start in ipairs(d.starts) do
        open_line(line_staff .. ":" .. start.element .. ":" .. start.number, start, line_staff, ref(d.t))
      end
      local change = CHANGES[lower]
      local first_word = words:match("^(%a+)")
      local named = first_word and write_cmds.TEMPOS[first_word:sub(1, 1):upper() .. first_word:sub(2):lower()]
      if d.silent then
        tempos[#tempos + 1] = { t = at + d.t, bpm = d.tempo }
      elseif d.per or d.tempo or change or named then
        local text = words
        if d.unit and d.per then
          text = (text ~= "" and (text .. " ") or "")
            .. d.unit
            .. "="
            .. (d.per == floor(d.per) and string.format("%d", d.per) or tostring(d.per))
        end
        local bpm = d.tempo or (d.per and d.per * (d.unit_beats or 1)) or nil
        if text == "" and bpm then text = "q=" .. string.format("%g", bpm) end
        sc.marks[#sc.marks + 1] =
          { id = D.id(sc, "k"), kind = "tempo", from = ref(d.t), value = text, bpm = bpm, change = change }
        if bpm then tempos[#tempos + 1] = { t = at + d.t, bpm = bpm } end
      elseif words ~= "" then
        local sign = signs.named(lower, signs.TECHNIQUE)
        local technique = sign and sign.text:lower() == lower
        sc.marks[#sc.marks + 1] =
          { id = D.id(sc, "k"), kind = technique and "technique" or "text", from = ref(d.t), value = words }
      end
    end
    for _, h in ipairs(rec.harmonies) do
      sc.marks[#sc.marks + 1] = { id = D.id(sc, "k"), kind = "chord", from = ref(h.t), value = h.value }
    end
    at = at + len
  end
  bar = nil
  for _ in pairs(slurs) do
    count("slurs with no end")
  end
  for _ in pairs(wedges) do
    count("hairpins with no end")
  end
  for _ in pairs(lines_open) do
    count("lines with no end")
  end
  sc.origin = D.ratio(origin)
  sc._frame = nil
  for _, s in ipairs(sc.staves) do
    for v = 1, 4 do
      D.fix_ties(sc, s.id, v, 1, #sc.measures)
      hold_syllables(syllables.chords(sc, s.id, v), st.verse_count, lines, count)
    end
  end
  sc.rev = D.token()
  return sc,
    {
      tempos = tempos,
      rehearsals = rehearsals,
      percussion = st.percussion,
      beams = st.beams,
      transpose = st.written_at,
    }
end

--- Beams as the file has them where they break what the metre would join:
--- a `beam = "break"` on each chord whose beam starts afresh in the file
--- but continues on the page.
local function beam_breaks(sc, beamed)
  local L = require("notation.layout")
  local length = (D.origin(sc) + D.frame(sc).finish) / Q
  for _ = 1, beamed and 3 or 0 do
    local changed = false
    local layout = L.layout(sc, { length = length })
    for _, m in ipairs(layout.measures) do
      for _, evs in ipairs(m.staves) do
        local prev = {}
        for _, ev in ipairs(evs) do
          if ev.kind == "note" and ev.source then
            local before = prev[ev.voice]
            local x = ev.source._xbeam
            if
              before
              and ev.beam
              and before.beam == ev.beam
              and (x == "begin" or x == "none")
              and ev.source.beam ~= "break"
            then
              ev.source.beam = "break"
              changed = true
            end
            prev[ev.voice] = ev
          elseif ev.kind == "rest" then
            prev[ev.voice] = nil
          end
        end
      end
    end
    if not changed then break end
    for _, m in ipairs(sc.measures) do
      m.v = D.token()
    end
    sc.rev = D.token()
  end
  for _, m in ipairs(sc.measures) do
    for _, entry in ipairs(m.voices) do
      for _, ev in ipairs(entry.events) do
        ev._xbeam = nil
      end
    end
  end
end

--- Count a thing of a file that is left out of what is made of it, in the bar with
--- the number `bar` when it is in one.
function M.skip(file, what, bar)
  file.skipped[what] = (file.skipped[what] or 0) + 1
  file.bars[what] = file.bars[what] or {}
  if bar then file.bars[what][bar] = true end
end

--- The most bars that a message names for one thing.
local MOST_BARS = 3

--- The bars of a sign that is not kept, for a message, or "".
local function where(what, found)
  local bars = {}
  for bar in pairs(found) do
    bars[#bars + 1] = bar
  end
  local function place(bar) return tonumber(bar) or math.huge end
  table.sort(bars, function(a, b) return place(a) < place(b) or (place(a) == place(b) and a < b) end)
  local sign = what:find("^<") or what:find("of other") or what:find("^metronomes") or what == "signs on rests"
  if not sign or #bars == 0 then return "" end
  local last = #bars > MOST_BARS and "more" or table.remove(bars)
  local named = table.concat(bars, ", ", 1, math.min(#bars, MOST_BARS))
  return named == "" and " in bar " .. last or " in bars " .. named .. " and " .. last
end

--- Read the text of a MusicXML file (partwise or timewise). Returns
--- `{ texts, parts, skipped }` (`texts` as `notation.texts` keeps them), or
--- nil and why.
function M.parse(text)
  local root, err = xml.decode(text)
  if not root then return nil, "not XML: " .. tostring(err) end
  if root.name == "score-timewise" then
    -- Measures of parts into parts of measures.
    local parts, order = {}, {}
    for _, mel in ipairs(xml.children(root, "measure")) do
      for _, p in ipairs(xml.children(mel, "part")) do
        local id = p.attr.id or "P1"
        if not parts[id] then
          parts[id] = xml.element("part", { id = id })
          order[#order + 1] = parts[id]
        end
        local measure = xml.element("measure", mel.attr)
        measure.children = p.children
        table.insert(parts[id].children, measure)
      end
    end
    local partwise = xml.element("score-partwise", root.attr)
    for _, k in ipairs(root.children) do
      if k.name ~= "measure" then table.insert(partwise.children, k) end
    end
    for _, p in ipairs(order) do
      table.insert(partwise.children, p)
    end
    root = partwise
  end
  if root.name ~= "score-partwise" then return nil, "not a MusicXML score (its root is <" .. root.name .. ">)" end
  local file = { texts = texts.from_xml(root), parts = {}, skipped = {}, bars = {} }
  local function count(what, bar) M.skip(file, what, bar) end
  local infos = {}
  for _, sp in ipairs(xml.children(xml.child(root, "part-list"), "score-part")) do
    local info = {
      id = sp.attr.id,
      name = xml.text(sp, "part-name"),
      short = xml.text(sp, "part-abbreviation"),
      unpitched = {},
    }
    if not info.name or info.name == "" then info.name = info.short end
    local inst = xml.child(sp, "score-instrument")
    if (not info.name or info.name == "") and inst then info.name = xml.text(inst, "instrument-name") end
    for _, si in ipairs(xml.children(sp, "score-instrument")) do
      if si.attr.id then info.unpitched[si.attr.id] = instruments.drum(xml.text(si, "instrument-name")) end
    end
    info.drum = instruments.drum(info.name)
    for _, mi in ipairs(xml.children(sp, "midi-instrument")) do
      info.channel = info.channel or xml.number(mi, "midi-channel")
      info.program = info.program or xml.number(mi, "midi-program")
      local key = xml.number(mi, "midi-unpitched")
      if key and mi.attr.id then info.unpitched[mi.attr.id] = int(key) - 1 end
    end
    infos[info.id or ""] = info
  end
  for i, p in ipairs(xml.children(root, "part")) do
    local info = infos[p.attr.id or ""] or { id = p.attr.id, unpitched = {} }
    local sc, extra = read_part(p, info, count)
    -- A file with no beams at all leaves them to the metre.
    beam_breaks(sc, extra.beams)
    file.parts[#file.parts + 1] = {
      id = info.id,
      name = (info.name and info.name ~= "") and info.name or ("Part " .. i),
      short = info.short ~= "" and info.short or nil,
      transpose = extra.transpose,
      score = sc,
      program = info.program and int(info.program) - 1 or nil,
      channel = info.channel and int(info.channel) or nil,
      drums = info.channel == 10 or extra.percussion or false,
      tempos = extra.tempos,
      rehearsals = extra.rehearsals,
    }
  end
  if #file.parts == 0 then return nil, "there are no parts in it" end
  require("notation.losses").count(root, count)
  return file
end

--- The text of a .musicxml, .xml or .mxl file (unzipped), or nil and why.
function M.read_text(path)
  local data, err = paw.fs.read(path)
  if not data then return nil, (tostring(err):gsub("^[^:]*: ", "")) end
  if data:sub(1, 4) ~= "PK\3\4" then return data end
  local files, why = paw.zip.read(data)
  if not files then return nil, why end
  -- The score the container names, else the first that is not the container.
  local container = files["META-INF/container.xml"]
  local root = container and xml.decode(container)
  if root then
    for _, rf in ipairs(xml.children(xml.child(root, "rootfiles"), "rootfile")) do
      local name = rf.attr["full-path"]
      if
        name
        and files[name]
        and (rf.attr["media-type"] or "application/vnd.recordare.musicxml+xml"):match("musicxml")
      then
        return files[name]
      end
    end
  end
  local names = {}
  for name in pairs(files) do
    if
      not name:match("^META%-INF/")
      and name:lower():match("%.x?m?l?$")
      and (name:lower():match("%.musicxml$") or name:lower():match("%.xml$"))
    then
      names[#names + 1] = name
    end
  end
  table.sort(names)
  if names[1] then return files[names[1]] end
  return nil, "no score in the archive"
end

--- Read a MusicXML file from disk: as `parse`, or nil and why.
function M.read(path)
  local text, why = M.read_text(path)
  if not text then return nil, why end
  return M.parse(text)
end

--- What was left out of a file, as one line, or nil.
function M.skipped_text(file)
  local list = {}
  for name, n in pairs(file.skipped) do
    local what = name
    if n == 1 then what = what:gsub("^(%a[%a%- ]-)s%f[%A]", "%1") end
    list[#list + 1] = n .. " " .. what .. where(name, file.bars[name] or {})
  end
  table.sort(list)
  return #list > 0 and table.concat(list, ", ") or nil
end

-- Writing ------------------------------------------------------------------------------------------

local esc = xml.escape

--- The type and dots MusicXML names a written value by, or nil.
local function type_of(dur) return TYPE_OF[D.ticks(dur)] end

local MOST_DIVISIONS = 10080

--- Every tick count a score's file has to say: what its divisions must divide.
--- A mark at a place that would take finer ones than `MOST_DIVISIONS` to a
--- quarter is written at the nearest division.
local function divisions_of(scores)
  local g = Q
  for _, sc in ipairs(scores) do
    local f = D.frame(sc)
    g = gcd(g, D.origin(sc))
    for i = 1, f.count do
      g = gcd(g, f.lengths[i])
    end
    D.each(sc, function(ev, _, _, _, s, e)
      g = gcd(g, e - s)
      g = gcd(g, s)
    end)
    for _, mk in ipairs(sc.marks or {}) do
      for _, key in ipairs({ "from", "to" }) do
        local r = mk[key]
        local finer = r and r.at and gcd(g, D.ticks(r.at))
        if finer and Q / finer <= MOST_DIVISIONS then g = finer end
      end
    end
  end
  if g == 0 then g = Q end
  return Q / g, g
end

--- Beam values of a measure's staff, by level: begin, continue, end, or a
--- hook for a part beam (the layout's beams).
local function beam_values(evs)
  local groups, out = {}, {}
  for _, ev in ipairs(evs) do
    if ev.beam then
      groups[ev.beam] = groups[ev.beam] or {}
      table.insert(groups[ev.beam], ev)
    end
  end
  for _, list in pairs(groups) do
    for i, ev in ipairs(list) do
      local levels = {}
      for level = 1, ev.flags or 0 do
        local prev = list[i - 1] and (list[i - 1].flags or 0) >= level
        local nxt = list[i + 1] and (list[i + 1].flags or 0) >= level
        if prev and nxt then
          levels[level] = "continue"
        elseif nxt then
          levels[level] = "begin"
        elseif prev then
          levels[level] = "end"
        else
          levels[level] = list[i + 1] and "forward hook" or "backward hook"
        end
      end
      out[ev.sid] = levels
    end
  end
  return out
end

--- A chord symbol's `<harmony>`.
local function harmony_xml(text)
  if text == "N.C." then return '<root><root-step>C</root-step></root><kind text="N.C.">none</kind>' end
  local root, acc, rest = text:match("^([A-G])([#b]*)(.*)$")
  if not root then return nil end
  local bass_step, bass_acc
  local before, b, ba = rest:match("^(.*)/([A-G])([#b]*)$")
  if before then
    rest, bass_step, bass_acc = before, b, ba
  end
  local function alter(a)
    local n = select(2, a:gsub("#", "")) - select(2, a:gsub("b", ""))
    return n ~= 0 and ("<root-alter>" .. n .. "</root-alter>") or ""
  end
  local out = "<root><root-step>"
    .. root
    .. "</root-step>"
    .. alter(acc)
    .. "</root>"
    .. '<kind text="'
    .. esc(rest)
    .. '">'
    .. kind_of(rest)
    .. "</kind>"
  if bass_step then
    out = out .. "<bass><bass-step>" .. bass_step .. "</bass-step>" .. alter(bass_acc):gsub("root", "bass") .. "</bass>"
  end
  return out
end

--- What the bars of a score have for all its parts: a barline, a repeat or
--- an ending that one part has goes into each, as every other program
--- reads them. `{ { barline, repeat_start, volta } }` by bar.
local function shared_bars(scores)
  local out = {}
  for _, sc in ipairs(scores) do
    for mi, m in ipairs(sc.measures) do
      local bar = out[mi] or {}
      out[mi] = bar
      bar.barline = bar.barline or m.barline
      bar.repeat_start = bar.repeat_start or m.repeat_start
      bar.volta = bar.volta or m.volta
    end
  end
  return out
end

--- The drums that a part's notes are, in order.
local function drums_of(sc)
  local out, seen = {}, {}
  D.each(sc, function(ev)
    for _, n in ipairs(ev.notes or {}) do
      local pitch = D.pitch(n)
      if not seen[pitch] then
        seen[pitch] = true
        out[#out + 1] = pitch
      end
    end
  end)
  table.sort(out)
  return out
end

local function drum_id(pid, pitch) return pid .. "-D" .. pitch end

--- One part's measures as MusicXML lines.
local function part_xml(w, part, pid, divisions, g, bars)
  local sc = part.score
  local f = D.frame(sc)
  local origin = D.origin(sc)
  local L = require("notation.layout")
  local layout = L.layout(sc, { length = (origin + f.finish) / Q, fifths = part.fifths or 0 })
  local write_cmds = require("notation.write")
  local nstaves = #sc.staves
  local function dv(t) return floor(t / g + 0.5) end
  -- What the layout decided: accidentals, stems, beams, by score ids.
  local shown, notes_shown = {}, {}
  for mi, lm in ipairs(layout.measures) do
    for _, evs in ipairs(lm.staves) do
      local beams = beam_values(evs)
      for _, ev in ipairs(evs) do
        if ev.sid and ev.sid ~= "" then shown[ev.sid] = { stem = ev.stem, beams = beams[ev.sid] } end
        for _, n in ipairs(ev.notes or {}) do
          notes_shown[n.id] = n
        end
        for _, gn in ipairs(ev.grace or {}) do
          notes_shown[gn.id] = gn
        end
      end
    end
  end
  -- Ties into each note, through each voice.
  local tied_in = {}
  for _, s in ipairs(sc.staves) do
    for v = 1, 4 do
      local seq = D.sequence(sc, s.id, v)
      local prev
      for _, it in ipairs(seq) do
        if it.ev.kind == "chord" and not it.ev.grace then
          if prev and prev.e == it.s then
            for _, n in ipairs(it.ev.notes) do
              for _, p in ipairs(prev.ev.notes) do
                if p.tie and D.pitch(p) == D.pitch(n) then tied_in[n.id] = true end
              end
            end
          end
          prev = it
        elseif it.ev.kind == "rest" then
          prev = nil
        end
      end
    end
  end
  -- What goes from note to note, slurs, slides and long trills: from the
  -- first chord at or after its start to the last at or before its end, on
  -- its staff, as the page draws them; numbered so that those of one kind
  -- that overlap differ. A slur of a grace note starts at the first of the
  -- grace notes before its chord.
  local chords_by_staff, leading = {}, {}
  D.each(sc, function(ev, _, staff, voice, s)
    local key = staff .. ":" .. voice
    if ev.kind == "chord" and ev.grace then
      leading[key] = leading[key] or ev
    elseif ev.kind == "chord" then
      local tied = true
      for _, n in ipairs(ev.notes) do
        tied = tied and tied_in[n.id] or false
      end
      if not tied then
        chords_by_staff[staff] = chords_by_staff[staff] or {}
        table.insert(chords_by_staff[staff], { ev = ev, s = s, voice = voice, grace = leading[key] })
      end
      leading[key] = nil
    end
  end)
  local midi = require("notation.midi")
  local spans = {}
  for _, mk in ipairs(sc.marks or {}) do
    local sign = signs.of_mark(mk)
    local a, b = midi.at_of(sc, f, mk.from), mk.to and midi.at_of(sc, f, mk.to)
    if sign and sign.xml and sign.form == "span" and sign.xml.parent ~= "direction" and a and b then
      -- A line of a staff ends before its end, a slur and a slide on it.
      if sign.page.at == "line" then b = b - 1 end
      -- It ends in the voice it starts in, when that voice has a chord there.
      local first, last
      local list = chords_by_staff[mk.staff or sc.staves[1].id] or {}
      for _, c in ipairs(list) do
        local here = c.s >= a and c.s <= b and (not mk.grace or c.grace)
        local own = first and c.s == first.s and c.voice == (mk.voice or 1)
        if here and (not first or c.s < first.s or own) then first = c end
      end
      for _, c in ipairs(mk.to_staff and chords_by_staff[mk.to_staff] or list) do
        if
          first
          and c.s >= a
          and c.s <= b
          and (not last or c.s > last.s or (c.s == last.s and c.voice == first.voice))
        then
          last = c
        end
      end
      if first and last and (first ~= last or mk.grace or sign.page.at == "line") then
        spans[#spans + 1] = {
          sign = sign,
          shown = signs.mark(mk),
          first = first,
          last = last,
          start = mk.grace and first.grace or first.ev,
        }
      end
    end
  end
  table.sort(spans, function(x, y) return x.first.s < y.first.s end)
  -- The elements by the id of their event: the ends before the starts.
  local ends, line_notes = {}, {}
  local function note_line(id, place, shown, number, stop)
    local sign = shown.sign
    local text = sign_files.xml(shown, 'number="' .. number .. '"', stop)
    if sign.xml.parent ~= "notations" then
      text = "<" .. sign.xml.parent .. ">" .. text .. "</" .. sign.xml.parent .. ">"
    end
    line_notes[id] = line_notes[id] or {}
    table.insert(line_notes[id], place or #line_notes[id] + 1, text)
  end
  for _, sl in ipairs(spans) do
    local element, number = sl.sign.xml.element, 1
    while ends[element .. number] and ends[element .. number] >= sl.first.s do
      number = number + 1
    end
    ends[element .. number] = sl.last.s
    note_line(sl.start.id, nil, sl.shown, number)
    note_line(sl.last.ev.id, sl.last ~= sl.first and 1 or nil, sl.shown, number, true)
  end
  -- Directions and chord symbols, by measure: `{ t, xml, harmony }`.
  local dirs = {}
  local function put(mi, t, text, harmony)
    dirs[mi] = dirs[mi] or {}
    table.insert(dirs[mi], { t = t, xml = text, harmony = harmony, order = #dirs[mi] })
  end
  local staff_tag = nstaves > 1 and "<staff>1</staff>" or ""
  local rest_signs = sign_files.on_rests(sc)
  --- The signs that were put on a rest, as the `<notations>` of what is there now.
  local function signs_on(key)
    return rest_signs[key] and table.concat((sign_files.notations(rest_signs[key], 1, 1))) or ""
  end
  local pin_ends = {}
  local pins = {}
  for _, mk in ipairs(sc.marks or {}) do
    if mk.kind == "hairpin" then pins[#pins + 1] = mk end
  end
  table.sort(pins, function(x, y) return (midi.at_of(sc, f, x.from) or 0) < (midi.at_of(sc, f, y.from) or 0) end)
  local pin_number = {}
  for _, mk in ipairs(pins) do
    local a, b = midi.at_of(sc, f, mk.from), midi.at_of(sc, f, mk.to)
    if a and b then
      local number = 1
      while pin_ends[number] and pin_ends[number] >= a do
        number = number + 1
      end
      pin_ends[number] = b
      pin_number[mk] = number
    end
  end
  --- The number of a line, which no other of its element has at the same time.
  local taken = {}
  local function line_number(sign, a, b)
    local key, number = sign.xml.element, 1
    taken[key] = taken[key] or {}
    while true do
      local free = true
      for _, other in ipairs(taken[key][number] or {}) do
        free = free and (b <= other[1] or a >= other[2])
      end
      if free then break end
      number = number + 1
    end
    taken[key][number] = taken[key][number] or {}
    table.insert(taken[key][number], { a, b })
    return number
  end
  for _, mk in ipairs(sc.marks or {}) do
    local mi = mk.from and f.index[mk.from.measure]
    local t = mi and D.ticks(mk.from.at or { 0, 1 })
    if mi then
      if mk.kind == "dynamic" then
        put(
          mi,
          t,
          '<direction placement="below"><direction-type>'
            .. sign_files.dynamics(mk)
            .. "</direction-type>"
            .. (mk.subito and "<direction-type><words>subito</words></direction-type>" or "")
            .. "%OFFSET%"
            .. staff_tag
            .. (midi.DYNAMICS[mk.value] and ('<sound dynamics="' .. floor(midi.DYNAMICS[mk.value] / 0.9 + 0.5) .. '"/>') or "")
            .. "</direction>"
        )
      elseif mk.kind == "hairpin" and pin_number[mk] then
        local number = pin_number[mk]
        local cresc = mk.value ~= "dim"
        put(
          mi,
          t,
          '<direction placement="below"><direction-type><wedge type="'
            .. (cresc and "crescendo" or "diminuendo")
            .. '" number="'
            .. number
            .. '"'
            .. ((mk.niente and cresc) and ' niente="yes"' or "")
            .. "/></direction-type>%OFFSET%"
            .. staff_tag
            .. "</direction>"
        )
        local mj = f.index[mk.to.measure] or mi
        put(
          mj,
          D.ticks(mk.to.at or { 0, 1 }),
          '<direction placement="below"><direction-type><wedge type="stop" number="'
            .. number
            .. '"'
            .. ((mk.niente and not cresc) and ' niente="yes"' or "")
            .. "/></direction-type>%OFFSET%"
            .. staff_tag
            .. "</direction>"
        )
      elseif mk.kind == "line" and signs.of_mark(mk).xml and signs.of_mark(mk).xml.parent == "direction" then
        local sign = signs.of_mark(mk)
        local side = sign.page.side or "above"
        local staff_of = nstaves > 1 and "<staff>" .. (D.staff_index(sc, mk.staff) or 1) .. "</staff>" or ""
        local number = 'number="' .. line_number(sign, midi.at_of(sc, f, mk.from), midi.at_of(sc, f, mk.to)) .. '"'
        for _, place in ipairs({ mk.from, mk.to }) do
          put(
            f.index[place.measure] or mi,
            D.ticks(place.at or { 0, 1 }),
            '<direction placement="'
              .. side
              .. '"><direction-type>'
              .. sign_files.xml(signs.mark(mk), number, place == mk.to)
              .. "</direction-type>%OFFSET%"
              .. staff_of
              .. "</direction>"
          )
        end
      elseif mk.kind == "text" or mk.kind == "technique" then
        put(
          mi,
          t,
          '<direction placement="above"><direction-type><words>'
            .. esc(mk.value or "")
            .. "</words></direction-type>%OFFSET%"
            .. staff_tag
            .. "</direction>"
        )
      elseif mk.kind == "tempo" then
        local tp = write_cmds.parse_tempo(tostring(mk.value or "")) or {}
        local body = ""
        if tp.change or not tp.unit then
          body = "<direction-type><words>" .. esc(mk.value or "") .. "</words></direction-type>"
        else
          if tp.words then body = "<direction-type><words>" .. esc(tp.words) .. "</words></direction-type>" end
          local unit = tp.unit:gsub("♩", "q")
          body = body
            .. "<direction-type><metronome><beat-unit>"
            .. UNIT_XML[unit:sub(1, 1)]
            .. "</beat-unit>"
            .. (unit:sub(2, 2) == "." and "<beat-unit-dot/>" or "")
            .. "<per-minute>"
            .. string.format("%g", tp.per)
            .. "</per-minute></metronome></direction-type>"
        end
        put(
          mi,
          t,
          '<direction placement="above">'
            .. body
            .. "%OFFSET%"
            .. staff_tag
            .. (mk.bpm and ('<sound tempo="' .. string.format("%g", mk.bpm) .. '"/>') or "")
            .. "</direction>"
        )
      elseif mk.kind == "chord" then
        local h = harmony_xml(tostring(mk.value or ""))
        if h then put(mi, t, "<harmony>" .. h .. "%OFFSET%" .. staff_tag .. "</harmony>", true) end
      end
    end
  end
  for mi, m in ipairs(sc.measures) do
    if m.rehearsal then
      put(
        mi,
        -1,
        '<direction placement="above"><direction-type><rehearsal>'
          .. esc(m.rehearsal)
          .. "</rehearsal></direction-type>"
          .. staff_tag
          .. "</direction>"
      )
    end
  end
  for _, list in pairs(dirs) do
    table.sort(list, function(x, y)
      if x.t ~= y.t then return x.t < y.t end
      return x.order < y.order
    end)
  end
  -- A pickup: the first bar written from where the clip starts, when what
  -- is before it there is rests.
  local cut = 0
  if origin < 0 and f.count > 0 then
    cut = -origin
    for _, entry in ipairs(sc.measures[1].voices) do
      local t = 0
      for _, ev in ipairs(entry.events) do
        if t < cut and (ev.kind ~= "rest" or ev.grace or t + D.length(ev) > cut) then cut = 0 end
        t = t + D.length(ev)
      end
    end
  end
  local breaks = {}
  for _, b in ipairs(sc.layout and sc.layout.breaks or {}) do
    if b.kind == "break" then breaks[b.measure] = true end
  end
  -- Endings: a run of bars with one number.
  local function volta_edges(mi)
    local volta = bars[mi].volta
    if not volta then return nil, nil end
    local before, after = bars[mi - 1], bars[mi + 1]
    local starts = not (before and before.volta == volta)
    local stops = not (after and after.volta == volta)
    return starts, stops
  end
  local lyric_open, sung = {}, {}
  for _, s in ipairs(sc.staves) do
    for v = 1, 4 do
      local chords = syllables.chords(sc, s.id, v)
      for verse = 1, syllables.verses(chords) do
        for i, syllable in pairs(syllables.line(chords, verse)) do
          local ev = chords[i].ev
          sung[ev] = sung[ev] or {}
          table.insert(sung[ev], { verse = verse, syllable = syllable })
        end
      end
    end
  end
  w('  <part id="' .. pid .. '">')
  for mi, m in ipairs(sc.measures) do
    local bar = bars[mi]
    local len = f.lengths[mi]
    local skip = mi == 1 and cut or 0
    local number = cut > 0 and (mi - 1) or mi
    w('    <measure number="' .. number .. '"' .. ((mi == 1 and cut > 0) and ' implicit="yes"' or "") .. ">")
    if breaks[m.id] then w('      <print new-system="yes"/>') end
    local vs, ve = volta_edges(mi)
    if bar.repeat_start or vs then
      w(
        '      <barline location="left">'
          .. (bar.repeat_start and "<bar-style>heavy-light</bar-style>" or "")
          .. (vs and ('<ending number="' .. bar.volta .. '" type="start">' .. bar.volta .. ".</ending>") or "")
          .. (bar.repeat_start and '<repeat direction="forward"/>' or "")
          .. "</barline>"
      )
    end
    local attrs = {}
    local meter = f.meters[mi]
    if mi == 1 then
      attrs[#attrs + 1] = "<divisions>" .. divisions .. "</divisions>"
      -- The score's key, else the project's; a score with neither says none.
      local k = m.key or (part.fifths and { fifths = part.fifths, name = part.key_name })
      local mode = k and k.name and k.name:match("%s(%a+)$")
      if k then
        attrs[#attrs + 1] = "<key><fifths>"
          .. k.fifths
          .. "</fifths>"
          .. (mode and ("<mode>" .. mode .. "</mode>") or "")
          .. "</key>"
      end
    elseif m.key then
      local mode = m.key.name and m.key.name:match("%s(%a+)$")
      attrs[#attrs + 1] = "<key><fifths>"
        .. m.key.fifths
        .. "</fifths>"
        .. (mode and ("<mode>" .. mode .. "</mode>") or "")
        .. "</key>"
    end
    if mi == 1 or m.meter then
      local top = meter.groups and table.concat(meter.groups, "+") or tostring(meter[1])
      attrs[#attrs + 1] = "<time"
        .. (m.meter_symbol and (' symbol="' .. m.meter_symbol .. '"') or "")
        .. "><beats>"
        .. top
        .. "</beats><beat-type>"
        .. meter[2]
        .. "</beat-type></time>"
    end
    if mi == 1 and nstaves > 1 then attrs[#attrs + 1] = "<staves>" .. nstaves .. "</staves>" end
    if mi == 1 and part.transpose then
      -- Written at an interval from how it sounds: what takes the written
      -- notes to sounding ones, an octave apart from the rest.
      local iv = part.transpose
      local octave = iv.steps >= 0 and floor(iv.steps / 7) or -floor(-iv.steps / 7)
      attrs[#attrs + 1] = "<transpose><diatonic>"
        .. -(iv.steps - 7 * octave)
        .. "</diatonic><chromatic>"
        .. -(iv.semis - 12 * octave)
        .. "</chromatic>"
        .. (octave ~= 0 and ("<octave-change>" .. -octave .. "</octave-change>") or "")
        .. "</transpose>"
    end
    for s, st in ipairs(sc.staves) do
      local clef = mi == 1 and st.clef or (m.clef and m.clef[st.id])
      local sign = clef and CLEF_SIGN[clef]
      if part.drums then
        if mi == 1 then
          attrs[#attrs + 1] = "<clef"
            .. (nstaves > 1 and (' number="' .. s .. '"') or "")
            .. "><sign>percussion</sign></clef>"
        end
      elseif sign then
        attrs[#attrs + 1] = "<clef"
          .. (nstaves > 1 and (' number="' .. s .. '"') or "")
          .. "><sign>"
          .. sign[1]
          .. "</sign><line>"
          .. sign[2]
          .. "</line>"
          .. (sign[3] and ("<clef-octave-change>" .. sign[3] .. "</clef-octave-change>") or "")
          .. "</clef>"
      end
    end
    if #attrs > 0 then w("      <attributes>" .. table.concat(attrs) .. "</attributes>") end
    -- Voices, staff by staff; the bar's directions go in its first.
    local entries = {}
    for _, e in ipairs(m.voices) do
      if #e.events > 0 and D.staff_index(sc, e.staff) then entries[#entries + 1] = e end
    end
    for s, st in ipairs(sc.staves) do
      local has1 = false
      for _, e in ipairs(entries) do
        if e.staff == st.id and e.voice == 1 then has1 = true end
      end
      if not has1 then entries[#entries + 1] = { staff = st.id, voice = 1, events = {}, empty = true } end
    end
    table.sort(entries, function(a, b)
      local x, y = D.staff_index(sc, a.staff), D.staff_index(sc, b.staff)
      if x ~= y then return x < y end
      return a.voice < b.voice
    end)
    local pos = 0
    local mdirs = dirs[mi] or {}
    local di = 1
    for ei, e in ipairs(entries) do
      local s = D.staff_index(sc, e.staff)
      if pos > 0 then w("      <backup><duration>" .. dv(pos) .. "</duration></backup>") end
      pos = 0
      local voice = tostring((s - 1) * 4 + e.voice)
      local staff = nstaves > 1 and ("<staff>" .. s .. "</staff>") or ""
      local function flush(upto, anchor)
        -- The directions up to `upto`, before the event at `anchor`.
        while ei == 1 and mdirs[di] and mdirs[di].t <= upto do
          local d = mdirs[di]
          local off = math.max(0, d.t - anchor)
          local text = d.xml:gsub("%%OFFSET%%", off > 0 and ("<offset>" .. dv(off) .. "</offset>") or "")
          w("      " .. text)
          di = di + 1
        end
      end
      if e.empty then
        flush(len, skip)
        local own = signs_on(mi .. ":" .. e.staff)
        w(
          '      <note><rest measure="yes"/><duration>'
            .. dv(len - skip)
            .. "</duration><voice>"
            .. voice
            .. "</voice>"
            .. staff
            .. (own ~= "" and "<notations>" .. own .. "</notations>" or "")
            .. "</note>"
        )
        pos = len - skip
      else
        -- Each event's start, so that what is before an event goes before it.
        local items, t = {}, 0
        for _, ev in ipairs(e.events) do
          items[#items + 1] = { ev = ev, s = t }
          t = t + D.length(ev)
        end
        for k, it in ipairs(items) do
          local ev = it.ev
          -- A pickup's leading rests are not written.
          local written = not (skip > 0 and it.s + D.length(ev) <= skip and not ev.grace)
          if written and (k == 1 or not items[k - 1].ev.grace) then
            -- The bar's directions from here to the next chord or rest go
            -- before this one (or the grace notes leading into it).
            local main, nxt = nil, nil
            for j = k, #items do
              if not items[j].ev.grace then
                if not main then
                  main = items[j]
                elseif not nxt then
                  nxt = items[j]
                end
              end
            end
            flush(nxt and nxt.s - 1 or len, it.s)
          end
          if written then
            local dur = D.length(ev)
            local typ = type_of(ev.dur)
            local tm = ""
            local tnot = {}
            if ev.tuplet and not ev.grace then
              local span, first, last = 0, nil, nil
              for j, other in ipairs(items) do
                if other.ev.tuplet and other.ev.tuplet.id == ev.tuplet.id and not other.ev.grace then
                  span = span + D.length(other.ev)
                  first, last = first or j, j
                end
              end
              local unit = span / ev.tuplet.normal
              local ntype = TYPE_OF[floor(unit + 0.5)]
              local ndot = not ntype and TYPE_OF[floor(unit / 1.5 + 0.5)]
              tm = "<time-modification><actual-notes>"
                .. ev.tuplet.actual
                .. "</actual-notes><normal-notes>"
                .. ev.tuplet.normal
                .. "</normal-notes>"
                .. (ntype and ("<normal-type>" .. ntype .. "</normal-type>") or ndot and ("<normal-type>" .. ndot .. "</normal-type><normal-dot/>") or "")
                .. "</time-modification>"
              if k == first then tnot[#tnot + 1] = '<tuplet type="start"/>' end
              if k == last then tnot[#tnot + 1] = '<tuplet type="stop"/>' end
            end
            local typetag = (typ and ("<type>" .. typ .. "</type>") or "") .. string.rep("<dot/>", ev.dots or 0)
            local look = shown[ev.id] or {}
            if ev.kind == "rest" then
              w(
                "      <note><rest/><duration>"
                  .. dv(dur)
                  .. "</duration><voice>"
                  .. voice
                  .. "</voice>"
                  .. typetag
                  .. tm
                  .. staff
                  .. ((#tnot > 0 or rest_signs[ev.id]) and ("<notations>" .. table.concat(tnot) .. signs_on(ev.id) .. "</notations>") or "")
                  .. "</note>"
              )
            else
              for i, n in ipairs(ev.notes) do
                -- The note's id goes out with it: `n41` is the clip's MIDI note 41.
                local id = type(n.id) == "string" and n.id:match("^n[%d.]+$")
                local parts = { id and ('      <note id="' .. id .. '">') or "      <note>" }
                if ev.grace then
                  parts[#parts + 1] = ev.grace == "acciaccatura" and '<grace slash="yes"/>' or "<grace/>"
                end
                if i > 1 then parts[#parts + 1] = "<chord/>" end
                local drum = part.drums and instruments.drum_place(D.pitch(n))
                if drum then
                  parts[#parts + 1] = "<unpitched><display-step>"
                    .. LETTERS[drum.step]
                    .. "</display-step><display-octave>"
                    .. drum.octave
                    .. "</display-octave></unpitched>"
                else
                  parts[#parts + 1] = "<pitch><step>"
                    .. LETTERS[n.step]
                    .. "</step>"
                    .. ((n.alter or 0) ~= 0 and ("<alter>" .. n.alter .. "</alter>") or "")
                    .. "<octave>"
                    .. n.octave
                    .. "</octave></pitch>"
                end
                if not ev.grace then parts[#parts + 1] = "<duration>" .. dv(dur) .. "</duration>" end
                if tied_in[n.id] then parts[#parts + 1] = '<tie type="stop"/>' end
                if n.tie and not ev.grace then parts[#parts + 1] = '<tie type="start"/>' end
                if drum then parts[#parts + 1] = '<instrument id="' .. drum_id(pid, D.pitch(n)) .. '"/>' end
                parts[#parts + 1] = "<voice>" .. voice .. "</voice>" .. typetag
                local ns = notes_shown[n.id]
                if ns and ns.acc and not drum then
                  local ACC =
                    { [-2] = "flat-flat", [-1] = "flat", [0] = "natural", [1] = "sharp", [2] = "double-sharp" }
                  if ACC[ns.acc] then
                    parts[#parts + 1] = "<accidental"
                      .. (ns.courtesy and ' cautionary="yes"' or "")
                      .. ">"
                      .. ACC[ns.acc]
                      .. "</accidental>"
                  end
                end
                parts[#parts + 1] = tm
                if ev.grace then
                  parts[#parts + 1] = "<stem>up</stem>"
                elseif look.stem then
                  parts[#parts + 1] = "<stem>" .. (look.stem > 0 and "up" or "down") .. "</stem>"
                end
                local own_signs, own_head = sign_files.notations(ev, i, #ev.notes)
                if i == 1 and rest_signs[ev.id] then own_signs[#own_signs + 1] = signs_on(ev.id) end
                if own_head then
                  parts[#parts + 1] = own_head
                elseif drum and drum.head then
                  parts[#parts + 1] = "<notehead>" .. drum.head .. "</notehead>"
                end
                parts[#parts + 1] = staff
                if i == 1 then
                  for level, value in ipairs(look.beams or {}) do
                    parts[#parts + 1] = '<beam number="' .. level .. '">' .. value .. "</beam>"
                  end
                end
                local nots = {}
                if tied_in[n.id] then nots[#nots + 1] = '<tied type="stop"/>' end
                if n.tie and not ev.grace then nots[#nots + 1] = '<tied type="start"/>' end
                if i == 1 then
                  for _, x in ipairs(line_notes[ev.id] or {}) do
                    nots[#nots + 1] = x
                  end
                  for _, x in ipairs(tnot) do
                    nots[#nots + 1] = x
                  end
                end
                for _, x in ipairs(own_signs) do
                  nots[#nots + 1] = x
                end
                if #nots > 0 then parts[#parts + 1] = "<notations>" .. table.concat(nots) .. "</notations>" end
                if i == 1 and not ev.grace then
                  for _, x in ipairs(sung[ev] or {}) do
                    local key = e.staff .. ":" .. e.voice .. ":" .. x.verse
                    parts[#parts + 1] = syllables.xml(x.verse, x.syllable, lyric_open[key])
                    if x.syllable.words then lyric_open[key] = x.syllable.hyphen end
                  end
                end
                parts[#parts + 1] = "</note>"
                w(table.concat(parts))
              end
            end
            if not ev.grace then pos = math.max(0, it.s + dur - skip) end
          end
        end
        flush(len, pos + skip)
      end
    end
    -- What did not find a place (a bar with no events) goes last.
    while mdirs[di] do
      local d = mdirs[di]
      w("      " .. d.xml:gsub("%%OFFSET%%", ""))
      di = di + 1
    end
    if bar.barline or ve then
      local style = bar.barline == "||" and "light-light" or "light-heavy"
      local stop = ve
          and ('<ending number="' .. bar.volta .. '" type="' .. (bar.barline == ":|" and "stop" or "discontinue") .. '"/>')
        or ""
      w(
        '      <barline location="right">'
          .. ((bar.barline and bar.barline ~= "|") and ("<bar-style>" .. style .. "</bar-style>") or "")
          .. stop
          .. (bar.barline == ":|" and '<repeat direction="backward"/>' or "")
          .. "</barline>"
      )
    end
    w("    </measure>")
  end
  w("  </part>")
end

--- Whether a score has a word under a note.
function M.has_words(score)
  for _, m in ipairs(score.measures) do
    for _, entry in ipairs(m.voices) do
      for _, ev in ipairs(entry.events) do
        if ev.lyric or ev.lyrics then return true end
      end
    end
  end
  return false
end

--- Whether part `i` of a score is a singer's: it has words, or stands beside
--- a voice.
local function sings(parts, i)
  for _, beside in ipairs({ parts[i - 1] or false, parts[i + 1] or false }) do
    if beside and instruments.is_voice(beside.name) then return true end
  end
  return M.has_words(parts[i].score)
end

--- The `<score-instrument>` and `<midi-instrument>` of a part: its MIDI
--- program (by its name when it has none), or each of its drums on channel 10.
local function instruments_xml(p, pid, channel, sings)
  local names, sounds = {}, {}
  local function add(id, name, midi_channel, sound)
    names[#names + 1] = '<score-instrument id="'
      .. id
      .. '"><instrument-name>'
      .. esc(name)
      .. "</instrument-name></score-instrument>"
    sounds[#sounds + 1] = '<midi-instrument id="'
      .. id
      .. '"><midi-channel>'
      .. midi_channel
      .. "</midi-channel>"
      .. sound
      .. "</midi-instrument>"
  end
  if p.drums then
    local kit = paw.plugins.builtin_names.drums
    for _, pitch in ipairs(drums_of(p.score)) do
      add(
        drum_id(pid, pitch),
        kit[pitch] or paw.music.name(pitch),
        10,
        "<midi-program>1</midi-program><midi-unpitched>" .. pitch + 1 .. "</midi-unpitched>"
      )
    end
  end
  if #names == 0 then
    local name = p.name or "Instrument"
    local program = p.program or instruments.program(name, sings) or 0
    add(pid .. "-I1", name, p.drums and 10 or channel, "<midi-program>" .. program + 1 .. "</midi-program>")
  end
  return table.concat(names) .. table.concat(sounds)
end

--- A MusicXML document (partwise, 4.0) of score parts: `parts` =
--- `{ { name, score, fifths (the key where the score says none), program, drums } }`
--- (a part with `drums` goes on a percussion staff),
--- and for a full score each part's `short` name, `transpose` (the
--- interval it is written at, `notation.parts`), `group` (`{ name, number, through }`
--- on a family's first part: a bracket from it) and `group_end` (that
--- number, on the family's last part);
--- `heading`: the texts of the head (`notation.texts`).
function M.write(parts, heading)
  local out = {}
  local function w(line) out[#out + 1] = line end
  w('<?xml version="1.0" encoding="UTF-8" standalone="no"?>')
  w(
    '<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">'
  )
  w('<score-partwise version="4.0">')
  local look = style.look()
  for _, line in ipairs(texts.to_xml(heading or {}, look, engrave.words_measure(look))) do
    w(line)
  end
  w("  <part-list>")
  local scores = {}
  for i, p in ipairs(parts) do
    scores[i] = p.score
    local pid = "P" .. i
    -- Channels 1 to 16 in turn, 10 kept for drums.
    local channel = (i - 1) % 15 + 1
    if channel >= 10 then channel = channel + 1 end
    if p.group then
      w(
        '    <part-group type="start" number="'
          .. p.group.number
          .. '"><group-name>'
          .. esc(p.group.name)
          .. "</group-name><group-symbol>bracket</group-symbol><group-barline>"
          .. (p.group.through and "yes" or "no")
          .. "</group-barline></part-group>"
      )
    end
    w(
      '    <score-part id="'
        .. pid
        .. '"><part-name>'
        .. esc(p.name or ("Part " .. i))
        .. "</part-name>"
        .. (p.short and ("<part-abbreviation>" .. esc(p.short) .. "</part-abbreviation>") or "")
        .. instruments_xml(p, pid, channel, sings(parts, i))
        .. "</score-part>"
    )
    if p.group_end then w('    <part-group type="stop" number="' .. p.group_end .. '"/>') end
  end
  w("  </part-list>")
  local divisions, g = divisions_of(scores)
  local bars = shared_bars(scores)
  for i, p in ipairs(parts) do
    part_xml(w, p, "P" .. i, divisions, g, bars)
  end
  w("</score-partwise>")
  return table.concat(out, "\n") .. "\n"
end

--- A compressed MusicXML file (.mxl) of a document's text.
function M.mxl(text, name)
  name = (name or "score") .. ".musicxml"
  local container = '<?xml version="1.0" encoding="UTF-8"?>\n<container><rootfiles><rootfile full-path="'
    .. esc(name)
    .. '" media-type="application/vnd.recordare.musicxml+xml"/></rootfiles></container>\n'
  return paw.zip.write({
    { name = "mimetype", data = "application/vnd.recordare.musicxml" },
    { name = "META-INF/container.xml", data = container },
    { name = name, data = text },
  })
end

return M
