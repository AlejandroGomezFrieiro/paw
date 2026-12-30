--- What a MusicXML file says that paw does not keep, counted by name.
---
---   losses.count(root, count)   -- count("<pedal>"), count("noteheads of other shapes"), ...
---
--- The reader (`notation.musicxml`) takes what it knows from a file. This
--- walk goes over every element of the same file and counts each one that is
--- not in the lists below, so that an element nobody thought of is said too.
--- What the reader changes as it reads (a clef moved to the start of its
--- bar, a voice past the fourth), it counts itself.
local xml = paw.xml

local M = {}

local function set(words)
  local out = {}
  for word in words:gmatch("%S+") do
    out[word] = true
  end
  return out
end

--- Elements that the reader takes, or whose loss it counts: the walk goes
--- into them.
local KEPT = set([[
  part measure note chord pitch rest duration tie instrument voice type dot staff beam grace
  time-modification notations tied slur tuplet articulations staccato staccatissimo accent
  strong-accent tenuto detached-legato ornaments trill-mark mordent inverted-mordent turn inverted-turn
  technical arpeggiate dynamics fermata lyric syllabic text elision extend backup forward
  direction direction-type offset rehearsal words wedge metronome harmony root bass kind degree function
  attributes divisions key time staves clef transpose measure-style multiple-rest measure-repeat
  staff-details barline bar-style ending repeat sound accidental notehead stem unpitched tremolo
]])

--- Elements that hold what paw decides by itself (the look of the page, the
--- place of a sign) or no notation at all (hints for a player, analysis).
local LOOK = set([[
  print level staff-type line-detail staff-tuning staff-size part-symbol instruments
  tuplet-actual tuplet-normal midi-device midi-instrument play listen listening grouping link bookmark
  end-line end-paragraph metronome-arrows swing instrument-change actual-notes normal-notes
]])

--- Elements whose children the reader takes by name, and those names: a child
--- of any other name is counted.
local PARTS = {
  pitch = set("step alter octave"),
  unpitched = set("display-step display-octave"),
  rest = set("display-step display-octave"),
  key = set("fifths mode cancel key-step key-alter key-accidental key-octave"),
  time = set("beats beat-type senza-misura"),
  clef = set("sign line clef-octave-change"),
  transpose = set("diatonic chromatic octave-change"),
  root = set("root-step root-alter"),
  bass = set("bass-separator bass-step bass-alter"),
  degree = set("degree-value degree-alter degree-type"),
}

--- Elements that the reader reads, or counts, whole.
local WHOLE =
  set("time-modification tuplet tie tied metronome kind function dynamics wedge ending repeat elision extend")

--- The ends and the middles of what was counted where it starts.
local AFTER = set("stop continue discontinue resume")

local JUMPS = { "dacapo", "dalsegno", "tocoda", "fine" }

local function shape(el) return ((el.text or ""):match("^%s*(.-)%s*$")) end

local function dashed(el)
  local line = el.attr["line-type"]
  return el.attr.type == "start" and line and line ~= "solid"
end

--- What is said of an element beside its name: `fn(el, parent)` gives the
--- words to count it by, or nil.
local RULES = {
  note = function(el)
    if el.attr["print-object"] == "no" and not xml.child(el, "rest") then return "hidden notes (shown)" end
  end,
  notehead = function(el)
    if shape(el) ~= "normal" or el.attr.parentheses == "yes" then return "noteheads of other shapes" end
  end,
  stem = function(el)
    if shape(el) == "none" then return "notes without a stem (given one)" end
  end,
  unpitched = function() return "unpitched notes (kept as the MIDI notes of drums)" end,
  beam = function(el)
    if el.attr.fan and el.attr.fan ~= "none" then return "feathered beams" end
  end,
  accidental = function(el)
    if el.attr.editorial == "yes" then return "editorial accidentals" end
  end,
  slur = function(el)
    if dashed(el) then return "dashed slurs (drawn solid)" end
  end,
  tied = function(el)
    if el.attr.type == "let-ring" then return "ties to no note" end
  end,
  fermata = function(el, parent)
    if parent.name == "barline" then return "fermatas on barlines" end
    local s = shape(el)
    if s ~= "" and s ~= "normal" and s ~= "angled" and s ~= "square" then return "fermatas of other shapes" end
  end,
  tremolo = function(el)
    local kind = el.attr.type or "single"
    if kind == "start" then return "tremolos between two notes" end
    if kind == "unmeasured" or (kind == "single" and shape(el) ~= "" and shape(el) ~= "3") then
      return "tremolos of other than three strokes (given three)"
    end
  end,
  ["staff-details"] = function(el)
    local lines = xml.number(el, "staff-lines")
    if lines and lines ~= 5 and not xml.child(el, "staff-tuning") then
      return "staves of other than five lines (given five)"
    end
  end,
  ["measure-repeat"] = function(el)
    if el.attr.type == "start" then return "measure repeat signs (the bars written out)" end
  end,
  key = function(el)
    if (el.attr.number or "1") ~= "1" then return "key signatures of one staff (that of the first kept)" end
  end,
  sound = function(el)
    for _, jump in ipairs(JUMPS) do
      if el.attr[jump] then return "jumps (not played)" end
    end
  end,
  barline = function(el)
    if el.attr.location == "middle" then return "barlines inside a bar" end
  end,
  ["repeat"] = function(el)
    if (tonumber(el.attr.times or "") or 2) > 2 then return "repeats of more than two times (played twice)" end
  end,
}

