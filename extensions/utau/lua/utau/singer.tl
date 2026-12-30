--- The singer that a vocal part gives the piano roll (`singer` of the kind
--- of part `vocal`, `paw.contracts.SingerKind`). The roll shows and edits
--- a vocal clip with its own keys, and reads the voice through this table:
--- the name of the singer, the phrases and their states, the phonemes that
--- the engine sang, the pitch that it sang, and the controls that a note
--- keeps in `meta.utau` (see utau.payload).
local type types = require("paw.types")
local sung = require("utau.sung")

local type SingerKind = paw.contracts.SingerKind
local type SungPhrase = paw.contracts.SungPhrase
local type SungState = paw.contracts.SungState
local type Phoneme = paw.contracts.Phoneme

--- A phrase of a part as the engine lays it out: from and to seconds of
--- the song, and its state (see utau.proto).
local record EnginePhrase
  hash: string
  start: number
  stop: number
  state: integer
end

--- What came of the audio of a phrase: `silent` when it is only silence.
local record Received
  silent: boolean
end

local record Layout
  phrases: {EnginePhrase}
end

--- A phoneme as the engine sang it: ticks of OpenUtau from the start of
--- the vpart.
local record EnginePhoneme
  phoneme: string
  alias: string
  start: integer
end

local record ClipPhonemes
  notes: {integer: {EnginePhoneme}}
end

local record SentVpart
  ids: {string: integer}
end

local record SungPitch
  step: integer
  ticks: {integer: number}
end

local record Config
  singer: string
end

local record Singer
  name: string
end

local record Engine
  state: string
end

--- What `meta` of a note holds for the voice.
local record NoteMeta
  utau: types.Meta
end

--- The part of the module `utau` that the singer reads.
local record Utau
  engine: Engine
  layouts: {string: Layout}
  received: {string: {string: Received}}
  SILENT: string
  sing_again: function(part: integer)
  phonemes: {integer: ClipPhonemes}
  pitch: {integer: SungPitch}
  phonemizers: {sung.Phonemizer}
  config: function(part: integer): Config
  note_phonemizer: function(config: Config, props: types.Meta): string
  find_singer: function(query: string): Singer
  sent_vpart: function(clip: integer): SentVpart
  phonemizing: function(clip: integer): boolean
  note_key: function(pos: integer, tone: integer): string
  find_phonemizers: function(query: string, part: integer): {sung.Phonemizer}
end

local record Audition
  play: function(part: integer, pitch: integer, lyric: string, ms: number): string
end

local record Picker
  open: function(self: Picker, part: integer)
end

local utau = package.loaded["utau"] as Utau

--- The ticks of OpenUtau in a beat.
local TICKS = 480

--- The state of a phrase of the engine as the ruler row `sung` shows it.
local STATES: {integer: SungState} = {
  [0] = "waiting",
  [1] = "rendering",
  [2] = "draft",
  [3] = "sung",
  [4] = "failed",
}

local function round(x: number): integer
  return math.floor(x + 0.5)
end

--- The voice of the part: its singer, or that it has none yet.
local function name(part: integer): string
  local config = utau.config(part)
  local singer = config.singer and utau.find_singer(config.singer)
  return singer and singer.name or config.singer or "no singer yet"
end

