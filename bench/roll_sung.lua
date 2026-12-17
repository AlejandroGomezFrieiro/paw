--- A move of the cursor in a sung clip of the piano roll: a clip whose
--- part has a kind with a singer, with a lyric on each note, and the lanes
--- that a sung clip shows (the phoneme row, the velocity, the note line and
--- the lane of a parameter of the singer). Each key is one turn through
--- the input of the kernel, with its frame. Prints one JSON line for each
--- key: the median, the smallest and the largest count of instructions in
--- user space of the kernel thread over `reps` runs (without the whole
--- frame that `paw.api.input_keys` draws before the keys), and the calls of the
--- kernel into Lua of the last run (`render` is a whole frame, `moved` a
--- frame of the move alone).
---   paw --clean --no-plugins -l bench/roll_sung.lua [notes] [reps]
--- A clip of `notes` notes (default 2 000), two a beat on a scale, with
--- the roll alone in a screen of 120 by 40.
local paw = require("paw")
local api = paw.api
local here = debug.getinfo(1, "S").source:sub(2):match("(.*)/")
local B = dofile(here .. "/lib.lua")
local instructions = dofile(here .. "/profile/counter.lua")

local count, reps = ...
count, reps = tonumber(count) or 2000, tonumber(reps) or 25

local TPQ = paw.timegrid.TPQ
local SYLLABLES = { "twin-", "kle", "lit-", "tle", "star", "how", "I", "won-", "der" }

--- The phonemes of a lyric: its letters, the consonants before the first
--- vowel a 32nd note early.
local function phonemes_of(note)
  local out, vowel = {}, false
  for ch in (note.lyric or ""):lower():gmatch("%a") do
    vowel = vowel or ch:match("[aeiou]") ~= nil
    out[#out + 1] = { phoneme = ch, tick = vowel and 0 or -TPQ / 8 }
  end
  return out, false
end

paw.kinds.define("part", "bench_voice", {
  title = "Voice",
  singer = {
    meta = "bench_voice",
    switch = "vb",
    voices = 1,
    controls = {
      { key = "vb", kind = "record", fields = { depth = "c" }, toggle = "on" },
      { key = "po", kind = "choice", choices = function() return { "en", "es" } end },
      { key = "cut", kind = "param", param = "cutoff" },
      { key = "ph", kind = "phonemes", of = phonemes_of },
    },
    name = function() return "Alto" end,
    phrases = function() return {} end,
    sing_again = function() return true end,
    audition = function() end,
    choose = function() end,
    pitch_line = function(_, from, to) return { { from, 64.2 }, { to, 64.2 } } end,
  },
})

local part = paw.part_kinds.add("bench_voice", { name = "Voice" })
part:add_device("synth")
local notes, scale = {}, { 0, 2, 4, 5, 7, 9, 11, 12 }
for i = 1, count do
  notes[i] = {
    pitch = 60 + scale[(i - 1) % #scale + 1],
    start = (i - 1) / 2,
    length = 0.5,
    velocity = 90,
    lyric = SYLLABLES[(i - 1) % #SYLLABLES + 1],
  }
end
local clip = part:add_clip({ name = "sung", start = 0, length = count / 2, notes = notes })
paw.flush()
api.undo_checkpoint()

local roll = paw.ui.views:get("pianoroll")
roll:edit(clip)
paw.ui.focus("pianoroll")
paw.keymap.feed("<C-w>o")
api.ui_snapshot(120, 40)

local middle = count / 4
local function at_middle()
  if paw.keymap.mode ~= "n" then api.input_keys({ "<Esc>" }) end
  roll:set(64, middle)
end

--- The count of instructions when the whole frame that `input_keys`
--- draws first, and does not count in its calls, ended.
local first_frame_end
do
  local render = paw._kernel.render
  paw._kernel.render = function(...)
    render(...)
    first_frame_end = first_frame_end or instructions()
  end
end

--- The instructions of one turn of the keys `keys` through the input of
--- the kernel, `reps` times, each after `before`: from the end of the
--- whole frame that `input_keys` draws first to the end of its call.
local function measure(name, keys, before)
  local counts, calls = {}, nil
  for i = 1, reps do
    before()
    api.input_keys({})
    first_frame_end = nil
    calls = api.input_keys(paw.keymap.parse(keys))
    counts[i] = instructions() - first_frame_end
  end
  table.sort(counts)
  local lua = {}
  for entry, n in pairs(calls) do
    if type(n) == "number" and n > 0 then lua[#lua + 1] = entry .. "=" .. n end
  end
  table.sort(lua)
  B.emit({
    bench = "roll_sung",
    key = name,
    notes = count,
    reps = reps,
    minstr_median = counts[math.ceil(#counts / 2)] / 1e6,
    minstr_min = counts[1] / 1e6,
    minstr_max = counts[#counts] / 1e6,
    calls = table.concat(lua, " "),
  })
end

local function lanes_shown()
  local list = {}
  for _, lane in ipairs(roll:lanes(roll:clip()).list) do
    list[#list + 1] = lane.param or lane.kind
  end
  return table.concat(list, " ")
end

B.emit({ bench = "roll_sung", lanes = lanes_shown(), declined = roll.kernel_declined or "" })
measure("j (kernel)", "j", at_middle)
measure("l (kernel)", "l", at_middle)
measure("w (kernel)", "w", at_middle)
measure("l, the phoneme row has the keys", "l", function()
  at_middle()
  api.input_keys(paw.keymap.parse("]p"))
end)
measure("l, the parameter lane has the keys", "l", function()
  at_middle()
  api.input_keys(paw.keymap.parse("<C-w>j<C-w>j<C-w>j<C-w>j"))
end)
os.exit(0)
