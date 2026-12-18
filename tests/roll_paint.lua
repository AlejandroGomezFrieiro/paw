local T = ...
local test, eq = T.test, T.eq

local RW = require("paw.roll_window")

--- A roll on the clip `riff` (four beats from beat 4) with `notes`, the
--- note grid `grid` and the lanes `lanes` under it (none when nil, the
--- lanes that a roll opens with when "default"), in a song with the parts
--- `others` too. The riff has the moves `controls`.
local function roll_on(notes, grid, lanes, others, controls)
  local riff = { name = "riff", start = 4, length = 4, notes = notes, controls = controls }
  local parts = { { name = "Keys", clips = { riff } } }
  for _, part in ipairs(others or {}) do
    parts[#parts + 1] = part
  end
  T.start({ parts = parts })
  paw.opt.note_grid = grid or "1/4"
  T.keys(":e roll://riff<CR>")
  T.input("<Esc><Esc>")
  local win = RW.window()
  RW.set_folds(win, nil)
  if lanes ~= "default" then win.lanes = lanes or { list = {}, focus = 0, custom = true } end
  local roll = paw.ui.views:get("pianoroll")
  T.after(function() roll.kernel_paints = true end)
  local start = 4 * paw.timegrid.TPQ
  roll.pitch, roll.tick, roll.want = 60, start, start
  return roll, win
end

--- The frame that the view draws whole and the frame that the kernel
--- paints, on a screen 80 columns wide and `height` rows tall (24 when
--- nil), and why the kernel declined, if it did.
local function frames(roll, height)
  roll.kernel_paints = false
  local lua = paw.api.ui_frame_snapshot(80, height or 24)
  roll.kernel_paints = true
  local kernel = paw.api.ui_frame_snapshot(80, height or 24)
  return lua, kernel, roll.kernel_declined
end

local RIFF = { { pitch = 64, start = 0, length = 1 }, { pitch = 60, start = 1, length = 1 } }

--- Moves of the modulation wheel, the pitch wheel, the pressure and the
--- program, one move of a note, and one move after the end of the riff.
local MOVES = {
  { start = 0.5, type = "cc", number = 1, value = 0.2 },
  { start = 1.25, type = "cc", number = 1, value = 0.9 },
  { start = 1.3, type = "cc", number = 1, value = 0.6 },
  { start = 2.5, type = "cc", number = 1, value = 0.5 },
  { start = 5, type = "cc", number = 1, value = 1 },
  { start = 1, type = "bend", value = -0.5 },
  { start = 3, type = "bend", value = 0.75 },
  { start = 0.75, type = "pressure", value = 0.4 },
  { start = 2, type = "cc", number = 1, value = 0.1, key = 60 },
  { start = 0, type = "program", program = 5 },
  { start = 2.25, type = "program", program = 12 },
}

--- Notes off the grid of a quantize, one of them over the range of a
--- stack that drops it.
local OFF_GRID = {
  { pitch = 64, start = 0.25, length = 1 },
  { pitch = 60, start = 1.25, length = 1 },
  { pitch = 67, start = 2, length = 1 },
  { pitch = 62, start = 3, length = 1 },
}

--- A stack that moves the notes to the beats, plays them harder, and
--- drops each note over F4.
local STACK = {
  { kind = "quantize", params = { grid = 1, strength = 1 } },
  { kind = "velocity", params = { add = 20 } },
  { kind = "range", params = { low = 0, high = 65, mode = "drop" } },
}

--- Notes with their own bends: one up with a long lyric, one down, and a
--- short one.
local BENT = {
  { pitch = 64, start = 0, length = 1, lyric = "lalala" },
  { pitch = 60, start = 1, length = 2 },
  { pitch = 67, start = 3, length = 0.25 },
}
local BENDS = {
  { start = 0.5, type = "bend", value = 0.5, key = 64 },
  { start = 1.5, type = "bend", value = -0.25, key = 60 },
  { start = 3, type = "bend", value = 0.5, key = 67 },
}

--- Notes whose lyric is two wide letters (four columns) at the widths 4, 5
--- and 6 columns of a note, and a note of three columns.
local WIDE = {
  { pitch = 64, start = 0, length = 1, lyric = "あい" },
  { pitch = 62, start = 1, length = 1.25, lyric = "あい" },
  { pitch = 60, start = 2.5, length = 1.5, lyric = "あい" },
  { pitch = 65, start = 0, length = 0.75, lyric = "あい" },
}
local WIDE_BENDS = {
  { start = 0.5, type = "bend", value = 0.5, key = 64 },
  { start = 1.5, type = "bend", value = -0.25, key = 62 },
  { start = 3, type = "bend", value = 0.5, key = 60 },
  { start = 0.5, type = "bend", value = 0.5, key = 65 },
}

--- Two notes on one key that overlap: a bend inside both belongs to the
--- one that started last. A third note has a bend that ends exactly at its
--- end, and a fourth has a bend that another key owns.
local SHARED_KEY = {
  { pitch = 60, start = 0, length = 2 },
  { pitch = 60, start = 1, length = 2 },
  { pitch = 64, start = 3, length = 1 },
  { pitch = 67, start = 0, length = 1 },
}
local SHARED_BENDS = {
  { start = 1.5, type = "bend", value = 0.5, key = 60 },
  { start = 0.5, type = "bend", value = -0.5, key = 60 },
  { start = 4 - 1e-9, type = "bend", value = 0.5, key = 64 },
  { start = 0.5, type = "bend", value = 0.5, key = 65 },
}

--- A chord that an arpeggio breaks into notes that it makes, behind a
--- velocity entry that the roll edits as the notes.
local CHORD = {
  { pitch = 60, start = 0, length = 2 },
  { pitch = 64, start = 0, length = 2 },
  { pitch = 67, start = 2, length = 1 },
}
local MADE = {
  { kind = "velocity", params = { add = 10 } },
  { kind = "arpeggiate", params = { step = 0.5, mode = "up" } },
}

--- The init.lua of an extension that defines the kind `twice`: each note
--- is played again an octave down at the same start, softer.
local TWICE = [[
paw.kinds.define("modifier", "twice", {
  title = "Twice",
  main = "octaves",
  schema = { octaves = { type = "integer", minimum = 1, maximum = 3, default = 1 } },
  run = function(notes)
    local n = #notes.start
    notes.from = {}
    for i = 1, n do
      notes.from[i], notes.from[n + i] = i, i
      notes.start[n + i], notes.length[n + i] = notes.start[i], notes.length[i]
      notes.pitch[n + i], notes.velocity[n + i] = notes.pitch[i] - 12, 30
    end
    return notes
  end,
  short = function() return "twice" end,
  describe = function() return "twice" end,
})
]]

--- Load the extension of `TWICE` until the test ends.
local function load_twice()
  local dir = T.scratch .. "/roll-paint/twice"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/init.lua", TWICE)
  T.after(function() paw.ext.unload("twice") end)
  eq(paw.ext.load(dir).ok, true, "the extension twice loads")
end

local TWICE_STACK = { { kind = "twice" } }

local PIXELS = { graphics = true, under = true, cell = { w = 8, h = 16 } }

--- Say that the terminal shows `caps`, and put back what it showed at the
--- end of the test.
local function show_caps(caps)
  local before = paw.api.ui_caps()
  T.after(function() paw.api.ui_caps_set(before) end)
  paw.api.ui_caps_set(caps)
end

--- The lanes of a window: `lane` alone, with the keys when `focus`.
local function only(lane, focus) return { list = { lane }, focus = focus and 1 or 0, custom = true } end
local CC1, BEND = { kind = "cc", number = 1 }, { kind = "bend" }

--- Two parts whose notes sound behind the riff: one under a note of the
--- riff, one on a row of its own, and one that starts before the riff.
local OTHERS = {
  {
    name = "Bass",
    clips = {
      {
        name = "low",
        start = 4,
        length = 4,
        notes = { { pitch = 64, start = 0, length = 2 }, { pitch = 62, start = 1.5, length = 1 } },
      },
    },
  },
  {
    name = "Pad",
    clips = {
      {
        name = "pad",
        start = 2,
        length = 8,
        notes = { { pitch = 67, start = 1, length = 4 }, { pitch = 59, start = 3, length = 3 } },
      },
    },
  },
}

--- Two parts whose notes of one pitch overlap behind the riff, each in
--- the color of its part.
local OVERLAP = {
  {
    name = "Bass",
    clips = { { name = "low", start = 4, length = 4, notes = { { pitch = 62, start = 0, length = 2 } } } },
  },
  {
    name = "Pad",
    clips = { { name = "pad", start = 4, length = 4, notes = { { pitch = 62, start = 1, length = 2 } } } },
  },
}

--- Make the second take of the clip `riff`, which a producer derives from
--- a clip of another part, the take that plays.
local function play_a_derived_take()
  local riff = paw.parts()[1]:clips()[1]
  local words = paw.add_part({ name = "Words" }):add_clip({ name = "words", start = 0, length = 4, notes = RIFF })
  paw.producers.define("sing", { tier = "kernel", run = function() return { notes = RIFF } end })
  T.after(function() paw.producers.remove("sing") end)
  paw.takes.derive(riff, "sing", nil, { from = words.id, seed = 1, name = "sung" })
  T.settle()
  local takes = paw.api.clip_get(riff.id).takes.list
  paw.api.clip_takes_set(
    riff.id,
    { active = 2, list = { { name = "own", from = 1 }, { name = "sung", provenance = takes[2].provenance, from = 2 } } }
  )
end

--- A kind of part whose singer sings the lyric of each note: its letters
--- as phonemes, the consonants before the first vowel a 32nd note early,
--- the parameter `cutoff` of a synth of the part as a lane, and a line of
--- the pitch that it sang.
local CHOIR = {
  title = "Choir",
  singer = {
    meta = "choir",
    voices = 1,
    controls = {
      { key = "po", kind = "choice", choices = function() return { "en", "es" } end },
      { key = "cut", kind = "param", param = "cutoff" },
      {
        key = "ph",
        kind = "phonemes",
        of = function(note)
          local out, vowel = {}, false
          for ch in (note.lyric or ""):gmatch("%a") do
            vowel = vowel or ch:match("[aeiou]") ~= nil
            out[#out + 1] = { phoneme = ch, tick = vowel and 0 or -paw.timegrid.TPQ / 8 }
          end
          return out, false
        end,
      },
    },
    name = function() return "Alto" end,
    phrases = function() return {} end,
    pitch_line = function() return { { 0.5, 62.4 }, { 1.5, 60.2 }, { 2.5, 60.2 } } end,
  },
}

--- Notes with lyrics for the singer of `CHOIR`.
local SUNG = {
  { pitch = 64, start = 0, length = 1, lyric = "sta" },
  { pitch = 60, start = 1, length = 1, lyric = "ri" },
}

--- Make the part of the clip `riff` a part of the kind of `CHOIR`, with a
--- synth, until the test ends. With `lanes`, the window then shows the
--- lanes that `lanes()` gives.
local function sing(lanes)
  return function()
    paw.kinds.define("part", "choir", CHOIR)
    T.after(function() paw.kinds.remove("part", "choir") end)
    local part = paw.parts()[1]
    part:add_device("synth")
    paw.api.part_set(part.id, { kind = "choir" })
    if lanes then RW.window().lanes = lanes() end
    paw.flush()
    T.settle()
  end
end

--- Keep the notes of the clip `riff` as take 1, and play a take 2 of
--- other notes. The roll `roll` shows take 1 behind the notes.
local function show_a_ghost_take(roll)
  local riff = paw.parts()[1]:clips()[1]
  paw.takes.new(riff.id)
  riff:set_notes({ { pitch = 62, start = 0.5, length = 1 }, { pitch = 65, start = 2, length = 2 } })
  paw.flush()
  roll.ghost_take = 1
  T.after(function() roll.ghost_take = nil end)
end

--- Notes with the attribute of an articulation, of a pitch and of another
--- type, and a note too short for a label.
local ARTICULATED = {
  { pitch = 64, start = 0, length = 1, attr = { type = 0x11, data = 0xA000 } },
  { pitch = 60, start = 1, length = 1, attr = { type = 0x10, data = 0x2300 }, lyric = "la" },
  { pitch = 67, start = 2, length = 1, attr = { type = 3, data = 1024 } },
  { pitch = 62, start = 3, length = 0.25, attr = { type = 0x1B, data = 0x3000 } },
  { pitch = 65, start = 3, length = 1, attr = { type = 2, data = 5 } },
}

--- Set up the roll of `case`, paint it in Lua and in the kernel, and check
--- that the kernel paints each cell as the view draws it.
local function paints_as_view(case)
  local roll, win = roll_on(case.notes or RIFF, case.grid, case.lanes, case.others, case.controls)
  paw.api.ui_frame_snapshot(80, case.height or 24)
  local before = {}
  for name, value in pairs(case.opts or {}) do
    before[name] = paw.opt[name]
    paw.opt[name] = value
  end
  if case.caps then
    local caps = paw.api.ui_caps()
    T.after(function() paw.api.ui_caps_set(caps) end)
    paw.api.ui_caps_set(case.caps)
  end
  if case.folds then RW.set_folds(win, case.folds()) end
  if case.rows then paw.vzoom.step(case.rows, { view = "pianoroll" }) end
  for name, def in pairs(case.hl or {}) do
    paw.ui.hl(name, def)
  end
  if case.zoom then RW.set_zoom(win, case.zoom) end
  if case.scroll then roll.scroll = case.scroll end
  if case.pitch then roll.pitch = case.pitch end
  if case.off then roll.tick = roll.tick + 7 end
  if case.at_beat then roll.tick = roll.tick + case.at_beat * paw.timegrid.TPQ end
  if case.choose then paw.controls.select(paw.parts()[1]:clips()[1].id, case.choose, "only") end
  if case.setup then case.setup(roll, win) end
  if case.stack then
    paw.api.clip_set(paw.parts()[1]:clips()[1].id, { modifiers = case.stack })
    paw.flush()
    T.settle()
  end
  roll.look = case.look
  if case.keys then T.input(case.keys) end
  if case.at then
    paw.api.transport_seek(case.at)
    T.after(function() paw.api.transport_seek(0) end)
  end
  local lua, kernel, declined = frames(roll, case.height)
  eq(declined, nil, case.what .. ": the kernel paints it")
  for y, row in ipairs(lua.cells) do
    eq(kernel.cells[y], row, case.what .. ", line " .. y .. ":\n" .. kernel.text[y] .. "\n" .. lua.text[y])
  end
  eq(kernel, lua, case.what)
  if case.lacks then
    eq(table.concat(kernel.text, "\n"):find(case.lacks, 1, true), nil, case.what .. ": the frame has no " .. case.lacks)
  end
  for name, value in pairs(before) do
    paw.opt[name] = value
  end
  for name in pairs(case.hl or {}) do
    paw.ui.hl(name, paw.theme.groups[name])
  end
  if case.rows then paw.vzoom.fit({ view = "pianoroll" }) end
end

test("the kernel paints the notes of the roll as the view draws them, at each edge of a window", function()
  local cases = {
    { what = "notes on a plain roll" },
    {
      what = "folds of pitch",
      folds = function() return require("paw.roll_rows").close_all({ [64] = true, [60] = true }) end,
    },
    {
      what = "a scale",
      folds = function()
        return require("paw.roll_rows").scale({ [64] = true, [60] = true }, 0, { 0, 2, 4, 5, 7, 9, 11 })
      end,
    },
    { what = "a zoom with the steps of the grid", zoom = 16, grid = "1/16" },
    { what = "the first zoom with the steps of the grid", zoom = 8, grid = "1/16" },
    { what = "two lines to a row of pitch", rows = 1 },
    { what = "a scroll", scroll = 2 },
    { what = "a note across the left edge", notes = { { pitch = 60, start = 0, length = 3 } }, scroll = 1 },
    { what = "a note across the right edge", notes = { { pitch = 60, start = 3, length = 1 } }, zoom = 24 },
    {
      what = "a short note and a late start",
      notes = { { pitch = 62, start = 0.05, length = 0.05 }, { pitch = 60, start = 0.125, length = 1 } },
      zoom = 4,
    },
    {
      what = "overlapping notes",
      notes = { { pitch = 60, start = 0.5, length = 2 }, { pitch = 60, start = 1, length = 2 } },
    },
    {
      what = "the colours of velocity",
      notes = {
        { pitch = 64, start = 0, length = 1, velocity = 30 },
        { pitch = 62, start = 1, length = 1, velocity = 70 },
        { pitch = 60, start = 2, length = 1, velocity = 110 },
      },
    },
    { what = "a lyric", notes = { { pitch = 60, start = 0, length = 2, lyric = "la" } } },
    { what = "the cursor on a note", pitch = 64 },
    { what = "the cursor off the grid", off = true },
    { what = "the playhead over the clip", at = 5.5 },
    { what = "the playhead before the clip", at = 2 },
    { what = "the playhead on the cursor", at = 4 },
    { what = "the playhead on a range", notes = { { pitch = 60, start = 0, length = 3 } }, keys = "vl", at = 4 },
    { what = "plain text", opts = { ascii = true } },
    { what = "the palette of paw", opts = { termpalette = false } },
    { what = "256 colours", opts = { termcolors = "256" } },
    { what = "a range of visual mode", keys = "vll" },
    {
      what = "a range over the note under the cursor",
      notes = { { pitch = 60, start = 0, length = 3 } },
      keys = "vl",
    },
    {
      what = "a colour of the theme changed",
      hl = { RollRow = { fg = "#a0b0c0", bg = "#203040" } },
    },
    { what = "the notes of a selection", keys = "vll<Esc>" },
    { what = "the notes of other parts", others = OTHERS },
    { what = "the notes of other parts with a scroll", others = OTHERS, scroll = 1 },
    { what = "the notes of other parts at a zoom", others = OTHERS, zoom = 24 },
    {
      what = "the notes of other parts in folds",
      others = OTHERS,
      folds = function() return require("paw.roll_rows").close_all({ [64] = true, [60] = true }) end,
    },
    { what = "the notes of other parts in plain text", others = OTHERS, opts = { ascii = true } },
    { what = "the notes of other parts in the palette of paw", others = OTHERS, opts = { termpalette = false } },
    { what = "the notes of other parts under a lane", others = OTHERS, lanes = "default" },
    { what = "notes of two parts that overlap behind the notes", others = OVERLAP },
    { what = "a window that is not focused with the cursor on a note", pitch = 64, keys = "<C-w>v" },
    { what = "what the stacks play behind the notes", notes = OFF_GRID, stack = STACK },
    { what = "only what the stacks play", notes = OFF_GRID, stack = STACK, look = "played" },
    { what = "what the stacks play at a scroll", notes = OFF_GRID, stack = STACK, scroll = 1, zoom = 4 },
    { what = "what the stacks play in plain text", notes = OFF_GRID, stack = STACK, opts = { ascii = true } },
    {
      what = "what the stacks play and the legend",
      notes = OFF_GRID,
      stack = STACK,
      opts = { roll_legend = "always" },
    },
    {
      what = "the legend in plain text",
      notes = OFF_GRID,
      stack = STACK,
      opts = { roll_legend = "always", ascii = true },
    },
    { what = "notes with their own bends", notes = BENT, controls = BENDS },
    { what = "notes with their own bends in plain text", notes = BENT, controls = BENDS, opts = { ascii = true } },
    { what = "notes with their own bends at a zoom", notes = BENT, controls = BENDS, zoom = 4 },
    { what = "a lyric of wide letters", notes = WIDE, zoom = 4 },
    { what = "a lyric of wide letters at a zoom", notes = WIDE, zoom = 8 },
    { what = "a lyric of wide letters on bent notes", notes = WIDE, controls = WIDE_BENDS, zoom = 4 },
    { what = "a lyric of wide letters on bent notes at a zoom", notes = WIDE, controls = WIDE_BENDS, zoom = 5 },
    {
      what = "a lyric of wide letters in plain text on bent notes",
      notes = WIDE,
      controls = WIDE_BENDS,
      zoom = 4,
      opts = { ascii = true },
    },
    {
      what = "a lyric of wide letters on notes that the stack drops",
      notes = {
        { pitch = 70, start = 0, length = 1, lyric = "あい" },
        { pitch = 72, start = 1, length = 1.25, lyric = "あい" },
        { pitch = 74, start = 2.5, length = 1.5, lyric = "あい" },
      },
      stack = STACK,
      zoom = 4,
    },
    { what = "bends on two notes of one key that overlap", notes = SHARED_KEY, controls = SHARED_BENDS },
    { what = "bends on two notes of one key at a zoom", notes = SHARED_KEY, controls = SHARED_BENDS, zoom = 4 },
    {
      what = "notes that an entry makes, behind an entry that the roll edits",
      notes = CHORD,
      stack = MADE,
      zoom = 8,
    },
    {
      what = "notes that an entry makes, only what plays",
      notes = CHORD,
      stack = MADE,
      look = "played",
      zoom = 8,
    },
    {
      what = "the notes of other parts behind the notes and what the stacks play",
      notes = OFF_GRID,
      stack = STACK,
      others = OTHERS,
    },
    {
      what = "the notes of other parts and the ghosts in plain text",
      notes = OFF_GRID,
      stack = STACK,
      others = OTHERS,
      opts = { ascii = true },
    },
    {
      what = "a stack that starts with an entry of the ink, and a context",
      notes = OFF_GRID,
      stack = { { kind = "velocity", params = { add = 5 } }, unpack(STACK) },
      others = OVERLAP,
    },
    { what = "notes that a kind of an extension plays twice", notes = RIFF, stack = TWICE_STACK, setup = load_twice },
  }
  for _, case in ipairs(cases) do
    paints_as_view(case)
  end
end)

test("the kernel paints the lanes under the roll as the view draws them", function()
  local lane = { kind = "velocity" }
  local cases = {
    { what = "a lane of velocity", lanes = "default" },
    {
      what = "a lane with the cursor on a note that is played twice at its start",
      notes = RIFF,
      stack = TWICE_STACK,
      setup = load_twice,
      pitch = 64,
      lanes = "default",
      lacks = "v100▔",
    },
    {
      what = "a lane with the velocities that made notes play",
      notes = CHORD,
      stack = MADE,
      pitch = 60,
      lanes = "default",
    },
    {
      what = "a lane with the velocities of what plays in plain text",
      notes = CHORD,
      stack = MADE,
      lanes = "default",
      opts = { ascii = true },
    },
    { what = "an empty lane", notes = {}, lanes = "default" },
    {
      what = "a lane of loud and soft notes and a chord",
      notes = {
        { pitch = 64, start = 0, length = 1, velocity = 127 },
        { pitch = 60, start = 0, length = 1, velocity = 20 },
        { pitch = 62, start = 1, length = 1, velocity = 1 },
        { pitch = 60, start = 2.5, length = 1, velocity = 64 },
        { pitch = 67, start = 3.75, length = 0.25, velocity = 100 },
      },
      lanes = "default",
    },
    { what = "a lane with the cursor on a note", pitch = 64, lanes = "default" },
    {
      what = "a lane with notes past both edges",
      notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 3.5, length = 0.5 } },
      scroll = 1,
      zoom = 24,
      lanes = "default",
    },
    { what = "a lane with the notes of a selection", keys = "vll", lanes = "default" },
    { what = "a lane after a selection", keys = "vll<Esc>", lanes = "default" },
    { what = "a tall lane", lanes = { list = { { kind = "velocity", height = 7 } }, focus = 0, custom = true } },
    { what = "a lane that has the keys", lanes = { list = { lane }, focus = 1, custom = true } },
    { what = "a lane in plain text", opts = { ascii = true }, lanes = "default" },
    { what = "a lane in the palette of paw", opts = { termpalette = false }, lanes = "default" },
    { what = "a lane in 256 colours", opts = { termcolors = "256" }, lanes = "default" },
    { what = "a lane of what the stacks play", notes = OFF_GRID, stack = STACK, lanes = "default" },
    {
      what = "a lane of what the stacks play with the cursor on a note",
      notes = OFF_GRID,
      stack = STACK,
      lanes = "default",
      pitch = 62,
      at_beat = 3,
    },
    {
      what = "a lane of only what the stacks play",
      notes = OFF_GRID,
      stack = STACK,
      look = "played",
      lanes = "default",
    },
    { what = "a lane of a control change", controls = MOVES, lanes = only(CC1) },
    { what = "a lane of a control change at the cursor", controls = MOVES, lanes = only(CC1), at_beat = 1.5 },
    { what = "a lane of a control change with no moves", lanes = only({ kind = "cc", number = 7 }) },
    {
      what = "a lane of a control change at a scroll and a zoom",
      controls = MOVES,
      lanes = only(CC1),
      scroll = 1,
      zoom = 24,
    },
    { what = "a lane of a control change with a move chosen", controls = MOVES, lanes = only(CC1), choose = 2 },
    { what = "a lane of a control change that has the keys", controls = MOVES, lanes = only(CC1, true) },
    { what = "a lane of the pitch wheel", controls = MOVES, lanes = only(BEND) },
    { what = "a lane of the pitch wheel with no moves", lanes = only(BEND) },
    { what = "a lane of the pressure", controls = MOVES, lanes = only({ kind = "pressure" }) },
    { what = "a lane of the program", controls = MOVES, lanes = only({ kind = "program" }), at_beat = 2.5 },
    { what = "a lane of a controller in plain text", controls = MOVES, lanes = only(CC1), opts = { ascii = true } },
    {
      what = "a lane of a controller in the palette of paw",
      controls = MOVES,
      lanes = only(BEND),
      opts = { termpalette = false },
    },
    { what = "the first lane of a clip with moves", controls = MOVES, lanes = "default" },
    {
      what = "a lane of a controller in pixels",
      controls = MOVES,
      lanes = only(CC1, true),
      caps = PIXELS,
    },
  }
  for _, case in ipairs(cases) do
    paints_as_view(case)
  end
end)

