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
  --- `name` the name that OpenUtau shows, `tag` its short tag (`EN ARPA`).
  record Phonemizer
    id: string
    name: string
    tag: string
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
  {"Spanish", "ES"},
}

--- The English name of each language that OpenUtau has a phonemizer for.
local LANGUAGE_WORDS: {string: string} = {
  DE = "German",
  EN = "English",
  ES = "Spanish",
  FIL = "Filipino",
  FR = "French",
  IT = "Italian",
  JA = "Japanese",
  KO = "Korean",
  PL = "Polish",
  PT = "Portuguese",
  RU = "Russian",
  TH = "Thai",
  TR = "Turkish",
  VI = "Vietnamese",
  ZH = "Chinese",
}

local EPS = 1e-9

--- The English name of the language `code` (`M.language`), or the code.
function M.language_name(code: string): string
  return LANGUAGE_WORDS[code] or code
end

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

--- The name of the type of the phonemizer `id` without its namespace
--- (`DiffSingerSpanishPhonemizer`): one word, for a command to take.
function M.short_name(id: string): string
  return id:match("([^.]+)$") or id
end

--- The name that OpenUtau shows for the phonemizer `id` (its id or its
--- name) when the engine lists it in `list`, else its short name.
function M.display_name(id: string, list: {M.Phonemizer}): string
  for _, p in ipairs(list) do
    if (p.id == id or p.name == id) and p.name and p.name ~= "" then
      return p.name
    end
  end
  return id ~= "" and M.short_name(id) or "no phonemizer"
end

--- The namespace of the type of the phonemizer `id`: its family
--- (DiffSinger, the classic ones).
function M.family(id: string): string
  return id:match("^(.*)%.[^.]+$") or ""
end

--- The phonemizers of `list` that `query` names, in any case: the one
--- whose id, name, tag or short name is the query, else each whose id,
--- name or tag holds it. Of several, only those of the family of `prefer`
--- (the phonemizer that sings now), when that family has some.
function M.find(query: string, list: {M.Phonemizer}, prefer: string): {M.Phonemizer}
  local want = query:lower()
  local holding: {M.Phonemizer} = {}
  for _, p in ipairs(list) do
    local id, name, tag = p.id:lower(), (p.name or ""):lower(), (p.tag or ""):lower()
    if id == want or name == want or tag == want or M.short_name(id) == want then
      return {p}
    end
    if id:find(want, 1, true) or name:find(want, 1, true) or tag:find(want, 1, true) then
      holding[#holding + 1] = p
    end
  end
  if #holding < 2 or not prefer or prefer == "" then
    return holding
  end
  local same: {M.Phonemizer} = {}
  for _, p in ipairs(holding) do
    if M.family(p.id) == M.family(prefer) then
      same[#same + 1] = p
    end
  end
  return #same > 0 and same or holding
end

--- Short words that a lyric in one language of Latin letters has often,
--- and the other has not. A word of both, or of songs in both (`la`,
--- `mi`, `me`, `no`, `oh`, `yo`, `son`, `sin`), is in neither list.
local COMMON_WORDS: {string: {string: boolean}} = {
  EN = {},
  ES = {},
}
for word in ("the and you my is are be to of in it that this was with your for on all we love baby night"):gmatch(
  "%S+"
) do
  COMMON_WORDS.EN[word] = true
end
for word in (
  "el los las de que en una tu es por con se lo del te su para como mas pero noche amor corazon y soy eres somos "
  .. "estoy mar sol luna vida cielo siempre nunca quiero todo nada donde cuando hoy ayer"
):gmatch("%S+") do
  COMMON_WORDS.ES[word] = true
end

--- Letters that a word in Spanish has, and few English words have: an
--- accent, and the letters of `SPANISH_MARKS`. A name or a word that
--- English took (`café`) has them too.
local SPANISH_LETTERS = {"á", "é", "í", "ó", "ú", "ü"}

--- Letters that only Spanish has: `ñ` and the marks that open a question
--- or an exclamation. A word with one counts as two words of Spanish.
local SPANISH_MARKS = {"ñ", "¿", "¡"}

--- Ends of Spanish words that English words of four letters or more do
--- not have, and the fewest letters of a word that one counts in.
local SPANISH_ENDS: {{string, integer}} = {
  {"mos", 4},
  {"cion", 5},
  {"dad", 4},
  {"ando", 5},
  {"iendo", 6},
  {"ea", 5},
}

--- Groups of letters that English words have and Spanish words do not.
local ENGLISH_LETTERS = {"th", "sh", "w", "k", "ck", "ee", "oo"}

--- The fewest words of one language that make a verdict.
local MIN_WORDS = 2

--- The points that one word gives each language: at most one each, and
--- two for Spanish to a word with a letter of `SPANISH_MARKS`.
local function word_points(word: string): number, number
  local en: number = 0
  local es: number = 0
  for _, letter in ipairs(SPANISH_LETTERS) do
    if word:find(letter, 1, true) then
      es = 1
    end
  end
  for _, letter in ipairs(SPANISH_MARKS) do
    if word:find(letter, 1, true) then
      es = 2
    end
  end
  if COMMON_WORDS.ES[word] then
    es = math.max(es, 1)
  end
  for _, ending in ipairs(SPANISH_ENDS) do
    if #word >= ending[2] and word:sub(-#ending[1]) == ending[1] then
      es = math.max(es, 1)
    end
  end
  if COMMON_WORDS.EN[word] then
    en = 1
  end
  for _, group in ipairs(ENGLISH_LETTERS) do
    if word:find(group, 1, true) then
      en = 1
    end
  end
  return en, es
end

--- A word as the lists of this module hold it: lowercase, with no
--- punctuation.
local function bare_word(word: string): string
  return (word:lower():gsub("[%p]", ""))
end

--- The language that one word tells by itself, `EN` or `ES`, or nil when
--- the word tells none (`fade`) or both.
function M.word_language(word: string): string
  local en, es = word_points(bare_word(word))
  if (en > 0) == (es > 0) then
    return nil
  end
  return en > 0 and "EN" or "ES"
end

--- The language of a lyric of Latin letters from its words (each a whole
--- word, its syllables joined): `EN` or `ES`, or nil when the words do not
--- tell for sure. Each word counts once, and gives a language a point for a
--- common word of it or for its letters. A language is the answer when it
--- has `MIN_WORDS` points or more and the other has none. A doubt gives
--- nil.
function M.latin_language(words: {string}): string
  local points: {string: number} = {EN = 0, ES = 0}
  local seen: {string: boolean} = {}
  for _, word in ipairs(words) do
    local lower = bare_word(word)
    if not seen[lower] then
      seen[lower] = true
      local en, es = word_points(lower)
      points.EN, points.ES = points.EN + en, points.ES + es
    end
  end
  for _, pair in ipairs({{"EN", "ES"}, {"ES", "EN"}}) do
    if points[pair[1]] >= MIN_WORDS and points[pair[2]] == 0 then
      return pair[1]
    end
  end
  return nil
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
