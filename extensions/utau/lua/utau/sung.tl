--- What the engine sings for the notes of a vocal clip: the lyric of each
--- note in the form that its phonemizer reads, and the overrides of the
--- phonemes that the piano roll moved or typed.
---
--- A lyric of paw is one syllable with the marks of its word (`paw.lyrics`):
--- `twin-` goes on at the next note, `-` alone holds the vowel, `_` puts
--- two words on one note, and text in `[ ]` goes to the singer as it is.
--- OpenUtau's phonemizers read one of two forms:
---   words       a phonemizer that finds the phonemes of a whole word
---               (English, Spanish): the first note of a word gets the
---               word, and each other note of the word gets `+`
---   syllables   a phonemizer that reads one syllable on each note
---               (Japanese, Chinese, Korean): each note gets its syllable
--- In both forms a `-` alone becomes `+`, and a word does not go across a
--- phrase break: the syllables on each side are two words.
local record M
  enum Mode
    "words"
    "syllables"
  end

  --- A note as the payload reads it: its place in beats, its lyric of
  --- paw, and the mode of its phonemizer.
  record Note
    start: number
    length: number
    lyric: string
    mode: Mode
  end

  --- A phonemizer as the engine lists it: `id` is the name of its type,
  --- `name` the name that OpenUtau shows.
  record Phonemizer
    id: string
    name: string
    language: string
  end

  --- A phoneme of a note: its name and its start in ticks of paw from
  --- the start of the note.
  record Phoneme
    phoneme: string
    tick: integer
  end

  --- An override of OpenUtau for phoneme `index` (from 0) of a note: the
  --- phoneme to sing in its place, and how many ticks of OpenUtau (480
  --- to a beat) it starts after the place of the phonemizer.
  record Override
    index: integer
    phoneme: string
    offset: integer
  end
end

--- The ticks of paw in one tick of OpenUtau.
local TICK = paw.timegrid.TPQ // 480

--- The languages whose phonemizers read one syllable on each note.
local SYLLABLE_LANGUAGES: {string: boolean} = {JA = true, ZH = true, KO = true}

--- Words in the id of a phonemizer and its language, for a phonemizer
--- that the engine did not list.
local LANGUAGE_NAMES: {{string}} = {
  {"Japanese", "JA"},
  {"Chinese", "ZH"},
  {"Cantonese", "ZH"},
  {"Korean", "KO"},
  {"English", "EN"},
  {"Arpasing", "EN"},
}

local EPS = 1e-9

--- The language of the phonemizer `id` (its id or its name) in capitals:
--- the language that the engine lists for it in `list`, else the language
--- that its id names. Nil when neither tells.
function M.language(id: string, list: {M.Phonemizer}): string
  for _, p in ipairs(list) do
    if (p.id == id or p.name == id) and p.language and p.language ~= "" then
      return p.language:upper():match("^(%a+)")
    end
  end
  for _, pair in ipairs(LANGUAGE_NAMES) do
    if (id or ""):find(pair[1], 1, true) then
      return pair[2]
    end
  end
end

--- The mode of the phonemizer `id`: syllables for a language of
--- syllables (`M.language`), else words.
function M.mode(id: string, list: {M.Phonemizer}): M.Mode
  return SYLLABLE_LANGUAGES[M.language(id, list)] and "syllables" or "words"
end

local function is_hold(lyric: string): boolean
  return lyric == "-" or lyric == "+"
end

local function is_rest(lyric: string): boolean
  return lyric == "R" or lyric == "r"
end

local function goes_on(lyric: string): boolean
  return lyric:sub(-1) == "-"
end

--- The text that a syllable sings: no `-` at its end, and the two words of
--- a `_` sung as one.
local function bare(lyric: string): string
  return (lyric:gsub("%-$", ""):gsub("_", ""))
end

--- The notes of one word of a phrase, by their place in the list.
local record Word
  places: {integer}
  syllables: {string}
end

--- The lyric that the engine reads for each note of `notes` (in time
--- order), in the same order. A rest (`R`) stays, and a note with no
--- lyric sings `default`. A gap of more than `rest` beats is a phrase
--- break.
function M.lyrics(notes: {M.Note}, rest: number, default: string): {string}
  local out: {string} = {}
  local word: Word
  local function close()
    if not word then
      return
    end
    local first = word.places[1]
    if notes[first].mode == "words" then
      out[first] = table.concat(word.syllables)
      for i = 2, #word.places do
        out[word.places[i]] = "+"
      end
    else
      for i, place in ipairs(word.places) do
        out[place] = word.syllables[i]
      end
    end
    word = nil
  end
  local finish: number = -math.huge
  for i, note in ipairs(notes) do
    local lyric = note.lyric or ""
    if note.start - finish > rest + EPS then
      close()
    end
    finish = math.max(finish, note.start + note.length)
    if is_rest(lyric) then
      close()
      out[i] = lyric
    elseif is_hold(lyric) then
      out[i] = "+"
    elseif lyric == "" then
      close()
      out[i] = default
    else
      word = word or {places = {}, syllables = {}}
      word.places[#word.places + 1] = i
      word.syllables[#word.syllables + 1] = bare(lyric)
      if not goes_on(lyric) then
        close()
      end
    end
  end
  close()
  return out
end

--- The overrides that make the engine sing the phonemes `kept` of a note
--- (the phonemes that the piano roll keeps), when the phonemizer alone
--- sings `own`. A phoneme past the last of `own` changes its name only.
function M.overrides(kept: {M.Phoneme}, own: {M.Phoneme}): {M.Override}
  local out: {M.Override} = {}
  for k, p in ipairs(kept) do
    local base = own[k]
    local o: M.Override = {index = k - 1}
    if not base or p.phoneme ~= base.phoneme then
      o.phoneme = p.phoneme
    end
    if base then
      local offset = math.floor((p.tick - base.tick) / TICK + 0.5)
      o.offset = offset ~= 0 and offset or nil
    end
    if o.phoneme or o.offset then
      out[#out + 1] = o
    end
  end
  return out
end

--- Ticks of OpenUtau as ticks of paw.
function M.ticks(openutau: integer): integer
  return openutau * TICK
end

return M
