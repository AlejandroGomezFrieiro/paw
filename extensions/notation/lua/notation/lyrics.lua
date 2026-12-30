--- Lyrics as print shows them: a syllable without the signs of its word,
--- hyphens between the syllables of a word, and one line after a syllable
--- that holds over more notes.
---
--- The signs are those of `paw.lyrics`, and what notation and singer
--- engines write: a `-` at the end goes on at the next syllable (`twin-`,
--- `kle`) and holds over notes with no lyric before it; a `-`, `+`, `+~`,
--- `+*` or `_` alone holds the syllable before; a `_` at the end holds over
--- the notes with no lyric after it (as MusicXML gives a melisma), and any
--- syllable holds over the ties of its note; a `_` between letters puts two
--- words on one note; text in `[ ]` beside a syllable is for the singer.
local M = {}

--- The most lines of lyrics under a staff: four verses of two voices.
M.LINES = 8
local VERSES = 4

local HOLD = { ["-"] = true, ["--"] = true, ["+"] = true, ["+~"] = true, ["+*"] = true, ["_"] = true, ["__"] = true }

--- What is printed of a lyric, or nil for one that only holds; and whether
--- the word goes on, and whether the syllable holds over notes after it.
function M.syllable(text)
  if HOLD[text] then return nil end
  local word = text:gsub("%b[]", "")
  if not word:find("[^%s%-_]") then word = text end
  local signs = word:match("[%-_]+$") or ""
  word = word:sub(1, #word - #signs):gsub("_", "‿")
  return word, signs:find("-", 1, true) ~= nil, signs:find("_", 1, true) ~= nil
end

--- The lyric of a verse (1 the first) as it is written on an event, or nil.
local function written(ev, verse)
  local text = verse == 1 and ev.lyric or verse > 1 and ev.source and ev.source.lyrics and ev.source.lyrics[verse - 1]
  return text and text ~= "" and text or nil
end

--- What one voice sings in one verse, note after note.
local function follow(out, line, ev, text)
  local word, hyphen, holds
  if text then
    word, hyphen, holds = M.syllable(text)
  end
  if word then
    local before = line.last
    if before and before.hyphen then
      out.links[#out.links + 1] = { kind = "hyphen", a = before.ev, b = ev, staff = line.staff, verse = line.verse }
    elseif before and before.to then
      out.links[#out.links + 1] =
        { kind = "extender", a = before.ev, b = before.to, after = ev, staff = line.staff, verse = line.verse }
    end
    line.last = { ev = ev, hyphen = hyphen, holds = holds, sung = true }
    local shown = out.shown[ev] or {}
    shown[line.verse] = { text = word, hyphen = hyphen }
    out.shown[ev] = shown
  elseif line.last and line.last.sung and (text or line.last.holds or line.last.hyphen or ev.notes[1].tied) then
    line.last.to = ev
    out.shown[line.last.ev][line.verse].melisma = true
  end
end

local function finish(out, line)
  local last = line.last
  if last and last.to then
    out.links[#out.links + 1] = {
      kind = last.hyphen and "hyphen" or "extender",
      a = last.ev,
      b = last.to,
      staff = line.staff,
      verse = line.verse,
      open = last.hyphen,
    }
  end
end

--- Whether two voices of a bar sing words of their own in a verse.
local function two_texts(evs, verse)
  local by_voice, voices = {}, {}
  for _, ev in ipairs(evs) do
    local text = ev.notes and written(ev, verse)
    if text then
      local voice = ev.voice or 1
      if not by_voice[voice] then
        by_voice[voice] = {}
        voices[#voices + 1] = voice
      end
      table.insert(by_voice[voice], ev.start .. text)
    end
  end
  local first = voices[1] and table.concat(by_voice[voices[1]], " ")
  for _, voice in ipairs(voices) do
    if table.concat(by_voice[voice], " ") ~= first then return true end
  end
  return false
end

--- How many lines down the words of each voice of a staff start: under
--- those of the voices before it, where two voices sing words of their own
--- in one bar.
local function voice_lines(layout, staff)
  local apart, most = false, {}
  for _, m in ipairs(layout.measures) do
    local evs = m.staves[staff] or {}
    for verse = 1, VERSES do
      for _, ev in ipairs(evs) do
        local voice = ev.voice or 1
        if ev.notes and written(ev, verse) and verse > (most[voice] or 0) then most[voice] = verse end
      end
      apart = apart or two_texts(evs, verse)
    end
  end
  local down, from = {}, 0
  for voice = 1, 4 do
    down[voice] = math.min(from, M.LINES - VERSES)
    if apart then from = from + (most[voice] or 0) end
  end
  return down
end

local kept = setmetatable({}, { __mode = "k" })
--- A layout's lyrics, by the line that they are printed on (a verse; the
--- verses of a second voice come after those of the first where both sing
--- words of their own): `shown[event][verse]` = `{ text, hyphen, melisma }`
--- (`melisma`: it holds over more notes), and `links`, what is drawn from
--- a syllable to a later event: `{ kind, a, b, staff, verse, open }`,
--- `kind` "hyphen" (to the next syllable; `open`: to the last note that
--- the word holds, with no next syllable) or "extender" (to the last note
--- that it holds).
function M.of(layout)
  if kept[layout] then return kept[layout] end
  local out = { shown = {}, links = {} }
  local lines, order, down = {}, {}, {}
  for staff = 1, #layout.staves do
    down[staff] = voice_lines(layout, staff)
  end
  local function line_of(staff, voice, verse)
    local key = staff * 1000 + voice * 10 + verse
    local line = lines[key]
    if not line then
      line = { staff = staff, verse = verse + (down[staff][voice] or 0) }
      lines[key] = line
      order[#order + 1] = line
    end
    return line
  end
  for _, m in ipairs(layout.measures) do
    for staff, evs in ipairs(m.staves) do
      for _, ev in ipairs(evs) do
        local voice = ev.voice or 1
        for verse = 1, VERSES do
          local text = ev.notes and written(ev, verse)
          local line = text and line_of(staff, voice, verse) or lines[staff * 1000 + voice * 10 + verse]
          if line and ev.notes then
            follow(out, line, ev, text)
          elseif line and line.last then
            line.last.sung = false
          end
        end
      end
    end
  end
  for _, line in ipairs(order) do
    finish(out, line)
  end
  kept[layout] = out
  return out
end

return M
