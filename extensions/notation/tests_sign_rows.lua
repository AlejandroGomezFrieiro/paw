-- Tests of the shape of a row of `notation.signs` and of what its signs do in a
-- score: the values, the owners, the rests, the staves and the files. Loaded by
-- tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

--- A clip of `length` beats open as notation, with the notes given.
local function song(notes, length, clef)
  T.start()
  local view = T.extension("notation")
  view.value, view.dots, view.voice, view.triplets, view.tuplet = 1, 0, 1, false, nil
  local clip = paw.add_part({ name = "Lead" }):add_clip({ start = 0, length = length, name = "tune", notes = notes })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  if clef then paw.commands.exec("notation.clef " .. clef) end
  view:set(nil, 0)
  keys(":only<CR>")
  api.undo_checkpoint()
  return view, clip
end

--- A note of a beat at each beat, of the pitches given.
local function line(...)
  local notes = {}
  for i, pitch in ipairs({ ... }) do
    notes[i] = T.note(pitch, i - 1, 1)
  end
  return notes
end

--- The four hard signs. Each: its row, or the name of a row of the table, its
--- values, its LilyPond before and after its first note and after its last one, and
--- its element of MusicXML, with that of its end.
local HARD = {
  {
    name = "volta",
    row = {
      form = "span",
      owner = "song",
      family = "repeat",
      words = { "volta" },
      says = "a volta",
      value = { kind = "number", what = "volta", least = 1, most = 9, usual = 1 },
      second = { kind = "number", what = "times", least = 1, most = 9, usual = 1 },
      page = { at = "line", stroke = "solid", hook = true, text = "{}." },
      cell = { sign = "┌{}.", ascii = "[{}.", fill = "─", stop = "┐", ascii_fill = "-", ascii_stop = "]" },
      xml = {
        parent = "barline",
        element = "ending",
        attributes = 'number="{}" type="start"',
        stop = 'number="{}" type="stop"',
      },
      lily = { before = "\\volta {} { ", stop_later = " }" },
      plays = { way = "makes", by = "second" },
    },
    set = { value = 2, second = 3 },
    lily = { "\\volta 2 { ", " }" },
    xml = { '<ending number="2" type="start"/>', '<ending number="2" type="stop"/>' },
  },
  {
    name = "repeat",
    row = {
      form = "span",
      owner = "song",
      family = "repeat",
      words = { "repeat" },
      says = "a repeat",
      value = { kind = "number", what = "times", least = 2, most = 9, usual = 2 },
      page = { at = "line", stroke = "none", glyph = "repeatLeft", stop = "repeatRight" },
      cell = { sign = "║:", ascii = "|:", fill = " ", stop = ":║", ascii_fill = " ", ascii_stop = ":|" },
      xml = {
        parent = "barline",
        element = "repeat",
        attributes = 'direction="forward"',
        stop = 'direction="backward" times="{}"',
      },
      lily = { before = "\\repeat volta {} { ", stop_later = " }" },
      plays = { way = "makes", by = "value" },
    },
    set = { value = 3 },
    lily = { "\\repeat volta 3 { ", " }" },
    xml = { '<repeat direction="forward"/>', '<repeat direction="backward" times="3"/>' },
  },
  {
    name = "direction",
    row = {
      form = "point",
      owner = "song",
      family = "direction",
      words = { "direction" },
      says = "a direction",
      value = { kind = "text", what = "words", usual = "", frame = "box" },
      page = { at = "words", side = "above" },
      cell = { sign = "{}", ascii = "{}" },
      xml = { parent = "direction", element = "words", text = "{}" },
      lily = { after = "^\\markup {}" },
      plays = { way = "nothing" },
    },
    set = { value = 'Allegro & "vivo"', frame = "circle" },
    lily = { '^\\markup \\circle "Allegro & \\"vivo\\""', "" },
    xml = { '<words enclosure="circle">Allegro &amp; &quot;vivo&quot;</words>' },
  },
  {
    name = "fermata",
    set = { second = 2.5 },
    lily = { "\\fermata", "" },
    xml = { "<fermata/>" },
  },
  {
    name = "glissando",
    set = {},
    lily = { "\\glissando", "" },
    xml = { '<glissando type="start" line-type="wavy">gliss.</glissando>', '<glissando type="stop" line-type="wavy"/>' },
  },
}

