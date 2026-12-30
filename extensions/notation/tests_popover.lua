-- Tests of the popovers: a prompt at the caret for what is not a note,
-- previewed as a trial, written as one undo step. Loaded by tests/suite.lua.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local paw = require("paw")
local api = paw.api

local function load()
  if not paw.ext.loaded.notation then paw.ext.load("extensions/notation") end
  return require("notation"), require("notation.doc")
end

local keys = T.keys

--- A part with a clip open as notation, written as a score.
--- A bar of C major from C4 to C5, a note on each beat.
local C_MAJOR = { 60, 62, 64, 65, 67, 69, 71, 72 }

local function song(notes, length)
  fresh()
  local view = load()
  local part = paw.add_part({ name = "Lead" })
  part:add_device("synth")
  local clip = part:add_clip({ start = 0, length = length or 8, name = "tune", notes = notes or {} })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  view.value, view.dots, view.voice, view.triplets, view.tuplet = 1, 0, 1, false, nil
  -- The popovers' histories outlive a test: each test starts with them empty.
  for name in pairs(paw.cmdline.history.all()) do
    if name:find("^notation%.") then paw.cmdline.history.set(name, {}) end
  end
  api.undo_checkpoint()
  return view, clip, part
end

local function score_of(clip) return require("notation").score_of(clip:get()) end