test("the kernel paints takes and articulations as the view draws them, and lanes it does not know", function()
  local cases = {
    { what = "a take behind the notes", setup = show_a_ghost_take },
    { what = "a take behind the notes in plain text", setup = show_a_ghost_take, opts = { ascii = true } },
    { what = "a comp with its band and a take behind the notes", setup = show_a_ghost_take, keys = "vl\\c" },
    { what = "a clip that plays a derived take", setup = play_a_derived_take },
    { what = "a derived take in plain text", setup = play_a_derived_take, opts = { ascii = true } },
    { what = "notes with articulations", notes = ARTICULATED },
    { what = "notes with articulations in plain text", notes = ARTICULATED, opts = { ascii = true } },
    { what = "a lane of the takes, which the view draws", lanes = only({ kind = "takes" }) },
    { what = "a lane of the takes of a derived take", setup = play_a_derived_take, lanes = only({ kind = "takes" }) },
    {
      what = "a lane of a parameter of a device, which the view draws",
      setup = function(_, win)
        local synth = paw.parts()[1]:add_device("synth")
        win.lanes = only({ kind = "param", number = synth.id, param = "cutoff" }, true)
      end,
    },
    {
      what = "a lane that the view draws under a lane that the kernel draws",
      lanes = { list = { { kind = "velocity" }, { kind = "pitch" } }, focus = 2, custom = true },
      pitch = 64,
      height = 32,
    },
  }
  for _, case in ipairs(cases) do
    paints_as_view(case)
  end
end)

