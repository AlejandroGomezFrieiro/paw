--- What the notes of a vocal part cannot sing, as diagnostics of their
--- clips (namespace `utau`): a lyric in a language that the phonemizer of
--- the note does not read, a phoneme that the voicebank does not have, and
--- a note that the phonemizer gives no phonemes. The diagnostics mark the
--- notes in the piano roll and go into the Problems list. A part that gets
--- more problems says so in a message.
local type DiagnosticModule = require("paw.diagnostic")
local type types = require("paw.types")
local sung = require("utau.sung")
local vowels = require("utau.vowels")

local type Published = DiagnosticModule.Published

local record EnginePhoneme
  phoneme: string
  alias: string
  flags: integer
end

--- The phonemes of a clip as the engine sang them. `refused` gives the
--- reason of each note that the phonemizer refused.
local record ClipPhonemes
  notes: {integer: {EnginePhoneme}}
  fallback: {integer: boolean}
  refused: {integer: string}
end

local record SentNote
  id: integer
  payload: string
  offsets: {sung.Override}
end

local record SentVpart
  notes: {SentNote}
end

local record Config
  singer: string
  phonemizer: string
end

local record Singer
  name: string
  phonemizer: string
end

local record Vocal
  part: integer
end

--- The part of the module `utau` that the problems read.
local record Utau
  phonemizers: {sung.Phonemizer}
  phonemes: {integer: ClipPhonemes}
  config: function(part: integer): Config
  frozen: function(part: integer): boolean
  configure: function(part: integer, changes: {string: string})
  find_singer: function(query: string): Singer
  sent_vpart: function(clip: integer): SentVpart
  phonemizing: function(clip: integer): boolean
  vocal_parts: function(): {Vocal}
  note_phonemizer: function(config: Config, props: {string: string}): string
  phonemizer_of: function(part: integer): string
  silent_notes: function(clip: integer): {integer}
  SILENT: string
end

local record Payload
  ly: string
end

local record NoteMeta
  utau: {string: string}
end

local record Kana
  to_hiragana: function(romaji: string): string
end

local record Msgpack
  decode: function(bytes: string, at: integer): Payload
end

local record M
  namespace: string
  refresh: function()
end

M.namespace = "utau"

--- The phoneme flag of the engine for a phoneme that the voicebank does
--- not have (`PhonemeFlags.Error` of the protocol).
local PHONEME_ERROR = 1

--- The words for a lyric whose letters tell no one language.
local LETTERS: {string: string} = {LATIN = "in Latin letters", CJK = "in Chinese characters"}

--- For each language of a phonemizer, the lyrics that it cannot read.
--- A lyric in romaji reads in Japanese and in the languages of Latin
--- letters, and pinyin is Latin letters, so a Chinese phonemizer reads
--- Latin letters too.
local CANNOT_READ: {string: {string: boolean}} = {
  JA = {LATIN = true, KO = true},
  ZH = {JA = true, KO = true},
  KO = {JA = true, LATIN = true},
}
local LETTERS_CANNOT_READ: {string: boolean} = {JA = true, KO = true, CJK = true}

local utau = package.loaded["utau"] as Utau
local kana = (require as function(string): Kana)("utau.kana")
local mp = (require as function(string): Msgpack)("utau.msgpack")

--- The language of a lyric of paw: `JA` (kana), `KO` (hangul), `CJK`
--- (Chinese characters), `ROMAJI` (Latin letters that read as kana),
--- `LATIN` (also with the accents and the `ñ` of Latin-1, as `zón`), or
--- nil for a lyric that tells no language (a hold, a rest, a
--- phoneme in `[ ]`, no lyric).
local function lyric_language(lyric: string): string
  if not lyric or lyric == "" or lyric:find("^%[") or lyric:find("^[%-%+_]+$") or lyric == "R" or lyric == "r" then
    return nil
  end
  local lead, second = lyric:byte(1), lyric:byte(2)
  if lead == 0xE3 and second and second >= 0x81 and second <= 0x83 then
    return "JA"
  end
  if lead and lead >= 0xEA and lead <= 0xED then
    return "KO"
  end
  if lead and lead >= 0xE4 and lead <= 0xE9 then
    return "CJK"
  end
  local letters = lyric:gsub("[%-_']", ""):lower()
  local latin = letters:gsub("\195[\128-\191]", "a")
  if not latin:find("^%a+$") then
    return nil
  end
  if kana.to_hiragana(letters) then
    return "ROMAJI"
  end
  return "LATIN"
