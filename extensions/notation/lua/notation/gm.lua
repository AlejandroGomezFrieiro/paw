--- The sounds of General MIDI as notation needs them: the program of an
--- instrument by its name, and the drums, where each stands on a
--- percussion staff.
---
---   gm.program("Violini II")     -- 40, counted from 0; nil for a name it does not know
---   gm.program("Basso", true)    -- 52: a singer
---   gm.drum("Gran cassa")        -- 36: the MIDI note of a drum by its name, or nil
---   gm.written(42)               -- { step = 4, octave = 5, head = "x" }: a closed hat on the staff
---   gm.at(4, 5, "x")             -- 42: the drum that stands there, or nil
local M = {}

--- The programs by the words that name an instrument, in English, Italian,
--- German and French. The longest word found in a name decides.
local PROGRAMS = {
  [0] = "piano pianoforte klavier",
  [6] = "harpsichord cembalo clavicembalo clavecin",
  [8] = "celesta",
  [9] = "glockenspiel campanelli",
  [11] = "vibraphone vibrafono",
  [12] = "marimba",
  [13] = "xylophone xilofono silofono xylophon",
  [14] = "tubular_bells campane glocken",
  [19] = "organ organo orgel orgue",
  [21] = "accordion fisarmonica",
  [24] = "guitar chitarra gitarre guitare",
  [32] = "bass basso basse",
  [33] = "bass_guitar electric_bass",
  [40] = "violin violini violine violon",
  [41] = "viola viole bratsche alto_viola",
  [42] = "cello celli violoncello violoncelli violoncelle",
  [43] = "contrabass contrabbasso contrabbassi bassi double_bass kontrabass contrebasse",
  [46] = "harp arpa harfe harpe",
  [47] = "timpani pauken timbales",
  [48] = "strings archi streicher cordes",
  [52] = "voice voices voce choir chorus coro chor choeur soprano mezzo contralto alto tenor tenore baritone baritono vocals",
  [56] = "trumpet tromba trombe trompete trompette cornet cornetta flugelhorn",
  [57] = "trombone tromboni posaune",
  [58] = "tuba euphonium",
  [60] = "horn corno corni cor",
  [61] = "brass ottoni",
  [64] = "soprano_sax",
  [65] = "alto_sax saxophone sax",
  [66] = "tenor_sax",
  [67] = "baritone_sax",
  [68] = "oboe oboi hautbois",
  [69] = "english_horn cor_anglais corno_inglese englischhorn",
  [70] = "bassoon contrabassoon fagotto fagotti controfagotto fagott basson",
  [71] = "clarinet clarinetto clarinetti klarinette clarinette bass_clarinet clarinetto_basso",
  [72] = "piccolo ottavino",
  [73] = "flute flauto flauti flöte alto_flute",
  [74] = "recorder blockflöte",
}

--- The drums by their names, the same way.
local DRUMS = {
  [36] = "kick bass_drum gran_cassa grancassa große_trommel grosse_caisse",
  [37] = "side_stick rim",
  [38] = "snare side_drum tamburo rullante kleine_trommel caisse_claire",
  [39] = "clap",
  [42] = "hi-hat hat closed_hi-hat closed_hat",
  [43] = "floor_tom",
  [44] = "pedal_hi-hat pedal_hat",
  [45] = "low_tom",
  [46] = "open_hi-hat open_hat",
  [48] = "tom mid_tom",
  [49] = "cymbal cymbals crash piatti piatto becken cymbales",
  [50] = "high_tom",
  [51] = "ride",
  [52] = "china gong tam-tam tamtam",
  [53] = "ride_bell",
  [54] = "tambourine tamburello schellentrommel tambour_de_basque",
  [55] = "splash",
  [56] = "cowbell",
  [58] = "vibraslap",
  [70] = "maracas",
  [73] = "guiro",
  [75] = "claves",
  [76] = "wood_block woodblock temple_block",
  [80] = "mute_triangle",
  [81] = "triangle triangolo triangel",
}

local function by_word(sounds)
  local out = {}
  for sound, words in pairs(sounds) do
    for word in words:gmatch("%S+") do
      out[(word:gsub("_", " "))] = sound
    end
  end
  return out
end

--- The voices whose part stands beside a bass in a score.
local VOICES = { "soprano sopran alto alt contralto mezzo tenor tenore ténor baritone baritono bariton" }

local program_of, drum_of, voice_of = by_word(PROGRAMS), by_word(DRUMS), by_word(VOICES)

--- The sound of the longest word that stands in a name as a word.
local function find(sounds, name)
  local low = " " .. tostring(name or ""):lower():gsub("[%s%p]+", " ") .. " "
  local best, length = nil, 0
  for word, sound in pairs(sounds) do
    local plain = word:gsub("%-", " ")
    if #plain > length and (low:find(" " .. plain .. " ", 1, true) or low:find(" " .. plain .. "s ", 1, true)) then
      best, length = sound, #plain
    end
  end
  return best
end

local VOICE, BASS = 52, 32

--- The program of the instrument that a name names. A part that `sings` is a
--- voice where its name does not tell: "Basso" names a singer and a string bass.
function M.program(name, sings)
  local program = find(program_of, name)
  if sings and (not program or program == BASS) then return VOICE end
  return program
end

--- Whether a name is that of a voice of a choir or a scene, "Tenore".
function M.is_voice(name) return find(voice_of, name) ~= nil end
function M.drum(name) return find(drum_of, name) end

--- Where each drum stands in a treble clef, and its notehead.
local PLACES = {
  [35] = "F4",
  [36] = "F4",
  [37] = "C5x",
  [38] = "C5",
  [39] = "C5x",
  [40] = "C5",
  [41] = "G4",
  [42] = "G5x",
  [43] = "A4",
  [44] = "D4x",
  [45] = "B4",
  [46] = "G5x",
  [47] = "C5",
  [48] = "D5",
  [49] = "A5x",
  [50] = "E5",
  [51] = "F5x",
  [52] = "A5x",
  [53] = "F5x",
  [55] = "A5x",
  [57] = "A5x",
  [59] = "F5x",
}
--- The drum meant by a place that several stand at.
local FIRST = { [36] = true, [38] = true, [42] = true, [49] = true, [51] = true, [37] = true }
local STEPS = { C = 0, D = 1, E = 2, F = 3, G = 4, A = 5, B = 6 }

local written, at = {}, {}
for pitch, place in pairs(PLACES) do
  local letter, octave, head = place:match("^(%u)(%d)(x?)$")
  written[pitch] = { step = STEPS[letter], octave = tonumber(octave), head = head ~= "" and head or nil }
  local key = STEPS[letter] .. ":" .. octave .. ":" .. head
  if not at[key] or FIRST[pitch] then at[key] = pitch end
end

--- Where a drum stands on the staff, `{ step, octave, head? }`: one that a
--- kit has no place for stands on the lowest line.
function M.written(pitch) return written[pitch] or { step = 2, octave = 4 } end

--- The drum that stands at a place with a notehead ("x" or nil), or nil.
function M.at(step, octave, head) return at[step .. ":" .. octave .. ":" .. (head or "")] end

return M
