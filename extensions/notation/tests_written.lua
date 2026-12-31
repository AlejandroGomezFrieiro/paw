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

local function no_marks(view)
  view:write(function(sc)
    sc.marks = {}
    require("notation.doc").touch(sc, 1)
  end)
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

test(
  "written: a note that plays much shorter or longer than its value keeps it, with a sign, and K says how long",
  function()
    for _, row in ipairs({
      { 0.25, true, "plays where it is written, for 0.25 of 1.00 beats" },
      { 2.5, true, "plays where it is written, for 2.50 of 1.00 beats" },
      { 1.4, false, "plays where it is written, for 1.40 of 1.00 beats" },
      { 0.6, false, "plays where it is written, for 0.60 of 1.00 beats" },
    }) do
      local view, clip = song("icdef<Esc>")
      paw.frontend.act.stretch_notes(clip.id, 4, 0, row[1] - 1, true)
      paw.flush()
      eq(played(clip):match("%S+$"), string.format("3+%g/100", row[1]), "it plays so long")
      eq(written(view), "q C4 q D4 q E4 q F4 | R", "a quarter still")
      paw.ui.focus("notation")
      local page = T.screen(80, 24)
      eq((page:find("»", 1, true) or page:find("«", 1, true)) ~= nil, row[2], "the sign at " .. row[1] .. " beats")
      view:set(38, 3)
      keys("K")
      local text = T.hover_text()
      keys("<Esc>")
      eq(text:find(row[3], 1, true) ~= nil, true, "K: " .. text)
    end
  end
)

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

--- Each row: what it is, the grid, the command, the page, what plays, the
--- start of the second note, and what was typed.
test("written: a late note keeps its place in each view, and only what a command wrote is new", function()
  T.extension("musicops")
  T.extension("drums")
  local act = paw.frontend.act
  local same = "q C4 q D4 q E4 q F4 | R"
  for _, row in ipairs({
    { "Alt-h", "1/8", "w<A-h>", "q C4 e D4 er q E4 q F4 | R", "0+1 1.07+0.43 2+1 3+1", 1.07 },
    { "Alt-h on all", "1/8", "ggVG<A-h>", "e C4 er e D4 er e E4 er e F4 er | R", "0+0.5 1.2+0.3 2+0.5 3+0.5", 1.2 },
    { "a small Alt-h on all", "1/64", "ggVG<A-h>", "e.. C4 tr e.. D4 tr e.. E4 tr e.. F4 tr | R", nil, 1 },
    {
      "a split at a 64th",
      "1/16",
      function()
        paw.ui.focus("arrange")
        paw.cursor.set_beat(1.9375)
        keys("S")
      end,
      "q C4 e~ D4 s.. D4 ?r hr",
      nil,
      1,
    },
    { "a resize by the mouse", "1/16", function(id) act.resize_note(id, 2, 0.5) end, "q C4 e D4 er q E4 q F4 | R" },
    {
      "a drag by the mouse",
      "1/16",
      function(id) act.drag_notes(id, 2, 0.5, 0, false, false) end,
      "q C4 er e D4 q E4 q F4 | R",
    },
    {
      "= on the clip",
      "1/4",
      function()
        paw.ui.focus("arrange")
        paw.cursor.set_beat(0)
        keys("=ic")
      end,
      same,
      "0+1 1+1 2+1 3+1",
      1.25,
    },
    { "= on the note", "1/4", "w=ih", same, "0+1 1+1 2+1 3+1", 1.25 },
    { ":quantize", "1/4", ":%quantize 1/4<CR>", same, "0+1 1+1 2+1 3+1", 1.25 },
    { ":quantize of matches", "1/4", ":g/pitch:62/quantize 1/4<CR>", same, "0+1 1+1 2+1 3+1", 1.25 },
    { "a quantize by the mouse", "1/4", function(id) act.quantize_notes(id) end, same, "0+1 1+1 2+1 3+1", 1.25 },
    {
      "a split through a note",
      "1/16",
      function()
        paw.ui.focus("arrange")
        paw.cursor.set_beat(2)
        keys("S")
      end,
      "q C4 q D4 hr",
      "0+1 1.2+0.8",
      1.2,
      "ic=2d<Esc>",
    },
    {
      "swing in the drum grid",
      "1/8",
      function(id) require("drums.edit").swing(id, {}, { kind = "char", c0 = 0, c1 = 8 }, 0.25, 1) end,
      same,
      "0+1 1.25+1 2+1 3.25+1",
    },
    {
      "a free drag of a note and a half",
      "1/16",
      function(id) act.drag_notes(id, 4, 1.5, 0, false, true) end,
      "q C4 q D4 q E4 qr | er e~ F4 e F4 er hr",
    },
    {
      "a paste on a line of a triplet",
      "1/8T",
      function()
        keys("wyih")
        roll:set(62, 4 + 1 / 3)
        keys("P")
      end,
      "q C4 q D4 q E4 q F4 | 3{er q~ D4} 3{e D4 qr} hr",
    },
    {
      "a paste of two notes on a line of a triplet",
      "1/8T",
      function()
        keys("wvwy")
        roll:set(62, 4 + 2 / 3)
        keys("P")
      end,
      "q C4 q D4 q E4 q F4 | 3{qr e~ D4} 3{q D4 e~ E4} 3{q E4 er} qr",
    },
    {
      "a paste on a 32nd",
      "1/32",
      function()
        keys("wyih")
        roll:set(62, 4.125)
        keys("P")
      end,
      "q C4 q D4 q E4 q F4 | tr s.~ D4 e~ D4 t D4 tr sr er hr",
    },
    { "gzr", "1/16", "ggVGgzr", "q F4 q E4 q D4 q C4 | R", "0+1 1+1 1.9+1 3+1" },
    {
      "a step of the start in the note line",
      "1/8T",
      "w\\lnote line<CR>l+",
      "q C4 3{er q D4} q E4 q F4 | R",
      "0+1 1.433+1 2+1 3+1",
    },
    {
      "a step in the drum grid",
      "1/8T",
      function(id)
        local cells = require("drums.cells").of(0, 8, 1 / 3)
        require("drums.edit").shift(id, {}, { kind = "char", c0 = 1, c1 = 2 }, 1, cells)
      end,
      "q C4 3{er q D4} q E4 q F4 | R",
      "0+1 1.433+1 2+1 3+1",
    },
  }) do
    local view, clip = song(row[7] or "icdef<Esc>")
    paw.opt.note_grid = row[2]
    local late = row[6] or 1.1
    clip:set_note(2, { start = late, meta = paw.written.plays(clip:notes()[2], late) })
    roll:edit(clip)
    paw.ui.focus("pianoroll")
    paw.cursor.set_beat(0)
    if type(row[3]) == "string" then
      keys(row[3])
    else
      row[3](clip.id)
    end
    paw.flush()
    view:edit(clip)
    eq(written(view), row[4], row[1] .. ": the page")
    if row[5] then eq(played(clip):gsub("/%d+", ""), row[5], row[1] .. ": what plays") end
  end
end)