end

--- Whether a phonemizer of `language` cannot read a lyric of `lyric`.
local function cannot_read(language: string, lyric: string): boolean
  if not language or not lyric or lyric == "ROMAJI" then
    return false
  end
  local list = CANNOT_READ[language]
  if list then
    return list[lyric] == true
  end
  return LETTERS_CANNOT_READ[lyric] == true
end

--- A phonemizer that the engine lists in the family of `id` that reads
--- `language`, or nil.
local function phonemizer_for(id: string, language: string): sung.Phonemizer
  local want = language == "LATIN" and "EN" or language
  for _, p in ipairs(utau.phonemizers) do
    if sung.family(p.id) == sung.family(id) and sung.language(p.id, utau.phonemizers) == want then
      return p
    end
  end
end

local function quoted(lyric: string): string
  return "`" .. lyric .. "`"
end

--- A diagnostic of a lyric that the phonemizer `id` cannot read, with the
--- fix that gives the part a phonemizer of the same family that reads it.
local function wrong_language(
  part: integer, place: integer, lyric: string, id: string, reads: string, is: string
): Published
  local fixes: {DiagnosticModule.Fix} = {}
  local other = phonemizer_for(id, is)
  local po = other and sung.short_name(other.id) or sung.language_name(is == "LATIN" and "EN" or is)
  if other then
    fixes[1] = {
      title = "Sing the part with the phonemizer " .. (other.name ~= "" and other.name or other.id),
      apply = function() utau.configure(part, {phonemizer = other.id}) end,
    }
  end
  return {
    notes = {place},
    severity = "warning",
    rule = "lyric-language",
    source = "utau",
    message = string.format(
      "%s is %s, and the phonemizer reads %s: select its notes and type `:note.set po=%s`, or `:utau.phonemizer` for the part",
      quoted(lyric),
      LETTERS[is] or sung.language_name(is),
      sung.language_name(reads),
      po
    ),
    fixes = fixes,
  }
end

--- The phonemes of a list as text: `ja/w ja/e`.
local function names(list: {EnginePhoneme}): string
  local out: {string} = {}
  for i, p in ipairs(list) do
    out[i] = p.phoneme ~= "" and p.phoneme or p.alias
  end
  return table.concat(out, " ")
end

local function has_error(list: {EnginePhoneme}): boolean
  for _, p in ipairs(list) do
    if (p.flags or 0) % 2 == PHONEME_ERROR then
      return true
    end
  end
  return false
end

--- Whether a note sent to the engine goes on with the note before it
--- (`+`, `+~`), so that it has no phonemes of its own.
local function goes_on(note: SentNote): boolean
  local ok, decoded = pcall(mp.decode, note.payload, 1) as (boolean, Payload)
  return ok and decoded and sung.continues(decoded.ly or "")
end

--- The diagnostic of a note whose own phonemizer the engine does not
--- know, so that the phonemizer of the part sang it.
local function fallback_problem(part: integer, place: integer, lyric: string, asked: string): Published
  local sang = sung.display_name(utau.phonemizer_of(part), utau.phonemizers)
  local wanted = sung.display_name(asked, utau.phonemizers)
  return {
    notes = {place},
    severity = "warning",
    rule = "phonemizer",
    source = "utau",
    message = string.format(
      "%s asks for %s and sings with %s: the engine does not know %s", lyric, wanted, sang, wanted
    ),
  }
end

--- The diagnostic of the note at `place`, whose lyric the phonemizer refused
--- for `reason`: the note is silent, and a render that hears it stops.
local function refused_problem(place: integer, lyric: string, reason: string): Published
  return {
    notes = {place},
    severity = "error",
    rule = "phonemes",
    source = "utau",
    message = string.format(
      "%s is silent, the phonemizer refuses it (%s): change the lyric, or choose another phonemizer with `:utau.phonemizer`",
      lyric,
      reason
    ),
  }
end