for _, case in ipairs(HARD) do
  test("signs: a row holds a " .. case.name .. " with its values, in both files and in the song", function()
    T.start()
    paw.add_part({ name = "Lead" }):add_clip({ start = 16, length = 16 })
    local _, signs = T.extension("notation", "notation.signs")
    local files = require("notation.sign_files")
    if case.row then signs.registry:put(case.name, case.row) end
    local sign = signs.get(case.name)
    local shown = signs.with(sign, case.set)
    local span = sign.form == "span"
    local before, after, later = files.lily(shown)
    local lily = { before .. after .. later }
    before, after, later = files.lily(shown, true)
    lily[2] = span and before .. after .. later or ""
    local xml = { files.xml(shown), span and files.xml(shown, nil, true) or nil }
    local set = signs.setting(shown) or {}
    local mark = signs.song_mark(shown, span and 8 or nil)
    paw.marks.add(16, mark)
    keys(":5,8m! 1<CR>")
    local moved = paw.marks.list({ kind = "score." .. case.name })[1]
    local again, length = signs.of_song(moved)
    if case.row then signs.registry:remove(case.name) end
    eq(lily, case.lily, "LilyPond")
    eq(xml, case.xml, "MusicXML")
    eq(set, case.set, "what a mark keeps")
    eq({ moved.beat, length }, { 0, span and 8 or nil }, "the mark of the song goes with its bars")
    eq(signs.setting(again) or {}, case.set, "with its values")
  end)
end