test("written: a tuplet that a command stretches or turns round goes with its notes", function()
  T.extension("musicops")
  local rest = " | q C4 q D4 q E4 q F4"
  for _, row in ipairs({
    { "gzD", "5{q C4 q D4 q E4 q F4 q G4} | R" },
    { "gzd", "5{s C4 s D4 s E4 s F4 s G4} qr hr | R" },
    { "gzr", "5{e G4 e F4 e E4 e D4 e C4} hr | R" },
    { "gzDgg0v4wgzr", "5{q G4 q F4 q E4 q D4 q C4} | R" },
  }) do
    local view, clip = song("i=8<C-t><C-u>5<CR>cdefg<Esc>")
    clip.length = 12
    view.tuplet = nil
    view:set(35, 8)
    keys("i=4cdef<Esc>")
    eq(written(view), "5{e C4 e D4 e E4 e F4 e G4} hr | R" .. rest, "a quintuplet of half a bar")
    roll:edit(clip)
    paw.ui.focus("pianoroll")
    keys("gg0v4w" .. row[1])
    view:edit(clip)
    eq(written(view), row[2] .. rest, row[1])
  end
  for _, row in ipairs({
    { "w>ih", "1/8T", "q C4 3{er e <D4 E4> e F4} q G4 q A4" },
    { "www>ih", "1/8T", "q C4 3{e D4 e E4 er} q <F4 G4> q A4" },
    { "wvwwgzr", "1/16", "q C4 3{e F4 e E4 e D4} q G4 q A4" },
    { "wvwwgzd", "1/16", "q C4 3{s D4 s E4 s F4} er q G4 q A4" },
  }) do
    local view, clip = song("i=4c=8tdeft=4ga<Esc>")
    eq(written(view), "q C4 3{e D4 e E4 e F4} q G4 q A4 | R", "a triplet with a note right after it")
    paw.opt.note_grid = row[2]
    roll:edit(clip)
    paw.ui.focus("pianoroll")
    keys("gg0" .. row[1])
    view:edit(clip)
    eq(written(view), row[3] .. " | R", row[1])
  end
end)

--- The first part and its clips, each as its page.
local function pages(view)
  local out = {}
  for i, clip in ipairs(paw.parts()[1]:clips()) do
    view:edit(clip)
    out[i] = written(view)
  end
  return table.concat(out, " || ")
end

local function cut(beat)
  paw.ui.focus("arrange")
  paw.cursor.set_beat(beat)
  keys("S")
end

--- Take what `yank` yanks to a pitch and a beat of the roll.
local function paste(yank, pitch, beat)
  return function()
    keys(yank)
    roll:set(pitch)
    roll:set_tick(paw.timegrid.tick(beat))
    keys("P")
  end
end

local function cut_and_join()
  cut(4 / 3)
  paw.cursor.set_beat(0)
  keys("J")
end

