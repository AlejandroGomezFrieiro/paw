-- Tests of the style of a score: the buffer and the commands that change
-- it, what a printed part takes from it, the files that keep it, and the
-- texts of the first page. Loaded by tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

--- A score of an oboe and a cello, shown as pages. Gives the parts.
local function score()
  T.start()
  local view = T.extension("notation")
  T.after(function()
    view.page, view.parts = false, nil
  end)
  local parts = {}
  for i, name in ipairs({ "Oboe", "Cello" }) do
    parts[i] = paw.add_part({ name = name })
    parts[i]:add_clip({ start = 0, length = 8, notes = { T.note(60, 0, 4), T.note(62, 4, 4) } })
  end
  paw.cursor.set_part(parts[1])
  paw.flush()
  keys(":score<CR>")
  api.undo_checkpoint()
  return parts, view
end

--- The height of a printed staff and the paper: of the score, or of a part.
local function printed(part)
  local parts, page = require("notation.parts"), require("notation.page")
  local layout = part and parts.part_layout(part.id) or parts.score_layout({})
  local geo = page.plan(layout, true).geometry
  return geo.staff_mm .. " " .. geo.paper
end

--- The line of the buffer at the cursor, without its comment.
local function line()
  local _, _, text, cursor = paw.textbuf.here()
  return (text:line(cursor.row):gsub("%s*#.*", ""):gsub("%s+", " "))
end

test("score style: a key in the buffer changes the printed page at once, and u takes it back", function()
  score()
  eq(printed(), "7 a4", "the page of the start")
  keys(":score.style<CR>/staff-size<CR>")
  for _, case in ipairs({
    { "3+", "staff-size = 8.5 mm", "8.5 a4" },
    { ".", "staff-size = 10 mm", "10 a4" },
    { "2-", "staff-size = 9 mm", "9 a4" },
    { "u", "staff-size = 10 mm", "10 a4" },
    { "<C-r>", "staff-size = 9 mm", "9 a4" },
    { "3u", "staff-size = auto", "7 a4" },
    { "k+", "paper = letter", "7 letter" },
    { "Vj+", "paper = a3", "7.5 a3" },
    { "u", "paper = letter", "7 letter" },
  }) do
    keys(case[1])
    eq({ line(), printed() }, { case[2], case[3] }, "after " .. case[1])
  end
end)

test("score style: the text changes nothing until :w, which is one undo step, and an error is at its line", function()
  local parts = score()
  keys(":score.style<CR>/staff-size<CR>f=wcwx<Esc>:w<CR>")
  eq(
    T.last_message():match("^line %d+ does not read: `staff%-size` takes 2 to 20 mm, or auto, not `x`") ~= nil,
    true,
    T.last_message()
  )
  eq(line(), "staff-size = x", "the cursor is at the line")
  keys("f=wcw6<Esc>ggjA Duet # 2<Esc>/smallest<CR>+")
  eq({ line(), printed() }, { "smallest-staff-size = 4 mm", "7 a4" }, "a step in a changed text waits")
  keys(":w<CR>")
  eq(printed(), "6 a4", "`:w` applies the text: " .. T.last_message())
  eq(api.project_get().meta.title, "Duet # 2", "the title is the whole line")
  eq(
    api.project_get().meta.notation.style.score,
    { ["staff-size"] = 6, ["smallest-staff-size"] = 4 },
    "only what differs"
  )
  keys("u")
  eq({ printed(), api.project_get().meta.title }, { "7 a4", nil }, "one step back")
  keys(":staff.style<CR>")
  eq(
    paw.textbuf.current().buf ~= nil and select(2, paw.textbuf.here()).target,
    "paw://score/part/" .. parts[1].id .. "/style",
    "a part's own"
  )
end)

test("score style: <Tab> completes an option and its value, and K says what it is", function()
  score()
  keys(":score.style<CR>/staff-distance<CR>opap<Tab>")
  eq(line(), "paper = ", "the option")
  keys("a<Tab><Tab><Esc>")
  eq(line(), "paper = a3", "the second value that begins with a")
  keys("u/tempo-letters<CR>K")
  local said = T.hover_text()
  for _, words in ipairs({ "tempo-letters = bold", "roman, italic, bold, bold-italic", ":score.style tempo-letters=" }) do
    eq(said:find(words, 1, true) ~= nil, true, words .. " in " .. said)
  end
end)

