-- Tests of the style of a score: the buffer and the commands that change
-- it, what a printed part takes from it, the files that keep it, and the
-- texts of the first page. Loaded by tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

--- A score of an oboe and a cello, or of the parts of `names`, shown as
--- pages. Gives the parts.
local function score(names)
  T.start()
  local view = T.extension("notation")
  T.after(function()
    view.page, view.parts = false, nil
  end)
  local parts = {}
  for i, name in ipairs(names or { "Oboe", "Cello" }) do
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

--- The last message without what a change did to the pages, and that.
local function said()
  local text = T.last_message()
  local change, result = text:match("^(.-) · (.*)$")
  return change or text, result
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
    eq({ (said()), printed() }, { case[2], case[3] }, case[1])
  end
end)

test("score style: a change says what the pages are, and when the height of a staff doesn't fit", function()
  local names = {}
  for i = 1, 40 do
    names[i] = "Part " .. i
  end
  local parts = score(names)
  local fits = tonumber((printed():match("^%S+")))
  eq(fits < 4, true, "40 staves are small on A4: " .. fits)
  keys(":score.style<CR>/^staff-size<CR>")
  T.settle()
  keys("-")
  T.settle()
  local smaller = tonumber((line():match("= (%S+) mm")))
  eq(smaller < fits, true, "`-` of auto starts at the height on the page: " .. line())
  local change, result = said()
  eq(change, "the score: staff-size " .. smaller .. " mm")
  T.contains(result, "1 page, ", "the pages and the bars of a line")
  keys(":score.style staff-size=8<CR>")
  T.settle()
  T.contains(select(2, said()), "does not fit: the staff is " .. fits .. " mm", "a wish that is too large")
  keys("-")
  eq(line(), "staff-size = " .. smaller .. " mm", "`-` of it starts at the height on the page")
  keys(":score.style staff-size&<CR>")
  T.settle()
  T.contains(select(2, said()), "staff " .. fits .. " mm", "`auto` says the height")
  for _, press in ipairs({ ":score.style staff-size=6<CR>", ":score.style staff-size=9<CR>", "u" }) do
    keys(press)
    api.undo_checkpoint()
  end
  T.settle()
  T.contains(T.last_message(), "; now staff-size 6 mm · does not fit: ", "the value after an undo")
  keys("5-:score.style stave=5<CR>")
  local newest = T.last_message()
  T.contains(newest, "no option `stave`", "the newer message")
  T.settle()
  eq({ T.last_message(), T.message() }, { newest, newest }, "a late result does not cover a newer message")
  keys(":score.style staff-size&<CR>")
  T.settle()
  keys(":score.style staff-size=5<CR>")
  parts[1]:clips()[1]:add_note(T.note(64, 2, 1))
  paw.flush()
  T.settle()
  eq({ said() }, { "the score: staff-size 5 mm" }, "nothing is said of the pages before an edit")
end)

test(
  "score style: a key on the height of a staff lays no pages of a long score, and the message corrects it",
  function()
    local names = {}
    for i = 1, 30 do
      names[i] = "Part " .. i
    end
    local parts = score(names)
    parts[1]:add_clip({ start = 8, length = 72, notes = { T.note(60, 8, 1) } })
    paw.flush()
    local page = require("notation.page")
    local fits, laid = tonumber((printed():match("^%S+"))), page.fitted
    T.after(function() page.fitted = laid end)
    keys(":score.style<CR>/^staff-size<CR>")
    local count = 0
    page.fitted = function(...)
      count = count + 1
      return laid(...)
    end
    keys("-")
    eq({ count, line() }, { 0, "staff-size = 6.5 mm" }, "the first press")
    page.fitted = laid
    T.settle()
    T.contains(select(2, said()), "does not fit: the staff is " .. fits .. " mm", "the result")
    keys("-")
    eq(
      tonumber((line():match("= (%S+) mm"))) < fits,
      true,
      "the next press starts at the height on the page: " .. line()
    )
  end
)

test("score style: the buffer, K and the completion say that an option is of the printed page", function()
  score()
  keys(":score.style<CR>/^paper<CR>K")
  T.contains(T.hover_text(), "printed page", "K")
  keys("<Esc>")
  local seen = 0
  for _, row in ipairs(select(3, paw.textbuf.here()).lines) do
    seen = seen + (row.text:find("Seen on the printed page", 1, true) and 1 or 0)
  end
  eq(seen, 1, "the text says it once")
  local first = paw.commands.complete("score.style pap")[1]
  T.contains(first.desc, "Printed page: ", "the completion")
end)

test("score style: a key on the style of a part that is gone says so, and a new project stops the pages", function()
  local parts = score()
  keys(":part Cello<CR>:staff.style<CR>/^staff-size<CR>")
  api.part_remove(parts[2].id)
  paw.flush()
  keys("+")
  T.contains(T.last_message(), "the part of this style is gone", "the message")
  local gone = T.message_mark()
  keys("u")
  for _, m in ipairs(T.messages_since(gone)) do
    eq(m.level, "info", "an undo that takes the part back does not warn: " .. m.text)
  end
  score()
  keys(":staff.style<CR>/^staff-size<CR>+")
  local mark = T.message_mark()
  api.project_new()
  paw.flush()
  T.settle()
  for _, m in ipairs(T.messages_since(mark)) do
    eq(m.level ~= "error", true, m.text)
  end
end)