local function marks_of(clip, kind)
  local out = {}
  for _, mk in ipairs(score_of(clip).marks) do
    if mk.kind == kind then out[#out + 1] = mk end
  end
  return out
end

local function velocities(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[#out + 1] = n.velocity
  end
  return table.concat(out, " ")
end

--- Write a tempo mark `fields` in a clip at a beat, or take it away, as an
--- edit of the score does, with no page to draw.
local tempo_marks_put = 0
local function put_tempo(clip, at, fields)
  tempo_marks_put = tempo_marks_put + 1
  local tempo = require("notation.tempo")
  local before = tempo.marks(clip:get())
  local list = fields and { { id = "t" .. tempo_marks_put, kind = "tempo", at = at } } or {}
  for k, v in pairs(fields or {}) do
    list[1][k] = v
  end
  for _, mk in ipairs(before) do
    if mk.at ~= at then list[#list + 1] = mk end
  end
  table.sort(list, function(a, b) return a.at < b.at end)
  api.clip_set(clip.id, { meta = { notation = { marks = list } } })
  if not fields then tempo.yield(at, clip.id) end
  tempo.follow(clip, before)
end

-- The framework ---------------------------------------------------------------------------------

test("popover: Enter writes the dynamic at the cursor as one undo step", function()
  local view, clip = song(T.notes(C_MAJOR))
  view:set(nil, 2)
  keys("<localleader>dmp<CR>")
  local dyn = marks_of(clip, "dynamic")
  eq(#dyn, 1, "one dynamic")
  eq(dyn[1].value, "mp", "mp")
  eq(clip:notes()[3].velocity, 66, "the notes from there play mp")
  eq(paw.keymap.mode, "n", "back in normal mode")
  keys("u")
  eq(#marks_of(clip, "dynamic"), 0, "one undo takes it away")
  eq(clip:notes()[3].velocity, 80, "and the loudness with it")
end)

test("popover: while typing the page shows the result as a ghost, and Esc leaves no trace", function()
  local view, clip = song(T.notes(C_MAJOR))
  local before, state = velocities(clip), api.undo_current()
  local meta = paw.api.json_encode(clip:get().meta)
  keys("<localleader>dff")
  eq(require("notation.popover").active(), true, "the popover is open")
  eq(#marks_of(clip, "dynamic"), 1, "the dynamic is there while typed")
  eq(clip:notes()[1].velocity, 112, "and heard")
  eq(view.ghost ~= nil and next(view.ghost.marks) ~= nil, true, "the new mark is a ghost")
  local m = view:layout().measures[1]
  eq(m.marks[1].ghost, true, "drawn as one")
  eq(m.ghost, nil, "the notes as they are")
  keys("<Esc>")
  eq(require("notation.popover").active(), false, "closed")
  eq(#marks_of(clip, "dynamic"), 0, "nothing written")
  eq(velocities(clip), before, "nothing heard")
  eq(paw.api.json_encode(clip:get().meta), meta, "what the clip keeps as it was")
  eq(api.undo_current(), state, "no undo step")
  eq(view.ghost, nil, "no ghost")
  eq(view:layout().measures[1].marks[1], nil, "nor on the page")
end)

test("popover: a wrong text says why and writes nothing", function()
  local _, clip = song(T.notes(C_MAJOR))
  keys("<localleader>dxyz")
  local st = paw.ui.prompt()
  eq(st.note_level, "error", "the line says it is wrong")
  eq(st.note:find("not a dynamic", 1, true) ~= nil, true, st.note)
  keys("<CR>")
  eq(#marks_of(clip, "dynamic"), 0, "nothing written")
end)

test("popover: completion lists what can be typed with what it means", function()
  song(T.notes(C_MAJOR))
  keys("<localleader>dm")
  local st = paw.ui.prompt()
  local labels = {}
  for _, c in ipairs(st.matches or {}) do
    labels[#labels + 1] = c.label .. "=" .. tostring(c.desc)
  end
  local text = table.concat(labels, ";")
  eq(text:find("mp=moderately soft", 1, true) ~= nil, true, text)
  eq(text:find("mf=moderately loud", 1, true) ~= nil, true, text)
  keys("<Tab>")
  st = paw.ui.prompt()
  eq(st.before, "mp", "Tab chooses the first")
  keys("<Esc>")
end)

test("popover: each has its own history, and the prompt is drawn at the caret", function()
  local view = song(T.notes(C_MAJOR))
  keys("<localleader>dmf<CR>")
  view:set(nil, 3)
  keys("<localleader>d<Up>")
  eq(paw.ui.prompt().before, "mf", "Up brings back the dynamic typed last")
  local text = T.screen(140, 110)
  local rows = api.ui_snapshot(140, 110)
  local found
  for i, row in ipairs(rows) do
    if row:find("dynamic mf", 1, true) then found = i end
  end
  eq(found ~= nil and found < #rows, true, "drawn over the staff, not on the bottom row:\n" .. text)
  keys("<Esc>")
  keys("<localleader>t<Up>")
  eq(paw.ui.prompt().before, "", "the tempo popover has its own")
  keys("<Esc>")
end)

test("popover: in visual mode it is for the selection, as :'<,'> is", function()
  local view, clip = song(T.notes(C_MAJOR))
  view:set(nil, 0)
  keys("v3l<localleader>dmp<lt>f<CR>")
  local dyn = marks_of(clip, "dynamic")
  eq(#dyn, 2, "a dynamic at each end")
  local pins = marks_of(clip, "hairpin")
  eq(#pins, 1, "a hairpin between")
  eq(pins[1].value, "cresc", "a crescendo")
  local v = {}
  for i, n in ipairs(clip:notes()) do
    v[i] = n.velocity
  end
  eq(v[1], 66, "mp at the start")
  eq(v[2] > v[1] and v[3] > v[2], true, "rising: " .. velocities(clip))
  eq(v[5], 96, "f from the end")
  eq(paw.state.last_cmdline, "'<,'>notation.dyn mp<f", "the line it ran, for @:")
  keys("u")
  eq(#marks_of(clip, "dynamic") + #marks_of(clip, "hairpin"), 0, "one undo step")
end)

test("popover: v then B from the last note of a bar ends the hairpin where that note ends", function()
  local view, clip = song(T.notes(C_MAJOR))
  view:set(nil, 3)
  keys("vB<localleader>dp<lt>f<CR>")
  local dyn = marks_of(clip, "dynamic")
  eq(#dyn, 2, "a dynamic at each end")
  local D = require("notation.doc")
  eq(dyn[1].value .. "@" .. D.ticks(dyn[1].from.at), "p@0", "p on the first note of the bar")
  local measures = score_of(clip).measures
  eq(dyn[1].from.measure, measures[1].id, "p in bar 1")
  eq(dyn[2].value .. "@" .. D.ticks(dyn[2].from.at), "f@0", "f where the last note ends, the start of bar 2")
  eq(dyn[2].from.measure, measures[2].id, "and not one note later")
  eq(#marks_of(clip, "hairpin"), 1, "one hairpin between")
end)

test("popover: a hairpin alone reaches the next dynamic", function()
  local view, clip = song(T.notes(C_MAJOR))
  view:set(nil, 6)
  keys("<localleader>df<CR>")
  view:set(nil, 1)
  keys("<localleader>d<lt><CR>")
  local pin = marks_of(clip, "hairpin")[1]
  local midi = require("notation.midi")
  local sc = score_of(clip)
  local D = require("notation.doc")
  eq(midi.at_of(sc, D.frame(sc), pin.to) / D.Q, 6, "to the f on beat 7")
end)

test("popover: sfz, fp and subito play as they say", function()
  local view, clip = song(T.notes(C_MAJOR))
  keys("<localleader>dp<CR>")
  view:set(nil, 2)
  keys("<localleader>dsfz<CR>")
  view:set(nil, 4)
  keys("<localleader>dfp<CR>")
  local v = {}
  for i, n in ipairs(clip:notes()) do
    v[i] = n.velocity
  end
  eq(v[2], 52, "p")
  eq(v[3], 82, "an sfz is an accent over p")
  eq(v[4], 52, "p again after it")
  eq(v[5], 96, "fp: loud on the note")
  eq(v[6], 52, "then soft")
  view:set(nil, 6)
  keys("<localleader>dff subito<CR>")
  local last = marks_of(clip, "dynamic")
  local sub
  for _, mk in ipairs(last) do
    if mk.value == "ff" then sub = mk end
  end
  eq(sub and sub.subito, true, "ff subito")
end)

test("score motions: e stands on the last cell of the note, ve ends there, and de takes the whole note", function()
  local view, clip = song({ T.note(60, 0, 2), T.note(62, 2, 1) })
  view:set(nil, 0)
  keys("e")
  eq(view.beat, 1, "e stands on the last entry step of the first note")
  keys("e")
  eq(view.beat, 2, "and the next e on the one step of the second")
  keys("<Esc>0v")
  keys("e")
  local sel = paw.selection.extent()
  eq({ sel.c0, sel.c1 }, { 0, 2 }, "ve ends where the note ends, with no cell too many")
  keys("<Esc>0de")
  eq(#clip:notes(), 1, "de takes the first note")
  eq(clip:notes()[1].pitch, 62, "and not the next one")
  keys("u")
  view:set(nil, 2)
  keys("de")
  eq(#clip:notes(), 1, "de on the last cell of the last note takes that note")
  eq(clip:notes()[1].pitch, 60, "the other stays")
end)

test("popover: in insert mode Ctrl-o opens one, and entering goes on after", function()
  local _, clip = song(nil)
  keys("icd<C-o><localleader>dpp<CR>")
  eq(paw.keymap.mode, "i", "still entering notes")
  eq(marks_of(clip, "dynamic")[1].value, "pp", "pp written at the caret")
  keys("e")
  eq(#clip:notes(), 3, "the next letter enters a note")
  eq(clip:notes()[3].velocity, 38, "at pp")
  keys("<C-o><localleader>dmf<Esc>")
  eq(paw.keymap.mode, "i", "Esc in the popover goes back to entering")
  eq(#marks_of(clip, "dynamic"), 1, "and wrote nothing")
  keys("<Esc>")
end)

test("popover: a dot repeats it, @: repeats its line, and the leader with a dot opens it again", function()
  local view, clip = song(T.notes(C_MAJOR))
  keys("<localleader>dp<CR>")
  view:set(nil, 4)
  keys(".")
  eq(#marks_of(clip, "dynamic"), 2, ". wrote it again at the cursor")
  view:set(nil, 6)
  keys("@:")
  eq(#marks_of(clip, "dynamic"), 3, "@: too")
  view:set(nil, 7)
  keys("<localleader>.")
  eq(paw.ui.prompt().before, "p", "\\. opens the last popover with its text")
  keys("<CR>")
  eq(#marks_of(clip, "dynamic"), 4, "Enter writes it")
end)

test("popover: Ex ranges say the same as the popover", function()
  local _, clip = song(T.notes(C_MAJOR))
  keys(":2notation.dyn f<CR>")
  local sc = score_of(clip)
  local D = require("notation.doc")
  local mk = marks_of(clip, "dynamic")[1]
  eq(mk.from.measure, sc.measures[2].id, "in bar 2")
  eq(D.ticks(mk.from.at), 0, "at its start")
  keys(":1,2notation.bar 1.<CR>")
  sc = score_of(clip)
  eq(sc.measures[1].volta, 1, "a first ending over bars 1")
  eq(sc.measures[2].volta, 1, "and 2")
end)

-- The popovers ------------------------------------------------------------------------------

test("popover: a tempo mark plays, rit. slows to the end of the selection, a tempo goes back", function()
  local view, clip = song(T.notes(C_MAJOR))
  keys("<localleader>tAllegro q=132<CR>")
  eq(marks_of(clip, "tempo")[1].value, "Allegro q=132", "written")
  eq(paw.tempo.at(0), 132, "and the song plays at 132")
  view:set(nil, 4)
  keys("v3l<localleader>trit.<CR>")
  eq(paw.tempo.at(4), 132, "rit. starts from the tempo there")
  eq(
    paw.tempo.at(7.9) < 132 and paw.tempo.at(8) <= 106,
    true,
    "slowing to the end of the selection: " .. paw.tempo.at(8)
  )
  view:set(nil, 8)
  keys("<localleader>ta tempo<CR>")
  eq(paw.tempo.at(8), 132, "a tempo")
  view:set(nil, 2)
  keys("<localleader>tAndante<CR>")
  eq(paw.tempo.at(2), 92, "a word alone has its tempo")
  keys("u")
  eq(paw.tempo.at(2), 132, "undone with the mark")
end)

--- The changes of the tempo, as `beat:bpm`, with `>` for a ramp.
local function tempo_text()
  local out = {}
  for i, p in ipairs(paw.tempo.points()) do
    out[i] = string.format("%.3g:%.4g%s", p.beat, p.bpm, p.ramp and ">" or "")
  end
  return table.concat(out, " ")
end

test(
  "popover: a rit. ends at the next tempo mark, which keeps its tempo, and at the end of its bar with none",
  function()
    local view = song(T.notes(C_MAJOR), 32)
    keys(":tempo 100 at 3<CR>")
    for _, row in ipairs({
      { ":2notation.tempo rit.<CR>", "0:120 4:120> 8:96 8:100", "the change of bar 3 keeps its tempo" },
      { ":3notation.tempo off<CR>", "0:120 4:120> 8:96 8:100", "a flag of the song is no mark of the page" },
      { ":3notation.tempo Largo q=50<CR>", "0:120 4:120> 8:50", "a slower mark is where the rit. goes" },
      { ":3notation.tempo a tempo<CR>", "0:120 4:120> 8:96 8:120", "a tempo goes back to the tempo before the rit." },
      { ":2,4notation.tempo accel.<CR>", "0:120 4:120> 8:144 8:120", "a stretch past the next mark ends there" },
      {
        ":3notation.tempo off<CR>",
        "0:120 4:120> 8:144 8:100",
        "without its mark, bar 3 has the change of the song again",
      },
      { ":2notation.tempo off<CR>", "0:120 8:100", "off takes the ramp and its end" },
      { ":7notation.tempo Largo q=50<CR>", "0:120 8:100 24:50", "a mark further on" },
      {
        ":3,4notation.tempo accel.<CR>",
        "0:120 8:100> 16:120 24:50",
        "a ramp ends with its range before the next mark",
      },
      { "vlll<localleader>taccel.<CR>", "0:120 8:100> 12:120 24:50", "or with the selection" },
      { ":3notation.tempo off<CR>", "0:120 8:100 24:50", "and off leaves the change of the song" },
      { ":2notation.tempo Misterioso<CR>", "0:120 8:100 24:50", "words with no tempo change none" },
      { ":7notation.tempo off<CR>", "0:120 8:100", "the end of the song" },
      { "<localleader>trit.<CR>", "0:120 8:100> 12:80", "with no mark after it, a rit. ends with its bar" },
      { "u", "0:120 8:100", "one undo takes the mark and its ramp" },
    }) do
      view:set(nil, 8)
      keys(row[1])
      eq(tempo_text(), row[2], row[1] .. ": " .. row[3])
    end
  end
)

--- Make the marks of a clip as those of a file, which say no points.
local function forget(clip)
  local meta = paw.util.copy(clip.meta)
  for _, m in ipairs(meta.notation.marks) do
    m.wrote = nil
  end
  clip.meta = meta
end

test("popover: the commands that off names take the ramp away", function()
  local _, clip = song(T.notes(C_MAJOR), 64)
  for _, bar in ipairs({ 1, 3 }) do
    keys(":" .. bar .. "notation.tempo rit.<CR>")
    forget(clip)
    keys(":" .. bar .. "notation.tempo off<CR>")
    for line in paw.ui.message.text:gmatch("`(:[^`]+)`") do
      keys(line .. "<CR>")
    end
    for _, p in ipairs(paw.tempo.points()) do
      eq({ p.bpm, p.ramp }, { 120, false }, "bar " .. bar .. ", the tempo at beat " .. p.beat)
    end
  end
end)

test("popover: an edit of a tempo mark leaves the tempo that the user changed, and says which mark keeps it", function()
  local KEEPS = " keeps the tempo that you gave it"
  local LARGO = { ":5notation.tempo Largo q=50<CR>" }
  local RIT = { ":3notation.tempo rit.<CR>", ":5notation.tempo a tempo<CR>" }
  for _, row in ipairs({
    { RIT, ":tempo 100 at 4<CR>", ":12notation.tempo Andante q=80<CR>", "0:120 8:120> 12:100 16:120 44:80" },
    {
      RIT,
      ":tempo 100 at 4<CR>",
      ":1notation.tempo Vivo q=140<CR>",
      "0:140 8:120> 12:100 16:140",
      "the rit. at 3.1.00" .. KEEPS .. "; the a tempo at 5.1.00 goes from 120 to 140",
    },
    {
      RIT,
      ":tempo 90 at 5<CR>",
      ":1notation.tempo Vivo q=140<CR>",
      "0:140 8:140> 12:112 16:90",
      "the a tempo at 5.1.00" .. KEEPS,
    },
    {
      { ":1,3notation.tempo accel.<CR>" },
      ":tempo 100 at 2<CR>",
      ":3notation.tempo a tempo<CR>",
      "0:120> 4:144 4:100 8:120",
    },
    {
      LARGO,
      ":tempo 56 at 5<CR>",
      ":12notation.tempo Andante q=80<CR>",
      "0:120 16:56 44:80",
    },
    { LARGO, ":tempo 56 at 5<CR>", ":5notation.tempo Largo q=50<CR>", "0:120 16:50" },
    { LARGO, ":tempo 56 at 5<CR>", ":5notation.tempo off<CR>", "0:120 16:56" },
    {
      RIT,
      ":tempo 100 at 4<CR>",
      ":3notation.tempo off<CR>",
      "0:120 8:120> 12:100 16:100",
      "the ramp 120 to 100 stays: `:tempo.ramp 3.1 off` and `:tempo.remove 4.1` take it away"
        .. "; the a tempo at 5.1.00 goes from 120 to 100",
    },
    {
      RIT,
      ":tempo.ramp 3 off<CR>",
      ":3notation.tempo Largo q=50<CR>",
      "0:120 8:50 12:96 16:96",
      "the tempo 96 at 4.1.00 stays: `:tempo.remove 4.1` takes it away; the a tempo at 5.1.00 goes from 120 to 96",
    },
    {
      {},
      ":tempo.ramp 1<CR>:tempo 90 at 3<CR>:1notation.tempo Largo q=50<CR>",
      ":1notation.tempo off<CR>",
      "0:120> 8:90",
      "the ramp 120 to 90 stays: `:tempo.ramp 1.1 off` and `:tempo.remove 3.1` take it away",
    },
    {
      RIT,
      forget,
      ":3notation.tempo off<CR>",
      "0:120 8:120> 12:96 16:120",
      "the ramp 120 to 96 stays: `:tempo.ramp 3.1 off` and `:tempo.remove 4.1` take it away"
        .. "; the a tempo at 5.1.00 keeps the tempo that the song has there",
    },
    {
      RIT,
      forget,
      ":1notation.tempo Vivo q=140<CR>",
      "0:140 8:120> 12:96 16:120",
      "the rit. at 3.1.00 and 1 more tempo mark keep the tempo that the song has there",
    },
  }) do
    local _, clip = song(T.notes(C_MAJOR), 64)
    for _, line in ipairs(row[1]) do
      keys(line)
    end
    local change = row[2] == forget and "a file with no record, " or row[2]
    if row[2] == forget then
      forget(clip)
    else
      keys(row[2])
    end
    keys(row[3])
    eq(tempo_text(), row[4], change .. row[3])
    eq(paw.ui.message.text:match("; (.*)"), row[5], change .. row[3] .. " says")
  end
end)

test("popover: a sign that each clip gets leaves the tempo marks of the clips and the tempo", function()
  local view, clip = song(T.notes(C_MAJOR), 64)
  local low = paw.add_part({ name = "Low" }):add_clip({ start = 0, length = 64 })
  view:edit(low)
  keys(":2notation.tempo rit.<CR>:3notation.tempo a tempo<CR>")
  keys("<Esc>:9<CR>v<localleader>taccel.<CR>:tempo 100 at 2<CR>")
  local tempo, marks = tempo_text(), low.meta.notation.marks
  view:edit(clip)
  for _, line in ipairs({ ":2notation.key D<CR>", ":3notation.bar ||<CR>", ":2notation.key off<CR>" }) do
    keys(line)
    eq(tempo_text(), tempo, line)
    eq(low.meta.notation.marks, marks, line .. " and the marks")
    eq(paw.ui.message.text:find("tempo", 1, true), nil, line .. " says nothing of a tempo")
  end
  keys(":1notation.tempo Vivo q=140<CR>")
  eq(
    paw.ui.message.text:match("; (.*)"),
    "the rit. at 2.1.00 keeps the tempo that you gave it; the a tempo at 3.1.00 goes from 120 to 140",
    "an edit in one clip knows the marks of the other"
  )
  keys(":3notation.tempo off<CR>")
  eq(#low.meta.notation.marks, 2, "off takes the mark that the page shows from the other clip")
end)

test("popover: the tempo of a clip that moved goes with it at the next edit of a tempo mark", function()
  for _, row in ipairs({
    { "a move", function(clip) clip.start = 16 end, "0:120 24:50 48:80" },
    {
      "a copy keeps the tempo of its source",
      function(clip) clip:duplicate({ start = 32 }) end,
      "0:120 8:50 40:50 48:80",
    },
    {
      "time that comes before it moves the tempo with it",
      function() paw.time.rearrange({ from = 0, to = 0, pieces = { { from = 32, to = 40 } } }) end,
      "0:50 8:120 16:50 48:80",
    },
    {
      "a tempo that the user changed stays where it is",
      function(clip)
        paw.tempolane.add(8, 56)
        clip.start = 16
      end,
      "0:120 8:56 24:50 48:80",
    },
    {
      "a change of the user at the new place stays",
      function(clip)
        paw.tempolane.add(24, 70)
        clip.start = 16
      end,
      "0:120 24:70 48:80",
      "the Largo q=50 at 7.1.00 keeps the tempo that you gave it",
    },
  }) do
    local view, clip = song(T.notes(C_MAJOR), 16)
    keys(":3notation.tempo Largo q=50<CR>")
    row[2](clip)
    view:edit(paw.add_part({ name = "Low" }):add_clip({ start = 0, length = 64 }))
    keys(":13notation.tempo Andante q=80<CR>")
    eq(tempo_text(), row[3], row[1])
    eq(paw.ui.message.text:match("; (.*)"), row[4], row[1] .. ", and the message")
  end
end)

test(
  "popover: in any order of edits, each tempo mark plays, and an edit changes only what depends on its mark",
  function()
    local TEXTS = { "Allegro q=132", "Largo", "rit.", "accel.", "a tempo", "a tempo", "Misterioso", "off" }
    load()
    local parse, tempo = require("notation.write").parse_tempo, require("notation.tempo")
    local BARS = 8
    local clips, id
    local function printed()
      local out = {}
      for _, clip in ipairs(clips) do
        for _, mk in ipairs(tempo.marks(clip:get())) do
          out[#out + 1] = mk
        end
      end
      table.sort(out, function(a, b) return a.at < b.at end)
      return out
    end
    --- The marks play what the page prints, when the user changed no tempo.
    local function check_page(what)
      local steady, list = 120, printed()
      for i, mk in ipairs(list) do
        local said, plays, after = what .. ": " .. mk.value .. " at " .. mk.at, paw.tempo.at(mk.at), list[i + 1]
        local last = paw.tempo.at(after and after.at - 1e-3 or BARS * 4)
        if mk.bpm then steady = mk.bpm end
        if mk.bpm or mk.change == "a tempo" then
          T.near(plays, steady, 1e-6, said)
          T.near(last, steady, 1e-6, said .. " holds")
        elseif mk.change then
          eq(
            (mk.change == "rit." and plays / last or last / plays) > 1.15,
            true,
            said .. ": " .. plays .. " to " .. last
          )
        end
      end
    end
    local function heard()
      local out = {}
      for i = 0, BARS * 8 do
        out[i] = paw.tempo.at(i / 2 + 0.25)
      end
      return out
    end
    --- The stretch that a mark at `at` can change: from the ramp before it,
    --- to the next mark with a tempo of its own.
    local function reach(at)
      local from, to = at, BARS * 4 + 4
      for _, mk in ipairs(printed()) do
        if mk.at < at then
          from = (mk.change == "rit." or mk.change == "accel.") and mk.at or at
        elseif mk.at > at and mk.bpm then
          return from, mk.at
        end
      end
      return from, to
    end
    for seed = 1, 30 do
      fresh()
      id = seed * 7919
      local function pick(n)
        id = (id * 1103515245 + 12345) % 2147483648
        return math.floor(id / 65536) % n + 1
      end
      clips = {}
      for i = 1, 2 do
        clips[i] = paw.add_part({ name = "Part " .. i }):add_clip({ start = 0, length = BARS * 4 })
      end
      local by_hand, done = {}, "seed " .. seed .. ":"
      local function drawn(beat, bpm)
        by_hand[beat] = bpm
        return bpm
      end
      for _ = 1, 16 do
        local at, edit = (pick(BARS) - 1) * 4, seed % 2 == 0 and pick(3) or 3
        if edit == 1 then
          done = done .. " :tempo at " .. at
          paw.tempolane.add(at, drawn(at, 60 + pick(100)))
        elseif edit == 2 then
          done = done .. " curve from " .. at + 3
          by_hand[at + 4] = nil
          local points = {
            { beat = at + 3, bpm = drawn(at + 3, 60 + pick(100)), ramp = true },
            { beat = at + 6, bpm = drawn(at + 6, 60 + pick(100)) },
          }
          for _, p in ipairs(paw.tempolane.points()) do
            if p.beat < at + 3 or p.beat > at + 6 then points[#points + 1] = p end
          end
          paw.tempolane.set_points(points)
        else
          local text = TEXTS[pick(#TEXTS)]
          local fields = text ~= "off" and parse(text) or nil
          if fields then
            fields = { value = text, bpm = fields.bpm, change = fields.change }
            if fields.change and fields.change ~= "a tempo" and pick(3) == 1 then
              fields.to = math.min(BARS, at / 4 + pick(3)) * 4
            end
          end
          done = done .. " " .. text .. (fields and fields.to and " to " .. fields.to or "") .. " at " .. at
          local from, to = reach(at)
          local before = heard()
          put_tempo(clips[pick(2)], at, fields)
          if fields and (fields.bpm or fields.change == "a tempo") then by_hand[at] = nil end
          for i, bpm in pairs(heard()) do
            local beat = i / 2 + 0.25
            if beat < from or beat > to then T.near(bpm, before[i], 1e-6, done .. ": beat " .. beat .. " stays") end
          end
          for beat, bpm in pairs(by_hand) do
            T.near(paw.tempo.at(beat), bpm, 1e-6, done .. ": the change of the user at beat " .. beat)
          end
          if seed % 2 == 1 then check_page(done) end
        end
      end
      for bar = 1, BARS do
        put_tempo(clips[1], (bar - 1) * 4)
      end
      if seed % 2 == 1 then eq(tempo_text(), "0:120", done .. ": with no mark, no change is left") end
    end
  end
)

test(
  "popover: inside a subproject, a tempo mark and a time signature write the time that the subproject plays",
  function()
    for _, row in ipairs({
      { own = true, song = "120", nest = "60 > 48 | 3/4" },
      { own = false, song = "120 > 96 | 3/4" },
    }) do
      fresh()
      local view = load()
      local part = paw.add_part({ name = "Cue" })
      local nest = api.nest_add({ name = "Cue", length = 16 })
      local inner = api.part_add({ name = "Lead", nest = nest })
      local clip = api.clip_add(inner, { start = 0, length = 16, notes = T.notes(C_MAJOR) })
      api.clip_add(part.id, { nest = nest, start = 16 })
      paw.cursor.set_part(part.id)
      paw.cursor.set_beat(16)
      if row.own then keys(":nest.time own 60<CR>") end
      keys("znn")
      view:edit(paw.clip(clip))
      keys(":2notation.tempo rit.<CR>")
      keys(":3notation.meter 3/4<CR>")
      local own = api.nest_get(nest)
      local function text(tempos, meters)
        local out = {}
        for i, p in ipairs(tempos) do
          out[i] = string.format("%g", p.bpm)
        end
        local last = meters and meters[#meters]
        return table.concat(out, " > ", #out > 1 and 2 or 1)
          .. (last and #meters > 1 and " | " .. last.num .. "/" .. last.den or "")
      end
      local map = api.tempo_points()
      eq(text(map.tempos, map.signatures), row.song, "the song")
      if row.own then eq(text(own.tempo.points, own.meter.changes), row.nest, "the subproject") end
      keys("<Esc>")
    end
  end
)

test("popover: a time signature writes the bars again, the music where it was", function()
  local view, clip = song(T.notes(C_MAJOR))
  local before = {}
  for i, n in ipairs(clip:notes()) do
    before[i] = n.start .. ":" .. n.pitch
  end
  keys("<localleader>m6/8<CR>")
  local sc = score_of(clip)
  eq(sc.measures[1].meter[1] .. "/" .. sc.measures[1].meter[2], "6/8", "6/8 from bar 1")
  local after = {}
  for i, n in ipairs(clip:notes()) do
    after[i] = n.start .. ":" .. n.pitch
  end
  eq(table.concat(after, " "), table.concat(before, " "), "every note where it was")
  eq(
    require("notation.model").text(view:layout()):match("^[^|]*"),
    "q C4 e~ D4 e D4 q E4 ",
    "bar 1 holds three quarters, D tied over the half bar"
  )
  eq(paw.time.signature_at(0), 6, "the song's bars follow")
  keys("<localleader>m3+3+2/8<CR>")
  sc = score_of(clip)
  eq(table.concat(sc.measures[1].groups, "+"), "3+3+2", "an additive metre keeps its groups")
  eq(view:layout().measures[1].meter.groups ~= nil, true, "and is beamed by them")
  keys("u")
  keys("u")
  eq(score_of(clip).measures[1].meter[1] .. "/" .. score_of(clip).measures[1].meter[2], "4/4", "undone")
end)

test("popover: a key change at a bar, written and spelled by it", function()
  local view, clip = song(T.notes(C_MAJOR), 12)
  view:set(nil, 4)
  keys("<localleader>kEb<CR>")
  local sc = score_of(clip)
  eq(sc.measures[2].key.fifths, -3, "E flat from bar 2")
  local layout = view:layout()
  eq(layout.measures[2].fifths, -3, "laid out in it")
  eq(layout.measures[2].key_change, true, "a change there")
  eq(layout.measures[1].fifths, 0, "bar 1 as before")
  -- B natural in E flat needs its natural sign.
  local b
  for _, ev in ipairs(layout.measures[2].staves[1]) do
    for _, n in ipairs(ev.notes or {}) do
      if n.pitch == 71 then b = n end
    end
  end
  eq(b.acc, 0, "B natural shows its sign")
  keys("<localleader>kf#m<CR>")
  eq(score_of(clip).measures[2].key.fifths, 3, "f#m: three sharps")
  keys("<localleader>kD dorian<CR>")
  eq(score_of(clip).measures[2].key.fifths, 0, "D dorian: none")
  eq(view:layout().measures[2].key_change, nil, "the same key as before is no change")
  keys("<localleader>kA<CR>")
  view:set(nil, 8)
  keys("<localleader>kC<CR>")
  eq(view:layout().measures[3].key_change, true, "back to C at bar 3")
  eq(T.screen(140, 110):find("♮", 1, true) ~= nil, true, "its naturals are drawn")
end)

test("popover: a clef change at a bar, and alto on the first", function()
  local view, clip = song(T.notes(C_MAJOR), 8)
  view:set(nil, 4)
  keys("<localleader>Cbass<CR>")
  local sc = score_of(clip)
  eq(sc.measures[2].clef[sc.staves[1].id], "bass", "bass from bar 2")
  local layout = view:layout()
  eq(layout.measures[2].clefs[1], "bass", "laid out so")
  local g = layout.measures[2].staves[1][1].notes[1]
  eq(g.pos, 14, "G4 on the bass staff is three ledger lines above it")
  view:set(nil, 0)
  keys("<localleader>Calto<CR>")
  eq(score_of(clip).staves[1].clef, "alto", "the staff's own clef in bar 1")
end)

test("popover: barlines, repeats and endings", function()
  local view, clip = song(T.notes(C_MAJOR), 16)
  view:set(nil, 2)
  keys("<localleader>b||<CR>")
  local sc = score_of(clip)
  eq(sc.measures[1].barline, "||", "a double barline after the cursor's bar")
  view:set(nil, 4)
  keys("<localleader>b|:<CR>")
  eq(score_of(clip).measures[2].repeat_start, true, "a start repeat")
  view:set(nil, 4)
  keys("<localleader>b:|<CR>")
  eq(score_of(clip).measures[1].barline, ":|", "at a bar's start the barline before it")
  view:set(nil, 13)
  keys("<localleader>b|.<CR>")
  eq(score_of(clip).measures[4].barline, "|.", "the final barline")
  keys("v<localleader>b2.<CR>")
  eq(score_of(clip).measures[4].volta, 2, "a second ending")
end)

--- The signs of a clip's bars: "1:|" a barline of bar 1, "|:2" a start
--- repeat, "2.3" bar 3 in the second ending.
local function signs(clip)
  local out = {}
  for i, m in ipairs(score_of(clip).measures) do
    if m.repeat_start then out[#out + 1] = "|:" .. i end
    if m.volta then out[#out + 1] = m.volta .. "." .. i end
    if m.barline then out[#out + 1] = i .. m.barline end
  end
  return table.concat(out, " ")
end

--- Each row: the keys on five empty bars, the signs after, and what is said last.
for _, case in ipairs({
  { ":2<CR>vab\\b1.<CR>", "1.2", "first ending" },
  { ":2<CR>v2ab\\b1.<CR>", "1.2 1.3", "first ending" },
  { ":2,3notation.bar 2.<CR>", "2.2 2.3", "second ending" },
  { ":3<CR>\\b:|<CR>:3<CR>\\boff<CR>", "", "taken away: the end repeat of bar 2" },
  {
    ":2<CR>vab\\b1.<CR>:3<CR>\\b:|:<CR>:2<CR>vab\\boff<CR>",
    "|:3",
    "taken away: ending 1 of bar 2, the end repeat of bar 2",
  },
  { ":3<CR>\\b:|:<CR>:3<CR>\\b|<CR>", "", "taken away: the end repeat of bar 2, the start repeat of bar 3" },
  { ":3<CR>\\boff<CR>", "", "plain barlines here already" },
}) do
  test("popover: barlines and endings go on the bars chosen: " .. case[1], function()
    local _, clip = song(nil, 20)
    keys((case[1]:gsub("\\", "<localleader>")))
    eq(signs(clip), case[2], "the signs of the bars")
    eq(T.last_message(), case[3], "what is said")
  end)
end

--- What one change made of a clip and the song: "bars" the signature of
--- each bar, then the count of the marks and bars the clip keeps.
local function kept(clip)
  local own = (clip:get().meta or {}).notation or {}
  local sig = paw.time.signature_at(clip:get().start + clip:get().length - 1)
  return string.format("%d/%d %d %d", sig, select(2, paw.time.signature_at(0)), #(own.marks or {}), #(own.bars or {}))
end

--- Each row: the keys on a clip of three bars, and what they say: nothing
--- goes on another bar.
for _, case in ipairs({
  { ":25notation.meter 3/4<CR>", "bar 25 is outside the clip, which has bars 1 to 3" },
  { ":25notation.key D<CR>", "bar 25 is outside the clip, which has bars 1 to 3" },
  { ":25notation.tempo q=60<CR>", "bar 25 is outside the clip, which has bars 1 to 3" },
  { ":25notation.dyn p<CR>", "bar 25 is outside the clip, which has bars 1 to 3" },
  { ":25notation.text dolce<CR>", "bar 25 is outside the clip, which has bars 1 to 3" },
  { ":25<CR>\\m3/4<CR>", "bar 4 is past the end of the clip: enter notes there first" },
  { ":25<CR>\\kD<CR>", "bar 4 is past the end of the clip: enter notes there first" },
  { ":25<CR>\\Calto<CR>", "bar 4 is past the end of the clip: enter notes there first" },
  { ":25<CR>\\b|:<CR>", "bar 4 is past the end of the clip: enter notes there first" },
  { ":25<CR>\\rB<CR>", "bar 4 is past the end of the clip: enter notes there first" },
}) do
  test("popover: a mark past the end of the clip is refused: " .. case[1], function()
    local _, clip = song(T.notes(C_MAJOR), 12)
    keys((case[1]:gsub("\\", "<localleader>")))
    eq(T.last_message(), case[2], "why")
    eq(kept(clip), "4/4 0 0", "nothing is written")
  end)
end

--- C5 and E5 held from bar 2 to the end of bar 3, after a quarter.
local HELD = { T.note(60, 0, 1), T.note(72, 4, 8), T.note(76, 4, 8) }

--- Each row: the keys, for a chord that a tie holds in bar 3.
for _, typed in ipairs({ ":3<CR>\\ofermata<CR>", ":3notation.orn fermata<CR>", ":3<CR>v\\ofermata<CR>" }) do
  test("popover: a fermata on a held chord goes over its last tied note: " .. typed, function()
    local view = song(HELD, 12)
    keys((typed:gsub("\\", "<localleader>")))
    eq(T.last_message(), "fermata on 1 chord", "what is said")
    local at = {}
    for _, ev in ipairs(require("notation.model").events(view:layout())) do
      for name in pairs(ev.late or {}) do
        at[#at + 1] = ev.start .. name
      end
    end
    eq(at, { "8fermata" }, "where it is drawn")
  end)
end

test("popover: text, rehearsal marks with song markers, techniques", function()
  local view, clip = song(T.notes(C_MAJOR), 16)
  keys("<localleader>Xdolce<CR>")
  eq(marks_of(clip, "text")[1].value, "dolce", "text")
  keys("<localleader>r<CR>")
  view:set(nil, 8)
  keys("<localleader>r<CR>")
  local sc = score_of(clip)
  eq(sc.measures[1].rehearsal, "A", "A first")
  eq(sc.measures[3].rehearsal, "B", "B next")
  local names = {}
  for _, m in ipairs(paw.marks.list()) do
    names[#names + 1] = m.name .. "@" .. m.beat
  end
  eq(table.concat(names, " "), "A@0 B@8", "song marks")
  keys("<localleader>ppizz.<CR>")
  eq(marks_of(clip, "technique")[1].value, "pizz.", "a technique")
end)

test("popover: ornaments and fermatas on the chord", function()
  local view, clip = song(T.notes(C_MAJOR), 8)
  keys("<localleader>otr<CR>")
  local D = require("notation.doc")
  local first
  D.each(score_of(clip), function(ev)
    if ev.kind == "chord" and not first then first = ev end
  end)
  eq(first.art, { trill = true }, "a trill")
  view:set(nil, 7)
  keys("<localleader>ofermata<CR>")
  local last
  D.each(score_of(clip), function(ev)
    if ev.kind == "chord" then last = ev end
  end)
  eq(last.art and last.art.fermata, true, "a fermata")
  eq(clip:notes()[8].length, 1, "held its whole length")
end)

test("popover: intervals add a note to each chord of the selection", function()
  local view, clip = song({ T.note(60, 0, 1), T.note(62, 1, 1), T.note(64, 2, 1) }, 4)
  keys("v2l<localleader>i3<CR>")
  local pitches = {}
  for _, n in ipairs(clip:notes()) do
    pitches[#pitches + 1] = n.pitch
  end
  eq(table.concat(pitches, " "), "60 64 62 65 64 67", "a third above each, in the key")
  view:set(nil, 0)
  keys("<Esc><localleader>i-6<CR>")
  eq(clip:notes()[1].pitch, 52, "a sixth below the lowest: E3")
  view:set(nil, 1)
  keys("<localleader>iP5<CR>")
  local top = 0
  for _, n in ipairs(clip:notes()) do
    if n.start == 1 then top = math.max(top, n.pitch) end
  end
  eq(top, 72, "a perfect fifth above F4")
end)

test("popover: tuplets, on a beat and while entering", function()
  local view, clip = song(nil, 4)
  keys("i<C-o><localleader>35<CR>")
  eq(view.tuplet and view.tuplet[1], 5, "entering quintuplets")
  eq(paw.keymap.mode, "i", "still entering")
  keys("cdefg<Esc>")
  local starts = {}
  for _, n in ipairs(clip:notes()) do
    starts[#starts + 1] = string.format("%.2f", n.start)
  end
  eq(table.concat(starts, " "), "0.00 0.80 1.60 2.40 3.20", "five in the time of four quarters")
  view = song({ T.note(60, 0, 0.5), T.note(62, 0.5, 0.5) }, 4)
  view:set(nil, 0)
  keys("<localleader>33<CR>")
  local layout = view:layout()
  eq(layout.measures[1].staves[1][1].tuplet ~= nil, true, "the beat as a triplet")
end)

test("popover: a selection into another voice", function()
  local view, clip = song({ T.note(67, 0, 1), T.note(69, 1, 1) }, 4)
  view:set(nil, 0)
  keys("vl<localleader>v2<CR>")
  local voices = {}
  local D = require("notation.doc")
  D.each(score_of(clip), function(ev, _, _, v)
    if ev.kind == "chord" then voices[#voices + 1] = v end
  end)
  eq(table.concat(voices, " "), "2 2", "both chords in voice 2")
  eq(view.voice, 2, "and entering there")
end)

--- Each row: the keys on C4 at beat 0, a rest, and D4 and E4 at beats 2 and
--- 3, then the syllables by their beats, and what is said last.
for _, case in ipairs({
  { "l\\lla <CR>", "2:la", nil },
  { "l\\lla lo<CR>", "2:la 3:lo", nil },
  { "2l\\lverse=2 la lo <CR>", "2:/la 3:/lo", nil },
  { "3l\\lla lo<CR>", "3:la", "no note is left for a syllable: Esc ends" },
  { "4l\\lla <Esc>", "", "no note from here on for a syllable" },
}) do
  test("popover: a syllable goes to a note or is refused: " .. case[1], function()
    local view = song({ T.note(60, 0, 1), T.note(62, 2, 1), T.note(64, 3, 1) }, 8)
    keys((case[1]:gsub("\\", "<localleader>")))
    local sung = {}
    for _, ev in ipairs(require("notation.model").events(view:layout())) do
      local second = ev.source and ev.source.lyrics and "/" .. ev.source.lyrics[1] or ""
      if ev.lyric or second ~= "" then sung[#sung + 1] = ev.start .. ":" .. (ev.lyric or "") .. second end
    end
    eq(table.concat(sung, " "), case[2], "the syllables")
    if case[3] then eq(T.last_message(), case[3], "what is said") end
  end)
end

test("popover: lyrics go note by note with Space, hyphens and a second verse", function()
  local view, clip = song(T.notes(C_MAJOR), 8)
  keys("<localleader>lHal-le-lu<Space>jah<CR>")
  local layout = view:layout()
  local words = {}
  for _, ev in ipairs(require("notation.model").events(layout)) do
    if ev.source and ev.source.lyric then words[#words + 1] = ev.source.lyric end
  end
  eq(table.concat(words, " "), "Hal- le- lu jah", "syllable by syllable")
  view:set(nil, 0)
  keys("<localleader>lverse=2 A<Space>men<CR>")
  local sc = score_of(clip)
  local second = {}
  require("notation.doc").each(sc, function(ev)
    if ev.lyrics then second[#second + 1] = ev.lyrics[1] end
  end)
  eq(table.concat(second, " "), "A men", "verse 2")
  -- Tall enough for the lyrics under the staff whatever other panels are open.
  local shown = table.concat(api.ui_snapshot(140, 110), "\n")
  eq(shown:find("men", 1, true) ~= nil, true, "drawn:\n" .. shown)
end)

--- The keys typed after the prompt of a lyric, and the lyrics of the notes.
local HOLDS = {
  { "u--no<Space>la<CR>", "u- | - | no | la | ." },
  { "la<Space>_-mi<CR>", "la | - | - | mi | ." },
  { "u-no_ad_<Space>la<CR>", "u- | no_ad | la | . | ." },
}

test("popover: - alone, and _ on an empty line, hold the vowel, and _ in a syllable joins two words", function()
  for _, row in ipairs(HOLDS) do
    local view = song(T.notes(C_MAJOR), 8)
    keys("<localleader>l" .. row[1])
    local words = {}
    for _, ev in ipairs(require("notation.model").events(view:layout())) do
      if #words < 5 and ev.source then words[#words + 1] = ev.source.lyric or "." end
    end
    eq(table.concat(words, " | "), row[2], row[1])
  end
end)

test("popover: chord symbols with Space to the next beat and Tab from what sounds", function()
  local view, clip = song({ T.note(60, 0, 2), T.note(64, 0, 2), T.note(67, 0, 2) }, 4)
  keys("<localleader>qCmaj7<Space>G/B<CR>")
  local list = marks_of(clip, "chord")
  local values = {}
  for _, mk in ipairs(list) do
    values[#values + 1] = mk.value
  end
  eq(table.concat(values, " "), "Cmaj7 G/B", "one a beat")
  view:set(nil, 0)
  keys("<localleader>q")
  local cands = require("notation.write").chord_candidates("")
  eq(cands[1].text, "C", "what sounds there comes first: " .. tostring(cands[1].text))
  keys("<Esc>")
  eq(T.screen(140, 110):find("G/B", 1, true) ~= nil, true, "drawn")
end)

test("popover: the engraved page draws the popover at the caret", function()
  song(T.notes(C_MAJOR))
  keys("<localleader>dmp")
  local drawing = paw.canvas.paint("notation", 900, 500, {})
  local found
  for _, op in ipairs(drawing and drawing.ops or {}) do
    for _, x in ipairs(op) do
      if x == "dynamic " then found = true end
    end
  end
  eq(found, true, "the prompt is painted")
  keys("<Esc>")
end)

test("popover: the engraved page draws what the popovers wrote", function()
  local view = song(T.notes(C_MAJOR), 16)
  keys("<localleader>tAllegro q=132<CR>")
  keys("<localleader>r<CR>")
  keys("<localleader>qCmaj7<CR>")
  keys("<localleader>otr<CR>")
  view:set(nil, 4)
  keys("<localleader>kD<CR>")
  view:set(nil, 6)
  keys("<localleader>ofermata<CR>")
  view:set(nil, 8)
  keys("<localleader>Calto<CR>")
  keys("<localleader>b1.<CR>")
  local drawing = paw.canvas.paint("notation", 1400, 600, { glyphs = true })
  local glyphs, texts = {}, {}
  for _, op in ipairs(drawing.ops) do
    if op[1] == "g" then glyphs[op[5]] = true end
    if op[1] == "t" then texts[op[4]] = true end
  end
  local font = require("notation.smufl").font()
  for _, name in ipairs({ "metNoteQuarterUp", "ornamentTrill", "fermataAbove", "cClef", "accidentalSharp" }) do
    eq(glyphs[font.glyphs[name].cp], true, name .. " is drawn")
  end
  for _, text in ipairs({ "Allegro", "= 132", "A", "Cmaj7", "1." }) do
    eq(texts[text], true, text .. " is drawn")
  end
end)

test("score: after an undo the page names the score's own chords, not ones an edit changed since", function()
  local view, clip = song({ T.note(67, 0, 1), T.note(69, 1, 1) }, 4)
  local D = require("notation.doc")
  view:layout()
  view:set(nil, 0)
  keys("vl:notation.voice 2<CR>")
  local moved = 0
  D.each(score_of(clip), function(ev, _, _, v)
    if ev.kind == "chord" and v == 2 then moved = moved + 1 end
  end)
  eq(moved, 2, "both chords moved into voice 2")
  view:layout()
  keys("u")
  local sc = score_of(clip)
  local bad = {}
  for _, m in ipairs(view:layout().measures) do
    for _, evs in ipairs(m.staves) do
      for _, ev in ipairs(evs) do
        if ev.source and ev.source.id ~= "" then
          local _, _, _, _, found = D.find(sc, ev.source.id)
          if found ~= ev.source then bad[#bad + 1] = ev.source.id end
        end
      end
    end
  end
  eq(table.concat(bad, " "), "", "every event's source is the score's")
  -- And an edit through them reaches the score.
  view:set(nil, 0)
  keys("<localleader>otr<CR>")
  local first
  D.each(score_of(clip), function(ev)
    if ev.kind == "chord" and not first then first = ev end
  end)
  eq(first.art, { trill = true }, "the chord under the cursor took the trill")
end)
