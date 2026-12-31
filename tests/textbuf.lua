-- Tests of the listings edited as text (paw/textbuf.tl and
-- paw/views/partlist.lua): reading and writing lines, each kind of edit,
-- the plan `:w` shows, one undo step, and buffers that fall behind the
-- project. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local L = paw.layout
local tb = paw.textbuf

local W, H = 160, 48
local initial = L.capture()

local function start()
  return T.start({
    setup = function()
      L.restore(initial)
      for _, buf in ipairs(L.buffers_list()) do
        if buf.type == "textbuf" then L.buf_delete(buf) end
      end
    end,
  })
end

local keys = T.keys

local function line(n) return T.buffer_lines()[n] end

local function names()
  local out = {}
  for i, id in ipairs(api.part_list()) do
    out[i] = api.part_get(id).name
  end
  return table.concat(out, " ")
end

--- The first word of each line of the buffer.
local function names_in_buffer()
  local out = {}
  for i, l in ipairs(T.buffer_lines()) do
    out[i] = l:match("^%S+")
  end
  return table.concat(out, " ")
end

local function band()
  local drums = paw.add_part({ name = "Drums", volume = -3 })
  drums:add_device("synth")
  local bass = paw.add_part({ name = "Bass", volume = -6, pan = -0.1 })
  local pad = paw.add_part({ name = "Pad" })
  paw.flush()
  api.undo_checkpoint()
  return drums, bass, pad
end

test(
  ":enew opens an empty buffer in the window, :w with a name writes its lines to a new file, and only :w! replaces a file",
  function()
    start()
    keys(":enew<CR>")
    eq(table.concat(T.buffer_lines(), "|"), "", "an empty buffer")
    keys("iverse<CR>chorus<Esc>:w<CR>")
    eq(T.message(), "an empty buffer is written to a file: `:w notes.txt`", ":w with no name says how")
    local path = T.scratch .. "/enew.txt"
    keys(":w " .. path .. "<CR>")
    eq(T.read_file(path), "verse\nchorus\n", "the lines are in the file")
    eq(T.message(), "wrote " .. path .. ": 2 lines", "and said")
    for _, row in ipairs({
      { "Gobridge<Esc>:w ", "verse\nchorus\n", path .. " exists: :w! replaces it", ":w keeps a file that is there" },
      { ":w! ", "verse\nchorus\nbridge\n", "wrote " .. path .. ": 3 lines", ":w! replaces it" },
    }) do
      keys(row[1] .. path .. "<CR>")
      eq(T.read_file(path), row[2], row[4])
      eq(T.message(), row[3], row[4])
    end
  end
)