--- The phrases of the part of `clip` that touch the clip, in beats of the
--- clip. A phrase that the user made silent says so.
local function phrases(clip: types.Clip): {SungPhrase}
  local layout = utau.layouts[tostring(clip.part)]
  local received = utau.received[tostring(clip.part)] or {}
  local out: {SungPhrase} = {}
  for _, p in ipairs(layout and layout.phrases or {}) do
    local from = paw.tempo.seconds_to_beats(p.start) - clip.start
    local to = paw.tempo.seconds_to_beats(p.stop) - clip.start
    if to > 0 and from < clip.length then
      local state = STATES[p.state] or "waiting"
      local message: string
      if state == "sung" and received[p.hash] and received[p.hash].silent then
        message = utau.SILENT
      end
      out[#out + 1] = {from = from, to = to, state = state, message = message}
    end
  end
  return out
end

--- The phonemes that the engine sang for `note` of `clip`, in ticks of
--- paw from the start of the note, and true while the engine works on
--- them.
local function phonemes_of(note: types.Note, clip: types.Clip): {Phoneme}, boolean
  local ready = utau.engine.state == "ready"
  local vpart = utau.sent_vpart(clip.id)
  local pos = round(note.start * TICKS)
  local id = vpart and vpart.ids[utau.note_key(pos, note.pitch)]
  local got = utau.phonemes[clip.id]
  local list = id and got and got.notes[id]
  if not list then
    return {}, ready and vpart ~= nil
  end
  local out: {Phoneme} = {}
  for i, p in ipairs(list) do
    out[i] = {phoneme = p.phoneme ~= "" and p.phoneme or p.alias, tick = sung.ticks(p.start - pos)}
  end
  return out, ready and utau.phonemizing(clip.id)
end

--- The language that the phonemizer of `note` writes before the names of
--- its phonemes (`it/` in `it/a`), or nil when it names no language.
local function language_of(note: types.Note, clip: types.Clip): string
  local meta = note.meta as NoteMeta
  local id = utau.note_phonemizer(utau.config(clip.part), meta and meta.utau or {})
  for _, p in ipairs(utau.phonemizers) do
    if p.id == id and p.language and p.language ~= "" then
      return p.language:lower() .. "/"
    end
  end
  return nil
end

--- The name of a phoneme without the language of the phonemizer of its
--- note: `a` for `it/a`. A phoneme of another language keeps its name.
local function short(phoneme: string, note: types.Note, clip: types.Clip): string
  local language = phoneme:find("/", 1, true) and language_of(note, clip)
  if language and phoneme:sub(1, #language) == language then
    return phoneme:sub(#language + 1)
  end
  return phoneme
end

--- The name that the voice gives a typed phoneme: with the language, when
--- the voice names the phonemes of the clip with it. The breath `AP` and
--- the rest `SP` have none.
local function full(typed: string, note: types.Note, clip: types.Clip): string
  local got = utau.phonemes[clip.id]
  local language = got and language_of(note, clip)
  if not language or typed:find("/", 1, true) or typed == "AP" or typed == "SP" then
    return typed
  end
  for _, list in pairs(got.notes) do
    for _, p in ipairs(list) do
      if p.phoneme:sub(1, #language) == language then
        return language .. typed
      end
    end
  end
  return typed
end

--- Sing the part of `clip` again from the start, with no audio of before.
local function sing_again(clip: integer): boolean, string
  local state = utau.engine.state
  if state ~= "ready" then
    return false, "the engine is " .. tostring(state)
  end
  utau.sing_again(paw.api.clip_get(clip).part)
  return true
end

--- Sing one note of `clip` (or a soft tone without the engine).
local function audition(clip: integer, note: types.Note)
  local c = paw.api.clip_get(clip)
  local at = c.start + note.start
  local ms = (paw.api.tempo_seconds(at + note.length) - paw.api.tempo_seconds(at)) * 1000
  local lyric = sung.lyrics({{start = 0, length = 1, lyric = note.lyric, mode = "syllables"}}, 0, "")[1]
  if lyric == "" or sung.continues(lyric) then
    lyric = nil
  end
  local audition_module = package.loaded["utau.audition"] as Audition
  audition_module.play(c.part, note.pitch, lyric, ms)
end

--- Choose the singer of the part from the list of the engine's singers.
local function choose(part: integer)
  local picker = package.loaded["utau.singer_picker"] as Picker
  picker:open(part)
end

--- The pitch that the engine sang from and to beats of `clip`, as points
--- `{beat, pitch}`.
local function pitch_line(clip: types.Clip, from: number, to: number): {{number}}
  local got = utau.pitch[clip.id]
  local out: {{number}} = {}
  if not got then
    return out
  end
  local step = got.step
  local tick = (round(from * TICKS) // step) * step
  local last = round(to * TICKS)
  while tick <= last do
    local cents = got.ticks[tick]
    if cents then
      out[#out + 1] = {tick / TICKS, cents / 100}
    end
    tick = tick + step
  end
  return out
end

--- The ids of the phonemizers that the engine lists, for the field `po`.
local function phonemizers(): {string}
  local out: {string} = {}
  for i, p in ipairs(utau.phonemizers) do
    out[i] = p.id
  end
  return out
end

--- The ids of the phonemizers that a typed text means for `po`.
local function find_phonemizers(part: integer, text: string): {string}
  local out: {string} = {}
  for i, p in ipairs(utau.find_phonemizers(text, part)) do
    out[i] = p.id
  end
  return out
end

local M: SingerKind = {
  meta = "utau",
  switch = "vb",
  voices = 1,
  controls = {
    {key = "tu", kind = "value", unit = "c", range = {-1200, 1200}, step = 1, default = 0},
    {
      key = "vb",
      kind = "record",
      toggle = "on",
      fields = {
        length = "%",
        period = "ms",
        depth = "c",
        ["in"] = "%",
        out = "%",
        shift = "%",
        drift = "%",
        volume = "%",
      },
    },
    {key = "po", kind = "choice", choices = phonemizers, find = find_phonemizers},
    {key = "ph", kind = "phonemes", of = phonemes_of, short = short, full = full},
    {key = "pitd", kind = "param", param = "pitd"},
    {key = "dyn", kind = "param", param = "dyn"},
  },
  name = name,
  phrases = phrases,
  sing_again = sing_again,
  audition = audition,
  choose = choose,
  pitch_line = pitch_line,
}

return M
