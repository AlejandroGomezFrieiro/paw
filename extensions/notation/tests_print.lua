-- Tests of the printed page: signs, heads, strokes and words stand clear of
-- each other, and every system stands on its page. The scores are written
-- in the test (`page_of`) and engraved with no view. Loaded by
-- tests/suite.lua.
local T = ...
local test, eq = T.test, T.eq
local paw = require("paw")
local api = paw.api

local STEP = { C = 0, D = 1, E = 2, F = 3, G = 4, A = 5, B = 6 }
local SPACE = 10

--- A voice from text: notes between spaces, each `C5/4` (its value under
--- the slash), `C5+E5/2.` (a chord, dotted), `C#5/8` or `r/4` (a rest); `~` after
--- it is a tremolo, `>` an accent, `*` a staccato, `=` a tie. `words` gives the
--- lyrics, one for each note, "" for none.
local function voice(text, words, serial)
  local events, k = {}, 0
  for heads, value, dots, signs in text:gmatch("(%S-)/(%d+)(%.*)([~>*=]*)") do
    k = k + 1
    local ev = { id = serial .. "e" .. k, kind = "rest", dur = { 1, tonumber(value) }, dots = #dots }
    if heads ~= "r" then
      ev.kind, ev.notes = "chord", {}
      for letter, sign, octave in heads:gmatch("(%a)([#b]?)(%d)") do
        ev.notes[#ev.notes + 1] = {
          id = ev.id .. "n" .. #ev.notes,
          step = STEP[letter],
          alter = sign == "#" and 1 or sign == "b" and -1 or 0,
          octave = tonumber(octave),
          tie = signs:find("=", 1, true) and true,
        }
      end
      ev.art = { accent = signs:find(">", 1, true) and true, staccato = signs:find("*", 1, true) and true }
      if signs:find("~", 1, true) then ev.art = { tremolo = 3 } end
      local word = words and table.remove(words, 1)
      if word and word ~= "" then ev.lyric = word end
    end
    events[k] = ev
  end
  return events
end

--- The layout of a score written as text. `bars` is a list of one-staff
--- bars: the music of voice 1, or a table with the music of each voice
--- (`[1]`, `[2]`) and the fields of a measure (`meter`, `volta`, ...).
--- With `opts.unison` each staff of `opts.clefs` has the same music.
local function page_of(bars, opts)
  opts = opts or {}
  local _, D = T.extension("notation", "notation.doc")
  local beats = {}
  local meter, start = { 4, 4 }, 0
  for i, bar in ipairs(bars) do
    meter = type(bar) == "table" and bar.meter or meter
    beats[i] = { start = start, num = meter[1], den = meter[2] }
    start = start + 4 * meter[1] / meter[2]
  end
  local clefs = opts.clefs or { "treble" }
  local score = D.new(beats, clefs)
  local words = opts.words and { unpack(opts.words) }
  for i, bar in ipairs(bars) do
    local m = score.measures[i]
    if type(bar) == "string" then bar = { bar } end
    for _, field in ipairs({ "repeat_start", "barline", "volta", "key" }) do
      m[field] = bar[field]
    end
    for v = 1, 2 do
      for staff = 1, bar[v] and (opts.unison and #clefs or 1) or 0 do
        local serial = "b" .. i .. "v" .. v .. (staff > 1 and "s" .. staff or "")
        m.voices[#m.voices + 1] = { staff = "s" .. staff, voice = v, events = voice(bar[v], v == 1 and words, serial) }
      end
    end
  end
  return require("notation.layout").layout(score, { length = start })
end

local function style(space)
  return require("notation.engrave").style({
    space = space or SPACE,
    cell = { w = 1, h = 1 },
    ink = "#000000",
    paper = "#ffffff",
    accent = "#000000",
  })
end

--- A layout engraved in systems `width` px wide, and what is drawn of the
--- first: `{ name, x0, y0, x1, y1 }` for each glyph by its SMuFL name, each
--- rectangle ("rect") and each text ("text", with its `text`).
local function engraved(layout, width)
  local E = require("notation.engrave")
  local st = style()
  local eng = E.systems(layout, st, { width = width or 1600 })
  local names = {}
  for name, glyph in pairs(st.font.glyphs) do
    names[glyph.cp] = name
  end
  local sys, boxes = eng.systems[1], {}
  local function read(ops, dx)
    for _, op in ipairs(ops) do
      local x, y = op[2], op[3]
      if op[1] == "g" then
        local name, k = names[op[5]], op[4] / 4
        local b = st.font.glyphs[name].bbox
        boxes[#boxes + 1] = { name, x + dx + b[1] * k, y - b[4] * k, x + dx + b[3] * k, y - b[2] * k }
      elseif op[1] == "r" then
        boxes[#boxes + 1] = { "rect", x + dx, y, x + dx + op[4], y + op[5] }
      elseif op[1] == "t" then
        boxes[#boxes + 1] = { "text", x + dx, y, text = op[4] }
      end
    end
  end
  for _, placed in ipairs(sys.measures) do
    read(E.measure({ generation = 0 }, st, layout, sys, placed).ops, placed.x)
  end
  local prefix, spans = E.system_ink(st, layout, sys, eng)
  read(prefix.ops, 0)
  read(spans.ops, 0)
  return boxes, eng, st
end

local function named(boxes, name)
  local out = {}
  for _, box in ipairs(boxes) do
    if box[1]:find("^" .. name) then out[#out + 1] = box end
  end
  return out
end

--- The room between two boxes in staff spaces, under zero when they overlap.
local function room(a, b) return math.max(a[2] - b[4], b[2] - a[4], a[3] - b[5], b[3] - a[5]) / SPACE end

--- The least room between any box of `a` and any other box of `b`.
local function least_room(boxes, a, b)
  local least = math.huge
  for _, one in ipairs(named(boxes, a)) do
    for _, other in ipairs(named(boxes, b)) do
      if one ~= other then least = math.min(least, room(one, other)) end
    end
  end
  return least
end

test("notation print: signs, heads and dots stand clear of each other", function()
  local start_repeat = { "C5/4 E5/4 G5/2", repeat_start = true }
  local all_change = { "C5/2.", meter = { 3, 4 }, key = { fifths = 3 }, repeat_start = true }
  for _, case in ipairs({
    { "a new time and its first note", { "C5/1", { "C5/2.", meter = { 3, 4 } } }, "timeSig3", "notehead", 0.5 },
    { "a start repeat and its first note", { "C5/1", start_repeat }, "repeatDot", "notehead", 0.5 },
    { "a new key and a new time", { "C5/1", all_change }, "accidentalSharp", "timeSig3", 0.3 },
    { "a new time and a start repeat", { "C5/1", all_change }, "timeSig3", "repeatDot", 0.5 },
    { "accents and the heads of a chord", { "C5+E5+G5/4> A3+C4/4> F5/4> B4/4>" }, "articAccent", "notehead", 0.15 },
    { "two voices' accents and heads", { { "C5/4> D5/4>", "B4/2>" } }, "articAccent", "notehead", 0.15 },
    {
      "a half and a quarter on one line",
      { { "C5/4 D5/4 E5/2", "C5/2 G4/2" } },
      "noteheadHalf",
      "noteheadBlack",
      0.05,
    },
    { "two voices a second apart", { { "C5/4 D5/4 E5/2", "B4/4 C5/4 D5/2" } }, "notehead", "notehead", 0 },
    { "crossed voices", { { "C5/4 D5/4 E5/2", "E5/4 F5/4 G5/2" } }, "notehead", "notehead", 0 },
    { "a dot and the other voice's head", { { "C5/2. D5/4", "B4/4 A4/2." } }, "augmentationDot", "notehead", 0.1 },
    { "two voices' accidentals", { { "C#5/2 C5/2", "A#4/2 A4/2" } }, "accidental", "accidental", 0 },
    { "an accidental and both voices' heads", { { "C#5/2 C5/2", "B#4/2 B4/2" } }, "accidental", "notehead", 0 },
  }) do
    local what, bars, a, b, least = unpack(case)
    local gap = least_room(engraved(page_of(bars)), a, b)
    if not (gap >= least and gap < 30) then
      error(string.format("%s: %.2f spaces between them, not at least %.2f", what, gap, least))
    end
  end
end)

test(
  "notation print: two voices have a second column, and a sign for each head, only where their heads differ",
  function()
    for _, case in ipairs({
      { "C5/4 r/2.", "C5/4 r/2.", 1, 0 },
      { "C5/4 r/2.", "C5/8 r/8 r/2.", 1, 0 },
      { "C5/2 r/2", "C5/4 r/2.", 2, 0 },
      { "C5/4. r/8 r/2", "C5/4 r/2.", 2, 0 },
      { "F5/4 r/2.", "D5/2. r/4", 1, 0 },
      { "C#5/4 r/2.", "C5/4 r/2.", 2, 2 },
      { "C5/4 r/2.", "C#5/4 r/2.", 2, 2 },
      { "G5/4 r/2.", "Gb5/4 r/2.", 2, 2 },
    }) do
      local columns = {}
      local boxes = engraved(page_of({ { case[1], case[2] } }))
      for _, head in ipairs(named(boxes, "notehead")) do
        columns[head[2]] = true
      end
      local count = 0
      for _ in pairs(columns) do
        count = count + 1
      end
      eq(count, case[3], "columns of heads of " .. case[1] .. " over " .. case[2])
      eq(#named(boxes, "accidental"), case[4], "signs of " .. case[1] .. " over " .. case[2])
    end
  end
)

test("notation print: a second in a chord of one voice is clear of the heads and signs of the other voice", function()
  for _, case in ipairs({
    { "E5/2 r/2", "C5+D5/2 r/2" },
    { "F5/2 r/2", "D5+E5/2 r/2" },
    { "A5/2 r/2", "F5+G5/2 r/2" },
    { "F#5+A5/2 r/2", "F5+G#5/2 r/2" },
    { "C6/2 r/2", "C#5+D5/2 r/2" },
  }) do
    local name = case[1] .. " over " .. case[2]
    local boxes = engraved(page_of({ case }))
    eq(least_room(boxes, "notehead", "notehead") > -0.2, true, "only a second shares the stem in " .. name)
    eq(least_room(boxes, "accidental", "accidental") >= 0, true, "the signs of " .. name)
    eq(least_room(boxes, "accidental", "notehead") >= 0, true, "signs and heads of " .. name)
  end
end)

test("notation print: the upper head of a second is the right one, with the stem up or down", function()
  for _, chord in ipairs({ "F4+G4", "D5+E5" }) do
    local heads = named(engraved(page_of({ chord .. "/2 r/2" })), "notehead")
    table.sort(heads, function(a, b) return a[3] < b[3] end)
    eq(heads[1][2] > heads[2][2], true, chord)
  end
end)

test("notation print: a dot is beside the head of its own voice, one for each dotted note", function()
  for _, case in ipairs({
    { "C5/2. r/4", "C5/2 r/2", "head dot head" },
    { "C5/2 r/2", "C5/2. r/4", "head head dot" },
    { "E5/2. r/4", "D5/2 r/2", "head dot head" },
    { "C5/2. r/4", "B4/2. r/4", "head head dot dot" },
    { "C5/2. r/4", "C5/2. r/4", "head head dot" },
  }) do
    local marks, places = {}, {}
    local boxes = engraved(page_of({ { case[1], case[2] } }))
    for _, head in ipairs(named(boxes, "notehead")) do
      marks[#marks + 1] = { head[2], "head" }
    end
    for _, dot in ipairs(named(boxes, "augmentationDot")) do
      marks[#marks + 1] = { dot[2], "dot" }
      eq(places[dot[3]], nil, "no dot on another in " .. case[1] .. " over " .. case[2])
      places[dot[3]] = true
    end
    table.sort(marks, function(a, b) return a[1] < b[1] end)
    local seen = {}
    for i, mark in ipairs(marks) do
      seen[i] = mark[2]
    end
    eq(table.concat(seen, " "), case[3], case[1] .. " over " .. case[2])
  end
end)

test("notation print: in two voices the staccatos are past the ends of the stems, over and under", function()
  local boxes = engraved(page_of({ { "C5/4* r/2.", "A4/4* r/2." } }))
  local dots, top, bottom = named(boxes, "articStaccato"), math.huge, -math.huge
  for _, box in ipairs(named(boxes, "rect")) do
    if box[4] - box[2] <= 1 and box[5] - box[3] > 2 * SPACE and box[2] < dots[1][4] + SPACE then
      top, bottom = math.min(top, box[3]), math.max(bottom, box[5])
    end
  end
  table.sort(dots, function(a, b) return a[3] < b[3] end)
  eq({ dots[1][5] < top, dots[2][3] > bottom }, { true, true }, "clear of both stems")
end)

test("notation print: the strokes of a tremolo are on the stem, clear of the head, the flag and the beam", function()
  for _, music in ipairs({ "E4/4~", "E5/4~", "C6/2~", "G4/8~ r/8", "E5/16~ r/16", "E4/8~ G4/8~", "D5/16~ C5/16~" }) do
    local boxes = engraved(page_of({ music }))
    for _, strokes in ipairs(named(boxes, "tremolo3")) do
      local on_stem = false
      for _, box in ipairs(named(boxes, "rect")) do
        local x, wide, tall = (box[2] + box[4]) / 2, box[4] - box[2], box[5] - box[3]
        if wide <= 2 and tall > 2 * SPACE and math.abs(x - (strokes[2] + strokes[4]) / 2) <= 1 then
          on_stem = on_stem or (box[3] < strokes[3] and box[5] > strokes[5])
        end
      end
      eq(on_stem, true, "the strokes cross the middle of a stem of " .. music)
    end
    eq(least_room(boxes, "tremolo3", "notehead") >= 0.1, true, "clear of the heads of " .. music)
    local strokes, flag = named(boxes, "tremolo3")[1], named(boxes, "flag")[1]
    if flag then
      local from_tip = math.max(strokes[3] - flag[3], flag[5] - strokes[5]) / SPACE
      eq(from_tip >= 2.4, true, "under the thick part of the flag of " .. music .. ": " .. from_tip)
    end
  end
  for _, music in ipairs({ "A4/1~", "C5/1~" }) do
    local boxes = engraved(page_of({ music }))
    local strokes, head = named(boxes, "tremolo3")[1], named(boxes, "notehead")[1]
    T.near((strokes[2] + strokes[4]) / 2, (head[2] + head[4]) / 2, 1, "in the middle of the whole note " .. music)
    eq(room(strokes, head) >= 0.1, true, "clear of the whole note " .. music)
  end
end)

--- A line of lyrics as it is printed, from left to right: the syllables,
--- "-" for hyphens and "_" for a line, with the number of the note it ends at.
local function printed(layout, eng, sys)
  local model = require("notation.model")
  local parts, heads = {}, {}
  for _, placed in ipairs(sys.measures) do
    for _, ev in ipairs(placed.m.staves[1]) do
      if ev.notes then heads[#heads + 1] = placed.x + model.x_of(placed.p, ev.start) end
    end
  end
  table.sort(sys.marks, function(a, b) return a.x < b.x end)
  for _, item in ipairs(sys.marks) do
    if item.kind == "lyric" then
      local at = item.value
      if item.link == "hyphen" then at = "-" end
      for k, x in ipairs(item.link == "extender" and heads or {}) do
        if item.x1 > x then at = "_" .. k end
      end
      parts[#parts + 1] = at
    end
  end
  return table.concat(parts, " ")
end

test("notation print: hyphens and lines say how a word is sung, and its signs are not printed", function()
  local quarters = "C5/4 C5/4 C5/4 C5/4"
  for _, case in ipairs({
    { { "twin-", "kle", "lit-", "tle" }, "twin - kle lit - tle" },
    { { "fiam-", "-", "-", "ma" }, "fiam - ma" },
    { { "fiam-", "", "", "ma" }, "fiam - ma" },
    { { "not-", "te", "-", "-" }, "not - te _4" },
    { { "not-", "te-", "-", "-" }, "not - te -" },
    { { "not-", "te-", "", "" }, "not - te -" },
    { { "te", "+", "+", "sol" }, "te _3 sol" },
    { { "te", "+~", "+~", "sol" }, "te _3 sol" },
    { { "te", "_", "_", "_" }, "te _4" },
    { { "te_", "", "", "sol" }, "te _3 sol" },
    { { "te", "", "", "sol" }, "te sol" },
    { { "vo-", "la_e", "va", "la[l a]" }, "vo - la‿e va la" },
  }) do
    local layout = page_of({ quarters }, { words = case[1] })
    local _, eng = engraved(layout)
    eq(printed(layout, eng, eng.systems[1]), case[2], "of " .. table.concat(case[1], " "))
  end
  local layout = page_of({ "C5/4 C5/4 r/4 C5/4" }, { words = { "te_", "", "" } })
  local _, eng = engraved(layout)
  eq(printed(layout, eng, eng.systems[1]), "te _2", "a rest ends the line")
  layout = page_of({ "C5/4 C5/2= C5/4" }, { words = { "te", "mio" } })
  _, eng = engraved(layout)
  eq(printed(layout, eng, eng.systems[1]), "te mio _3", "a line over a tie")
end)

test("notation print: a hyphen is in the middle between two syllables, more of them in a wide gap", function()
  for _, case in ipairs({ { "C5/8 C5/8 r/2.", 1, 1 }, { "C5/8 " .. ("E5/16 "):rep(12) .. "C5/8", 2, 4 } }) do
    local words = case[2] == 1 and { "ma-", "re" } or { "ma-", "", "", "", "", "", "", "", "", "", "", "", "", "re" }
    local layout = page_of({ case[1] }, { words = words })
    local boxes, _, st = engraved(layout)
    local first, second
    for _, box in ipairs(named(boxes, "text")) do
      if box.text == "ma" then first = box end
      if box.text == "re" then second = box end
    end
    local size = st.look.lyric_size * st.sp
    local left = first[2] + require("notation.engrave").text_width("ma", size, st.letters.lyric)
    local hyphens, sum = 0, 0
    for _, box in ipairs(named(boxes, "rect")) do
      local middle = (box[2] + box[4]) / 2
      if box[3] > first[3] and box[5] < first[3] + size and middle > left and middle < second[2] then
        hyphens, sum = hyphens + 1, sum + middle
      end
    end
    eq(hyphens >= case[2] and hyphens <= case[3], true, hyphens .. " hyphens in " .. case[1])
    T.near(sum / hyphens, (left + second[2]) / 2, 1.5, "in the middle of " .. case[1])
  end
end)

test("notation print: a line or a hyphen goes on in the next system", function()
  local bars = {}
  for i = 1, 6 do
    bars[i] = "C5/4 D5/4 E5/4 F5/4"
  end
  for sign, mark in pairs({ ["te_"] = "_", ["not-"] = "-" }) do
    local layout = page_of(bars, { words = { sign } })
    layout.measures[6].staves[1][4].lyric = "te"
    local _, eng = engraved(layout, 500)
    eq(#eng.systems >= 2, true, "more than one system")
    for i, sys in ipairs(eng.systems) do
      eq(printed(layout, eng, sys):find(mark, 1, true) ~= nil, true, sign .. " in system " .. i)
    end
  end
end)

test("notation print: a voice alone on a staff has no rests of an empty voice, and its own stems", function()
  local layout = page_of({ { nil, "C6/2 E4/2" }, { "C6/2 E4/2", "C5/1" }, "r/1", {} })
  local seen = {}
  for i, m in ipairs(layout.measures) do
    local words = {}
    for _, ev in ipairs(m.staves[1]) do
      words[#words + 1] = ev.kind .. (ev.stem and (ev.stem > 0 and " up" or " down") or "")
    end
    seen[i] = table.concat(words, ", ")
  end
  eq(seen, { "note down, note up", "note up, note, note up", "rest", "rest" })
end)

test("notation print: an ending over several bars is one bracket, open where the music goes on", function()
  local plain = "C5/1"
  local layout = page_of({
    plain,
    { plain, volta = 1 },
    { plain, volta = 1, barline = ":|" },
    { plain, volta = 2 },
    { plain, volta = 2 },
    plain,
  })
  local _, eng = engraved(layout)
  local seen = {}
  for _, item in ipairs(eng.systems[1].marks) do
    if item.kind == "volta" then
      local first, last
      for i, placed in ipairs(eng.systems[1].measures) do
        if item.x == placed.x then first = i end
        if item.x1 > placed.x then last = i end
      end
      seen[#seen + 1] = { item.value, first, last, item.starts and true, item.closes or false }
    end
  end
  eq(seen, { { 1, 2, 3, true, true }, { 2, 4, 5, true, false } }, "number, first bar, last bar, hooks")
end)

test("notation print: one line joins the staves of a system, and barlines join only a family", function()
  local layout = page_of(
    { { "C5/1", barline = "||" }, { "C5/1", barline = "|." } },
    { clefs = { "treble", "treble", "bass" } }
  )
  layout.spans, layout.labels = { { 1, 1 }, { 2, 3 } }, {}
  local boxes, eng, st = engraved(layout)
  local sys = eng.systems[1]
  local tops = sys.staff_top
  local full, crossing = 0, 0
  for _, box in ipairs(named(boxes, "rect")) do
    local over_gap = box[3] < tops[1] + 4 * st.sp - sys.y and box[5] > tops[2] - sys.y
    if over_gap then
      crossing = crossing + 1
      if math.abs(box[2] - eng.left) < 1 and box[3] <= tops[1] - sys.y and box[5] >= tops[3] + 4 * st.sp - sys.y then
        full = full + 1
      end
    end
  end
  eq({ full, crossing }, { 1, 1 }, "the line at the left, and no other over the gap of two families")
end)

test("notation print: flats and sharps of chord symbols and instrument names are signs, not letters", function()
  for _, case in ipairs({
    { "Bbmaj7", "B maj7", "accidentalFlat", 1 },
    { "F#m/C#", "F m/C", "accidentalSharp", 2 },
    { "Ab/C", "A /C", "accidentalFlat", 1 },
    { "C7b9", "C7 9", "accidentalFlat", 1 },
    { "Csus4", "Csus4", "accidental", 0 },
    { "Bdim", "Bdim", "accidental", 0 },
  }) do
    local layout = page_of({ "C5/1" })
    layout.measures[1].marks = { { kind = "chord", at = 0, value = case[1] } }
    local boxes = engraved(layout)
    local words = {}
    for i, box in ipairs(named(boxes, "text")) do
      words[i] = box.text
    end
    eq({ table.concat(words, " "), #named(boxes, case[3]) }, { case[2], case[4] }, case[1])
  end
  for name, want in pairs({ ["Clarinet in Bb 1"] = 1, ["Horn in Eb"] = 1, ["Cb."] = 0, ["Bb Clarinet"] = 1, Bass = 0 }) do
    local layout = page_of({ "C5/1" })
    layout.labels = { { first = 1, last = 1, full = name, short = name } }
    eq(#named(engraved(layout), "accidentalFlat"), want, "flats in " .. name)
  end
end)

test("notation print: the first bar has no number, a later system has one", function()
  local bars = {}
  for i = 1, 8 do
    bars[i] = "C5/4 D5/4 E5/4 F5/4"
  end
  local _, eng = engraved(page_of(bars), 600)
  local numbers = {}
  for i, sys in ipairs(eng.systems) do
    numbers[i] = 0
    for _, item in ipairs(sys.marks) do
      if item.kind == "number" then numbers[i] = item.value end
    end
  end
  eq({ numbers[1], numbers[2] }, { 0, eng.systems[2].first })
end)

--- Give the score the values of a style, as one undo step.
local function styled(values)
  local style = require("notation.style")
  style.put({ kind = "score" }, values)
  api.undo_checkpoint()
end

--- A dynamic, an octave line and a pedal line on each staff of each bar.
local function with_signs(layout, staves)
  local signs = require("notation.signs")
  for _, m in ipairs(layout.measures) do
    m.marks = {}
    for staff = 1, staves do
      table.insert(m.marks, { kind = "dyn", value = "sfz", at = m.start, staff = staff })
      for _, name in ipairs({ "ottava", "pedal_line" }) do
        local line = { kind = "line", value = name, at = m.start, to = m.start + 4, staff = staff }
        line.shown = signs.mark(line)
        line.sign = line.shown.sign
        table.insert(m.marks, line)
      end
    end
  end
  return layout
end

test("notation print: a tall system closes up, then the staff gets smaller, and no staff is cut", function()
  T.fresh()
  local page = select(2, T.extension("notation", "notation.page"))
  for _, case in ipairs({
    { 4, "a4", 7, false },
    { 18, "a4", 7, true },
    { 24, "a4", 5.6, true, "the staff is 5.6 mm high, so that a system of 24 staves fits on the page" },
    { 30, "a4", 4.5, true, "the staff is 4.5 mm high, so that a system of 30 staves fits on the page" },
    { 45, "a4", 3.1, true, "too small to read. Use larger paper with :score.style paper=a3, or put two players" },
    { 90, "a4", 1.5, true, "too small to read. Put two players on a staff with :staff.condense" },
    { 45, "a3", 4.5, true, "the staff is 4.5 mm high" },
    { 12, "a4", 6.7, true, "a system of 12 staves fits on the page", true },
    { 40, "a3", 3, true, "too small to read. Put two players on a staff with :staff.condense", true },
  }) do
    local staves, paper, mm, closer, says, signs = unpack(case)
    local clefs = {}
    for i = 1, staves do
      clefs[i] = "treble"
    end
    styled({ paper = paper })
    local layout = page_of({ "C5/1", "C5/1" }, { clefs = clefs })
    if signs then with_signs(layout, staves) end
    local path = T.scratch .. "/print-fit.pdf"
    local files, _, note = page.export(layout, path, "pdf", { title = "Fit" })
    os.remove(path)
    local eng = page.plan(layout)
    local geo, what = eng.geometry, staves .. " staves on " .. paper
    eq({ geo.staff_mm, (eng.systems[1].tight or 0) > 0 }, { mm, closer }, "the staff, and if it closes up: " .. what)
    for _, sys in ipairs(eng.systems) do
      local foot = sys.staff_top[staves] + 4 * eng.style.sp - eng.pages[sys.page].y
      eq(foot <= geo.height - geo.margin, true, "the lowest staff is on the page: " .. what)
      local rows = {}
      for _, item in ipairs(signs and sys.marks or {}) do
        local _, top, _, bottom = require("notation.skyline").bounds(item.ink.shape)
        local row, y = rows[item.staff] or { math.huge, -math.huge }, sys.rel[item.staff] + item.dy
        rows[item.staff] = { math.min(row[1], y + top), math.max(row[2], y + bottom) }
      end
      for i = 2, #rows do
        eq(rows[i][1] > rows[i - 1][2], true, "the signs of staff " .. i .. " are clear of those above: " .. what)
      end
    end
    local text, level = page.wrote("'x'", files, 1, note)
    eq(text:find(says or "1 page$", 1, says ~= nil) ~= nil, true, "what is said: " .. text)
    eq(level, mm < 3.5 and "warn" or nil, "the level of: " .. text)
  end
end)

test(
  "notation print: the staff is the largest that fits, where a smaller one breaks the lines at other bars",
  function()
    T.fresh()
    local page = select(2, T.extension("notation", "notation.page"))
    local clefs, bars = {}, {}
    for i = 1, 16 do
      clefs[i] = "treble"
    end
    for i = 1, 11 do
      bars[i] = "C5/2 C5/2"
    end
    bars[7], bars[8] = "C3/4 C3/4 C3/4 C3/4", "C7/4 C7/4 C7/4 C7/4"
    local layout = page_of(bars, { clefs = clefs, unison = true })
    for _, case in ipairs({ { "auto", 6 }, { 6.1, 6 }, { 5.9, 5.9 } }) do
      styled({ paper = "a4", ["staff-size"] = case[1] })
      eq(page.fitted(layout).geometry.staff_mm, case[2], "the staff that is asked for: " .. case[1])
    end
  end
)

test("notation print: a system that is a little too tall closes up to the height of the page", function()
  T.fresh()
  T.extension("notation")
  local clefs = {}
  for i = 1, 16 do
    clefs[i] = "treble"
  end
  local layout = page_of({ "C5/1" }, { clefs = clefs })
  local function height(space, room)
    local page = room and { height = room, margin = 0, header = 0, gap = 0 }
    return require("notation.engrave").systems(layout, style(space), { width = 1600, page = page }).systems[1].height
  end
  for space = 10, 10.9, 0.1 do
    local free = height(space)
    for room = math.floor(free) - 10, math.floor(free) do
      eq(height(space, room) <= room, true, "a room of " .. room .. " of " .. free .. ", spaces of " .. space)
    end
  end
end)

test("notation print: the terminal has the same hyphens and one line for a held syllable", function()
  T.fresh()
  local view = T.extension("notation")
  local notes = {}
  for i, word in ipairs({ "not-", "te", "-", "-", "fiam-", "-", "ma_al", "_", "la", "mio" }) do
    notes[i] = T.note(({ 72, 74, 76, 77, 79 })[i % 5 + 1], i - 1, 1)
    notes[i].lyric = word
  end
  local clip = paw.add_part({ name = "Voice" }):add_clip({ start = 0, length = 12, name = "aria", notes = notes })
  paw.flush()
  view:edit(clip)
  paw.ui.focus("notation")
  T.expect_screen("lyrics", 100, 40, { rows = { 2, 11 }, cols = { 1, 82 }, styles = false })
end)

--- A score of 24 parts in the page view. Gives its clips, and what shows:
--- the size of the staff, and the first bar of each system, `|` between
--- pages; `printed()` gives the same of the pages that an export writes.
local function pages_shown()
  T.fresh()
  local view = T.extension("notation")
  local page = require("notation.page")
  T.after(function()
    view.page, view.parts = false, nil
  end)
  local clips = {}
  for i = 1, 24 do
    clips[i] = paw.add_part({ name = "Part " .. i }):add_clip({ start = 0, length = 64, notes = { T.note(67, 0, 4) } })
  end
  paw.flush()
  view:edit(clips[1])
  paw.ui.focus("notation")
  T.keys("zSzp")
  local function told(eng)
    local out = { eng.geometry.staff_mm .. " mm:" }
    for i, sheet in ipairs(eng.pages) do
      if i > 1 then out[#out + 1] = "|" end
      for _, sys in ipairs(sheet.systems) do
        out[#out + 1] = sys.measures[1].m.number
      end
    end
    return table.concat(out, " ")
  end
  local function shown(window)
    paw.canvas.paint("notation", 1053, 900, { cell = { w = 7.8, h = 17 }, surface = not window })
    return told(view.gui.engraved), view.gui.engraved, view.gui.key_text
  end
  return clips, shown, function() return told(page.fitted(view:frame().layout)) end, page
end

--- Let the pages be laid, and then what the window shows of them.
local function rest(shown)
  T.settle()
  shown()
  T.settle()
end

test("notation print: the page view has the systems, the pages and the staff of the printed pages", function()
  local clips, shown, printed = pages_shown()
  for _, sheet in ipairs({ "a4", "letter", "a3" }) do
    styled({ paper = sheet })
    shown()
    rest(shown)
    eq(shown(), printed(), sheet .. " in the terminal")
    local seen, eng, words = shown(true)
    eq(seen, printed(), sheet .. " in the window")
    local names = { a4 = "A4", letter = "Letter", a3 = "A3" }
    local size = names[sheet] .. ", staff " .. eng.geometry.staff_mm .. " mm"
    eq(words:find(size, 1, true) ~= nil, true, size .. " named in: " .. words)
    eq(T.screen(120, 40):find(size, 1, true) ~= nil, true, size .. " in the title of the terminal")
  end
  styled({ paper = "a4" })
  shown()
  rest(shown)
  for i = 1, 24 do
    clips[i]:add_note(T.note(91, 4, 4))
  end
  paw.flush()
  eq(shown(), printed(), "smaller at once for a taller system")
end)

test("notation print: an edit in the page view fits no pages again, and the staff grows when edits rest", function()
  local clips, shown, printed, page = pages_shown()
  local start, fits, fitted = shown(), 0, page.fitted
  T.after(function() page.fitted = fitted end)
  page.fitted = function(...)
    fits = fits + 1
    return fitted(...)
  end
  for i = 1, 3 do
    clips[2]:add_note(T.note(72, 4 * i, 1))
    paw.flush()
    shown()
  end
  eq(fits, 0, "fits while notes are written")
  api.undo_checkpoint()
  for i = 1, 24 do
    clips[i]:add_note(T.note(91, 20, 4))
  end
  paw.flush()
  local tall = shown()
  eq({ tall ~= start, fits }, { true, 1 }, "a taller system: " .. tall)
  api.undo()
  paw.flush()
  eq({ shown():match("^%S+ mm"), fits }, { tall:match("^%S+ mm"), 1 }, "the undo waits for no fit")
  T.advance(page.REST)
  rest(shown)
  page.fitted = fitted
  eq(shown(), printed(), "the pages are those of the paper again")
  eq(shown():match("^%S+ mm"), start:match("^%S+ mm"), "with the staff of the start")
end)

test(
  "notation print: a change of the style shows the pages before until the new ones are laid between two keys",
  function()
    local _, shown, printed = pages_shown()
    local before, layout = shown(), require("notation"):frame().layout
    local _, drawn = shown()
    styled({ paper = "a3" })
    eq(shown(), before, "the pages before, in the turn of the key")
    eq(select(2, shown()) == drawn, true, "engraved once")
    eq(require("notation"):frame().layout == layout, true, "the notes are not laid out again")
    styled({ paper = "letter" })
    eq(shown(), before, "a second change while the pages of the first are laid")
    rest(shown)
    local letter = shown()
    eq({ letter, letter ~= before }, { printed(), true }, "then the pages of the last change")
    styled({ paper = "letter", ["bar-start"] = 12 })
    eq(shown(), letter, "a change that keeps the height of the staff")
    rest(shown)
    local wide = shown()
    eq({ wide, wide ~= letter }, { printed(), true }, "has pages of its own too")
  end
)

test("notation print: lyrics of two voices, and a verse that goes on alone, are on lines of their own", function()
  local layout = page_of({ { "C5/2 D5/2", "E4/2 F4/2" } }, { words = { "la", "le" } })
  local under = layout.measures[1].staves[1]
  for _, ev in ipairs(under) do
    if ev.voice == 2 then ev.lyric = "bass" end
  end
  local tops = {}
  for _, box in ipairs(named(engraved(layout), "text")) do
    tops[box.text] = box[3]
  end
  eq(tops.la, tops.le, "one line for a voice")
  eq(tops.bass - tops.la >= 13, true, "the second voice under it")

  layout = page_of({ "C4/2 C6/2" }, { words = { "one" } })
  layout.measures[1].staves[1][2].source = { lyrics = { "two" } }
  for _, box in ipairs(named(engraved(layout), "text")) do
    tops[box.text] = box[3]
  end
  eq(tops.two - tops.one >= 13, true, "verse 2 under verse 1, where its own note is high")
end)

--- The room from each head to the next in the first system, in staff
--- spaces, and what is engraved.
local function steps(bars, width)
  local boxes, eng = engraved(page_of(bars), width)
  local out, before = {}, nil
  for _, head in ipairs(named(boxes, "notehead")) do
    local middle = (head[2] + head[4]) / 2
    out[#out + 1] = before and (middle - before) / SPACE
    before = middle
  end
  return out, eng
end

test(
  "notation print: a quarter takes 3.5 staff spaces, and each value the ratio of the style more than its half",
  function()
    local room = steps({ "C5/2 C5/4 C5/8 C5/8" }, 4000)
    for i, want in ipairs({ 3.5 * 1.45, 3.5, 3.5 / 1.45 }) do
      T.near(room[i], want, 0.1, "after note " .. i)
    end
  end
)

test("notation print: a bar of sixteenths takes its room from the calm bars of its line", function()
  local calm, busy = "C5/4 C5/4 C5/4 C5/4", ("C#5/16 C5/16 "):rep(8)
  local bars = { calm, busy, calm, calm }
  local loose, eng = steps(bars, 1160)
  eq(#eng.systems, 1, "one line")
  local tight
  tight, eng = steps(bars, 1000)
  eq(#eng.systems, 1, "one line when it is squeezed")
  T.near(tight[1], tight[21], 0.15, "a quarter has the same room in each bar")
  eq(tight[1] < loose[1] - 0.3, true, "the quarters give way")
  T.near(tight[5], loose[5], 0.1, "the sixteenths have only the room that their signs need")
  local boxes = engraved(page_of(bars), 1000)
  eq(least_room(boxes, "accidental", "notehead") >= 0.1, true, "and no sign touches a head")
end)

test("notation print: signs on one line under a staff keep their notes apart", function()
  local layout = page_of({ ("C5/16 "):rep(16) })
  layout.measures[1].marks = {}
  for i = 0, 3 do
    table.insert(layout.measures[1].marks, { kind = "dyn", at = i / 4, value = "sfz", staff = 1 })
    table.insert(layout.measures[1].marks, { kind = "chord", at = 2 + i / 4, value = "F#maj7", staff = 1 })
  end
  local _, eng = engraved(layout, 1600)
  for _, kind in ipairs({ "dyn", "chord" }) do
    local before
    for _, item in ipairs(eng.systems[1].marks) do
      if item.kind == kind then
        eq(not before or item.box[1] > before, true, kind .. " at " .. item.at)
        before = item.box[3]
      end
    end
    eq(before ~= nil, true, kind .. " placed")
  end
end)

test("notation print: a wide dynamic keeps clear of the next one, in its bar and over a barline", function()
  local layout = page_of({ "C5/16 D5/16 E5/8 F5/2.", "r/2. C5/4", "C5/1" })
  for i, places in ipairs({ { 0, 0.25, 0.5 }, { 7 }, { 8 } }) do
    layout.measures[i].marks = {}
    for k, at in ipairs(places) do
      layout.measures[i].marks[k] = { kind = "dyn", at = at, value = "pppp", staff = 1 }
    end
  end
  local _, eng = engraved(layout, 4000)
  local before
  for _, item in ipairs(eng.systems[1].marks) do
    if item.kind == "dyn" then
      eq(not before or item.box[1] - before >= 0.25 * SPACE, true, "at beat " .. item.at)
      before = item.box[3]
    end
  end
  eq(before ~= nil, true, "dynamics placed")
end)

test("notation print: a tempo in the last bar of a line stays inside the page", function()
  local layout = page_of({ "C5/1", "C5/1", "C5/1", "C5/4 r/2." })
  layout.measures[4].marks = { { kind = "tempo", at = 12, value = "Andante molto cantabile q=72", staff = 1 } }
  local _, eng = engraved(layout, 600)
  local found
  for _, sys in ipairs(eng.systems) do
    for _, item in ipairs(sys.marks) do
      if item.kind == "tempo" then
        found = true
        eq(item.box[3] <= 600, true, "ends at " .. item.box[3])
      end
    end
  end
  eq(found, true, "the tempo is placed")
end)

--- Bars of a length of 4 with the events of each staff, `{ start, length }`,
--- in columns: each reaches one unit to both sides, or `reach`.
local function columns(staves, force, reach)
  T.extension("notation")
  local spacing = require("notation.spacing")
  local bar = { start = 0, length = 4, staves = {} }
  for k, evs in ipairs(staves) do
    bar.staves[k] = {}
    for i, ev in ipairs(evs) do
      bar.staves[k][i] = { start = ev[1], length = ev[2], reach = reach and reach[k] }
    end
  end
  local springs = spacing.measure(bar, {
    lead = 2,
    from = 0,
    stop = 0,
    gap = 1,
    tail = 0,
    least = 0,
    unit = function(beats) return 10 * beats ^ 0.5 end,
    reach = function(ev) return 1, ev.reach or 1 end,
  })
  local xs = {}
  spacing.place(springs, force or 1, xs)
  return xs, springs, spacing
end

test("notation spacing: values that cross on two staves take the room of the shorter ones", function()
  local third = 1 / 3
  local triplets, eighths = {}, {}
  for i = 0, 11 do
    triplets[i + 1] = { i * third, third }
  end
  for i = 0, 7 do
    eighths[i + 1] = { i / 2, 0.5 }
  end
  local alone, both = columns({ triplets }), columns({ triplets, eighths })
  T.near(both[#both], alone[#alone], 0.01, "the bar is as wide as its triplets")
end)

test("notation spacing: a wide sign pushes only what is on its own staff", function()
  local quarters = { { 0, 1 }, { 1, 1 }, { 2, 2 } }
  local xs = columns({ quarters, { { 0, 4 } } }, 1, { [2] = 25 })
  T.near(xs[2] - xs[1], 10, 0.01, "the quarter of the other staff stays")
  xs = columns({ quarters, { { 0, 2 }, { 2, 2 } } }, 1, { [2] = 25 })
  T.near(xs[3] - xs[1], 27, 0.01, "the next note of its staff goes on")
end)

test("notation spacing: a line gets the width that it is given, and no less than its signs need", function()
  local xs, busy, spacing = columns({ { { 0, 1 }, { 1, 3 } } }, 1, { 15 })
  T.near(xs[2] - xs[1], 17, 0.01, "the signs of the busy bar")
  local _, calm = columns({ { { 0, 4 } } })
  for _, width in ipairs({ 42, 55, 200 }) do
    local force = spacing.fit({ busy, calm }, width)
    T.near((spacing.place(busy, force)) + (spacing.place(calm, force)), width, 0.02, "a line " .. width .. " wide")
  end
  eq(spacing.fit({ busy, calm }, 5), 0, "no force makes it narrower than its signs")
end)

test("notation print: only the options of the ink change how the notes of a bar are drawn", function()
  local layout = page_of({
    { "C#5/4. D5/16 E5/16 r/2", "B4/2 A4/4 G4/4" },
    "C5+E5/8* D5/8> E5/2.~",
    { "E5/2 C5/2", "D4/2 B4/2" },
    "C5/2 E5/2",
  })
  layout.measures[4].staves[1][2].grace = { { pos = 4, step = 30, letter = 1, octave = 5 } }
  layout.measures[2].staves[1][1].cue = true
  local E, look = require("notation.engrave"), require("notation.look")
  local defaults = require("notation.style").defaults
  local function drawn(values, cache)
    local st = E.style({
      space = SPACE,
      cell = { w = 1, h = 1 },
      ink = "#000000",
      paper = "#ffffff",
      accent = "#000000",
      look = values,
    })
    local eng = E.systems(layout, st, { width = 1200, cache = cache })
    local ops = {}
    for _, placed in ipairs(eng.systems[1].measures) do
      ops[#ops + 1] = E.staff(eng.cache, st, placed.m, placed.p, 1).ops
    end
    return api.json_encode(ops)
  end
  local plain, changed = { generation = 0 }, 0
  drawn(defaults, plain)
  for _, option in ipairs(look.options) do
    local value = type(option.value) == "number" and option.value * 1.5 + 0.5
      or option.choices[1] ~= option.value and option.choices[1]
      or option.choices[2]
    if value and not option.ink then
      local values = setmetatable({ [option.name] = value }, { __index = defaults })
      local fresh_ink = drawn(values, { generation = 0 })
      eq(drawn(values, plain) == fresh_ink, true, option.key .. " draws the notes with the ink that is kept")
      changed = changed + 1
    end
  end
  eq(changed > 30, true, "options tried")
end)

test("notation later: the last thing asked for is done after the work that runs", function()
  T.start()
  T.extension("notation")
  local later, seen = require("notation.later"), {}
  local ask
  function ask(key, during)
    later.ask("tests.later", key, function(pause)
      for _, other in ipairs(during or {}) do
        ask(other)
      end
      pause()
      seen[#seen + 1] = key
    end)
  end
  ask("a", { "b", "c" })
  ask("a")
  eq(#seen, 0, "nothing in the turn of the key")
  T.settle()
  eq(table.concat(seen, " "), "a c", "each once, and the last one last")
  ask("d")
  later.stop("tests.later")
  T.settle()
  eq(table.concat(seen, " "), "a c", "what is stopped is not done")
end)

test("notation print: a new look of a long score is engraved in the window between two keys", function()
  pages_shown()
  T.keys("zp")
  local view = require("notation")
  local function drawn()
    paw.canvas.paint("notation", 1053, 900, { cell = { w = 7.8, h = 17 }, surface = true })
    return view.gui.engraved
  end
  local before = drawn()
  styled({ ["note-spacing"] = 9 })
  eq(drawn() == before, true, "the systems before, in the turn of the key")
  T.settle()
  local after = drawn()
  eq(#after.systems > #before.systems, true, "then more systems, with fewer bars")
  local pauses, bars, staves = 0, #view:frame().layout.measures, #view:frame().layout.staves
  require("notation.engrave").systems(view:frame().layout, after.style, {
    width = 1053,
    pause = function() pauses = pauses + 1 end,
  })
  eq(pauses >= bars + staves * #after.systems, true, "the work can stop in each bar and at each staff")
end)
