--- The page keeps what was written, and the playing keeps its own time and
--- loudness: which commands move a note on the page (`paw.written`), and how
--- a dynamic moves a phrase and keeps its differences. Loaded by
--- tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api
local written = T.notation_written
local roll = paw.ui.views:get("pianoroll")

--- An empty clip of two bars open as notation, with `typed` typed in it.
local function song(typed)
  T.fresh()
  local view = T.extension("notation")
  local clip = paw.add_part({ name = "Lead" }):add_clip({ start = 0, length = 8, name = "tune", notes = {} })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  paw.ui.focus("notation")
  view.value, view.dots, view.voice, view.triplets = 1, 0, 1, false
  view:set(35, 0)
  keys(typed)
  api.undo_checkpoint()
  return view, clip
end

--- What plays: each note as "start+length/velocity".
local function played(clip)
  local out = {}
  for i, n in ipairs(clip:notes()) do
    out[i] = string.format("%.4g+%.4g/%d", n.start, n.length, n.velocity)
  end
  return table.concat(out, " ")
end

local function velocities(clip)
  local out = {}
  for i, n in ipairs(clip:notes()) do
    out[i] = n.velocity
  end
  return table.concat(out, " ")
end

local function set_velocities(clip, list)
  for i, v in ipairs(list) do
    clip:set_note(i, { velocity = v })
  end
  api.undo_checkpoint()
end

local function dynamic(view, beat, text)
  view:set(nil, beat)
  paw.cmd("notation.dyn", { text })
  api.undo_checkpoint()
end

--- Whole numbers from 1 to `n`, the same for the same seed.
local function dice(seed)
  local state = seed
  return function(n)
    state = (state * 16807) % 2147483647
    return 1 + state % n
  end
end

-- The written place ---------------------------------------------------------------------------

test(
  "written: a step of the grid moves a note on the page, and a command for the feel only moves its playing",
  function()
    T.extension("musicops")
    local same = "q C4 q D4 q E4 q F4 | R"
    for _, row in ipairs({
      { "L", "1/16", "q C4 sr e. D4 q E4 q F4 | R" },
      { "L", "1/8T", "q C4 3{er q D4} q E4 q F4 | R" },
      { "<A-h>", "1/8", "q C4 e D4 er q E4 q F4 | R" },
      { ">ih", "1/8", "q C4 er e D4 q E4 q F4 | R" },
      { ":m+1<CR>", "1/16", "R | q C4 q D4 q E4 q F4" },
      { "gzdip", "1/16", "e C4 e D4 e E4 e F4 hr | R" },
      { "gzhip", "1/16", same },
      { "gztip", "1/16", same },
      { "ggVG25gzw", "1/4", same },
      { "=ih", "1/16", same, 1.2 },
      { "gzqih", "1/16", same, 1.2 },
      { ":%quantize 1/16<CR>", "1/16", same, 1.2 },
    }) do
      local view, clip = song("icdef<Esc>")
      paw.opt.note_grid, paw.opt.musicops_seed = row[2], 3
      roll:edit(clip)
      paw.ui.focus("pianoroll")
      paw.cursor.set_beat(0)
      if row[4] then clip:set_note(2, { start = row[4] }) end
      keys("w" .. row[1])
      api.undo_checkpoint()
      local after = played(clip)
      view:edit(clip)
      eq(written(view), row[3], row[1] .. " with the grid " .. row[2])
      eq(after ~= "0+1/100 1+1/100 2+1/100 3+1/100", true, row[1] .. " changes the playing")
    end
  end
)

