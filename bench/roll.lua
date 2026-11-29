--- The keys of the piano roll on a large clip, against the budgets of its
--- design: a motion 15 ms, an edit of one note 30 ms with its undo step,
--- an operator over 1 000 notes 60 ms, and `:%quantize` over the clip
--- 60 ms. A pair of edits (`+` then `-`, `x` then `u`) keeps the clip the
--- same for the next run: its budget is
--- twice that of one edit.
---   paw --clean --no-plugins -l bench/roll.lua [notes] [reps]
--- A clip of `notes` notes (default 10 000), four a beat on a scale, with
--- the roll alone in a screen of 120 by 40. Each key is one turn as the
--- user makes it: the key, the sync, the undo step and one frame. Prints
--- one JSON line for each key, with the median, the smallest and the
--- largest processor time of the kernel thread over `reps` runs.
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local count, reps = ...
count, reps = tonumber(count) or 10000, tonumber(reps) or 25

local part = paw.add_part({ name = "Keys" })
part:add_device("synth")
local notes, scale = {}, { 0, 2, 4, 5, 7, 9, 11, 12 }
for i = 1, count do
  notes[i] = { pitch = 60 + scale[(i - 1) % #scale + 1], start = (i - 1) / 4, length = 0.25, velocity = 90 }
end
local clip = part:add_clip({ name = "long", start = 0, length = count / 4, notes = notes })
paw.flush()
api.undo_checkpoint()

local roll = paw.ui.views:get("pianoroll")
roll:edit(clip)
paw.ui.focus("pianoroll")
paw.keymap.feed("<C-w>o")
roll:set(60, 0)
api.ui_snapshot(120, 40)

--- One turn of `keys`: the keys, the sync, the undo step and a frame.
local function turn(keys)
  paw.keymap.feed(keys)
  paw.flush()
  api.undo_checkpoint()
  api.ui_snapshot(120, 40)
end

--- The processor time of the turns `keys` (a list), `reps` times, after
--- `before` each time.
local function measure(name, keys, budget, before)
  local times = {}
  for i = 1, reps do
    if before then before() end
    local t = B.cpu_ms()
    for _, k in ipairs(keys) do
      turn(k)
    end
    times[i] = B.cpu_ms() - t
  end
  table.sort(times)
  B.emit({
    bench = "roll",
    key = name,
    notes = count,
    reps = reps,
    budget_ms = budget,
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    load = B.load(),
  })
end

local middle = count / 8
local function at_middle() roll:set(60, middle) end

measure("j", { "j" }, 15, at_middle)
measure("l", { "l" }, 15, at_middle)
measure("w", { "w" }, 15, at_middle)
measure("999l", { "999l" }, 15, at_middle)
measure("+ then -", { "+", "-" }, 60, at_middle)
measure("x then u", { "x", "u" }, 60, at_middle)
measure("v62W> (about 1 000 notes)", { "v62W>" }, 60, at_middle)
measure(":%quantize 1/32 (every note, on the grid already)", { ":%quantize 1/32<CR>" }, 60, at_middle)
os.exit(0)
