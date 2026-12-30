--- The syllables under the chords of a voice, as a singer reads them: `u-`
--- goes on at the next note, `-` alone holds the vowel of the note before,
--- and `no_ad` is two words on one note. A tied note has one syllable, on
--- its first chord. The signs of a lyric are read by `notation.lyrics`, as
--- the page shows them.
---
---   local chords = syllables.chords(score, staff, 1)
---   for i, s in pairs(syllables.line(chords, 1)) do ... end
local D = require("notation.doc")
local lyrics = require("notation.lyrics")

local M = {}

--- The lyric of a note that holds the vowel before it.
M.HOLD = "-"

--- What is under a chord in a verse, or nil.
function M.at(ev, verse)
  local text = ev.lyric
  if verse > 1 then text = (ev.lyrics or {})[verse - 1] end
  return text ~= "" and text or nil
end

--- Write `text` under a chord in a verse.
function M.put(ev, verse, text)
  if verse == 1 then
    ev.lyric = text
    return
  end
  ev.lyrics = ev.lyrics or {}
  for i = 1, verse - 2 do
    ev.lyrics[i] = ev.lyrics[i] or ""
  end
  ev.lyrics[verse - 1] = text
end

local function tied_into(before, ev)
  for _, n in ipairs(ev.notes) do
    local found = false
    for _, p in ipairs(before.notes) do
      found = found or (p.tie and D.pitch(p) == D.pitch(n))
    end
    if not found then return false end
  end
  return true
end

--- Add a chord that starts at `s`, after `last` (`{ ev, e }`), to `out`.
local function add(out, last, ev, s, tied)
  local joined = last ~= nil and math.abs(last.e - s) < 1e-6
  if joined and tied then
    table.insert(out[#out].tied, ev)
  else
    out[#out + 1] = { ev = ev, joined = joined, tied = {} }
  end
end

--- The chords of a voice that a syllable can be under, in time: `ev`,
--- `joined` (no rest before it), and `tied`, the chords that it is tied into.
function M.chords(score, staff, voice)
  local out, before = {}, nil
  for _, it in ipairs(D.sequence(score, staff, voice)) do
    if it.ev.kind == "chord" and not it.ev.grace then
      add(out, before, it.ev, it.s, before and tied_into(before.ev, it.ev))
      before = it
    end
  end
  return out
end

--- The same chords from a layout: those of a staff (by number) and a voice.
function M.shown(layout, staff, voice)
  local out, before = {}, nil
  for _, m in ipairs(layout.measures) do
    for _, ev in ipairs(m.staves[staff]) do
      if ev.kind == "note" and ev.voice == voice then
        add(out, before, ev, ev.start, ev.notes[1].tied)
        before = { ev = ev, e = ev.start + ev.length }
      end
    end
  end
  return out
end

--- How many verses the chords have.
function M.verses(chords)
  local most = 0
  for _, c in ipairs(chords) do
    if M.at(c.ev, 1) then most = math.max(most, 1) end
    for i, text in ipairs(c.ev.lyrics or {}) do
      if text ~= "" then most = math.max(most, i + 1) end
    end
  end
  return most
end

--- A verse, by the index of the chord. A syllable has its `words` (two when
--- it joins them), `hyphen` when its word goes on, and `held` when a line
--- after it shows that it lasts: over the next chord, or, at the end of a
--- word, over a tie. A held note has `hold`, with `first` when no syllable
--- is before it and `last` when a chord without one is after it.
function M.line(chords, verse)
  local out, going = {}, false
  for i, c in ipairs(chords) do
    local text = M.at(c.ev, verse)
    local after = chords[i + 1]
    after = after and after.joined and { text = M.at(after.ev, verse) } or nil
    local word, hyphen, holds
    if text then
      word, hyphen, holds = lyrics.syllable(text)
    end
    going = c.joined and going
    if word then
      going = hyphen or holds
      local words = {}
      for one in word:gsub("‿", "_"):gmatch("[^_]+") do
        words[#words + 1] = one
      end
      local held = after ~= nil and (after.text and not lyrics.syllable(after.text) or not after.text and going)
      out[i] = { words = words, hyphen = hyphen, held = held or (#c.tied > 0 and not hyphen) }
    elseif text then
      local last = after ~= nil and not after.text and not going
      out[i] = { hold = true, first = not (going or c.joined and out[i - 1]), last = last }
    end
  end
  return out
end

--- A `<lyric>` of MusicXML from an item of `line`; `open` when the syllable
--- before goes on in it. "" for a held note that needs none.
function M.xml(verse, item, open)
  local start = '<lyric number="' .. verse .. '">'
  if item.hold then
    local line = item.last and "stop" or item.first and "continue"
    return line and start .. '<extend type="' .. line .. '"/></lyric>' or ""
  end
  local out = {}
  for i, word in ipairs(item.words) do
    local goes_on = item.hyphen and i == #item.words
    local syllabic = open and (goes_on and "middle" or "end") or (goes_on and "begin" or "single")
    out[i] = "<syllabic>" .. syllabic .. "</syllabic><text>" .. paw.xml.escape(word) .. "</text>"
    open = false
  end
  return start .. table.concat(out, "<elision>‿</elision>") .. (item.held and "<extend/>" or "") .. "</lyric>"
end

return M
