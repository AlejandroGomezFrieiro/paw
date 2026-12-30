local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local roll = paw.ui.views:get("pianoroll")

--- The part Words with the clip Song: two phrases of two notes, C5 D5 at
--- beats 0 and 1, E5 F5 at beats 4 and 5, and the roll open on its first
--- note. `lyric` gives the notes their lyrics, in order.
local function song(lyric)
  T.start()
  paw.opt.note_grid = "1/4"
  local notes = {}
  for i, n in ipairs({ { 72, 0 }, { 74, 1 }, { 76, 4 }, { 77, 5 } }) do
    notes[i] = { pitch = n[1], start = n[2], length = 1, velocity = 90, lyric = lyric and lyric[i] }
  end
  local part = paw.add_part({ name = "Words" })
  local clip = part:add_clip({ name = "Song", start = 0, length = 8, notes = notes })
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  T.keys("<CR>")
  roll:set(72, 0)
  T.settle()
  return clip
end

--- The lyrics of the notes of `clip` in time order, `.` for none, and
--- after `|` the syllables that wait.
local function lyrics_of(clip)
  local list = clip:notes()
  table.sort(list, function(a, b) return a.start < b.start end)
  local out = {}
  for i, n in ipairs(list) do
    out[i] = n.lyric or "."
  end
  local waiting = paw.lyrics.waiting(clip:get())
  return table.concat(out, " ") .. (#waiting > 0 and " | " .. table.concat(waiting, " ") or "")
end

--- The lines of the text buffer in the focused window.
local function sheet_lines()
  local lines = {}
  for i, line in ipairs(paw.textbuf.buf().state.text.lines) do
    lines[i] = line.text
  end
  return table.concat(lines, "\n")
end

test("paw.lyrics.split gives the syllables of a text, which join writes back", function()
  for _, row in ipairs({
    { "twin-kle lit-tle star", { "twin-", "kle", "lit-", "tle", "star" } },
    { "dón-de_es-tás", { "dón-", "de_es-", "tás" } },
    { "la - -", { "la", "-", "-" } },
    { "twin--kle", { "twin-", "-", "kle" } },
    { "read[r iy d] me", { "read[r iy d]", "me" } },
    { "[a-b c]", { "[a-b c]" } },
    { "さくら", { "さ", "く", "ら" } },
    { "きゃく ラーメン", { "きゃ", "く", "ラー", "メ", "ン" } },
    { "my dar-\nling", { "my", "dar-", "ling" } },
    { "  ", {} },
    { "", {} },
    { "a + b", { "a", "-", "b" } },
    { "twin+kle", { "twin-", "kle" } },
    { "a--b", { "a-", "-", "b" } },
    { "[a b", { "[a b" } },
    { "don't hello,", { "don't", "hello," } },
    { "cafe\204\129", { "cafe\204\129" } },
    { "さくら、うた", { "さ", "く", "ら、", "う", "た" } },
    { "はい!", { "は", "い!" } },
    { "うた。そう…", { "う", "た。", "そ", "う…" } },
    { "ア・イ", { "ア・", "イ" } },
  }) do
    local got = paw.lyrics.split(row[1])
    eq(got, row[2], row[1])
    eq(paw.lyrics.split(paw.lyrics.join(got)), got, "join of " .. row[1] .. " reads back")
  end
  eq(paw.lyrics.join({ "twin-", "kle", "さ", "く", "-", "la" }), "twin-kle さく - la", "join glues a word and kana")
  eq({ paw.lyrics.split("la \255") }, { nil, "the lyrics are not UTF-8 text: byte 4" }, "a text that is not UTF-8")
end)

test(":lyrics puts the syllables on the notes in time order, the rest wait or the notes hold", function()
  for _, row in ipairs({
    { "twin-kle lit-tle", "twin- kle lit- tle", "4 syllables on 4 notes" },
    { "my dar-ling", "my dar- ling -", "3 syllables on 4 notes: 1 note holds the vowel" },
    { "a b c d e-f", "a b c d | e- f", "6 syllables on 4 notes: 2 wait for a note" },
    { "a + b c", "a - b c", "4 syllables on 4 notes" },
    { "- a - b", ". a - b", "4 syllables on 4 notes" },
  }) do
    local clip = song()
    T.keys(":lyrics " .. row[1] .. "<CR>")
    eq(lyrics_of(clip), row[2], row[1])
    eq(paw.ui.message.text, "Song: " .. row[3], "the message of " .. row[1])
    T.keys("u")
    eq(lyrics_of(clip), ". . . .", "one u takes back " .. row[1])
  end
end)

test("the lyric sheet has a line for each phrase, a word across a phrase break ending its line with -", function()
  local clip = song({ "my", "dar-", "ling", "-" })
  paw.lyrics.set_waiting(clip.id, { "a", "b-" })
  T.keys("\\L")
  eq(paw.layout.current().view, "textbuf", "\\L opens the sheet")
  eq(sheet_lines(), "my dar-\nling -\na b-", "the phrases, then the syllables that wait")
end)

test("the lyric sheet's :w puts the syllables on the notes as one undo step", function()
  local clip = song({ "la", "la", "la", "la" })
  T.keys("\\L")
  T.keys("ccTwin-kle<Esc>jccstar - wait<Esc>")
  T.keys(":w<CR>")
  eq(lyrics_of(clip), "Twin- kle star - | wait", "the syllables on the notes, the last one waits")
  eq(paw.ui.message.text, "Song: 5 syllables on 4 notes: 1 waits for a note", "it says what it did")
  T.keys(":q<CR>u")
  eq(lyrics_of(clip), "la la la la", "one u takes the lyrics and the waiting syllable back")
end)

test("a new note after the last sung note takes the first syllable that waits", function()
  local clip = song()
  T.keys(":lyrics my dar- ling star<CR>")
  eq(lyrics_of(clip), "my dar- ling star", "four syllables on four notes")
  T.keys(":lyrics my dar- ling star of-ten<CR>")
  roll:set(72, 2)
  T.keys("i<Esc>")
  eq(lyrics_of(clip), "my dar- . ling star | of- ten", "a note between the sung notes takes none")
  roll:set(72, 6)
  T.keys("i<Esc>")
  T.settle()
  eq(lyrics_of(clip), "my dar- . ling star of- | ten", "a note after them takes the first")
  eq(paw.ui.message.text, 'took "of-": 1 waits', "it says what it took")
  T.keys("u")
  eq(lyrics_of(clip), "my dar- . ling star | of- ten", "one u takes the note and gives the syllable back")
end)

test("\\w puts each syllable of the text on a note, the syllables after the last note waiting", function()
  local clip = song()
  T.keys("\\wtwin-kle<Tab>lit-tle star<CR>")
  eq(lyrics_of(clip), "twin- kle lit- tle | star", "two syllables a word")
  eq(paw.ui.message.text, "4 lyrics: 1 waits for a note", "it says what waits")
end)

test("\\w that has a note for each syllable leaves no syllable of the clip waiting", function()
  local clip = song()
  paw.lyrics.set_waiting(clip.id, { "old" })
  api.undo_checkpoint()
  T.keys("\\wla<CR>")
  eq(lyrics_of(clip), "la . . .", "the syllable that waited is gone")
  T.keys("u")
  eq(lyrics_of(clip), ". . . . | old", "one u gives it back")
end)

test("\\w takes syllables with accents and ñ from the keys of the terminal, the last one too", function()
  for _, row in ipairs({
    { "\\wco-ra-zón<CR>", "co- ra- zón .", "accents typed as keys" },
    { "\\wa-ño ma-ña-na<CR>", "a- ño ma- ña- | na", "ñ, and the syllable after the last note waits" },
    { { "\\w", { kind = "paste", text = "can-ción" }, "<CR>" }, "can- ción . .", "pasted" },
  }) do
    local clip = song()
    T.input(row[1], { one_turn = true })
    eq(lyrics_of(clip), row[2], row[3])
  end
end)