test("written: a cut, a paste and a step count from where a note is written, however it plays", function()
  local all_16ths = "i=16gabc<C-t><C-u>5<CR>cdefg<Esc>"
  for _, row in ipairs({
    { "a cut at a note", "icdef<Esc>", 3, 1.95, "1/16", function() cut(2) end, "q C4 q D4 hr || hr q E4 q F4" },
    { "a cut and a join", "i=4c=8tde<Esc>", 3, 1.324, "1/8T", cut_and_join, "q C4 3{e D4 e E4 er} hr" },
    { "an early note a step back", "i=8cdef<Esc>", 2, 0.47, "1/8", "w<lt>ih", "e <C4 D4> er e E4 e F4 hr" },
    {
      "a paste at a note",
      "icdef<Esc>",
      2,
      1 + 1 / 11,
      "1/16",
      "gg0yibwP",
      "q C4 q <C4 D4> q <D4 E4> q <E4 F4> | q F4 qr hr",
    },
    {
      "a paste on no line",
      "icdef<Esc>",
      1,
      0.02,
      "1/16",
      paste("gg0yl", 60, 4.42),
      "q C4 q D4 q E4 q F4 | er e~ C4 e C4 er hr",
    },
    { "a triplet goes a triplet on", "i=8tcde<Esc>", 1, 0.03, "1/8T", "ggVG>", "3{er e C4 e D4} 3{e E4 qr} hr" },
    {
      "a quintuplet's note goes to 16ths",
      all_16ths,
      5,
      1.02,
      "1/16",
      paste("gg04wyih", 60, 0.75),
      "s G3 s A3 s B3 s C4 5{s C4 s D4 s E4 s F4 s G4} hr",
    },
  }) do
    for _, start in ipairs({ false, row[4] }) do
      local view, clip = song(row[2])
      if start then
        local note = clip:notes()[row[3]]
        local length = 0.95 * note.length
        clip:set_note(row[3], { start = start, length = length, meta = paw.written.plays(note, start, length) })
      end
      paw.opt.note_grid = row[5]
      roll:edit(clip)
      paw.ui.focus("pianoroll")
      if type(row[6]) == "string" then
        keys(row[6])
      else
        row[6]()
      end
      paw.flush()
      eq(pages(view):gsub(" | R", ""), row[7], row[1] .. (start and ", a note plays at " .. start or ""))
      if row[1] == "a paste at a note" then
        for i, n in ipairs(clip:notes()) do
          eq(paw.written.place(n), math.floor(i / 2), "and K counts from the beat")
        end
      end
    end
  end
end)

--- Have each note of a clip play `late[i]` beats after its place.
local function play_late(clip, late)
  for i, by in ipairs(late) do
    local n = clip:notes()[i]
    clip:set_note(i, { start = n.start + by, meta = paw.written.plays(n, n.start + by, n.length) })
  end
  api.undo_checkpoint()
end

local LATE = { 0.02, 0.25, -0.02, 0.09 }

test("written: a note that is put back where it was plays and is written as before", function()
  for _, swing in ipairs({ 50, 58, 66 }) do
    for _, command in ipairs({ "xP", "dwP", "vdP", "vwdP" }) do
      local view, clip = song("icdef<Esc>")
      play_late(clip, LATE)
      paw.opt.note_grid, paw.opt.swing = "1/8", swing
      roll:edit(clip)
      paw.ui.focus("pianoroll")
      local before = played(clip)
      for i = 1, 3 do
        local n = clip:notes()[2]
        roll:set(n.pitch, n.start)
        keys(command)
        local what = ("%s, swing %d, time %d"):format(command, swing, i)
        eq(played(clip), before, what)
        eq(pages(view), "q C4 q D4 q E4 q F4 | R", what)
        roll:edit(clip)
        paw.ui.focus("pianoroll")
      end
    end
  end
end)

test("written: a paste starts at the cursor, and the page has it on the line there", function()
  for _, row in ipairs({
    { 2, "yih", "4+1", "q D4 qr hr" },
    { 3, "yih", "4+1", "q E4 qr hr" },
    { 1, "vwy", "4+1 5.23+1 5.96+1", "q C4 q D4 q E4 qr" },
    { 2, "vwy", "4+1 4.73+1", "q D4 q E4 hr" },
  }) do
    local view, clip = song("icdef<Esc>")
    play_late(clip, LATE)
    api.clip_set(clip.id, { length = 8 })
    paw.opt.note_grid = "1/8"
    roll:edit(clip)
    paw.ui.focus("pianoroll")
    local before = played(clip):gsub("/%d+", "")
    local n = clip:notes()[row[1]]
    roll:set(n.pitch, n.start)
    keys(row[2])
    roll:set(nil, 4)
    keys("P")
    local what = row[2] .. " on note " .. row[1]
    eq(played(clip):gsub("/%d+", ""), before .. " " .. row[3], what)
    eq(pages(view), "q C4 q D4 q E4 q F4 | " .. row[4], what)
  end
end)

test("written: a script that pastes a yank in the roll has the notes on the lines there", function()
  local view, clip = song("icdef<Esc>")
  play_late(clip, LATE)
  local value = paw.edit.roll.yank(clip, { kind = "char", r0 = 0, r1 = 127, c0 = 1.25, c1 = 3 })
  eq(paw.edit.roll.paste(clip, value, 0, 4), 5.75, "where the paste ends")
  eq(pages(view), "q C4 q D4 q E4 q F4 | q D4 q E4 hr")
  eq(paw.written.place(clip:notes()[6]), 5, "the second note")
end)

