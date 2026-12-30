--- The vowels of a lyric in Latin or Cyrillic letters, and the vowels
--- among the phonemes of a voice.
---
--- OpenUtau writes a word once, on its first note, and a `+` on each other
--- note takes the next syllable. paw writes each syllable on its note, so
--- an import splits the word (`M.spread`). The problems of a clip compare
--- the vowels that a note shows with the phonemes that sing (`M.lost`).
local record M
  --- A vowel of the text that no phoneme sings: the index of its text in
  --- the list, and the vowel.
  record Lost
    index: integer
    vowel: string
  end
end

--- Each letter that writes a vowel, with the plain vowel under its accent.
local PLAIN: {string: string} = {}
for plain, letters in pairs(
  {
    a = "a à á â ã ä å ā ă ą а я",
    e = "e è é ê ë ē ė ę ě э е ё є",
    i = "i ì í î ï ī į и і ї",
    o = "o ò ó ô õ ö ø ō ő œ о",
    u = "u ù ú û ü ū ů ű у ю",
    y = "ы",
  } as {string: string}
) do
  for letter in letters:gmatch("%S+") do
    PLAIN[letter] = plain
  end
end

--- A run of vowels of a word: its first and its last byte.
local record Run
  from: integer
  to: integer
end

--- The characters of `text` in lower case, with their first bytes.
local function characters(text: string): {string}, {integer}
  local out: {string} = {}
  local at: {integer} = {}
  local lower = text:lower()
  for from in utf8.codes(lower) do
    out[#out + 1] = lower:sub(from, utf8.offset(lower, 2, from) - 1)
    at[#at + 1] = from
  end
  at[#at + 1] = #text + 1
  return out, at
end

--- The runs of vowels of `text`. A `y` counts where no vowel is beside
--- it, as in `ny- lon`.
local function runs(text: string): {Run}
  local out: {Run} = {}
  local list, at = characters(text)
  local open = false
  for i, c in ipairs(list) do
    local alone = c == "y" and i > 1 and not PLAIN[list[i - 1]] and not PLAIN[list[i + 1] or ""]
    local vowel = PLAIN[c] ~= nil or alone
    if vowel and not open then
      out[#out + 1] = {from = at[i], to = at[i + 1] - 1}
    elseif vowel then
      out[#out].to = at[i + 1] - 1
    end
    open = vowel
  end
  return out
end

--- The languages where an `e` at the end of a word is silent (`love`).
local SILENT_E: {string: boolean} = {EN = true, FR = true}

--- Whether the last vowel of `word` is a silent `e`, as in `love`, `times`
--- and `loved`, and not as in `little`, `wanted` and `houses`.
local function ends_silent(word: string, last: Run): boolean
  local lower = word:lower()
  local before, ending = lower:sub(1, last.from - 1), lower:sub(last.from):match("^e([sd]?)%p*$")
  if not ending or before:find("[^aeiouy]l$") then
    return false
  elseif ending == "s" then
    return not before:find("[szxcg]$") and not before:find("[sc]h$")
  end
  return ending == "" or not before:find("[td]$")
end

--- `word` over `count` notes, one syllable on each, with `-` at the end of
--- a syllable whose word goes on. A note that no syllable is left for
--- holds the vowel (`-`):
---   vowels.spread("twinkle", 3)   --> { "twin-", "kle", "-" }
--- The consonant before a vowel goes with it, and more of them stay with
--- the vowel before, up to the first. An `h` stays with its consonant
--- (`mo- ther`). `language` is the language of the word (`EN`), or nil. A
--- silent `e` at the end makes no syllable, and a word of no known language
--- can have one:
---   vowels.spread("love", 2, "EN")    --> { "love", "-" }
---   vowels.spread("amore", 3, "IT")   --> { "a-", "mo-", "re" }
function M.spread(word: string, count: integer, language: string): {string}
  local out: {string} = {}
  local found: {Run} = {}
  if not word:find("[", 1, true) then
    found = runs(word)
  end
  if #found > 1 and (not language or SILENT_E[language]) and ends_silent(word, found[#found]) then
    found[#found] = nil
  end
  local from = 1
  for i = 1, math.min(count, #found) - 1 do
    local consonants, at = characters(word:sub(found[i].to + 1, found[i + 1].from - 1))
    local kept = #consonants > 1 and consonants[2] ~= "h" and 1 or 0
    local cut = found[i].to + at[kept + 1]
    out[i] = word:sub(from, cut - 1) .. "-"
    from = cut
  end
  out[#out + 1] = word:sub(from)
  for i = #out + 1, count do
    out[i] = "-"
  end
  return out
end

--- The vowels of a syllable, as plain letters: the first one, the ones that
--- it starts and ends with (an `h` before the first is silent), and whether
--- all of them can be a glide (`i` or `u`, as in `mi_a`).
local record Edges
  first: string
  starts: string
  ends: string
  glides: boolean
end

local function edges(text: string): Edges
  local list = characters((text:gsub("%p", "")))
  local out: Edges = {glides = true}
  out.starts = PLAIN[list[1] == "h" and list[2] or list[1]]
  out.ends = PLAIN[list[#list]]
  for _, c in ipairs(list) do
    local vowel = PLAIN[c]
    out.first = out.first or vowel
    out.glides = out.glides and (not vowel or vowel == "i" or vowel == "u")
  end
  return out
end

--- Whether the syllable `now` can sing its vowel in the vowel of a neighbour:
--- the same vowel after it (`la_al`), or an `i` or `u` beside another vowel
--- (`mi_a`, `gli_oc-`).
local function joins(before: Edges, now: Edges, after: Edges): boolean
  local left = before and now.starts and before.ends
  local right = after and now.ends and after.starts
  return left == now.first and left ~= nil or now.glides and (left or right) ~= nil
end

--- The vowel that the phoneme `name` sings, as a plain letter or the sign
--- of a vowel that no letter writes, or nil for a consonant. The language
--- before a `/` (`it/a`) is not of the sound.
local function sounded(name: string): string
  local sound = name:gsub("^.*/", "")
  if sound == "AP" or sound == "SP" then
    return nil
  end
  local lead = characters(sound)[1] or ""
  return PLAIN[lead] or lead:match("^[y@{&269\128-\255]")
end

--- The languages whose letters tell the vowels that sing: each syllable of a
--- lyric has one. In the others a syllable can have none (`lit- tle`).
local LETTERS_TELL: {string: boolean} = {IT = true, ES = true}

--- The vowels of `texts` (the syllables of a word, and the words that share
--- a note, in order) in the language `language` that no phoneme of `phonemes`
--- sings: one for each vowel that the phonemes are short of. The vowels that a
--- phoneme has by its letter are not lost. None in a language whose letters do
--- not tell the vowels.
function M.lost(texts: {string}, phonemes: {string}, language: string): {M.Lost}
  local missing: {M.Lost} = {}
  if not LETTERS_TELL[language] then
    return missing
  end
  local sung: {string} = {}
  for _, name in ipairs(phonemes) do
    sung[#sung + 1] = sounded(name)
  end
  local list: {Edges} = {}
  for i, text in ipairs(texts) do
    list[i] = edges(text)
  end
  local short = -#sung
  local at = 1
  for index, now in ipairs(list) do
    if now.first and not joins(list[index - 1], now, list[index + 1]) then
      short = short + 1
      local found = at
      while sung[found] and sung[found] ~= now.first do
        found = found + 1
      end
      if sung[found] then
        at = found + 1
      else
        missing[#missing + 1] = {index = index, vowel = now.first}
      end
    end
  end
  for i = #missing, math.max(short, 0) + 1, -1 do
    missing[i] = nil
  end
  return missing
end

return M