--- What a score keeps of its signs and lines: those of the chords by their beat, and
--- each mark with its ends, its values and the staff of its end. A slur ends at the
--- beat of its last note.
local function kept(score)
  local signs = require("notation.signs")
  local D, midi = require("notation.doc"), require("notation.midi")
  local frame, out = D.frame(score), {}
  local function beat(ref) return string.format("%g", midi.at_of(score, frame, ref) / D.Q) end
  local function values(name, set)
    set = set or {}
    return table.concat({ name, set.value or "-", set.second or "-", set.away or 0 }, " ")
  end
  D.each(score, function(ev, _, _, _, at)
    for _, shown in ipairs(ev.kind == "chord" and signs.of(ev) or {}) do
      out[#out + 1] = string.format("%g ", at / D.Q) .. values(shown.sign.name, signs.setting(shown))
    end
  end)
  for _, mark in ipairs(score.marks) do
    local last = mark.kind == "slur" and beat(mark.to):match("^%d+") or mark.to and beat(mark.to)
    local span = last and beat(mark.from) .. ".." .. last or "rest " .. beat(mark.from)
    out[#out + 1] = span .. " " .. values(mark.value or mark.kind, mark.set) .. (mark.to_staff and " cross" or "")
  end
  table.sort(out)
  return table.concat(out, "; ")
end

--- Type keys with `\` for the local leader.
local function type_keys(list)
  for _, typed in ipairs(list) do
    keys((typed:gsub("\\", "<localleader>")))
  end
end

local PIANO =
  { T.note(76, 0, 1), T.note(77, 1, 1), T.note(79, 2, 2), T.note(48, 0, 1), T.note(50, 1, 1), T.note(52, 2, 2) }
local GAPS = { T.note(72, 0, 1), T.note(74, 1, 1), T.note(76, 3, 1), T.note(72, 8, 4) }

--- Each row: the notes and the length of a clip, its clef, the keys, what the score
--- keeps, and words of its LilyPond.
local FILES = {
  { "a fermata on a rest", GAPS, 12, nil, { "2l\\afermata<CR>" }, "rest 2 fermata - - 0", { "r4\\fermata" } },
  { "a breath on a rest", GAPS, 12, nil, { "2l\\abreath<CR>" }, "rest 2 breath - - 0", { "r4 \\breathe" } },
  { "a fermata on an empty bar", GAPS, 12, nil, { "4l\\afermata<CR>" }, "rest 4 fermata - - 0", { "R1*4/4\\fermata" } },
  {
    "a technique on a rest",
    GAPS,
    12,
    nil,
    { "2l\\ppizz<CR>" },
    "rest 2 pizz. - - 0",
    { 'r4^\\markup { \\italic "pizz." }' },
  },
  { "a trill with a flat", GAPS, 12, nil, { "\\atr flat<CR>" }, "0 trill - flat 0", { "\\flat" } },
  {
    "a trill line with a sharp",
    GAPS,
    12,
    nil,
    { "\\Ltr~ sharp<CR>" },
    "0..4 trill_line - sharp 0",
    { "\\sharp", "\\startTrillSpan" },
  },
  { "a slide to the other staff", PIANO, 4, "grand", { "\\Lgliss staff=2<CR>" }, "0..1 glissando - - 0 cross", {} },
  { "a slur to the other staff", PIANO, 4, "grand", { "\\Lslur staff=2<CR>" }, "0..1 slur - - 0 cross", {} },
  {
    "a breath at the end of a slur",
    GAPS,
    12,
    nil,
    { "vlg(", "l\\abreath<CR>" },
    "0..1 slur - - 0; 1 breath - - 0",
    { ") \\breathe" },
  },
}

for _, case in ipairs(FILES) do
  test("signs: " .. case[1] .. " is written by keys, undone, and read again from its file", function()
    local view, clip = song(case[2], case[3], case[4])
    type_keys(case[5])
    local mx, lily = require("notation.musicxml"), require("notation.lilypond")
    local score = view.score_of(clip:get())
    eq(kept(score), case[6], "what the score keeps")
    local again = assert(mx.parse(mx.write({ { name = "Lead", score = score } }, {})))
    local source = lily.write({ { name = "Lead", score = score } }, {})
    for _, words in ipairs(case[7]) do
      eq(source:find(words, 1, true) ~= nil, true, "`" .. words .. "` in\n" .. source)
    end
    eq(kept(again.parts[1].score), case[6], "read again from MusicXML")
    eq(mx.skipped_text(again), nil, "with nothing left out")
    keys("u")
    eq(kept(view.score_of(clip:get())):find(case[6], 1, true), nil, "one u takes the last sign away")
  end)
end

--- What the page draws, by name and in the order of time: the box of each sign,
--- dynamic and line as `{ left, top, right, bottom }` in px, the slurs as their
--- ends, and `heads` as places.
local function drawing(view)
  local skyline = require("notation.skyline")
  local out = { heads = {}, slurs = {} }
  paw.canvas.paint("notation", 1000, 600, { cell = { w = 7.8, h = 17 } })
  local function put(name, box)
    out[name] = out[name] or {}
    table.insert(out[name], box)
  end
  for _, sys in ipairs(view.gui.engraved.systems) do
    for _, item in ipairs(sys.marks) do
      local l, t, r, b = skyline.bounds(item.ink.shape)
      if l then put(item.kind == "sign" and item.sign.name or item.kind, { l, t + item.dy, r, b + item.dy }) end
      out.slurs[#out.slurs + 1] = item.slur
    end
    for _, placed in ipairs(sys.measures) do
      for _, ink in ipairs(placed.inks) do
        for _, head in ipairs(ink.heads) do
          out.heads[#out.heads + 1] = { x = head.x + placed.x, y = head.y }
        end
        for _, one in ipairs(ink.signs or {}) do
          put(one.name, { one.box[1] + placed.x, one.box[2], one.box[3] + placed.x, one.box[4] })
        end
      end
    end
  end
  return out, view.gui.engraved.style.sp
end

local function middle(box) return (box[1] + box[3]) / 2 end

--- The rows of the screen, and the row that each text is in.
local function rows_of(...)
  local rows, at = {}, {}
  for row in (T.screen(80, 30) .. "\n"):gmatch("(.-)\n") do
    rows[#rows + 1] = row
  end
  for i, text in ipairs({ ... }) do
    for n = #rows - 2, 2, -1 do
      if rows[n]:find(text, 1, true) then at[i] = n end
    end
  end
  return at, table.concat(rows, "\n")
end

--- A note with data of notation.
local function with(note, data)
  note.meta = { notation = data }
  return note
end

test("signs: the page puts a dynamic below the middle of its head, and none touches the next", function()
  local view = song({ T.note(72, 0, 0.5), T.note(74, 0.5, 0.5), T.note(76, 1, 0.5), T.note(77, 1.5, 2.5) }, 4)
  type_keys({ "\\dpppppp<CR>" })
  for i, name in ipairs({ "ffffff", "sffz", "p" }) do
    view:set(nil, i / 2)
    type_keys({ "\\d" .. name .. "<CR>" })
  end
  local drawn, space = drawing(view)
  eq(#drawn.dyn, 4, "the dynamics")
  for i, box in ipairs(drawn.dyn) do
    eq(math.abs(middle(box) - drawn.heads[i].x) < space, true, "dynamic " .. i .. " is under its head")
    if i > 1 then eq(box[1] > drawn.dyn[i - 1][3], true, "dynamic " .. i .. " is clear of the one before") end
  end
  local _, screen = rows_of()
  eq(screen:find("pppppp ffffff sffz p", 1, true) ~= nil, true, "a space between them in cells\n" .. screen)
end)

test("signs: the star of a pedal is left of the next Ped., on the page and in cells", function()
  local view = song(line(72, 74, 76, 77), 4)
  for beat = 0, 2 do
    view:set(nil, beat)
    type_keys({ "\\Lped count=1<CR>" })
  end
  local drawn = drawing(view)
  eq(#drawn.line, 3, "the pedals")
  eq(drawn.line[1][3] < drawn.line[2][1], true, "the first ends before the second starts")
  local _, screen = rows_of()
  eq(select(2, screen:gsub("Ped%.[^P]-%*", "")), 3, "each Ped. has its star\n" .. screen)
end)

test("signs: of two voices the upper one has its signs above the staff, and the lower one below it", function()
  local notes = {}
  for beat = 0, 3 do
    local art = beat == 0 and { accent = true, fermata = true, trill = true } or nil
    notes[#notes + 1] = with(T.note(76, beat, 1), { voice = 1, art = art })
    notes[#notes + 1] = with(T.note(65, beat, 1), { voice = 2, art = art })
  end
  local view = song(notes, 4)
  local drawn = drawing(view)
  for _, name in ipairs({ "accent", "fermata", "trill" }) do
    local upper, lower = drawn[name][1], drawn[name][2]
    local low = math.max(drawn.heads[1].y, drawn.heads[5].y)
    if upper[2] > lower[2] then
      upper, lower = lower, upper
    end
    eq({ upper[4] < low, lower[2] > low }, { true, true }, name .. " of each voice is on its own side")
  end
  local _, screen = rows_of()
  eq(
    select(2, screen:gsub("\n%s*>%s*%f[\n]", "")),
    2,
    "two rows of an accent alone, clear of staff and heads\n" .. screen
  )
end)

test("signs: an ornament in cells leaves both articulations of its note", function()
  song(line(77, 77, 77, 77), 4)
  type_keys({ "\\astacc<CR>", "\\aaccent<CR>", "\\atr<CR>" })
  local at, screen = rows_of("tr", ">", "·")
  eq({ at[2] - (at[1] or 0), at[3] - (at[2] or 0) }, { 1, 1 }, "one above the other\n" .. screen)
end)

--- Each row: the stem of the main note, the pitch of the notes, and how many octaves
--- the grace note is under its usual place.
for _, main in ipairs({ { "up", 65, 0 }, { "down", 79, 0 }, { "down after a leap up", 79, 1 } }) do
  test("signs: the slur of a grace note goes to the head when the stem is " .. main[1], function()
    local view = song({ T.note(main[2], 0, 2), T.note(main[2], 2, 2) }, 4)
    view:set(nil, 0)
    keys("i/ec<Esc>")
    view:write(function(score)
      local at = require("notation.marks").ref(score, 0)
      local note = score.measures[1].voices[1].events[1].notes[1]
      note.octave = note.octave - main[3]
      require("notation.doc").touch(score, 1)
      table.insert(score.marks, { kind = "slur", from = at, to = at, staff = score.staves[1].id, grace = true })
      return true
    end)
    local drawn, space = drawing(view)
    local slur, head = drawn.slurs[1], drawn.heads[1]
    eq(math.abs(slur.y1 - head.y) < 1.5 * space, true, "it ends at the head")
    eq(math.abs(slur.x1 - head.x) < space, true, "of the main note")
  end)
end

test("signs: under 8va an accidental holds for the place that a note is written at", function()
  local view = song({ T.note(78, 0, 1), T.note(89, 1, 1), T.note(77, 2, 2) }, 4)
  view:set(nil, 1)
  type_keys({ "\\L8va count=1<CR>" })
  local seen = {}
  for _, ev in ipairs(view:layout().measures[1].staves[1]) do
    seen[#seen + 1] = ev.notes[1].pos .. " " .. (ev.notes[1].acc or "-")
  end
  eq(seen, { "8 1", "8 0", "8 -" }, "the natural is written where the player reads the sharp")
end)

test("signs: of two signs of equal rank the shorter one says how long a note sounds", function()
  T.start()
  local _, signs = T.extension("notation", "notation.signs")
  local a, b = signs.get("staccato"), signs.get("spiccato")
  eq(a.plays.first, b.plays.first, "the two have one rank")
  eq(signs.gate({ staccato = true, spiccato = true }), math.min(a.plays.gate, b.plays.gate), "the gate")
end)

test("signs: the ornaments of an older project are told of once, with their bars", function()
  local old = { orn = "trill" }
  song({ T.note(72, 0, 4), with(T.note(74, 4, 4), old), with(T.note(76, 16, 4), old) }, 20)
  T.advance(20)
  type_keys({ "\\aup<CR>", "u" })
  T.advance(20)
  local told = {}
  for _, message in ipairs(paw.ui.messages()) do
    if message.text:find("ornaments of an older paw", 1, true) then told[#told + 1] = message.text end
  end
  eq(
    told,
    { "2 ornaments of an older paw are not drawn: tune (bars 2, 5). Write them again with \\a" },
    "the message, when the clip opens and after an undo"
  )
end)

test("signs: a note has one written place where the octave lines of a file overlap", function()
  local view, clip = song(line(72, 72, 72, 72), 4)
  local plain = view:layout().measures[1].staves[1][1].notes[1].pos
  local marks = {
    { id = "a", kind = "line", value = "ottava", at = 0, to = 3 },
    { id = "b", kind = "line", value = "ottava_bassa", at = 2, to = 4 },
  }
  api.clip_set(clip.id, { meta = { notation = { version = 1, marks = marks } } })
  paw.flush()
  local places = {}
  for i, ev in ipairs(view:layout().measures[1].staves[1]) do
    places[i] = ev.notes[1].pos - plain
  end
  eq(places, { -7, -7, 7, 7 }, "the later line ends the earlier one")
end)
