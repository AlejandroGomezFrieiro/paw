local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api
local TPQ = paw.timegrid.TPQ

--- Two parts, Bass with a clip over beats 4 to 12 and Keys, the cursor on
--- Bass at the start, nothing to undo.
local function start()
  local made = T.start({
    parts = { { name = "Bass", clips = { { name = "riff", start = 4, length = 8 } } }, { name = "Keys" } },
    cursor = { part = 1, beat = 0 },
    checkpoint = true,
  })
  return made[1], made[2]
end

local function part_name() return api.part_get(paw.cursor.part_id()).name end

--- The letters of the marks of the timeline of the window, in order.
local function letters()
  local out = {}
  for _, m in ipairs(paw.marks.list()) do
    out[#out + 1] = m.letter or "-"
  end
  return table.concat(out)
end

test("ma in the arrange view and 'a in the piano roll go to the same beat of the song", function()
  start()
  paw.cursor.set_beat(8)
  keys("ma")
  eq(paw.marks.get("a").beat, 8, "ma puts mark a at the cursor")
  eq(T.last_message(), "set mark a at 3.1.00 · 0:04.000, m Enter names it", "and says where")
  paw.cursor.set_beat(4)
  keys("<CR>")
  local roll = paw.ui.views:get("pianoroll")
  eq(paw.ui.focused, "pianoroll", "Enter opens the clip in the piano roll")
  roll:set(60, 0)
  keys("'a")
  eq(roll.tick, 8 * TPQ, "'a in the roll goes to beat 8 of the song, beat 4 of the clip")
end)

test("'a keeps the part of the cursor and `a goes to the part of the mark", function()
  local bass, keys_part = start()
  paw.cursor.set_part(keys_part)
  paw.cursor.set_beat(8)
  keys("ma")
  eq(paw.marks.get("a").part, keys_part.id, "the mark keeps the part where it was set")
  paw.cursor.set_part(bass)
  paw.cursor.set_beat(0)
  keys("'a")
  eq(part_name() .. " " .. paw.cursor.tick, "Bass " .. 8 * TPQ, "'a: the beat, on the same part")
  keys("0`a")
  eq(part_name() .. " " .. paw.cursor.tick, "Keys " .. 8 * TPQ, "`a: the beat and the part")
end)

test("g'a goes to the mark and leaves the jump list as it is; 'a adds to it", function()
  start()
  paw.cursor.set_beat(8)
  keys("ma0")
  local before = #paw.keymap.jumps()
  keys("g'a")
  eq(paw.cursor.tick, 8 * TPQ, "g'a goes to the mark")
  eq(#paw.keymap.jumps(), before, "and the jump list does not change")
  keys("0'a")
  eq(#paw.keymap.jumps(), before + 1, "'a adds the place it left")
  keys("''")
  eq(paw.cursor.tick, 0, "'' goes back")
end)

test("m Enter names the mark at the cursor, or puts a new named mark, and ma gives a named mark a letter", function()
  start()
  paw.cursor.set_beat(16)
  keys("m<CR>")
  eq(paw.ui.prompt().prompt, "name of a new mark: ", "with no mark here, the prompt is for a new one")
  keys("Solo<CR>")
  local solo = paw.marks.get("Solo")
  eq(solo and solo.beat, 16, "a new mark with the name")
  eq(T.last_message(), "put mark Solo at 5.1.00", "and says so")
  keys("ms")
  eq(paw.marks.get("s").id, solo.id, "ms on a named mark gives it the letter")
  eq(#paw.marks.list(), 1, "and makes no second mark")
  keys("m<CR>")
  local state = paw.ui.prompt()
  eq(state.prompt .. state.before, "name of mark s: Solo", "the prompt shows the name of today")
  keys("<C-u>Guitar solo<CR>")
  eq(paw.marks.get("s").name, "Guitar solo", "m Enter names it again")
  keys("u")
  eq(paw.marks.get("s").name, "Solo", "one u takes the name back")
end)

test(":mark sets the fields, a sync mark holds its seconds, :mark kind=cue changes one field, :k a sets a", function()
  start()
  paw.cursor.set_beat(16)
  keys(':mark Hit kind=sync note="door slam"<CR>')
  local hit = paw.marks.get("Hit")
  eq(hit.kind .. " | " .. hit.note, "sync | door slam", "the kind and the note")
  eq(hit.seconds, 8, "a new sync mark holds its time: beat 16 at 120 bpm")
  eq(T.last_message(), "mark Hit: sync, held at 0:08.000", "and says so")
  paw.project.tempo = 60
  paw.flush()
  eq(paw.marks.get("Hit").beat, 8, "a tempo change keeps it on its second")
  paw.cursor.set_beat(8)
  keys(":mark kind=cue<CR>")
  hit = paw.marks.get("Hit")
  eq(hit.kind .. " | " .. hit.note .. " | " .. hit.name, "cue | door slam | Hit", "one field changes, the others stay")
  keys(":k a<CR>")
  eq(paw.marks.get("a").id, hit.id, ":k a gives the mark at the cursor the letter a")
  keys(":mark size=3<CR>")
  eq(T.last_message(), "`size` is not a field of a mark: kind, note, color, hold or letter", "an unknown field says so")
end)

test("K in the column of a mark shows each of its fields", function()
  start()
  local lead = paw.add_part({ name = "Lead" })
  paw.cursor.set_part(lead)
  paw.cursor.set_beat(24)
  keys('ms:mark Solo note="double the fill on the second pass"<CR>')
  keys("K")
  local text = T.hover_text()
  for _, line in ipairs({
    "Mark s  Solo",
    "  at        7.1.00 (0:12.000)",
    "  part      Lead",
    "  kind      none",
    "  note      double the fill on the second pass",
    "  color     none",
  }) do
    eq(text:find(line, 1, true) ~= nil, true, line .. " in:\n" .. text)
  end
end)

--- The lines of the text buffer in the window, with each run of spaces as two.
local function buffer_lines()
  local out = {}
  for i, l in ipairs(paw.textbuf.buf().state.text.lines) do
    out[i] = (l.text:gsub("  +", "  "))
  end
  return table.concat(out, "\n")
end

test(
  "paw://marks lists the marks and the regions, :w applies its changes as one undo step, Space re opens it",
  function()
    start()
    local lead = paw.add_part({ name = "Lead" })
    paw.marks.add(8, { letter = "a" })
    paw.marks.add(24, { name = "Solo", letter = "s", part = lead.id, note = "double the fill on the second pass" })
    paw.regions.add(32, 16, "Chorus", { color = "#9ece6a" })
    paw.marks.add(44, { name = "Hit", kind = "sync", seconds = 22 })
    paw.flush()
    api.undo_checkpoint()
    keys(":e paw://marks<CR>")
    eq(
      buffer_lines(),
      table.concat({
        "3.1  'a",
        '7.1  Solo  \'s  part Lead  note "double the fill on the second pass"',
        "9.1  Chorus  to 13.1  color #9ece6a",
        "12.1  Hit  kind sync  hold 0:22.000",
      }, "\n"),
      "a line for each mark and region"
    )
    keys("gg<C-a>")
    keys("G$a  kind cue<Esc>")
    keys(":w<CR>y")
    eq(paw.marks.get("a").beat .. " " .. paw.marks.get("Hit").kind, "12 cue", "both changes made")
    keys(":q!<CR>")
    paw.ui.focus("arrange")
    paw.undo()
    eq(paw.marks.get("a").beat .. " " .. paw.marks.get("Hit").kind, "8 sync", "one undo takes both back")
    paw.cursor.set_beat(24)
    keys("<Space>re")
    local _, _, text, cursor = paw.textbuf.here()
    eq(text:line(cursor.row):find("Solo", 1, true) ~= nil, true, "Space re opens it on the line of the mark")
  end
)

test("one :w of paw://marks that renames a mark, changes its note and adds a mark is one undo step", function()
  start()
  paw.marks.add(24, { name = "Solo", letter = "s", note = "double the fill on the second pass" })
  paw.flush()
  api.undo_checkpoint()
  keys(":e paw://marks<CR>")
  keys('cc7.1  Lead solo  \'s  note "double it"<Esc>')
  keys("o13.1  Outro<Esc>")
  local states = #api.undo_tree().states
  keys(":w<CR>y")
  local function state()
    local solo = paw.marks.get("s")
    return solo.name .. " | " .. solo.note .. " | " .. tostring(paw.marks.get("Outro") ~= nil)
  end
  eq(state(), "Lead solo | double it | true", "the name, the note and the new mark")
  eq(#api.undo_tree().states, states + 1, "one undo step")
  keys(":q!<CR>")
  paw.ui.focus("arrange")
  keys("u")
  eq(state(), "Solo | double the fill on the second pass | false", "one u takes all three back")
end)

test("with a frame rate, K, :marks and paw://marks show a held time as timecode, and :w keeps it exact", function()
  start()
  paw.marks.add(45, { name = "Hit", kind = "sync", seconds = 22.5 })
  paw.flush()
  api.undo_checkpoint()
  keys(":framerate 25<CR>")
  eq(T.last_message(), "frame rate 25 fps: held times show as timecode", ":framerate sets it and says so")
  eq(paw.project.frame_rate, 25, "the project keeps it")
  paw.cursor.set_beat(45)
  keys("K")
  local hover = T.hover_text()
  eq(hover:find("(00:00:22:12), held", 1, true) ~= nil, true, "K shows the frame that 22.5 s is in:\n" .. hover)
  keys("<Esc>:marks<CR>")
  local page = T.screen()
  eq(
    page:find(" mark  at        part      kind    held         name     note", 1, true) ~= nil,
    true,
    "a held column:\n" .. page
  )
  eq(page:find("sync    00:00:22:12  Hit", 1, true) ~= nil, true, ":marks shows the timecode:\n" .. page)
  keys("q")
  keys(":e paw://marks<CR>")
  eq(buffer_lines(), "12.2  Hit  kind sync  hold 00:00:22:12", "paw://marks shows the timecode")
  keys('A  note "door slam"<Esc>:w<CR>y')
  eq(paw.marks.get("Hit").seconds, 22.5, "a timecode that the line did not change keeps the exact time")
  keys("cc12.2  Hit  kind sync  hold 00:00:30:05<Esc>:w<CR>y")
  eq(paw.marks.get("Hit").seconds, 30.2, "a timecode that changed is read in the frames of the project")
  keys(":q!<CR>")
  paw.ui.focus("arrange")
  keys(":framerate 0.5<CR>")
  eq(T.last_message(), "a frame rate is from 1 to 1000 frames per second, not 0.5", "a rate out of range is refused")
  keys(":framerate none<CR>")
  eq(paw.project.frame_rate, nil, ":framerate none takes it off")
  eq(paw.marks.held_text(30.2), "0:30.200", "and a held time shows as minutes and seconds again")
  keys("u")
  eq(paw.project.frame_rate, 25, "one u gives it back")
end)

test("a timecode counts the frames of the rate, with three digits above 99 frames, and reads back", function()
  T.fresh()
  local cases = {
    { rate = 25, seconds = 0.99, text = "00:00:00:24", back = 0.96, what = "the last frame of a second" },
    { rate = 25, seconds = 1.0, text = "00:00:01:00", back = 1.0, what = "the frame after it starts the next second" },
    {
      rate = 29.97,
      seconds = 22.5,
      text = "00:00:22:14",
      back = 674 / 29.97,
      what = "29.97 counts 30 frames a second, no drop frame",
    },
    { rate = 120, seconds = 22.9, text = "00:00:22:108", back = 22.9, what = "120 frames a second" },
  }
  for _, c in ipairs(cases) do
    paw.project.frame_rate = c.rate
    eq(paw.time.smpte(c.seconds), c.text, c.what)
    T.near(paw.time.smpte_seconds(c.text), c.back, 1e-9, c.what .. ", read back")
  end
  paw.project.frame_rate = 25
  eq(
    select(2, paw.time.smpte_seconds("00:00:00:25")),
    "00:00:00:25 is not a timecode at 25 frames per second",
    "a frame past the last of a second is refused"
  )
end)

test("at 120 frames a second, paw://marks writes and reads back a timecode of three digits", function()
  start()
  paw.marks.add(45, { name = "Hit", kind = "sync", seconds = 22.9 })
  keys(":framerate 120<CR>")
  keys(":e paw://marks<CR>")
  eq(buffer_lines(), "12.2.80  Hit  kind sync  hold 00:00:22:108", "a held mark at 22.9 s, with three digits of frames")
  keys("cc12.2.80  Hit  kind sync  hold 00:00:22:110<Esc>:w<CR>y")
  T.near(paw.marks.get("Hit").seconds, 2750 / 120, 1e-9, "the line is read back in the frames of the project")
  keys(":q!<CR>")
  paw.ui.focus("arrange")
end)

test("mA in a subproject and 'A from the song go inside the subproject", function()
  start()
  T.after(function() paw.nest.show() end)
  paw.cursor.set_beat(4)
  keys(":nest.new Fill 2<CR>")
  eq(paw.scope.breadcrumb(), "Song › ⧉Fill", "inside the subproject")
  paw.cursor.set_beat(2)
  keys("mA")
  eq(paw.marks.get("A").nest ~= nil, true, "mark A is in the subproject's timeline")
  paw.nest.show()
  eq(paw.scope.breadcrumb(), "Song", "back in the song")
  keys("'A")
  eq(paw.scope.breadcrumb() .. " " .. paw.cursor.tick, "Song › ⧉Fill " .. 2 * TPQ, "'A goes inside, to its beat")
end)

test(":delmarks removes a name, a range and every lowercase letter, and keeps the uppercase ones", function()
  start()
  for i, letter in ipairs({ "a", "b", "c", "d", "X" }) do
    paw.cursor.set_beat(i * 4)
    keys("m" .. letter)
  end
  paw.cursor.set_beat(32)
  keys("m<CR>Solo<CR>")
  keys(":delmarks Solo<CR>")
  eq(paw.marks.get("Solo"), nil, "a name")
  eq(T.last_message(), "removed mark Solo", "and says so")
  keys(":delmarks a-c<CR>")
  eq(letters(), "dX", "a range")
  keys(":delmarks!<CR>")
  eq(letters(), "X", "the bang removes each lowercase letter and keeps the uppercase")
  keys(":delmarks d-a<CR>")
  eq(T.last_message(), "`d-a` is not a range of marks", "a range that goes down says so")
  keys(":delmarks Nope<CR>")
  eq(T.last_message(), "N, o, p, e are not set", "a word that names no mark is letters, as in Vim")
end)

test(":delmarks abc removes the letters that are set and names the ones that are not", function()
  start()
  for i, letter in ipairs({ "a", "c" }) do
    paw.cursor.set_beat(i * 4)
    keys("m" .. letter)
  end
  keys(":delmarks abc<CR>")
  eq(letters(), "", "a and c go")
  eq(T.last_message(), "removed marks a, c; b is not set", "and b is named")
  keys("u")
  eq(letters(), "ac", "one u brings both back")
end)

test(":mark, :delmarks, :mark.move and :mark.remove are each one undo step", function()
  local cases = {
    { ":mark Solo note=fill<CR>", function() return paw.marks.get("Solo") == nil end },
    { ":delmarks a<CR>", function() return paw.marks.get("a") ~= nil end },
    { ":mark.move a<CR>", function() return paw.marks.get("a").beat == 8 end },
    { ":mark.remove a<CR>", function() return paw.marks.get("a") ~= nil end },
  }
  for _, c in ipairs(cases) do
    start()
    paw.cursor.set_beat(8)
    keys("ma")
    paw.cursor.set_beat(c[1]:find("remove") and 8 or 16)
    local before = #api.undo_tree().states
    keys(c[1])
    eq(#api.undo_tree().states, before + 1, c[1] .. " adds one undo step")
    keys("u")
    eq(c[2](), true, c[1] .. ": one u takes it back")
  end
end)

test(
  "a held time comes from the tempo map of the mark's own timeline, also while the window is in a subproject",
  function()
    start()
    T.after(function() paw.nest.show() end)
    local song = paw.marks.add(32, { name = "Drop" })
    paw.cursor.set_beat(4)
    keys(":nest.new Fill 2<CR>")
    keys(":nest.time own 60<CR>")
    eq(paw.scope.nest() ~= nil, true, "the window is in the subproject")
    local held = paw.marks.hold(song.id, true, 0)
    eq(held.beat .. " " .. held.seconds, "32 16", "beat 32 at the song's 120 bpm is 16 s")
    local inside = paw.marks.add(2, { kind = "sync" })
    eq(inside.seconds, 2, "a sync mark of the subproject holds its own time: beat 2 at 60 bpm")
  end
)

test(
  ":nest.time keeps a held mark of the subproject on its second and the other marks on their beats, in one undo step",
  function()
    start()
    T.after(function() paw.nest.show() end)
    paw.cursor.set_beat(4)
    keys(":nest.new Fill 2<CR>")
    keys(":nest.time own 60<CR>")
    local sync = paw.marks.add(2, { kind = "sync" })
    local cue = paw.marks.add(6, { kind = "cue" })
    api.undo_checkpoint()
    local function places()
      local a, b = paw.marks.get(sync.id), paw.marks.get(cue.id)
      return string.format("%g@%gs %g", a.beat, a.seconds, b.beat)
    end
    eq(places(), "2@2s 6", "at 60 bpm, beat 2 is 2 s")
    keys(":nest.time own 120<CR>")
    eq(places(), "4@2s 6", "at 120 bpm, 2 s is beat 4, and the cue keeps beat 6")
    keys("u")
    eq(places(), "2@2s 6", "one u puts the held mark back")
  end
)

test(
  "the automatic marks go to the last change, the selection and the jump, and the project does not change",
  function()
    start()
    paw.cursor.set_beat(4)
    keys("x")
    paw.flush()
    local edits = api.project_get().edits
    for _, c in ipairs({ { "'[", 4 }, { "']", 12 } }) do
      keys("0" .. c[1])
      eq(paw.cursor.tick, c[2] * TPQ, c[1] .. " after x at beat 4")
    end
    paw.cursor.set_beat(2)
    keys("v2l<Esc>")
    keys("0'<")
    eq(paw.cursor.tick, 2 * TPQ, "'< the start of the selection")
    keys("0'>")
    eq(paw.cursor.tick, 4 * TPQ, "'> its end")
    paw.cursor.set_beat(6)
    keys("m'0''")
    eq(paw.cursor.tick, 6 * TPQ, "m' sets the place that '' goes back to")
    paw.cursor.set_beat(3)
    keys("m[0'[")
    eq(paw.cursor.tick, 3 * TPQ, "m[ sets '[")
    eq(#api.project_get().marks, 0, "no automatic mark is in the project")
    eq(api.project_get().edits, edits, "and the project did not change")
  end
)

test("]' and [' stop at marks only; ]` goes to the part too; d)' deletes up to the next mark", function()
  local bass, keys_part = start()
  paw.regions.add(2, 2, "Intro")
  paw.marks.add(8, { name = "Verse", part = keys_part.id })
  paw.marks.add(16, { name = "Chorus" })
  paw.flush()
  keys("]'")
  eq(paw.cursor.tick, 8 * TPQ, "]' skips the region and stops at the mark")
  eq(part_name(), "Bass", "on the same part")
  keys("]'")
  eq(paw.cursor.tick, 16 * TPQ, "]' the next one")
  keys("['")
  eq(paw.cursor.tick, 8 * TPQ, "[' the one before")
  keys("0]`")
  eq(part_name() .. " " .. paw.cursor.tick, "Keys " .. 8 * TPQ, "]` goes to the part of the mark")
  keys("]']'")
  eq(T.last_message(), "no mark after the cursor", "past the last mark it says so")
  paw.cursor.set_part(bass)
  paw.cursor.set_beat(6)
  keys("d]'")
  eq(T.layout(bass), "riff@4+2 riff@8+4", "d]' cuts the clip up to the next mark")
end)

test("u after ma removes the mark, and the message names it", function()
  start()
  paw.cursor.set_beat(8)
  keys("ma")
  keys("u")
  eq(paw.marks.get("a"), nil, "u removes the mark")
  eq(T.last_message(), "undid set mark a", "and the message names it")
end)

test("a mark is set only in a view with time", function()
  start()
  paw.ui.focus("mixer")
  keys("ma")
  eq(T.last_message(), "marks are places in the song: go to a view with time first", "the mixer has no time")
  eq(paw.marks.get("a"), nil, "and no mark is set")
end)

test("the ruler shows the letters, the names and the signs of the marks, and the key changes over the bars", function()
  start()
  paw.opt.zoom = 1
  paw.ui.views:get("arrange").scroll = 0
  paw.marks.add(8, { letter = "a" })
  paw.marks.add(24, { name = "Solo", letter = "s" })
  paw.regions.add(0, 32, "Intro")
  paw.marks.add(44, { name = "Hit", kind = "sync", seconds = 22 })
  paw.harmony.set_key("D minor", 16)
  paw.flush()
  T.settle()
  T.expect_screen("ruler", 80, 16, { styles = false, rows = { 1, 2 } })
end)

test("g; and g, walk the places the project was edited, and `. goes to the last", function()
  T.start()
  paw.keymap.feed("ooo")
  paw.cursor.set_part(paw.parts()[1])
  paw.cursor.set_beat(8)
  paw.keymap.feed("M")
  paw.cursor.set_part(paw.parts()[3])
  paw.cursor.set_beat(16)
  paw.keymap.feed("M")
  paw.cursor.set_beat(0)
  paw.cursor.set_part(paw.parts()[2])
  local function where() return paw.cursor.index() .. "@" .. paw.cursor.beat end
  paw.keymap.feed("g;")
  eq(where(), "3@16", "g; goes to the last edit")
  paw.keymap.feed("g;")
  eq(where(), "1@8", "and again to the one before")
  paw.keymap.feed("g,")
  eq(where(), "3@16", "g, goes forward")
  paw.cursor.set_beat(0)
  paw.keymap.feed("`.")
  eq(where(), "3@16", "`. goes to the last edit's part and beat")
  eq(#paw.keymap.changes("arrange") >= 3, true, "the list holds them")
  paw.cmd("changes")
  eq(paw.ui.float and paw.ui.float.name, "pager", ":changes lists them")
  paw.ui.close()
end)

test("m Enter with no name typed makes no mark, and the list of marks finds names, not its line numbers", function()
  T.start({ read_errors = true })
  for i, name in ipairs({ "Intro", "Verse", "Chorus", "Bridge" }) do
    paw.marks.add((i - 1) * 16, { name = name })
  end
  paw.marks.add(64, { name = "Chorus 2" })
  paw.cursor.set_beat(80)
  keys("m<CR>")
  eq(#paw.marks.list(), 5, "a prompt asks first")
  keys("<CR>")
  eq(#paw.marks.list(), 5, "Enter alone makes no mark")
  keys("<Space>f'")
  keys("Chorus 2")
  local lines = paw.pick.state().matches
  eq(lines[1]:find("Chorus 2", 1, true) ~= nil, true, "Chorus 2 first: " .. tostring(lines[1]))
  for _, line in ipairs(lines) do
    eq(line:find("Verse", 1, true), nil, "line 2 (Verse) does not match by its number: " .. line)
  end
  keys("<CR>")
  eq(paw.cursor.beat, 64, "and Enter goes there")
end)

test("the keys, the commands and the ruler of the user pass a mark that an extension keeps", function()
  paw.marks.kinds:put("beacon", { sign = "¤", desc = "a beacon", owner = "lighthouse" })
  T.after(function() paw.marks.kinds:remove("beacon") end)
  for _, case in ipairs({
    { 8, "ma", "a@8" },
    { 8, "m<CR>Verse<CR>", "Verse@8" },
    { 8, ":mark Hit kind=sync<CR>", "Hit@8" },
    { 8, "<Space>rx", "" },
    { 6, ":mark.move<CR>", "" },
    { 0, ":delmarks! a-z<CR>", "" },
  }) do
    start()
    local mark = paw.marks.add(8, { kind = "beacon", meta = { lighthouse = "lit" } })
    api.undo_checkpoint()
    paw.cursor.set_beat(case[1])
    keys(case[2])
    local own = {}
    for _, m in ipairs(paw.marks.list()) do
      own[#own + 1] = (m.letter or m.name) .. "@" .. m.beat
    end
    eq(table.concat(own, " "), case[3], "the marks of the user after " .. case[2])
    eq(paw.marks.list({ kind = "beacon" }), { mark }, "the beacon after " .. case[2])
  end
  start()
  paw.marks.add(8, { kind = "beacon" })
  keys("]'")
  eq(paw.cursor.beat .. " " .. T.last_message(), "0 no mark after the cursor", "]' does not stop at it")
  eq(T.screen(100, 20):find("¤", 1, true), nil, "the ruler does not show it")
end)

test("the two marks of a span go with the bars that they stand in, and u gives them back", function()
  local bass = start()
  bass:add_clip({ start = 12, length = 20, name = "tail" })
  local a, b = paw.marks.add_span(4, 12, { kind = "span", name = "Solo" })
  eq({ a.pair, b.pair, b.kind }, { b.id, a.id, "span" }, "they name each other")
  api.undo_checkpoint()
  local function span()
    local out = {}
    for i, m in ipairs(paw.marks.list({ kind = "span" })) do
      out[i] = m.beat
    end
    return table.concat(out, "-")
  end
  for _, case in ipairs({
    { ":1d!", "0-8", "a bar before it goes" },
    { ":2d!", "4-8", "the bar of its start goes" },
    { ":3d!", "4-8", "the bar of its end goes" },
    { ":5d!", "4-12", "a bar after it goes" },
    { ":2,3d!", "", "all its bars go" },
    { ":1co! 3", "4-16", "a bar comes into it" },
    { ":2,3m! 5", "8-16", "it moves" },
    { ":delmarks Solo", "", "its first mark is taken away" },
  }) do
    keys(case[1] .. "<CR>")
    eq(span(), case[2], case[3])
    keys("u")
    eq(span(), "4-12", "after u")
  end
end)

test("an end of a span does not go past the other one, but a move of both ends goes anywhere", function()
  start()
  paw.marks.add_span(4, 12, { name = "Solo" }, { name = "Last" })
  api.undo_checkpoint()
  local function span() return paw.marks.get("Solo").beat .. "-" .. paw.marks.get("Last").beat end
  for _, beat in ipairs({ 12, 16 }) do
    paw.cursor.set_beat(beat)
    keys(":mark.move Solo<CR>")
    eq(T.last_message(), "mark Solo is the start of a span: it stays before 4.1.00", "beat " .. beat)
    eq(span(), "4-12", "nothing moved")
  end
  for _, case in ipairs({
    { ":%s/2.1/9.1/<CR>:%s/4.1/11.1/<CR>", "32-40" },
    { ":%s/9.1/1.1/<CR>:%s/11.1/2.1/<CR>", "0-4" },
  }) do
    keys(":e paw://marks<CR>" .. case[1] .. ":w<CR>y:q!<CR>")
    eq(span(), case[2], "after " .. case[1])
  end
end)
