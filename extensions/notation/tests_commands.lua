--- What a command writes on the page and what it plays, for any phrase and
--- any selection: the page of a phrase that nobody humanized is the one of
--- `ROWS`, and the page of the same phrase humanized first is the same.
--- Loaded by tests/suite.lua.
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
local SWINGING = { GRIDS[1], GRIDS[4] }

--- The seeds from here on have a grid that swings, and play on its lines.
local FIRST_SWING = 1000

--- Where line `beat` of the straight grid is in one of 58 % that swings.
local function swung(beat, step)
  if math.abs(beat / step % 2 - 1) > 1e-6 then return beat end
  return beat + math.floor(step * 0.16 * paw.timegrid.TPQ) / paw.timegrid.TPQ
end

--- What plays in a clip, to a thousandth of a beat: "start+length ...".
local function playing(clip)
  local out = {}
  local function short(beats) return string.format("%g", math.floor(beats * 1000 + 0.5) / 1000) end
  for i, n in ipairs(clip:notes()) do
    out[i] = short(n.start) .. "+" .. short(n.length)
  end
  return table.concat(out, " ")
end

--- Give the phrase of `seed` one command, with its notes humanized first or
--- not. Gives the page of each clip then, what was done, and what plays.
local function page_after(seed, humanized)
  T.fresh()
  local view = T.extension("notation")
  T.extension("musicops")
  local swings = seed >= FIRST_SWING
  local d = dice(seed)
  local own = phrase(d)
  local part = paw.add_part({ name = "Lead" })
  local s = { clip = part:add_clip({ start = 0, length = 16, name = "tune", notes = own.notes }) }
  api.clip_set(s.clip.id, { meta = { notation = { tuplets = own.tuplets } } })
  paw.flush()
  paw.keymap.set_mode("n")
  local list = s.clip:notes()
  local grids = swings and SWINGING or GRIDS
  local grid, i = grids[d(#grids)], d(#list)
  local lines = math.floor(8 / grid[2] + 0.5)
  s.a, s.b, s.c = list[i].id, list[math.min(#list, i + d(4) - 1)].id, list[d(#list)].id
  s.line, s.by = d(lines) * grid[2], (d(2) == 1 and -1 or 1) * d(3) * grid[2]
  if swings then s.line = swung(s.line, grid[2]) end
  local name = NAMES[1 + seed % #NAMES]
  for _, n in ipairs(list) do
    local start, finish = n.start, n.start + n.length
    if swings then
      start, finish = swung(start, grid[2]), swung(finish, grid[2])
    end
    local length = finish - start
    if humanized then
      start = math.max(0, start + (d(2001) - 1001) / 1000 * 0.045)
      length = length * (0.88 + d(200) / 1000)
    end
    n.meta = paw.written.plays(n, start, length)
    n.start, n.length = start, length
  end
  s.clip:set_notes(list)
  paw.opt.note_grid, paw.opt.swing = grid[1], swings and 58 or 50
  roll:edit(s.clip)
  paw.ui.focus("pianoroll")
  paw.cursor.set_beat(0)
  COMMANDS[name](s)
  keys("<Esc>")
  local pages, plays = {}, {}
  for k, clip in ipairs(part:clips()) do
    view:edit(clip)
    paw.flush()
    pages[k], plays[k] = T.notation_written(view), playing(clip)
  end
  local done = "seed %d, %s with the grid %s on note %d of <%s>"
  return table.concat(pages, " || "), done:format(seed, name, grid[1], i, own.text), table.concat(plays, " || ")
end

--- The page after the command of each seed, with no empty bars at its end,
--- and what the humanized phrase plays then. Each command has a row. paw wrote
--- these pages also before a note kept a written place, and played the same
--- for the rows that take the same notes.
local ROWS = {
  [26] = "R # ",
  [32] = "h F#4 q~ <B4 D6> s <B4 D6> e. <A4 C6> | q <G#4 B5> 3{q F(n)4 e Bb4} hr # 0.04+1.766 1.974+1.196 2.025+1.123 3.24+0.763 3.288+1.53 4.013+0.911 4.016+0.926 4.987+0.617 5.669+0.339",
  [75] = "3{e G4 e C5 e E5} er e <A4 C6> 3{e G4 e C#5 e F4} er e Bb4 || R # 0+0.3 0.355+0.296 0.667+0.322 1.524+0.498 1.539+0.528 2.032+0.336 2.342+0.313 2.688+0.322 3.534+0.466 || ",
  [81] = "e. G4 s B4 3{e E5 s A4} er 3{e Eb5 e G#4 e <C5 Eb6>} qr # 0+0.716 0.764+0.251 1.012+0.317 1.335+0.165 2.007+0.304 2.319+0.348 2.652+0.34 2.672+0.323",
  [84] = "5{s G4 s B4 t F4 tr s Bb4 s <D5 F6>} s C#5 s F4 s Bn4 s E5 3{e G#4 e D5 e F#4} s Cn5 s Fn4 s A4 s D5 | qr 3{e G(n)4 e C5 e F4} hr # 0+1.928 0+0.197 0.162+0.205 0.409+0.099 0.637+0.19 0.756+0.186 0.831+0.193 0.964+0.268 1.245+0.255 1.542+0.255 1.753+0.261 1.956+0.314 2.038+1.792 2.305+0.34 2.633+0.295 2.991+0.228 3.291+0.268 3.462+0.244 3.725+0.226 3.96+1.78 4.962+0.339 5.364+0.316 5.645+0.34",
  [91] = "3{q <E4 F#4 A5> e E5} qr q Bb4 t Eb5 t G#4 s C#5 e Fn4 | h B(n)4 hr # 0.035+0.623 0.035+0.623 0.037+0.636 0.037+0.636 0.656+0.36 0.656+0.36 2.029+0.98 2.029+0.98 3.012+0.131 3.012+0.131 3.143+0.125 3.143+0.125 3.238+0.25 3.238+0.25 3.504+0.48 3.504+0.48 3.98+1.9 3.98+1.9",
  [104] = "q. <F#4 A5> e E5 hr | 3{e Bb4 e Eb5 e G#4} s C#5 s <F(n)4 G#5> s E5 s G4 hr # 0+1.6 0.038+1.458 1.489+0.459 3.996+0.335 4.31+0.33 4.629+0.335 4.981+0.264 5.249+0.259 5.255+0.235 5.509+0.256 5.775+0.269",
  [134] = "s E5 e. <G4 Bb5> s <G#4 Bn5> e E5 s <F#4 A5> 3{q C#5 q Gn4 q <A4 C6>} | e. <B4 D6> s~ F#4 q F4 hr # 0+0.262 0.318+0.74 0.342+0.716 1.06+0.228 1.079+0.225 1.302+0.507 1.816+0.246 1.839+0.237 2.092+0.613 2.667+0.664 3.41+0.667 3.486+0.588 3.994+0.769 4.112+0.665 4.755+1.28",
  [145] = "qr 3{e G4 e B4 e E5} qr 3{e A4 e D5 e G4} | er e <C5 Eb6> 3{e <G4 Bb4> e <Bn4 Eb5> e <A4 En5>} qr 3{e A4 e D5 e G4} # 0.966+0.341 1.372+0.316 1.688+0.356 2.994+0.352 3.363+0.334 3.69+0.295 4.491+0.511 4.507+0.442 4.966+0.341 4.979+0.35 5.327+0.343 5.372+0.316 5.643+0.313 5.688+0.356 6.994+0.352 7.363+0.334 7.69+0.295",
  [154] = "sr e G4 s~ C5 s C5 e E5 t Bb4 t Eb5 s G4 e C5 s F4 e <B4 C#6> s G#4 sr | 3{q C#5 e G(n)4} q B(n)4 hr # 0.255+0.516 0.775+0.462 1.285+0.523 1.766+0.128 1.832+0.118 2.042+0.231 2.293+0.527 2.756+0.27 3.024+0.478 3.028+0.532 3.511+0.237 4.025+0.649 4.692+0.359 5.035+0.881",
  [156] = "t F#4 t B4 s <Fn4 G#5> e Eb5 q G#4 q~ C#5 s C5 e. F#4 | 3{q B4 q E(n)5 q A4} hr # 0+1.82 0+0.117 0.089+0.134 0.208+0.234 0.295+0.236 0.539+0.463 1.033+1.006 1.973+1.954 2.005+1.203 3.24+0.782 3.978+0.603 4.023+2.034 4.653+0.661 5.339+0.609",
  [181] = "3{q F#4 q B4 q Fn4} e. A4 s Eb5 qr | s G4 s C#5 sr s F#4 q <B4 D6> hr # 0.01+0.67 0.66+0.683 1.289+0.617 1.997+0.675 2.712+0.264 4.027+0.238 4.206+0.239 4.744+0.247 4.985+0.93 5.022+1.08",
  [183] = "qr s G4 e B4 s F4 3{e A4 e D5 e G#4} 3{e C#5 e F4 e B4} | e <Eb5 F#6> e~ F#4 e F4 e D5 hr # 0.97+0.235 1.212+0.499 1.781+0.221 2.016+0.334 2.336+0.31 2.627+0.294 3.024+0.33 3.345+0.323 3.689+0.31 3.972+0.467 4.005+0.471 4.504+1.066 5.535+0.507",
  [194] = "q~ G4 s G4 e. C5 er e E5 qr | s A4 s D5 s G#4 s C#5 3{q F#4 e <B4 D6>} hr # 0+1.203 1.237+0.728 2.533+0.473 4.037+0.258 4.243+0.235 4.504+0.221 4.766+0.264 4.989+0.707 5.693+0.299 5.695+0.309",
  [196] = "3{q F#4 q B4 q Fn4} 3{q Bb4 q <D5 F6> q C#5} | e <F#4 A5> e E5 3{e A4 e D5 e G4} hr # 0+0.596 0.686+0.653 1.315+0.633 1.998+0.647 2.63+0.592 2.684+0.633 3.313+0.708 3.96+0.511 3.962+0.538 4.542+0.448 4.966+0.298 5.309+0.328 5.644+0.303",
  [207] = "sr s G4 e C5 s E5 er s~ A4 s A4 e.~ <Eb5 F#6> e. <E5 F6> s C#5 | 3{q F4 e Bb4} e <Eb5 F#6> e C#5 hr # 0.25+0.253 0.463+0.5 0.969+0.254 1.719+0.519 2.225+1.479 2.25+1.452 3.782+0.482 4.011+0.639 4.641+0.294 4.981+0.502 5.021+0.517 5.473+0.468",
  [210] = "3{e G4 e B4 e F4} er e Bb4 h D5 | t G4 t C#5 s F#4 e <Bb4 C#6> 3{q A4 sr s~ C5} 6{s C5 qr sr} qr # 0+2.05 0+0.317 0.334+0.308 0.695+0.314 1.524+0.489 1.964+1.836 1.981+2.072 3.984+1.786 3.988+0.119 4.084+0.124 4.208+0.241 4.529+0.532 4.533+0.482 4.982+0.598 5.802+0.358",
  [213] = "qr e F#4 s. B4 tr s Fn4 e Bb4 s Eb5 3{e G4 e C5 e <F4 G#5>} | h Eb5 hr # 0+1.834 1.006+0.486 1.462+0.413 2.021+2.026 2.026+0.228 2.252+0.529 2.777+0.23 3.038+0.332 3.374+0.325 3.654+0.328 3.701+0.346 4.004+1.882 4.037+1.83",
  [220] = "h F#4 e B4 e~ Fn4 e F4 e Bb4 | 3{h Eb5 q G4} qr q C5 | w F#4 # 0.01+2.036 2.026+0.522 2.489+1.055 3.44+0.446 4.074+1.397 5.297+0.652 6.967+1.002 8.057+3.772",
  [234] = "3{q G4 q C5 q E5} 3{q A4 q D5 q G4} | qr s C#5 s F#4 s Bb4 s Eb5 hr # 0.005+0.703 0.636+0.714 1.355+0.681 2.029+0.646 2.683+0.589 3.31+0.676 5.011+0.225 5.257+0.238 5.539+0.237 5.795+0.26",
  [240] = "3{q <G4 Bb5> e~ <Bb4 E5>} 3{e <B4 E5> er e D5} h <G#4 Bn5> | s F4 e Bb4 s E5 qr hr # 0+0.696 0+0.614 0.633+0.326 0.641+0.663 1.689+0.34 1.978+2.074 2.027+1.884 4.016+0.247 4.252+0.444 4.726+0.247",
  [254] = "q. F#4 e C5 s E5 s A4 s Eb5 s G4 3{s.r e~ C5 t C5 e F4} | q B4 qr hr # 0.035+1.617 1.49+0.468 1.998+0.237 2.281+0.229 2.476+0.246 2.705+0.251 3.21+0.612 3.643+0.32 3.981+1.022",
  [264] = "5{s F#4 s C5 s E5 s A4 s D5} e G#4 e C#5 hr | s F#4 sr s E5 s G#4 3{e D5 e <F4 A5> e E5} hr # 0+0.215 0.233+0.229 0.401+0.215 0.618+0.202 0.795+0.21 0.992+0.454 1.528+0.521 4+0.252 4.499+0.224 4.708+0.233 4.991+0.334 5.303+0.307 5.36+0.322 5.624+0.347",
  [265] = "h G4 t B4 t E5 s Bb4 e D5 er e G#4 | 3{e C#5 er e Bb4} qr hr # 0.02+1.978 2.002+0.133 2.145+0.112 2.243+0.226 2.538+0.479 3.512+0.49 3.996+0.297 4.662+0.359",
  [270] = "3{e F#4 e B4 e Fn4} qr q. A4 e Eb5 | e G4 e <C5 Eb6> e B4 e Eb5 q G#4 q C#5 # 0.006+0.346 0.293+0.349 0.674+0.322 1.958+1.605 3.479+0.466 4.016+0.474 4.395+0.492 4.506+0.535 5.019+0.459 5.518+0.467 6.071+1.044 7.056+1.017",
  [280] = "h G4 er e B4 3{e E5 e A4 e D5} | s F#4 s D5 s A4 s E5 e Bb4 s Fn4 t C5 t G#4 hr # 0+2.044 2.53+0.46 2.978+0.343 3.369+0.318 3.703+0.333 4.029+0.262 4.331+0.241 4.585+0.245 4.842+0.238 5.046+0.506 5.57+0.264 5.84+0.113 5.94+0.112",
  [286] = "3{q F#4 e C5} s Fn4 s Bb4 s Eb5 s <G4 Bb5> q~ F4 3{q F4 e E4} | 3{e Bb4 e E(n)5 e G#4} q D5 hr # 0.045+0.707 0.647+0.32 1.033+0.234 1.222+0.233 1.543+0.261 1.711+0.262 1.731+0.231 1.967+2.138 3.667+2.138 4.019+0.316 4.356+0.348 4.688+0.301 4.957+0.967",
  [287] = "h <G4 Bb5> q <E4 E5> e. Bb4 s D5 | 3{e G4 e C5 e F4} 3{e Bb4 e Eb5 e A4} hr # 0.027+1.94 0.033+1.866 1.958+1.07 2+0.721 3.041+0.721 3.742+0.267 4.01+0.36 4.32+0.328 4.63+0.332 4.956+0.317 5.369+0.347 5.633+0.296",
  [305] = "s G4 s B4 s F4 s A4 q D5 er e G4 5{s C#5 s F#4 s Bb4 s Eb5 s A4} | qr 3{e D5 q~ F6} 3{e F6 qr} qr # 0+2.072 0+0.223 0.257+0.237 0.493+0.27 0.741+0.256 0.962+1.058 2.01+2.068 2.48+0.491 3.026+0.212 3.189+0.215 3.36+0.203 3.593+0.194 3.836+0.206 3.997+2.04 4.966+1.005 5.315+1.027",
  [307] = "3{e F#4 e B4 e E5} er e A4 3{e <D5 F6> e C#5 e Fn4} s B4 s Eb5 s <G#4 B5> s Gn4 | h <B4 D6> hr # 0.016+0.346 0.31+0.296 0.701+0.324 1.461+0.477 2.007+0.3 2.013+0.32 2.353+0.341 2.692+0.311 3.021+0.24 3.282+0.225 3.487+0.23 3.528+0.242 3.756+0.26 3.972+1.99 4.027+2.13",
  [308] = "3{q <G4 Bb5> e F4} qr 3{e A4 e Eb5 e G#4} s C5 e F4 s Bb4 | q E(n)5 e. A4 sr hr # 0+1.858 0+0.609 0+0.605 0.682+0.33 2.009+0.349 2.019+2.132 2.342+0.301 2.709+0.349 2.965+0.251 3.265+0.482 3.757+0.238 3.957+1.115 4.02+2.08 5+0.722",
  [310] = "h F#4 3{q C5 e <E5 G6>} 3{s. <Fn4 D5> t Bb4 e G#4 t C#5 s. E5} # 0+2.096 0.027+1.764 1.965+0.591 2.032+2.018 2.652+0.323 2.685+0.294 2.972+0.304 2.972+0.246 3.244+0.454 3.348+0.326 3.697+0.314 3.746+0.246 4.017+1.988",
  [311] = "R | 3{q Eb5 q G4 q C#5} hr # 4.002+0.608 4.677+0.709 5.35+0.647",
  [323] = "3{q G4 e C5} t F4 t <A4 C6> s G#4 e C#5 hr | qr s. F4 t Bb4 er hr # 0+0.685 0.71+0.309 1.005+0.118 1.109+0.125 1.141+0.121 1.263+0.269 1.46+0.498 4.996+0.367 5.368+0.125",
  [343] = "s G4 s C5 s F4 s <A4 C6> 3{q G#4 e C#5} 3{q F4 e Bb4} 5{s E5 s G4 s D5 s Gn4 s <Cn5 Eb6>} | e A4 e D5 qr hr # 0+2.012 0+0.247 0.206+0.461 0.467+0.233 0.767+0.269 0.78+0.235 1+0.624 1.685+0.304 1.978+1.96 2.021+0.668 2.709+0.3 3.007+0.199 3.185+0.186 3.44+0.198 3.588+0.187 3.785+0.207 3.82+0.184 3.984+0.453 4.015+1.862 4.488+0.467",
  [352] = "3{er e <G4 B4> e E5} e. Bb4 s <D5 F6> 3{e C5 e F#4 e Bn4} s E5 e A4 s D5 | h F#4 hr # 0.291+0.349 0.333+0.337 0.645+0.331 1.037+0.694 1.769+0.266 1.778+0.238 2.04+0.297 2.353+0.345 2.643+0.333 2.987+0.24 3.236+0.515 3.763+0.256 3.991+2.12",
  [377] = "q F#4 e. C5 s Fn4 3{q A4 q D5 q G4} | q~ C5 s C5 e. F4 hr # 0.038+1.041 0.989+0.771 1.722+0.244 2.043+0.709 2.679+0.708 3.29+0.595 4.017+1.211 5.216+0.789",
  [389] = "q~ <G4 Bb5> s <G4 B5> e. E5 q. Bb4 e Eb5 | s G4 s C#5 s F4 s Bb4 3{q <Eb5 F#6> e~ C5} e C5 er qr # 0+1.264 0.009+1.215 1.269+0.804 2.003+1.398 3.48+0.522 3.964+0.252 4.286+0.262 4.507+0.248 4.724+0.264 5.013+0.59 5.033+0.627 5.684+0.816",
  [397] = "er e~ G4 e. G4 s~ C5 e C5 t F4 t A4 s Eb5 e G#4 s <C#5 E6> s~ B4 | s B4 s Eb5 3{q A4 q C#5 q F#4} er qr # 0.5+1.178 1.773+0.704 2.475+0.122 2.669+0.12 2.72+0.236 2.99+0.486 3.534+0.269 3.538+0.241 3.73+0.54 4.282+0.227 4.455+0.667 5.179+0.667 5.818+0.67",
  [418] = "t F#4 t <B4 D6> s <Bb4 C#6> e G#4 t C#5 t <F4 A5> s E5 e G4 e. C5 s Gn4 s Bn4 sr e Fn4 | 3{e Bb4 e D5 e G#4} q C#5 hr # 0.04+0.112 0.106+0.111 0.163+0.117 0.217+0.223 0.228+0.256 0.531+0.517 1.044+0.121 1.101+0.134 1.138+0.12 1.208+0.257 1.516+0.445 2.02+0.798 2.739+0.262 3.005+0.238 3.51+0.445 4.019+0.343 4.328+0.297 4.702+0.312 5.031+0.927",
  [429] = "3{q G4 q C5 s E5 e. G#4} s A4 s C5 3{q <F#4 A5> e E5} e Eb5 | e. G#4 s C5 3{q <F#4 A5> e E(n)5} hr # 0.021+0.623 0.7+0.697 1.297+0.687 1.531+0.685 2.027+1.484 2.293+0.23 2.515+0.699 2.523+0.602 3.165+0.344 3.487+0.453 4.031+0.685 4.793+0.23 5.015+0.699 5.023+0.602 5.665+0.344",
  [435] = "3{e G4 s C5 sr e F4} qr e Bb4 e D5 5{s G#4 s C#5 t F#4 tr s B4 s E5} | q A4 sr s C#5 er hr # 0+0.345 0.356+0.144 0.676+0.356 2.023+0.495 2.532+0.535 3.018+0.215 3.234+0.186 3.403+0.097 3.585+0.18 3.772+0.176 3.962+1.038 5.206+0.294",
  [441] = "t <G4 Bb5> t E5 s A4 e D5 s <G#4 Bn5> e F4 s B4 6{sr e. E5 e~ <G4 B5>} 3{e~ <G4 B5> t <G4 B5> er s. <F#4 A5>} | 3{q <F(n)4 G#5> q D5 q <G(n)4 Bb5>} hr # 0+0.129 0.042+0.135 0.126+0.126 0.227+0.26 0.533+0.463 0.972+0.22 1.018+0.228 1.26+0.455 1.714+0.243 2.175+0.46 2.626+0.669 2.64+0.8 3.725+0.258 3.774+0.23 3.994+0.704 4.037+0.691 4.683+0.652 5.29+0.595 5.346+0.695",
  [461] = "hr t F#4 t C5 s Fn4 e A4 q Eb5 | 3{e G#4 e C5 e F#4} e Bb4 s <G4 E(n)5 B5> s Gn4 hr # 2.039+0.134 2.125+0.134 2.292+0.27 2.471+0.475 2.966+1.035 3.961+0.306 4.313+0.347 4.696+0.333 5.02+0.47 5.464+0.251 5.468+0.467 5.535+0.245 5.736+0.254",
  [463] = "s G4 e B4 s F4 3{e A4 e Eb5 e <G4 Bb5>} s F4 e Bb4 s En5 s G#4 e D5 s F#4 | e. <C5 Eb6> s A4 e. Eb5 s G#4 hr # 0+0.461 0.264+0.469 0.792+0.253 1.043+0.349 1.291+0.345 1.635+0.294 1.641+0.343 2.029+0.251 2.29+0.468 2.719+0.222 2.975+0.227 3.234+0.489 3.725+0.235 3.96+0.73 3.969+0.808 4.746+0.256 4.991+0.787 5.736+0.268",
  [476] = "e F#4 e C5 3{e E5 e A4 e Eb5} 5{s G4 s C5 s F4 s B4 s En5} e. <G#4 B5> s Gn4 | q C5 s F(n)4 s Bb4 s D5 s G4 er s F4 s B4 s D5 s G4 er # 0+1.932 0.038+0.444 0.512+0.529 1.037+0.299 1.374+0.31 1.674+0.305 2.002+0.193 2.04+1.85 2.226+0.181 2.445+0.202 2.563+0.184 2.802+0.202 2.971+0.67 2.982+0.785 3.753+0.235 3.957+0.965 4.032+1.762 5.042+0.224 5.29+0.235 5.543+0.263 5.753+0.243 6.5+0.224 6.749+0.235 7.002+0.263 7.211+0.243",
  [486] = "q. F#4 e C5 3{q Fn4 q A4 q D5} | q. G4 e~ C#5 e C5 er qr # 0+2 1.46+1.04 1.98+1.02 2.683+0.817 3.362+1.138 3.959+2.041 5.523+0.977",
  [491] = "e <F#4 A5> s Fn4 s~ Bb4 s B4 sr e D5 s G4 s C#5 s <F4 G#5> s Eb5 3{e A4 e D5 e <G4 Bb5>} | q. <E(n)5 G6> e Eb5 hr # 0+0.442 0.024+0.536 0.483+0.508 0.779+0.491 1.503+0.464 2.036+0.258 2.255+0.259 2.467+0.254 2.471+0.244 2.772+0.242 3.036+0.352 3.354+0.302 3.679+0.337 3.685+0.295 3.983+1.549 4.02+1.361 5.492+0.451",
  [1012] = "3{e F#4 e C5 e E5} e. <A4 C6> s G#4 h C5 | q~ F#4 s F4 e Bb4 sr hr # 0.018+0.327 0.307+0.323 0.683+0.333 1.002+0.701 1.039+0.701 1.76+0.2 1.96+1.766 3.961+1.207 5.328+0.462",
  [1051] = "3{q <G#3 G4> q <C#4 C5> q <F#3 F4>} q <B3 Bb4> e <E4 Eb5> e <A3 G#4> | q~ <C#4 C5> s <C4 C5> e. <F#3 F4> hr # 0+1.764 0+1.764 0.037+0.609 0.037+0.609 0.628+0.678 0.628+0.678 1.333+0.594 1.333+0.594 2.007+2.092 2.007+2.092 2.026+0.959 2.026+0.959 2.987+0.446 2.987+0.446 3.493+0.47 3.493+0.47 4.006+1.336 4.006+1.336 4.029+1.992 4.029+1.992 5.31+0.704 5.31+0.704",
  [1063] = "t <G4 Bb5> t E5 s <Bb4 C#6> e G#4 e. C#5 s <F4 G#5> q~ E5 s E5 e. A4 | 5{s D5 s G(n)4 s B(n)4 s E5 s~ A4} e A4 e~ Eb5 e E5 er qr # 0+0.12 0.03+0.113 0.096+0.135 0.216+0.31 0.221+0.315 0.538+0.434 1.033+0.741 1.72+0.24 1.738+0.253 2.038+1.106 3.219+0.743 4.013+0.211 4.193+0.211 4.443+0.557 4.558+0.442 4.823+0.757 5.606+0.974",
  [1105] = "q <F#4 A5> s E5 e Bb4 s Eb5 3{q G#4 e <C#5 E6>} qr | e B(n)4 e <Eb5 F#6> e. <C#5 E6> s Cn5 hr | e B4 e <Eb5 F#6> e. <C#5 E6> s Cn5 hr # 0+0.966 0+0.981 0.029+2.056 1.035+0.291 1.305+0.516 1.802+0.186 1.978+0.6 2.002+2.08 2.663+0.312 2.668+0.31 4.032+0.474 4.033+1.994 4.512+0.487 4.535+0.496 4.979+0.729 5.045+0.785 5.773+0.19 8.032+0.474 8.033+1.994 8.512+0.487 8.535+0.496 8.979+0.729 9.045+0.785 9.773+0.19",
  [1132] = "h~ F#4 e F4 e~ B4 q B4 | h E5 qr q Bb4 | 3{q <Eb5 F#6> q C#5 q F#4} h Bb4 # 0+2.634 2.502+1.423 4.048+1.856 7.046+0.938 8.049+0.695 8.06+0.689 8.751+0.597 9.385+0.591 10.02+1.8",
  [1135] = "q F#4 3{q <C5 Eb6> e A4} er e D5 5{s G4 s C#5 s Fn4 s B4 s E5} | e G#4 e C#5 q Gn4 hr # 0+0.899 1.012+0.601 1.013+0.663 1.696+0.298 2.613+0.411 3.032+0.211 3.24+0.19 3.372+0.202 3.633+0.207 3.802+0.186 3.969+1.192 4.546+0.386 5.017+1.003",
  [1186] = "3{q <G4 Bb5> s E5 sr} q A4 q. D5 e G#4 | 3{q <C5 Eb6> q Bb4 q Eb5} hr # 0+0.599 0.008+0.652 0.676+0.153 1.013+1.071 2.027+1.397 3.601+0.37 3.976+0.711 3.984+0.652 4.702+0.622 5.343+0.676",
  [1192] = "3{e G4 e C5 e E5} 3{e <A4 C6> e G4 e C#5} qr e. <F#4 A5> s Eb5 | e. D5 s~ A4 q A4 hr # 0+2.088 0.02+0.319 0.313+0.352 0.693+0.331 0.986+0.356 1.03+0.297 1.369+0.351 1.669+0.317 2.031+1.97 3.009+0.767 3.012+0.779 3.756+0.253 4.022+2.154 4.186+0.783 4.886+1.299",
  [1222] = "3{e <F#4 D5> e <C5 Eb6> e <A4 C6>} q G4 q~ C5 s C5 e. F4 | er e <B4 D6> 5{s A4 sr s F#4 s C5 s E5} hr # 0+2.136 0+0.213 0.009+0.321 0.334+0.311 0.337+0.346 0.636+0.314 0.653+0.354 1.006+0.999 1.96+1.832 1.988+1.374 3.286+0.709 4.012+1.862 4.464+0.476 4.485+0.499 5.033+0.205 5.355+0.188 5.624+0.179 5.843+0.192",
  [1225] = "h <F#4 A5> e E5 e C6 e. G#4 s C#5 | q <F(n)4 G#5> e. <Eb5 F#6> s C#5 hr # 0+2.026 0+2.112 1.973+0.565 2.563+0.445 2.986+0.792 3.739+0.232 4.002+0.887 4.003+1.016 4.956+0.732 5.003+0.81 5.717+0.256",
  [1246] = "3{q <F#4 A5> e E5} 3{q A4 e D5} q.. G#4 s E4 | t C#5 t F(n)4 s B4 e Eb5 3{e A4 e C5 e G(n)4} hr # 0+0.707 0+0.617 0.697+0.343 1.011+0.606 1.653+0.349 2.005+2.022 3.79+0.315 3.96+0.133 4.093+0.17 4.278+0.209 4.524+0.441 5.005+0.312 5.349+0.316 5.622+0.315",
  [1264] = "er e F#4 3{e B4 e Fn4 e Bb4} q. Eb5 e G#4 | qr s C5 s <F4 G#5> sr s <A4 Eb5> hr # 0.524+0.526 1.035+0.35 1.363+0.346 1.711+0.343 2.002+1.482 3.519+0.499 4.97+0.313 5.267+0.187 5.283+0.198 5.796+0.302 5.8+0.191",
  [1306] = "3{q G4 q C5 q E5} e. Bb4 s Eb5 s G4 s C#5 s F#4 s Bn4 | qr 3{e E(n)5 e G#4 e C#5} hr # 0+0.677 0.704+0.647 1.331+0.675 2.041+0.822 2.813+0.197 3+0.292 3.274+0.218 3.506+0.256 3.76+0.195 4.98+0.315 5.312+0.296 5.643+0.344",
  [1315] = "q G4 3{q C5 e E5} qr 3{e A4 e <D5 F6> e C5} | 3{q F4 e Bb4} e. Eb5 s A4 hr # 0+1.006 0.972+0.608 1.687+0.304 3.028+0.294 3.35+0.352 3.377+0.295 3.706+0.295 4.037+0.629 4.649+0.296 4.982+0.748 5.777+0.241",
  [1357] = "er e~ F#4 e. F4 s~ B4 e B4 5{s Fn4 s Bb4 s D5 s G4 s <C5 Eb6>} 3{e.~ <Bn4 D6>} | 3{s <B4 D6> e G#4} e~ D5 q~ D5 e D5 er qr # 0.58+1.249 1.853+0.788 2.607+0.181 2.793+0.203 2.993+0.215 3.201+0.181 3.355+0.19 3.36+0.179 3.623+0.631 3.624+0.595 4.229+0.31 4.612+1.982",
  [1429] = "e. <G4 Bb5> s <E5 G6> e. Eb5 s G#4 qr 3{e C#5 e F#4 s Bb4 sr} | q~ E(n)5 s E5 e. A4 hr # 0+0.787 0.045+0.672 0.753+0.222 0.772+0.224 0.988+0.787 1.746+0.225 3.009+0.359 3.343+0.301 3.668+0.173 4.018+1.29 5.207+0.739",
}

T.test("commands: a command writes the same page for a phrase as it is written and for it humanized", function()
  local used = {}
  for _, seed in ipairs(paw.util.sorted_keys(ROWS)) do
    used[seed % #NAMES] = true
    local page, done = page_after(seed)
    local after, _, plays = page_after(seed, true)
    T.eq(after, page, done .. ", humanized first")
    T.eq(after:gsub(" | R", "") .. " # " .. plays, ROWS[seed], done .. ", humanized first")
  end
  T.eq(#paw.util.sorted_keys(used), #NAMES, "each command has a row")
end)
