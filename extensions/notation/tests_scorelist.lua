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

test("a name that two instruments have is the one of its neighbours", function()
  local _, P = start()
  for _, case in ipairs({
    { { "Violons I", "Violons II", "Altos", "Violoncelles", "Contrebasses" }, "treble treble alto bass bass8" },
    { { "Sopranos", "Altos", "Ténors", "Basses" }, "treble treble treble8 bass" },
    { { "Violini", "Viole", "Violoncelli", "Bassi" }, "treble alto bass bass8" },
    { { "Soprani", "Contralti", "Tenori", "Bassi" }, "treble treble treble8 bass" },
  }) do
    T.start()
    type_list(case[1])
    eq(table.concat(P.score_layout().staves, " "), case[2], table.concat(case[1], ", "))
    local bass = P.transposition(paw.parts()[#case[1]].id)
    eq(bass ~= nil, case[1][1]:find("^Viol") ~= nil, case[1][#case[1]] .. " sounds an octave lower")
  end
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
