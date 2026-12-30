local api = require("paw.api")
local meta = require("paw.meta")
local type types = require("paw.types")
local type objects = require("paw.objects")

--- Lyrics as syllables, one on each note, in any language. A lyric is
--- the syllable that its note sings, with the marks of its word:
---   twin-kle        `twin-` and `kle`: a `-` at the end goes on at the next note
---   dón-de_es-tás   `dón-`, `de_es-` and `tás`: `_` puts two words on one note
---   la -            `la` and `-`: a `-` alone holds the vowel of the note before
---   read[r iy d]    text in `[ ]` goes to the singer as it is, spaces too
---   さくら          `さ`, `く` and `ら`: kana and other syllabic scripts give one
---                   character to each note, small kana with the one before
--- `split` and `join` change text to syllables and back, and `place` puts
--- syllables on the notes of a clip in time order. The syllables after the
--- last note wait in the clip's `meta.lyrics.waiting` for new notes.
local record M
  --- What `place` changes: the note at each place gets `lyric`.
  record Change
    index: integer
    lyric: string
  end

  --- The result of `place`: the changes of the notes, the syllables
  --- that wait for a note and whether they differ from the clip's, and
  --- the count of notes after the last syllable, which hold the vowel
  --- (`-`).
  record Placed
    changes: {Change}
    waiting: {string}
    waiting_changed: boolean
    held: integer
    syllables: integer
    notes: integer
  end
end

meta.define("lyrics", {title = "The syllables of a clip that wait for a note"})

--- A note's lyric as text shows it: `-` for a note with no lyric.
local HOLD = "-"

local PUNCTUATION_IN_KANA: {integer: boolean} = {[0x30A0] = true, [0x30FB] = true}

local function syllabic(cp: integer): boolean
  if PUNCTUATION_IN_KANA[cp] then
    return false
  end
  return (cp >= 0x3040 and cp <= 0x30FF)
    or (cp >= 0x3400 and cp <= 0x9FFF)
    or (cp >= 0xAC00 and cp <= 0xD7A3)
    or (cp >= 0xFF66 and cp <= 0xFF9F)
end

local JOINS_BEFORE: {integer: boolean} = {}
for _, cp in ipairs(
  {
    0x30FC,
    0x3099,
    0x309A,
    0x309B,
    0x309C,
    0xFF9E,
    0xFF9F,
    0x3041,
    0x3043,
    0x3045,
    0x3047,
    0x3049,
    0x3063,
    0x3083,
    0x3085,
    0x3087,
    0x308E,
    0x3095,
    0x3096,
    0x30A1,
    0x30A3,
    0x30A5,
    0x30A7,
    0x30A9,
    0x30C3,
    0x30E3,
    0x30E5,
    0x30E7,
    0x30EE,
    0x30F5,
    0x30F6,
    0xFF67,
    0xFF68,
    0xFF69,
    0xFF6A,
    0xFF6B,
    0xFF6C,
    0xFF6D,
    0xFF6E,
    0xFF6F,
    0xFF70,
  }
) do
  JOINS_BEFORE[cp] = true
end

--- The first code point of `text`, or nil.
local function first_code(text: string): integer
  for _, cp in utf8.codes(text) do
    return cp
  end
end

--- Whether a syllable is one of a syllabic script, which `join` writes
--- with no space before the next one of that script.
local function syllabic_text(text: string): boolean
  local cp = first_code(text)
  return cp ~= nil and syllabic(cp)
end

