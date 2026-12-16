local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local TPQ = paw.timegrid.TPQ
local roll = paw.ui.views:get("pianoroll")

--- What the singer of the kind `choir` was asked to do, in order.
local asked = {}
--- The phrases that the singer gives for each clip.
local phrases = {}

--- The phonemes of a lyric: its letters, the consonants before the first
--- vowel a 32nd note early.
local function phonemes_of(note)
  local out, vowel = {}, false
  for ch in (note.lyric or ""):lower():gmatch("%a") do
    vowel = vowel or ch:match("[aeiou]") ~= nil
    out[#out + 1] = { phoneme = ch, tick = vowel and 0 or -TPQ / 8 }
  end
  return out, false
end

local CHOIR = {
  title = "Choir part",
  singer = {
    meta = "choir",
    switch = "vb",
    voices = 1,
    controls = {
      { key = "vb", kind = "record", fields = { depth = "c" }, toggle = "on" },
      { key = "po", kind = "choice", choices = function() return { "en", "es" } end },
      { key = "cut", kind = "param", param = "cutoff" },
      { key = "ph", kind = "phonemes", of = phonemes_of },
    },
    name = function() return "Alto" end,
    phrases = function(clip) return phrases[clip.id] or {} end,
    sing_again = function(clip)
      asked[#asked + 1] = "sing again"
      return clip ~= nil
    end,
    audition = function(_, note) asked[#asked + 1] = "sing " .. note.lyric end,
    choose = function() asked[#asked + 1] = "choose" end,
    pitch_line = function() return { { 4, 79.2 }, { 5, 79.2 } } end,
  },
}

--- The part Choir of the kind `choir` with a synth and the clip Words,
--- "la mi do" on E5 D5 C5 from 2.1.00, and the roll open on its first
--- note. With `absent`, the kind is taken away before the roll opens.
local function choir(absent)
  T.start()
  asked = {}
  paw.opt.note_grid, paw.opt.note_zoom = "1/16", 4
  paw.kinds.define("part", "choir", CHOIR)
  T.after(function() paw.kinds.remove("part", "choir") end)
  local part = paw.part_kinds.add("choir", { name = "Choir" })
  part:add_device("synth")
  local notes = {}
  for i, n in ipairs({ { 76, "la" }, { 74, "mi" }, { 72, "do" } }) do
    notes[i] = { pitch = n[1], start = 3 + i, length = 1, velocity = 90, lyric = n[2] }
  end
  notes[1].meta = { choir = { po = "es" } }
  local clip = part:add_clip({ name = "Words", start = 0, length = 8, notes = notes })
  phrases[clip.id] = { { from = 4, to = 7, state = "waiting" } }
  if absent then paw.kinds.remove("part", "choir") end
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  T.keys("<CR>")
  roll:set(76, 4)
  T.settle()
  return part, clip
end

--- The data that the note at `start` of `clip` keeps for the choir.
local function kept(clip, start)
  for _, n in ipairs(clip:notes()) do
    if n.start == start then return n.meta and n.meta.choir or {} end
  end
end

test("sung kind: the screen of a sung clip of a kind of part", function()
  choir()
  T.expect_screen("choir", 90, 24, { rows = { 1, 14 } })
end)

test("sung kind: the ruler row sung shows the state that the singer gives for each phrase", function()
  local part, clip = choir()
  phrases[clip.id] = { { from = 4, to = 7, state = "sung" } }
  T.settle()
  paw.editor.controls.changed(part.id)
  T.settle()
  local text = T.screen(90, 24)
  eq(text:find("▏sung", 1, true) ~= nil and text:find("waiting", 1, true) == nil, true, "the new state shows")
end)

test("sung kind: the lane of the parameter that the singer names shows under the notes", function()
  choir()
  local list = {}
  for _, lane in ipairs(roll:lanes(roll:clip()).list) do
    list[#list + 1] = lane.param or lane.kind
  end
  eq(table.concat(list, " "), "phonemes velocity note cutoff", "the lanes of a sung clip")
end)

test("sung kind: the note line shows the fields of the controls choice and param", function()
  choir()
  T.keys("<C-w>j<C-w>j")
  T.settle()
  local text = T.screen(120, 40)
  eq(text:find("po es", 1, true) ~= nil, true, "the choice of the note")
  eq(text:find("cut 4 kHz", 1, true) ~= nil, true, "the value of the parameter of the device of the part")
end)

test("sung kind: :note.set takes a name of the choices of a choice control", function()
  local _, clip = choir()
  T.keys(":note.set po=en<CR>")
  eq(kept(clip, 4).po, "en", "a name of the choices")
  T.keys(":note.set po=fr<CR>")
  eq(paw.ui.message.text, "po: po is one of en, es, or none", "a name that is not a choice says why")
end)

--- The keys of the scope `pianoroll.sung` on a clip of the kind `choir`:
--- the keys, what the singer was asked, the message, and the phoneme lit
--- when the keys go to the phoneme row.
local KEYS = {
  { "~", {}, "vb on" },
  { "\\S", { "choose" } },
  { "gR", { "sing again" }, "Alto sings Words again" },
  { "gh", { "sing la" }, "Alto sings la" },
  { "]p", {}, nil, 1 },
  { "[p", {}, nil, 2 },
}

for _, row in ipairs(KEYS) do
  local keys, want, said, lit = row[1], row[2], row[3], row[4]
  test("sung kind: the key " .. keys .. " of a sung clip calls the singer", function()
    choir()
    paw.ui.message = nil
    T.keys(keys)
    eq(asked, want, keys .. " asks the singer")
    eq(paw.ui.message and paw.ui.message.text, said, keys .. " says what it did")
    local state = roll:lanes(roll:clip())
    local focused = state.list[state.focus] or {}
    eq(focused.kind == "phonemes" and focused.field or nil, lit, keys .. " lights a phoneme of the row")
  end)
end

test("sung kind: ~ switches the vibrato of the note at the cursor, one undo step", function()
  local _, clip = choir()
  T.keys("~")
  eq(kept(clip, 4).vb, { on = true }, "the note keeps the switch")
  T.keys("u")
  eq(kept(clip, 4).vb, nil, "one u takes it back")
end)

test("sung kind: + on a phoneme moves its start 5/480 of a beat, one undo step", function()
  local _, clip = choir()
  T.keys("]p]p+")
  eq(paw.ui.message.text, "phoneme a +5 ms", "it says where the vowel starts, in ms at the tempo")
  eq(kept(clip, 4).phonemes[2].tick, TPQ / 96, "the vowel starts 5/480 of a beat later")
  T.keys("u")
  eq(kept(clip, 4).phonemes, nil, "one u gives back the singer's phonemes")
end)

test("sung kind: c in insert mode refuses a chord for a voice that sings one note at a time", function()
  choir()
  T.keys("ic")
  eq(paw.ui.message.text, "the singer of the clip sings one note at a time: no chord", "c refuses a chord")
  T.keys("<Esc>")
end)

test("sung kind: step input takes the highest key of a chord for a voice that sings one note at a time", function()
  choir()
  api.midi_test_ports({ "Test Keys" })
  T.after(function() api.midi_test_ports({}) end)
  roll:set(60, 0)
  T.keys("I")
  paw.midi.inject({ type = "note_on", pitch = 60, velocity = 100, port = "Test Keys" })
  paw.midi.inject({ type = "note_on", pitch = 67, velocity = 100, port = "Test Keys" })
  paw.midi.inject({ type = "note_on", pitch = 64, velocity = 100, port = "Test Keys" })
  paw.flush()
  eq(select(2, paw.roll_draw.text()):match("^%d+"), "67", "the chord enters its highest key alone")
  T.keys("<Esc><Esc>")
end)

test("sung kind: the keys of the scope pianoroll.kind.choir hold on a clip of the kind", function()
  choir()
  local pressed = 0
  paw.keymap.set("<localleader>z", function() pressed = pressed + 1 end, { view = "pianoroll.kind.choir" })
  T.after(function() paw.keymap.del("<localleader>z", { view = "pianoroll.kind.choir" }) end)
  T.keys("\\z")
  eq(pressed, 1, "the key of the kind runs in the roll")
end)

test("sung kind: a clip of a kind that is not loaded has no singer, with its lyrics and data kept", function()
  local _, clip = choir(true)
  local text = T.screen(90, 24)
  eq(text:find("singer:", 1, true), nil, "no singer in the header")
  eq(text:find("waiting", 1, true), nil, "no ruler row sung")
  T.keys("gR")
  eq(paw.ui.message.text, "no singer sings this clip: wire its lane into a producer in the part graph", "gR says why")
  eq(kept(clip, 4).po, "es", "the data of the notes stays")
  eq(clip:notes()[1].lyric, "la", "the lyric stays")
end)

test("sung kind: frames that show no change read the kind of the part and the voice no more", function()
  choir()
  T.screen(90, 24)
  local before = paw.editor.controls.kind_reads()
  T.screen(90, 24)
  T.screen(90, 24)
  eq(paw.editor.controls.kind_reads() - before, 0, "two more frames read the kind and the voice again")
end)

--- What the header shows for a voice that `name` gives.
local VOICES = {
  { function() return "" end, "singer: Choir part" },
  { function() error("no voicebank") end, "singer: Choir part (the voice failed:" },
}

test("sung kind: a voice that has no name or fails shows the title of the kind, and why it failed", function()
  local name = CHOIR.singer.name
  T.after(function() CHOIR.singer.name = name end)
  for _, row in ipairs(VOICES) do
    CHOIR.singer.name = row[1]
    choir()
    local text = T.screen(90, 24)
    eq(text:find(row[2], 1, true) ~= nil, true, row[2])
  end
end)