test("a roll that shows what the painter does not draw is drawn whole by the view", function()
  local roll = roll_on(RIFF)
  paw.api.clip_set(paw.parts()[1]:clips()[1].id, { modifiers = { { kind = "transpose", params = { semitones = 3 } } } })
  paw.flush()
  local lua, kernel, declined = frames(roll)
  eq(declined, "a clip whose stack moves its pitches", "the view draws it")
  eq(kernel, lua, "the same frame")
end)

test("the notes of other parts behind a roll follow an edit of those parts", function()
  local roll = roll_on(RIFF, nil, nil, OTHERS)
  frames(roll)
  for _, case in ipairs({
    {
      what = "a note added",
      edit = function(bass) bass:clips()[1]:add_note({ pitch = 69, start = 2, length = 1 }) end,
    },
    { what = "a part hidden", edit = function(bass) paw.roll_clips.show_part(bass.id, false) end },
  }) do
    case.edit(paw.parts()[2])
    local lua, kernel, declined = frames(roll)
    eq(declined, nil, case.what .. ": the kernel paints it")
    for y, row in ipairs(lua.cells) do
      eq(kernel.cells[y], row, case.what .. ", line " .. y .. ":\n" .. kernel.text[y] .. "\n" .. lua.text[y])
    end
  end
end)

