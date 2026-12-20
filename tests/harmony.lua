-- Tests of `paw.harmony`: chords and keys read from real and constructed
-- music, the theory around them, providers, and the chord row of the piano
-- roll. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local api = paw.api
local H = paw.harmony
local music = paw.music

--- The chords read over the song as "at:name" words.
local function reading(from, to, how)
  local out = {}
  for _, c in ipairs(H.chords(from, to)) do
    out[#out + 1] = string.format("%g:%s", c.at, how == "roman" and c.roman or c.name)
  end
  return table.concat(out, " ")
end

local function keys()
  local out = {}
  for _, k in ipairs(H.keys()) do
    out[#out + 1] = string.format("%g:%s", k.at, k.name)
  end
  return table.concat(out, " ")
end

--- A part playing chords: each `{ "C4 E4 G4", beats }` one after another,
--- or `{ "C4 E4 G4", beats, at = beat }`.
local function chords(name, list, opts)
  opts = opts or {}
  local part = paw.add_part({ name = name })
  local notes, at = {}, opts.start or 0
  for _, entry in ipairs(list) do
    at = entry.at or at
    for word in entry[1]:gmatch("%S+") do
      notes[#notes + 1] = { pitch = music.pitch(word), start = at, length = entry[2] * (opts.gate or 1), velocity = 90 }
    end
    at = at + entry[2]
  end
  part:add_clip({ start = 0, length = math.max(4, math.ceil(at / 4) * 4), notes = notes })
  return part
end

--- A melody part: `{ "E5", beats }` one after another.
local function line(name, list, start)
  local part = paw.add_part({ name = name })
  local notes, at = {}, start or 0
  for _, entry in ipairs(list) do
    if entry[1] ~= "r" then
      notes[#notes + 1] = { pitch = music.pitch(entry[1]), start = at, length = entry[2], velocity = 90 }
    end
    at = at + entry[2]
  end
  part:add_clip({ start = 0, length = math.max(4, math.ceil(at / 4) * 4), notes = notes })
  return part
end

test("harmony: a step of the reading shorter than 1/64 of a beat is refused with the name of the function", function()
  fresh()
  T.fails(function() api.harmony_notes(0) end, "harmony_notes.*at least 0.015625 beats, not 0", "a step of 0")
  T.fails(function() api.harmony_reading(-1) end, "harmony_reading.*not %-1", "a negative step")
  T.fails(
    function() api.harmony_chords_of({ { pitch = 60, start = 0, length = 1 } }, { step = 1e-300 }) end,
    "harmony_chords_of.*at least",
    "a step of a list of notes"
  )
  eq(#api.harmony_chords_of({ { pitch = 60, start = 0, length = 1 } }, { step = 0.5 }) >= 0, true, "a good step reads")
end)

--- Chord readings of constructed music: what the parts play, then the
--- chords, their numerals and the keys that the reading gives.
local READINGS = {
  {
    "block chords in C major are named, numbered and in C major",
    play = function()
      chords("Piano", {
        { "C3 C4 E4 G4", 4 },
        { "A2 A3 C4 E4", 4 },
        { "D3 D4 F4 A4", 4 },
        { "G2 G3 B3 D4 F4", 4 },
        { "C3 C4 E4 G4", 4 },
      })
    end,
    reading = "0:C 4:Am 8:Dm 12:G7 16:C",
    roman = "0:I 4:vi 8:ii 12:V7 16:I",
    keys = "0:C major",
  },
  {
    "inversions are read from the bass and written as slash chords",
    play = function()
      chords("Piano", {
        { "E3 G3 C4", 4 },
        { "F3 A3 C4", 4 },
        { "B2 F3 G3 D4", 4 },
        { "C3 E3 G3 C4", 4 },
        { "F2 A3 D4", 4 },
        { "G2 B3 D4 F4", 4 },
        { "E3 G#3 B3 D4", 4 },
        { "A2 E3 A3 C4", 4 },
      })
    end,
    reading = "0:C/E 4:F 8:G7/B 12:C 16:Dm/F 20:G7 24:E7 28:Am",
  },
  {
    "sevenths, half-diminished and diminished chords",
    play = function()
      chords("Keys", {
        { "C3 E3 G3 B3", 4 },
        { "A2 C3 E3 G3", 4 },
        { "D3 F3 A3 C4", 4 },
        { "G2 B2 D3 F3", 4 },
        { "B2 D3 F3 A3", 4 },
        { "E3 G#3 B3 D4", 4 },
        { "G#2 B2 D3 F3", 4 },
        { "A2 C3 E3 A3", 4 },
        { "F3 A3 C4 E4", 4 },
        { "C3 E3 G3 A3", 4 },
        { "G2 C3 D3 F3", 4 },
        { "C3 G3 C4", 4 },
      })
    end,
    reading = "0:Cmaj7 4:Am7 8:Dm7 12:G7 16:Bm7b5 20:E7 24:G#dim7 28:Am 32:Fmaj7 36:C6 40:G7sus4 44:C5",
  },
  {
    "a chord holds across the melody's passing notes",
    play = function()
      chords("Piano", { { "C3 E3 G3", 4 }, { "F3 A3 C4", 4 }, { "G2 B2 D3", 4 }, { "C3 E3 G3", 4 } })
      -- Stepwise eighths and sixteenths, half of them outside the chord.
      line("Flute", {
        { "C5", 0.5 },
        { "D5", 0.5 },
        { "E5", 0.5 },
        { "F5", 0.5 },
        { "G5", 1 },
        { "E5", 0.5 },
        { "D5", 0.5 },
        { "C5", 0.5 },
        { "D5", 0.25 },
        { "E5", 0.25 },
        { "F5", 1 },
        { "A5", 0.5 },
        { "G5", 0.5 },
        { "F5", 1 },
        { "D5", 0.5 },
        { "E5", 0.5 },
        { "F5", 1 },
        { "B4", 0.5 },
        { "C5", 0.5 },
        { "D5", 1 },
        { "E5", 0.5 },
        { "D5", 0.25 },
        { "C5", 0.25 },
        { "C5", 3 },
      })
    end,
    reading = "0:C 4:F 8:G 12:C",
  },
  {
    "a melody alone names no chords, but is in a key",
    play = function() line("Flute", { { "C5", 1 }, { "D5", 1 }, { "E5", 1 }, { "G5", 1 } }) end,
    reading = "",
    keys = "0:C major",
  },
  {
    "an arpeggio in eighths names the chords it spells out",
    play = function()
      line("Harp", {
        { "C4", 0.5 },
        { "E4", 0.5 },
        { "G4", 0.5 },
        { "E4", 0.5 },
        { "C4", 0.5 },
        { "E4", 0.5 },
        { "G4", 0.5 },
        { "E4", 0.5 },
        { "A3", 0.5 },
        { "C4", 0.5 },
        { "F4", 0.5 },
        { "C4", 0.5 },
        { "A3", 0.5 },
        { "C4", 0.5 },
        { "F4", 0.5 },
        { "C4", 0.5 },
      })
    end,
    reading = "0:C 4:F/A",
  },
  {
    "a modulation from C major to G major begins with the new key's dominant, after the pivot",
    play = function()
      chords("Strings", {
        { "C3 E3 G3", 4 },
        { "F3 A3 C4", 4 },
        { "G2 B2 D3 F3", 4 },
        { "C3 E3 G3", 4 },
        { "A2 C3 E3", 4 },
        { "D3 F3 A3", 4 },
        { "G2 B2 D3", 4 },
        { "C3 E3 G3", 4 },
        -- The pivot (Am, ii in G), then D7 and G with their F sharps.
        { "A2 C3 E3", 4 },
        { "D3 F#3 A3 C4", 4 },
        { "G2 B2 D3", 4 },
        { "E3 G3 B3", 4 },
        { "C3 E3 G3", 4 },
        { "A2 C3 E3 G3", 4 },
        { "D3 F#3 A3 C4", 4 },
        { "G2 B2 D3", 4 },
      })
    end,
    roman = "0:I 4:IV 8:V7 12:I 16:vi 20:ii 24:V 28:I 32:vi 36:V7 40:I 44:vi 48:IV 52:ii7 56:V7 60:I",
    keys = "0:C major 36:G major",
  },
}

test("harmony: chords and keys are read from block chords, inversions, sevenths, melodies and a modulation", function()
  for _, row in ipairs(READINGS) do
    fresh()
    row.play()
    paw.flush()
    if row.reading then eq(reading(), row.reading, row[1]) end
    if row.roman then eq(reading(nil, nil, "roman"), row.roman, row[1] .. ": numerals") end
    if row.keys then eq(keys(), row.keys, row[1] .. ": keys") end
  end
  eq(H.key(10).name, "C major", "the key at a beat")
  eq(H.key(50).name, "G major", "after the modulation")
  fresh()
  READINGS[1].play()
  paw.flush()
  eq(H.at(13).name, "G7", "the chord at a beat")
  eq(H.next(12).name, "C", "the next chord starts after the beat")
  eq(H.next(11.5).name, "G7", "even from inside the chord before")
  eq(H.prev(13).name, "Dm", "the previous chord")
  eq(H.next(16), nil, "nothing after the last")
  eq(H.at(13).length, 4, "a chord lasts until the next")
  eq(H.at(16).length, 4, "the last until its notes end")
  eq(reading(5, 9), "4:Am 8:Dm", "a stretch: the chords sounding in it")
end)

test("harmony: the demo song", function()
  fresh()
  dofile("examples/demo-song.lua")
  paw.flush()
  -- The drums are left out; the bass, the keys and the lead are read
  -- together: Am F C E twice, the second time with the keys' phrase in two
  -- voices and the melody over it.
  eq(reading(), "0:Am 4:F 8:C 12:E 16:Am 20:F 24:C 28:E", "the chords")
  eq(keys(), "0:A minor", "the key")
  eq(reading(nil, nil, "roman"), "0:i 4:bVI 8:bIII 12:V 16:i 20:bVI 24:bIII 28:V", "the numerals")
end)

test("harmony: drum parts, muted parts and muted clips are left out", function()
  fresh()
  chords("Piano", { { "C3 E3 G3", 4 } })
  local kit = chords("Kit", { { "C#3 D#3 F#3", 4 } })
  paw.flush()
  eq(reading(), "0:C", "a drum part by its name")
  kit.name = "Perc 2"
  local pad = chords("Pad", { { "D3 F#3 A3", 4 } })
  paw.flush()
  eq(reading() ~= "0:C", true, "a pitched part is heard")
  pad.mute = true
  paw.flush()
  eq(reading(), "0:C", "a muted part is not")
  pad.mute = false
  pad:clips()[1].muted = true
  paw.flush()
  eq(reading(), "0:C", "nor a muted clip")
  local meta = pad.meta or {}
  meta.drums = { map = "gm", rows = { { note = 36, name = "Kick" } } }
  pad:clips()[1].muted = false
  pad.meta = meta
  paw.flush()
  eq(reading(), "0:C", "nor a part with a drum map")
end)

test("harmony: the reading is cached, follows edits and undo, and says when it changes", function()
  fresh()
  local t = chords("Piano", { { "C3 E3 G3", 4 } })
  paw.flush()
  api.undo_checkpoint()
  local changes = 0
  local id = paw.on("harmony.changed", function() changes = changes + 1 end)
  eq(reading(), "0:C", "read")
  local first = H.chords()
  eq(H.chords()[1], first[1], "the same reading while nothing changes")
  t:clips()[1]:add_note({ pitch = music.pitch("Bb3"), start = 0, length = 4 })
  paw.flush()
  api.undo_checkpoint()
  eq(reading(), "0:C7", "an edit is read at once")
  T.advance_until(function() return changes > 0 end, "the change to be heard of", 5000)
  paw.undo()
  paw.flush()
  eq(reading(), "0:C", "and undone")
  paw.off(id)
end)

test(
  "harmony: an edit reads again where it changed the notes, and a view draws the reading before it until then",
  function()
    fresh()
    local piano = chords("Piano", { { "C3 E3 G3", 4 }, { "F3 A3 C4", 4 } })
    local pad = chords("Pad", { { "A2 C3 E3", 4, at = 16 } })
    paw.flush()
    eq(reading(), "0:C 4:F 16:Am", "read")
    local clip = pad:clips()[1]
    api.clip_set_notes(clip.id, {
      { pitch = music.pitch("D3"), start = 16, length = 4, velocity = 90 },
      { pitch = music.pitch("F3"), start = 16, length = 4, velocity = 90 },
      { pitch = music.pitch("A3"), start = 16, length = 4, velocity = 90 },
    })
    paw.flush()
    eq(reading(), "0:C 4:F 16:Dm", "the edited clip is read again, the other kept")
    piano:clips()[1]:add_note({ pitch = music.pitch("Bb3"), start = 0, length = 4 })
    paw.flush()
    local function shown()
      local out = {}
      for _, c in ipairs(H.chords(nil, nil, true)) do
        out[#out + 1] = string.format("%g:%s", c.at, c.name)
      end
      return table.concat(out, " ")
    end
    eq(shown(), "0:C 4:F 16:Dm", "a view gets the reading before the edit at once")
    T.advance_until(H.fresh, "the new reading", 2000)
    eq(shown(), "0:C7 4:F 16:Dm", "and the new one once it is read")
  end
)

test("harmony: a new reading asks for a frame only when a view drew the reading before it", function()
  local rows = {
    { drew = false, asks = false, what = "no view asked the reading" },
    { drew = true, asks = true, what = "a view drew the reading as it stood" },
  }
  for _, row in ipairs(rows) do
    fresh()
    local piano = chords("Piano", { { "C3 E3 G3", 4 } })
    paw.flush()
    eq(reading(), "0:C", row.what .. ": read")
    T.input({})
    piano:clips()[1]:add_note({ pitch = music.pitch("Bb3"), start = 0, length = 4 })
    paw.flush()
    if row.drew then H.chords(nil, nil, true) end
    T.input({})
    eq(api.ui_whole_asked(), false, row.what .. ": the frame of the edit is drawn")
    T.advance_until(H.fresh, "the new reading", 2000)
    eq(reading(), "0:C7", row.what .. ": the reading changed")
    eq(api.ui_whole_asked(), row.asks, row.what .. ": a new frame is asked for or not")
  end
end)

test(
  "harmony: a key change is the key from its beat, over the project's key, and moving it does not read the notes again",
  function()
    fresh()
    local revision = function() return api.harmony_revision(paw.opt.harmony_step) end
    chords("Piano", { { "C3 E3 G3", 4 }, { "F3 A3 C4", 4 }, { "Bb2 D3 F3", 4 }, { "F3 A3 C4", 4 } })
    H.set_key("C major")
    H.set_key("D minor", paw.time.bar_start(3))
    paw.flush()
    eq(H.key(paw.time.bar_start(2) + 1).name, "C major", "before the key change: the project's key")
    eq(H.key(paw.time.bar_start(4)).name, "D minor", "from the key change")
    eq(keys(), "0:C major 8:D minor", "two spans")
    local before = revision()
    eq(H.remove_key(paw.time.bar_start(3)), true, "the key change goes")
    H.set_key("D minor", paw.time.bar_start(4))
    paw.flush()
    eq(keys(), "0:C major 12:D minor", "the key change moved")
    eq(H.key(paw.time.bar_start(3)).name, "C major", "key() follows it")
    eq(revision(), before, "the reading of the notes stays")
  end
)

test("harmony: the project's key wins over the one read, and is kept in the project", function()
  fresh()
  chords("Piano", { { "A2 C3 E3", 4 }, { "D3 F3 A3", 4 }, { "E3 G#3 B3", 4 }, { "A2 C3 E3", 4 } })
  paw.flush()
  eq(H.key(0).name, "A minor", "read")
  eq(reading(nil, nil, "roman"), "0:i 4:iv 8:V 12:i", "numerals in A minor")
  H.set_key("C major")
  paw.flush()
  eq(H.key(0).name, "C major", "set")
  eq(api.project_get().key, "C major", "kept as the project's key")
  eq(reading(nil, nil, "roman"), "0:vi 4:ii 8:III 12:vi", "numerals in the key set")
  eq(keys(), "0:C major", "the only key")
  H.set_key(nil)
  paw.flush()
  eq(H.project_key(), nil, "cleared")
  eq(H.key(0).name, "A minor", "read again")
end)

test(
  "harmony: :key, :key.remove and :key.move take the change at the place, say what goes on, and are one undo step each",
  function()
    T.start()
    -- 4/4: bar 17 starts at beat 64, bar 77 at 304, bar 85 at 336, bar 101 at 400 and bar 110 at 436.
    H.set_key("C major")
    api.project_set({ key_changes = { { beat = 336, key = "A minor" }, { beat = 400, key = "C major" } } })
    paw.regions.add(436, 8, "Coda", { key = "E minor" })
    api.undo_checkpoint()
    local function written()
      local out = { tostring(api.project_get().key) }
      for _, k in ipairs(H.key_changes()) do
        out[#out + 1] = k.key .. "@" .. k.beat
      end
      return table.concat(out, " ")
    end
    local before = written()
    local rows = {
      { ":key", "key: C major, then A minor from 85.1.00 and C major from 101.1.00" },
      {
        ":key",
        "no key set, so paw works in C major, then A minor from 85.1.00 and C major from 101.1.00",
        "nil A minor@336 C major@400",
        pre = ":key off",
      },
      { ":key D minor", "key: D minor", "D minor A minor@336 C major@400" },
      { ":key off", "key cleared", "nil A minor@336 C major@400" },
      { ":key E minor at 17", "key: E minor from 17.1.00", "C major E minor@64 A minor@336 C major@400" },
      {
        ":key.remove 85",
        "removed the key change to A minor at 85.1.00: C major from 1.1.00 goes on",
        "C major C major@400",
      },
      {
        ":key.move 77 85",
        "moved the key change to A minor from 85.1.00 to 77.1.00",
        "C major A minor@304 C major@400",
      },
      {
        ":key.remove 89",
        "no key change in bar 89. The nearest: A minor at 85.1.00, C major at 101.1.00. :key.remove 85.1 removes the one at 85.1",
      },
      { ":key.remove 110", "the key E minor at 110.1.00 comes from the region Coda: :region.set Coda key= removes it" },
    }
    for _, row in ipairs(rows) do
      local line, message, after = row[1], row[2], row[3]
      if not after and line ~= ":key" then T.expect_error(message:sub(1, 12)) end
      if row.pre then T.keys(row.pre .. "<CR>") end
      T.keys(line .. "<CR>")
      eq(paw.ui.message.text, message, line)
      eq(written(), after or before, line .. ": the key and the key changes after it")
      if after then
        T.keys("u")
        eq(written(), before, line .. ": one u puts them back")
      end
    end
  end
)

test("harmony: with no project key a key change at the start spells the chords in its key", function()
  fresh()
  chords("Piano", { { "F#3 A#3 C#4", 4 }, { "B2 D#3 F#3", 4 } })
  H.set_key("G major", 0)
  paw.flush()
  eq(H.key(0).name, "G major", "the marked key")
  eq(reading(), "0:F# 4:B", "F#, not Gb")
end)

test("harmony: a region with a key is in that key over its time", function()
  fresh()
  chords("Piano", { { "C3 E3 G3", 16 } })
  H.set_key("C major")
  paw.regions.add(8, 8, "Verse", { key = "E minor" })
  paw.flush()
  eq(H.key(9).name, "E minor", "inside the region")
  eq(H.key(4).name, "C major", "before it")
  eq(H.key(17).name, "C major", "after it")
  H.set_key("A minor", 10)
  paw.flush()
  eq(H.key(11).name, "A minor", "a key change inside it changes the key")
  eq(H.marked_key(0), nil, "nothing is written at the start")
end)

--- The theory of keys and chords: a call and the answer it must give.
local THEORY = {
  {
    "D minor's root, tonic and mode",
    function()
      local d = H.parse_key("D minor")
      return d.root .. " " .. d.tonic .. " " .. d.mode
    end,
    "2 2 minor",
  },
  { "a key spelled with flats", function() return H.key_name("bb") end, "Bb major" },
  { "a forgiving name", function() return H.key_name("F# Harmonic Minor") end, "F# harmonic_minor" },
  { "a key as it is usually written", function() return H.key_name("D# minor") end, "Eb minor" },
  { "a flat key's black key", function() return H.pc_name(10, "F major") end, "Bb" },
  { "a sharp key's", function() return H.pc_name(6, "E major") end, "F#" },
  { "a black key without a key", function() return H.pc_name(10) end, "Bb" },
  { "F# is not in C", function() return H.in_key("C major", 66) end, false },
  { "C# snaps up to D", function() return H.snap("C major", 61) end, 62 },
  { "two steps up from C", function() return H.step("C major", 60, 2) end, 64 },
  { "two down from C in A minor", function() return H.step("A minor", 72, -2) end, 69 },
  { "C4 is the 36th degree", function() return H.degree_pitch("C major", 35) end, 60 },
  {
    "the fifths of each mode from its major key",
    function()
      local out = {}
      for _, mode in ipairs({ "major", "aeolian", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "blues" }) do
        out[#out + 1] = mode .. " " .. H.mode_fifths(mode)
      end
      return table.concat(out, ", ")
    end,
    "major 0, aeolian 3, dorian 2, phrygian 4, lydian -1, mixolydian 1, locrian 5, blues 3",
  },
  {
    "a symbol read",
    function()
      local c = H.parse_chord("F#m7b5/C")
      return c.root .. " " .. c.quality .. " " .. c.bass
    end,
    "6 m7b5 0",
  },
  { "the tones of G7", function() return table.concat(H.tones(7, "7"), " ") end, "7 11 2 5" },
  {
    "a name in a key",
    function() return H.chord_name({ root = 10, quality = "maj7", bass = 2 }, "F major") end,
    "Bbmaj7/D",
  },
  { "a numeral", function() return H.chord_roman({ root = 11, quality = "m7b5" }, "C major") end, "viiø7" },
  { "a borrowed numeral", function() return H.chord_roman({ root = 10, quality = "maj" }, "C major") end, "bVII" },
  { "not a chord", function() return H.parse_chord("H7") end, nil },
}

test("harmony: theory: keys, spelling, degrees, chord symbols", function()
  for _, row in ipairs(THEORY) do
    eq(row[2](), row[3], row[1])
  end
end)

test("harmony: voicings fit the range and lead smoothly", function()
  local V = H.voice
  local g7 = H.tones(7, "7")
  local p = V.voice(g7, { low = 48, high = 84, prev = { 60, 64, 67 } })
  eq(#p, 4, "four voices")
  for _, x in ipairs(p) do
    eq(x >= 48 and x <= 84, true, "within the range")
  end
  eq(V.distance({ 60, 64, 67 }, p) <= 5, true, "close to the C major before: " .. table.concat(p, " "))
  local into = V.voice(g7, { low = 48, high = 84, next = { 60, 64, 67, 72 } })
  eq(V.distance(into, { 60, 64, 67, 72 }) <= 5, true, "close to the C after: " .. table.concat(into, " "))
  local bass = V.voice(H.tones(0, "maj"), { low = 28, high = 55, count = 3, bass = 4 })
  eq(bass[1] % 12, 4, "the bass asked for is lowest")
  eq(bass[3] <= 55, true, "within a bass's range")
  local drop = V.voice(H.tones(0, "maj7"), { low = 40, high = 84, style = "drop2", center = 60 })
  eq(drop[2] - drop[1] > 4, true, "drop 2 opens the bottom: " .. table.concat(drop, " "))
  eq(V.voice(g7, { low = 60, high = 62 }), nil, "nothing fits a range too narrow")
end)

test("harmony: the tones and the range of a voicing can be note names", function()
  local V = H.voice
  eq(table.concat(V.voice({ "A", "C#", "E" }, { low = "A3", high = "A4" }), " "), "57 61 64", "names as numbers")
  T.fails(
    function() V.voice({ "A", "H", "E" }, { low = 57, high = 69 }) end,
    'tone 2 is a pitch class %(0 to 11%) or a note name such as "C#", not "H"',
    "a tone"
  )
  T.fails(
    function() V.voice({ 9, 1, 4 }, { low = "low", high = 69 }) end,
    'low is a MIDI note number or a note name such as "A3", not "low"',
    "a range"
  )
end)

test("harmony: an instrument's range is guessed from the part", function()
  fresh()
  local bass = paw.add_part({ name = "Bass" })
  eq(H.range(bass).low, 28, "a bass")
  eq(H.range(paw.add_part({ name = "Lead Guitar" })).name, "guitar", "a guitar")
  eq(H.range(paw.add_part({ name = "Part 3" })).low, 48, "else C3")
  eq(H.range(paw.add_part({ name = "Part 4" })).high, 84, "to C6")
  local own = paw.add_part({ name = "Odd" })
  own.meta = { range = { low = 50, high = 70 } }
  eq(H.range(own).high, 70, "or the part's own")
end)

test("harmony: a provider answers instead of the reading", function()
  fresh()
  chords("Piano", { { "C3 E3 G3", 4 } })
  paw.flush()
  eq(H.provider(), "builtin", "the built-in reading")
  H.provide(
    "server",
    function(from, to)
      return { { at = 0, length = 2, root = 2, quality = "m7" }, { at = 2, length = 2, root = 7, quality = "7" } }, {
        { at = 0, length = 4, tonic = 0, mode = "major" },
      }
    end,
    100
  )
  eq(reading(), "0:Dm7 2:G7", "the provider's chords")
  eq(reading(nil, nil, "roman"), "0:ii7 2:V7", "named in its key")
  eq(H.provider(), "server", "said")
  H.provide("silent", function() return nil end, 200)
  eq(H.provider(), "server", "one that does not answer is passed over")
  H.provide(
    "server",
    function() return { { at = 0, length = 2, root = 2, quality = "min7", ["function"] = "S" } }, {} end,
    50
  )
  eq(reading(), "0:Dm7 2:C", "the built-in reading fills in what a provider's answer does not cover")
  eq(H.at(0)["function"], "S", "a provider's own fields are kept, and its names for qualities understood")
  H.provide("server", nil)
  H.provide("silent", nil)
  eq(reading(), "0:C", "removed")
end)

test("harmony: chord symbols in the piano roll's ruler", function()
  fresh()
  chords("Piano", { { "C3 E3 G3", 4 }, { "A2 C3 E3", 4 }, { "G2 B2 D3 F3", 4 }, { "C3 E3 G3", 4 } })
  paw.flush()
  local roll = paw.ui.views:get("pianoroll")
  roll:edit(paw.parts()[1]:clips()[1])
  paw.opt.note_zoom = 4
  -- The view draws the reading as it stands: read the chords first.
  paw.harmony.chords()
  local function chord_row()
    local lines = api.ui_snapshot(100, 30)
    for _, l in ipairs(lines) do
      if l:find("Am") then return l end
    end
  end
  paw.opt.chords = "names"
  local row = chord_row()
  eq(row ~= nil and row:find("C") ~= nil and row:find("G7") ~= nil, true, "the names: " .. tostring(row))
  paw.opt.chords = "roman"
  local function has(text)
    for _, l in ipairs(api.ui_snapshot(100, 30)) do
      if l:find(text, 1, true) then return true end
    end
  end
  eq(has("vi") and has("V7"), true, "the numerals")
  paw.opt.chords = false
  eq(chord_row(), nil, "and none")
  paw.opt.chords = "names"
  paw.opt.note_zoom = 8
  paw.ui.focus("arrange")
end)

test("harmony: the chords MIDI LSP's engine hears flow into the reading and the terminal's chord row", function()
  -- Only with the engine named: the extension's own tests load it otherwise.
  if not os.getenv("MIDI_LSP_ENGINE") then return "no MIDI LSP engine: set $MIDI_LSP_ENGINE to run this" end
  paw.opt.midilsp_autostart = false
  if not paw.ext.loaded.midilsp then paw.ext.load("extensions/midilsp") end
  local midilsp = require("midilsp")
  fresh()
  dofile("examples/demo-song.lua")
  paw.flush()
  local keys = paw.parts()[3]
  paw.ui.views:get("pianoroll"):edit(keys:clips()[1])
  local ok, err = pcall(function()
    midilsp.start(true)
    T.advance_until(function() return H.provider() == "lsp" end, "the engine's analysis", 30000)
    local first = H.at(0)
    eq(first.name, "Am", "the engine hears A minor at the start")
    eq(first["function"] ~= nil, true, "with its function: " .. tostring(first["function"]))
    eq(reading(8), "8:F/C 12:Fadd9/G 16:Am7 24:Cmaj9 28:G", "the built-in reading fills in past the clip it was sent")
    local row
    for _, line in ipairs(api.ui_snapshot(140, 48)) do
      if line:find("▏Am", 1, true) then row = line end
    end
    eq(row ~= nil, true, "the terminal's chord row shows it")
  end)
  paw.lsp.stop()
  paw.ui.focus("arrange")
  if not ok then error(err, 0) end
end)

test("harmony: the Lua heap does not grow with the notes of the song", function()
  fresh()
  local part = paw.add_part({ name = "Piano" })
  local function notes(copies)
    local list = {}
    for bar = 0, 31 do
      for _, pitch in ipairs({ 57, 60, 64 }) do
        for i = 1, copies do
          list[#list + 1] = { pitch = pitch, start = bar * 4 + (i - 1) % 16 * 0.25, length = 0.25, velocity = 90 }
        end
      end
    end
    return list
  end
  local clip = part:add_clip({ start = 0, length = 128, notes = notes(1) })
  local function heap()
    H.chords()
    T.settle()
    collectgarbage()
    collectgarbage()
    return collectgarbage("count") * 1024
  end
  local small = heap()
  api.clip_set_notes(clip.id, notes(64))
  api.undo_checkpoint()
  local large = heap()
  local added = 32 * 3 * 63
  eq(#H.chords() > 0, true, "the song has chords")
  eq((large - small) / added < 16, true, string.format("%.1f bytes per note", (large - small) / added))
end)

test("harmony: K on a note names its chord, and says the chord is being read after an edit", function()
  fresh()
  local notes = {}
  for i, p in ipairs({ 48, 60, 64, 67, 53, 57, 60, 65 }) do
    notes[i] = { pitch = p, start = i <= 4 and 0 or 4, length = 4, velocity = 90 }
  end
  local clip = paw.add_part({ name = "Piano" }):add_clip({ start = 0, length = 8, notes = notes })
  paw.flush()
  H.chords()
  local roll = paw.ui.views:get("pianoroll")
  roll:edit(clip)
  paw.ui.focus("pianoroll")
  local function said()
    paw.keymap.feed("K")
    local text = table.concat(api.ui_snapshot(160, 40), "\n")
    paw.ui.close()
    return text
  end
  roll:set(60, 0)
  local text = said()
  eq(text:find("the chord here: C", 1, true) ~= nil, true, "K names the chord:\n" .. text)
  -- `x` deletes the E: the chords are read again after the key.
  roll.pitch = 64
  paw.keymap.feed("x")
  paw.flush()
  roll.pitch = 60
  text = said()
  eq(text:find("the chord here: reading", 1, true) ~= nil, true, "until then, K says so:\n" .. text)
  T.advance_until(function() return H.fresh() end, "the reading", 5000)
  text = said()
  eq(text:find("the chord here: C5", 1, true) ~= nil, true, "then K names the new chord:\n" .. text)
end)

local LETTER_PC = { c = 0, d = 2, e = 4, f = 5, g = 7, a = 9, b = 11 }
local SHARPS = { "f", "c", "g", "d", "a", "e", "b" }

--- The alteration of `letter` in the key signature of `fifths`.
local function signature_alter(letter, fifths)
  for i = 1, math.abs(fifths) do
    if fifths > 0 and SHARPS[i] == letter then return 1 end
    if fifths < 0 and SHARPS[8 - i] == letter then return -1 end
  end
  return 0
end

test("music: nearest gives the letter as the key alters it, within a fourth of the note before", function()
  for _, row in ipairs({
    { "b", 62, -1, 58, "b in D minor after D4 is B flat 3" },
    { "f", 38, -1, 41, "f after D2 is F2" },
    { "a", 38, -1, 33, "a after D2 is A1" },
    { "c", 59, 0, 60, "c after B3 is C4" },
    { "e", 66, 2, 64, "e after F sharp 4 in D major is E4" },
    { "f", 64, 2, 66, "f in D major is F sharp" },
  }) do
    eq(music.nearest(row[1], row[2], row[3]), row[4], row[5])
  end
  for fifths = -6, 5 do
    local in_key = {}
    for letter, pc in pairs(LETTER_PC) do
      in_key[(pc + signature_alter(letter, fifths)) % 12] = true
    end
    for letter, pc in pairs(LETTER_PC) do
      local alter = signature_alter(letter, fifths)
      for from = 24, 96 do
        local got = music.nearest(letter, from, fifths)
        local what = string.format("%s after %d with %d fifths gives %d", letter, from, fifths, got)
        eq((got - pc - alter) % 12, 0, what .. ": the letter with the alteration of the key")
        local fourth = in_key[from % 12] and 6 or 7
        eq(math.abs(got - from) <= fourth, true, what .. ": within a fourth")
      end
    end
  end
end)

test("harmony: fifths is the key signature of a key", function()
  for _, row in ipairs({ { "C major", 0 }, { "D minor", -1 }, { "A major", 3 }, { "Eb minor", -6 }, { "B major", 5 } }) do
    eq(H.fifths(row[1]), row[2], row[1])
  end
end)
