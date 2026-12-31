-- The list of the staves of a score (`:score.staves`): names typed as text
-- make the parts, the same text changes them, and a staff with no music yet
-- takes notes.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local function start()
  T.start()
  return T.extension("notation"), require("notation.parts")
end

--- Type names into the list of the staves, a line each, and write it.
local function type_list(names)
  T.keys(":score.staves<CR>")
  T.keys("i" .. table.concat(names, "<CR>") .. "<Esc>")
  T.keys(":w<CR>")
end

--- "Violini / Viole" as a list of names.
local function names_in(text)
  local out = {}
  for name in (text .. " / "):gmatch("(.-) / ") do
    out[#out + 1] = name
  end
  return out
end

local function said() return (T.screen(200, 40):match("[^\n]*$"):gsub("%s+$", "")) end

--- The lines of the list as it is on the screen.
local function lines() return table.concat(paw.textbuf.lines("paw://score/staves"), " | ") end

--- The parts in the order of the project, each with how many notes it has.
local function parts()
  local out = {}
  for i, part in ipairs(paw.parts()) do
    local notes = 0
    for _, clip in ipairs(part:clips()) do
      notes = notes + #clip:notes()
    end
    out[i] = part.name .. (notes > 0 and "=" .. notes or "")
  end
  return table.concat(out, " | ")
end

local function part_named(name)
  for _, part in ipairs(paw.parts()) do
    if part.name == name then return part end
  end
end

--- Give the part of a name a clip with a note.
local function give_music(name)
  part_named(name):add_clip({ start = 0, length = 4, notes = { T.note(60, 0, 1) } })
  paw.flush()
  api.undo_checkpoint()
end

--- The staves of the score as text: each instrument with its clefs and how
--- its part is written, `+` between the players of one staff, and `[ ]` for
--- the brackets.
local function score_text(P)
  local layout = P.score_layout()
  local first, last = {}, {}
  for _, b in ipairs(layout.brackets) do
    first[b[1]], last[b[2]] = true, true
  end
  local out = {}
  for i, u in ipairs(layout.units) do
    local clefs, written = {}, P.transposition(u.parts[1])
    for s = u.first, u.last do
      clefs[#clefs + 1] = layout.staves[s]
    end
    out[i] = (first[u.first] and "[" or "")
      .. u.name
      .. " "
      .. table.concat(clefs, "+")
      .. (written and " in " .. written.name or "")
      .. (last[u.last] and "]" or "")
  end
  return table.concat(out, "\n")
end

local OPERA = {
  "2 Flauti",
  "2 Oboi",
  "2 Clarinetti in Sib",
  "2 Fagotti",
  "Corno 1 in Fa",
  "Corno 2 in Fa",
  "2 Trombe in Do",
  "3 Tromboni",
  "Timpani",
  "Arpa",
  "Violetta (soprano)",
  "Alfredo (tenore)",
  "Grenvil (basso)",
  "Violini I",
  "Violini II",
  "Viole",
  "Violoncelli",
  "Contrabbassi",
}

test("eighteen Italian names typed in an empty project are the score of an opera, in one undo step", function()
  local _, P = start()
  type_list(OPERA)
  eq(said(), "18 new staves, with paw's synth", "what :w says")
  eq(
    score_text(P),
    [=[
[2 Flauti treble
2 Oboi treble
2 Clarinetti in Sib treble in Bb
2 Fagotti bass]
[Corno 1 in Fa treble in F
Corno 2 in Fa treble in F
2 Trombe in Do treble
3 Tromboni bass]
Timpani bass
Arpa treble+bass
[Violetta treble
Alfredo treble8
Grenvil bass]
[Violini I treble
Violini II treble
Viole alto
Violoncelli bass
Contrabbassi bass8 in C octave]]=],
    "clefs, transpositions and brackets"
  )
  for _, part in ipairs(paw.parts()) do
    eq(#part:devices(), 1, part.name .. " has a sound")
  end
  T.keys("u")
  eq(parts(), "", "one u takes all of it back")
end)

test("a name reads in five languages, by its short form, with its key and its number", function()
  local _, P = start()
  for name, want in pairs({
    ["Horn in F"] = "treble 7",
    ["Hörner in F"] = "treble 7",
    ["Corno 1° in Mi bemolle"] = "treble 9",
    ["Clarinette en la"] = "treble 3",
    ["Klarinette in B"] = "treble 2",
    ["Clarinete bajo"] = "treble 14",
    ["Saxofón alto"] = "treble 9",
    ["Piccolo"] = "treble -12",
    ["2 Fl."] = "treble 0",
    ["1st Violin"] = "treble 0",
    ["Bratschen"] = "alto 0",
    ["Vla."] = "alto 0",
    ["Tenor"] = "treble8 0",
    ["Mezzosoprano"] = "treble 0",
    ["Kontrabass"] = "bass8 12",
    ["Pauken"] = "bass 0",
    ["Orgue"] = "treble bass 0",
  }) do
    T.start()
    type_list({ name })
    local layout = P.score_layout()
    local written = layout and P.transposition(layout.units[1].parts[1])
    eq(
      layout and table.concat(layout.staves, " ") .. " " .. (written and written.semis or 0),
      want,
      name .. ": " .. said()
    )
  end
end)

test("a name of several instruments is the one that the names beside it say, and the line names the others", function()
  local _, P = start()
  local VOICE, STRING, GUITAR = "bass", "bass8 in C octave", "bass8"
  for _, case in ipairs({
    { "Violons / Altos / Violoncelles / Contrebasses", 2, "alto" },
    { "Sopranos / Altos / Ténors / Basses", 2, "treble" },
    { "Sopranos / Altos / Ténors / Basses", 4, VOICE },
    { "Soprani / Contralti / Tenori / Bassi / Violini", 4, VOICE },
    { "Violini / Viole / Violoncelli / Bassi", 4, STRING },
    { "Violini / Viole / Bässe", 3, STRING },
    { "Bass / Klavier", 1, VOICE },
    { "Basso / Pianoforte", 1, VOICE },
    { "Filippo (basso) / Pianoforte", 1, VOICE },
    { "Filippo (basso) / Violini / Violoncelli", 1, VOICE },
    { "Violini / Filippo (basso)", 2, VOICE },
    { "Vocals / Bass / Drums", 2, GUITAR },
    { "Guitar / Bass", 2, GUITAR },
    { "Piano / Bass / Drums", 2, GUITAR },
    { "Flûte / Alto / Harpe", 2, "alto" },
    { "Bass", 1, STRING },
  }) do
    T.start()
    local names = names_in(case[1])
    T.keys(":score.staves<CR>i" .. table.concat(names, "<CR>") .. "<Esc>")
    local line = T.screen(120, 30):match("[^\n]*+ " .. names[case[2]]:gsub("%p", "%%%0") .. "  [^\n]*")
    T.ok(line:find("(or ", 1, true), case[1] .. ": the line says what else the name can mean: " .. line)
    T.keys(":w<CR>")
    local layout = P.score_layout()
    local unit = layout.units[case[2]]
    local written = P.transposition(unit.parts[1])
    eq(layout.staves[unit.first] .. (written and " in " .. written.name or ""), case[3], case[1] .. " " .. case[2])
  end
end)

test("a line that is as it was keeps its instrument, whatever the lines beside it become", function()
  for _, case in ipairs({
    { { "Violini", "Altos", "Celli" }, "ggccSopranos<Esc>", "Altos alto" },
    { { "Tenore", "Basso" }, "ggdd", "Basso bass" },
    { { "Violini", "Bassi" }, "ggccTenori<Esc>", "Bassi bass8 in C octave" },
    { { "Guitar", "Bass" }, "ggccSoprano<Esc>", "Bass bass8" },
    { { "Tenore", "Basso" }, "ggddpccViolini<Esc>", "Basso bass" },
    { { "Tenore", "Basso" }, "ggddG$a buffo<Esc>", "Basso buffo bass" },
  }) do
    local _, P = start()
    type_list(case[1])
    T.keys(case[2])
    T.ok(not T.screen(120, 30):find("(or ", 1, true), case[3] .. ": a line of a part has no choice")
    T.keys(":w<CR>y")
    local staves = "\n" .. score_text(P):gsub("[%[%]]", "") .. "\n"
    T.ok(staves:find("\n" .. case[3] .. "\n", 1, true), case[3] .. " after " .. case[2] .. ":" .. staves)
  end
end)

--- What a book of orchestration says of each instrument: the clef, and the
--- MIDI note that a written C4 sounds.
local SOUNDS = {
  { "Piccolo", "treble", 72 },
  { "Flute", "treble", 60 },
  { "Alto Flute", "treble", 55 },
  { "Oboe", "treble", 60 },
  { "English Horn", "treble", 53 },
  { "Clarinet in Bb", "treble", 58 },
  { "Clarinet in A", "treble", 57 },
  { "Clarinet in Eb", "treble", 63 },
  { "E-flat Clarinet", "treble", 63 },
  { "Bass Clarinet in Bb", "treble", 46 },
  { "Bass Clarinet in A", "treble", 45 },
  { "Contrabass Clarinet", "treble", 34 },
  { "Contrabass Clarinet in Eb", "treble", 39 },
  { "Piccolo in Db", "treble", 73 },
  { "Bass Flute", "treble", 48 },
  { "Bass Flute in G", "treble", 55 },
  { "Bassoon", "bass", 60 },
  { "Contrabassoon", "bass8", 48 },
  { "Soprano Saxophone", "treble", 58 },
  { "Alto Saxophone", "treble", 51 },
  { "Tenor Saxophone", "treble", 46 },
  { "Baritone Saxophone", "treble", 39 },
  { "Bass Sax", "treble", 34 },
  { "Horn in F", "treble", 53 },
  { "Horn in C", "treble", 48 },
  { "Horn in D", "treble", 50 },
  { "Horn in Eb", "treble", 51 },
  { "Horn in Bb", "treble", 58 },
  { "Corno in Sib basso", "treble", 46 },
  { "Trumpet in Bb", "treble", 58 },
  { "Trumpet in C", "treble", 60 },
  { "Trumpet in D", "treble", 62 },
  { "Piccolo Trumpet in A", "treble", 69 },
  { "Trumpet in E", "treble", 64 },
  { "Piccolo Trumpet", "treble", 70 },
  { "Piccolo Trumpet in D", "treble", 62 },
  { "Bass Trumpet", "treble", 46 },
  { "Bass Trumpet in C", "treble", 48 },
  { "Bass Trumpet in D", "treble", 50 },
  { "Bass Trumpet in Eb", "treble", 51 },
  { "Cornet in Bb", "treble", 58 },
  { "Cornet in A", "treble", 57 },
  { "Cornet in Ab", "treble", 56 },
  { "Cornet in G", "treble", 55 },
  { "Cornet à pistons en fa", "treble", 53 },
  { "Cornet in E", "treble", 52 },
  { "Cornet à pistons en ré", "treble", 50 },
  { "Cornet in Eb", "treble", 63 },
  { "Soprano Cornet", "treble", 63 },
  { "Flugelhorn in F", "treble", 53 },
  { "Alto Trombone", "alto", 60 },
  { "Trombone", "bass", 60 },
  { "Tuba in Bb", "bass", 60 },
  { "Timpani in C e G", "bass", 60 },
  { "Basso continuo", "bass", 60 },
  { "Synth pad", "treble", 60 },
  { "Violini I divisi", "treble", 60 },
  { "Viola", "alto", 60 },
  { "Cello", "bass", 60 },
  { "Double Bass", "bass8", 48 },
  { "Glockenspiel", "treble", 84 },
  { "Xylophone", "treble", 72 },
  { "Celesta", "treble", 72 },
}

test("each instrument has the clef and the sounding pitch that it has in a printed score", function()
  local _, P = start()
  for _, case in ipairs(SOUNDS) do
    T.start()
    type_list({ case[1] })
    local layout = P.score_layout()
    T.ok(layout, case[1] .. ": " .. said())
    local written = P.transposition(layout.units[1].parts[1])
    eq({ layout.staves[1], 60 - (written and written.semis or 0) }, { case[2], case[3] }, case[1])
  end
end)

test("two staves of a score never have the same short name", function()
  local _, P = start()
  for _, case in ipairs({
    { "Corno 1 in Fa / Corno 2 in Fa", "Cor. 1 / Cor. 2" },
    { "Flauto 1 e 2 / Oboe 1, 2 / Flauto 3", "Fl. 1.2 / Ob. 1.2 / Fl. 3" },
    { "Violini primi / Violini secondi / Violas div. a 3", "Vl. I / Vl. II / Vla." },
    { "Clarinetto in La / Clarinetto in Sib", "Cl. in A / Cl. in Bb" },
    { "Martha (alto) / Marta (alto) / Marina (soprano)", "Marth. / Marta / Mari." },
    { "Flute / Flute / Flute", "Fl. / Fl. 2 / Fl. 3" },
    { "Viola / Violas", "Vla. 1 / Vla. 2" },
    { "Clarinetto 1 in Sib / Clarinetto in Sib 1 / Clarinetto 2 in Sib", "Cl. 1a / Cl. 1b / Cl. 2" },
  }) do
    T.start()
    type_list(names_in(case[1]))
    local short = {}
    for i, e in ipairs(P.instruments()) do
      short[i] = e.short
    end
    eq(table.concat(short, " / "), case[2], case[1])
  end
end)

test("a part with no clip has a style of its own, and keeps it with another name", function()
  start()
  local style = require("notation.style")
  type_list({ "Violini", "Viole" })
  T.keys("G<CR>:staff.style staff-size=5<CR>")
  T.ok(said():find("^Viole: staff%-size 5 mm"), "the style of the blank staff: " .. said())
  T.keys(":staff.name Alte | Alt.<CR>")
  T.keys(":score.staves<CR>GccViola sola<Esc>:w<CR>")
  eq(parts(), "Violini | Viola sola", "the new name")
  eq(style.own({ kind = "part", part = part_named("Viola sola").id })["staff-size"], 5, "its style")
  T.ok(style.text(style.captured()):find('[part "Viola sola"]', 1, true), "a kept style has it by the new name")
end)

test("a short name that `:staff.name` gave is of its staff alone", function()
  local _, P = start()
  type_list({ "Violini", "Viole" })
  T.keys("gg<CR>:staff.name Primi | Vle.<CR>")
  eq({ P.instruments()[1].short, P.instruments()[2].short }, { "Vle.", "Vle. 1" }, "the violas get another one")
end)

test("`K` on a staff of the score tells of its own part, with or without a clip", function()
  start()
  type_list({ "Violini", "Viole" })
  T.keys("gg<CR>K")
  T.ok(T.hover_text():find("^Staff  Violini\n.*no clip yet.*\nPart  Violini\n"), "the first: " .. T.hover_text())
  T.keys("<Esc><C-j>K")
  T.ok(T.hover_text():find("^Staff  Viole\n.*no clip yet"), "the blank staff: " .. T.hover_text())
  T.keys("<Esc>ic<Esc>K")
  T.ok(T.hover_text():find("Staff  Viole\n", 1, true), "its first note: " .. T.hover_text())
end)

test("a part that is alone with a name of two instruments is written by its notes", function()
  local _, P = start()
  T.keys("<Esc>:part.add Bassi<CR>")
  give_music("Bassi")
  eq(score_text(P), "Bassi treble", "the notes are high")
end)

test("the list is changed as text: a line is a staff, and a change of it is a change of the part", function()
  for _, case in ipairs({
    { "moved", "ggddp", "Viole | Violini | Violoncelli", "the staves have a new order" },
    { "renamed", "jcwViola sola<Esc>", "Violini | Viola sola | Violoncelli", "Viole is Viola sola now" },
    {
      "another instrument",
      "jcwClarinetto in La<Esc>",
      "Violini | Clarinetto in La | Violoncelli",
      "Viole is Clarinetto in La now (treble clef, in A)",
    },
    {
      "copied",
      "jyyp",
      "Violini | Viole | Viole 2 | Violoncelli",
      "Viole is there: the new staff is Viole 2, with paw's synth",
    },
    { "added", "oArpa<Esc>", "Violini | Arpa | Viole | Violoncelli", "Arpa is new, with paw's synth" },
    { "hidden", "jI# <Esc>", "Violini | # Viole | Violoncelli", "Viole is not in the score" },
    { "shared", "jA + Viola 2<Esc>", "Violini | Viole + Viola 2 | Violoncelli", "Viola 2 is new, with paw's synth" },
    { "with no music", "dd", "Viole | Violoncelli", "Violini deleted" },
  }) do
    start()
    type_list({ "Violini", "Viole", "Violoncelli" })
    give_music("Viole")
    local before = parts()
    T.keys("gg" .. case[2] .. ":w<CR>")
    eq(lines(), case[3], case[1] .. ": the list")
    eq(said(), case[4], case[1] .. ": what :w says")
    T.ok(parts():find("=1", 1, true), case[1] .. ": the music of the violas is there")
    T.keys("u")
    eq(parts(), before, case[1] .. ": one u")
    eq(lines(), "Violini | Viole | Violoncelli", case[1] .. ": the list after u")
  end
end)

test("a new key in the name of a staff takes the place of the key that `:staff.transpose` gave it", function()
  local _, P = start()
  type_list({ "Clarinetto in Sib" })
  T.keys("<CR>:staff.transpose F<CR>:score.staves<CR>")
  eq(score_text(P), "Clarinetto in Sib treble in F", "what the part keeps")
  T.keys("ccClarinetto in La<Esc>:w<CR>")
  eq(said(), "Clarinetto in Sib is Clarinetto in La now (treble clef, in A)", "what :w says")
  eq(score_text(P), "Clarinetto in La treble in A", "the staff")
end)

test("the key of an instrument in parentheses is the key of the part", function()
  local _, P = start()
  type_list({ "Anna (Clarinet in A)", "Bruno (corno in Re)" })
  eq(score_text(P), "Anna treble in A\nBruno treble in D", "the parts")
  eq(lines(), "Anna (clarinet in A) | Bruno (horn in D)", "the list")
  T.keys("ggf(C(clarinet)<Esc>:w<CR>")
  eq(said(), "Anna is clarinet now (treble clef, in Bb)", "what :w says")
  eq(score_text(P), "Anna treble in Bb\nBruno treble in D", "the parts after the key is gone")
end)

test("a staff with music is deleted only after a yes", function()
  start()
  type_list({ "Violini", "Viole" })
  give_music("Viole")
  T.keys("Gdd:w<CR>")
  T.ok(T.screen(80, 24):find("Viole: 1 clip", 1, true), "the float says what goes")
  T.keys("n")
  eq(parts(), "Violini | Viole=1", "no keeps it")
  T.keys(":w<CR>y")
  eq(parts(), "Violini", "yes deletes it")
  T.keys("u")
  eq(parts(), "Violini | Viole=1", "and u brings it back")
end)

test("a staff with no clip is deleted at once, but not with a sound that the user chose", function()
  start()
  type_list({ "Violini", "Arpa", "Timpani", "Viole" })
  part_named("Viole"):add_device("gain")
  part_named("Violini"):devices()[1]:set("sustain", 0.3)
  paw.flush()
  api.undo_checkpoint()
  T.keys("ggj2dd:w<CR>")
  eq(parts(), "Violini | Viole", "the harp and the timpani as they were made")
  T.keys("dd:w<CR>")
  T.ok(T.screen(80, 24):find("Viole: its devices", 1, true), "two devices: " .. T.screen(80, 24))
  T.keys("nggdd:w<CR>")
  T.ok(T.screen(80, 24):find("Violini: its devices", 1, true), "a synth that was changed: " .. T.screen(80, 24))
end)

test("a name that the table does not know makes nothing, and the message has the nearest names", function()
  start()
  type_list({ "Violini", "Voilla", "Violoncelli" })
  eq(parts(), "", "no part is made")
  T.ok(said():find("line 2 does not read: no instrument `Voilla`: Viola?", 1, true), said())
  T.keys("ccViola<Esc>:w<CR>")
  eq(parts(), "Violini | Viola | Violoncelli", "the cursor was on the line to correct")
end)

test("in the list <Tab> completes a name, == puts the staves in score order and K explains one", function()
  start()
  T.keys(":score.staves<CR>")
  T.ok(T.screen(80, 24):find("a name on each line: 2 Flauti, Horn in F", 1, true), "an empty list says what to type")
  T.keys("iViole<CR>Corn<Tab><CR>2 Flau<Tab><Tab><Esc>")
  eq(lines(), "Viole | Corno | 2 Flauti", "the names in the language of the list first")
  T.keys("gg=G")
  eq(lines(), "2 Flauti | Corno | Viole", "in the order of a score")
  T.keys("GK")
  eq(T.hover_text(), "Viole\nViola, of the strings\nAlto clef\nSounds from C3 to E6", "K")
end)

test("a staff with no clip takes the first note as a clip as long as the score", function()
  local view = start()
  type_list({ "Violini", "Viole" })
  T.keys("G<CR>")
  T.keys(":notation.value quarter<CR>")
  T.expect_screen("blank-staves", 80, 24, { styles = false, rows = { 2, 22 } })
  T.keys("ic<Esc>")
  eq(parts(), "Violini | Viole=1", "the note is in the part of the cursor")
  eq(view:clip():get().length, 128, "32 bars")
  T.keys("u")
  eq(#part_named("Viole"):clips(), 0, "u takes the clip away too")
  eq(view:clip():get().part, part_named("Viole").id, "the cursor is on the blank staff again")
  T.keys("<C-r>")
  eq(parts(), "Violini | Viole=1", "redo")
  T.keys(":score.staves<CR>gg<CR>ig<Esc>")
  eq(parts(), "Violini=1 | Viole=1", "<CR> on another line goes to its staff")
end)

test("the first letter on a blank staff is a note in the middle of the staff, as it sounds", function()
  for name, pitch in pairs({ Flauto = 72, Viole = 60, Tenore = 60, Violoncelli = 48, Contrabbassi = 36 }) do
    start()
    type_list({ name })
    T.keys("<CR>ic<Esc>")
    eq(part_named(name):clips()[1]:notes()[1].pitch, pitch, name)
  end
end)

test("a double bass has an 8 below its clef in the score, which is at concert pitch", function()
  local _, P = start()
  type_list({ "Violoncelli", "Contrabbassi" })
  eq(P.score_layout().staves, { "bass", "bass8" }, "the staves of the score")
  T.keys("<CR>:part Contrabbassi<CR>")
  eq(P.part_layout(part_named("Contrabbassi").id).staves, { "bass" }, "the part is as its player reads it")
end)

local model_keys = dofile("tests/tools/model_keys.lua")(T)

test("blank staves: 150 keys from a fixed seed keep the rules of each key", function()
  model_keys({
    what = "a score with no music",
    seed = 7,
    count = 150,
    open = function()
      start()
      type_list({ "Violini", "Viole", "Piano (grand staff)" })
      T.keys("gg<CR>")
    end,
    state = parts,
    motions = { "h", "l", "j", "k", "w", "b", "W", "0", "$", "<C-j>", "<C-k>", "]]", "[[", "yy", "K<Esc>" },
    changes = { "<CR>", "ic<Esc>", "iceg<Esc>", "x", "dd", "D", "p", "+", "}", "Vd", "v$d", "gs" },
  })
end)

test("`:s1,s2 staff.condense` puts these two staves on one, and no other pair", function()
  local _, P = start()
  type_list({ "Flauto 1", "Flauto 2", "Oboe 1", "Oboe 2", "Viola" })
  T.keys(":score<CR>")
  local function units()
    local out = {}
    for i, u in ipairs(P.score_layout().units) do
      out[i] = u.name
    end
    return table.concat(out, " | ")
  end
  T.keys(":s3,s4 staff.condense<CR>")
  eq(units(), "Flauto 1 | Flauto 2 | Oboe 1.2 | Viola", "the oboes alone")
  T.keys(":s2,s3 staff.condense<CR>")
  T.ok(said():find("two staves go on one", 1, true), "three players: " .. said())
  T.keys(":s1,s4 staff.condense<CR>")
  T.ok(said():find("two staves go on one", 1, true), "five players: " .. said())
  T.keys(":s2 staff.condense<CR>")
  T.ok(said():find("two staves go on one", 1, true), "one player: " .. said())
  T.keys(":s3 staff.condense<CR>")
  eq(units(), "Flauto 1 | Flauto 2 | Oboe 1 | Oboe 2 | Viola", "again: a staff each")
  T.keys("u")
  eq(units(), "Flauto 1 | Flauto 2 | Oboe 1.2 | Viola", "u")
  T.keys(":s3,s4 staff.condense<CR>")
  T.keys("u:s3 staff.condense off<CR>:s4,s5 staff.condense<CR>")
  T.ok(said():find("Oboe 2 and Viola cannot share a staff", 1, true), "other clefs: " .. said())
end)

test("the low part of a pair shares the staff at its sounding pitch, and goes back an octave alone", function()
  local _, P = start()
  type_list({ "Fagotto", "Controfagotto", "Violoncelli", "Contrabbassi" })
  T.keys(":score<CR>")
  local alone = score_text(P)
  T.keys(":s1,s2 staff.condense<CR>")
  T.keys(":s2,s3 staff.condense<CR>")
  T.ok(said():find("^Violoncelli and Contrabbassi"), "what the second says: " .. said())
  local layout = P.score_layout()
  eq({ #layout.units, table.concat(layout.staves, " ") }, { 2, "bass bass" }, "two staves")
  T.keys(":s1 staff.condense off<CR>")
  eq(#P.score_layout().units, 3, "the strings stay together")
  T.keys(":s3 staff.condense off<CR>")
  eq(score_text(P), alone, "a staff each again")
end)

test("a change of clef keeps the octave of the staff", function()
  local _, P = start()
  type_list({ "Contrabbassi" })
  T.keys("<CR>ic<Esc>:3<CR><localleader>Ctreble<CR>:5<CR><localleader>Cbass<CR>")
  local clefs = {}
  for _, m in ipairs(P.score_layout().measures) do
    clefs[#clefs + 1] = m.clef_change and m.number .. " " .. m.clef_change[1] or nil
  end
  eq(clefs, { "3 treble8", "5 bass8" }, "the clefs that change")
end)

test("a list that the user keeps makes the staves of the next project, as the file was changed by hand", function()
  local _, P = start()
  type_list({ "Violin", "Piano" })
  T.keys(":score.staves.save My two<CR>")
  local file = paw.templates.find("notation.staves", "My two").template.path
  T.after(function() os.remove(file) end)
  eq(T.read_file(file), "# The staves of a score: `:help score.staves`\nViolin\nPiano\n", "the file is the list")
  T.write_file(file, "# Two of them\nViola 1 + 2\nPiano\n")
  T.keys(":new!<CR>")
  T.keys(":score.staves my two<CR>:w<CR>")
  eq(score_text(P), "Viola 1.2 alto\nPiano treble+bass", "a line with # is a comment")
end)

test("a line that cannot be a staff makes nothing and says what to type", function()
  start()
  for _, case in ipairs({
    { "Flauto 1 + 2 + 3", "a staff takes two players" },
    { "Coro (SATB)", "a line for each of Soprano, Alto, Tenor and Bass" },
    { "Wagner tuba", "`Wagner tuba (tuba)` for a name of your own" },
    { "Violini molto divisi", "`Violini molto divisi (violini)` for a name of your own" },
    { "Erhu", "`Erhu (treble clef)` for a name of your own" },
    { "B 2asso", "`B 2asso`: basso? Or `B 2asso (basso)`" },
    { "Violini + + Viole", "a `+` stands between two players" },
  }) do
    T.keys("<Esc>:new!<CR>")
    type_list({ "Viola", case[1] })
    T.ok(said():find(case[2], 1, true), case[1] .. ": " .. said())
    eq(parts(), "", case[1] .. " makes no part")
  end
end)

test("a new name in the list takes the place of the one that `:staff.name` gave", function()
  local _, P = start()
  type_list({ "Violini" })
  T.keys("gg<CR>:staff.name Primi | I<CR>")
  eq({ P.instruments()[1].name, P.instruments()[1].short }, { "Primi", "I" }, "the name that was given")
  T.keys(":score.staves<CR>ccViole<Esc>:w<CR>")
  eq({ P.instruments()[1].name, P.instruments()[1].short }, { "Viole", "Vle." }, "the name of the list")
end)

test("a part of a file with no transposition is written as it sounds, whatever its name says", function()
  local _, P = start()
  type_list({ "Clarinetto in Sib", "Corno in Fa" })
  T.keys("gg<CR>ic<Esc>:score.staves<CR>G<CR>ic<Esc>")
  local path = T.scratch .. "/plain.musicxml"
  T.keys(":export " .. path .. "<CR>")
  local text, count = T.read_file(path):gsub("%s*<transpose>.-</transpose>", "", 1)
  eq(count, 1, "the clarinet of the file has no transposition now")
  T.write_file(path, text)
  T.keys(":open! " .. path .. "<CR>")
  eq(score_text(P), "Clarinetto in Sib treble\nCorno in Fa treble in F", "the parts of the file")
end)

test("every list of paw reads, by its name in small letters", function()
  start()
  for _, entry in ipairs(paw.templates.list("notation.staves")) do
    if entry.layer == "extension" then
      T.start()
      T.keys(":score.staves " .. entry.name:lower() .. "<CR>:w<CR>")
      T.ok(said():find("with paw's synth", 1, true), entry.name .. ": " .. said())
    end
  end
end)

test("a new part has the sound of the user's part template that is named for its instrument", function()
  start()
  local part = paw.add_part({ name = "Sampled" })
  part:add_device("drums")
  paw.templates.save("part", "Violini", { at = { part = part.id } })
  local file = paw.templates.find("part", "Violini").template.path
  T.after(function() os.remove(file) end)
  start()
  type_list({ "Violin I", "Viola" })
  eq(said(), "2 new staves, 1 with your part templates, 1 with paw's synth", "what :w says")
  eq(part_named("Violin I"):devices()[1].kind, "drums", "the device of the template")
end)

--- The parts of a MusicXML or LilyPond file in their order, `[ ]` around
--- those that have a bracket.
local function shape_of(path)
  local out = {}
  for line in T.read_file(path):gmatch("[^\n]+") do
    out[#out + 1] = line:match("<part%-name>(.-)</part%-name>")
      or line:match(' instrumentName = "(.-)"')
      or ((line:find('group type="start"', 1, true) or line:find("StaffGroup", 1, true) or line:find(
        "ChoirStaff",
        1,
        true
      )) and "[")
      or ((line:find('group type="stop"', 1, true) or line == "  >>" and out[#out] ~= "Piano" and out[#out] ~= "Celesta") and "]")
      or nil
  end
  if path:find("%.ly$") then out[#out] = nil end
  return table.concat(out, " ")
end

test("an export has the parts in the order of the score, with the brackets of the families", function()
  start()
  type_list({ "Viole", "Piano", "2 Flauti", "Violoncelli", "Tenore", "2 Oboi", "Celesta", "Soprano", "Tromba in Sib" })
  T.keys("gg=G:w<CR>")
  for _, ext in ipairs({ "musicxml", "ly" }) do
    local path = T.scratch .. "/ordered." .. ext
    T.keys(":export " .. path .. "<CR>")
    eq(shape_of(path), "[ 2 Flauti 2 Oboi ] Tromba in Sib Celesta Piano [ Soprano Tenore ] [ Viole Violoncelli ]", ext)
  end
end)

test("a score that comes from a file keeps its order, and a name with words under its notes is a voice", function()
  local _, P = start()
  type_list({ "Viola", "Flauto", "Violetta (soprano)", "Alfredo (tenore)", "Arpa" })
  for _, name in ipairs({ "Violetta", "Alfredo" }) do
    T.keys(":score.staves<CR>gg/" .. name .. "<CR><CR>ic<Esc>0:notation.lyric Ah<CR>")
  end
  local before = score_text(P)
  T.keys(":export " .. T.scratch .. "/file-order.musicxml<CR>")
  T.keys(":open! " .. T.scratch .. "/file-order.musicxml<CR>")
  eq(score_text(P), before, "the same staves and brackets")
  eq(before:match("%[Violetta.*%]"), "[Violetta treble\nAlfredo treble8]", "the bracket of the voices")
end)