test("a move of the cursor in a roll draws the frame that the view draws whole", function()
  local function choose_a_move() paw.controls.select(paw.parts()[1]:clips()[1].id, 2, "only") end
  for _, case in ipairs({
    { what = "velocity", lanes = "default" },
    { what = "a controller", lanes = only(CC1) },
    { what = "a controller that has the keys", lanes = only(CC1, true), keys = { "l", "h" } },
    {
      what = "a controller with a move chosen",
      lanes = only(CC1),
      setup = choose_a_move,
      keys = { "l" },
      whole = true,
    },
    { what = "the pitch wheel", lanes = only(BEND) },
    { what = "the pressure", lanes = only({ kind = "pressure" }) },
    { what = "the program", lanes = only({ kind = "program" }) },
    { what = "a controller in pixels", lanes = only(CC1), caps = PIXELS },
    { what = "a take behind the notes", setup = show_a_ghost_take },
    { what = "a clip that plays a derived take", setup = play_a_derived_take },
    { what = "notes with articulations", notes = ARTICULATED },
    { what = "a lane that the view draws", lanes = only({ kind = "takes" }), whole = true },
    { what = "a sung clip with the lanes that it opens with", notes = SUNG, lanes = "default", setup = sing() },
    {
      what = "a sung clip whose phoneme row has the keys",
      notes = SUNG,
      setup = sing(function() return only({ kind = "phonemes" }, true) end),
      keys = { "l", "]p", "h" },
    },
    {
      what = "a sung clip whose note line has the keys",
      notes = SUNG,
      setup = sing(function() return only({ kind = "note" }, true) end),
      keys = { "l", "h" },
    },
  }) do
    local roll = roll_on(case.notes or RIFF, nil, case.lanes, nil, MOVES)
    if case.setup then case.setup(roll) end
    if case.caps then show_caps(case.caps) end
    paw.api.transport_seek(5.5)
    T.after(function() paw.api.transport_seek(0) end)
    for _, keys in ipairs(case.keys or { "j", "k", "l", "h", "w", "kk" }) do
      paw.api.ui_frame_snapshot(80, 24)
      T.keys(keys)
      local moved = paw.api.ui_move_snapshot(80, 24)
      local lua, kernel
      if moved then
        roll.kernel_paints = false
        lua = paw.api.ui_frame_snapshot(80, 24)
        roll.kernel_paints = true
        kernel = moved
      else
        lua, kernel = frames(roll)
        eq(roll.kernel_declined, nil, case.what .. ", " .. keys .. ": the kernel paints the whole frame")
      end
      for y, row in ipairs(lua.cells) do
        eq(
          kernel.cells[y],
          row,
          case.what .. ", " .. keys .. ", line " .. y .. "\n" .. kernel.text[y] .. "\n" .. lua.text[y]
        )
      end
      eq(moved ~= nil, not (case.whole or case.caps), case.what .. ", " .. keys .. ": drawn as a move")
    end
  end
end)

