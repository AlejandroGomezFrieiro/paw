-- Tests of the articulations extension; tests/suite.lua runs them.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local api = paw.api

local EXAMPLE = "extensions/articulations/articulations/examples/violin-section.art.toml"

local art
local function load()
  if not art then
    paw.ext.load("extensions/articulations")
    art = require("articulations")
  end
  return art
end

local keys = T.keys

local function ex(line)
  paw.commands.exec(line)
  api.undo_checkpoint()
end

--- The notes' articulations as "pitch:code", in order ("-" for none).
local function codes(clip)
  local out = {}
  for i, n in ipairs(clip:notes()) do
    out[i] = n.pitch .. ":" .. (art.m2.code(art.attr_of(n)) or "-")
  end
  return table.concat(out, " ")
end

--- A part with a synth and a clip of four notes, bound to the example map,
--- open in the piano roll with the cursor on the first note.
local function strings(notes)
  load()
  fresh()
  paw.keymap.feed("<Esc><Esc>")
  local part = paw.add_part({ name = "Violins" })
  part:add_device("synth")
  local clip = part:add_clip({
    start = 0,
    length = 8,
    name = "line",
    notes = notes or {
      { pitch = 67, start = 0, length = 1 },
      { pitch = 69, start = 1, length = 1 },
      { pitch = 71, start = 2, length = 1 },
      { pitch = 72, start = 3, length = 1 },
    },
  })
  paw.flush()
  art.bind(part.id, EXAMPLE)
  api.undo_checkpoint()
  local roll = paw.ui.views:get("pianoroll")
  roll:edit(clip)
  roll:set(67, 0)
  return part, clip, roll
end

-- Reading ------------------------------------------------------------------------------

-- Binding and setting ------------------------------------------------------------------------

test("articulations: binding keeps the map on the part and hands the core its downgrade map", function()
  local part = strings()
  local info = art.info(part.id)
  eq(info.map .. " " .. info.default .. " " .. info.names["11.A"], "violin-section sustain pz", "the binding")
  local am = art.attr_map(part.id)
  eq(
    am.send .. " " .. am.default .. " " .. am.arts["11.A"].out .. " " .. table.concat(am.chase, ","),
    "change 10.0 ks=E1 1,11,64",
    "attr_map"
  )
  paw.cmd("art.default", { "staccato" })
  eq(art.attr_map(part.id).default, "11.0", "the default compiles into it")
end)

test(
  "articulations: :art sets the note under the cursor, a range, a selection and :g's matches, each one undo step",
  function()
    local _, clip, roll = strings()
    paw.ui.focus("pianoroll")
    ex("art stc")
    eq(codes(clip), "67:11.0 69:- 71:- 72:-", "the note under the cursor")
    ex("%art pizz")
    eq(codes(clip), "67:11.A 69:11.A 71:11.A 72:11.A", "the whole clip")
    roll:set(71, 2)
    keys("v$")
    keys("<Esc>")
    ex("'<,'>art trem")
    eq(codes(clip), "67:11.A 69:11.A 71:12.0 72:12.0", "a selection")
    ex("g/art=pz/art none")
    eq(codes(clip), "67:- 69:- 71:12.0 72:12.0", ":g with the art field")
    keys("u")
    eq(codes(clip), "67:11.A 69:11.A 71:12.0 72:12.0", "undone in one step")
    ex("%art 13.2")
    eq(codes(clip), "67:13.2 69:13.2 71:13.2 72:13.2", "a code")
  end
)

test(
  "articulations: M2-123 codes are read and written, with the profile's fallback and the words libraries use",
  function()
    local m2 = load().m2
    local a = m2.parse("11.A")
    eq(a.type .. " " .. a.data, "17 40960", "11.A is classification 0x11, subclass A in the top four bits")
    eq(m2.code(m2.parse("11.a3")), "11.A3", "a variation")
    eq(m2.describe(a), "pizzicato (11.A)", "in words")
    eq(select(2, m2.parse("21.0")), "`21.0`: a classification runs from 10 to 1F", "out of the profile")
    local f = m2.fallbacks(m2.parse("11.A3"))
    eq(
      f[1] .. " " .. f[2] .. " " .. f[4] .. " " .. f[5],
      "11.A3 11.A 11.0 10.0",
      "variation, subclass, classification, sustain"
    )
    eq(
      m2.guess("Trill M2") .. " " .. m2.guess("trill m2"),
      "13.2 13.0",
      "a capital tells a major second from a minor one"
    )
    eq(
      m2.guess("Spicc short") .. " " .. m2.guess("Legato fast") .. " " .. (m2.guess("rach") or "nil"),
      "11.5 10.2 nil",
      "words"
    )
    eq(m2.modifier("Con Sord Long"), "mute=straight", "a modifier the profile makes a controller")
  end
)