--- The syllables of `text`, in order, or nil and why when the text is
--- not UTF-8. A `+` is a `-`: a lyric never holds `+`. A character that
--- is not a space after a syllable of a syllabic script stays with it,
--- so `さくら、` gives `ら、`:
---   paw.lyrics.split("twin-kle lit-tle star")   --> { "twin-", "kle", "lit-", "tle", "star" }
function M.split(text: string): {string}, string
  text = text or ""
  local valid, bad = utf8.len(text)
  if not valid then
    return nil, string.format("the lyrics are not UTF-8 text: byte %d", bad)
  end
  local out: {string} = {}
  local current, in_script = "", false
  local function flush()
    if current ~= "" then
      out[#out + 1] = current
    end
    current, in_script = "", false
  end
  local codes: {{integer, integer}} = {}
  for at, cp in utf8.codes(text) do
    codes[#codes + 1] = {at, cp}
  end
  local i = 1
  while i <= #codes do
    local at, cp = codes[i][1], codes[i][2]
    local ch = text:sub(at, (codes[i + 1] and codes[i + 1][1] or #text + 1) - 1)
    if ch == "[" then
      local close = text:find("]", at, true) or #text
      if in_script then
        flush()
      end
      current = current .. text:sub(at, close)
      while codes[i + 1] and codes[i + 1][1] <= close do
        i = i + 1
      end
    elseif ch:match("^%s$") or cp == 0x3000 then
      flush()
    elseif ch == "-" or ch == "+" then
      out[#out + 1] = current .. "-"
      current, in_script = "", false
    elseif syllabic(cp) or (in_script and JOINS_BEFORE[cp]) then
      if not (in_script and JOINS_BEFORE[cp]) then
        flush()
      end
      current, in_script = current .. ch, true
    else
      current = current .. ch
    end
    i = i + 1
  end
  flush()
  return out
end

--- Whether `after` follows `before` with no space: after a syllable whose
--- word goes on, and between two syllables of a syllabic script.
local function glued(before: string, after: string): boolean
  if before ~= HOLD and before:sub(-1) == "-" then
    return true
  end
  return syllabic_text(before) and syllabic_text(after)
end

--- The text of `syllables`, which `split` reads back as the same list:
---   paw.lyrics.join({ "twin-", "kle", "star" })   --> "twin-kle star"
function M.join(syllables: {string}): string
  local out: {string} = {}
  for i, s in ipairs(syllables) do
    if i > 1 and not glued(syllables[i - 1], s) then
      out[#out + 1] = " "
    end
    out[#out + 1] = s
  end
  return table.concat(out)
end

--- The lyric of a note as the text of lyrics shows it.
function M.shown(note: types.Note): string
  return (note.lyric ~= nil and note.lyric ~= "") and note.lyric or HOLD
end

--- The notes of `clip` in the order that they take syllables: by their
--- start, the highest first at one start. The second value gives the
--- place of each note in the clip, for `Clip:edit_notes`.
function M.ordered(clip: objects.Clip): {types.Note}, {integer}
  local notes, places = clip:notes()
  local order: {integer} = {}
  for i = 1, #notes do
    order[i] = i
  end
  table.sort(
    order,
    function(a: integer, b: integer): boolean
      local na, nb = notes[a], notes[b]
      if math.abs(na.start - nb.start) > 1e-9 then
        return na.start < nb.start
      end
      if na.pitch ~= nb.pitch then
        return na.pitch > nb.pitch
      end
      return a < b
    end
  )
  local sorted: {types.Note} = {}
  local at: {integer} = {}
  for i, k in ipairs(order) do
    sorted[i], at[i] = notes[k], places[k]
  end
  return sorted, at
end

--- The syllables of `clip` that wait for a note.
function M.waiting(clip: types.Clip): {string}
  local own = clip.meta and (clip.meta as {string: {string: {string}}}).lyrics
  local list = own and own.waiting
  local out: {string} = {}
  for i, s in ipairs(list or {}) do
    out[i] = s
  end
  return out
end

--- Keep `waiting` as the syllables of the clip `id` that wait for a note.
function M.set_waiting(id: integer, waiting: {string})
  local c = api.clip_get(id) as types.Clip
  local m: types.Meta = {}
  for k, v in pairs(c.meta or {}) do
    m[k] = v
  end
  m.lyrics = #waiting > 0 and {waiting = waiting} or nil
  api.clip_set(id, {meta = m})
end

--- What putting `syllables` on the notes of `clip` changes: syllable n
--- goes on note n in time order (`ordered`). A note after the last
--- syllable holds the vowel (`-`), and a syllable after the last note
--- waits. A `-` before the first syllable has no vowel to hold, so a note
--- with no lyric keeps none there.
function M.place(clip: objects.Clip, syllables: {string}): M.Placed
  local notes, places = M.ordered(clip)
  local placed: M.Placed = {changes = {}, waiting = {}, held = 0, syllables = #syllables, notes = #notes}
  local sounds = #syllables == 0
  for i, note in ipairs(notes) do
    local want = syllables[i] or HOLD
    sounds = sounds or want ~= HOLD
    if not syllables[i] then
      placed.held = placed.held + 1
    end
    if want ~= note.lyric and (sounds or want ~= M.shown(note)) then
      placed.changes[#placed.changes + 1] = {index = places[i], lyric = want}
    end
  end
  for i = #notes + 1, #syllables do
    placed.waiting[#placed.waiting + 1] = syllables[i]
  end
  placed.waiting_changed = table.concat(M.waiting(clip:get()), "\n") ~= table.concat(placed.waiting, "\n")
  return placed
end

--- Make the changes of `placed` in `clip`: the lyrics of its notes and
--- the syllables that wait.
function M.apply(clip: objects.Clip, placed: M.Placed)
  if #placed.changes > 0 then
    local set: {objects.NoteChangeInput} = {}
    for i, c in ipairs(placed.changes) do
      set[i] = {index = c.index, lyric = c.lyric}
    end
    clip:edit_notes({set = set})
  end
  if placed.waiting_changed then
    M.set_waiting(clip.id, placed.waiting)
  end
end

--- Give the new note `note` of `clip` the first syllable that waits,
--- when it starts after the last note with a lyric and has no lyric.
--- Gives the syllable that it took and the count that still wait, or nil.
function M.take_waiting(clip: objects.Clip, note: objects.NoteInput): string, integer
  local waiting = M.waiting(clip:get())
  if note.lyric or #waiting == 0 then
    return nil
  end
  local notes = clip:notes()
  for _, n in ipairs(notes) do
    if n.lyric and n.lyric ~= "" and n.start >= note.start - 1e-9 then
      return nil
    end
  end
  note.lyric = table.remove(waiting, 1)
  M.set_waiting(clip.id, waiting)
  return note.lyric, #waiting
end

--- What `placed` does, in words: `14 syllables on 12 notes: 2 wait for a note`.
function M.describe(placed: M.Placed): string
  local function count(n: integer, one: string, many: string): string
    return string.format("%d %s", n, n == 1 and one or many)
  end
  local text = count(placed.syllables, "syllable", "syllables") .. " on " .. count(placed.notes, "note", "notes")
  if #placed.waiting > 0 then
    text = text .. ": " .. count(#placed.waiting, "waits", "wait") .. " for a note"
  elseif placed.held > 0 then
    text = text .. ": " .. count(placed.held, "note holds", "notes hold") .. " the vowel"
  end
  return text
end

return M