test("a move of the cursor of a lane of a roll draws a frame of the move and no whole frame", function()
  for _, case in ipairs({
    { what = "a controller that has the keys", lanes = only(CC1, true), keys = { "l", "h", "w", "b" } },
    { what = "the pitch wheel that has the keys", lanes = only(BEND, true), keys = { "l", "h" } },
    { what = "the notes over a controller", lanes = only(CC1), keys = { "l", "j" } },
  }) do
    roll_on(RIFF, nil, case.lanes, nil, MOVES)
    for _, keys in ipairs(case.keys) do
      local before = paw.api.ui_frames().moved
      local calls = T.input(keys)
      eq(
        { calls.render, paw.api.ui_frames().moved - before },
        { 0, 1 },
        case.what .. ", " .. keys .. ": no whole frame, one frame of the move"
      )
    end
  end
end)

test("a change of the lanes or of an option between two moves draws the frame that the view draws whole", function()
  local caps = paw.api.ui_caps()
  T.after(function() paw.api.ui_caps_set(caps) end)
  for _, case in ipairs({
    { what = "a lane shown", change = function(win) win.lanes = only(CC1) end },
    { what = "a lane hidden", lanes = only(CC1), change = function(win) win.lanes = only({ kind = "program" }) end },
    { what = "the keys to the lane", lanes = only(CC1), change = function(win) win.lanes = only(CC1, true) end },
    { what = "plain text", lanes = only(CC1), change = function() paw.opt.ascii = true end },
    {
      what = "a lane made taller",
      lanes = only(CC1),
      change = function(win) win.lanes = only({ kind = "cc", number = 1, height = 5 }) end,
    },
    {
      what = "another controller",
      lanes = only(CC1),
      change = function(win) win.lanes = only({ kind = "cc", number = 7 }) end,
    },
    { what = "pixels shown", lanes = only(CC1), change = function() paw.api.ui_caps_set(PIXELS) end },
    {
      what = "pixels hidden",
      lanes = only(CC1),
      caps = PIXELS,
      change = function() paw.api.ui_caps_set({}) end,
    },
  }) do
    local ascii = paw.opt.ascii
    local roll, win = roll_on(RIFF, nil, case.lanes, nil, MOVES)
    paw.api.ui_caps_set(case.caps or {})
    paw.api.ui_frame_snapshot(80, 24)
    T.keys("l")
    paw.api.ui_move_snapshot(80, 24)
    case.change(win)
    T.keys("l")
    local got = paw.api.ui_move_snapshot(80, 24) or paw.api.ui_frame_snapshot(80, 24)
    roll.kernel_paints = false
    local whole = paw.api.ui_frame_snapshot(80, 24)
    roll.kernel_paints = true
    paw.opt.ascii = ascii
    for y, row in ipairs(whole.cells) do
      eq(got.cells[y], row, case.what .. ", line " .. y)
    end
  end
end)