test("score style: a file gives each part its own style back, whatever the names are", function()
  local style = require("notation.style")
  local names = {
    "Violin #1",
    'The "first"',
    "a] [b",
    " two  spaces ",
    "back\\slash",
    'end\\"',
    "[parts]",
    "=",
    "Ñandú",
    "tab\there",
    "Horn",
    "Horn",
    "Horn",
    "#",
    '"',
  }
  local parts = score(names)
  local sizes = {}
  for i, part in ipairs(parts) do
    sizes[i] = 5 + i / 10
    style.put({ kind = "part", part = part.id }, { ["staff-size"] = sizes[i] })
  end
  local text = style.text(style.captured())
  for _, part in ipairs(parts) do
    style.put({ kind = "part", part = part.id }, {})
  end
  local sheet, problems = style.parse(text)
  eq(#problems, 0, "each line reads in\n" .. text)
  style.apply(sheet)
  for i, part in ipairs(parts) do
    eq(style.own({ kind = "part", part = part.id })["staff-size"], sizes[i], names[i] .. " " .. i)
  end
end)

test("score style: a section without a number is for each part of the name that has none", function()
  local style = require("notation.style")
  local parts = score({ "Horn", "Horn", "Oboe" })
  local sheet = style.parse(
    '[parts]\nstaff-size = 6 mm\n[part "Horn"] # both\nstaff-size = 8 mm\n[part "Horn" 2]\nstaff-size = 9 mm\n'
  )
  style.apply(sheet)
  eq({ printed(parts[1]), printed(parts[2]), printed(parts[3]) }, { "8 a4", "9 a4", "6 a4" }, "in the song")
end)

test("score style: the option that was there before says what to write now", function()
  T.extension("notation")
  paw.opt.notation_sheet = "a3"
  T.contains(T.last_message(), ":score.style paper=a3", "the message")
  paw.opt.notation_sheet = nil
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
    ":score.style staff-size=5 paper=a3<CR>:staff.style staff-size=8<CR>:staff.style all staff-size=7.5<CR>:score.style.save small<CR>:score.style.save own project<CR>"
  )
  local kept = {}
  for _, entry in ipairs(paw.templates.list("notation.style")) do
    kept[#kept + 1] = entry.name .. " " .. entry.origin
  end
  table.sort(kept)
  eq(kept, { "own project", "small user" }, "the files")
  keys(":score.style all&<CR>:staff.style all&<CR>:staff.style all all&<CR>")
  eq({ printed(), printed(parts[1]) }, { "7 a4", "7 a4" }, "back to paw's own")
  keys(":score.style.load own<CR>")
  eq({ printed(), printed(parts[1]) }, { "5 a3", "8 a4" }, "the score and the part of that name")
  keys(":undo<CR>")
  paw.opt.notation_style = "small"
  eq({ printed(), printed(parts[1]) }, { "5 a3", "8 a4" }, "the style of every song")
  keys(":score.style staff-size=6<CR>")
  eq(
    { printed(), printed(parts[2]) },
    { "6 a3", "7.5 a4" },
    "the song's own value wins, and a part has the size of every part"
  )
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

test("score texts: a long title takes two lines, and the music starts under them", function()
  score()
  local page, texts = require("notation.page"), require("notation.texts")
  local layout = require("notation.parts").score_layout({})
  page.plan(layout)
  local function first_page()
    local eng = page.plan(layout, true)
    local ops, lines = {}, {}
    page.paper(ops, eng, 0, 0, { heading = texts.of("score"), only = 1 })
    for _, op in ipairs(ops) do
      if op[1] == "t" and op[4]:find("title") then lines[#lines + 1] = op end
    end
    return lines, eng.pages[1].systems[1].y
  end
  keys(":score.title A title<CR>")
  local short, start = first_page()
  keys(":score.title " .. ("A long title that goes on "):rep(4) .. "<CR>")
  local long, under = first_page()
  eq({ #short, #long }, { 1, 2 }, "the lines")
  eq({ long[1][6], long[2][6] }, { short[1][6], short[1][6] }, "in letters of the same size")
  eq(long[2][3] - long[1][3] >= long[1][6], true, "the second line is under the first")
  eq({ under > start, under > long[2][3] + long[2][6] }, { true, true }, "the music is lower, under the second line")
  -- A text of any length has letters that can be read and fits its room.
  local function width(text) return #text end
  for _, case in ipairs({
    { "a b", 3, 1, 1 },
    { "aaa bbb", 5, 2, 1 },
    { ("ab "):rep(30), 20, 4, 0.7 },
    { ("x"):rep(50), 20, 2, 0.7 },
  }) do
    local lines, scale = texts.wrap(case[1], case[2], width)
    eq({ #lines, scale }, { case[3], case[4] }, case[1])
    for _, each in ipairs(lines) do
      eq(width(each) * scale <= case[2], true, "fits: " .. each)
    end
  end
end)

test("score texts: a character that no font has is named when the text is written, and at the export", function()
  score()
  keys(":score.subtitle さくら サクラ<CR>")
  eq(T.last_message(), "subtitle: さくら サクラ", "kana are drawn")
  keys(":score.title 桜の歌<CR>")
  T.contains(T.last_message(), "paw has no font for 桜歌", "the command")
  local page, parts = require("notation.page"), require("notation.parts")
  local out = T.scratch_dir("kanji") .. "/page.pdf"
  local written, count, note = page.export(parts.score_layout({}), out, "pdf", require("notation.texts").of("score"))
  T.contains(page.wrote("the score", written, count, note), "paw has no font for 桜歌", "the export")
end)