test("written: a drag off the grid is a nudge, a drag on the grid moves the note, and a far nudge shows it", function()
  for _, row in ipairs({
    { 0.25, true, "1.25", "q C4 q D4 q E4 q F4 | R" },
    { 0.25, false, "1.25", "q C4 sr e. D4 q E4 q F4 | R" },
  }) do
    local view, clip = song("icdef<Esc>")
    paw.opt.note_grid = "1/16"
    roll:edit(clip)
    paw.frontend.act.drag_notes(clip.id, 2, row[1], 0, false, row[2])
    view:edit(clip)
    eq(string.format("%g", math.floor(clip:notes()[2].start * 100 + 0.5) / 100), row[3], "it plays there")
    eq(written(view), row[4], "dragged by " .. row[1])
    paw.ui.focus("notation")
    eq(T.screen(80, 24):find("»", 1, true) ~= nil, row[2], "the page says that it plays late")
    view:set(36, row[2] and 1 or 1.25)
    keys("K")
    local text = T.hover_text()
    keys("<Esc>")
    eq(text:find("written quarter", 1, true) ~= nil or not row[2], true, "K says the written value: " .. text)
    if row[2] then
      eq(text:find("plays 125 ms (0.25 beat) after its written place", 1, true) ~= nil, true, "K: " .. text)
      keys("=l")
      eq(clip:notes()[2].start, 1, "`=` plays it where it is written")
    else
      eq(text:find("plays where it is written", 1, true) ~= nil, true, "K: " .. text)
    end
  end
end)