--- The diagnostics of the phrases of `clip` that the user made silent, each
--- at its first note. They tell a fact, not a problem.
local function silent_problems(clip: integer, notes: {types.Note}, out: {Published})
  for _, place in ipairs(utau.silent_notes(clip)) do
    local note = notes[place]
    if note then
      out[#out + 1] = {
        notes = {place},
        severity = "info",
        rule = "silent",
        source = "utau",
        message = string.format(
          "the phrase from %s on is %s",
          quoted(note.lyric ~= nil and note.lyric ~= "" and note.lyric or "a"),
          utau.SILENT
        ),
      }
    end
  end
end

--- The diagnostics of the phonemes that the engine sang for `clip`. A
--- note in `flagged` has a problem already, and gets one more only when
--- the phonemizer refused it.
local function phoneme_problems(
  part: integer, clip: integer, notes: {types.Note}, flagged: {integer: boolean}, singer: string, out: {Published}
)
  local got = utau.phonemes[clip]
  local vpart = utau.sent_vpart(clip)
  if not got or not vpart or utau.phonemizing(clip) then
    return
  end
  for _, sent in ipairs(vpart.notes) do
    local list = got.notes[sent.id]
    local note = notes[sent.id]
    local lyric = quoted(note and note.lyric ~= nil and note.lyric ~= "" and note.lyric or "a")
    local refused = got.refused and got.refused[sent.id]
    if note and refused then
      out[#out + 1] = refused_problem(sent.id, lyric, refused)
    elseif list and note and not flagged[sent.id] then
      local meta = note.meta as NoteMeta
      local message: string
      if got.fallback and got.fallback[sent.id] then
        out[#out + 1] = fallback_problem(part, sent.id, lyric, meta and meta.utau and meta.utau.po or "")
      elseif #list == 0 and not goes_on(sent) then
        message = lyric .. " sings nothing: the phonemizer gives it no phonemes"
      elseif has_error(list) then
        message = string.format("%s sings `%s`, which %s does not have", lyric, names(list), singer)
      end
      if message then
        out[#out + 1] = {
          notes = {sent.id},
          severity = "warning",
          rule = "phonemes",
          source = "utau",
          message = message,
        }
      end
    end
  end
end

--- The texts that a note and the notes that go on with it sing, each with
--- the place of its note, and the phonemes that sing them. `clear` is false
--- when the user wrote phonemes on one of the notes, or one has a problem.
local record Sung
  texts: {string}
  places: {integer}
  phonemes: {EnginePhoneme}
  clear: boolean
end

--- What the engine sings for the notes of `vpart`, group by group.
local function groups_of(notes: {types.Note}, vpart: SentVpart, got: ClipPhonemes, flagged: {integer: boolean}): {Sung}
  local out: {Sung} = {}
  for _, sent in ipairs(vpart.notes) do
    local note = notes[sent.id]
    if #out == 0 or not goes_on(sent) then
      out[#out + 1] = {texts = {}, places = {}, phonemes = {}, clear = true}
    end
    local group = out[#out]
    local lyric = note and note.lyric or ""
    local list = got.notes[sent.id] or {}
    for _, p in ipairs(list) do
      group.phonemes[#group.phonemes + 1] = p
    end
    for _, o in ipairs(sent.offsets or {}) do
      group.clear = group.clear and o.phoneme == nil
    end
    group.clear = group.clear and not flagged[sent.id] and not lyric:find("[", 1, true) and not has_error(list)
    for text in lyric:gmatch("[^_%-]+") do
      group.texts[#group.texts + 1] = text
      group.places[#group.places + 1] = sent.id
    end
  end
  return out
end

--- The diagnostics of the vowels of the lyrics that no phoneme sings, each
--- at its note, for the phonemizers whose phonemes are single sounds
--- (`sung.apart`).
local function vowel_problems(
  config: Config, clip: integer, notes: {types.Note}, flagged: {integer: boolean}, out: {Published}
)
  local got = utau.phonemes[clip]
  local vpart = utau.sent_vpart(clip)
  if not got or not vpart or utau.phonemizing(clip) then
    return
  end
  for _, group in ipairs(groups_of(notes, vpart, got, flagged)) do
    local first = notes[group.places[1]]
    local meta = first and first.meta as NoteMeta
    local id = first and utau.note_phonemizer(config, meta and meta.utau or {})
    if first and group.clear and #group.phonemes > 0 and sung.apart(id, utau.phonemizers) then
      local sounds: {string} = {}
      for i, p in ipairs(group.phonemes) do
        sounds[i] = p.phoneme
      end
      for _, lost in ipairs(vowels.lost(group.texts, sounds, sung.language(id, utau.phonemizers))) do
        local place = group.places[lost.index]
        out[#out + 1] = {
          notes = {place},
          severity = "warning",
          rule = "vowel",
          source = "utau",
          message = string.format(
            "no phoneme sings the `%s` of %s (the phonemes are `%s`): write its phonemes after the lyric, for example %s",
            lost.vowel,
            quoted(notes[place].lyric),
            names(group.phonemes),
            quoted("no_ad[n o a d]")
          ),
        }
      end
    end
  end
end

--- A word of a clip in Latin letters: its syllables joined, and the
--- place of its first note.
local record Word
  text: string
  place: integer
end

--- The words of `notes` in Latin letters, in order: a syllable that ends
--- in `-` goes on at the next note.
local function latin_words(notes: {types.Note}): {Word}
  local out: {Word} = {}
  local open: Word
  for place, note in ipairs(notes) do
    local is = lyric_language(note.lyric)
    if is == "LATIN" or is == "ROMAJI" then
      local syllable = note.lyric:gsub("%-$", "")
      if open then
        open.text = open.text .. syllable
      else
        open = {text = syllable, place = place}
        out[#out + 1] = open
      end
      if note.lyric:sub(-1) ~= "-" then
        open = nil
      end
    else
      open = nil
    end
  end
  return out
end

--- The languages whose phonemizers read words in Latin letters.
local READS_LATIN: {string: boolean} = {EN = true, ES = true}

--- The diagnostics of the words of a clip whose language (`sung.latin_language`)
--- is not the language of the phonemizer of their notes, for the notes that
--- are not in `flagged` yet: only the words that are of that language by
--- themselves, as a clip mixes languages. The words that one phonemizer
--- sings tell their language apart from the words of another: the
--- phonemizer of the first note of a word sings it.
local function word_problems(
  part: integer, config: Config, notes: {types.Note}, flagged: {integer: boolean}, out: {Published}
)
  local groups: {string: {Word}} = {}
  local order: {string} = {}
  for _, w in ipairs(latin_words(notes)) do
    local meta = notes[w.place].meta as NoteMeta
    local id = utau.note_phonemizer(config, meta and meta.utau or {})
    if not groups[id] then
      groups[id] = {}
      order[#order + 1] = id
    end
    table.insert(groups[id], w)
  end
  for _, id in ipairs(order) do
    local texts: {string} = {}
    for i, w in ipairs(groups[id]) do
      texts[i] = w.text
    end
    local is = sung.latin_language(texts)
    local reads = sung.language(id, utau.phonemizers)
    if is and READS_LATIN[reads] and reads ~= is then
      for _, w in ipairs(groups[id]) do
        if not flagged[w.place] and sung.word_language(w.text) == is then
          out[#out + 1] = wrong_language(part, w.place, w.text, id, reads, is)
          flagged[w.place] = true
        end
      end
    end
  end
end

--- The diagnostics of one vocal clip of `part`.
local function clip_problems(part: integer, config: Config, clip: integer): {Published}
  local out: {Published} = {}
  local flagged: {integer: boolean} = {}
  local notes = paw.api.clip_notes(clip)
  for place, note in ipairs(notes) do
    local meta = note.meta as NoteMeta
    local props = meta and meta.utau or {}
    local id = utau.note_phonemizer(config, props)
    local reads = sung.language(id, utau.phonemizers)
    local is = lyric_language(note.lyric)
    if cannot_read(reads, is) then
      out[#out + 1] = wrong_language(part, place, note.lyric, id, reads, is)
      flagged[place] = true
    end
  end
  word_problems(part, config, notes, flagged, out)
  local singer = config.singer and utau.find_singer(config.singer)
  phoneme_problems(part, clip, notes, flagged, singer and singer.name or "the voicebank", out)
  vowel_problems(config, clip, notes, flagged, out)
  silent_problems(clip, notes, out)
  return out
end

--- A text that is the same for the same diagnostics, to publish a clip
--- only when its problems change.
local function key_of(list: {Published}): string
  local out: {string} = {}
  for i, d in ipairs(list) do
    out[i] = tostring(d.notes[1]) .. ":" .. d.message
  end
  return table.concat(out, "\n")
end

--- What the problems of a clip are made from. A clip whose inputs are
--- the same as at the last refresh keeps its problems, and its notes are
--- not read again.
local record Inputs
  stamp: integer
  singer: string
  phonemizer: string
  voicebank: Singer
  phonemizers: {sung.Phonemizer}
  phonemes: ClipPhonemes
  sent: boolean
  phonemizing: boolean
  silent: string
end

local function inputs_of(config: Config, clip: types.Clip): Inputs
  local id = clip.id
  return {
    stamp = clip.stamp,
    singer = config.singer,
    phonemizer = config.phonemizer,
    voicebank = config.singer and utau.find_singer(config.singer),
    phonemizers = utau.phonemizers,
    phonemes = utau.phonemes[id],
    sent = utau.sent_vpart(id) ~= nil,
    phonemizing = utau.phonemizing(id),
    silent = table.concat(utau.silent_notes(id), " "),
  }
end

local function same_inputs(a: Inputs, b: Inputs): boolean
  return a.stamp == b.stamp
    and a.singer == b.singer
    and a.phonemizer == b.phonemizer
    and a.voicebank == b.voicebank
    and a.phonemizers == b.phonemizers
    and a.phonemes == b.phonemes
    and a.sent == b.sent
    and a.phonemizing == b.phonemizing
    and a.silent == b.silent
end

--- The problems of a clip at the last refresh, and what they were made from.
local record Made
  inputs: Inputs
  list: {Published}
end

--- The problems of each clip at the last refresh, by clip id.
local made: {integer: Made} = {}
--- The diagnostics of each clip as they were published, by clip id.
local published: {integer: string} = {}
--- The count of problems that a message told for each part.
local told: {integer: integer} = {}

--- Say when a part has more problems than a message told, and when the
--- last of them is gone. While `busy`, the engine still works on the
--- phonemes of the part, so that fewer problems tell nothing yet.
local function tell(part: integer, count: integer, first: Published, busy: boolean)
  local before = told[part] or 0
  if busy and count <= before then
    return
  end
  told[part] = count
  if count == 0 and before > 0 then
    paw.notify(string.format("utau: %s: each note can be sung now", paw.api.part_get(part).name))
    return
  end
  if count <= before then
    return
  end
  local name = paw.api.part_get(part).name
  paw.notify(
    string.format(
      "utau: %s: %d %s cannot be sung (%s). ]q goes to %s",
      name,
      count,
      count == 1 and "note" or "notes",
      first.message,
      count == 1 and "it" or "them"
    ),
    "warn"
  )
end

--- Publish the problems of every vocal part that is not frozen, and say
--- when a part has more than before. Only the clips whose notes, voice,
--- phonemizers or phonemes changed are read again.
function M.refresh()
  local seen: {integer: boolean} = {}
  for _, vocal in ipairs(utau.vocal_parts()) do
    local config = utau.config(vocal.part)
    local count = 0
    local first: Published
    local busy = false
    if utau.frozen(vocal.part) then
      told[vocal.part] = nil
    else
      for _, clip in ipairs(paw.api.clip_list(vocal.part)) do
        if clip.kind == "midi" then
          seen[clip.id] = true
          local inputs = inputs_of(config, clip)
          local last = made[clip.id]
          local list = last and same_inputs(last.inputs, inputs) and last.list
          if not list then
            list = clip_problems(vocal.part, config, clip.id)
            made[clip.id] = {inputs = inputs, list = list}
          end
          local key = key_of(list)
          if published[clip.id] ~= key then
            published[clip.id] = key
            paw.diagnostic.set(M.namespace, clip.id, list)
          end
          busy = busy or inputs.phonemizing
          for _, problem in ipairs(list) do
            if problem.severity ~= "info" then
              count = count + 1
              first = first or problem
            end
          end
        end
      end
      tell(vocal.part, count, first, busy)
    end
  end
  for clip in pairs(published) do
    if not seen[clip] then
      published[clip] = nil
      made[clip] = nil
      paw.diagnostic.reset(M.namespace, clip)
    end
  end
end

return M