--- Elements that are written as the nearest thing that paw has.
local NEAREST = {
  spiccato = "<spiccato> (written as a staccatissimo)",
  ["delayed-turn"] = "<delayed-turn> (written as a turn)",
}

local function walk(el, count)
  for _, c in ipairs(el.children) do
    local name = c.name
    if name == "non-arpeggiate" then
      if c.attr.type ~= "top" then count("<non-arpeggiate>") end
    elseif NEAREST[name] then
      count(NEAREST[name])
    elseif KEPT[name] then
      local said = RULES[name] and RULES[name](c, el)
      if said then count(said) end
      local parts = PARTS[name]
      for _, child in ipairs(parts and c.children or {}) do
        if not parts[child.name] then count("<" .. child.name .. ">") end
      end
      local cue = name == "note" and xml.child(c, "cue")
      if not (parts or WHOLE[name] or cue) then walk(c, count) end
    elseif name ~= "staff-lines" and not LOOK[name] and not AFTER[c.attr.type or ""] then
      count("<" .. name .. ">")
    end
  end
end

--- What the head of the file says besides its title, composer and parts.
local function head(root, count)
  local said = {}
  local function known(text) said[(text or ""):match("^%s*(.-)%s*$"):lower()] = true end
  known(xml.text(xml.child(root, "work"), "work-title"))
  known(xml.text(root, "movement-title"))
  for _, el in ipairs(xml.children(xml.child(root, "identification"))) do
    known(el.text)
    if el.name == "creator" and el.attr.type ~= "composer" then
      count("<creator> " .. (el.attr.type or "with no role"))
    elseif el.name == "rights" then
      count("<rights>")
    end
  end
  for _, credit in ipairs(xml.children(root, "credit")) do
    local kind = xml.text(credit, "credit-type")
    for _, words in ipairs(xml.children(credit, "credit-words")) do
      local text = (words.text or ""):match("^%s*(.-)%s*$"):lower()
      if text ~= "" and not said[text] and kind ~= "page number" then
        said[text] = true
        count("texts on the page")
      end
    end
  end
end

--- Count the brackets of the part list that hold instruments of more than
--- one family: paw brackets each family itself.
local function groups(root, count)
  local instruments = require("notation.instruments")
  local open = {}
  for _, el in ipairs(xml.children(xml.child(root, "part-list"))) do
    local number = el.attr.number or "1"
    if el.name == "part-group" and el.attr.type == "start" then
      open[number] = {}
    elseif el.name == "part-group" then
      local families = {}
      for _, family in ipairs(open[number] or {}) do
        families[family] = true
      end
      local first = next(families)
      if first and next(families, first) then count("brackets over several families") end
      open[number] = nil
    elseif el.name == "score-part" then
      local read = instruments.guess(xml.text(el, "part-name") or "")
      for _, list in pairs(open) do
        list[#list + 1] = read and read.row.family or "unknown"
      end
    end
  end
end

--- Count what is lost of a partwise score (its root element).
function M.count(root, count)
  head(root, count)
  groups(root, count)
  for _, part in ipairs(xml.children(root, "part")) do
    walk(part, count)
  end
end

return M