test("written: two pieces of a comp that play one take again are one clip, with each note where it was", function()
  local view, clip = song("i=8tcdefga<Esc>")
  play_late(clip, { 0.02, 0.05, -0.02, 0.03, 0.01, 0.04 })
  paw.takes.new(clip.id)
  local before, page, part = played(clip), written(view), paw.parts()[1]
  local other = paw.takes.of(clip).active == 1 and 2 or 1
  paw.takes.comp(part.id, other, 4 / 3, 8)
  eq(#part:clips(), 2, "two pieces")
  paw.takes.comp(part.id, 3 - other, 4 / 3, 8)
  local clips = part:clips()
  eq({ #clips, played(clips[1]) }, { 1, before })
  eq(api.clip_unsettled(clips[1].id), false, "the join says what it did")
  eq(pages(view), page)
end)

test("written: a paste takes away the notes that it covers in the sound or on the page, and no other", function()
  for _, row in ipairs({
    { "the note before ends late", { 1, 0.98, 1 }, 60, 0, "yihP", "0+1 0.98+1 2+1 3+1", "q C4 q C4 q E4 q E4" },
    {
      "a short note is covered on the page",
      { 1, 1.02, 0.3 },
      60,
      1.5,
      "P",
      "0+1 1.5+1 2+1 3+1",
      "q C4 er e C4 q E4 q E4",
    },
    { "after a short note", { 3, 2, 0.8 }, 64, 2, "yihp", "0+1 1+1 2+0.8 2.8+0.8", "q C4 q C4 q E4 q E4" },
  }) do
    local view, clip = song("iccee<Esc>")
    local index, start, length = unpack(row[2])
    if index == 1 then index = 2 end
    local n = clip:notes()[index]
    clip:set_note(index, { start = start, length = length, meta = paw.written.plays(n, start, length) })
    paw.opt.note_grid = "1/8"
    roll:edit(clip)
    paw.ui.focus("pianoroll")
    roll:set(60, 0)
    keys("yih")
    roll:set(row[3], row[4])
    keys(row[5])
    eq(played(clip):gsub("/%d+", ""), row[6], row[1])
    eq(pages(view):match("^[^|]+ "):gsub(" $", ""), row[7], row[1])
  end
end)

test("written: on a grid that swings, a command counts its lines, and the page has the straight ones", function()
  local view, clip = song("i=8cdefgab=<Esc>")
  paw.opt.note_grid, paw.opt.swing = "1/8", 66
  roll:edit(clip)
  paw.ui.focus("pianoroll")
  for _, row in ipairs({
    { "ggVG=", "0 0.66 1 1.66 2 2.66 3", "e C4 e D4 e E4 e F4 e G4 e A4 e B4 er | R" },
    { "ggVG>", "0.66 1.32 1.66 2.32 2.66 3.32 3.66", "er e C4 e D4 e E4 e F4 e G4 e A4 e B4 | R", { 2, 4, 6 } },
    { "ggVG=", "0.66 1 1.66 2 2.66 3 3.66", "er e C4 e D4 e E4 e F4 e G4 e A4 e B4 | R" },
    { "ggVGgzr", "0.66 1 1.66 2 2.66 3 3.66", "er e B4 e A4 e G4 e F4 e E4 e D4 e C4 | R" },
    { "ggVG<lt>", "0 0.34 1 1.34 2 2.34 3", "e B4 e A4 e G4 e F4 e E4 e D4 e C4 er | R", { 2, 4, 6 } },
  }) do
    keys(row[1])
    local starts = {}
    for i, n in ipairs(clip:notes()) do
      starts[i] = string.format("%.3g", n.start)
    end
    eq(table.concat(starts, " "), row[2], row[1])
    eq(pages(view), row[3], row[1])
    eq(paw.util.sorted_keys(view.far_of(clip.id)), row[4] or {}, row[1] .. ": the notes with the sign of a late one")
    roll:edit(clip)
    paw.ui.focus("pianoroll")
  end
  keys("ggVG=")
  local last = clip:notes()[7]
  clip:set_note(7, { start = 3.05, meta = paw.written.plays(last, 3.05, last.length) })
  keys("ggVGgzr")
  local starts = {}
  for i, n in ipairs(clip:notes()) do
    starts[i] = string.format("%.3g", n.start)
  end
  eq(
    table.concat(starts, " "),
    "0.05 0.66 1 1.66 2 2.66 3",
    "the late note is as late at its new line, and the others are on theirs"
  )
  local second = clip:notes()[2]
  clip:set_note(2, { start = 0.61, meta = paw.written.plays(second, 0.61, second.length) })
  roll:set(second.pitch, 0.66)
  keys("dl")
  eq(pages(view), "e C4 er e E4 e F4 e G4 e A4 e B4 er | R", "a cell has the note that plays a little before its line")
end)

test(
  "written: a cut in a project of an older paw, whose tuplets do not say where they were, keeps the tuplets",
  function()
    local view, clip = song("i=4cd=4tdef=4tgab=2c<Esc>")
    local whole = "q C4 q D4 3{q D4 q E4 q F4} | 3{q G4 q A4 q B4} h C5"
    eq(written(view), whole, "the phrase")
    local meta = clip:get().meta
    for _, tuplet in ipairs(meta.notation.tuplets) do
      tuplet.from, tuplet.len = nil, nil
    end
    api.clip_set(clip.id, "meta", meta)
    cut(1)
    local halves = "q C4 qr hr || qr q D4 3{q D4 q E4 q F4} | 3{q G4 q A4 q B4} h C5"
    eq(pages(view), halves, "each half has its tuplets")
    paw.ui.focus("arrange")
    paw.cursor.set_beat(0)
    keys("J")
    view:edit(paw.parts()[1]:clips()[1])
    eq(written(view), whole, "and a join has them all")
  end
)

-- Any sequence of commands ----------------------------------------------------------------------

--- The notes on the page as they are read now: by id, where each is written
--- and for how long, in beats of the clip.
local function on_page(view, clip)
  view:edit(clip)
  local sc = view.score_of(clip:get())
  local D, midi = require("notation.doc"), require("notation.midi")
  local out = {}
  for id, w in pairs(midi.written(sc)) do
    out[midi.midi_id(id)] = { place = (D.origin(sc) + w.s) / D.Q, len = w.len / D.Q }
  end
  return out
end

--- The commands of the property below. Each does something with the clip as
--- a user does, and with the model: `model[id]` is where the note is written
--- and for how long. `at` is one of the notes, `beat` a line of the grid.
local COMMANDS = {
  ["move by keys"] = function(s, at, by)
    at = s.here(at)
    local step = s.dice(3)
    s.keys(step .. (by < 0 and "H" or "L"))
    s.model[at.id].place = s.model[at.id].place + step / 4 * (by < 0 and -1 or 1)
  end,
  ["move all"] = function(s)
    local later = s.shifted <= 0
    s.keys(later and "ggVG>" or "ggVG<lt>")
    s.shifted = s.shifted + (later and 1 or -1)
    s.each(function(m) m.place = m.place + (later and 0.25 or -0.25) end)
  end,
  ["move by the mouse"] = function(s, at, _, beat)
    paw.frontend.act.move_note(s.clip.id, at.index, beat, at.pitch)
    s.model[at.id].place = beat
  end,
  ["drag on the grid"] = function(s, at, by)
    paw.frontend.act.drag_notes(s.clip.id, at.index, by, 0, false, false)
    s.model[at.id].place = s.find(at.id).start
  end,
  ["drag off the grid"] = function(s, at, by) paw.frontend.act.drag_notes(s.clip.id, at.index, by / 9, 0, false, true) end,
  ["resize by keys"] = function(s, at, by)
    at = s.here(at)
    s.keys(by < 0 and "<A-h>" or "<A-l>")
    s.ends(at)
  end,
  ["resize by the mouse"] = function(s, at)
    local length = s.dice(8) / 4
    paw.frontend.act.resize_note(s.clip.id, at.index, length)
    s.model[at.id].len = length
  end,
  ["resize off the grid"] = function(s, at) paw.frontend.act.stretch_notes(s.clip.id, at.index, 0, 0.07, true) end,
  humanize = function(s) s.keys("ggVG4gzh") end,
  groove = function(s) s.keys(":musicops.apply quantize grid=0.25 strength=0.7 swing=0.3<CR>") end,
  staccato = function(s) s.keys("ggVGgzt") end,
  legato = function(s) s.keys("ggVGgzl") end,
  quantize = function(s) s.keys(":%quantize 1/16<CR>") end,
  ["quantize by ="] = function(s) s.keys("ggVG=") end,
  ["quantize by the mouse"] = function(s) paw.frontend.act.quantize_notes(s.clip.id) end,
  paste = function(s, at, _, beat)
    at = s.here(at)
    local known, others = {}, 0
    for _, n in ipairs(s.clip:notes()) do
      known[n.id] = true
      local near = math.abs(n.start - at.start) < 0.1 or n.pitch == at.pitch and math.abs(n.start - beat) < 1
      if near and n.id ~= at.id then others = others + 1 end
    end
    if others > 0 then return end
    s.keys("yih")
    roll:set(at.pitch, beat)
    s.keys("P")
    for _, n in ipairs(s.clip:notes()) do
      if not known[n.id] then s.model[n.id] = { place = beat, len = s.model[at.id].len } end
    end
  end,
  reverse = function(s)
    local first, last, known = math.huge, 0, true
    s.each(function(m) known = known and m.len end)
    if not known then return end
    s.each(function(m)
      first, last = math.min(first, m.place), math.max(last, m.place + m.len)
    end)
    s.keys("ggVGgzr")
    s.each(function(m) m.place = first + last - m.place - m.len end)
  end,
  ["a start that is told to no one"] = function(s, at, by)
    s.clip:set_note(
      at.index,
      { start = at.start + (at.start > s.model[at.id].place and -1 or 1) * (0.03 + by * by / 30) }
    )
  end,
  ["a length that is told to no one"] = function(s, at) s.clip:set_note(at.index, { length = at.length * 0.93 }) end,
  ["save and open"] = function(s)
    s.keys(":w! " .. s.file .. "<CR>")
    s.keys(":e! " .. s.file .. "<CR>")
    s.clip = paw.parts()[1]:clips()[1]
  end,
  ["split and join"] = function(s)
    for _, n in ipairs(s.clip:notes()) do
      local m = s.model[n.id]
      if n.start < 8 and n.start + n.length > 8 then m.len = math.min(m.len or 0, 8 - m.place) end
      if m.len and m.len <= 0 then m.len = nil end
    end
    paw.ui.focus("arrange")
    paw.cursor.set_beat(8)
    s.keys("S")
    paw.cursor.set_beat(0)
    s.keys("J")
    s.clip = s.clip:part():clips()[1]
  end,
}

--- Whether a value of notation, or some tied, can last `beats`.
local function is_value(beats)
  for _, parts in ipairs({ 32, 48, 80, 112 }) do
    if math.abs(beats * parts - math.floor(beats * parts + 0.5)) < 1e-6 then return beats > 0 end
  end
  return false
end

--- A song of bars 3 to 4 of a clip of six, and the model of its page.
local function property_song(seed)
  local s = { dice = dice(seed), shifted = 0, model = {}, file = T.scratch_dir("written") .. "/song" }
  local view, clip = song("<Esc>")
  clip.length = 24
  view:edit(clip)
  view:set(35, 8)
  local typed = "i"
  local room = 8
  while room > 0 do
    local value = ({ 2, 4, 8, 16 })[s.dice(4)]
    if 4 / value <= room then
      typed = typed .. "=" .. value .. ({ "c", "d", "e", "f", "g", "a", "b" })[s.dice(7)]
      room = room - 4 / value
    end
  end
  keys(typed .. "<Esc>")
  s.clip, s.typed = clip, typed
  for _, n in ipairs(clip:notes()) do
    s.model[n.id] = { place = n.start, len = n.length }
  end
  function s.find(id)
    for i, n in ipairs(s.clip:notes()) do
      if n.id == id then return { id = id, index = i, start = n.start, length = n.length, pitch = n.pitch } end
    end
  end
  --- Put the cursor on the note `at`. Gives the note that is there: another
  --- one of the pitch can sound over it.
  function s.here(at)
    roll:set(at.pitch, at.start + 0.01)
    return s.find(s.clip:note_at(roll.pitch, roll:beat()).id)
  end
  function s.keys(text)
    keys(text)
    paw.flush()
  end
  function s.each(fn)
    for _, n in ipairs(s.clip:notes()) do
      fn(s.model[n.id])
    end
  end
  --- The end of the note `at` went to a line, and its written end too.
  function s.ends(at)
    local now, m = s.find(at.id), s.model[at.id]
    if now.length == at.length then return end
    local len = now.start + now.length - m.place
    m.len = len > 1e-3 and len or nil
  end
  return view, s
end

--- What is wrong with the page after a command, or nil.
local function wrong(view, s)
  local page = on_page(view, s.clip)
  local list = {}
  for _, n in ipairs(s.clip:notes()) do
    local m, w, own = s.model[n.id], page[n.id], n.meta.notation
    if not m then return "a note that the model does not have" end
    if own.len and not is_value(own.len) then return string.format("n%d keeps the length %g", n.id, own.len) end
    if own.len and m.len and math.abs(own.len - m.len) > 1e-3 then
      return string.format("n%d keeps the length %g, not %g", n.id, own.len, m.len)
    end
    if not w or math.abs(w.place - m.place) > 1e-3 then
      return string.format("n%d is written at %s, not at %g", n.id, w and string.format("%g", w.place), m.place)
    end
    list[#list + 1] = { id = n.id, place = m.place, len = m.len or w.len }
  end
  for id, w in pairs(page) do
    if not is_value(w.len) then return string.format("n%d is written %.9g beats long", id, w.len) end
  end
  for _, a in ipairs(list) do
    local alone = true
    for _, b in ipairs(list) do
      alone = alone and (a == b or b.place >= a.place + a.len - 1e-6 or b.place + b.len <= a.place + 1e-6)
    end
    if alone and math.abs(page[a.id].len - a.len) > 1e-3 then
      return string.format("n%d is written %g beats long, not %g", a.id, page[a.id].len, a.len)
    end
  end
end

test("written: after any commands the page is what the commands wrote, and each length is a value", function()
  T.extension("musicops")
  local names = {}
  for name in pairs(COMMANDS) do
    names[#names + 1] = name
  end
  table.sort(names)
  local used = {}
  for seed = 1, 24 do
    local view, s = property_song(seed)
    local log = { "seed " .. seed .. ", " .. s.typed .. ":" }
    for _ = 1, 8 do
      paw.opt.note_grid, paw.opt.musicops_seed = "1/16", seed
      roll:edit(s.clip)
      paw.ui.focus("pianoroll")
      local list = s.clip:notes()
      local at = s.find(list[s.dice(#list)].id)
      local name = names[s.dice(#names)]
      local by = (s.dice(2) == 1 and -1 or 1) * s.dice(3) / 4
      log[#log + 1] = string.format("%s (n%d at %.3f, %g)", name, at.id, at.start, by)
      COMMANDS[name](s, at, by, 2 + s.dice(64) / 4)
      used[name] = true
      api.undo_checkpoint()
      local problem = wrong(view, s)
      if problem then error(problem .. "\n  " .. table.concat(log, "\n  "), 0) end
    end
  end
  eq(#names, #paw.util.sorted_keys(used), "each command had its turn")
end)

-- With the signs --------------------------------------------------------------------------------

--- Every note a little early or late, by less than an eighth of a beat.
local function humanize(clip, roll_dice)
  local notes = clip:notes()
  for i, n in ipairs(notes) do
    local start = math.max(0, n.start + (roll_dice(19) - 10) / 100)
    notes[i] = paw.util.merge(n, { start = start, meta = paw.written.plays(n, start, n.length) })
  end
  clip:set_notes(notes)
end

test(
  "written: a slur, a line and a hairpin of a voice start and end where they are written when the notes are late",
  function()
    local _, model = T.extension("notation", "notation.model")
    for seed = 1, 40 do
      local roll_dice = dice(seed)
      local view, clip = song("")
      local notes, marks = {}, {}
      for voice = 1, 2 do
        local starts, at = {}, 0
        while at < 8 do
          local length = math.min(8 - at, roll_dice(4) / 2)
          starts[#starts + 1] = at
          notes[#notes + 1] = T.note(voice == 1 and 71 + roll_dice(6) or 58 + roll_dice(6), at, length)
          notes[#notes].meta = { notation = { voice = voice, at = at, len = length } }
          at = at + length
        end
        for _, kind in ipairs({ "slur", "line", "hairpin" }) do
          local from = roll_dice(#starts - 1)
          marks[#marks + 1] = {
            id = "k" .. #marks + 1,
            kind = kind,
            value = ({ line = voice == 1 and "gliss" or "ottava", hairpin = "cresc" })[kind],
            voice = voice,
            at = starts[from],
            to = starts[from + roll_dice(#starts - from)],
          }
        end
      end
      clip:set_notes(notes)
      api.clip_set(clip.id, "meta", { notation = { version = 1, marks = marks } })
      local function page()
        local out = { written(view) }
        for _, ev in ipairs(model.events(view:layout())) do
          for _, link in ipairs(ev.links or {}) do
            out[#out + 1] = string.format("%dv%g..%g", ev.voice, ev.start, link.to.start)
          end
        end
        local score = view.score_of(clip:get())
        local frame, midi = require("notation.doc").frame(score), require("notation.midi")
        for _, mk in ipairs(score.marks) do
          out[#out + 1] = string.format(
            "%s v%s %g..%g",
            mk.kind,
            mk.voice,
            midi.at_of(score, frame, mk.from),
            midi.at_of(score, frame, mk.to)
          )
        end
        return table.concat(out, "; ")
      end
      local before = page()
      humanize(clip, roll_dice)
      eq(page(), before, "seed " .. seed)
    end
  end
)

--- The signs of the notes and the rests of the page, as "note 2 fermata".
local function signs_of(view)
  local out = {}
  for _, ev in ipairs(require("notation.model").events(view:layout())) do
    if ev.art and next(ev.art) then
      out[#out + 1] = ev.kind .. " " .. ev.start .. " " .. table.concat(paw.util.sorted_keys(ev.art), " ")
    end
  end
  return table.concat(out, ", ")
end

test("written: a late note that filled a rest has the sign of the rest, and goes and comes back with it", function()
  local view, clip = song("icd<Esc>")
  view:set(nil, 2)
  keys("<localleader>afermata<CR>")
  clip:add_note(T.note(65, 2, 1))
  local page, sign = written(view), signs_of(view)
  eq({ page, sign }, { "q C4 q D4 q F4 qr | R", "note 2 fermata" }, "a note of the roll")
  clip:set_note(3, { velocity = 80 })
  play_late(clip, { 0.05, -0.05, 0.09 })
  eq({ written(view), signs_of(view) }, { page, sign }, "late")
  view:set(nil, 2)
  keys("dl")
  eq({ written(view), signs_of(view) }, { "q C4 q D4 hr | R", "" }, "the note goes with its sign")
  keys("P")
  eq({ written(view), signs_of(view) }, { page, sign }, "and comes back with it")
end)

test("written: a played note that gets a staccato is written where the page had it, however it plays", function()
  local view, clip = song("")
  clip:set_notes({ T.note(60, 0, 1), T.note(62, 1.05, 1), T.note(64, 2, 1) })
  paw.flush()
  view:set(nil, 1)
  keys("g'")
  local own = clip:notes()[2].meta.notation
  eq({ own.at, own.from, own.len }, { 1, 1.05, 1 })
  eq({ api.clip_unsettled(clip.id), written(view) }, { false, "q C4 q D4' q E4 qr | R" })
end)

test("written: a staff with no clip and a staff of two players keep the written places of their notes", function()
  local view = T.extension("notation")
  local function score_of(...)
    T.fresh()
    keys(":score.staves<CR>i" .. table.concat({ ... }, "<CR>") .. "<Esc>:w<CR>gg<CR>")
    paw.keymap.set_mode("n")
    view.value, view.dots, view.voice, view.triplets = 1, 0, 1, false
    view:set(35, 0)
  end
  score_of("Viola")
  keys("icd<Esc>")
  local clip = paw.parts()[1]:clips()[1]
  local first = clip:notes()[1].meta.notation
  eq({ first.at, first.len }, { 0, 1 }, "the first note of the staff has its place")

  score_of("Flauto 1", "Flauto 2")
  local clips = {}
  for i, part in ipairs(paw.parts()) do
    clips[i] = part:add_clip({ start = 0, length = 8, notes = {} })
    paw.flush()
    view:edit(clips[i])
    view:set(35, 0)
    keys("icdef<Esc>")
  end
  play_late(clips[1], { 0.05, 0.02, -0.05, 0.09 })
  play_late(clips[2], { 0.09, -0.04, 0.03, -0.02 })
  keys(":score<CR>:s1,s2 staff.condense<CR>gg0")
  local unit = require("notation.parts").score_layout().units[1]
  eq(unit.condensed[1], "a2", "late notes are the same music")
  view:set(nil, 2)
  keys("vl>")
  eq(
    { played(clips[1]), played(clips[2]) },
    { "0.05+1/100 1.02+1/100 2.95+1/100 4.09+1/100", "0.09+1/100 0.96+1/100 3.03+1/100 3.98+1/100" },
    "a step of both"
  )
  view:set(nil, 3)
  keys(":s1 notation.transpose 2<CR>")
  eq(
    { clips[1]:notes()[3].pitch, clips[2]:notes()[3].pitch },
    { 66, 66 },
    "a command on the staff is for each one time"
  )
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
    no_marks(view)
    eq(velocities(clip), table.concat(first, " "), table.concat(log, " ") .. " then no mark")
  end
end)

test("loudness: `g@` again changes nothing, and bar by bar it gives what it gives for the phrase at once", function()
  local whole = "50 52 51 53 64 55 46 57"
  for _, row in ipairs({
    { "the phrase", { { 0, "ggVGg@<CR>", whole }, { 0, "ggVGg@<CR>", whole } } },
    {
      "each bar",
      {
        { 0, "g@ib<CR>", "50 52 51 53 113 104 95 106" },
        { 0, "g@ib<CR>", "50 52 51 53 113 104 95 106" },
        { 4, "g@ib<CR>", whole },
      },
    },
    { "the last bar first", { { 4, "g@ib<CR>", "99 101 100 102 64 55 46 57" }, { 0, "g@ib<CR>", whole } } },
    {
      "one note",
      { { 1, "g@ih<CR>", "99 52 100 102 113 104 95 106" }, { 1, "g@ih<CR>", "99 52 100 102 113 104 95 106" } },
    },
  }) do
    local view, clip = song("icdefgabc<Esc>")
    dynamic(view, 0, "p")
    set_velocities(clip, { 99, 101, 100, 102, 113, 104, 95, 106 })
    for i, step in ipairs(row[2]) do
      local before = velocities(clip)
      view:set(35 + step[1], step[1])
      keys(step[2])
      keys("<Esc>")
      eq(velocities(clip), step[3], row[1] .. ", step " .. i)
      local said = T.screen(100, 24):find("each phrase is at the level of its dynamic already", 1, true) ~= nil
      eq(said, before == velocities(clip), row[1] .. ", step " .. i .. ": the message")
    end
  end
end)

test("loudness: `g@` starts from new for a note that was typed again or that another hand changed", function()
  local all, soft = { 100, 100, 100, 100, 100, 100, 100, 100 }, "52 52 52 52 52 52 52 52"
  for _, row in ipairs({
    { "typed again", { { 0, "ggVGg@<CR>", soft }, { 4, "igabc<Esc>", soft }, { 0, "ggVGg@<CR>", soft } } },
    {
      "changed in the roll",
      {
        { 0, "g@ib<CR>", "52 52 52 52 100 100 100 100" },
        { { 110, 110, 110, 110, 100, 100, 100, 100 } },
        { 0, "ggVGg@<CR>", "62 62 62 62 52 52 52 52" },
      },
    },
  }) do
    local view, clip = song("icdefgabc<Esc>")
    dynamic(view, 0, "p")
    set_velocities(clip, all)
    for i, step in ipairs(row[2]) do
      if type(step[1]) == "table" then
        set_velocities(clip, step[1])
      else
        view:set(35 + step[1], step[1])
        keys(step[2])
        keys("<Esc>")
        eq(velocities(clip), step[3], row[1] .. ", step " .. i)
      end
    end
  end
end)

test("loudness: a step of the velocities below a mark stays when the mark goes", function()
  local view, clip = song("icdef<Esc>")
  set_velocities(clip, { 60, 90, 70, 110 })
  dynamic(view, 0, "p")
  roll:edit(clip)
  paw.ui.focus("pianoroll")
  keys("ggVG}")
  view:edit(clip)
  paw.ui.focus("notation")
  no_marks(view)
  eq(velocities(clip), "70 100 80 120", "each note is ten louder than it was before the mark")
end)

test("loudness: a note typed under a dynamic is at its level, whatever the phrase before it was", function()
  local view, clip = song("icdef<Esc>")
  set_velocities(clip, { 64, 80, 64, 64 })
  dynamic(view, 0, "p")
  view:set(39, 4)
  keys("ig<Esc>")
  eq(velocities(clip), "52 68 52 52 52", "the G is at the p")
end)

test(
  "loudness: a mark that goes leaves a note that was put in below it, and `g@` moves only the notes it is on",
  function()
    local view, clip = song("icdef<Esc>")
    set_velocities(clip, { 64, 80, 64, 60 })
    dynamic(view, 0, "ff")
    eq(velocities(clip), "112 127 112 108", "ff")
    view:set(36, 1)
    keys("g@l")
    eq(velocities(clip), "112 127 112 108", "`g@` on the accented note alone keeps its accent")
    clip:set_note(3, { velocity = 40 })
    api.undo_checkpoint()
    dynamic(view, 0, "ff")
    dynamic(view, 0, "off")
    eq(velocities(clip), "64 80 40 60", "the note that the ff never pushed keeps its velocity")
  end
)
