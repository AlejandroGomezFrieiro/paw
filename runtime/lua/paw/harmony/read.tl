-- The built-in reading of harmony: which chord sounds when, and in which key,
-- from notes alone. Pure functions on lists of notes in beats
-- `{ pitch, start, length }`; `paw.harmony` reads the song with the same
-- code in the kernel (crates/paw-core/src/session/harmony/read.rs).
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local type types = require("paw.types")

--- A note in beats: what the reading reads of it (`paw.harmony.notes`
--- gives more).
local interface Note
  pitch: integer
  start: number
  length: number
end

--- A chord quality: steps above the root, its names, and what it costs.
local type Quality = types.HarmonyQuality

local record M
  type Note = Note
  type Quality = Quality
  type Chord = types.HarmonyChord
  type Key = types.HarmonyKey
  type ChordOptions = types.HarmonyChordOptions
  --- The chord qualities, in the order that the reading tries them.
  qualities: {Quality}
  --- The qualities by name.
  by_quality: {string: Quality}
end

M.qualities = api.harmony_qualities()
M.by_quality = {}
for _, q in ipairs(M.qualities) do
  M.by_quality[q.name] = q
end

--- Chords over notes in beats, from `from` to `to` (the span of the notes
--- when nil), in windows of `step` beats (0.5). Silence of `bar` beats (4)
--- ends a chord. Each chord is `{ at, length, root, quality, bass, tones }`
--- with pitch classes 0 to 11.
function M.chords(notes: {Note}, opts?: M.ChordOptions): {M.Chord}
  return api.harmony_chords_of(notes as {types.HarmonyNote}, opts)
end

--- Keys over notes in beats, bar by bar. `bars` is a list of bar starts,
--- with the end after the last bar. When `chords` (as `chords` gives them)
--- are given, their roots and basses count too: the harmony tells more
--- about the tonic than the notes of a melody. Each key is
--- `{ at, length, tonic, mode }`, with mode "major" or "minor".
function M.keys(notes: {Note}, bars: {number}, chords?: {M.Chord}): {M.Key}
  return api.harmony_keys_of(notes as {types.HarmonyNote}, bars, chords as {types.HarmonyChordTime})
end

return M