test("score style: each option has an Ex form, and a line of them does all or nothing", function()
  score()
  for _, case in ipairs({
    { "staff-size=5 paper=a3", "the score: paper a3, staff-size 5 mm", "5 a3" },
    { "staff-size+=0.5", "the score: staff-size 5.5 mm", "5.5 a3" },
    { "staff-size", "staff-size=5.5 mm", "5.5 a3" },
    { "paper& staff-size-=1", "the score: paper a4, staff-size 4.5 mm", "4.5 a4" },
    { "paper=a3 staff-size=50", "`staff-size` takes 2 to 20 mm, or auto, not `50`", "4.5 a4" },
    { "paper=a3 stave=5", "no option `stave`: `:score.style` shows them all", "4.5 a4" },
    { "paper+=1", "`paper` takes a4, letter, a3, not a sum", "4.5 a4" },
    { "all&", "the score: staff-size auto", "7 a4" },
  }) do
    keys(":score.style " .. case[1] .. "<CR>")
    eq({ T.last_message(), printed() }, { case[2], case[3] }, case[1])
  end
end)

test("score style: a printed part has its own size, and takes the letters of the score", function()
  local parts = score()
  local style = require("notation.style")
  keys(":score.style staff-size=5 paper=a3 title-letters=italic<CR>")
  eq({ printed(parts[1]), style.look(parts[1].id).title_letters }, { "7 a4", "italic" }, "the sheet is not the score's")
  keys(":staff.style all staff-size=8<CR>:part Cello<CR>:staff.style staff-size=9<CR>")
  eq({ printed(parts[1]), printed(parts[2]), printed() }, { "8 a4", "9 a4", "5 a3" }, "every part, one part, the score")
  keys(":staff.style staff-size&<CR>")
  eq(printed(parts[2]), "8 a4", "a part goes back to what every part has")
end)

test("score style: a style is kept in a file of the user or of the project, and can be every song's", function()
  local parts = score()
  keys(
    ":score.style staff-size=5 paper=a3<CR>:staff.style staff-size=8<CR>:score.style.save small<CR>:score.style.save own project<CR>"
  )
  local kept = {}
  for _, entry in ipairs(paw.templates.list("notation.style")) do
    kept[#kept + 1] = entry.name .. " " .. entry.origin
  end
  table.sort(kept)
  eq(kept, { "own project", "small user" }, "the files")
  keys(":score.style all&<CR>:staff.style all&<CR>")
  eq({ printed(), printed(parts[1]) }, { "7 a4", "7 a4" }, "back to paw's own")
  keys(":score.style.load own<CR>")
  eq({ printed(), printed(parts[1]) }, { "5 a3", "8 a4" }, "the score and the part of that name")
  keys(":undo<CR>")
  paw.opt.notation_style = "small"
  eq({ printed(), printed(parts[1]) }, { "5 a3", "8 a4" }, "the style of every song")
  keys(":score.style staff-size=6<CR>")
  eq({ printed(), printed(parts[2]) }, { "6 a3", "7 a4" }, "the song's own value wins, and a part has its own sheet")
  paw.opt.notation_style = "none"
  keys(":score.style staff-size&<CR>")
  eq(printed(), "7 a4", "a style that is not there gives nothing")
end)

test("score texts: a command writes each text of the first page, says it, and takes it away", function()
  score()
  local ops = {}
  for _, case in ipairs({
    { "score.composer Clara Schumann", "composer: Clara Schumann", "Clara Schumann" },
    { "score.composer", "composer: Clara Schumann", "Clara Schumann" },
    { "score.composer off", "composer taken away", nil },
    { "score.composer", "no composer: `:score.composer ...` writes one", nil },
    { "undo", nil, "Clara Schumann" },
  }) do
    keys(":" .. case[1] .. "<CR>")
    if case[2] then eq(T.last_message(), case[2], case[1]) end
    eq(api.project_get().meta.composer, case[3], "the composer after " .. case[1])
  end
  keys(":score.copyright 2026 the publisher<CR>")
  local page = require("notation.page")
  local eng = page.plan(require("notation.parts").score_layout({}), true)
  page.paper(ops, eng, 0, 0, { heading = require("notation.texts").of("score"), only = 1 })
  local at = {}
  for _, op in ipairs(ops) do
    if op[1] == "t" then at[op[4]] = { op[3], op[10] } end
  end
  eq({ at["Clara Schumann"][2], at["2026 the publisher"][2] }, { "serif", "serif" }, "serif letters")
  eq(at["Clara Schumann"][1] < at["2026 the publisher"][1], true, "the copyright is at the foot")
end)