test("insert mode in a lane that has the keys draws the frame that the view draws whole", function()
  local roll = roll_on(RIFF, nil, only(CC1, true), nil, MOVES)
  paw.api.ui_frame_snapshot(80, 24)
  T.keys("i")
  local lua, kernel, declined = frames(roll)
  eq(declined, "notes being drawn", "the kernel declines it: the pencil of notes starts with the curve")
  eq(kernel, lua, "the same frame")
end)

test("the live playhead of a roll on the cursor and on a range draws the frame that the view draws whole", function()
  for _, case in ipairs({
    { what = "on the cursor", at = 4 },
    { what = "on a range", keys = "vl", at = 4 },
  }) do
    local roll = roll_on({ { pitch = 64, start = 0, length = 3 } })
    if case.keys then T.input(case.keys) end
    T.after(function() paw.api.transport_seek(0) end)
    paw.api.transport_seek(5.5)
    paw.api.ui_frame_snapshot(80, 24)
    eq(roll.kernel_declined, nil, case.what .. ": the kernel paints it")
    paw.api.transport_seek(case.at)
    local live = paw.api.ui_frame_snapshot(80, 24, true)
    eq(live ~= nil, true, case.what .. ": drawn by its live parts")
    roll.kernel_paints = false
    local whole = paw.api.ui_frame_snapshot(80, 24)
    roll.kernel_paints = true
    for y, row in ipairs(whole.cells) do
      eq(live.cells[y], row, case.what .. ", line " .. y .. ":\n" .. live.text[y] .. "\n" .. whole.text[y])
    end
  end
end)

test("a move in a roll that shows a hint draws the frame whole", function()
  roll_on({})
  paw.api.ui_frame_snapshot(80, 24)
  T.keys("j")
  eq(paw.api.ui_move_snapshot(80, 24), nil, "the hint goes with the move")
end)

test("a move in a roll under a float draws the frame whole", function()
  local hint_delay = paw.opt.hint_delay
  T.after(function() paw.opt.hint_delay = hint_delay end)
  for _, case in ipairs({
    { what = "the description of K", open = function() T.keys("K") end, key = "j" },
    {
      what = "the hint of the keys",
      open = function()
        paw.opt.hint_delay = 0
        T.keys("g")
      end,
      key = "g",
    },
  }) do
    roll_on(RIFF)
    paw.api.ui_frame_snapshot(80, 24)
    case.open()
    paw.api.ui_frame_snapshot(80, 24)
    T.keys(case.key)
    eq(paw.api.ui_move_snapshot(80, 24), nil, case.what .. " goes with the move")
  end
end)