test("deleting a part in paw://parts lists the lanes and clips that go with it", function()
  start()
  local _, bass = band()
  bass:add_clip({ name = "riff", start = 0, length = 4, notes = { { pitch = 40, start = 0, length = 1 } } })
  local lane = bass:automate("volume")
  lane:set_points({ { 0, -12 }, { 4, 0 } })
  paw.flush()
  api.undo_checkpoint()
  keys(":e paw://parts<CR>jdd:w<CR>")
  local said = {}
  for _, step in ipairs(paw.ui.views:get("textbuf.plan").shown) do
    said[#said + 1] = step.text
  end
  eq(
    table.concat(said, "|"),
    'delete Bass (0 devices, 1 clip)|This also deletes:|  the lane "Volume" (2 points)|  the clip riff (1 note)',
    "the plan"
  )
  keys("n")
  eq(names(), "Drums Bass Pad", "n: the dry run left the parts as they were")
end)

-- Edits ------------------------------------------------------------------------

test("cw renames a part, Ctrl-a changes its volume, and :w applies both as one undo step", function()
  start()
  local _, bass = band()
  keys(":e paw://parts<CR>")
  keys("jcwBassline<Esc>")
  eq(line(2):match("^Bassline  ") ~= nil, true, "cw leaves the spaces after the word: " .. line(2))
  keys("fv3<C-a>")
  eq(line(2):find("vol -3.0", 1, true) ~= nil, true, "Ctrl-a with a count adds to the number: " .. line(2))
  eq(tb.buf().state.text:modified(), true, "modified")
  eq(T.screen(W, H):find("[+]", 1, true) ~= nil, true, "the title says so")
  local plan = T.write_plan()
  eq(plan:find("rename Bass → Bassline", 1, true) ~= nil, true, "the plan renames: " .. plan)
  eq(plan:find("volume -6.0 → -3.0 dB", 1, true) ~= nil, true, "and sets the volume")
  eq(bass.name, "Bassline", "renamed")
  eq(bass.volume, -3, "louder")
  eq(tb.buf().state.text:modified(), false, "read again, unmodified")
  paw.undo()
  paw.flush()
  eq(bass.name, "Bass", "one undo takes the name back")
  eq(bass.volume, -6, "and the volume")
  eq(line(2):match("^Bass ") ~= nil, true, "the buffer follows the undo")
end)

test("dd deletes a part, yyp copies one with its devices, and moving lines orders them", function()
  start()
  local drums = band()
  keys(":e paw://parts<CR>")
  keys("Gdd")
  keys("ggyyp")
  keys("cwBeat<Esc>")
  -- Bass to the top.
  keys("Gddggp")
  eq(
    table.concat(T.buffer_lines(), "|"):gsub("%s+", " "):match("^Drums.-|Bass.-|Beat") ~= nil,
    true,
    "Bass after Drums, then the copy"
  )
  local plan = T.write_plan()
  eq(plan:find("delete Pad", 1, true) ~= nil, true, "the plan deletes: " .. plan)
  eq(plan:find("copy Drums as Beat (1 device", 1, true) ~= nil, true, "copies with the devices")
  eq(plan:find("move Bass from 2", 1, true) == nil, true, "Bass stays second")
  eq(names(), "Drums Bass Beat", "deleted, copied and in order")
  local beat = paw.part("Beat")
  eq(#beat:devices(), 1, "the copy has the devices")
  eq(beat.volume, drums.volume, "and the volume")
  paw.undo()
  eq(names(), "Drums Bass Pad", "one undo puts it all back")
end)

test("a line moved is the part moved, not deleted and made again", function()
  start()
  local _, bass = band()
  local id = bass.id
  keys(":e paw://parts<CR>")
  keys("jddp")
  eq(line(3):match("^Bass") ~= nil, true, "Bass last")
  local plan = T.write_plan()
  eq(plan, "move Bass from 2 to 3", "a move alone")
  eq(names(), "Drums Pad Bass", "moved")
  eq(api.part_list()[3], id, "the same part")
end)

test("new lines make parts, with devices named on them", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys("GoLead  vol -12  ▸ synth<Esc>")
  local plan = T.write_plan()
  eq(plan:find("add Lead with synth", 1, true) ~= nil, true, "the plan adds: " .. plan)
  local lead = paw.part("Lead")
  eq(lead.volume, -12, "at its volume")
  eq(#lead:devices(), 1, "with its device")
  eq(api.part_list()[4], lead.id, "where the line is")
end)

test("flags, outputs and groups are fields of the line", function()
  start()
  local drums, bass = band()
  keys(":e paw://parts<CR>")
  -- Mute the bass with `r`, and send it out through the drums.
  keys("j0/---<CR>")
  keys("rM")
  keys("A  out Drums<Esc>")
  local plan = T.write_plan()
  eq(plan:find("Bass: mute on", 1, true) ~= nil, true, "mute: " .. plan)
  eq(plan:find("Bass: output → Drums", 1, true) ~= nil, true, "output")
  eq(bass.mute, true, "muted")
  eq(api.part_get(bass.id).output, drums.id, "routed")
  eq(line(2):find("out Drums", 1, true) ~= nil, true, "the line says so after reading again")
  -- An output to a part that is not there.
  keys("j$a  out Nowhere<Esc>:w<CR>")
  eq(paw.ui.focused ~= "textbuf.plan", true, "no plan")
end)

test(". repeats a change to the text, and u and Ctrl-r undo and redo it", function()
  start()
  local drums = band()
  keys(":e paw://parts<CR>")
  keys("fv<C-a>")
  keys("j.")
  eq(line(2):find("vol -5.0", 1, true) ~= nil, true, ". repeats Ctrl-a: " .. line(2))
  keys("A  color #ff0000<Esc>j.")
  eq(line(3):find("color #ff0000", 1, true) ~= nil, true, ". repeats an insert")
  keys("u")
  eq(line(3):find("color", 1, true), nil, "u undoes it")
  keys("<C-r>")
  eq(line(3):find("color #ff0000", 1, true) ~= nil, true, "Ctrl-r redoes it")
  keys("uuuu")
  eq(tb.buf().state.text:modified(), false, "undone to what was read")
  keys("u")
  eq(
    T.message(),
    "already at the oldest change: the project's own undo is `:undo`",
    "u says where the project's undo is"
  )
  drums.volume = -9
  api.undo_checkpoint()
  keys(":undo<CR>")
  eq(drums.volume, -3, ":undo in the buffer undoes the project")
  eq(T.message():match("^undid ") ~= nil, true, "and says what it undid: " .. T.message())
end)

local SUBSTITUTE = {
  { keys = ":%s/la/na/<CR>", want = "na la la", said = "1 substitution on 1 line" },
  { keys = ":%s/la/na/g<CR>", want = "na na na", said = "3 substitutions on 1 line" },
  { keys = ":%s/la/na/gc<CR>ynY", want = "na la na", said = "2 substitutions on 1 line" },
  { keys = ":%s/la/na/gc<CR>nA", want = "la na na", said = "2 substitutions on 1 line" },
  { keys = ":%s/la/na/gc<CR>q", want = "la la la", said = "0 substitutions on 0 lines" },
  { keys = ":%s/la$/x/g<CR>", want = "la la x", said = "1 substitution on 1 line" },
  { keys = ":%s/$/;/<CR>", want = "la la la;", said = "1 substitution on 1 line" },
  { keys = ":%s/^la/x/g<CR>", want = "x la la", said = "1 substitution on 1 line" },
  { keys = ":%s/^/> /<CR>", want = "> la la la", said = "1 substitution on 1 line" },
}

test(":s in a text buffer replaces each match with g, and asks for each one with c", function()
  for _, row in ipairs(SUBSTITUTE) do
    start()
    keys(":enew<CR>ila la la<Esc>")
    keys(row.keys)
    eq(line(1), row.want, row.keys)
    eq(T.message(), row.said, row.keys .. ": the message")
  end
end)

-- Other buffers -------------------------------------------------------------------

test("the sends buffer adds, changes and removes sends", function()
  start()
  local drums, bass, pad = band()
  local verb = paw.add_part({ name = "Verb" })
  drums:send(verb, -12)
  paw.flush()
  api.undo_checkpoint()
  keys(":e paw://sends<CR>")
  eq(#T.buffer_lines(), 1, "a line a send")
  eq(line(1):match("^Drums  → Verb  %-12%.0 dB  post$") ~= nil, true, "from, to, level, post: " .. line(1))
  keys("yyp0cwBass<Esc>")
  keys("k0f-3<C-a>")
  local plan = T.write_plan()
  eq(plan:find("add a send Bass → Verb at -12.0 dB", 1, true) ~= nil, true, "a send added: " .. plan)
  eq(plan:find("Drums → Verb: -12.0 → -9.0 dB", 1, true) ~= nil, true, "a level changed")
  eq(api.part_get(bass.id).sends[1].target, verb.id, "the bass sends")
  eq(api.part_get(drums.id).sends[1].level, -9, "the drums' level")
  keys("ggdd")
  plan = T.write_plan()
  eq(#api.part_get(drums.id).sends, 0, "a send removed: " .. plan)
  eq(pad.name, "Pad", "the other parts are left alone")
end)

test("the marks buffer moves, renames and adds marks and regions", function()
  start()
  paw.marks.add(0, { name = "Intro" })
  paw.regions.add(16, 16, "Verse")
  paw.flush()
  api.undo_checkpoint()
  keys(":e paw://marks<CR>")
  eq(line(1), "1.1  Intro", "a mark: where and its name")
  eq(line(2), "5.1  Verse  to 9.1", "a region: where it ends")
  keys("j<C-a>")
  eq(line(2), "6.1  Verse  to 9.1", "Ctrl-a moves it a bar")
  keys("oChorus<Esc>0i9.1  <Esc>")
  keys("$a  to 13.1<Esc>")
  local plan = T.write_plan()
  eq(
    plan:find("change the region Verse (5.1 to 9.1) to region Verse (6.1 to 9.1)", 1, true) ~= nil,
    true,
    "moved, with the start and the end: " .. plan
  )
  eq(plan:find("add the region Chorus (9.1 to 13.1)", 1, true) ~= nil, true, "added")
  local chorus = paw.regions.find("Chorus")
  eq(chorus.beat, 32, "at bar 9")
  eq(chorus.length, 16, "four bars long")
  eq(paw.regions.find("Verse").beat, 20, "Verse a bar later")
end)

-- Round trips, extensions and the window -------------------------------------------

test("a part list reads as aligned lines that read back as the same fields", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  eq(L.current().view, "textbuf", "the buffer is in this window")
  eq(tb.buf().name, "paw://parts", "named by its address")
  local text = T.buffer_lines()
  eq(#text, 3, "a line a part")
  eq(
    text[1]:match("^Drums%s+vol %-3%.0  pan C%s+%-%-%-  .*▸ ") ~= nil,
    true,
    "name, volume, pan, flags, devices: " .. text[1]
  )
  eq(text[2]:match("^Bass%s+vol %-6%.0  pan L10") ~= nil, true, "pan to the left: " .. text[2])
  -- Columns line up.
  eq(text[1]:find("vol", 1, true), text[3]:find("vol", 1, true), "the volumes line up")
  eq(tb.buf().state.text:modified(), false, "nothing changed")
  eq(T.screen(W, H):find("paw://parts", 1, true) ~= nil, true, "the window shows it")
end)

test("a line that does not read says why and stops the write", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys("A  vol loud<Esc>")
  local text = T.screen(W, H)
  eq(text:find("vol is in dB", 1, true) ~= nil, true, "the error is shown under the line")
  keys(":w<CR>")
  eq(paw.ui.focused ~= "textbuf.plan", true, "no plan")
  eq(names(), "Drums Bass Pad", "nothing changed")
  keys("jA  bogus<Esc>:w<CR>")
  eq(L.current().state.row, 1, "the cursor goes to the first line that does not read")
end)

test("names that would not read back are quoted, and every kind reads back what it writes", function()
  start()
  local odd = paw.add_part({ name = "Lead  Vox" })
  paw.add_part({ name = "vol" })
  local verb = paw.add_part({ name = "Verb" })
  odd:send(verb, -120, { pre = true })
  odd:add_device("synth")
  paw.marks.add(0.5, { name = "" })
  paw.regions.add(6, 2.25, "Bridge  B", { color = "#9ece6a" })
  paw.flush()
  api.undo_checkpoint()
  for _, name in ipairs({ "paw://parts", "paw://sends", "paw://marks" }) do
    keys(":e " .. name .. "<CR>")
    local buf = tb.buf()
    eq(buf.name, name, "shown")
    for i, l in ipairs(buf.state.text.lines) do
      local f, err = buf.state.kind.parse(l.text, { args = buf.state.args })
      eq(err, nil, name .. " line " .. i .. " reads: " .. l.text)
      eq(tb.same(f, buf.state.fields[l.id]), true, name .. " line " .. i .. " reads as written")
    end
    eq(#tb.plan(buf), 0, name .. ": nothing to change, nothing to plan")
  end
  keys(":e paw://parts<CR>")
  eq(line(1):match('^"Lead  Vox"') ~= nil, true, "two spaces in a name are quoted: " .. line(1))
  keys(":e paw://sends<CR>")
  eq(line(1):find("-inf dB  pre", 1, true) ~= nil, true, "silence and before the fader: " .. line(1))
  keys(":e paw://marks<CR>")
  eq(line(1), "1.1.50", "a mark without a name, half a beat in")
  eq(line(2), '2.3     "Bridge  B"  to 3.1.25  color #9ece6a', "a region with a colour, ending part way through a beat")
end)

test("cells, alignment and Ctrl-a on numbers", function()
  eq(tb.align({ { "a", "vol 1" }, { "long", "vol 2", "x" } })[1], "a     vol 1", "padded to the widest")
  local cells = tb.cells("Lead Vox  vol -3.0    pan C")
  eq(
    #cells .. " " .. cells[1].text .. "|" .. cells[2].text .. "|" .. cells[3].col,
    "3 Lead Vox|vol -3.0|22",
    "single spaces stay inside a cell"
  )
  eq(tb.add_number("vol -6.0", 0, 1), "vol -5.0", "the number after the cursor, with its sign and decimals")
  eq(tb.add_number("vol -0.5", 5, 1), "vol 0.5", "across zero")
  eq(tb.add_number("pan L10", 0, 5), "pan L15", "a number in a word")
  eq(tb.add_number("5.1  Verse", 0, 2), "7.1  Verse", "a bar of a position: the whole number under the cursor")
  eq(tb.add_number("take 007", 0, 1), "take 008", "leading zeros kept")
  eq(tb.add_number("no number", 0, 1), nil, "nothing to add to")
end)

test("visual mode in a text buffer takes the character under the cursor and the objects, as Vim does", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys("ggdGione two<CR>three four<CR>five six<Esc>")
  local rows = {
    { "gg0vld", { "e two", "three four", "five six" }, "vl takes two characters" },
    { "gg0wviwd", { "one ", "three four", "five six" }, "viw takes the word, and not the space after it" },
    { "gg00vawd", { "two", "three four", "five six" }, "vaw takes the word and the space after it" },
    { "gg0vjd", { "hree four", "five six" }, "v over two lines takes the character under the cursor of the second" },
    { "gg0v$d", { "", "three four", "five six" }, "v$ takes the whole line, and the line stays" },
    { "gg0lv2jd", { "ove six" }, "a selection over three lines" },
    {
      "gg0l<C-v>jld",
      { "o two", "tee four", "five six" },
      "a block takes the columns of the cursor and of the anchor",
    },
  }
  for _, row in ipairs(rows) do
    keys(row[1])
    eq(T.buffer_lines(), row[2], row[3])
    keys("u")
  end
end)

test("visual block and :s edit several lines at once", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys(":%s/vol -\\?\\d\\+\\.\\d/vol -9.0/<CR>")
  eq(
    line(1):find("vol -9.0", 1, true) ~= nil and line(3):find("vol -9.0", 1, true) ~= nil,
    true,
    ":% s changes every line"
  )
  keys("u")
  eq(line(1):find("vol -3.0", 1, true) ~= nil, true, "u takes it back")
  -- Ctrl-v down the flag column and `r` mutes all three.
  local col = line(1):find("---", 1, true) - 1
  keys("gg0" .. col .. "l<C-v>jjrM")
  eq(
    line(1):sub(col + 1, col + 1) .. line(2):sub(col + 1, col + 1) .. line(3):sub(col + 1, col + 1),
    "MMM",
    "a block of flags replaced"
  )
  -- And `I` in a block types on every line.
  keys("gg0<C-v>jjIX<Esc>")
  eq(line(1):sub(1, 1) .. line(2):sub(1, 1) .. line(3):sub(1, 1), "XXX", "typed on every line of the block")
  keys("u")
  local plan = T.write_plan()
  eq(
    plan:find("Drums: mute on", 1, true) ~= nil and plan:find("Pad: mute on", 1, true) ~= nil,
    true,
    "the plan mutes all: " .. plan
  )
end)

--- The parts Drums, Bass, Pad and Pad Lift, listed in paw://parts.
local function four_lines()
  start()
  band()
  paw.add_part({ name = "Pad Lift" })
  keys(":e paw://parts<CR>")
end

local said = T.said

--- Rows of :s and :g on the lines Drums, Bass, Pad and Pad Lift: the keys,
--- then the first words of the lines after them, or a text of a message.
local PATTERN_ROWS = {
  { ":%s/vol -/vol +/<CR>", first = "vol %+3", why = "- is itself" },
  { ":%s/^\\(Pad\\) Lift/\\1-Rise/<CR>", names = "Drums Bass Pad Pad-Rise", why = "a group and its \\1" },
  { ":%s/\\<Bass\\>/Sub/<CR>", names = "Drums Sub Pad Pad", why = "the edges of a word" },
  { ":%s/Pad\\|Bass/X/<CR>", says = "no `\\|`", why = "one of two is refused" },
  { ":%s/\\(Pa\\)\\+/X/<CR>", says = "no repeat of a group", why = "a repeat of a group is refused" },
  { ":%s/\\n/X/<CR>", says = "no `\\n`", why = "a letter Lua cannot say is refused" },
  {
    ":g/Pad Lift/<CR>",
    says = "1 line with /Pad Lift/",
    where = "paw://parts:4",
    why = "with no command, the lines go to the quickfix list with their line numbers",
  },
  { ":g/^Pad/d<CR>", names = "Drums Bass", why = "the command runs on each line that matches" },
  { ":g/^Pad/d<CR>u", names = "Drums Bass Pad Pad", why = "one u takes the whole :g back" },
  { ":v/Pad/d<CR>", names = "Pad Pad", why = ":v takes the lines that do not match" },
  { ":g!/Drums/d<CR>:g/Bass/d<CR>", names = "Drums", why = ":g after :g! takes the lines that match" },
  { ":g/^/m0<CR>", names = "Pad Pad Bass Drums", why = "from the first line down, so m0 turns the lines around" },
  { ":g/^[DB]/m$<CR>", names = "Pad Pad Drums Bass", why = "a line that moved below is still found" },
  { ":g/Choir/d<CR>", says = "no line with /Choir/", why = "no match says so" },
  {
    ":g/Drums/nosuch<CR>",
    says = "nosuch",
    names = "Drums Bass Pad Pad",
    why = "a command that fails stops :g and says why",
  },
  {
    ":g/Drums/g/Bass/d<CR>",
    says = ":g cannot run inside :g",
    names = "Drums Bass Pad Pad",
    why = "a :g inside a :g is refused",
  },
}

test(":s and :g in a text buffer read Vim's patterns as far as Lua can match them", function()
  for _, row in ipairs(PATTERN_ROWS) do
    four_lines()
    keys(row[1])
    if row.names then eq(names_in_buffer(), row.names, row[1] .. ": " .. row.why) end
    if row.first then
      eq(T.buffer_lines()[1]:match(row.first) ~= nil, true, row[1] .. ": " .. row.why .. "; " .. T.buffer_lines()[1])
    end
    if row.says then eq(said(row.says), true, row[1] .. ": " .. row.why .. "; said " .. T.message()) end
    if row.where then eq(paw.qf.where(paw.qf.current().entries[1]), row.where, row[1] .. ": " .. row.why) end
  end
end)

test(":sort orders the lines and so the parts", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys(":sort<CR>")
  eq(T.buffer_lines()[1]:match("^Bass") ~= nil, true, "sorted")
  T.write_plan()
  eq(names(), "Bass Drums Pad", "the parts are in the lines' order")
  keys(":sort!<CR>")
  T.write_plan()
  eq(names(), "Pad Drums Bass", "and the other way")
end)

test("text objects, :m and :d work on the lines", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys("fvcif-12<Esc>")
  eq(line(1):find("vol -12  pan", 1, true) ~= nil, true, "cif changes the field's value: " .. line(1))
  keys("u:1m$<CR>")
  eq(line(3):match("^Drums") ~= nil, true, ":m moves a line")
  keys(":2,3d<CR>")
  eq(#T.buffer_lines(), 1, ":d deletes a range")
  keys("p")
  eq(#T.buffer_lines(), 3, "and puts it back")
  keys("2G0fvdaf")
  eq(line(2):find("vol", 1, true), nil, "daf deletes a whole field: " .. line(2))
end)

test("an unmodified buffer follows the project, and a modified one will not overwrite it unasked", function()
  start()
  local drums, bass = band()
  keys(":e paw://parts<CR>")
  bass.name = "Low"
  paw.flush()
  T.screen(W, H)
  eq(line(2):match("^Low") ~= nil, true, "read again when the project changes")
  keys("ggcwKick<Esc>")
  bass.volume = -1
  paw.flush()
  T.screen(W, H)
  eq(tb.buf().state.conflict, true, "behind the project")
  eq(T.screen(W, H):find("changed elsewhere", 1, true) ~= nil, true, "and says so")
  keys(":w<CR>")
  eq(paw.ui.focused ~= "textbuf.plan", true, ":w does not write over it")
  eq(drums.name, "Drums", "nothing written")
  keys(":w!<CR>")
  eq(paw.ui.focused, "textbuf.plan", ":w! does")
  keys("y")
  eq(drums.name, "Kick", "the change made")
  eq(bass.volume, -1, "and the change made elsewhere kept: only what the lines changed is written")
  keys("cwSnare<Esc>:e!<CR>")
  eq(line(1):match("^Kick") ~= nil, true, ":e! reads it again")
end)

test("what was typed for one project is not there in the next one", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys("ddcwKick<Esc>")
  keys(":new!<CR>")
  paw.add_part({ name = "Oboe" })
  paw.flush()
  keys(":e paw://parts<CR>")
  eq(names_in_buffer(), "Oboe", "the list is of the new project")
  eq(tb.buf().state.conflict, false, "and nothing waits for :w")
end)

test("a buffer with changes asks before it is closed", function()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys(":vs paw://marks<CR>")
  keys("<C-w>h")
  keys("dd:q<CR>")
  eq(L.current().view, "textbuf", ":q with changes does not close")
  keys(":q!<CR>")
  eq(tb.buf() and tb.buf().name, "paw://marks", ":q! does, throwing the changes away")
end)

test("a step that fails takes back the steps before it", function()
  start()
  local drums, bass = band()
  keys(":e paw://parts<CR>")
  keys("cwKick<Esc>")
  -- Bass plays into Drums, and Drums into Bass: a loop the project refuses.
  keys("jA  out Kick<Esc>kA  out Bass<Esc>")
  T.write_plan()
  eq(drums.name, "Drums", "the rename before the failing step is taken back")
  eq(api.part_get(bass.id).output, nil, "and the output")
  eq(tb.buf().state.text:modified(), true, "the buffer keeps its changes")
  eq(paw.ui.message.text:find("loop", 1, true) ~= nil, true, "the message says why: " .. paw.ui.message.text)
end)

test("an extension adds a kind of text buffer of its own", function()
  start()
  local drums = band()
  drums:add_clip({ start = 0, length = 4, name = "Fill" })
  drums:add_clip({ start = 8, length = 4, name = "Break" })
  paw.flush()
  api.undo_checkpoint()
  -- The example of docs/reference/lua-views.md.
  paw.textbuf.kind("clips", {
    pattern = "^paw://part/(%d+)/clips$",
    title = function(ctx) return "Clips of part " .. ctx.args[1] end,
    read = function(ctx)
      local out = {}
      for i, clip in ipairs(paw.api.clip_list(paw.api.part_list()[tonumber(ctx.args[1])])) do
        out[i] = { id = clip.id, clip = clip }
      end
      return out
    end,
    format = function(item) return { paw.textbuf.quote(item.clip.name), "at " .. item.clip.start } end,
    parse = function(text)
      local cells = paw.textbuf.cells(text)
      local at = cells[2] and tonumber(cells[2].text:match("^at (%S+)$"))
      if not at then return nil, "a clip is a name and `at` a beat" end
      return { name = paw.textbuf.unquote(cells[1].text), start = at }
    end,
    plan = function(changes)
      local steps = {}
      for _, e in ipairs(changes.changed) do
        steps[#steps + 1] = {
          text = "move " .. e.fields.name .. " to " .. e.fields.start,
          run = function() paw.api.clip_set(e.id, "start", e.fields.start) end,
        }
      end
      for _, d in ipairs(changes.deleted) do
        steps[#steps + 1] = { text = "delete " .. d.base.name, run = function() paw.api.clip_remove(d.id) end }
      end
      return steps
    end,
    keywords = { at = true },
  })
  T.after(function() paw.textbuf.kinds:remove("clips") end)
  keys(":e paw://part/1/clips<CR>")
  eq(L.buf_of(L.current()).name, "paw://part/1/clips", "shown")
  eq(table.concat(T.buffer_lines(), "|"), "Fill   at 0|Break  at 8", "its lines")
  keys("$<C-a>jdd")
  local plan = T.write_plan()
  eq(plan, "move Fill to 1\ndelete Break", "its plan")
  local list = api.clip_list(drums.id)
  eq(#list, 1, "a clip deleted")
  eq(list[1].start, 1, "a clip moved")
end)

test("Tab in a text buffer goes through the words that its kind gives, and one u takes the insert back", function()
  start()
  local words = { "staff-size", "page-size", "size", "paper" }
  paw.textbuf.kind("words", {
    pattern = "^paw://words$",
    read = function() return { { id = 1, text = "é =" } } end,
    format = function(item) return { item.text } end,
    parse = function(text)
      if text:find("si$") then return nil, "no word `si`" end
      return { text = text }
    end,
    plan = function() return {} end,
    complete = function(_, before) return { from = #before:match("^(.* )") - 1, words = words } end,
  })
  T.after(function() paw.textbuf.kinds:remove("words") end)
  local rows = {
    { "si<Tab>", "é = size", "the word that begins with the text comes first" },
    { "si<Tab><Tab>", "é = staff-size", "then those that hold it" },
    { "si<Tab><C-n><C-p>", "é = size", "Ctrl-p goes back" },
    { "si<Tab><Tab><Tab><Tab>", "é = si", "after the last word comes the text that was typed" },
    { "si<S-Tab>", "é = page-size", "Shift-Tab starts from the end" },
    { "p<Tab> <Tab>", "é = page-size staff-size", "another key ends a completion, and the next Tab starts one" },
    { "x<Tab>", "é = x", "no word fits" },
  }
  for _, row in ipairs(rows) do
    keys(":e! paw://words<CR>A " .. row[1] .. "<Esc>")
    eq(T.buffer_lines(), { row[2] }, row[3])
    keys("u")
    eq(T.buffer_lines(), { "é =" }, row[3] .. ": one u takes it back")
  end
  keys("A si")
  eq(T.screen(80, 24):find("line 1: no word `si`", 1, true) ~= nil, true, "the bottom line says what is wrong")
  keys("ze")
  eq(T.screen(80, 24):find("no word", 1, true), nil, "the line is right as it is now")
  keys("<BS><BS><Tab>")
  eq(T.screen(80, 24):find("size  staff-size  page-size", 1, true) ~= nil, true, "then it shows the words")
  keys("<Esc>")
end)

test("a text buffer in a window of its own is drawn and edited with the same keys", function()
  start()
  local _, bass = band()
  T.after(function() paw.canvas.close("textbuf") end)
  keys(":textbuf.open parts window<CR>")
  eq(paw.canvas.open_views.textbuf ~= nil, true, "a window of its own")
  eq(paw.ui.focused, "textbuf", "with the keyboard")
  local text = {}
  for _, row in ipairs(api.ui_view_snapshot("textbuf", 100, 10).rows) do
    local parts = {}
    for _, run in ipairs(row) do
      parts[#parts + 1] = run.text
    end
    text[#text + 1] = table.concat(parts)
  end
  local drawn = table.concat(text, "\n")
  eq(drawn:find("Bass", 1, true) ~= nil, true, "the lines are drawn: " .. drawn)
  paw.canvas.key("textbuf", "jcwLow<Esc>:w<CR>")
  eq(paw.canvas.open_views["textbuf.plan"] ~= nil and paw.ui.float == nil, true, "the plan opens in a window too")
  paw.canvas.key("textbuf.plan", "y")
  eq(bass.name, "Low", "keys typed in it edit it, and :w applies")
  eq(paw.canvas.open_views["textbuf.plan"], nil, "the plan's window closes")
  eq(paw.ui.focused, "textbuf", "and the keyboard is back in the buffer's")
end)

local function scratch()
  start()
  band()
  keys(":e paw://parts<CR>")
  keys("ggdG")
end

test("insert mode in a text buffer: Ctrl-o runs one motion, operator or command, and Esc cancels only it", function()
  local rows = {
    { "iab<C-o>0Xcd<Esc>", { "Xcdab" }, "a motion: the insert goes on from the cursor it left" },
    { "iab<Left><C-o>xZ<Esc>", { "Za" }, "an operator is one step with the insert" },
    { "iab<C-o>:s/a/Q/<CR>Z<Esc>", nil, "a command line command" },
    { "iab<C-o><Esc>c<Esc>", { "abc" }, "Esc after Ctrl-o cancels only the command" },
  }
  for _, row in ipairs(rows) do
    scratch()
    keys(row[1])
    if row[2] then
      eq(T.buffer_lines(), row[2], row[3])
    else
      eq(T.buffer_lines()[1]:find("Q", 1, true) ~= nil, true, row[3] .. ": " .. T.buffer_lines()[1])
    end
    eq(paw.keymap.mode, "n", row[3] .. ": back in normal mode")
    if not row[2] or row[2][1] ~= "abc" then
      keys("u")
      eq(T.buffer_lines(), { "" }, row[3] .. ": one u takes back the insert")
    end
  end
end)

test("a move of the cursor in a long text buffer reads no whole copy of its text", function()
  start()
  for i = 1, 30 do
    paw.add_part({ name = "Part " .. i })
  end
  paw.flush()
  keys(":e paw://parts<CR>")
  T.settle()
  T.input("j")
  local copies = 0
  for _, name in ipairs({ "textbuf_lines", "textbuf_base" }) do
    local original = api[name]
    api[name] = function(...)
      copies = copies + 1
      return original(...)
    end
    T.after(function() api[name] = original end)
  end
  local calls = T.input("jjjjkkjjjjjjjjkkk")
  eq({ calls.key, copies }, { 0, 0 }, "moves run in the kernel and draw without a copy of the text")
  T.input("x")
  eq(copies <= 2, true, "an edit makes the signs again, with one copy of each")
end)
