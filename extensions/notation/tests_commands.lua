--- What a command writes on the page, for any phrase and any selection: the
--- page of a phrase that nobody humanized is the one of `PAGES`, and the page
--- of the same phrase humanized first is the same. Loaded by tests/suite.lua.
local T = ...
local paw = require("paw")
local api = paw.api
local roll = paw.ui.views:get("pianoroll")

--- Whole numbers from 1 to `n`, the same for the same seed.
local function dice(seed)
  local state = (seed * 7919 + 13) % 2147483647
  local function roll_dice(n)
    state = (state * 16807) % 2147483647
    return 1 + math.floor(state / 7) % n
  end
  for _ = 1, 5 do
    roll_dice(1)
  end
  return roll_dice
end

--- What a beat or two of a phrase can be: how long, the lengths of its notes
--- (below 0 for a rest), and the tuplet that they are.
local RHYTHMS = {
  { 1, { 1 } },
  { 2, { 2 } },
  { 1, { -1 } },
  { 1, { 0.5, 0.5 } },
  { 1, { -0.5, 0.5 } },
  { 1, { 0.75, 0.25 } },
  { 1, { 0.25, 0.5, 0.25 } },
  { 1, { 0.25, 0.25, 0.25, 0.25 } },
  { 1, { 0.125, 0.125, 0.25, 0.5 } },
  { 2, { 1.5, 0.5 } },
  { 2, { 1.25, 0.75 } },
  { 1, { 1 / 3, 1 / 3, 1 / 3 }, { 3, 2 } },
  { 1, { 1 / 3, 1 / 3, 1 / 3 }, { 3, 2 } },
  { 1, { 2 / 3, 1 / 3 }, { 3, 2 } },
  { 2, { 2 / 3, 2 / 3, 2 / 3 }, { 3, 2 } },
  { 1, { 0.2, 0.2, 0.2, 0.2, 0.2 }, { 5, 4 } },
}

