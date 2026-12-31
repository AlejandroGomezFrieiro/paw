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
    lily = { "\\once \\override Glissando.style = #'zigzag \\glissando", "" },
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
    signs.to_song(shown, 16, span and 24 or nil)
    keys(":5,8m! 1<CR>")
    local found = signs.in_song()
    if case.row then signs.registry:remove(case.name) end
    eq(lily, case.lily, "LilyPond")
    eq(xml, case.xml, "MusicXML")
    eq(set, case.set, "what a mark keeps")
    eq({ #found, found[1].at, found[1].to }, { 1, 0, span and 8 or nil }, "a sign of the song goes with its bars")
    eq({ found[1].shown.sign.name, signs.setting(found[1].shown) or {} }, { case.name, case.set }, "with its values")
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
local CHORD = { T.note(72, 0, 1), T.note(76, 0, 1), T.note(79, 0, 1) }
local VALUES = {
  T.note(72, 0, 2),
  T.note(74, 2, 1),
  T.note(76, 3, 0.5),
  T.note(77, 3.5, 0.25),
  T.note(79, 3.75, 0.25),
}
local GAPS = { T.note(72, 0, 1), T.note(74, 1, 1), T.note(76, 3, 1), T.note(72, 8, 4) }

--- Each row: the notes and the length of a clip, its clef, the keys, what the score
--- keeps, and words of its LilyPond.
local FILES = {
  {
    "three strokes on a half, a quarter, an eighth and a sixteenth",
    VALUES,
    4,
    nil,
    { "4\\atrem 3<CR>" },
    "0 tremolo 3 - 0; 2 tremolo 3 - 0; 3 tremolo 3 - 0; 3.5 tremolo 3 - 0",
    { "c''2:32", "d''4:32", "e''8:64", "f''16:128" },
  },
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

test("signs: the bracket of a chord is on its lowest and its highest note in MusicXML", function()
  local view, clip = song(CHORD, 4)
  type_keys({ "\\aarp bracket<CR>" })
  local text = require("notation.musicxml").write({ { name = "Lead", score = view.score_of(clip:get()) } }, {})
  local found = {}
  for note in text:gmatch("<note[ >].-</note>") do
    local step = note:match("<step>(%a)</step>")
    if step then found[#found + 1] = step .. (note:match("<non%-arpeggiate[^/]*/>") or "") end
  end
  eq(found, { 'C<non-arpeggiate type="bottom"/>', "E", 'G<non-arpeggiate type="top"/>' })
end)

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

--- Each row: the keys on each of the first four sixteenths, what the page calls the
--- sign, and whether it stands beside the heads, clear of them too.
for _, row in ipairs({
  { "\\abreath<CR>", "breath", true },
  { "\\acaesura<CR>", "caesura", true },
  { "\\adoit<CR>", "doit", true },
  { "\\dffff<CR>", "dyn" },
  { "v\\Ltr~<CR>", "line" },
  { "v\\Lped<CR>", "line" },
  { "\\Lgliss<CR>", "line", true },
}) do
  test("signs: the notes of a line make room for each of four signs in a row: " .. row[1], function()
    local notes = {}
    for i = 0, 15 do
      notes[i + 1] = T.note(72 + i % 5, i / 4, 0.25)
    end
    local view = song(notes, 4)
    for i = 0, 3 do
      view:set(nil, i / 4)
      type_keys({ row[1] })
    end
    local drawn, space = drawing(view)
    local boxes = drawn[row[2]] or {}
    eq(#boxes, 4, "the signs on the page")
    for i, box in ipairs(boxes) do
      eq(box[3] - box[1] > 0.4 * space, true, "sign " .. i .. " has a width")
      if i > 1 then eq(box[1] > boxes[i - 1][3], true, "sign " .. i .. " is clear of the one before") end
      if row[3] then
        eq(box[1] > drawn.heads[i].x + 0.5 * space, true, "sign " .. i .. " is right of its head")
        eq(box[3] < drawn.heads[i + 1].x - 0.5 * space, true, "sign " .. i .. " is left of the next head")
      end
    end
  end)
end

for _, name in ipairs({ "breath", "caesura" }) do
  test("signs: a " .. name .. " is above a beam that goes over its place, and on the top line without one", function()
    for _, row in ipairs({
      { "sixteenths with their beam over the staff", 72, 0.25, true },
      { "sixteenths with their beam in the staff", 64, 0.25, true },
      { "quarters", 72, 1, false },
    }) do
      local notes = {}
      for i = 0, 3 do
        notes[i + 1] = T.note(row[2] + 2 * i, i * row[3], row[3])
      end
      local view = song(notes, 4)
      type_keys({ "\\a" .. name .. "<CR>" })
      local box, space = drawing(view)[name][1], view.gui.engraved.style.sp
      local tops, first = {}, view.gui.engraved.systems[1].measures[1]
      for _, op in ipairs(first.inks[1].ops) do
        if op[1] == "r" and op[5] > 2 * space and op[4] < space / 2 then tops[#tops + 1] = op[3] end
      end
      if row[4] then
        eq(box[4] < (tops[1] + tops[2]) / 2, true, row[1] .. ": above the beam")
      else
        eq({ box[2] < 0, box[4] > 0 }, { true, true }, row[1] .. ": on the top line")
      end
    end
  end)
end

test("signs: a barline goes through no dynamic and no octave line, and a pedal goes over it to the beat", function()
  local view = song(line(72, 74, 76, 77, 79, 77, 76, 74), 8)
  type_keys({ "4l\\dffffff<CR>", "0v3l\\L8va<CR>", "0v3l\\Lped<CR>" })
  local drawn = drawing(view)
  local bar = view.gui.engraved.systems[1].measures[2].x
  local ends = { drawn.line[1][3], drawn.line[2][3] }
  table.sort(ends)
  eq(drawn.dyn[1][1] > bar, true, "a wide dynamic on the first beat is right of the barline")
  eq({ ends[1] < bar, ends[2] > bar }, { true, true }, "8va ends before the barline, the pedal after it")
end)

test("signs: the letters and the size of a sign are those of the style", function()
  local view = song({ T.note(72, 0, 4), T.note(84, 4, 4) }, 8)
  type_keys({ "\\Lgliss<CR>", "\\af3<CR>" })
  local function drawn()
    drawing(view)
    local out = {}
    for _, item in ipairs(view.gui.engraved.systems[1].marks) do
      if item.kind ~= "number" then out[item.kind] = api.json_encode(item.ink.ops) end
    end
    return out
  end
  local before = drawn()
  for _, row in ipairs({
    { "finger-size=3", "sign", "line" },
    { "glissando-letters=bold", "line", "sign" },
    { "glissando-size=3", "line", "sign" },
  }) do
    keys(":score.style " .. row[1] .. "<CR>")
    T.settle()
    local now = drawn()
    eq({ now[row[2]] ~= before[row[2]], now[row[3]] == before[row[3]] }, { true, true }, row[1])
    before = now
  end
end)

test("signs: a key on a sign shows on the page at once, and only its own line is engraved again", function()
  local notes = {}
  for i = 0, 63 do
    notes[i + 1] = T.note(65 + i % 8, i, 1)
  end
  local view = song(notes, 64)
  --- What is drawn of each line in its own frame, and how many bars were engraved.
  local function lines()
    paw.canvas.paint("notation", 1000, 1400, { cell = { w = 7.8, h = 17 } })
    local out = {}
    for i, sys in ipairs(view.gui.engraved.systems) do
      local all = {}
      for _, item in ipairs(sys.marks) do
        all[#all + 1] = { item.kind, item.dy, item.ink.ops }
      end
      for _, placed in ipairs(sys.measures) do
        all[#all + 1] = { placed.x, placed.inks[1].ops }
      end
      out[i] = api.json_encode(all)
    end
    return out, view.gui.measures.count, #view.gui.engraved.systems[2].measures
  end
  local before, made, bars = lines()
  eq(#before > 2, true, "a page of several lines")
  view:set(nil, view.gui.engraved.systems[2].measures[1].m.start)
  for _, typed in ipairs({
    "\\abreath<CR>",
    "]a}",
    "x",
    "u",
    "]ax",
    "\\dfff<CR>",
    "\\L8va<CR>",
    "u",
    "\\af3<CR>",
    "]a+",
    "\\Lgliss<CR>",
    "\\tAllegro<CR>",
  }) do
    type_keys({ typed })
    local now, count = lines()
    for i in ipairs(before) do
      eq(now[i] ~= before[i], i == 2, "line " .. i .. " is another one after " .. typed)
    end
    eq(count - made <= bars, true, count - made .. " bars engraved for " .. typed)
    before, made = now, count
  end
end)

--- How many times a sign is in the notes and the marks that a clip keeps, on the
--- chords and rests of the layout, and on the page.
local function times(view, clip, name)
  local kept, shown = 0, 0
  for _, note in ipairs(clip:notes()) do
    local data = (note.meta or {}).notation or {}
    if (data.art or {})[name] then kept = kept + 1 end
  end
  for _, mark in ipairs(((clip:get().meta or {}).notation or {}).marks or {}) do
    if mark.value == name then kept = kept + 1 end
  end
  for _, measure in ipairs(view:layout().measures) do
    for _, ev in ipairs(measure.staves[1]) do
      for _, one in ipairs(require("notation.signs").shown(ev)) do
        if one.sign.name == name then shown = shown + 1 end
      end
    end
  end
  return { kept, shown, #(drawing(view)[name] or {}) }
end

--- What is typed after a sign on the rest of beat 2, one row after the other, and
--- how many times the sign is there after each row.
local AFTER_A_REST = {
  { "a note fills the rest", { "ie<Esc>" }, 1 },
  { "an edit of another note", { "03lg'" }, 1 },
  { "x at ]a", { "0]ax" }, 0 },
  { "its undo", { "u" }, 1 },
  { "off on the note", { "02l\\aoff<CR>" }, 0 },
  { "its undo", { "u" }, 1 },
  { "the sign again on the note", { "02l\\a%s<CR>" }, 1 },
  { "d over the note", { "02ldl" }, 0 },
  { "P in its place", { "P" }, 1 },
}

for _, name in ipairs({ "fermata", "breath", "caesura" }) do
  test("signs: a " .. name .. " of a rest that a note fills is kept and drawn one time after each key", function()
    local view, clip = song(GAPS, 12)
    local function check(what, count) eq(times(view, clip, name), { count, count, count }, what) end
    type_keys({ "2l\\a" .. name .. "<CR>" })
    check("on the rest", 1)
    for _, row in ipairs(AFTER_A_REST) do
      type_keys({ (row[2][1]:gsub("%%s", name)) })
      check(row[1], row[3])
    end
  end)
end

test("signs: a page that is drawn already follows each change of the sign of a rest", function()
  local view = song(GAPS, 12)
  eq(drawing(view).breath, nil, "no sign")
  type_keys({ "2l\\abreath<CR>" })
  local before = drawing(view).breath[1][2]
  type_keys({ "0]a}" })
  eq(drawing(view).breath[1][2] < before, true, "half a space higher")
end)

test("signs: a stretch of rests goes with its signs and comes back with them", function()
  local view, clip = song(GAPS, 12)
  type_keys({ "2l\\afermata<CR>" })
  for _, row in ipairs({ { "dl", 0 }, { "u", 1 }, { "0v3ld", 0 }, { "P", 1 } }) do
    type_keys({ row[1] })
    eq(times(view, clip, "fermata"), { row[2], row[2], row[2] }, "after " .. row[1])
  end
end)

test("signs: a note that comes from outside the notation takes the sign of the rest, of its own clip only", function()
  local view, clip = song(GAPS, 12)
  type_keys({ "2l\\afermata<CR>" })
  local other = paw.parts()[1]:add_clip({ start = 12, length = 12, name = "other", notes = GAPS })
  for _, one in ipairs({ clip, other }) do
    local notes = one:notes()
    notes[#notes + 1] = T.note(75, 2, 1)
    one:set_notes(notes)
  end
  eq(times(view, clip, "fermata"), { 1, 1, 1 }, "in its clip")
  view:edit(other)
  eq(times(view, other, "fermata"), { 0, 0, 0 }, "in a clip with the same notes")
end)

test("signs: a note that fills a rest has the sign itself at once, and keeps its own of the same ladder", function()
  local view, clip = song(GAPS, 12)
  type_keys({ "2l\\afermata<CR>", "ie<Esc>" })
  eq(clip:notes()[3].meta.notation.art, { fermata = true }, "in the notes of the clip")
  view, clip = song(GAPS, 12)
  type_keys({ "2l\\afermata<CR>" })
  local notes = clip:notes()
  notes[#notes + 1] = with(T.note(75, 2, 1), { voice = 1, art = { fermata_short = true } })
  clip:set_notes(notes)
  type_keys({ "03lg'" })
  eq(times(view, clip, "fermata"), { 0, 0, 0 }, "the sign of the rest")
  eq(times(view, clip, "fermata_short"), { 1, 1, 1 }, "the sign of the note")
end)

test("signs: a sign on a rest of the second voice goes to the note that fills the rest of that voice", function()
  local notes = line(72, 74, 76, 77)
  notes[#notes + 1] = with(T.note(60, 0, 2), { voice = 2 })
  local view, clip = song(notes, 4)
  view:write(function(score)
    local from = require("notation.marks").ref(score, 2)
    table.insert(score.marks, { kind = "sign", value = "fermata", staff = score.staves[1].id, voice = 2, from = from })
    return true
  end)
  view:set(nil, 2)
  keys(":notation.voice 2<CR>")
  eq(kept(view.score_of(clip:get())), "rest 2 fermata - - 0", "on the rest")
  type_keys({ "ic<Esc>" })
  eq(kept(view.score_of(clip:get())), "2 fermata - - 0", "on the note")
end)

test("signs: a comma and a caesura of one note stand side by side, on the page and in cells", function()
  local view = song(GAPS, 12)
  view:write(function(score)
    score.measures[1].voices[1].events[1].art = { breath = true, caesura = true }
    require("notation.doc").touch(score, 1)
    return true
  end)
  local drawn = drawing(view)
  local first, last = drawn.breath[1], drawn.caesura[1]
  if first[1] > last[1] then
    first, last = last, first
  end
  eq(first[3] <= last[1], true, "clear of each other")
  local _, screen = rows_of()
  eq(screen:find(",//", 1, true) ~= nil or screen:find("//,", 1, true) ~= nil, true, screen)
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

test("signs: a slur is on the side of its voice, and ends at the head of its voice, from a grace note too", function()
  for voice, side in ipairs({ -1, 1 }) do
    for _, row in ipairs({ { "a grace note", true }, { "a note" } }) do
      local notes = {}
      for beat = 0, 3 do
        notes[#notes + 1] = with(T.note(77, beat, 1), { voice = 1 })
        notes[#notes + 1] = with(T.note(64, beat, 1), { voice = 2 })
      end
      local view = song(notes, 4)
      for _, ev in ipairs(view:layout().measures[1].staves[1]) do
        if ev.start == 0 and ev.voice == voice then view:set(ev.notes[1].step, 0) end
      end
      view.voice = voice
      if row[2] then
        keys(voice == 1 and "i/ef<Esc>" or "i/ee<Esc>")
        view:write(function(score)
          local at, staff = require("notation.marks").ref(score, 0), score.staves[1].id
          table.insert(score.marks, { kind = "slur", from = at, to = at, staff = staff, voice = voice, grace = true })
          return true
        end)
      else
        keys("vlg(")
      end
      local drawn, space = drawing(view)
      local slur, own = drawn.slurs[1], nil
      local what = row[1] .. " of voice " .. voice
      for _, ev in ipairs(view:layout().measures[1].staves[1]) do
        if ev.start == (row[2] and 0 or 1) and ev.voice == voice then own = ev end
        for _, link in ipairs(ev.links or {}) do
          eq({ ev.voice, link.to.voice }, { voice, voice }, "the voice of both ends of " .. what)
        end
      end
      local head = (8 - own.notes[1].pos) * space / 2
      eq({ #drawn.slurs, slur.d }, { 1, side }, "the side of " .. what)
      eq(slur.y1 * side > head * side, true, "past the head: " .. what)
      if row[2] then eq(math.abs(slur.y1 - head) < 2 * space, true, "at the head of its voice: " .. what) end
    end
  end
end)

test("signs: a span has both ends in its own voice when the voices have different rhythms", function()
  T.start()
  T.extension("notation")
  local musicxml, lilypond = require("notation.musicxml"), require("notation.lilypond")
  for slow = 1, 2 do
    for _, case in ipairs({
      { "g(ib", 0, 2, 3 },
      { ":1,2notation.slur<CR>", 0, 6, 7 },
      { ":2notation.line gliss<CR>", 4, 6, 7 },
    }) do
      local notes = {}
      for beat = 0, 7 do
        notes[#notes + 1] = with(T.note(slow == 1 and 64 or 77, beat, 1), { voice = 3 - slow })
        if beat % 2 == 0 then notes[#notes + 1] = with(T.note(slow == 1 and 77 or 64, beat, 2), { voice = slow }) end
      end
      for voice = 1, 2 do
        local view, clip = song(notes, 8)
        for _, ev in ipairs(view:layout().measures[1].staves[1]) do
          if ev.start == 0 and ev.voice == voice then view:set(ev.notes[1].step, 0) end
        end
        view.voice = voice
        keys(case[1])
        local last = voice == slow and case[3] or case[4]
        local what = case[1] .. " in voice " .. voice .. ", the slow voice is " .. slow
        --- The voice and the place of both ends, as the page has them.
        local function ends(layout)
          local out = {}
          for _, ev in ipairs(require("notation.model").events(layout)) do
            for _, link in ipairs(ev.links or {}) do
              out[#out + 1] = { ev.voice, ev.start, link.to.voice, link.to.start }
            end
          end
          return out
        end
        local want = { { voice, case[2], voice, last } }
        eq(ends(view:layout()), want, what)
        local score = view.score_of(clip:get())
        local xml = musicxml.write({ { name = "Lead", score = score } }, {})
        local voices = {}
        for note in xml:gmatch("<note.->(.-)</note>") do
          for place in note:gmatch('type="(st%a+)"') do
            voices[#voices + 1] = place .. " " .. note:match("<voice>(%d)</voice>")
          end
        end
        eq(voices, { "start " .. voice, "stop " .. voice }, "MusicXML: " .. what)
        local ly = lilypond.write({ { name = "Lead", score = score } }, {})
        local mine = ly:match("\\voice" .. (voice == 1 and "One" or "Two") .. "(.-)}")
        local mark = case[1]:find("gliss", 1, true) and "\\glissando" or "%("
        eq({ select(2, ly:gsub(mark, "")), mine:find(mark) ~= nil }, { 1, true }, "LilyPond: " .. what)
        local path = T.scratch .. "/unequal-voices.musicxml"
        T.write_file(path, xml)
        api.project_new()
        keys(":open! " .. path .. "<CR>:notation.edit<CR>")
        eq(ends(view:layout()), want, "opened again: " .. what)
      end
    end
  end
end)

test("signs: a span goes to another voice only where its own has no chord", function()
  T.start()
  local _, signs = T.extension("notation", "notation.signs")
  local function places(text)
    local out = {}
    for at, voice in text:gmatch("(%d)v(%d)") do
      out[#out + 1] = { at = tonumber(at), voice = tonumber(voice) }
    end
    return out
  end
  for _, case in ipairs({
    { "its own to the last", "0v1 0v2 1v1 2v2 3v1", nil, 2, false, "0v2 2v2" },
    { "it starts later", "0v1 1v1 2v2 3v2", nil, 2, false, "2v2 3v2" },
    { "no other chord of its own", "0v1 0v2 1v1 3v1", nil, 2, false, "0v2 3v1" },
    { "none of its own", "0v1 2v1 2v3 3v1", nil, 2, false, "0v1 3v1" },
    { "another staff, its own voice", "0v1 1v1", "0v2 1v1 2v2", 1, false, "0v1 1v1" },
    { "another staff, no such voice", "0v1 1v1", "0v2 2v2", 1, false, "0v1 2v2" },
    { "one chord alone", "2v1", nil, 1, true, "2v1 2v1" },
    { "one chord alone, of another voice", "2v1", nil, 2, true, "2v1 2v1" },
    { "one chord", "2v1", nil, 1, false, "none" },
  }) do
    local starts = places(case[2])
    local first, last = signs.ends(starts, case[3] and places(case[3]) or starts, 0, 3, case[4], case[5])
    local got = first and string.format("%dv%d %dv%d", first.at, first.voice, last.at, last.voice) or "none"
    eq(got, case[6], case[1])
  end
end)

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

--- A score of an empty staff for each name, typed in the list of the staves.
local function score_of(...)
  T.start()
  local view = T.extension("notation")
  keys(":score.staves<CR>i" .. table.concat({ ... }, "<CR>") .. "<Esc>:w<CR>gg<CR>")
  return view
end

test(
  "signs: a sign on a rest of a staff with no clip makes the clip, and a key that writes nothing makes none",
  function()
    local view = score_of("Viola")
    local part = paw.parts()[1]
    type_keys({
      "\\aup<CR>",
      "\\Lgliss<CR>",
      ":notation.dyn off<CR>",
      ":notation.tech off<CR>",
      ":notation.chord off<CR>",
      ":notation.repeat off<CR>",
      ":notation.text off<CR>",
      "g(ib",
      "dl",
      "dd",
      "x",
    })
    eq({ #part:clips(), view:clip().id < 0 }, { 0, true }, "nothing is written")
    for typed, written in pairs({
      ["\\afermata<CR>"] = "rest 0 fermata - - 0",
      ["\\dmf<CR>"] = "rest 0 mf - - 0",
      ["\\ppizz<CR>"] = "rest 0 pizz. - - 0",
      ["\\L8va<CR>"] = "0..4 ottava - - 0",
    }) do
      type_keys({ typed })
      local clip = part:clips()[1]
      eq({ view:clip().id, kept(view.score_of(clip:get())) }, { clip.id, written }, "the clip after " .. typed)
      keys("u")
      eq({ #part:clips(), view:clip().id < 0 }, { 0, true }, "one u after " .. typed)
    end
  end
)

test("signs: two players on one staff have equal signs one time, and the second has its own below", function()
  local view = score_of("Flauto 1", "Flauto 2")
  local notes = { { 79, 76, 77, 79, 72 }, { 64, 65, 67, 65, 72 } }
  for i, part in ipairs(paw.parts()) do
    local list = line(unpack(notes[i]))
    for bar = 2, 5 do
      list[#list + 1] = T.note(72, 4 * bar, 1)
    end
    local clip = part:add_clip({ start = 0, length = 24, notes = list })
    paw.flush()
    view:edit(clip)
    view:set(nil, 0)
    type_keys({
      ":3notation.dyn " .. (i == 1 and "f" or "p") .. "<CR>",
      i == 1 and ":4notation.dyn ff<CR>" or "",
      "gg0",
    })
    type_keys({
      "vlg(<Esc>0",
      "\\dmf<CR>",
      "\\afermata<CR>",
      "\\ppizz<CR>",
      "lll\\d" .. (i == 1 and "f" or "p") .. "<CR>",
    })
    if i == 2 then
      type_keys({ "\\L8va count=1<CR>", "\\parco<CR>", ":2<CR>\\atenuto<CR>", ":5,6notation.line 8va<CR>" })
    end
  end
  type_keys({ ":score<CR>", ":s1,s2 staff.condense<CR>" })
  keys(":only<CR>")
  local unit = require("notation.parts").score_layout().units[1]
  eq(
    { unpack(unit.condensed, 2, 6) },
    { "div.", "div.", "a2", "div.", "div." },
    "one note: a sign of the second alone, another dynamic of each, a dynamic of the first alone, 8va of the second"
  )
  local drawn, space = drawing(view)
  local counts = {}
  for _, name in ipairs({ "dyn", "fermata", "technique", "line" }) do
    counts[name] = #drawn[name]
    table.sort(drawn[name], function(a, b) return a[2] < b[2] end)
  end
  eq(counts, { dyn = 6, fermata = 2, technique = 2, line = 2 }, "mf and pizz. of both are written one time")
  local top, bottom = 0, 4 * space
  local function side(box) return box[4] < top and "above" or box[2] > bottom and "below" or "inside" end
  eq({ side(drawn.fermata[1]), side(drawn.fermata[2]) }, { "above", "below" }, "the fermata of each player")
  eq({ side(drawn.technique[1]), side(drawn.technique[2]) }, { "above", "below" }, "pizz. of both, arco of the second")
  local loud = {}
  for i, box in ipairs(drawn.dyn) do
    loud[i] = side(box)
  end
  eq(loud, { "above", "above", "below", "below", "below", "below" }, "the f of the first over a p of the second")
  eq(side(drawn.line[1]), "below", "8va of the second")
  local sides = {}
  for i, slur in ipairs(drawn.slurs) do
    sides[i] = slur.d
  end
  table.sort(sides)
  eq(sides, { -1, 1 }, "the slur of each")
  for player, octaves in ipairs({ 0, 1 }) do
    keys(player == 1 and "[v" or "]v")
    local F = view:frame()
    eq(
      { #F.layout.units, F.player, view:octaves(F, F.layout, 1, 3) },
      { 1, player, octaves },
      "the 8va is for the second alone"
    )
  end
  local told = {}
  for bar = 3, 4 do
    keys(":" .. bar .. "<CR>")
    for _, text in ipairs(view:describe()) do
      if text == "  a2: an edit here is for both players" then told[#told + 1] = bar end
    end
  end
  eq(told, { 4 }, "K says where an edit is for both")
  keys("gg0")
  local at, screen = rows_of("Flauto 1.2", "pizz.", " f", "┌", "mf", "8va", "arco")
  local down = {}
  for i = 2, #at do
    down[#down + 1] = at[i] > at[i - 1]
  end
  eq(down, { true, true, true, true, true, true }, "from the top to the bottom in cells\n" .. screen)
end)

test("signs: an octave line of a double bass is written an octave lower, and sounds as typed", function()
  local view = score_of("Contrabbassi")
  keys("icdef<Esc>gg0")
  --- Each note as it sounds, and its place from the lowest line.
  local function heads()
    local list = view:layout().measures[1].staves[1]
    local out = {}
    for i, note in ipairs(paw.parts()[1]:clips()[1]:notes()) do
      out[i] = note.pitch .. " " .. list[i].notes[1].pos
    end
    return table.concat(out, ", ")
  end
  eq(heads(), "36 -4, 38 -3, 40 -2, 41 -1", "under the 8 of the clef")
  type_keys({ "\\L8va count=2<CR>" })
  eq(heads(), "36 -11, 38 -10, 40 -2, 41 -1", "under the line too")
  keys("0wb+")
  eq(heads(), "37 -11, 38 -10, 40 -2, 41 -1", "the cursor is on the note that it changes")
  keys(":only<CR>")
  local at, screen = rows_of("Contrabbassi", " 1 ", "8va", "┌", " 8 ")
  eq({ #at, at[1] < at[2], at[2] < at[3], at[3] < at[4], at[4] < at[5] }, { 5, true, true, true, true }, screen)
end)