test("articulations: the example map reads, in file order, with its ranges and keyswitch rows", function()
  local maps = load().maps
  local map = assert(maps.load(EXAMPLE))
  local ids = {}
  for i, a in ipairs(map.arts) do
    ids[i] = a.id .. "=" .. a.code
  end
  eq(
    table.concat(ids, " "),
    "sustain=10.0 legato=10.2 staccato=11.0 spiccato=11.5 pizzicato=11.A col-legno=11.C tremolo=12.0 trill-min=13.0 trill-maj=13.2 harmonics=14.0",
    "the articulations"
  )
  eq(
    table.concat({ map.range[1], map.range[2], map.keyswitches[1], map.keyswitches[2] }, " "),
    "55 105 24 33",
    "G3-A7, C1-A1"
  )
  eq(
    map.by_id.harmonics.out .. " | " .. maps.out_text(map.by_id.harmonics.events),
    "ks=A1 cc1=96 | ks=A1 cc1=96",
    "an out line, read and written"
  )
  eq(#map.mods .. " " .. map.mods[1].id, "2 con-sord", "the modifiers")
  local bad = select(2, maps.parse('format = 1\n[art]\nx = { m2 = "11.0", out = "ks=H9" }\n', "bad.art.toml"))
  eq(bad, "bad.art.toml: articulation `x`: `ks=H9`: `H9` is not a key (D1, C#1, 26)", "a wrong key is named")
  bad = select(2, maps.parse('format = 1\nsounds = 0.5\n[art]\nx = { m2 = "11.0", out = "ks=C1" }\n', "bad.art.toml"))
  eq(
    bad,
    "bad.art.toml: `sounds = 0.5`: the keys the instrument sounds above its key, -48 to 48 (`sounds = -12`: an octave below)",
    "a sounds that is not a whole number of keys"
  )
end)

test("articulations: a part with no map takes codes and the words libraries use", function()
  load()
  fresh()
  local part = paw.add_part({ name = "Any" })
  local clip = part:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.flush()
  local roll = paw.ui.views:get("pianoroll")
  roll:edit(clip)
  roll:set(60, 0)
  paw.commands.exec("art pizz")
  eq(codes(clip), "60:11.A", "pizz is 11.A")
  eq(art.tag_of(part.id, clip:notes()[1]), "11.A", "shown by its code")
end)

-- The roll -----------------------------------------------------------------------------

test("articulations: the roll labels keyswitch rows, tags notes, shows the band and the pen", function()
  local part, _, roll = strings()
  paw.ui.focus("pianoroll")
  paw.commands.exec("%art stc")
  roll:set(69, 1)
  paw.commands.exec("art pz")
  paw.cmd("art.pen", { "trm" })
  paw.opt.note_zoom = 8
  roll.top = 72
  local s = T.screen(120, 44)
  eq(s:find("art ", 1, true) ~= nil, true, "the band's title:\n" .. s)
  eq(s:find("│stc", 1, true) ~= nil and s:find("│pz", 1, true) ~= nil, true, "the band names the runs:\n" .. s)
  eq(s:find("pen trm", 1, true) ~= nil, true, "the pen")
  eq(s:find("▏stc", 1, true) ~= nil or s:find("stc", 1, true) ~= nil, true, "the notes' tags")
  roll.top = 35
  roll:set(30, 0)
  s = T.screen(120, 44)
  eq(s:find("sus", 1, true) ~= nil and s:find("hrm", 1, true) ~= nil, true, "the keyswitch rows named:\n" .. s)
  eq(roll.row_look(40, part.id).shade, "ArtOutOfRange", "below the range")
  eq(roll.row_look(103, part.id).shade, "ArtUncomfortable", "above the comfortable range")
  eq(roll.row_look(28, part.id).label, "pz", "E1 is pizzicato's keyswitch")
  -- A window is sent the rows named as the terminal draws them.
  api.scene_forget(0)
  api.scene_roles(0, { "note" })
  paw.ui.render_scene("pianoroll", 120, 44, { w = 8, h = 16 })
  local patch = api.json_decode(api.scene_end(0, "articulations"))
  api.scene_forget(0)
  local texts = {}
  for _, n in ipairs(patch.set) do
    if n.t == "run" then texts[#texts + 1] = n.text end
  end
  local said = table.concat(texts, "|")
  eq(said:find("sus", 1, true) ~= nil and said:find("hrm", 1, true) ~= nil, true, "the keyswitch rows: " .. said)
end)

test("articulations: the popover lists the map's articulations and writes the one chosen", function()
  local _, clip = strings()
  paw.ui.focus("pianoroll")
  keys("\\a")
  eq(paw.ui.float ~= nil, true, "a list opened")
  local s = T.screen(120, 40)
  eq(s:find("5 pz   Pizzicato", 1, true) ~= nil, true, "numbered, with tags, names and codes:\n" .. s)
  keys("col<CR>")
  eq(codes(clip), "67:11.C 69:- 71:- 72:-", "col legno written")
  keys("u")
  eq(codes(clip), "67:- 69:- 71:- 72:-", "one undo step")
end)

test("articulations: . after \\a and a choice gives the next note the same articulation", function()
  local _, clip = strings()
  paw.ui.focus("pianoroll")
  T.input("\\acol<CR>")
  T.input("w.")
  eq(codes(clip), "67:11.C 69:11.C 71:- 72:-", "the note stays and gets col legno")
  eq(T.last_message(), "Col legno on 1 note", "the message of the line")
  T.input("u")
  eq(codes(clip), "67:11.C 69:- 71:- 72:-", "one undo step")
end)

test(
  "articulations: the highlight resting on an articulation tries it on the notes, and Escape takes it back",
  function()
    local _, clip = strings()
    paw.ui.focus("pianoroll")
    keys("\\a")
    keys("<Down>")
    T.advance_until(function() return codes(clip) == "67:10.2 69:- 71:- 72:-" end, "legato tried on the note", 2000)
    keys("<Esc>")
    eq(codes(clip), "67:- 69:- 71:- 72:-", "taken back")
    eq(api.trial_active(), false, "no trial left")
  end
)

test("articulations: ia is the run of notes with the articulation under the cursor", function()
  local _, clip, roll = strings({
    { pitch = 67, start = 0, length = 1 },
    { pitch = 69, start = 1, length = 1 },
    { pitch = 71, start = 2, length = 1 },
    { pitch = 72, start = 3, length = 1 },
  })
  paw.ui.focus("pianoroll")
  paw.commands.exec("%art stc")
  roll:set(72, 3)
  paw.commands.exec("art pz")
  roll:set(69, 1)
  keys("dia")
  eq(codes(clip), "72:11.A", "the staccatos went")
end)

-- Diagnostics -------------------------------------------------------------------------

test("articulations: notes out of range and on keyswitch rows are diagnosed, with fixes", function()
  local _, clip = strings({
    { pitch = 43, start = 0, length = 1 },
    { pitch = 26, start = 1, length = 1 },
    { pitch = 72, start = 2, length = 1 },
  })
  local diags = require("articulations.diagnostics")
  local list = diags.of_clip(clip.id)
  local rules = {}
  for i, d in ipairs(list) do
    rules[i] = d.rule
  end
  table.sort(rules)
  eq(table.concat(rules, " "), "keyswitch-row out-of-range", "two things wrong")
  diags.check()
  local found = paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" })
  eq(#found, 2, "published")
  T.keys(":art.check<CR>")
  eq(
    paw.ui.message.text,
    "art.check: 2 things in 1 of 1 part in the quickfix list: ]q goes to the next",
    ":art.check says what it found"
  )
  for _, d in ipairs(found) do
    if d.rule == "out-of-range" then paw.diagnostic.apply(d, d.fixes[1]) end
  end
  eq(clip:notes()[1].pitch, 55, "G2 moved an octave up into the range")
  found = paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" })
  for _, d in ipairs(found) do
    if d.rule == "keyswitch-row" then paw.diagnostic.apply(d, d.fixes[1]) end
  end
  eq(codes(clip), "55:- 72:11.0", "the keyswitch D1 became the staccato of the note after it")
end)

test("articulations: the diagnostics follow u and <C-r>", function()
  local _, clip = strings({ { pitch = 43, start = 0, length = 1 }, { pitch = 72, start = 1, length = 1 } })
  local diags = require("articulations.diagnostics")
  diags.check()
  local function said() return #paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" }) end
  eq(said(), 1, "the G2 under the range is diagnosed")
  local d = paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" })[1]
  paw.diagnostic.apply(d, d.fixes[1])
  api.undo_checkpoint()
  T.advance_until(function() return said() == 0 end, "nothing is wrong after the fix", 5000)
  paw.ui.focus("pianoroll")
  keys("u")
  T.advance_until(function() return said() == 1 end, "the G2 is diagnosed again after u", 5000)
  keys("<C-r>")
  T.advance_until(function() return said() == 0 end, "nothing is wrong again after <C-r>", 5000)
end)

local described = 0

--- The name of a new Lua device whose `describe` answers `answer` (JSON),
--- and whose `silent-notes` tells `silent` of the keys that it names:
--- Lua text such as `{ [57] = { "always", "has no region" } }`, or of a
--- string that it answers. It answers nothing to a method that it does not
--- know. Its method `asks` tells how many times it got `silent-notes`.
local function described_device(answer, silent)
  described = described + 1
  local dir = T.scratch .. "/art-described" .. described
  os.execute("mkdir -p '" .. dir .. "'")
  local name = "describes" .. described
  T.write_file(
    dir .. "/" .. name .. ".lua",
    string.format(
      [[
local dev = require("paw.dsp").device { category = "instrument" }
function dev.process() end
local silent = %s
local asks = 0
function dev.call(method, data)
  if method == "describe" then return %q end
  if method == "asks" then return asks end
  if method ~= "silent-notes" or not silent then return end
  asks = asks + 1
  if type(silent) == "string" then return silent end
  if type(silent) == "function" then return silent() end
  local told, place = {}, 0
  for key in data:gmatch('"key":(%%d+)') do
    local how = silent[tonumber(key)]
    if how then
      told[#told + 1] = ('{"note":%%d,"silent":"%%s","why":"%%s"}'):format(place, how[1], how[2])
    end
    place = place + 1
  end
  return "[" .. table.concat(told, ",") .. "]"
end
return dev
]],
      silent or "nil",
      answer
    )
  )
  paw.luadev.add_dir(dir)
  return "lua:" .. name
end

--- A part with a Lua device whose `describe` answers `answer` (JSON), and
--- that tells `silent` (`described_device`), and a clip of `notes`, with no map.
local function described_part(answer, notes, silent)
  load()
  fresh()
  paw.keymap.feed("<Esc><Esc>")
  local part = paw.add_part({ name = "Tuba" })
  part:add_device(described_device(answer, silent))
  local clip = part:add_clip({ start = 0, length = 4, notes = notes })
  T.settle()
  api.undo_checkpoint()
  return part, clip
end

test("articulations: :art.check reports a part with no map by what its instrument tells", function()
  local rows = {
    {
      answer = '{"name": "Tuba", "range": [40, 70]}',
      notes = { { pitch = 30, start = 0, length = 1 }, { pitch = 50, start = 1, length = 1 } },
      rules = "out-of-range",
      said = "art.check: 1 thing in 1 of 1 part in the quickfix list: ]q goes to the next",
    },
    {
      answer = '{"name": "Tuba", "range": [40, 70]}',
      notes = { { pitch = 50, start = 0, length = 1 } },
      rules = "",
      said = "art.check: nothing to fix in 1 part",
    },
    {
      answer = '{"name": "Tuba", "range": [40, 70], "keyswitches": [{"pitch": 24, "name": "staccato"}]}',
      notes = { { pitch = 24, start = 0, length = 1 }, { pitch = 26, start = 1, length = 1 } },
      rules = "out-of-range",
      said = "art.check: 1 thing in 1 of 1 part in the quickfix list: ]q goes to the next",
    },
    {
      answer = '{"name": "Tuba", "range": [40, 70], "silent": "every region plays at amplitude 0"}',
      notes = { { pitch = 50, start = 0, length = 1 } },
      rules = "silent",
      said = "art.check: 1 thing in 1 of 1 part in the quickfix list: ]q goes to the next",
    },
  }
  for _, row in ipairs(rows) do
    local _, clip = described_part(row.answer, row.notes)
    keys(":art.check<CR>")
    local rules = {}
    for i, d in ipairs(paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" })) do
      rules[i] = d.rule
    end
    eq(table.concat(rules, " "), row.rules, "what :art.check finds for " .. row.answer)
    eq(#paw.qf.current().entries, #rules, "the quickfix list holds what it found")
    eq(paw.ui.messages()[#paw.ui.messages()].text, row.said, "what :art.check says for " .. row.answer)
  end
end)

local SILENT_KEYS = [[{
  [35] = { "sometimes", "has no region in 1 of the 2 turns of its round robin" },
  [54] = { "always", "has no region" },
  [57] = { "always", "has no region" },
  [24] = { "switch", "" },
}]]

test(
  "articulations: :art.check names the keys with no sound and with a gap in the round robin, on a kit too",
  function()
    local notes = {}
    for i, pitch in ipairs({ 24, 35, 57, 60 }) do
      notes[i] = { pitch = pitch, start = i - 1, length = 1 }
    end
    local missing = "A3 has no region: it does not sound"
    local gap = "B1 has no region in 1 of the 2 turns of its round robin: not each of its notes sounds"
    local rows = {
      { "a range", '{"name": "Kit", "range": [20, 70]}', { gap, missing } },
      { "a device that only answers silent-notes", "{}", { gap, missing } },
      {
        "a key out of the range",
        '{"name": "Kit", "range": [30, 50], "keyswitches": [{"pitch": 24, "name": "x"}]}',
        { gap, "A3 is outside what Kit plays (F#1–D3)", "C4 is outside what Kit plays (F#1–D3)" },
      },
    }
    for _, row in ipairs(rows) do
      for _, kind in ipairs({ "midi", "drums" }) do
        local part, clip = described_part(row[2], notes, SILENT_KEYS)
        if kind == "drums" then
          paw.ext.load("extensions/drums")
          part.meta = { drums = { map = "gm" } }
        end
        keys(":art.check<CR>")
        local said = {}
        for i, d in ipairs(paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" })) do
          said[i] = d.message
        end
        table.sort(said)
        table.sort(row[3])
        eq(said, row[3], row[1] .. ", " .. kind)
      end
    end
  end
)

test("articulations: an instrument with a wrong answer to silent-notes tells nothing of its notes", function()
  local rows = {
    { "no answer", "nil" },
    { "an empty answer", '""' },
    { "null", '"null"' },
    { "text that is not JSON", '"what?"' },
    { "an object", [['{"note":0,"silent":"always"}']] },
    { "a list of other things", [['["always"]']] },
    { "a note that was not asked", [['[{"note":99,"silent":"always","why":"has no region"}]']] },
    { "an error", 'function() error("no method") end' },
  }
  for _, row in ipairs(rows) do
    local _, clip = described_part('{"name": "Tuba", "range": [40, 70]}', {
      { pitch = 30, start = 0, length = 1 },
      { pitch = 50, start = 1, length = 1 },
    }, row[2])
    for _ = 1, 2 do
      keys(":art.check<CR>")
      local said = {}
      for i, d in ipairs(paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" })) do
        said[i] = d.rule
      end
      eq(said, { "out-of-range" }, row[1])
    end
  end
end)

test("articulations: a part is asked by the device that a render asks", function()
  local rows = {
    { "one instrument", function() end, 1 },
    { "an effect before it", function(part) part:add_device("gain", {}, { index = 1 }) end, nil },
    { "an effect after it", function(part) part:add_device("gain") end, 1 },
    { "two instruments", function(part) part:add_device("synth") end, nil },
    { "a second instrument that is off", function(part) part:add_device("synth").bypass = true end, 1 },
    {
      "a first instrument that is off",
      function(part)
        part:add_device("synth")
        part:devices()[1].bypass = true
      end,
      2,
    },
    { "a frozen part", function(part) paw.freeze.freeze(part, { wait = true }) end, nil },
  }
  for _, row in ipairs(rows) do
    local part = described_part("{}", { { pitch = 57, start = 0, length = 1 } }, SILENT_KEYS)
    row[2](part)
    T.settle()
    eq(api.part_instrument(part.id), row[3] and part:devices()[row[3]].id, row[1])
  end
end)

--- How many times the device of `part` got `silent-notes`.
local function asks_of(part) return tonumber(api.device_call(part:devices()[1].id, "asks")) end

test("articulations: an edit asks the instrument one time, and only for a kind of note that is new", function()
  local notes = {}
  for i = 1, 200 do
    notes[i] = { pitch = 50 + i % 12, start = i / 64, length = 1 / 64 }
  end
  local part, clip = described_part("{}", notes, SILENT_KEYS)
  keys(":art.check<CR>")
  local rows = { { "a key that the part has", 55, 0 }, { "a new key", 70, 1 }, { "the same key again", 70, 0 } }
  for i, row in ipairs(rows) do
    local before = asks_of(part)
    clip:add_note({ pitch = row[2], start = 3 + i / 8, length = 1 / 8 })
    T.settle()
    T.advance(500)
    eq(asks_of(part) - before, row[3], row[1])
  end
end)

--- The first beat of what `:art.check` puts in the quickfix list.
local function listed_beats()
  keys(":art.check<CR>")
  local beats = {}
  for i, entry in ipairs(paw.qf.current().entries) do
    beats[i] = entry.location.selector.time[1]
  end
  return beats
end

test("articulations: :art.check follows a faulty note that moves to another bar", function()
  local _, clip = described_part('{"name": "Tuba", "range": [40, 70]}', { { pitch = 30, start = 4, length = 1 } })
  clip.length = 16
  eq(listed_beats(), { 4 }, "in bar 2")
  paw.ui.show("pianoroll")
  paw.ui.focus("pianoroll")
  local roll = paw.ui.views:get("pianoroll")
  roll:edit(clip)
  roll:set(30, 4)
  paw.opt.note_grid = 0.25
  keys("i" .. (">"):rep(16) .. "<Esc>")
  eq(clip:notes()[1].start, 8, "the keys moved the note to bar 3")
  eq(listed_beats(), { 8 }, "in bar 3")
end)

test("articulations: the fix of :art.check is for the note that is there now", function()
  local _, clip = described_part('{"name": "Tuba", "range": [40, 70]}', {
    { pitch = 30, start = 1, length = 1 },
    { pitch = 50, start = 2, length = 1 },
  })
  eq(listed_beats(), { 1 })
  clip:set_notes({ clip:notes()[2] })
  clip:add_note({ pitch = 30, start = 1, length = 1 })
  eq(listed_beats(), { 1 })
  local found = paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" })[1]
  paw.diagnostic.apply(found, found.fixes[1])
  eq(clip:notes()[1].pitch, 42, "the fix moves the new note into the range")
end)

test("articulations: an instrument in Lua is asked about a new note when the song stops", function()
  local part, clip = described_part("{}", { { pitch = 60, start = 0, length = 1 } }, SILENT_KEYS)
  keys(":art.check<CR>")
  local function said() return #paw.diagnostic.get({ clip = clip.id }, { namespace = "articulations" }) end
  keys("<Space><Space>")
  eq(paw.transport.playing, true)
  local before = asks_of(part)
  clip:add_note({ pitch = 57, start = 1, length = 1, velocity = 71 })
  T.settle()
  T.advance(500)
  keys(":art.check<CR>")
  eq({ asks_of(part) - before, said() }, { 0, 0 }, "while the song plays")
  eq(
    paw.ui.messages()[#paw.ui.messages()].text,
    "art.check: nothing to fix in 1 part; stop the song to ask the instruments in Lua for their silent keys too"
  )
  keys("<Space><Space>")
  T.settle()
  T.advance(500)
  eq({ asks_of(part) - before, said() }, { 1, 1 }, "after it stops")
end)

test("articulations: a project that opens says how many notes its instrument has no sound for", function()
  local part = described_part('{"name": "Kit", "range": [20, 70]}', {
    { pitch = 57, start = 0, length = 1 },
    { pitch = 10, start = 1, length = 1 },
    { pitch = 35, start = 2, length = 1 },
  }, SILENT_KEYS)
  local dir = T.scratch .. "/silent-keys"
  paw.project.save(dir)
  local before = #paw.ui.messages()
  paw.project.load(dir)
  T.settle()
  T.advance(500)
  local said = {}
  for i = before + 1, #paw.ui.messages() do
    said[#said + 1] = paw.ui.messages()[i].text:match("^.*:art%.check lists.*$")
  end
  eq(said, { part:get().name .. ": 2 notes do not sound on Kit: :art.check lists them" })
end)

test("articulations: K on a note tells that its instrument has no sound for it", function()
  local _, clip = described_part("{}", {
    { pitch = 57, start = 0, length = 1 },
    { pitch = 35, start = 1, length = 1 },
    { pitch = 60, start = 2, length = 1 },
  }, SILENT_KEYS)
  paw.ui.show("pianoroll")
  paw.ui.focus("pianoroll")
  local roll = paw.ui.views:get("pianoroll")
  roll:edit(clip)
  local rows = {
    { 57, 0, "none: A3 has no region" },
    { 35, 1, "not each time: B1 has no region in 1 of the 2 turns of its round robin" },
    { 60, 2, nil },
  }
  for _, row in ipairs(rows) do
    roll:set(row[1], row[2])
    keys("K")
    eq(T.hover_text():match("  sound  +([^\n]*)"), row[3], paw.music.name(row[1]))
    keys("<Esc>")
  end
end)

test("articulations: K on a hit of the drum grid tells that the kit has no sound for its key", function()
  paw.ext.load("extensions/drums")
  local part, clip = described_part("{}", {
    { pitch = 57, start = 0, length = 0.25 },
    { pitch = 49, start = 1, length = 0.25 },
  }, SILENT_KEYS)
  part.meta = { drums = { map = "gm" } }
  local grid = paw.ui.views:get("drums")
  grid:edit(clip)
  for _, row in ipairs({ { 57, 0, "none: A3 has no region" }, { 49, 1, nil } }) do
    for place, piece in ipairs(grid:rows()) do
      if piece.note == row[1] then grid:set(place, row[2]) end
    end
    keys("K")
    local text = T.hover_text()
    eq(text:find("Hit  ", 1, true) ~= nil, true, text)
    eq(text:match("  sound  +([^\n]*)"), row[3], paw.music.name(row[1]))
    keys("<Esc>")
  end
end)

test("articulations: step input on an empty clip starts in the middle of what the instrument plays", function()
  local rows = {
    { view = "roll", answer = '{"name": "Flute", "range": [72, 96]}', keys = "I=4c<Esc>", want = 84 },
    { view = "notation", answer = '{"name": "Flute", "range": [72, 96]}', keys = "i=4c<Esc>", want = 84 },
    { view = "roll", answer = '{"name": "Unknown"}', keys = "I=4c<Esc>", want = 60, part = "Lead" },
    {
      view = "roll",
      answer = '{"name": "Kit", "range": [48, 60]}',
      keys = "I=4c<Esc>",
      want = 60,
      start = 55,
      silent = SILENT_KEYS,
    },
    {
      view = "notation",
      answer = '{"name": "Kit", "range": [48, 60]}',
      keys = "i=4c<Esc>",
      want = 60,
      silent = SILENT_KEYS,
    },
  }
  for _, row in ipairs(rows) do
    local part, clip = described_part(row.answer, {}, row.silent)
    if row.part then part.name = row.part end
    if row.view == "roll" then
      local roll = paw.ui.views:get("pianoroll")
      paw.ui.show("pianoroll")
      paw.ui.focus("pianoroll")
      roll:edit(clip)
      eq(roll.pitch, row.start or row.want, "the roll opens on the row for " .. row.answer)
      keys("I")
      eq(paw.roll_draw.label():match("^STEP at (%S+)"), paw.music.name(row.start or row.want), "the title says where")
      keys("<Esc>")
      keys(row.keys)
    else
      T.extension("notation"):edit(clip)
      keys(row.keys)
    end
    eq(clip:notes()[1].pitch, row.want, row.view .. " writes near there for " .. row.answer)
  end
end)

test("articulations: :art.generate on an instrument of one articulation says once that it needs no map", function()
  described_part('{"name": "Glock", "range": [60, 96], "articulations": [], "keyswitches": []}', {})
  T.expect_error("needs no map")
  local before = #paw.ui.messages()
  keys(":art.generate<CR>")
  local said = {}
  for i = before + 1, #paw.ui.messages() do
    said[#said + 1] = paw.ui.messages()[i].text
  end
  eq(
    table.concat(said, "\n"),
    "Glock has one articulation and no keyswitches, so it needs no map: `:art.check` checks its range without one",
    "one message"
  )
end)

test("articulations: without the sampler, paw knows each event that the extension listens to", function()
  load()
  eq(paw.ext.loaded.sampler, nil, "the sampler is not loaded")
  eq(paw.events.undeclared(), {}, "no event without a declaration")
end)

test("articulations: \\a offers the articulations of the instrument that the sampler has now", function()
  local rows = {
    {
      what = "another instrument with articulations",
      now = '{"name": "Tuba B", "format": "sfz", "articulations": [{"name": "Flutter"}, {"name": "Pizz"}, {"name": "Marcato"}]}',
      map = "Tuba B: Flutter, Pizz, Marcato",
    },
    {
      what = "an instrument of one articulation",
      now = '{"name": "Glock", "format": "sfz", "articulations": []}',
      map = "none",
    },
    {
      what = "another instrument, and the user chose the map",
      now = '{"name": "Tuba B", "format": "sfz", "articulations": [{"name": "Flutter"}, {"name": "Pizz"}]}',
      chosen = "violin-section",
    },
  }
  local first = '{"name": "Tuba A", "format": "sfz", "articulations": [{"name": "Sustain"}, {"name": "Staccato"}]}'
  local function map_text(part)
    local map = art.map_of(part.id)
    if not map then return "none" end
    local names = {}
    for i, a in ipairs(map.arts) do
      names[i] = a.name
    end
    return map.name .. ": " .. table.concat(names, ", ")
  end
  for i, row in ipairs(rows) do
    local part = described_part(first, {})
    keys(row.chosen and ":art.map " .. row.chosen .. "<CR>" or ":art.generate<CR>")
    T.settle()
    local before = map_text(part)
    paw.command("test.load" .. i, function()
      part:devices()[1]:remove()
      part:add_device(described_device(row.now))
      paw.emit(art.sampler_loaded, { device = part:devices()[1].id, path = "/lib/new.sfz" })
    end, { desc = "Load another instrument" })
    T.after(function() paw.commands.specs:remove("test.load" .. i) end)
    keys(":test.load" .. i .. "<CR>")
    T.settle()
    eq(map_text(part), row.map or before, row.what)
    keys("u")
    T.settle()
    eq(map_text(part), before, "one u takes the instrument and its map back: " .. row.what)
  end
end)

test("articulations: a map that names a plugin flags the notes that the plugin does not sound", function()
  load()
  local dir = api.env().config_dir .. "/articulations"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(
    dir .. "/test-bass.art.toml",
    table.concat({
      "format = 1",
      'name = "Test Bass"',
      'match = ["plugin:Test Bass"]',
      'range = "E2-G4"',
      'keyswitches = "C1-B1"',
      "[art]",
      'finger = { m2 = "10.0", out = "ks=C1" }',
      "",
    }, "\n")
  )
  T.after(function()
    os.remove(dir .. "/test-bass.art.toml")
    require("articulations.maps").forget()
  end)
  require("articulations.maps").forget()
  local diags = require("articulations.diagnostics")
  eq(diags.instrument_of({ name = "Other", plugin = { format = "clap", name = "Other" } }), nil, "another plugin")
  local bass = diags.instrument_of({ name = "Test Bass", plugin = { format = "clap", name = "Test Bass" } })
  local said = {}
  for i, d in ipairs(diags.of_instrument({ { pitch = 24 }, { pitch = 26 }, { pitch = 38 }, { pitch = 45 } }, bass)) do
    said[i] = d.notes[1] .. " " .. d.rule
  end
  eq(table.concat(said, ", "), "2 keyswitch-row, 3 out-of-range", "the keyswitch C1 and the E2 pass")
end)

test("articulations: a project that opens with notes outside its instrument's range says so once", function()
  local part = strings({
    { pitch = 43, start = 0, length = 1 },
    { pitch = 40, start = 1, length = 1 },
    { pitch = 72, start = 2, length = 1 },
  })
  local path = T.scratch .. "/outside"
  api.project_save(path)
  paw.project.new()
  local before = #paw.ui.messages()
  api.project_load(path)
  T.advance(500)
  local said = {}
  for i = before + 1, #paw.ui.messages() do
    local m = paw.ui.messages()[i]
    if m.text:find("outside what", 1, true) then said[#said + 1] = m.text end
  end
  eq(
    table.concat(said, "\n"),
    part:get().name .. ": 2 notes are outside what Violin section plays: :art.check lists them",
    "one warning"
  )
end)

-- Making maps ---------------------------------------------------------------------------

test("articulations: :query and :select find notes by their attribute's tag, name and code", function()
  local _, clip = strings()
  paw.ui.focus("pianoroll")
  ex("%art pizz")
  ex("art stc")
  local function count(q) return #paw.query(q) end
  eq(
    count("note[art=pz]") .. " " .. count("note[art=pizzicato]") .. " " .. count("note[art=11.A]"),
    "3 3 3",
    "pizzicato by tag, name and code"
  )
  eq(count("note[art=stc]") .. " " .. count("note[art=staccato]"), "1 1", "the staccato, by tag and by its first word")
  eq(#clip:notes(), 4, "nothing else changed")
end)

test("articulations: :art.import writes a map per bank, and :art.map binds one by name", function()
  load()
  fresh()
  local part = paw.add_part({ name = "Strings" })
  paw.cursor.set_part(part)
  paw.commands.exec("art.import extensions/articulations/fixtures/reaticulate/factory.reabank")
  local found = art.maps.find("spitfire-chamber-strings/basic-articulations")
  eq(found and found.name, "Basic Articulations", "found by its id")
  paw.commands.exec("art.map spitfire-chamber-strings/basic-articulations")
  eq(art.info(part.id).map, "reaticulate/spitfire-chamber-strings/basic-articulations", "bound by the end of its id")
  eq(art.attr_map(part.id).arts["11.A"].out, "cc32=56", "pizz by UACC")
end)

-- Notation ------------------------------------------------------------------------------

test("articulations: without the notation extension it works, and the score has no marks to draw", function()
  if paw.ext.loaded.notation then paw.ext.unload("notation", { force = true }) end
  local part, clip = strings()
  eq(paw.ext.loaded.articulations.ok, true, "loaded without notation")
  eq(paw.query.marks:get("notation"), nil, "no marks of a score")
  local map = art.map_of(part.id)
  art.set({ { clip = clip.id, place = 1 } }, { attr = map.by_id.staccato.attr })
  api.undo_checkpoint()
  local marks = paw.query.marks:get("articulations")(clip:notes()[1], clip:get())
  eq(marks.art[1], "staccato", "its note mark is the staccato of the map")
  eq(#paw.query("note[art=staccato]"), 1, "which a query finds")
end)

test(
  "articulations: the score shows the articulations as marks and technique text, and marks written in it set them",
  function()
    local part, clip = strings()
    if not paw.ext.loaded.notation then paw.ext.load("extensions/notation") end
    local map = art.map_of(part.id)
    art.set({ { clip = clip.id, place = 1 } }, { attr = map.by_id.staccato.attr })
    art.set({ { clip = clip.id, place = 3 }, { clip = clip.id, place = 4 } }, { attr = map.by_id.pizzicato.attr })
    api.undo_checkpoint()
    local view = require("notation")
    view:edit(clip)
    paw.ui.focus("notation")
    view.cache = nil
    local m = view:layout().measures[1]
    eq(m.staves[1][1].art and m.staves[1][1].art.staccato, true, "a staccato's dot")
    local texts = {}
    for _, mk in ipairs(m.marks) do
      if mk.kind == "technique" then texts[#texts + 1] = mk.value .. "@" .. mk.at end
    end
    eq(table.concat(texts, " "), "pizz.@2", "pizz. where the run starts")
    view:set(nil, 1)
    keys("g'")
    eq(codes(clip), "67:11.0 69:11.0 71:11.A 72:11.A", "a staccato written on the second note makes it staccato")
    keys("g'")
    eq(codes(clip), "67:11.0 69:- 71:11.A 72:11.A", "and taken away, not")
    view:set(nil, 2)
    paw.cmd("notation.tech", { "arco" })
    api.undo_checkpoint()
    eq(codes(clip), "67:11.0 69:- 71:- 72:-", "arco: the default from there")
    paw.ui.hide("notation")
  end
)

-- Delays and linked controllers ------------------------------------------------------------

-- An instrument that starts each articulation's sound late: 20 ms for each
-- key above C1 its last keyswitch was (C1 0, C#1 20, D1 40).
local LATE = [[
local dsp = require("paw.dsp")
local dev = dsp.device { name = "Late", category = "instrument", params = {} }
local sr, art, wait, on, phase = 48000, 0, nil, false, 0
function dev.init(rate) sr = rate end
function dev.process(b)
  for k = 0, b.nevents - 1 do
    local e = b.events[k]
    if e.type == dsp.NOTE_ON and e.key < 36 then
      art = e.key - 24
    elseif e.type == dsp.NOTE_ON then
      wait, on = e.frame + math.floor(art * 20 * sr / 1000), false
    elseif e.type == dsp.NOTE_OFF and e.key >= 36 then
      wait, on = nil, false
    end
  end
  for i = 0, b.frames - 1 do
    if wait and i >= wait then on, wait = true, nil end
    if on then
      phase = phase + 2 * math.pi * 220 / sr
      local v = 0.5 * math.sin(phase)
      b.left[i] = b.left[i] + v
      b.right[i] = b.right[i] + v
    end
  end
  if wait then wait = wait - b.frames end
end
return dev
]]

test(
  "articulations: :art.measure renders each articulation, finds how late it sounds, and :art.measure! writes the delays",
  function()
    load()
    fresh()
    local dir = T.scratch .. "/art-late"
    os.execute("mkdir -p '" .. dir .. "/devices'")
    T.write_file(dir .. "/devices/late.lua", LATE)
    paw.luadev.add_dir(dir .. "/devices")
    local file = dir .. "/late.art.toml"
    T.write_file(
      file,
      table.concat({
        "format = 1",
        'name = "Late"',
        'range = "C4-C5"',
        "",
        "[art]",
        'sustain = { m2 = "10.0", out = "ks=C1" }  # long',
        'staccato = { m2 = "11.0", out = "ks=C#1" }',
        'pizzicato = { m2 = "11.A", out = "ks=D1", delay = "-5ms" }',
        "",
      }, "\n")
    )
    local part = paw.add_part({ name = "Late" })
    part:add_device("lua:late")
    paw.flush()
    art.maps.forget()
    art.bind(part.id, file)
    api.undo_checkpoint()
    paw.cursor.set_part(part)
    local measure = require("articulations.measure")
    local results = measure.measure(part.id)
    -- To the millisecond block the onset falls in: one either way.
    for i, want in ipairs({ 0, 20, 40 }) do
      T.near(results[i].onset or -100, want, 1, results[i].art.id .. "'s onset in ms")
    end
    eq(#api.clip_list(part.id), 0, "the rendering left nothing behind")
    paw.commands.exec("art.measure")
    paw.ui.close()
    paw.commands.exec("art.measure!")
    local text = T.read_file(file)
    local sent = art.attr_map(part.id).arts
    T.near(sent["11.0"].delay, -20, 1, "staccato's delay sent")
    local function written(code) return 'delay = "' .. art.maps.delay_text(sent[code].delay) .. '" }' end
    eq(text:find('staccato = { m2 = "11.0", out = "ks=C#1", ' .. written("11.0"), 1, true) ~= nil, true, text)
    eq(
      text:find('pizzicato = { m2 = "11.A", out = "ks=D1", ' .. written("11.A"), 1, true) ~= nil,
      true,
      "a delay replaced:\n" .. text
    )
    eq(text:find(written("10.0") .. "  # long", 1, true) ~= nil, true, "a comment kept:\n" .. text)
  end
)

test("articulations: linked controllers are one lane, written through their curves into every controller", function()
  local part, clip = strings()
  local linked = require("articulations.linked")
  local entry = linked.entry(part.id)
  eq(entry.id .. " " .. table.concat(entry.cc, ","), "dynamics 1,11", "from the map")
  local t = assert(paw.curves.target(linked.uri(clip.id, entry)))
  eq(t.name(), "Dynamics (CC1 CC11) · line", "one lane")
  eq(t.flat(), 0.7, "standing at the instrument's default")
  t.write({ { beat = 2, value = 0.5 }, { beat = 4, value = 1 } })
  api.undo_checkpoint()
  local moves = {}
  for _, c in ipairs(clip:controls()) do
    moves[#moves + 1] = string.format("%g:cc%d=%d", c.start, c.number, math.floor(c.value * 127 + 0.5))
  end
  eq(
    table.concat(moves, " "),
    "0:cc1=89 0:cc11=104 2:cc1=64 2:cc11=89 4:cc1=127 4:cc11=127",
    "both controllers, from the default at the start"
  )
  local back = {}
  for i, q in ipairs(t.points()) do
    back[i] = string.format("%g=%.2f", q.beat, q.value)
  end
  eq(table.concat(back, " "), "0=0.70 2=0.50 4=1.00", "read back as one")
  paw.ui.focus("pianoroll")
  keys("u")
  eq(#clip:controls(), 0, "one undo step")
  keys("\\c")
  eq(paw.ui.focused, "curve", "\\c opens it in the curve view")
  paw.ui.hide("curve")
end)

--- The text inside the box of the page on the screen, its lines joined: a
--- long line of the page wraps.
local function page_text()
  local out = {}
  for inner in T.screen(200, 60):gmatch("│ ([^│\n]*)│") do
    out[#out + 1] = inner:gsub("%s+$", "")
  end
  return table.concat(out, " ")
end

--- Run `fn(bind)` on the string part with room for a user's own `violin-section`
--- map, which hides the bundled one. `bind(middle_c)` writes the map, binds it
--- and sets pizzicato, and gives what `:art.map` said and what `K` says.
local function with_own_map(fn)
  local _, _, roll = strings()
  paw.ui.focus("pianoroll")
  local config = api.env().config_dir .. "/articulations"
  local mine = config .. "/violin-section.art.toml"
  os.execute("mkdir -p '" .. config .. "'")
  T.after(function()
    os.remove(mine)
    art.maps.forget()
  end)
  local function said()
    local text = {}
    for i, l in ipairs(roll:describe()) do
      text[i] = type(l) == "table" and l.text or l
    end
    return table.concat(text, "\n")
  end
  fn(function(middle_c)
    T.write_file(
      mine,
      'format = 1\nmiddle_c = "'
        .. middle_c
        .. '"\n[art]\nsustain = { m2 = "10.0", out = "ks=C0" }\npizzicato = { m2 = "11.A", out = "ks=E0" }\n'
    )
    art.maps.forget()
    keys(":art.map violin-section<CR>")
    local told = paw.ui.message.text
    keys(":art pizzicato<CR>")
    return told, said()
  end, said)
end

test("articulations: K gives the key number of the keyswitch that the part sends", function()
  with_own_map(function(bind)
    local rows = {
      { middle_c = "C3", sent = "sent as ks=E1 (ks=E0 in the map), key 28" },
      { middle_c = "C4", sent = "sent as ks=E0, key 16" },
    }
    for _, row in ipairs(rows) do
      local _, text = bind(row.middle_c)
      eq(text:find(row.sent, 1, true) ~= nil, true, row.middle_c .. ": " .. text)
    end
  end)
end)

test("articulations: K gives no key number when the part sends none", function()
  with_own_map(function(bind, said)
    bind("C4")
    api.part_set(paw.cursor.part_id(), "attr_map", nil)
    eq(said():find("key 16", 1, true), nil, said())
    eq(said():find("sent as ks=E0", 1, true) ~= nil, true, said())
  end)
end)

test("articulations: :art.map and :art.maps tell which map the part uses and where it is from", function()
  with_own_map(function()
    local mine = api.env().config_dir .. "/articulations/my-violins.art.toml"
    T.write_file(mine, 'format = 1\n[art]\nsustain = { m2 = "10.0", out = "ks=C0" }\n')
    T.after(function() os.remove(mine) end)
    art.maps.forget()
    local rows = {
      { "my-violins", "my-violins.art.toml", "(your folder)" },
      { "examples/violin-section", "violin-section.art.toml", "(bundled)" },
    }
    for _, row in ipairs(rows) do
      keys(":art.map " .. row[1] .. "<CR>")
      local told = paw.ui.message.text
      eq(told:find(row[3], 1, true) ~= nil, true, told)
      keys(":art.maps<CR>")
      local page = page_text()
      eq(page:find("> the part uses a map " .. row[3], 1, true) ~= nil, true, page)
      eq(page:find(row[2], 1, true) ~= nil, true, page)
      if row[1] == "my-violins" then eq(page:find("> " .. row[1], 1, true) ~= nil, true, page) end
      keys("<Esc>")
    end
  end)
end)

test("articulations: a user map that hides a bundled one is named where the map is looked at", function()
  with_own_map(function(bind)
    local told, text = bind("C4")
    local hides = "violin-section.art.toml hides the bundled "
    eq(told:find(hides, 1, true) ~= nil, true, ":art.map says it: " .. told)
    eq(text:find(hides, 1, true) ~= nil, true, "K says it: " .. text)
    keys(":checkhealth articulations<CR>")
    local screen = T.screen(200, 40)
    eq(screen:find("hides the bundled", 1, true) ~= nil, true, "the health check says it:\n" .. screen)
    keys("<Esc>")
    paw.ui.focus("pianoroll")
    keys(":art.maps<CR>")
    local page = page_text()
    eq(page:find("hides the bundled", 1, true) ~= nil, true, ":art.maps says it: " .. page)
  end)
end)

test("articulations: K on a note says its articulation and how it is sent", function()
  local _, _, roll = strings()
  paw.ui.focus("pianoroll")
  paw.commands.exec("art pz")
  local lines = roll:describe()
  local text = {}
  for i, l in ipairs(lines) do
    text[i] = type(l) == "table" and l.text or l
  end
  eq(
    table.concat(text, "\n"):find("articulation  Pizzicato (11.A), sent as ks=E1", 1, true) ~= nil,
    true,
    table.concat(text, "\n")
  )
  roll:set(69, 1)
  text = {}
  for i, l in ipairs(roll:describe()) do
    text[i] = type(l) == "table" and l.text or l
  end
  eq(
    table.concat(text, "\n"):find("none: the part's default plays, Sustain", 1, true) ~= nil,
    true,
    table.concat(text, "\n")
  )
end)

test("articulations: K on a note with an articulation says it once, in the map's words or the attribute's", function()
  local part, clip, roll = strings()
  local map = art.map_of(part.id)
  art.set({ { clip = clip.id, place = 1 } }, { attr = map.by_id.staccato.attr })
  api.undo_checkpoint()
  roll:set(67, 0)
  local function said()
    local out = {}
    for _, line in ipairs(roll:describe()) do
      local text = type(line) == "table" and line.text or line
      if text:find("articulation", 1, true) then out[#out + 1] = text end
    end
    return out
  end
  local lines = said()
  eq(#lines, 1, "one line about it with a map: " .. table.concat(lines, " | "))
  eq(lines[1]:find(map.by_id.staccato.name, 1, true) ~= nil, true, "the map's name for it")
  art.unbind(part.id)
  api.undo_checkpoint()
  lines = said()
  eq(#lines, 1, "and one without: " .. table.concat(lines, " | "))
end)

test("articulations: delays go from the map into the downgrade map, and K says them", function()
  local part, _, roll = strings()
  local am = art.attr_map(part.id)
  eq(
    table.concat({ am.delay, am.arts["10.2"].delay, am.arts["11.0"].delay }, " "),
    "-30 -80 -30",
    "the instrument's, legato's own, the instrument's again"
  )
  paw.ui.focus("pianoroll")
  paw.commands.exec("art leg")
  local text = {}
  for i, l in ipairs(roll:describe()) do
    text[i] = type(l) == "table" and l.text or l
  end
  eq(table.concat(text, "\n"):find("delay         -80ms", 1, true) ~= nil, true, table.concat(text, "\n"))
end)

-- Plugin instruments ------------------------------------------------------------------------

test("articulations: an SFZ's keyswitches make a map, through #define and #include", function()
  local gen = (load() and require("articulations.gen"))
  local spec, stats = gen.sfz("extensions/articulations/fixtures/sfz/violins.sfz")
  assert(spec, stats)
  local out = {}
  for i, a in ipairs(spec.arts) do
    out[i] = a.name .. "=" .. a.m2 .. "/" .. a.out .. "/" .. a.range
  end
  eq(
    table.concat(out, " "),
    "Sustain=10.0/ks=C1/G3-E7 Staccato=11.0/ks=C#1/G3-E7 Pizz=11.A/ks=D1/G3-C7 Tremolo=12.0/ks=D#1/G3-C7 Trill m2=13.0/ks=E1/G3-A6 Col legno=11.C/ks=F1/G3-C7",
    "the articulations"
  )
  eq(spec.keyswitches .. " " .. spec.default .. " " .. stats.coded, "C1-F1 sustain 6", "rows, default, coded")
  local map = assert(art.maps.parse(gen.text(spec), "violins.art.toml"))
  -- What the library does not say, from the profile.
  local filled = {}
  for _, a in ipairs(map.arts) do
    filled[#filled + 1] = a.tag .. "/" .. tostring(a.class) .. "/" .. tostring(a.mark or a.text)
  end
  eq(
    table.concat(filled, " "),
    "nor/long/nil stc/short/staccato pz/short-light/pizz. trm/long-dark/trem. trm2/long-dark/nil clb/short/col legno",
    "tags as the README writes them, classes, marks and texts"
  )
  eq(
    #map.linked .. " " .. map.linked[1].id .. " " .. table.concat(map.linked[1].cc, ","),
    "1 dynamics 1,11",
    "dynamics linked on CC1 and CC11"
  )
end)

test("articulations: a Decent Sampler preset's keyswitch bindings make a map", function()
  local gen = (load() and require("articulations.gen"))
  local spec = assert(gen.ds("extensions/articulations/fixtures/ds/cello.dspreset"))
  local out = {}
  for i, a in ipairs(spec.arts) do
    out[i] = a.name .. "=" .. a.m2 .. "/" .. a.out
  end
  eq(table.concat(out, " "), "Sustain=10.0/ks=C1 Spiccato=11.5/ks=C#1 Harmonics=14.0/ks=D1", "the articulations")
  eq(spec.range .. " " .. spec.keyswitches, "C3-C7 C1-D1", "the range and the rows")
end)

test("articulations: a folder of samples named by articulation makes a map played by the attribute", function()
  local gen = (load() and require("articulations.gen"))
  local dir = T.scratch .. "/vsco/Violin"
  for _, f in ipairs({
    "Spiccato/Vln_Spic_A4_v1_rr1.wav",
    "Spiccato/Vln_Spic_C5_v1_rr1.wav",
    "Sustain/Vln_sus_G3_v1.wav",
    "Sustain/Vln_sus_E7_v1.wav",
    "Pizzicato/Vln_pizz_D4_v1.wav",
    "Notes/readme.txt",
  }) do
    os.execute("mkdir -p '" .. (dir .. "/" .. f):match("^(.*)/") .. "'")
    T.write_file(dir .. "/" .. f, "")
  end
  local spec = assert(gen.folder(dir))
  local out = {}
  for i, a in ipairs(spec.arts) do
    out[i] = a.name .. "=" .. a.m2 .. "/" .. a.out .. "/" .. tostring(a.range)
  end
  eq(
    table.concat(out, " "),
    "Pizzicato=11.A/attr/D4-D4 Spiccato=11.5/attr/A4-C5 Sustain=10.0/attr/G3-E7",
    "the folders that hold samples"
  )
  eq(spec.default, "sustain", "sustain by default")
end)

test(
  "articulations: every bank of Reaticulate's factory file reads, nine in ten articulations get a code, and a map goes back to a bank",
  function()
    local gen = (load() and require("articulations.gen"))
    local text = T.read_file("extensions/articulations/fixtures/reaticulate/factory.reabank")
    local specs, stats = gen.reabank(text)
    eq(stats.banks .. " " .. stats.articulations, "218 1426", "banks and articulations")
    -- 1283 of 1426: 89.97 %, as the design's experiment measured.
    eq(stats.coded >= 0.899 * stats.articulations, true, "coded: " .. stats.coded)
    local bad = {}
    for _, spec in ipairs(specs) do
      local map, err = art.maps.parse(gen.text(spec), spec.file .. ".art.toml")
      if not map then bad[#bad + 1] = err end
    end
    eq(table.concat(bad, "\n"), "", "every map reads")
    local first = assert(art.maps.parse(gen.text(specs[1]), "x.art.toml"))
    eq(
      first.by_id.pizz.out .. " " .. first.by_id.pizz.code .. " " .. first.by_id["trill-m2-2"].code,
      "cc32=56 11.A 13.2",
      "Spitfire's UACC, and the major trill by its icon"
    )
    local back = gen.reabank(gen.to_reabank(first))[1]
    local names = {}
    for i, a in ipairs(back.arts) do
      names[i] = a.program .. " " .. a.name .. " " .. a.out
    end
    eq(
      table.concat(names, ", "):sub(1, 60),
      "20 legato cc32=20, 1 long cc32=1, 42 spiccato cc32=42, 40 st",
      "exported and read back"
    )
  end
)

test("articulations: a sampler's describe makes a map", function()
  local gen = (load() and require("articulations.gen"))
  local spec = assert(gen.describe({
    name = "Cello KS",
    format = "sfz",
    range = { lo = 36, hi = 84 },
    keyswitches = { { pitch = 24, name = "Sustain" }, { pitch = 25, name = "Pizz" } },
    articulations = { { name = "Sustain" }, { name = "Pizz", m2 = "11.A" }, { name = "Air" } },
  }))
  local out = {}
  for i, a in ipairs(spec.arts) do
    out[i] = a.name .. "=" .. a.m2 .. "/" .. a.out
  end
  eq(table.concat(out, " "), "Sustain=10.0/ks=C1 attr Pizz=11.A/ks=C#1 attr Air=1A.0/attr", "named, coded, keyswitched")
  eq(spec.range .. " " .. spec.keyswitches, "C2-C6 C1-C#1", "range and rows")
end)

test("articulations: every map shipped with paw reads, and the core takes what it sends", function()
  load()
  fresh()
  local part = paw.add_part({ name = "Any" })
  paw.flush()
  local n = 0
  for _, f in ipairs(art.maps.list()) do
    if f.file:find("extensions/articulations/articulations/", 1, true) then
      local map, err = art.maps.load(f.file, f.id)
      eq(err, nil, f.id .. " reads")
      local ok, why = pcall(api.part_set, part.id, "attr_map", art.compile(map))
      eq(ok, true, f.id .. ": the core takes its downgrade map: " .. tostring(why))
      n = n + 1
    end
  end
  eq(n >= 6, true, "the maps found: " .. n)
end)

test(
  "articulations: a plugin's map binds itself, names keys as its vendor does, and :art.shift moves its keyswitches",
  function()
    local part, clip, roll = strings()
    art.unbind(part.id)
    api.undo_checkpoint()
    local commands = require("articulations.commands")
    -- What device_get says of MODO BASS 2 through yabridge.
    local modo = {
      name = "MODO BASS 2",
      plugin = { format = "vst3", id = "ABCDEF0123", name = "MODO BASS 2", vendor = "IK Multimedia" },
    }
    eq(art.maps.plugin_matches("clap:MODO BASS 2", modo), false, "another format does not match")
    commands.auto_map(part.id, modo)
    eq(commands.auto_map(part.id, modo), nil, "a part with a map keeps it")
    paw.ui.focus("pianoroll")
    keys("u")
    eq(art.info(part.id), nil, "the binding is its own undo step")
    keys(":art.map sine-cc<CR>")
    eq(art.attr_map(part.id).arts["11.A"].out, "cc58=71", "a range of values sends its middle")

    -- A vendor whose middle C is C3: its C0 is paw's C1.
    local file = T.scratch .. "/c3.art.toml"
    T.write_file(
      file,
      'format = 1\nmiddle_c = "C3"\nrange = "C3-C6"\n[art]\nsustain = { m2 = "10.0", out = "ks=C0" }\npizzicato = { m2 = "11.A", out = "ks=D0:127" }\n'
    )
    art.maps.forget()
    keys(":art.map " .. file .. "<CR>")
    eq(art.attr_map(part.id).arts["11.A"].out, "ks=D1:127", "sent in paw's names")
    eq(table.concat(art.map_of(part.id).range, "-"), "60-96", "its range read the same way")
    roll:set(67, 0)
    keys(":art pizzicato<CR>")
    keys(":art.shift -2<CR>")
    eq(art.attr_map(part.id).arts["11.A"].out, "ks=C1:127", "shifted two keys down")
    local text = {}
    for i, l in ipairs(roll:describe()) do
      text[i] = type(l) == "table" and l.text or l
    end
    eq(
      table.concat(text, "\n"):find("sent as ks=C1:127 (ks=D0:127 in the map)", 1, true) ~= nil,
      true,
      table.concat(text, "\n")
    )
    keys("u")
    eq(art.attr_map(part.id).arts["11.A"].out, "ks=D1:127", "u takes the shift back")
    eq(codes(clip):sub(1, 7), "67:11.A", "and leaves the note")
  end
)

test(
  "articulations: :art.from-keyswitches turns keyswitch notes and UACC moves into the notes' articulations",
  function()
    local _, clip = strings({
      { pitch = 26, start = 0, length = 0.25 },
      { pitch = 67, start = 0, length = 1 },
      { pitch = 69, start = 1, length = 1 },
      { pitch = 28, start = 2, length = 0.25 },
      { pitch = 71, start = 2, length = 1 },
      { pitch = 72, start = 3, length = 1 },
    })
    paw.ui.focus("pianoroll")
    paw.cmd("art.from-keyswitches")
    eq(codes(clip), "67:11.0 69:11.0 71:11.A 72:11.A", "D1 staccato, E1 pizzicato")
  end
)

test("articulations: :art.from-keyswitches reads a controller whose values choose articulations, by ranges", function()
  local part, clip = strings()
  art.bind(part.id, "sine-cc")
  api.undo_checkpoint()
  clip:set_controls({
    { start = 0, type = "cc", number = 58, value = 70 / 127 }, -- pizzicato, 64-79
    { start = 2, type = "cc", number = 58, value = 33 / 127 }, -- staccato, 32-47
    { start = 0, type = "cc", number = 1, value = 0.5 }, -- dynamics stay
  })
  api.undo_checkpoint()
  paw.ui.focus("pianoroll")
  keys(":art.from-keyswitches<CR>")
  eq(codes(clip), "67:11.A 69:11.A 71:11.0 72:11.0", "the notes after each move")
  eq(#clip:controls(), 1, "the switches go, the dynamics stay")
end)

test("articulations: notes entered in insert mode and with the mouse take the pen", function()
  local _, clip, roll = strings({})
  paw.ui.focus("pianoroll")
  paw.cmd("art.pen", { "spc" })
  roll:set(67, 2)
  keys("i")
  keys("l")
  keys("<Esc>")
  eq(codes(clip), "67:11.5", "insert mode, drawing")
  paw.frontend.act.add_note(clip.id, 64, 4)
  eq(codes(clip), "67:11.5 64:11.5", "a click")
  paw.cmd("art.pen", { "none" })
  paw.frontend.act.add_note(clip.id, 65, 5)
  eq(codes(clip), "67:11.5 64:11.5 65:-", "no pen")
end)

test("articulations: in insert mode \\a sets the pen", function()
  local part = strings({})
  paw.ui.focus("pianoroll")
  keys("i")
  keys("\\a")
  keys("pz<CR>")
  eq(paw.keymap.mode, "i", "still entering")
  eq(art.info(part.id).pen, "pizzicato", "the pen")
  keys("<Esc>")
end)

test("articulations: a in insert mode gives the note under the pencil an articulation of the map", function()
  local _, clip = strings()
  keys("iastaccato<CR><Esc>")
  eq(
    codes(clip):match("^%S+"),
    "67:" .. art.m2.code(art.lookup(art.map_of(clip:get().part), "staccato").attr),
    "the first note, by the map's name"
  )
  keys("u")
  eq(codes(clip):match("^%S+"), "67:-", "one undo step")
end)

test("articulations: MODO BASS 2's map strikes its F#0, key 30, before a slapped note in a render", function()
  local built = (os.getenv("PAW_TEST_BIN") or "") .. "/examples/libstub_vst3.so"
  if not io.open(built) then return "skipped: `cargo test -p paw-plugins` builds the test plugin" end
  load()
  fresh()
  local dir = T.scratch .. "/stub-vst3-modo"
  local library = dir .. "/stub.vst3/Contents/x86_64-linux"
  os.execute("mkdir -p '" .. library .. "' && cp '" .. built .. "' '" .. library .. "/stub.so'")
  paw.plugins.add_dir(dir, "stubs")
  T.after(function() paw.plugins.remove_dir(dir) end)
  paw.project.tempo = 120
  local bass = paw.add_part({ name = "Bass" })
  bass:add_device("vst3:Paw Stub MIDI")
  T.until_(function() return bass:devices()[1]:get().status == "running" end, "the plugin to run")
  bass:add_clip({
    start = 0,
    length = 8,
    notes = {
      { pitch = 40, start = 0, length = 1 },
      { pitch = 43, start = 2, length = 1, attr = paw.attr.m2("17.C") },
    },
  })
  art.bind(bass.id, "modo-bass-2")
  eq(art.attr_map(bass.id).arts["17.C"].out, "ks=F#1 cc65=0", "slap is MODO's F#0, paw's F#1")
  local info = T.render({ tail = 0, bits = 16, start = 0, ["end"] = 8 })
  local _, finger = T.channel_peaks(info, 0.1, 0.4)
  local _, slap = T.channel_peaks(info, 1.1, 1.4)
  T.near(finger, 25 / 128, 2e-3, "a note with no articulation plays finger, key 25")
  T.near(slap, 30 / 128, 2e-3, "the slapped note plays after key 30")
end)

test(
  "articulations: K gives the pitch that MODO BASS 2 sounds, and the map of SINE says that nobody checked it",
  function()
    local part = strings()
    paw.ui.focus("pianoroll")
    keys(":art.map modo-bass-2<CR>")
    keys("K")
    local text = T.hover_text()
    eq(text:find("Note  G4 (sounds G3)", 1, true) ~= nil, true, text)
    eq(text:find("not checked", 1, true), nil, "a map checked with its plugin says nothing of it")
    keys("<Esc>:art.map sine-cc<CR>")
    local said = paw.ui.messages()[#paw.ui.messages()].text
    eq(
      said:find("the map is from the SINE Player documentation, not checked with the plugin", 1, true) ~= nil,
      true,
      said
    )
    keys("K")
    text = T.hover_text()
    eq(
      text:find("map           SINE", 1, true) ~= nil and text:find("not checked with the plugin", 1, true) ~= nil,
      true,
      text
    )
    eq(text:find("sounds", 1, true), nil, "a map with no `sounds` gives no other pitch")
    eq(art.info(part.id).map, "plugins/orchestral-tools/sine-cc", "the binding")
  end
)

--- A user's map `bass` with pizzicato on the keyswitch `key`, after `head`.
local function bass_map(key, head)
  return (head or "")
    .. 'format = 1\n[art]\nsustain = { m2 = "10.0", out = "ks=C0" }\npizzicato = { m2 = "11.A", out = "ks='
    .. key
    .. '" }\n'
end

local OLD = "articulation maps that differ from their files: "

--- Parts bound to the user's map `bass`, saved as a project. `reopen(text)`
--- gives the map file another text (false: removes it), opens the project
--- again and gives the line that names old maps, or nil.
local function saved_with_bass(names)
  load()
  fresh()
  local file = api.env().config_dir .. "/articulations/bass.art.toml"
  os.execute("mkdir -p '" .. api.env().config_dir .. "/articulations'")
  T.write_file(file, bass_map("E0"))
  T.after(function()
    os.remove(file)
    art.maps.forget()
  end)
  art.maps.forget()
  local parts = {}
  for i, name in ipairs(names) do
    parts[i] = paw.add_part({ name = name })
    paw.flush()
    art.bind(parts[i].id, "bass")
  end
  api.undo_checkpoint()
  local project = T.scratch .. "/old-maps-" .. #names
  api.project_save(project)
  local function reopen(text)
    if text == false then
      os.remove(file)
    elseif text then
      T.write_file(file, text)
    end
    local before = #paw.ui.messages()
    keys(":e!<CR>")
    T.advance(500)
    local said = paw.ui.messages()
    for i = #said, before + 1, -1 do
      if said[i].text:find(OLD, 1, true) or said[i].text:find("maps that differ", 1, true) then return said[i].text end
    end
  end
  return reopen, parts, file
end

test("articulations: a project that opens names a part only when its map file sends something else", function()
  local reopen, parts = saved_with_bass({ "Bass" })
  local rows = {
    { what = "the same file", text = bass_map("E0") },
    { what = "a comment", text = bass_map("E0", "# checked in May\n") },
    { what = "the layout", text = (bass_map("E0"):gsub(" = ", "=")) },
    { what = "another keyswitch", text = bass_map("F0"), said = "Bass (`:art.map bass`)" },
    {
      what = "no file",
      text = false,
      said = "Bass (no file of the map `bass` is left, so the part keeps what it has)",
    },
  }
  for _, row in ipairs(rows) do
    eq(reopen(row.text), row.said and OLD .. row.said, row.what)
    eq(art.attr_map(paw.part(parts[1].name).id).arts["11.A"].out, "ks=E0", row.what .. ": the part keeps its map")
  end
end)

test("articulations: a map that the user changed in the part is not an old map", function()
  local reopen, parts = saved_with_bass({ "Bass" })
  local mine = art.attr_map(parts[1].id)
  mine.arts["11.A"].out = "ks=G0"
  api.part_set(parts[1].id, "attr_map", mine)
  api.project_save()
  eq(reopen(), nil, "the file is the one that the part was bound from")
end)

test("articulations: parts with one old map share one line, and a new bind keeps the shift until u", function()
  local reopen = saved_with_bass({ "Bass", "Bass 2" })
  local one = paw.part("Bass")
  art.set_shift(one.id, 2)
  api.undo_checkpoint()
  api.project_save()
  local said = "Bass, Bass 2 (`:art.map bass`)"
  eq(reopen(bass_map("F0")), OLD .. said)
  keys(":art.maps<CR>")
  local page = T.screen(200, 60)
  eq(page:find(said, 1, true) ~= nil, true, ":art.maps:\n" .. page)
  keys("<Esc>:checkhealth articulations<CR>")
  local screen = T.screen(200, 40)
  eq(screen:find(said, 1, true) ~= nil, true, "the health check:\n" .. screen)
  keys("<Esc>")
  paw.cursor.set_part(one)
  paw.ui.focus("arrange")
  keys(":art.map bass<CR>")
  eq(art.attr_map(one.id).arts["11.A"].out, "ks=G0", "the new file, two keys up")
  eq(art.info(one.id).shift, 2, "the shift stays")
  keys("u")
  eq(art.attr_map(one.id).arts["11.A"].out, "ks=F#0", "one u: the old map, two keys up")
end)

test(
  "articulations: a user's copy that hides the bundled map of a part is named, and its bind keeps the shift",
  function()
    load()
    fresh()
    local file = api.env().config_dir .. "/articulations/violin-section.art.toml"
    os.execute("mkdir -p '" .. api.env().config_dir .. "/articulations'")
    T.after(function()
      os.remove(file)
      art.maps.forget()
    end)
    local part = paw.add_part({ name = "Violins" })
    paw.flush()
    art.bind(part.id, "examples/violin-section")
    art.set_shift(part.id, 2)
    api.undo_checkpoint()
    api.project_save(T.scratch .. "/hidden-map")
    T.write_file(file, bass_map("E0"))
    keys(":e!<CR>")
    T.advance(500)
    eq(paw.ui.message.text, OLD .. "Violins (`:art.map violin-section`)")
    part = paw.part("Violins")
    paw.cursor.set_part(part)
    keys(":art.map violin-section<CR>")
    eq(art.info(part.id).shift, 2, "the shift stays")
    eq(art.attr_map(part.id).arts["11.A"].out, "ks=F#0", "the user's keyswitch, two keys up")
  end
)

test("articulations: a project that was open before the extension loaded names its old maps", function()
  local reopen, _, file = saved_with_bass({ "Bass" })
  reopen()
  paw.ext.unload("articulations")
  T.write_file(file, bass_map("F0"))
  paw.ext.load("extensions/articulations")
  art = require("articulations")
  T.advance(500)
  eq(paw.ui.message.text, OLD .. "Bass (`:art.map bass`)")
end)

test("articulations: a map folder that moved, as after an update, is read where it is now", function()
  local reopen, parts = saved_with_bass({ "Bass" })
  local old = T.scratch .. "/last-version/articulations/bass.art.toml"
  os.execute("mkdir -p '" .. T.scratch .. "/last-version/articulations'")
  T.write_file(old, bass_map("E0"))
  art.keep(parts[1].id, function(info) info.file = old end)
  api.project_save()
  eq(reopen(bass_map("F0")), OLD .. "Bass (`:art.map bass`)", "the old copy is still on the disk")
end)

test("articulations: a map that was bound by its path is named with that path", function()
  load()
  fresh()
  local file = T.scratch .. "/own-strings.art.toml"
  T.write_file(file, bass_map("E0"))
  art.maps.forget()
  local part = paw.add_part({ name = "Cello" })
  paw.flush()
  art.bind(part.id, file)
  api.undo_checkpoint()
  api.project_save(T.scratch .. "/own-map")
  T.write_file(file, bass_map("F0"))
  keys(":e!<CR>")
  T.advance(500)
  eq(paw.ui.message.text, OLD .. "Cello (`:art.map " .. paw.util.tilde(file) .. "`)")
  part = paw.part("Cello")
  paw.cursor.set_part(part)
  keys(":art.map " .. paw.util.tilde(file) .. "<CR>")
  eq(art.attr_map(part.id).arts["11.A"].out, "ks=F0", "the command of the line binds it again")
end)