--- A phrase of a bar and a half, some notes with another two octaves up, and
--- in some phrases a second voice below: `{ notes, tuplets, text }`.
local function phrase(d)
  local notes, tuplets, text, at = {}, {}, {}, 0
  local function add(pitch, start, length, voice)
    local own = { at = start, len = length, voice = voice }
    notes[#notes + 1] = { pitch = pitch, start = start, length = length, velocity = 80, meta = { notation = own } }
  end
  while at < 6 do
    local rhythm = RHYTHMS[d(#RHYTHMS)]
    local room, tuplet = rhythm[1], rhythm[3]
    if at + room <= 6 and at % room == 0 then
      if tuplet then
        local tp = { start = at, length = room, n = tuplet[1], normal = tuplet[2], staff = 1, voice = 1 }
        tp.from, tp.len = tp.start, tp.length
        tuplets[#tuplets + 1] = tp
      end
      local start = at
      for _, length in ipairs(rhythm[2]) do
        if length > 0 then
          local pitch = 65 + (#notes * 5 + d(2)) % 12
          add(pitch, start, length, 1)
          if d(6) == 1 then add(pitch + 15, start, length, 1) end
        end
        start = start + math.abs(length)
        text[#text + 1] = string.format("%.3g", length)
      end
      at = at + room
    end
  end
  if d(4) == 1 then
    for start = 0, 4, 2 do
      add(40 + d(8), start, 2, 2)
    end
    text[#text + 1] = "and a bass"
  end
  return { notes = notes, tuplets = tuplets, text = table.concat(text, " ") }
end

local function keys(text)
  T.keys(text)
  paw.flush()
end

--- Put the cursor on the note with this id.
local function on(s, id)
  for i, n in ipairs(s.clip:notes()) do
    if n.id == id then
      roll:set(n.pitch, n.start)
      return i, n
    end
  end
end

--- Give `op` each selection of the roll.
local SELECTIONS = {
  ["the note"] = function(s, op)
    on(s, s.a)
    keys(op .. "in")
  end,
  ["the chord"] = function(s, op)
    on(s, s.a)
    keys(op .. "ih")
  end,
  ["some notes"] = function(s, op)
    on(s, s.a)
    keys("v")
    on(s, s.b)
    keys(op)
  end,
  ["the bar"] = function(s, op)
    on(s, s.a)
    keys(op .. "ib")
  end,
  ["all"] = function(_, op) keys("ggVG" .. op) end,
}

local COMMANDS = {
  ["L"] = function(s)
    on(s, s.a)
    keys("L")
  end,
  ["2H"] = function(s)
    on(s, s.a)
    keys("2H")
  end,
  ["<A-l>"] = function(s)
    on(s, s.a)
    keys("<A-l>")
  end,
  ["<A-h>"] = function(s)
    on(s, s.a)
    keys("<A-h>")
  end,
  [":co+1"] = function(s)
    on(s, s.a)
    keys(":co+1<CR>")
  end,
  ["a drag"] = function(s) paw.frontend.act.drag_notes(s.clip.id, on(s, s.a), s.by, 0, false, false) end,
  ["a drag of the end"] = function(s) paw.frontend.act.stretch_notes(s.clip.id, on(s, s.a), 0, s.by, false) end,
  ["a cut and a join"] = function(s)
    paw.ui.focus("arrange")
    paw.cursor.set_beat(s.line)
    keys("S")
    paw.cursor.set_beat(0)
    keys("J")
  end,
}
for bar = 1, 2 do
  COMMANDS["dib on bar " .. bar .. " of the clip"] = function()
    paw.ui.focus("arrange")
    paw.cursor.set_beat(4 * bar - 3)
    keys("dib")
  end
end
for name, select in pairs(SELECTIONS) do
  for _, op in ipairs({ ">", "<lt>", "gzr", "gzd", "gzD" }) do
    COMMANDS[op .. " on " .. name] = function(s) select(s, op) end
  end
  COMMANDS["y on " .. name .. ", P on a line"] = function(s)
    select(s, "y")
    roll:set(64, s.line)
    keys("P")
  end
  if name ~= "all" then
    COMMANDS["d on " .. name .. ", P on a note"] = function(s)
      select(s, "d")
      if on(s, s.c) then keys("P") end
    end
  end
end
for _, name in ipairs({ "some notes", "all" }) do
  COMMANDS["<A-l> on " .. name] = function(s) SELECTIONS[name](s, "<A-l>") end
  COMMANDS["<A-h> on " .. name] = function(s) SELECTIONS[name](s, "<A-h>") end
end

local NAMES = paw.util.sorted_keys(COMMANDS)
local GRIDS = { { "1/16", 1 / 4 }, { "1/8T", 1 / 3 }, { "1/32", 1 / 8 }, { "1/8", 1 / 2 }, { "1/16T", 1 / 6 } }

--- Give the phrase of `seed` one command, with its notes humanized first or
--- not. Gives the page of each clip then, and what was done.
local function page_after(seed, humanized)
  T.fresh()
  local view = T.extension("notation")
  T.extension("musicops")
  local d = dice(seed)
  local own = phrase(d)
  local part = paw.add_part({ name = "Lead" })
  local s = { clip = part:add_clip({ start = 0, length = 16, name = "tune", notes = own.notes }) }
  api.clip_set(s.clip.id, { meta = { notation = { tuplets = own.tuplets } } })
  paw.flush()
  paw.keymap.set_mode("n")
  local list = s.clip:notes()
  local grid, i = GRIDS[d(#GRIDS)], d(#list)
  local lines = math.floor(8 / grid[2] + 0.5)
  s.a, s.b, s.c = list[i].id, list[math.min(#list, i + d(4) - 1)].id, list[d(#list)].id
  s.line, s.by = d(lines) * grid[2], (d(2) == 1 and -1 or 1) * d(3) * grid[2]
  local name = NAMES[1 + seed % #NAMES]
  if humanized then
    for _, n in ipairs(list) do
      local start = math.max(0, n.start + (d(2001) - 1001) / 1000 * 0.045)
      local length = n.length * (0.88 + d(200) / 1000)
      n.meta = paw.written.plays(n, start, length)
      n.start, n.length = start, length
    end
    s.clip:set_notes(list)
  end
  paw.opt.note_grid = grid[1]
  roll:edit(s.clip)
  paw.ui.focus("pianoroll")
  paw.cursor.set_beat(0)
  COMMANDS[name](s)
  keys("<Esc>")
  local pages = {}
  for k, clip in ipairs(part:clips()) do
    view:edit(clip)
    paw.flush()
    pages[k] = T.notation_written(view)
  end
  local done = "seed %d, %s with the grid %s on note %d of <%s>"
  return table.concat(pages, " || "), done:format(seed, name, grid[1], i, own.text)
end

--- The page after the command of each seed, with no empty bars at its end:
--- Each command has one. paw wrote these pages also before a note kept a
--- written place, and played the notes on their lines then.
local PAGES = {
  [2] = "q <F#4 A5> qr qr 3{e Fn4 e A4 e D5} | e. G#4 s C#5 q F4 hr",
  [11] = "hr qr 6{er e. G4 sr} | 3{e <C5 Eb6> e Bb4 e <D5 F6>} t C#5 t F4 s Bn4 e Eb5 hr",
  [25] = "h G4 3{q C5 qr q <A4 C6>} | q~ G#4 s G4 e. C#5 hr",
  [26] = "R",
  [30] = "3{q F#4 e B4} qr 3{q E5 q A4 q D5} | e G#4 e~ C5 e C5 e F#4 qr q <Bb4 C#6>",
  [44] = "qr e <G4 Bb5> e E5 3{q A4 q Eb5 q G4} | h C5 hr",
  [65] = "s <G4 Bb5> s F4 s Bb4 tr t~ D5 t D5 tr sr er h G#4 | s C#5 s <F#4 A5> s Eb5 s G#4 qr hr",
  [72] = "e. G4 s B4 qr q~ D5 s D5 e. G#4 | s <Bb3 C#5 E6> e B4 s Eb5 q G#4 hr",
  [91] = "3{q <E4 F#4 A5> e E5} qr q Bb4 t Eb5 t G#4 s C#5 e Fn4 | h B(n)4 hr",
  [99] = "5{s G4 s <B4 D6> t Bb4 tr s <D5 F6> s C5} s F4 s B4 sr s Eb5 3{e. A4 sr e <C#5 E6>} e Cn5 sr s F4 | s Bb4 s Eb5 sr s G#4 er e C5 hr",
  [104] = "q. <F#4 A5> e E5 hr | 3{e Bb4 e Eb5 e G#4} s C#5 s <F(n)4 G#5> s E5 s G4 hr",
  [109] = "er e F#4 e B4 e~ <Fn4 G#5> s <F4 G5> s D5 e~ G#4 q~ G4 | e G4 er e C#5 s F4 s~ B4 s B4 s Eb5 er qr",
  [111] = "q. G4 e B4 q. F4 e <A4 C6> | sr 3{e G#4 e <C#5 E6> e Bb4} e.~ Eb5 s E5 e.r qr",
  [115] = "h G4 e. <B4 D6> s Bb4 er e D5 | e. G#4 s C#5 er e F4 hr",
  [123] = "h G4 s C5 e F4 s <Bb4 C#6> qr || R",
  [129] = "e G4 3{e C5 s F4} s. Bb4 t D5 sr s G4 e.r s C5 qr",
  [142] = "q~ G4 s G4 e. C5 3{q E5 e <A4 C6>} t G#4 t <C5 Eb6> s Bb4 e Eb5 | s A4 t E4 tr er qr hr",
  [154] = "sr e G4 s~ C5 s C5 e E5 t Bb4 t Eb5 s G4 e C5 s F4 e <B4 C#6> s G#4 sr | 3{q C#5 e G(n)4} q B(n)4 hr",
  [166] = "3{q G4 q <B4 D6> qr} hr | sr e Bb4 s Eb5 qr hr",
  [181] = "3{q F#4 q B4 q Fn4} e. A4 s Eb5 qr | s G4 s C#5 sr s F#4 q <B4 D6> hr",
  [192] = "s G4 e C5 s E5 e <Bb4 C#6> e G4 q. C#5 e F4 | q. Bb4 e Eb5 hr",
  [193] = "t <F#4 A5> t E5 s A4 e Eb5 s G#4 s C#5 s Fn4 s Bb4 q E5 s G4 s C5 s F#4 s Bn4 | q. F(n)4 e A4 hr | q. F4 e A4 hr",
  [198] = "qr 3{q F#4 e~ B4} e B4 er s Fn4 e <A4 C6> s <G4 Bb5> | e F#4 e Bb4 e E5 e~ A4 e A4 er qr",
  [213] = "qr e F#4 s. B4 tr s Fn4 e Bb4 s Eb5 3{e G4 e C5 e <F4 G#5>} | h Eb5 hr",
  [215] = "R | q~ B4 s B4 e. E5 hr",
  [220] = "h F#4 e B4 e~ Fn4 e F4 e Bb4 | 3{h Eb5 q G4} qr q C5 | w F#4",
  [230] = "q B4 e F#4 e C#5 q A4 s E5 s Bb4 s Fn4 s Cn5 | q <Eb5 F#6> s Bb4 e <Bn4 D6> s F#4 hr",
  [234] = "3{q G4 q C5 q E5} 3{q A4 q D5 q G4} | qr s C#5 s F#4 s Bb4 s Eb5 hr",
  [237] = "er s G4 s Bb4 s <C5 E5 G6> s C#5 s F#4 sr 3{s. E5 t Cn5 e B4 e <D5 F6>} e C#5 e Fn4 | s Bb4 s <E5 G6> s C#5 s F#4 er e Cn5 hr",
  [254] = "q. F#4 e C5 s E5 s A4 s Eb5 s G4 3{s.r e~ C5 t C5 e F4} | q B4 qr hr",
  [269] = "q. G4 e C5 3{q F4 e Bb4} 5{e <D5 F6> s <B4 C5 Eb6> s E5 s G#4} | 3{q C#5 e F#4} qr hr",
  [272] = "h G4 er e C5 3{e F4 e Bb4 e D5} | w G4",
  [276] = "q. F#4 e C5 qr 3{q E5 s A4 sr} | e <D5 F6> e C5 3{e F(n)4 e B4 e Eb5} hr",
  [280] = "h G4 er e B4 3{e E5 e A4 e D5} | s F#4 s D5 s A4 s E5 e Bb4 s Fn4 t C5 t G#4 hr",
  [287] = "h <G4 Bb5> q <E4 E5> e. Bb4 s D5 | 3{e G4 e C5 e F4} 3{e Bb4 e Eb5 e A4} hr",
  [293] = "3{q G4 e C5} 3{e F4 e A4 e D5} t G4 t C5 s F#4 e Bb4 q E5 | 3{q A4 q D5 q F#4} hr",
  [297] = "e. F#4 s <B4 D6> er e A4 q~ <Eb5 F#6> s <E5 F6> s C#5 3{e.~ Fn4} | 3{s F4 e B4} 3{q E(n)5 e G#4} er hr",
  [306] = "q. G4 e C5 3{e.r s E5 q <Bb4 C#6> q <G#4 B5>} | h F4 hr",
  [308] = "3{q <G4 Bb5> e F4} qr 3{e A4 e Eb5 e G#4} s C5 e F4 s Bb4 | q E(n)5 e. A4 sr hr",
  [323] = "3{q G4 e C5} t F4 t <A4 C6> s G#4 e C#5 hr | qr s. F4 t Bb4 er hr",
  [327] = "e. G4 s B4 q F4 qr 3{e <A4 C6> e G#4 e C#5} | 3{e F4 e B4 e E5} 3{e G#4 e C#5 e Gn4} hr",
  [340] = "h F#4 e <C5 Eb6> e Bb4 er e Eb5 | 3{e G4 e C5 e F#4} qr hr",
  [348] = "h G4 e B4 e F4 3{q Bb4 e Eb5} | q~ <G#4 B5> s <G4 B5> e. F#4 hr",
  [352] = "3{er e <G4 B4> e E5} e. Bb4 s <D5 F6> 3{e C5 e F#4 e Bn4} s E5 e A4 s D5 | h F#4 hr",
  [367] = "q~ G4 s G4 e. <C5 Eb6> 3{q A4 q D5 q G#4} | qr 3{q C#5 e F#4} hr",
  [370] = "qr 3{e F#4 e B4 e E5} h A4 | q Eb5 qr hr",
  [377] = "q F#4 e. C5 s Fn4 3{q A4 q D5 q G4} | q~ C5 s C5 e. F4 hr",
  [391] = "3{q G4 q B4 q F4} 3{e Bb4 e <D5 F6> e C#5} 3{e F#4 e Bn4 e E5} | 3{q G#4 q C#5 q Gn4} hr",
}

T.test("commands: a command writes the same page for a phrase as it is written and for it humanized", function()
  local used = {}
  for _, seed in ipairs(paw.util.sorted_keys(PAGES)) do
    used[seed % #NAMES] = true
    local page, done = page_after(seed)
    T.eq(page:gsub(" | R", ""), PAGES[seed], done)
    T.eq(page_after(seed, true), page, done .. ", humanized first")
  end
  T.eq(#paw.util.sorted_keys(used), #NAMES, "each command has a page")
end)
