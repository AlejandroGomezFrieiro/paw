--- Tests of the readers of a modifier stack: what a MIDI clip plays
--- through the stack of the clip and the stack of its lane goes to a MIDI
--- file, to the chord names and to `K` (`paw.modifiers.played`, `plays`
--- and `ghost`), and `notes=source` writes the notes as kept. Loaded by
--- tests/suite.lua with its helpers.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api
local music = paw.music

--- A part Keys with a clip `riff` of four beats: C4 a little after beat 1
--- and E4 a little after beat 2, velocity 100. Its stack is transpose 2,
--- then quantize to the beat; its lane plays 20 softer. The cursor is on
--- the clip in the arrange view. Gives the part and the clip.
local function riff()
  T.start()
  paw.ui.focus("arrange")
  local t = paw.add_part({ name = "Keys" })
  local clip = t:add_clip({
    name = "riff",
    start = 0,
    length = 4,
    notes = {
      { pitch = 60, start = 0.125, length = 1, velocity = 100 },
      { pitch = 64, start = 1.125, length = 1, velocity = 100 },
    },
  })
  api.clip_set(clip.id, {
    modifiers = {
      { kind = "transpose", params = { semitones = 2 } },
      { kind = "quantize", params = { strength = 1, grid = 1 } },
    },
  })
  api.lane_set(paw.lanes.clip_lanes(t.id)[1].id, { modifiers = { { kind = "velocity", params = { add = -20 } } } })
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  return t, clip
end

--- The notes of the first part of a MIDI file, as `D4/80@0 F#4/80@960`.
local function written(path)
  local out = {}
  for _, n in ipairs(paw.midifile.parts(assert(paw.midifile.read(path)))[1].notes) do
    out[#out + 1] = string.format("%s/%d@%d", music.name(n.pitch), n.velocity, n.tick)
  end
  return table.concat(out, " ")
end

--- The last message, as the command line shows it.
local function said() return paw.ui.messages()[#paw.ui.messages()].text end

test(":export writes what a clip plays through its stacks, and notes=source writes its notes", function()
  riff()
  local path = T.scratch .. "/played.mid"
  keys(":export " .. path .. "<CR>")
  eq(written(path), "D4/80@0 F#4/80@960", "transposed, on the beat and 20 softer")
  eq(said(), "exported 2 notes to " .. path, "the message")
  local source = T.scratch .. "/source.mid"
  keys(":export " .. source .. " notes=source<CR>")
  eq(written(source), "C4/100@120 E4/100@1080", "the notes as kept")
  T.expect_error("a MIDI file takes")
  keys(":export " .. T.scratch .. "/bad.mid notes=ink<CR>")
  eq(said(), "notes=ink: a MIDI file takes notes=played or notes=source", "a word that is not known")
end)

test(":export of a clip with an entry that cannot run writes the notes past it, and says so", function()
  local _, clip = riff()
  api.clip_set(clip.id, { modifiers = { { kind = "nosuch", params = {} } } })
  paw.flush()
  local path = T.scratch .. "/waits.mid"
  keys(":export " .. path .. "<CR>")
  eq(written(path), "C4/80@120 E4/80@1080", "the entry passes its notes through, and the lane plays")
  eq(
    said(),
    "exported 2 notes to "
      .. path
      .. "; riff: modifier 1: `nosuch` waits: no extension that is loaded defines it, "
      .. "exported without it",
    "the message names the entry"
  )
end)

test("paw.modifiers.played gives the result beside the ink, and K's words name the entries", function()
  local _, clip = riff()
  local c = api.clip_get(clip.id)
  local played = paw.modifiers.played(c)
  local got = {}
  for i, n in ipairs(played.notes) do
    got[i] = string.format("%s@%g moved=%s", music.name(n.pitch), n.start, tostring(played.moved[i]))
  end
  eq(table.concat(got, " "), "D4@0 moved=true F#4@1 moved=true", "the ink holds the transpose, the quantize moves")
  eq({ played.changes, #played.dropped, #played.waits }, { true, 0, 0 }, "nothing dropped, nothing waits")
  local first = api.clip_notes(clip.id)[1]
  eq(paw.modifiers.plays(c, first.id), "plays D4 v80 at 1.1.00 (quantize, velocity (lane))", "K on a note of the ink")
  eq(paw.modifiers.ghost(c, played.notes[1], false), "moved by quantize, velocity (lane) from D4 at 1.1.13", "a ghost")
  api.clip_set(clip.id, { modifiers = { { kind = "transpose", params = { semitones = 2 } } } })
  api.lane_set(paw.lanes.clip_lanes(c.part)[1].id, { modifiers = {} })
  eq(paw.modifiers.plays(api.clip_get(clip.id), first.id), nil, "a note that plays as the ink shows it")
end)

test("the chord names read what a clip plays: a lane stack that transposes changes them", function()
  local t = riff()
  t:add_clip({
    name = "chords",
    start = 4,
    length = 4,
    notes = {
      { pitch = 48, start = 0, length = 4 },
      { pitch = 60, start = 0, length = 4 },
      { pitch = 64, start = 0, length = 4 },
      { pitch = 67, start = 0, length = 4 },
    },
  })
  paw.flush()
  eq(paw.harmony.at(5).name, "C", "the chord as the notes have it")
  local lane = paw.lanes.clip_lanes(t.id)[1].id
  api.undo_checkpoint()
  api.lane_set(lane, { modifiers = { { kind = "transpose", params = { semitones = 2 } } } })
  paw.flush()
  eq(paw.harmony.at(5).name, "D", "the chord that plays")
  api.undo()
  paw.flush()
  eq(paw.harmony.at(5).name, "C", "an undo gives the chord back")
end)
