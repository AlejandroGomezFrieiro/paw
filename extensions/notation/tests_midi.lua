-- Notation is a view of the clip's MIDI: tests of what is kept where, and
-- of what a notation edit writes. Loaded by tests/suite.lua.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local paw = require("paw")
local api = paw.api

local keys = T.keys

--- A part with a clip open as notation.
local function song(notes, length)
  fresh()
  local view = T.extension("notation", "notation.model")
  local part = paw.add_part({ name = "Lead" })
  part:add_device("synth")
  local clip = part:add_clip({ start = 0, length = length or 4, name = "tune", notes = notes or {} })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  paw.ui.focus("notation")
  view.value, view.dots, view.voice, view.triplets = 1, 0, 1, false
  api.undo_checkpoint()
  return view, clip, part
end

--- The clip's notes as "C4@0+1/80".
local function played(clip, with_velocity)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[#out + 1] = string.format(
      "%s@%g+%g",
      paw.music.name(n.pitch),
      math.floor(n.start * 1e6 + 0.5) / 1e6,
      math.floor(n.length * 1e6 + 0.5) / 1e6
    ) .. (with_velocity and ("/" .. n.velocity) or "")
  end
  return table.concat(out, " ")
end

local written = T.notation_written

--- Every note of a clip by its id, as text: what a note is, all of it.
local function snapshot(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[n.id] =
      string.format("%d@%.9g+%.9g/%d %s", n.pitch, n.start, n.length, n.velocity, api.json_encode(n.meta or {}))
  end
  return out
end

--- The ids of the notes that differ between two snapshots (added, removed
--- or changed), in order.
local function changed(a, b)
  local out = {}
  for id, text in pairs(a) do
    if b[id] ~= text then out[#out + 1] = id end
  end
  for id in pairs(b) do
    if a[id] == nil then out[#out + 1] = id end
  end
  table.sort(out)
  return table.concat(out, " ")
end

--- The id of the clip's note on `pitch` starting at `start`.
local function id_at(clip, pitch, start)
  for _, n in ipairs(clip:notes()) do
    if n.pitch == paw.music.pitch(pitch) and math.abs(n.start - start) < 1e-6 then return n.id end
  end
end

--- How the note on `pitch` at `start` is written ("E#4"), from the layout.
local function spelled(view, clip, pitch, start)
  local model = require("notation.model")
  local id = id_at(clip, pitch, start)
  for _, ev in ipairs(model.events(view:layout())) do
    for _, n in ipairs(ev.notes or {}) do
      if not n.tied and n.index and clip:notes()[n.index].id == id then return model.name(n) end
    end
  end
end

test("midi: a played note that is respelled keeps its rhythm", function()
  local view, clip = song({
    { pitch = 60, start = 0.012, length = 0.9 },
    { pitch = 61, start = 1.0313, length = 0.93 },
    { pitch = 64, start = 1.985, length = 0.95 },
    { pitch = 65, start = 3.013, length = 0.9 },
  })
  eq(written(view), "q C4 q C#4 q E4 q F4", "as it was played")
  view:set(35, 1)
  keys("g~in")
  eq(written(view), "q C4 q Db4 q E4 q F4", "respelled")
  eq(played(clip), "C4@0.012+0.9 C#4@1.0313+0.93 E4@1.985+0.95 F4@3.013+0.9", "and played as before")
end)

test("midi: a note keeps the place notation wrote it at, until a move by a beat or to a sixteenth", function()
  local view, clip = song(nil, 8)
  keys("i=32c=4d<Esc>")
  eq(written(view), "t C4 s.~ D4 e~ D4 t D4 tr sr er hr | R", "written across the beats")
  local start = clip:notes()[2].start
  for _, row in ipairs({
    { 0.2, "t C4 s.~ D4 e~ D4 t D4 tr sr er hr | R" },
    { 0.3755, "t C4 s.~ D4 e~ D4 t D4 tr sr er hr | R" },
    { 0.9, "t C4 s.~ D4 e~ D4 t D4 tr sr er hr | R" },
    { 1, "t C4 tr sr er tr s.~ D4 e~ D4 t D4 tr sr er qr | R" },
    { 1.125, "t C4 tr sr er sr e.~ D4 s D4 e.r qr | R" },
    { 1.6, "t C4 tr sr er er tr s.~ D4 e~ D4 t D4 s.r qr | R" },
  }) do
    api.clip_notes_edit(clip.id, { set = { { index = 2, start = start + row[1] } }, remove = {}, add = {} })
    paw.flush()
    eq(written(view), row[2], "moved by " .. row[1])
  end
end)

test("midi: a note that a key moves keeps its place with it", function()
  local view, clip = song(nil, 8)
  keys("i=32c=16cd=32<Esc>")
  view:set(62, 0.375)
  keys("L")
  local moved = clip:notes()[3]
  eq(moved.start, 0.5, "the note")
  eq(moved.meta.notation.at, 0.5, "its place")
end)

-- Notes that go on together --------------------------------------------------------------------------

local RUNS = "i=8c=32defg=16ab=8c=4d<Esc>"
local SEVEN = "i=16<C-t><C-u>7<CR>cdefgab<C-t><C-u>off<CR>=4c<Esc>"
local DOTS = "i=8.c=16d=8.e=16f<Esc>"

local function split(at)
  return function(_, part)
    paw.cursor.set_part(part.id)
    paw.cursor.set_beat(at)
    paw.commands.exec("clip.split")
    paw.flush()
    return part:clips()[2]
  end
end
local function trim(at)
  return function(clip) paw.frontend.act.trim_clips(clip.id, "start", at, true) end
end
local function ex(line)
  return function() paw.commands.exec(line) end
end
local function stretch(by)
  return function(clip)
    local notes = clip:notes()
    for _, n in ipairs(notes) do
      n.start, n.length = n.start * by, n.length * by
    end
    clip:set_notes(notes)
  end
end
local function paste(at)
  return function(clip, part)
    local other = part:add_clip({ start = 8, length = 8, notes = {} })
    local notes = clip:notes()
    for _, n in ipairs(notes) do
      n.id, n.start = nil, n.start + at
    end
    other:set_notes(notes)
    return other
  end
end

--- Notes `from` to `to` of a clip, or those of the beats `on` (of 4), played
--- `by` beats later.
local function nudge(by, from, to, on)
  return function(clip)
    local set = {}
    for i, n in ipairs(clip:notes()) do
      local late = not on or on[math.floor(n.start) % 4 + 1]
      if late and i >= (from or 1) and i <= (to or i) then set[#set + 1] = { index = i, start = n.start + by } end
    end
    api.clip_notes_edit(clip.id, { set = set, remove = {}, add = {} })
  end
end
--- The notes each played a little early or late (0.01 beat).
local function loosen(clip)
  local set = {}
  for i, n in ipairs(clip:notes()) do
    set[i] = { index = i, start = math.max(0, n.start + ((i * 7) % 5 - 2) * 0.01) }
  end
  api.clip_notes_edit(clip.id, { set = set, remove = {}, add = {} })
end
local SONG = "i=8cdefgabc=4d=8ef=2g<Esc>"
local AS_TYPED = "e C4 e D4 e E4 e F4 e G4 e A4 e B4 e C5 | q D5 e E5 e F5 h G5"
local BACKBEAT = { false, true, false, true }

--- A phrase typed in notation, what happens to all of its notes together,
--- and the page then.
for _, row in ipairs({
  { "split in a beat", RUNS, split(0.5), "er t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R" },
  { "split a sixteenth in", RUNS, split(0.25), "er t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R" },
  { "split at a third", RUNS, split(1 / 3), "er t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R" },
  { "split off the grid", RUNS, split(0.37), "er t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R" },
  { "trimmed", RUNS, trim(0.37), "er t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R" },
  { "a sixteenth later", RUNS, ex("%> 1"), "sr e C4 t D4 t E4 t F4 t G4 s A4 s B4 s~ C5 s C5 e.~ D5 s D5 e.r | R" },
  {
    "a triplet eighth later",
    RUNS,
    ex("%> 1.33333333"),
    "sr ?r e C4 t D4 ?~ E4 ? E4 t F4 t G4 s A4 s B4 ?~ C5 t~ C5 3{e C5 q~ D5} 3{e D5 qr} | R",
  },
  {
    "eighths, a triplet eighth later",
    "i=8cdef<Esc>",
    ex("%> 1.33333333"),
    "6{er e. C4 s~ D4} 6{e D4 e. E4 s~ F4} 3{e F4 qr} qr | R",
  },
  { "pasted off the grid", RUNS, paste(1.02), "qr e C4 t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 | R" },
  { "twice as long", RUNS, stretch(2), "q C4 s D4 s E4 s F4 s G4 e A4 e B4 q C5 | h D5 hr" },
  { "two thirds as long", RUNS, stretch(2 / 3), "3{e C4 t D4 t E4 t F4 t G4 s A4 s B4} 3{e C5 q D5} hr | R" },
  { "a septuplet, split in it", SEVEN, split(0.5), "7{qr s G4 s A4 s B4} q C5 hr | R" },
  { "a septuplet, split off the grid", SEVEN, split(0.37), "7{e.r s F4 s G4 s A4 s B4} q C5 hr | R" },
  {
    "a septuplet, an eighth later",
    SEVEN,
    ex("%> 2"),
    "er 7{s C4 s D4 s E4 s F4 s G4 s A4 s B4} e~ C5 e C5 er qr | R",
  },
  {
    "a septuplet, a 64th later",
    SEVEN,
    ex("%> 0.25"),
    "?r 7{s C4 s D4 s E4 s F4 s G4 s A4 s B4} t.~ C5 s~ C5 e~ C5 ? C5 ?r tr sr er qr | R",
  },
  { "a septuplet, pasted", SEVEN, paste(1), "qr 7{s C4 s D4 s E4 s F4 s G4 s A4 s B4} q C5 qr | R" },
  { "a septuplet, twice as long", SEVEN, stretch(2), "7{e C4 e D4 e E4 e F4 e G4 e A4 e B4} h C5 | R" },
  { "a dotted rhythm, split at a third", DOTS, split(1 / 3), "e.r s D4 e. E4 s F4 hr | R" },
  { "nudged by 0.07", SONG, nudge(0.07), AS_TYPED },
  { "nudged by 0.1", SONG, nudge(0.1), AS_TYPED },
  { "played early", SONG, nudge(-0.1, 2), AS_TYPED },
  { "three notes nudged", SONG, nudge(0.1, 3, 5), AS_TYPED },
  { "nudged by nearly a 64th", SONG, nudge(0.063), AS_TYPED },
  { "two notes a 64th late", SONG, nudge(0.0625, 3, 4), AS_TYPED },
  {
    "three notes spread by nearly a ratio",
    "i=8rrcde<Esc>",
    function(clip)
      nudge(-0.063, 1, 1)(clip)
      nudge(0.0626, 3, 3)(clip)
    end,
    "qr e C4 e D4 e E4 er qr | R",
  },
  { "one note nudged", SONG, nudge(0.1, 4, 4), AS_TYPED },
  { "a groove, the beats 2 and 4 late", SONG, nudge(0.08, nil, nil, BACKBEAT), AS_TYPED },
  { "a paste that lands late", SONG, paste(0.08), AS_TYPED },
  { "a paste a bar later that lands late", "i=8.c=16d=2e<Esc>", paste(4.08), "R | e. C4 s D4 q~ E4 q E4 qr" },
  { "runs nudged", RUNS, nudge(0.08), "e C4 t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R" },
  { "a note of a chord nudged", "iCEgde<Esc>", nudge(0.1, 2, 2), "q <C4 E4 G4> q D4 q E4 qr | R" },
  {
    "runs that play out of order",
    RUNS,
    function(clip)
      nudge(0.09, 2, 2)(clip)
      nudge(-0.07, 3, 3)(clip)
      nudge(-0.08, 6, 6)(clip)
      nudge(0.1, 5, 5)(clip)
    end,
    "e C4 t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R",
  },
  { "a septuplet, nudged", SEVEN, nudge(0.08), "7{s C4 s D4 s E4 s F4 s G4 s A4 s B4} q C5 hr | R" },
  { "a septuplet, loosened", SEVEN, loosen, "7{s C4 s D4 s E4 s F4 s G4 s A4 s B4} q C5 hr | R" },
  {
    "a dotted rhythm, loosened",
    "i=8.c=16d=8.e=16f=8.g=16a=8.b=16c<Esc>",
    loosen,
    "e. C4 s D4 e. E4 s F4 e. G4 s A4 e. B4 s C5 | R",
  },
  {
    "split off the grid, then nudged",
    RUNS,
    function(clip, part)
      local right = split(0.37)(clip, part)
      nudge(0.08)(right)
      return right
    end,
    "er t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R",
  },
  {
    "a septuplet, split off the grid, marked, then nudged",
    SEVEN,
    function(clip, part)
      local right = split(0.37)(clip, part)
      require("notation"):edit(right)
      paw.cmd("notation.dyn", { "p" })
      nudge(0.08)(right)
      return right
    end,
    "7{e.r s F4 s G4 s A4 s B4} q C5 hr | R",
  },
  {
    "a bar later and a little late, in a clip that starts on a sixteenth",
    "i=8cdef<Esc>",
    function(clip)
      api.clip_set(clip.id, { start = 0.25 })
      nudge(4.08)(clip)
    end,
    "R | sr e C4 s~ D4 s D4 e E4 s~ F4 s F4 e.r qr | R",
  },
  { "a staccato, twice as long", "i=4cde<Esc>bg'", stretch(2), "h C4 h D4 | h E4' hr" },
  {
    "a clip a little late",
    RUNS,
    function(clip) api.clip_set(clip.id, { start = 0.02 }) end,
    "e C4 t D4 t E4 t F4 t G4 s A4 s B4 e C5 q D5 qr | R | R",
  },
}) do
  test("midi: written notes keep their rhythm: " .. row[1], function()
    local view, clip, part = song(nil, 8)
    keys(row[2])
    api.undo_checkpoint()
    clip = row[3](clip, part) or clip
    paw.flush()
    view:edit(clip)
    eq(written(view), row[4], "the page")
    view:set(35, 0)
    paw.cmd("notation.dyn", { "f" })
    paw.flush()
    eq(written(view), row[4], "and after a mark is written")
  end)
end

test("midi: a nudge stays in how the notes play, and an edit keeps the places that were written", function()
  local view, clip = song(nil, 8)
  keys("i=8.c=16d=4e<Esc>")
  nudge(0.1)(clip)
  view:set(35, 0)
  paw.cmd("notation.dyn", { "f" })
  paw.flush()
  local out = {}
  for _, n in ipairs(clip:notes()) do
    out[#out + 1] = ("%g plays at %g"):format(n.meta.notation.at, math.floor(n.start * 1e6 + 0.5) / 1e6)
  end
  eq(table.concat(out, ", "), "0 plays at 0.1, 0.75 plays at 0.85, 1 plays at 1.1")
end)

--- Each sign of a clip's page, by measure, and where its written notes are
--- kept, as text.
local function signs(view, clip)
  local out = {}
  for _, m in ipairs(view.score_of(clip:get()).measures) do
    out[#out + 1] = m.v
  end
  return table.concat(out, "\n")
end
local function kept(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    local own = n.meta.notation
    out[#out + 1] = ("n%d %.4f+%.4f"):format(n.id, own.at, own.len)
  end
  table.sort(out)
  return table.concat(out, " ")
end

test("midi: the notes of a typed chord that are played apart are no arpeggio", function()
  local view, clip = song(nil, 8)
  paw.commands.exec("tempo 30")
  keys("iCEGb<Esc>")
  for i = 4, 2, -1 do
    nudge(0.033 * (i - 1), i, i)(clip)
  end
  paw.flush()
  eq(written(view), "q <C4 E4 G4 B4> qr hr | R", "the page")
  eq(view:layout().measures[1].staves[1][1].arpeggio, nil, "its sign")
end)

test("midi: how typed notes are played never shows on the page, and an edit keeps what was written", function()
  local view, clip = song(nil, 12)
  keys("i=8cdef=4gab=8.c=16d=4e<C-t>3<CR>=8fga<C-t>off<CR>=4CEg=2c<Esc>")
  view.voice = 2
  view:set(35, 8)
  keys("i=2c=4de<Esc>")
  local typed = {}
  for _, n in ipairs(clip:notes()) do
    typed[n.id] = n
  end
  local page, places = signs(view, clip), kept(clip)
  local function text_of() return written(view) .. " / " .. written(view, 1, 2) end
  local text = text_of()
  eq(
    text,
    "e C4 e D4 e E4 e F4 q G4 q A4 | q B4 e. C5 s D5 q E5 3{e F5 e G5 e A5} | q <C6 E6 G6> q~ C7 q C7 qr /  |  | h C4 q D4 q E4",
    "the phrase"
  )
  local seed = 0
  local function random(from, to)
    seed = (seed * 1103515245 + 12345) % 2147483648
    return from + (to - from) * seed / 2147483648
  end
  for run = 1, 200 do
    local set = {}
    for i, now in ipairs(clip:notes()) do
      local n = typed[now.id]
      set[i] = {
        index = i,
        start = math.max(0, n.start + random(-0.08, 0.08)),
        length = n.length * random(0.8, 1.1),
        velocity = math.floor(random(40, 120)),
      }
    end
    api.clip_notes_edit(clip.id, { set = set, remove = {}, add = {} })
    paw.flush()
    if signs(view, clip) ~= page then eq(text_of(), text, "the page of run " .. run) end
    eq(signs(view, clip), page, "each sign of run " .. run)
  end
  view:set(48, 0)
  paw.cmd("notation.dyn", { "f" })
  paw.flush()
  eq(kept(clip), places, "what an edit keeps")
end)

local function sounds(index, length)
  return function(clip)
    api.clip_notes_edit(clip.id, { set = { { index = index, length = length } }, remove = {}, add = {} })
  end
end

--- A phrase typed in notation and how it is played then: no guess of what
--- was played goes on the page.
for _, row in ipairs({
  {
    "a dotted rhythm is no swing",
    "i=8.c=16d=8.e=16f=8.g=16a=8.b=16c<Esc>",
    function() end,
    "e. C4 s D4 e. E4 s F4 e. G4 s A4 e. B4 s C5 | R",
  },
  { "a short note is no staccato", "icdef<Esc>", sounds(2, 0.3), "q C4 e D4 er q E4 q F4 | R" },
  { "a note held a little into the next", "icdef<Esc>", sounds(2, 1.2), "q C4 q D4 q E4 q F4 | R" },
  { "a note held a little, with none after it", "icd<Esc>", sounds(2, 1.23), "q C4 q D4 hr | R" },
  { "a note let go after two thirds", "icd<Esc>", sounds(2, 0.7), "q C4 q D4 hr | R" },
  { "a note a 32nd shorter", "icd<Esc>", sounds(2, 0.875), "q C4 q D4 hr | R" },
  { "a quarter made an eighth", "icdef<Esc>", sounds(2, 0.5), "q C4 e D4 er q E4 q F4 | R" },
  { "a quarter made a half", "icd<Esc>", sounds(2, 2), "q C4 q~ D4 q D4 qr | R" },
  { "a whole note made an eighth shorter", "i=1c<Esc>", sounds(1, 3.5), "h.. C4 er | R" },
  { "a note much longer, off the grid", "icd<Esc>", sounds(2, 1.93), "q C4 q~ D4 q D4 qr | R" },
  { "a staccato held a little less", "icd<Esc>0g'", sounds(1, 0.42), "q C4' q D4 hr | R" },
  {
    "a whole note that starts late, and lasts whole half beats",
    "i=1c<Esc>",
    function(clip)
      api.clip_notes_edit(clip.id, { set = { { index = 1, start = 0.02, length = 3.5 } }, remove = {}, add = {} })
    end,
    "w C4 | R",
  },
  {
    "a quarter made a sixteenth, marked, then held a little longer",
    "icd<Esc>",
    function(clip, view)
      sounds(2, 0.25)(clip)
      paw.flush()
      view:set(35, 0)
      paw.cmd("notation.dyn", { "f" })
      paw.flush()
      sounds(2, 0.31)(clip)
    end,
    "q C4 s D4 e.r hr | R",
  },
  { "a staccato taken away, then held a little less,", "i=2c<Esc>0g'g'", sounds(1, 1.4), "h C4 hr | R" },
  {
    "a staccato made longer, marked, then held a little less,",
    "icd<Esc>0g'",
    function(clip, view)
      sounds(1, 0.75)(clip)
      paw.flush()
      view:set(35, 0)
      paw.cmd("notation.dyn", { "f" })
      paw.flush()
      sounds(1, 0.7)(clip)
    end,
    "q C4' q D4 hr | R",
  },
  {
    "an eighth that is dotted in notation, then held a little less,",
    "i=8c<Esc>",
    function(clip)
      sounds(1, 0.43)(clip)
      paw.flush()
      keys("0g.")
      paw.flush()
      sounds(1, 0.6)(clip)
    end,
    "e. C4 sr qr hr | R",
  },
  {
    "a very short note is no grace note",
    "i=32c=4defg<Esc>",
    sounds(1, 0.1),
    "t C4 s.~ D4 e~ D4 t D4 s.~ E4 e~ E4 t E4 s.~ F4 e~ F4 t F4 s.~ G4 e~ G4 | t G4 tr sr er qr hr",
  },
  {
    "a short note that moved by thirds is no staccato",
    "i=8cdef<Esc>",
    function(clip)
      paw.commands.exec("%> 1.33333333")
      sounds(2, 0.2)(clip)
    end,
    "6{er e. C4 s D4} 6{er e. E4 s~ F4} 3{e F4 qr} qr | R",
  },
  {
    "a dotted rhythm makes no swing of what is played after it",
    "i=8.c=16d=8.e=16f=8.g=16a=8.b=16c<Esc>",
    function(clip)
      local played = { { pitch = 60, start = 4.01, length = 0.7 }, { pitch = 62, start = 4.76, length = 0.22 } }
      api.clip_notes_edit(clip.id, { set = {}, remove = {}, add = played })
    end,
    "e. C4 s D4 e. E4 s F4 e. G4 s A4 e. B4 s C5 | e. C4 s D4 qr hr",
  },
  {
    "a note after a bar that is read again keeps its place",
    "i=2.c=4de<Esc>",
    function(_, view)
      paw.commands.exec("%> 0.25")
      view:retranscribe(0, 4)
    end,
    "h. C4 q~ D4 | ? D4 t.~ E4 s~ E4 e~ E4 ? E4 ?r tr sr er hr",
  },
}) do
  test("midi: " .. row[1] .. " when notation wrote it", function()
    local view, clip = song(nil, 8)
    keys(row[2])
    row[3](clip, view)
    paw.flush()
    eq(written(view), row[4], "the page")
  end)
end

-- The owner's question ---------------------------------------------------------------------------

test(
  "midi: written in notation, edited in the piano roll without notation, shown again; a notation edit writes only what it changes",
  function()
    local view, clip = song(nil, 8)
    keys("icdefgabc<Esc>")
    -- What notation decides: F spelled E sharp, a staccato C, p, a slur over bar 2.
    view:set(38, 3)
    keys("g~in")
    view:set(35, 0)
    keys("g'")
    paw.cmd("notation.dyn", { "p" })
    api.undo_checkpoint()
    paw.commands.exec("2notation.slur")
    api.undo_checkpoint()
    eq(
      played(clip, true),
      "C4@0+0.5/52 D4@1+1/52 E4@2+1/52 F4@3+1/52 G4@4+1/52 A4@5+1/52 B4@6+1/52 C5@7+1/52",
      "written as MIDI notes: the staccato half as long, the p as velocity"
    )
    local path, out = T.scratch .. "/written", T.scratch .. "/rolled"
    os.remove(out)
    api.project_save(path)
    -- A kernel of its own, without the notation extension, edits it in the
    -- piano roll as plain MIDI and saves it.
    local cmd = "PLAIN_IN='"
      .. path
      .. "' PLAIN_OUT='"
      .. out
      .. '\' exec "$(readlink /proc/$PPID/exe)" --clean --no-plugins --no-listen'
      .. " --audio null -l extensions/notation/fixtures/plain_roll.lua 2>&1"
    local said = io.popen(cmd):read("*a")
    eq(
      said:match("done%s*$") ~= nil and not said:find("wrong:", 1, true),
      true,
      "the piano roll's edits ran without notation:\n" .. said
    )
    api.project_load(out)
    paw.flush()
    clip = paw.parts()[1]:clips()[1]
    view:edit(clip)
    eq(
      played(clip, true),
      "C4@0+0.5/52 D4@1.25+1/52 F4@2+1/52 F4@3+1/100 A4@5+1/52 B4@6+1/52 G5@6+1/"
        .. paw.opt.velocity
        .. " F4@7+1/100 C5@7+1/52",
      "the roll's edits are the MIDI"
    )
    -- The score shows the MIDI, with what notation decided on the notes that are left.
    eq(spelled(view, clip, "F4", 3), "E#4", "the F kept its spelling")
    eq(spelled(view, clip, "F4", 7), "E#4", "and the copy took it along")
    eq(spelled(view, clip, "F4", 2), "F4", "the E raised in the roll is spelled as the key has it")
    eq(spelled(view, clip, "D4", 1.25), "D4", "the D moved later is written where it plays")
    eq(spelled(view, clip, "G5", 6), "G5", "the note drawn in the roll is written")
    eq(written(view):find("G4", 1, true), nil, "the G deleted in the roll is gone, its notation with it")
    local m1, m2 = view:layout().measures[1], view:layout().measures[2]
    eq(m1.marks[1] and m1.marks[1].kind .. " " .. m1.marks[1].value, "dyn p", "the dynamic keeps its beat")
    local slurred = false
    for _, ev in ipairs(m2.staves[1]) do
      slurred = slurred or ev.slurs ~= nil
    end
    eq(slurred, true, "and the slur its bar")
    -- Notation edits, each writing only what it changes.
    local before = snapshot(clip)
    view:set(41, 6)
    keys("<C-a>")
    local wrote = { id_at(clip, "C5", 6), id_at(clip, "D4", 1.25), id_at(clip, "F4", 7) }
    table.sort(wrote)
    eq(
      changed(before, snapshot(clip)),
      table.concat(wrote, " "),
      "a note sharpened: that note, and the places of the two that the roll moved"
    )
    eq(spelled(view, clip, "C5", 6), "B#4", "spelled as sharpened")
    before = snapshot(clip)
    view:set(nil, 4)
    paw.cmd("notation.dyn", { "f" })
    api.undo_checkpoint()
    local loud = {}
    for _, n in ipairs(clip:notes()) do
      if n.start >= 4 then loud[#loud + 1] = n.id end
    end
    table.sort(loud)
    eq(
      changed(before, snapshot(clip)),
      table.concat(loud, " "),
      "a dynamic: the velocities of the notes it reaches, no others"
    )
    eq(clip:notes()[#clip:notes()].velocity, 96, "f")
    -- The roll gives one of them its own velocity: the f is no longer in it.
    local a4 = id_at(clip, "A4", 5)
    for i, n in ipairs(clip:notes()) do
      if n.id == a4 then clip:set_note(i, { velocity = 80 }) end
    end
    api.undo_checkpoint()
    before = snapshot(clip)
    view:set(nil, 4)
    paw.cmd("notation.dyn", { "off" })
    api.undo_checkpoint()
    local v = {}
    for _, n in ipairs(clip:notes()) do
      v[n.id] = n.velocity
    end
    eq(v[a4], 80, "the roll's own velocity stays, the f was not in it")
    eq(v[id_at(clip, "B#4", 6)] or v[id_at(clip, "C5", 6)], 52, "the others are as before the f: the p again")
    eq(v[id_at(clip, "F4", 7)], 100, "and the copy's own 100")
    eq(v[id_at(clip, "G5", 6)], paw.opt.velocity, "and the drawn note's")
    local early = {}
    for _, n in ipairs(clip:notes()) do
      if n.start < 4 then early[n.id] = true end
    end
    local touched = {}
    for id in changed(before, snapshot(clip)):gmatch("%d+") do
      if early[tonumber(id)] then touched[#touched + 1] = id end
    end
    eq(table.concat(touched, " "), "", "nothing before bar 2 is touched")
  end
)

-- What is kept, and where -----------------------------------------------------------------------

test(
  "midi: entered notes are MIDI notes at the written place and length, with what was decided; undo, save and load keep them",
  function()
    local view, clip = song(nil, 8)
    keys("icde<Esc>")
    eq(written(view), "q C4 q D4 q E4 qr | R", "written as entered")
    eq(played(clip), "C4@0+1 D4@1+1 E4@2+1", "each a MIDI note as long as its value")
    eq(clip:get().meta.score, nil, "the clip keeps no score")
    local own = clip:notes()[2].meta.notation
    eq(own.voice .. " " .. own.letter .. " " .. own.pitch, "1 1 62", "a note keeps its voice and spelling")
    eq(clip:get().meta.notation.version, 1, "and the clip the version of how it is kept")
    local xml_path = T.scratch .. "/midi-ids.musicxml"
    require("notation.files").export(xml_path, { clip })
    local f = io.open(xml_path)
    local xml = f:read("*a")
    f:close()
    eq(xml:find('<note id="n' .. clip:notes()[2].id .. '">', 1, true) ~= nil, true, "MusicXML carries each note's id")
    view:set(36, 1)
    keys("<C-a>")
    eq(written(view), "q C4 q D#4 q E4 qr | R", "sharpened")
    keys("u")
    eq(played(clip), "C4@0+1 D4@1+1 E4@2+1", "undo: one step")
    keys("u")
    eq(played(clip), "", "the notes entered in one go, one step")
    keys("<C-r><C-r>")
    local path = T.scratch .. "/midi-roundtrip"
    api.project_save(path)
    api.project_load(path)
    paw.flush()
    local again = paw.parts()[1]:clips()[1]
    view:edit(again)
    eq(played(again), "C4@0+1 D#4@1+1 E4@2+1", "saved and loaded")
    eq(written(view), "q C4 q D#4 q E4 qr | R", "and written the same")
  end
)

test(
  "midi: what notation decided follows each note through roll moves, copies and undo, and goes with a deleted note",
  function()
    local view, clip = song(nil, 4)
    keys("icdef<Esc>")
    view:set(37, 2)
    keys("g~in")
    view:set(35, 0)
    keys("g>")
    eq(written(view), "q C4 q D4 q Fb4 q Fn4", "E spelled F flat")
    local fb = id_at(clip, "E4", 2)
    -- The roll moves the E, copies it, and deletes the C.
    for i, n in ipairs(clip:notes()) do
      if n.id == fb then clip:set_note(i, { start = 2.5, length = 0.5 }) end
    end
    api.undo_checkpoint()
    eq(written(view):find("Fb4", 1, true) ~= nil, true, "moved: still F flat " .. written(view))
    local e = clip:notes()[3]
    clip:add_note({ pitch = e.pitch, start = 3.5, length = 0.5, meta = e.meta })
    api.undo_checkpoint()
    eq(spelled(view, clip, "E4", 3.5), "Fb4", "copied with it")
    keys("u")
    eq(spelled(view, clip, "E4", 2.5), "Fb4", "undo: the copy goes, the spelling stays")
    local accent_before = view:layout().measures[1].staves[1][1].art
    eq(accent_before and accent_before.accent, true, "the C's accent")
    clip:remove_note(1)
    api.undo_checkpoint()
    eq(written(view):find("C4", 1, true), nil, "the C deleted")
    local any_accent = false
    for _, ev in ipairs(view:layout().measures[1].staves[1]) do
      any_accent = any_accent or (ev.art and ev.art.accent) or false
    end
    eq(any_accent, false, "and its accent with it")
    eq(spelled(view, clip, "E4", 2.5), "Fb4", "a roll edit loses no other note's spelling")
  end
)

-- Marks write MIDI -------------------------------------------------------------------------------

test(
  "midi: marks write MIDI when they are written; the roll's edits after are kept; taking one away takes off what it added",
  function()
    local view, clip = song(nil, 8)
    keys("icdefgabc<Esc>")
    view:set(35, 0)
    paw.cmd("notation.dyn", { "p" })
    api.undo_checkpoint()
    view:set(nil, 4)
    paw.cmd("notation.dyn", { "f" })
    api.undo_checkpoint()
    local function vel()
      local v = {}
      for i, n in ipairs(clip:notes()) do
        v[i] = n.velocity
      end
      return table.concat(v, " ")
    end
    eq(vel(), "52 52 52 52 96 96 96 96", "p, then f from bar 2")
    paw.commands.exec("1notation.cresc")
    api.undo_checkpoint()
    local ramp = {}
    for i, n in ipairs(clip:notes()) do
      ramp[i] = n.velocity
    end
    eq(
      ramp[1] == 52 and ramp[2] > 52 and ramp[3] > ramp[2] and ramp[4] > ramp[3] and ramp[4] < 96,
      true,
      "a crescendo over bar 1 ramps to the f: " .. vel()
    )
    keys("u")
    eq(vel(), "52 52 52 52 96 96 96 96", "undone")
    -- Accents and staccatos.
    view:set(36, 1)
    keys("g>")
    eq(clip:notes()[2].velocity, 72, "an accent: 20 louder")
    keys("g'")
    eq(played(clip):match("D4@1%+[%d.]+"), "D4@1+0.5", "staccato: half as long")
    eq(
      written(view):match("q D4'") ~= nil or written(view):find("D4", 1, true) ~= nil,
      true,
      "still written a quarter: " .. written(view)
    )
    eq(written(view):sub(1, 9), "q C4 q D4", "a quarter, not an eighth and a rest")
    -- The roll lengthens the D: the staccato is a label now, the MIDI the roll's.
    clip:set_note(2, { length = 0.75 })
    api.undo_checkpoint()
    view:set(36, 1)
    keys("g'")
    eq(played(clip):match("D4@1%+[%d.]+"), "D4@1+0.75", "taking the staccato away leaves the roll's length")
    keys("g>")
    eq(clip:notes()[2].velocity, 52, "and the accent's 20 come off a velocity still as the accent left it")
    view:set(37, 2)
    keys("g>")
    clip:set_note(3, { velocity = 40 })
    api.undo_checkpoint()
    view:set(37, 2)
    keys("g>")
    eq(clip:notes()[3].velocity, 40, "an accent taken away leaves the velocity that the roll gave after it")
  end
)

test(
  "midi: a clip kept as a score the old way reads as its notes and marks, and the first edit keeps them as notation data",
  function()
    local view = T.extension("notation", "notation.model")
    local D = require("notation.doc")
    fresh()
    local part = paw.add_part({ name = "Old" })
    -- Notes as the old rendering left them: 90% of their values, each naming its written note.
    local notes = {}
    for i, p in ipairs({ 60, 62, 65, 65 }) do
      notes[i] =
        { pitch = p, start = i - 1, length = 0.9, velocity = 52, meta = { score = { e = "e" .. i, n = "n" .. i } } }
    end
    local clip = part:add_clip({ start = 0, length = 4, name = "old", notes = notes })
    -- Its score: the third note E sharp, voice 2 for the last, a p, a staccato on the D.
    local sc = D.new({ { start = 0, num = 4, den = 4 } }, { "treble" })
    local m = sc.measures[1]
    local function chord(id, step, alter, art)
      return {
        id = "e" .. id,
        kind = "chord",
        dur = { 1, 4 },
        dots = 0,
        art = art,
        notes = { { id = "n" .. id, step = step, alter = alter, octave = 4 } },
      }
    end
    m.voices = {
      {
        staff = "s1",
        voice = 1,
        events = {
          chord(1, 0, 0),
          chord(2, 1, 0, { staccato = true }),
          chord(3, 2, 1),
          { id = "r1", kind = "rest", dur = { 1, 4 }, dots = 0 },
        },
      },
      { staff = "s1", voice = 2, events = { { id = "r2", kind = "rest", dur = { 3, 4 }, dots = 0 }, chord(4, 3, 0) } },
    }
    sc.marks = { { id = "k1", kind = "dynamic", value = "p", from = { measure = m.id, at = { 0, 1 } } } }
    local stored = {
      version = 1,
      rev = "old",
      origin = { 0, 1 },
      staves = sc.staves,
      marks = sc.marks,
      next = 9,
      measures = { api.json_encode(m) },
    }
    clip.meta = { score = stored }
    paw.flush()
    paw.keymap.set_mode("n")
    view:edit(clip)
    api.undo_checkpoint()
    eq(written(view, 1, 1), "q C4 q D4' q E#4 qr", "read as the score said: E sharp, a staccato")
    eq(written(view, 1, 2), "hr qr q F4", "the second voice")
    eq(view:layout().measures[1].marks[1].value, "p", "the dynamic")
    eq(clip:get().meta.score ~= nil, true, "reading it writes nothing")
    view:set(35, 0)
    keys("<C-a>")
    eq(clip:get().meta.score, nil, "the first edit keeps it the new way")
    eq(clip:notes()[1].pitch, 61, "and is made")
    eq(written(view, 1, 1), "q C#4 q D4' q E#4 qr", "the rest written as it was")
    eq(written(view, 1, 2), "hr qr q F4", "voices too")
    eq(clip:notes()[3].meta.notation.letter, 2, "the spelling is on the note")
    eq(clip:notes()[2].meta.score, nil, "and the notes name no written note")
    eq(clip:get().meta.notation.marks[1].kind, "dynamic", "the dynamic is the clip's")
    keys("u")
    eq(clip:get().meta.score ~= nil, true, "one undo step takes the edit and the keeping back")
  end
)

-- Scores kept the old way -------------------------------------------------------------------------

-- The piano roll beside -------------------------------------------------------------------------------

test(
  "midi: the piano roll is a plain MIDI editor; with timebind the note under one window's cursor is outlined in the other",
  function()
    local view, clip = song(nil, 4)
    keys("icdef<Esc>")
    local roll = paw.ui.views:get("pianoroll")
    roll:edit(clip)
    local rollscore = require("notation.roll")
    local rows = {}
    for _, row in ipairs(api.ui_view_snapshot("pianoroll", 140, 40).rows) do
      local parts = {}
      for _, run in ipairs(row) do
        parts[#parts + 1] = run.text
      end
      rows[#rows + 1] = table.concat(parts)
    end
    local text = table.concat(rows, "\n")
    eq(text:find("notation", 1, true), nil, "the roll says nothing of notation")
    eq(rollscore.partner("pianoroll"), nil, "not bound: no outline")
    T.after(function()
      for _, win in ipairs(paw.layout.windows(paw.ui.layout)) do
        if win.view == "pianoroll" or win.view == "notation" then paw.layout.set_option(win, "timebind", false) end
      end
      paw.ui.hide("notation")
      paw.ui.hide("pianoroll")
    end)
    paw.ui.show("pianoroll")
    paw.ui.show("notation")
    for _, win in ipairs(paw.layout.windows(paw.ui.layout)) do
      if win.view == "pianoroll" or win.view == "notation" then paw.layout.set_option(win, "timebind", true) end
    end
    eq(rollscore.bound(clip.id), true, "bound")
    view:set(36, 1)
    eq(rollscore.partner("pianoroll"), clip:notes()[2].id, "the roll outlines the note under notation's cursor")
    local screen = ""
    for _, row in ipairs(paw.api.ui_view_snapshot("pianoroll", 120, 30).rows) do
      for _, run in ipairs(row) do
        screen = screen .. run.text
      end
      screen = screen .. "\n"
    end
    eq(screen:find(paw.opt.ascii and "[" or "⟦", 1, true) ~= nil, true, "drawn on the roll, for both frontends")
    roll:set(64, 2)
    eq(rollscore.partner("notation"), clip:notes()[3].id, "notation outlines the note under the roll's cursor")
    eq(rollscore.partner_place(), 3, "by its place among the clip's notes")
  end
)

-- Speed ------------------------------------------------------------------------------------------

test(
  "midi: a notation edit in a 64 bar clip costs at most half again the paint after a MIDI edit, and writes and lays out only the bars it changed",
  function()
    T.extension("notation", "notation.model")
    local view = song(nil, 64)
    keys("i")
    for _ = 1, 16 do
      keys("cdedcdec")
    end
    keys("<Esc>")
    view:layout()
    local L, midi = require("notation.layout"), require("notation.midi")
    local laid, written = L.stats.measures, midi.stats.measures
    view:set(36, 33)
    keys("<C-a>")
    view:layout()
    eq(
      midi.stats.measures - written <= 3,
      true,
      "a note sharpened in bar nine writes its bar again, and the ones beside it ("
        .. (midi.stats.measures - written)
        .. ")"
    )
    eq(L.stats.measures - laid <= 3, true, "and lays them out again (" .. (L.stats.measures - laid) .. ")")
  end
)

test(
  "midi: the score of a 64 bar clip written measure by measure is the score written whole, edit after edit",
  function()
    T.extension("notation", "notation.model")
    local midi = require("notation.midi")
    local seed = 5
    local function rnd(n)
      seed = (seed * 1103515245 + 12345) % 2147483648
      return seed % n
    end
    local function chance(k) return rnd(k) == 0 end
    -- 64 bars, 3/4 from bar 20 and 6/8 from bar 40 for four bars each.
    local bars, at = {}, 0
    for i = 1, 64 do
      local num, den = 4, 4
      if i >= 20 and i < 24 then num = 3 end
      if i >= 40 and i < 44 then
        num, den = 6, 8
      end
      bars[i] = { start = at, num = num, den = den, number = i }
      at = at + num * 4 / den
    end
    local length = at
    local notes, next_id = {}, 1
    local function add(n)
      n.id, n.velocity, next_id = next_id, 80, next_id + 1
      notes[#notes + 1] = n
    end
    -- Chords, notes held over barlines, triplets and quintuplets, notes played
    -- off the beat, grace notes, and held notes under the melody (a second
    -- voice, and a grand staff).
    for _, b in ipairs(bars) do
      local len, t = b.num * 4 / b.den, 0
      while t < len - 1e-9 do
        local d = ({ 0.25, 0.5, 0.5, 1, 1, 1.5, 2 })[rnd(7) + 1]
        if b.den == 4 and chance(8) and t + 1 <= len then
          local n = chance(2) and 3 or 5
          for k = 0, n - 1 do
            add({ pitch = 64 + rnd(12), start = b.start + t + k / n, length = 1 / n })
          end
          d = 1
        else
          local p = 62 + rnd(18)
          add({
            pitch = p,
            start = math.max(0, b.start + t + (chance(4) and (rnd(5) - 2) * 0.015 or 0)),
            length = math.min(d, len - t) + (chance(8) and (1 + rnd(3)) or 0),
          })
          if chance(4) then add({ pitch = p - 3 - rnd(4), start = b.start + t, length = math.min(d, len - t) }) end
          if chance(10) and t > 0 then add({ pitch = p + 2, start = b.start + t - 0.06, length = 0.04 }) end
        end
        t = t + d
      end
      if chance(3) then add({ pitch = 45 + rnd(10), start = b.start, length = len * (chance(2) and 1 or 0.75) }) end
    end
    -- What notation decides about some notes.
    local function decide(n)
      local own = ({
        { voice = 2 },
        { letter = n.pitch % 7, alter = 1, pitch = n.pitch },
        { art = { staccato = true } },
        { beam = "break" },
        { art = { trill = true } },
        { staff = 1 },
        {},
      })[rnd(7) + 1]
      n.meta = next(own) and { notation = own } or nil
      if chance(12) then n.lyric = "la" end
    end
    for _, n in ipairs(notes) do
      if chance(6) then decide(n) end
    end
    local own = {
      tuplets = {
        { start = bars[10].start + 1, length = 1, n = 5, normal = 4 },
        { start = bars[12].start, length = 1, plain = true },
      },
      marks = { { kind = "dynamic", at = 4, value = "p" } },
    }
    local opts = { length = length, offset = 0, bars = bars, fifths = -1, tempo = 100, grid = 0.25 }
    local plain
    local function score(memo, again)
      table.sort(
        notes,
        function(a, b)
          return a.start < b.start
            or (a.start == b.start and (a.pitch < b.pitch or (a.pitch == b.pitch and a.id < b.id)))
        end
      )
      midi.memo = memo
      local sc, _, kept = midi.derive(notes, own, opts, again and plain)
      plain = memo and kept or plain
      midi.memo = true
      local out = {}
      for k, v in pairs(sc) do
        if k ~= "rev" and k ~= "_frame" and k ~= "_transcribed" then out[k] = v end
      end
      return midi.serial(out)
    end
    eq(score(true) == score(false), true, "as written")
    local written, edits = midi.stats.measures, 0
    for round = 1, 60 do
      local k = rnd(#notes) + 1
      local n = notes[k]
      local what = ({ "pitch", "move", "nudge", "length", "delete", "add", "decide", "tuplet", "held" })[rnd(9) + 1]
      if what == "pitch" then
        n.pitch = n.pitch + (chance(2) and 1 or -1)
      elseif what == "move" then
        n.start = math.max(0, n.start + (chance(2) and 0.25 or -0.25))
      elseif what == "nudge" then
        n.start = math.max(0, n.start + (rnd(3) - 1) * 0.02)
      elseif what == "length" then
        n.length = math.max(0.1, n.length + (chance(2) and 0.5 or -0.5))
      elseif what == "delete" then
        table.remove(notes, k)
      elseif what == "add" then
        add({ pitch = 60 + rnd(20), start = rnd(math.floor(length * 4)) / 4, length = 0.25 * (1 + rnd(8)) })
      elseif what == "decide" then
        decide(n)
      elseif what == "tuplet" then
        own.tuplets[#own.tuplets + 1] =
          { start = bars[rnd(64) + 1].start + rnd(3), length = 1, n = ({ 3, 5, 6, 7 })[rnd(4) + 1] }
      else
        add({ pitch = 40 + rnd(10), start = rnd(math.floor(length)), length = 2 + rnd(6) })
      end
      -- Two notes of one pitch at one time are one.
      for i = #notes, 2, -1 do
        local a, b = notes[i], notes[i - 1]
        if a.pitch == b.pitch and math.abs(a.start - b.start) < 1e-6 then table.remove(notes, i) end
      end
      local memo = score(true)
      edits = edits + 1
      eq(memo == score(false), true, "after edit " .. round .. " (" .. what .. ")")
      own.marks[1].at, own.marks[1].id = rnd(math.floor(length)), "k" .. (5000 + round)
      own.bars = { { at = bars[rnd(64) + 1].start, barline = "||", key = { fifths = rnd(7), name = "D major" } } }
      eq(score(true, true) == score(false), true, "a sign and a mark after edit " .. round .. ", the music kept")
    end
    local per = (midi.stats.measures - written) / edits
    eq(per < 4, true, string.format("each edit wrote %.1f of 64 measures again", per))
  end
)

-- The score written measure by measure ------------------------------------------------------------

test("the score of a whole part plays a note whole across an inner edge of a comp, as playback does", function()
  local _, clip, part = song({ { pitch = 60, start = 1, length = 2, velocity = 80 } }, 8)
  paw.takes.new(clip.id)
  clip:set_notes({ { pitch = 72, start = 0, length = 8, velocity = 80 } })
  paw.takes.comp(part.id, 1, 0, 2)
  local layout = require("notation.export").part_layout(part, {})
  local out = {}
  for _, ev in ipairs(layout.measures[1].staves[1]) do
    out[#out + 1] = ev.kind .. "@" .. ev.start .. "+" .. ev.length
  end
  eq(
    table.concat(out, " "),
    "rest@0+1 note@1+1 note@2+1 rest@3+1",
    "take 1's note lasts from beat 1 to 3, tied over beat 2"
  )
end)

--- What a clip sings (`.` a note with no lyric, `r` a rest), the lyrics that
--- its part has as MusicXML, and what the file sings when paw reads it.
for _, row in ipairs({
  { "ca- - ra mi", "begin:ca<extend/> end:ra single:mi", "ca- - ra mi" },
  { "fiam- . . ma", "begin:fiam<extend/> end:ma", "fiam- - - ma" },
  { "fiam- - . ma", "begin:fiam<extend/> end:ma", "fiam- - - ma" },
  { "fiam- . - ma", "begin:fiam<extend/> end:ma", "fiam- - - ma" },
  { "fiam- r - .", 'begin:fiam <extend type="stop"/>', "fiam- - ." },
  { "te + +~ sol", "single:te<extend/> single:sol", "te - - sol" },
  { "te_ . . sol", "single:te<extend/> single:sol", "te - - sol" },
  { "te . . sol", "single:te single:sol", "te . . sol" },
  { "te_ . r .", "single:te<extend/>", "te - ." },
  { "no_ad la[la] +* _", "single:no single:ad single:la<extend/>", "no_ad la - -" },
}) do
  test("a part as MusicXML sings what the page shows: " .. row[1], function()
    local notes, beat = {}, 0
    for word in row[1]:gmatch("%S+") do
      if word ~= "r" then
        local lyric = word ~= "." and word or nil
        notes[#notes + 1] = { pitch = 60 + beat, start = beat, length = 1, velocity = 80, lyric = lyric }
      end
      beat = beat + 1
    end
    song(notes, 4)
    local path = T.scratch .. "/sung.musicxml"
    paw.cmd("notation.export", { path, "part" })
    local file = assert(io.open(path))
    local text = file:read("*a"):gsub("<elision>‿</elision>", '</lyric><lyric number="1">')
    file:close()
    local out = {}
    for lyric in text:gmatch('<lyric number="1">(.-)</lyric>') do
      out[#out + 1] = lyric:gsub("<syllabic>(%w+)</syllabic><text>(%w+)</text>", "%1:%2")
    end
    eq(table.concat(out, " "), row[2], "the file")
    paw.cmd("open!", { path })
    paw.flush()
    local sung = {}
    for i, n in ipairs(paw.parts()[1]:clips()[1]:notes()) do
      sung[i] = n.lyric or "."
    end
    eq(table.concat(sung, " "), row[3], "read again")
  end)
end