test("written: a phrase with any nudge, feel, groove and velocity keeps its page, sign for sign", function()
  T.extension("musicops")
  local names = { "c", "d", "e", "f", "g", "a", "b", "r" }
  for seed = 1, 25 do
    local roll_dice = dice(seed)
    local typed, room = "i", 8
    while room > 0 do
      local value = ({ 4, 8, 16 })[roll_dice(3)]
      if 4 / value <= room then
        typed = typed .. "=" .. value .. names[roll_dice(#names)]
        room = room - 4 / value
      end
    end
    local view, clip = song(typed .. "<Esc>")
    paw.opt.musicops_seed, paw.opt.note_grid = seed, "1/16"
    local page, midi = written(view), played(clip)
    local what = "seed " .. seed .. ", " .. typed
    local list = clip:notes()
    for _, n in ipairs(list) do
      local half = n.meta.notation.len / 2
      n.start = math.max(0, n.start + (roll_dice(1999) - 1000) / 1000 * half)
      n.velocity = roll_dice(127)
    end
    clip:set_notes(list)
    paw.flush()
    eq(written(view), page, what .. ", nudged")
    for _, line in ipairs({ "musicops.apply humanize timing=0.05", "musicops.apply quantize strength=0.7 swing=0.3" }) do
      paw.commands.exec(line)
      paw.flush()
      eq(written(view), page, what .. ", " .. line)
    end
    eq(played(clip) ~= midi, true, what .. ", the sound is another")
    keys("ggVG=")
    eq(written(view), page, what .. ", played as written")
  end
end)

test("written: a nudge stays a nudge after a split, a join and a move of bars", function()
  local view, clip = song("icdefgabc<Esc>")
  local page = written(view)
  local list = clip:notes()
  list[3].start, list[6].start = 2.18, 5.19
  clip:set_notes(list)
  paw.flush()
  eq(written(view), page, "nudged")
  paw.ui.focus("arrange")
  paw.cursor.set_beat(4)
  keys("S")
  local part = clip:part()
  local right = part:clips()[2]
  view:edit(right)
  eq(written(view), "q G4 q A4 q B4 q C5", "the right half")
  view:edit(clip)
  eq(written(view), "q C4 q D4 q E4 q F4", "the left half")
  paw.ui.focus("arrange")
  paw.cursor.set_beat(0)
  keys("J")
  view:edit(clip)
  eq(written(view), page, "joined")
  paw.ui.focus("arrange")
  keys(":2m! 1<CR>")
  paw.cursor.set_beat(0)
  keys("J")
  view:edit(part:clips()[1])
  eq(written(view), "q G4 q A4 q B4 q C5 | q C4 q D4 q E4 q F4", "bar 2 before bar 1")
end)

test(
  "written: the modifiers of a clip and a linked clip change the sound and not the page, and so does a render",
  function()
    local view, clip = song("icdef<Esc>")
    local page, midi = written(view), played(clip)
    paw.cmd("clip.stack", { "add", "humanize", time = 0.2 })
    paw.cmd("clip.stack", { "add", "quantize", grid = 1, swing = 0.25 })
    paw.flush()
    eq(written(view), page, "with a humanize and a groove")
    eq(played(clip), midi, "the notes are as they were")
    local linked = api.clip_link(clip.id)
    paw.flush()
    view:edit(paw.clip(linked))
    eq(written(view), page, "the linked clip")
    view:edit(clip)
    paw.cmd("clip.render!")
    paw.flush()
    eq(played(clip) ~= midi, true, "rendered: the notes play so now")
    eq(written(view), page, "and are written as before")
  end
)

test("written: notes that notation did not write are read as they play, and opening them writes nothing", function()
  local view, clip = song("<Esc>")
  clip:set_notes({
    { pitch = 60, start = 0, length = 1, velocity = 71 },
    { pitch = 62, start = 1.25, length = 0.5, velocity = 93, meta = { notation = { at = 1 } } },
    { pitch = 64, start = 2.01, length = 0.9, velocity = 40 },
  })
  paw.flush()
  local before = api.json_encode(clip:notes())
  eq(written(view), "q C4 sr e D4 sr q E4 qr | R", "the page")
  eq(api.json_encode(clip:notes()), before, "nothing is written")
  view:set(36, 1.25)
  keys("<C-a>")
  local own = clip:notes()[2].meta.notation
  eq(own.at .. " " .. own.len, "1.25 0.5", "the first edit writes the place and the length of a note of an old project")
end)

-- The written loudness ------------------------------------------------------------------------

test("loudness: a dynamic and a hairpin move a phrase, which keeps its differences until it is made even", function()
  local view, clip = song("icdefgabc<Esc>")
  set_velocities(clip, { 60, 70, 64, 64, 64, 90, 64, 58 })
  dynamic(view, 0, "p")
  eq(velocities(clip), "48 58 52 52 52 78 52 46", "p: the middle note at 52")
  dynamic(view, 4, "f")
  eq(velocities(clip), "48 58 52 52 96 122 96 90", "f from bar 2")
  dynamic(view, 0, "<")
  eq(velocities(clip), "48 69 74 85 96 122 96 90", "a crescendo to the f, the accent of the D on it")
  keys("u")
  eq(velocities(clip), "48 58 52 52 96 122 96 90", "one undo step")
  dynamic(view, 4, "off")
  dynamic(view, 0, "off")
  eq(velocities(clip), "60 70 64 64 64 90 64 58", "without the marks, as it was played")
  keys("ggVG\\deven<CR>")
  eq(velocities(clip), "64 64 64 64 64 64 64 64", "even, over a selection: no difference is left")
end)

test("loudness: marks written over a phrase and taken away give its velocities back, at the limits too", function()
  local words = { "ppp", "p", "mf", "f", "fff", "sfz", "fp", "<", ">", "p<f" }
  for seed = 1, 25 do
    local roll_dice = dice(seed)
    local view, clip = song("icdefgabc<Esc>")
    local first = {}
    for i = 1, 8 do
      first[i] = roll_dice(127)
    end
    set_velocities(clip, first)
    local log = { "seed " .. seed .. ":" }
    for _ = 1, 6 do
      local beat, word = roll_dice(8) - 1, words[roll_dice(#words)]
      log[#log + 1] = beat .. " " .. word .. ","
      dynamic(view, beat, word)
      local with = velocities(clip)
      dynamic(view, beat, word)
      eq(velocities(clip), with, table.concat(log, " ") .. " again adds nothing")
    end
    view:write(function(sc)
      sc.marks = {}
      require("notation.doc").touch(sc, 1)
    end)
    eq(velocities(clip), table.concat(first, " "), table.concat(log, " ") .. " then no mark")
  end
end)

test("loudness: a note typed under a dynamic is at its level, whatever the phrase before it was", function()
  local view, clip = song("icdef<Esc>")
  set_velocities(clip, { 64, 80, 64, 64 })
  dynamic(view, 0, "p")
  view:set(39, 4)
  keys("ig<Esc>")
  eq(velocities(clip), "52 68 52 52 52", "the G is at the p")
end)
