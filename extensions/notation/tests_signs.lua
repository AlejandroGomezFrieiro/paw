-- Tests of the signs of the score: each row of `notation.signs` through its
-- popover, the cells, the page and the files, and the keys of a sign. Loaded by
-- tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

--- A clip of two bars open as notation, with a chord of two notes on each
--- beat, one lower and one higher, or of the notes given.
local function song(notes, length)
  T.start()
  local view = T.extension("notation")
  view.value, view.dots, view.voice, view.triplets, view.tuplet = 1, 0, 1, false, nil
  if not notes then
    notes = {}
    for beat = 0, 7 do
      notes[#notes + 1] = T.note(71 + beat % 2 * 3, beat, 1)
      notes[#notes + 1] = T.note(74 + beat % 2 * 3, beat, 1)
    end
  end
  local clip =
    paw.add_part({ name = "Lead" }):add_clip({ start = 0, length = length or 8, name = "tune", notes = notes })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  view:set(nil, 0)
  keys(":only<CR>")
  api.undo_checkpoint()
  return view, clip
end

--- The rows of the notation window at a size, as one text.
local function cells(w, h)
  local text = T.screen(w or 80, h or 24)
  local rect
  for _, r in ipairs(paw.ui.rects) do
    if r.name == "notation" then rect = r end
  end
  local out, row = {}, 0
  for line in (text .. "\n"):gmatch("(.-)\n") do
    if row >= rect.y and row < rect.y + rect.h then out[#out + 1] = line end
    row = row + 1
  end
  return table.concat(out, "\n")
end

local function count_of(text, what)
  local count, at = 0, 1
  while true do
    local from, to = text:find(what, at, true)
    if not from then return count end
    count, at = count + 1, to + 1
  end
end

--- The signs that a score keeps, as text: those of each chord by its beat, and
--- each mark with its place and its end.
local function kept(score)
  local signs = require("notation.signs")
  local D, midi = require("notation.doc"), require("notation.midi")
  local out, frame = {}, D.frame(score)
  local function beat(ref) return ref and string.format("%g", midi.at_of(score, frame, ref) / D.Q) or "" end
  D.each(score, function(ev, _, _, _, at)
    for _, shown in ipairs(ev.kind == "chord" and signs.of(ev) or {}) do
      local set = signs.setting(shown) or {}
      local second = set.second and shown.second or ""
      out[#out + 1] = string.format("%g %s %s", at / D.Q, shown.sign.name, shown.value or "") .. second
    end
  end)
  for _, mark in ipairs(score.marks) do
    local set = mark.set or {}
    local parts = { beat(mark.from), mark.kind, mark.value or "", beat(mark.to) }
    for _, more in ipairs({ set.value or "", set.second or "", set.frame or "", set.away or "", mark.to_staff or "" }) do
      if more ~= "" then parts[#parts + 1] = more end
    end
    out[#out + 1] = table.concat(parts, " ")
  end
  table.sort(out)
  return table.concat(out, "; ")
end

--- The name of each character of the music font.
local GLYPHS = {}
for name, char in pairs(paw.api.smufl("Bravura").glyphs) do
  if not GLYPHS[char] or name < GLYPHS[char] then GLYPHS[char] = name end
end

--- What the engraved page draws: how many of each glyph, text and path.
local function page()
  local out = {}
  for _, op in ipairs(paw.canvas.paint("notation", 900, 500, { glyphs = true }).ops) do
    local what = op[1] == "g" and (GLYPHS[op[5]] or op[5]) or op[1] == "t" and '"' .. op[4] .. '"' or op[1]
    out[what] = (out[what] or 0) + 1
  end
  return out
end

--- The glyphs, texts and paths that a page draws more than another one, by name.
local function added(now, before)
  local out = {}
  for what, count in pairs(now) do
    local drawn = what ~= "r" and not what:find("played at", 1, true)
    if drawn and count > (before[what] or 0) then out[#out + 1] = what end
  end
  table.sort(out)
  return table.concat(out, " ")
end

--- The popover of each kind of sign.
local POPOVER = { note = "a", dynamic = "d", technique = "p" }
local function popover(sign) return sign.form == "span" and "L" or POPOVER[sign.owner] or POPOVER[sign.family] end

local WAYS = {}
for _, way in ipairs({ "notes", "curve", "controller", "tempo", "articulation", "makes", "nothing" }) do
  WAYS[way] = true
end

--- What each sign is on the page and in the files: its name, its glyph of SMuFL, its
--- MusicXML and its LilyPond, read against their manuals. A new row has a line there,
--- and no code writes the file.
local function expected_signs()
  local out = {}
  for line in assert(paw.fs.read("extensions/notation/fixtures/signs.txt")):gmatch("[^\n]+") do
    out[line:match("^%S+")] = line
  end
  return out
end

test("signs: each row is typed, drawn in cells, undone, and read again from its file", function()
  local view, clip = song()
  local _, signs = T.extension("notation", "notation.signs")
  local files = require("notation.sign_files")
  local mx, lily = require("notation.musicxml"), require("notation.lilypond")
  local empty, state = {}, api.undo_current()
  for _, ascii in ipairs({ false, true }) do
    paw.opt.ascii = ascii
    empty[ascii] = cells()
  end
  local bare, expected, rows = page(), expected_signs(), {}
  for _, sign in ipairs(signs.list()) do
    local what = sign.name .. ": "
    for _, word in ipairs(sign.words) do
      eq(signs.named(word, sign) == sign, true, what .. "`" .. word .. "` is its word only")
    end
    eq(WAYS[sign.plays.way], true, what .. "a way to play it")
    keys("<localleader>" .. popover(sign) .. sign.words[1] .. "<CR>")
    local score = view.score_of(clip:get())
    local written = kept(score)
    eq(written:find(sign.text or sign.name, 1, true) ~= nil or sign.keep ~= nil, true, what .. "written: " .. written)
    local shown = signs.with(sign)
    for _, ascii in ipairs({ false, true }) do
      paw.opt.ascii = ascii
      local drawn = signs.cell(shown, ascii) .. (ascii and sign.cell.ascii_fill or sign.cell.fill or "")
      local now = cells(80, sign.octaves == -2 and 40 or 24)
      eq(count_of(now, drawn) > count_of(empty[ascii], drawn), true, what .. "`" .. drawn .. "` in the cells\n" .. now)
    end
    local text = mx.write({ { name = "Lead", score = score } }, {})
    local again = assert(mx.parse(text))
    eq(kept(again.parts[1].score), written, what .. "read again from MusicXML")
    eq(mx.skipped_text(again), nil, what .. "with nothing left out")
    local source = lily.write({ { name = "Lead", score = score } }, {})
    local forms = {}
    for _, stop in ipairs(sign.form == "span" and { false, true } or { false }) do
      for _, form in ipairs({ files.lily(shown, stop) }) do
        if form ~= "" then
          forms[#forms + 1] = form
          eq(
            source:find(form:gsub("%s+$", ""), 1, true) ~= nil,
            true,
            what .. "`" .. form .. "` in LilyPond\n" .. source
          )
        end
      end
    end
    local element = sign.xml and sign.xml.parent .. " " .. files.xml(shown) or "-"
    if sign.form == "span" then element = element .. " " .. files.xml(shown, nil, true) end
    if sign.xml and sign.xml.low then
      element = sign.xml.parent .. " " .. files.xml(shown, sign.xml.low) .. " " .. files.xml(shown, sign.xml.high)
    end
    local line = table.concat({ sign.name, added(page(), bare), element, table.concat(forms, " ") }, " | ")
    rows[#rows + 1] = line
    keys("u")
    eq(api.undo_current(), state, what .. "one u undoes it")
    eq(kept(view.score_of(clip:get())), "", what .. "and nothing of it is left")
  end
  for _, line in ipairs(rows) do
    eq(line, expected[line:match("^%S+")], "the page, MusicXML and LilyPond, as fixtures/signs.txt has them")
  end
end)

--- The signs that the clip keeps, as `kept` writes them.
local function signs_of(view, clip) return kept(view.score_of(clip:get())) end

--- Each row: the keys on eight chords of a beat each with the cursor on the
--- first, what is kept then, what is said, and what is kept after one `u`.
for _, case in ipairs({
  { { "\\af3<CR>", "]a+" }, "0 finger 4", "finger 4", "0 finger 3" },
  { { "\\af3<CR>", "]a9+" }, "0 finger 3", "finger 3 is the last one" },
  { { "\\aaccent<CR>", "]a+" }, "0 marcato ", nil, "0 accent " },
  { { "\\dmf<CR>", "]a-" }, "0 dynamic mp ", nil, "0 dynamic mf " },
  { { "\\L8va<CR>", "]a+" }, "0 line quindicesima 4", nil, "0 line ottava 4" },
  { { "\\aup<CR>", "]ax" }, "", nil, "0 up_bow " },
  { { "2\\aup<CR>", "]ax", "]a." }, "", nil, "1 up_bow " },
  { { "3\\aup<CR>" }, "0 up_bow ; 1 up_bow ; 2 up_bow ", "up on 3 chords", "" },
  { { "vl\\Lped<CR>" }, "0 line pedal 2", "ped over 2 beats", "" },
  { { "vl\\atr<CR>" }, "0 trill ; 1 trill ", nil, "" },
  { { "\\atr<CR>", "ll." }, "0 trill ; 2 trill ", nil, "0 trill " },
  { { "\\Lgliss<CR>" }, "0 line glissando 1", nil, "" },
  { { "vlg(", "]ax" }, "", nil, "0 slur  1.999" },
  { { ":2notation.sign breath<CR>" }, "4 breath ; 5 breath ; 6 breath ; 7 breath ", nil, "" },
  { { "\\aup<CR>", "]ax", "l." }, "", "the cursor is on no sign: ]a goes to the next one" },
  { { ":g/b4/notation.sign up<CR>" }, "0 up_bow ; 2 up_bow ; 4 up_bow ; 6 up_bow ", "up on 4 chords", "" },
  { { "qa\\aup<CR>wq", "2@a" }, "0 up_bow ; 1 up_bow ; 2 up_bow " },
  { { "\\aup<CR>", "\\aoff<CR>" }, "", nil, "0 up_bow " },
  { { "\\aup<CR>", "]alx" }, "0 up_bow ", nil, "0 up_bow " },
  { { "\\atr flat<CR>" }, "0 trill flat", "tr flat on 1 chord", "" },
  { { "\\atr<CR>", "]a}", "}" }, "0 trill natural", "trill, accidental natural", "0 trill flat" },
  { { "\\atr b<CR>", "]a{" }, "0 trill ", "trill", "0 trill flat" },
  { { "\\atr b<CR>", "]a+" }, "0 mordent ", nil, "0 trill flat" },
  { { "\\afermata 2<CR>", "]a}" }, "0 fermata 2.25", "a pause, held, times as long 2.25", "0 fermata 2" },
  { { "\\afermata<CR>", "]a}", "." }, "0 fermata 2.25", nil, "0 fermata 2" },
  { { "\\afermata<CR>", "]a:notation.sign-move 2<CR>" }, "0 fermata ", "a pause, held, times as long 1.75: +2" },
  { { "\\ppizz<CR>" }, "0 technique pizz. ", "pizz." },
  { { "vlg(", "0", "vl:notation.cresc<CR>", "0", "\\Loff<CR>" }, "", nil },
  {
    { "v3l\\L8vb<CR>", "0", "2l", "vl\\L8va<CR>" },
    "0 line ottava_bassa 2; 2 line ottava 4",
    nil,
    "0 line ottava_bassa 4",
  },
}) do
  test("signs: " .. table.concat(case[1], " ") .. " on eight chords", function()
    local view, clip = song()
    for _, typed in ipairs(case[1]) do
      keys((typed:gsub("\\", "<localleader>")))
    end
    eq(signs_of(view, clip), case[2], "what is kept")
    if case[3] then eq(T.last_message(), case[3], "what is said") end
    if case[4] then
      keys("u")
      eq(signs_of(view, clip), case[4], "after one u")
    end
  end)
end

test("signs: ]a and [a go through the signs of the staff in time, and say each", function()
  local view = song()
  keys("<localleader>dmf<CR><localleader>aup<CR>3l<localleader>atr<CR>0")
  local said = {}
  for _, key in ipairs({ "]a", "]a", "]a", "]a", "[a", "2[a" }) do
    keys(key)
    said[#said + 1] = view.beat .. " " .. T.last_message()
  end
  eq(said, {
    "0 up bow",
    "0 moderately loud",
    "3 trill",
    "3 no sign after this one on the staff",
    "0 moderately loud",
    "0 up bow",
  }, "what each says")
end)

test("signs: } and { move a sign half a space up and down", function()
  local view, clip = song()
  keys("<localleader>af3<CR>]a}}}{")
  local signs = require("notation.signs")
  local moved = signs.of(view.score_of(clip:get()).measures[1].voices[1].events[1])[1]
  eq({ moved.value, moved.away }, { "3", 2 }, "two half spaces up")
end)

test("signs: K tells of the sign until a motion goes back to the note", function()
  local view = song()
  keys("<localleader>af3<CR>]aK")
  eq(T.hover_text():find("Sign  finger", 1, true) ~= nil, true, T.hover_text())
  keys("<Esc>l")
  eq(view:sign_here(), nil, "a motion leaves the sign")
  keys("K")
  eq(T.hover_text():find("Sign  ", 1, true), nil, "and K is of the note")
  keys("<Esc><localleader>afermata<CR>]aK")
  eq(T.hover_text():find("the song does not wait yet", 1, true) ~= nil, true, "of a fermata\n" .. T.hover_text())
end)

test("signs: a sign with no row keeps its name, shows it, and x takes it away", function()
  local view, clip = song()
  local signs = require("notation.signs")
  signs.registry:put("growl", {
    form = "point",
    owner = "note",
    family = "string",
    words = { "growl" },
    says = "growl",
    page = { at = "over", glyph = "pluckedSnapPizzicatoAbove" },
    cell = { sign = "@", ascii = "@" },
    xml = { parent = "technical", element = "other-technical", text = "growl" },
    lily = { after = "^\\markup growl" },
    plays = { way = "nothing" },
  })
  keys("<localleader>agrowl<CR>")
  signs.registry:remove("growl")
  view.cache = nil
  eq(signs_of(view, clip), "0 growl ", "the data stays")
  eq(cells():find("growl", 1, true) ~= nil, true, "its name is in the cells\n" .. cells())
  keys("]ax")
  eq(signs_of(view, clip), "", "x takes it away")
end)

test("signs: a technique has a cut mark where the next one leaves it no room", function()
  local view = song()
  keys("<localleader>pcon sord.<CR>")
  view:set(nil, 1)
  keys("<localleader>psul pont.<CR>")
  local drawn = cells()
  eq(drawn:find("con… sul pont.", 1, true) ~= nil, true, "both are read:\n" .. drawn)
end)

test("signs: a name that belongs to another popover says where it goes", function()
  song()
  for _, case in ipairs({
    { "a8va", "`8va` goes with \\L, :notation.line" },
    { "Lup", "`up` goes with \\a, :notation.sign" },
    { "astacato", "`stacato` is no sign: the nearest is staccato" },
    { "atr up", "tr takes flat, natural, sharp" },
    { "afermata 99", "fermata takes 1 to 8" },
    { "azzz", "`zzz` is no sign for this place: <Tab> lists them" },
  }) do
    keys("<localleader>" .. case[1])
    eq(paw.ui.prompt().note, case[2], case[1])
    keys("<Esc>")
  end
end)

--- The steps from the bottom line that the chords of the first bar are
--- drawn at, and the pitches that they sound.
local function places(view, clip)
  local drawn, heard = {}, {}
  for _, ev in ipairs(view:layout().measures[1].staves[1]) do
    drawn[#drawn + 1] = ev.notes and ev.notes[1].pos
  end
  for _, n in ipairs(clip:notes()) do
    if n.start < 4 then heard[#heard + 1] = n.pitch end
  end
  return drawn, heard
end

test("signs: under 8va the notes are drawn an octave lower and sound the same", function()
  local view, clip = song({ T.note(84, 0, 1), T.note(86, 1, 1), T.note(72, 2, 1), T.note(74, 3, 1) }, 4)
  local before, pitches = places(view, clip)
  keys("vl<localleader>L8va<CR>")
  local drawn, heard = places(view, clip)
  eq(drawn, { before[1] - 7, before[2] - 7, before[3], before[4] }, "the two notes of the line")
  eq(heard, pitches, "the pitches")
end)

for _, line in ipairs({ { "8va", 1 }, { "8vb", -1 } }) do
  test("signs: the cursor and note entry are where they are written under " .. line[1], function()
    local view, clip = song({ T.note(72 + 12 * line[2], 0, 1), T.note(72 + 12 * line[2], 1, 1) }, 4)
    keys("<localleader>L" .. line[1] .. "<CR>")
    local low = cells(80, 40)
    view:set(nil, 0)
    keys("k")
    cells(80, 40)
    keys("j")
    eq(cells(80, 40), low, "k and j come back to the same place")
    local head = view:layout().measures[1].staves[1][1].notes[1]
    eq(view.step, head.step, "the cursor is on the note as it sounds")
    keys("2l")
    eq(
      cells(80, 40):find("▄▄[ ─]+▄▄[ ─]+▄▄") ~= nil,
      true,
      "drawn in the row of the notes\n" .. cells(80, 40)
    )
    keys("id<Esc>")
    local pitch
    for _, n in ipairs(clip:notes()) do
      if n.start == 2 then pitch = n.pitch end
    end
    eq(pitch, 74 + 12 * line[2], "d is the D next to the cursor, in the octave that sounds")
  end)
end
