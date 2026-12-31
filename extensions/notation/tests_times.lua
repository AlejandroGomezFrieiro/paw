-- Tests of the marks of a clip through the edits of the clip: a cut, a
-- join, a move of bars. Loaded by tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

local BARS = 8

--- A part with a clip of eight bars of quarter notes, open as notation, with
--- the marks that `lines` write.
local function song(lines)
  T.fresh()
  if not paw.ext.loaded.notation then paw.ext.load("extensions/notation") end
  local view = require("notation")
  local notes = {}
  for beat = 0, BARS * 4 - 1 do
    notes[#notes + 1] = T.note(60 + beat % 8, beat, 1)
  end
  local part = paw.add_part({ name = "Lead" })
  local clip = part:add_clip({ start = 0, length = BARS * 4, name = "tune", notes = notes })
  paw.opt.ripple = "off"
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  for _, line in ipairs(lines) do
    keys(line .. "<CR>")
  end
  paw.ui.focus("arrange")
  api.undo_checkpoint()
  return part, clip, view
end

local LINES = {
  ":1notation.dyn p",
  ":2,5notation.slur",
  ":3notation.key D",
  ":4,6notation.cresc",
  ":7notation.dyn f",
  ":7notation.text dolce",
  ":8notation.bar ||",
}

--- What the full score prints for an instrument, the first by default: each
--- mark, change of the key and barline by its bar.
local function page(instrument)
  local P = require("notation.parts")
  local sc = P.scores(P.instruments())[instrument or 1].score
  local index, out, key = {}, {}, 0
  for i, m in ipairs(sc.measures) do
    index[m.id] = i
    if m.key and m.key.fifths ~= key then
      key = m.key.fifths
      out[#out + 1] = { i, "key " .. key }
    end
    if m.barline then out[#out + 1] = { i, m.barline } end
  end
  for _, mk in ipairs(sc.marks) do
    local to = mk.to and "-" .. index[mk.to.measure] or ""
    out[#out + 1] = { index[mk.from.measure], (mk.value or mk.kind) .. to }
  end
  table.sort(out, function(a, b)
    if a[1] ~= b[1] then return a[1] < b[1] end
    return a[2] < b[2]
  end)
  for i, item in ipairs(out) do
    out[i] = item[1] .. ":" .. item[2]
  end
  return table.concat(out, " ")
end

--- The levels that the page of a clip alone shows: "p@0 f@12".
local function levels(clip)
  local sc, out = require("notation").score_of(clip:get()), {}
  for _, mk in ipairs(sc.marks) do
    if mk.kind == "dynamic" then out[#out + 1] = mk.value .. "@" .. require("notation.midi").beat_of(sc, mk.from) end
  end
  return table.concat(out, " ")
end

local WHOLE = "1:p 2:slur-5 3:key 2 4:cresc-7 7:dolce 7:f 8:||"

test("a clip that S cuts prints as before, with the level that holds in the right clip", function()
  local part, clip, view = song(LINES)
  local before = clip.meta.notation
  eq(page(), WHOLE, "before")
  for _, beat in ipairs({ 8, 16, 18 }) do
    paw.cursor.set_beat(beat)
    keys("S")
    local bars = {}
    for i, c in ipairs(part:clips()) do
      bars[i] = #view.score_of(c:get()).measures
    end
    eq(bars, { math.ceil(beat / 4), BARS - math.floor(beat / 4) }, "the bars on the page of each clip")
    eq(page(), WHOLE, "cut at beat " .. beat)
    eq(levels(part:clips()[2]):match("^%S+"), beat == 18 and "p@-2" or "p@0", "the level in the right clip")
    keys("0J")
    eq(page(), WHOLE, "joined again")
    eq(clip.meta.notation, before, "the marks of the start")
  end
end)

test("a clip after a change of the meter has its signs in its own bars", function()
  song({ ":timesig 3/4 at 3", unpack(LINES) })
  eq(page(), WHOLE, "before")
  paw.cursor.set_beat(17)
  keys("S")
  eq(page(), WHOLE, "cut at bar 6")
  local low = paw.add_part({ name = "Low" })
  for _, start in ipairs({ 17, 23 }) do
    local marks = { { id = "k1", kind = "dynamic", value = "p", at = 0 } }
    low:add_clip({ start = start, length = 3, notes = { T.note(40, 0, 3) }, meta = { notation = { marks = marks } } })
  end
  paw.flush()
  eq(page(2), "3:key 2 6:p 8:p 8:||", "an instrument that comes in at bar 6")
end)

test("a clip that starts inside a bar is on the page from that bar to the level at its end", function()
  local part = song({ ":1notation.dyn p" })
  local clip = part:add_clip({ start = 34, length = 6, notes = { T.note(60, 0, 2), T.note(62, 2, 4) } })
  local function level(id, value, at) return { id = id, kind = "dynamic", value = value, at = at } end
  api.clip_set(clip.id, "meta", { notation = { marks = { level("k1", "f", 0), level("k2", "pp", 6) } } })
  paw.flush()
  eq(page(), "1:p 9:f 11:pp", "the levels")
  local P = require("notation.parts")
  eq(#P.scores(P.instruments())[1].score.measures[9].voices > 0, true, "and the notes of its first bar")
end)

test("an edit of the marks of a clip that was cut keeps what comes from the clip before", function()
  for _, row in ipairs({
    { ":5notation.text sotto", "1:p 2:slur-5 3:key 2 4:cresc-7 5:sotto 7:dolce 7:f 8:||" },
    { ":5notation.dyn mf", "1:p 2:slur-5 3:key 2 4:cresc-7 5:mf 7:dolce 7:f 8:||" },
    { ":7notation.dyn off", "1:p 2:slur-5 3:key 2 4:cresc-7 7:dolce 8:||" },
    { ":5notation.key off", "1:p 2:slur-5 3:key 2 4:cresc-7 7:dolce 7:f 8:||" },
  }) do
    local part, _, view = song(LINES)
    paw.cursor.set_beat(16)
    keys("S")
    view:edit(part:clips()[2])
    keys(row[1] .. "<CR>")
    eq(page(), row[2], row[1])
    paw.ui.focus("arrange")
    keys("0J")
    eq(page(), row[2], row[1] .. ", and J")
  end
end)

test("bars that move take the signs that hold in them", function()
  local _, clip = song(LINES)
  local before = clip.meta.notation
  for _, row in ipairs({
    { ":3,4m! 8<CR>", "1:p 2:slur-3 3:cresc-5 3:key 2 5:dolce 5:f 6:p 6:slur-7 7:cresc-7 8:f 8:||" },
    { ":7,8m! 5<CR>", "1:p 2:slur-4 3:key 2 4:cresc-4 5:dolce 5:f 6:|| 7:cresc-8 7:p 7:slur-7" },
    { ":3,4d!<CR>", "1:p 2:slur-3 3:cresc-5 3:key 2 5:dolce 5:f 6:||" },
    { ":5d!<CR>", "1:p 2:slur-4 3:key 2 4:cresc-6 6:dolce 6:f 7:||" },
    { ":3,6d!<CR>", "1:p 2:slur-2 3:dolce 3:f 3:key 2 4:||" },
  }) do
    keys(row[1])
    eq(page(), row[2], row[1])
    keys("u")
    eq(page(), WHOLE, row[1] .. " and u")
    eq(clip.meta.notation, before, "the marks after u")
  end
end)

--- The tempo lane: "beat:bpm" for each point, with "/" for one that slopes.
local function tempo()
  local out = {}
  for _, p in ipairs(paw.tempolane.points()) do
    out[#out + 1] = string.format("%g:%g%s", p.beat, p.bpm, p.ramp and "/" or "")
  end
  return table.concat(out, " ")
end

test("a rit. that was cut is one rit. after a join, and follows the tempo before it", function()
  local after = {}
  for i, cut in ipairs({ false, true }) do
    local part, clip, view = song({ ":2notation.tempo Largo q=60", ":3,5notation.tempo rit." })
    if cut then
      paw.cursor.set_beat(16)
      keys("S")
      view:edit(part:clips()[2])
    end
    keys(":6notation.tempo Allegro q=140<CR>")
    if cut then
      paw.ui.focus("arrange")
      keys("0J")
    end
    view:edit(clip)
    keys(":2notation.tempo Lento q=40<CR>")
    after[i] = { tempo(), page() }
  end
  eq(after[2], after[1], "as in a clip that was not cut")
end)

test("a tempo mark in a clip that is cut writes the tempo once", function()
  local part, _, view = song({ ":2notation.tempo Largo q=60", ":3,5notation.tempo rit.", ":6notation.tempo a tempo" })
  local before = tempo()
  paw.cursor.set_beat(10)
  keys("S")
  view:edit(part:clips()[2])
  keys(":8notation.tempo Presto q=180<CR>")
  eq(tempo(), before .. " 28:180", "the marks before keep their tempo")
  view:edit(part:clips()[1])
  keys(":3notation.tempo off<CR>")
  eq(tempo(), "0:120 4:60 20:60 28:180", "the rit. of both halves goes")
  eq(page(), "2:Largo q=60 6:a tempo 8:Presto q=180", "and it is on no page")
end)

test("a tempo mark in both halves of a clip that is cut is named once", function()
  local part, _, view = song({ ":2notation.tempo Largo q=60", ":3,5notation.tempo rit." })
  paw.cursor.set_beat(10)
  keys("S")
  view:edit(part:clips()[1])
  keys(":tempo 100 at 3<CR>:2notation.tempo Adagio q=50<CR>")
  eq(paw.ui.message.text:match("; (.*)"), "the rit. at 3.1.00 keeps the tempo that you gave it", "the message")
end)

test("the page of a cut clip has the value of a mark that a script changed in the table of the clip", function()
  local part = song(LINES)
  paw.cursor.set_beat(8)
  keys("S")
  local clip = part:clips()[2]
  eq(levels(clip), "p@0 f@16", "before")
  local got = clip:get()
  for _, mk in ipairs(got.meta.notation.marks) do
    if mk.value == "p" then mk.value = "mf" end
  end
  clip.meta = got.meta
  paw.flush()
  eq(levels(clip), "mf@0 f@16", "after")
end)

--- What each tuplet that a clip keeps is, and where: "5@0 7@4".
local function tuplets(clip)
  local out = {}
  for i, tp in ipairs(clip.meta.notation.tuplets or {}) do
    out[i] = string.format("%d@%.4g", tp.n or 0, tp.start)
  end
  return table.concat(out, " ")
end

test("a tuplet goes with its notes through a cut, an edit of the right clip and a join", function()
  T.extension("musicops")
  local FIVE, SEVEN = "i=8<C-t><C-u>5<CR>cdefg<Esc>", "i=8<C-t><C-u>7<CR>cdefgab<Esc>"
  local five, seven = "5{e C4 e D4 e E4 e F4 e G4}", "7{e C4 e D4 e E4 e F4 e G4 e A4 e B4}"
  local left = five .. " " .. seven .. " | "
  for _, row in ipairs({
    { "nothing", "", seven .. " " .. five, "7@4 5@6" },
    { "a note goes up", "2+", seven:gsub("C4", "D4") .. " " .. five, "7@4 5@6" },
    {
      "all is half as fast",
      "",
      "7{q C4 q D4 q E4 q F4 q G4 q A4 q B4} | 5{q C4 q D4 q E4 q F4 q G4}",
      "7@4 5@8",
      4,
      "gzDic",
    },
    {
      "a cut in a tuplet, and a note goes up",
      "w2+",
      "7{e C4 s. D4 tr e F#4 e Fn4 e G4 e A4 e B4} " .. five,
      "7@4 5@6",
      4.5,
    },
    { "the 7 goes", "dit", "hr " .. five, "5@6" },
    { "the 7 is a 5", "dit" .. FIVE, five .. " " .. five, "5@4 5@6" },
  }) do
    local what, edit, want, kept, cut = row[1], row[2], row[3], row[4], row[5] or 4
    local part, clip, view = song({})
    clip:set_notes({})
    clip.length = 8
    view:edit(clip)
    paw.ui.focus("notation")
    view.value, view.dots, view.voice, view.triplets, view.tuplet = 1, 0, 1, false, nil
    for i, typed in ipairs({ FIVE, SEVEN, SEVEN, FIVE }) do
      view:set(35, 2 * i - 2)
      keys(typed)
    end
    local function press(beat, key)
      paw.ui.focus("arrange")
      paw.cursor.set_part(part)
      paw.cursor.set_beat(beat)
      keys(key)
    end
    press(cut, "S")
    local right = part:clips()[2]
    if cut == 4 then
      eq({ tuplets(part:clips()[1]), tuplets(right) }, { "5@0 7@2", "7@0 5@2" }, what .. ": each clip has its own")
    end
    view:edit(right)
    paw.ui.focus("notation")
    view:set(35, 0)
    keys(edit)
    if row[6] then press(cut, row[6]) end
    press(0, "J")
    clip = part:clips()[1]
    view:edit(clip)
    eq(T.notation_written(view), left .. want, what .. ": the page")
    eq(tuplets(clip), "5@0 7@2 " .. kept, what .. ": what the clip keeps")
    paw.ui.focus("notation")
    view:set(35, 0)
    keys("2+")
    eq(tuplets(clip), "5@0 7@2 " .. kept, what .. ": what it keeps after an edit")
  end
end)

test("the manifest names each dynamic that holds until the next one", function()
  local midi = require("notation.midi")
  local holding = {}
  for name in pairs(midi.DYNAMICS) do
    holding[#holding + 1] = name
  end
  for name, moment in pairs(midi.MOMENTS) do
    if moment.after then holding[#holding + 1] = name end
  end
  table.sort(holding)
  local named = paw.util.copy(paw.meta.keys:get("notation").times.marks.holds.items.value)
  table.sort(named)
  eq(named, holding)
end)
