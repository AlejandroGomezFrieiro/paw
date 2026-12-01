--- The keys of a set that run a query, on a large project: `g/` on a set
--- of clips and on a set of notes, and `s` on a range. Each key reads only
--- the clips of the set, so its time does not grow with the project.
---   paw --clean --no-plugins -l bench/selection.lua [clips] [reps]
--- `clips` clips (default 500) of 20 notes each, ten clips to a part, with
--- the arrange view in a screen of 120 by 40. Each turn is the key with its
--- prompt, as the user types it, and one frame. Prints one JSON line for
--- each key: the median, the smallest and the largest processor time of
--- the kernel thread over `reps` runs, and `clips_read`, the clips that the
--- query of one run reads (a count that does not change with the load of
--- the machine). The line `whole project` is a query of every note, for
--- comparison.
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local count, reps = ...
count, reps = tonumber(count) or 500, tonumber(reps) or 25

local PER_PART, NOTES = 10, 20
local parts = {}
for p = 1, math.ceil(count / PER_PART) do
  local part = paw.add_part({ name = "P" .. p })
  parts[p] = part
  for c = 1, math.min(PER_PART, count - (p - 1) * PER_PART) do
    local notes = {}
    for i = 1, NOTES do
      notes[i] = { pitch = 48 + (i * 7 + c) % 36, start = (i - 1) / 5, length = 0.2, velocity = 40 + (i * 13) % 80 }
    end
    part:add_clip({ name = "c" .. c, start = (c - 1) * 4, length = 4, notes = notes })
  end
end
paw.flush()
api.undo_checkpoint()
paw.ui.focus("arrange")
paw.keymap.feed("<C-w>o")
api.ui_snapshot(120, 40)

local query = paw.query
local run, clips_read = query.run, 0
query.run = function(q, opts)
  clips_read = 0
  for _ in pairs(opts and opts.clips or {}) do
    clips_read = clips_read + 1
  end
  return run(q, opts)
end

--- One turn of `keys` and a frame.
local function turn(keys)
  paw.keymap.feed(keys)
  paw.flush()
  api.ui_snapshot(120, 40)
end

--- The processor time of the turn `keys`, `reps` times, after `before`
--- each time.
local function measure(name, keys, before)
  local times = {}
  for i = 1, reps do
    before()
    local t = B.cpu_ms()
    turn(keys)
    times[i] = B.cpu_ms() - t
  end
  table.sort(times)
  B.emit({
    bench = "selection",
    key = name,
    clips = count,
    notes = count * NOTES,
    reps = reps,
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    clips_read = clips_read,
    load = B.load(),
  })
end

local middle = parts[math.ceil(#parts / 2)]

--- A set of the first three clips of the middle part, in the arrange view.
local function three_clips()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  local refs = {}
  for i, c in ipairs(api.clip_list(middle.id)) do
    if i <= 3 then refs[#refs + 1] = { kind = "clip", id = c.id, owner = middle.id } end
  end
  paw.frontend.choose("clip", refs)
  api.ui_snapshot(120, 40)
end

--- A range of the first four bars of the middle part.
local function a_range()
  paw.keymap.feed("<Esc><Esc>")
  paw.ui.focus("arrange")
  paw.cursor.set_part(middle)
  paw.keymap.feed("0v15l")
  api.ui_snapshot(120, 40)
end

--- A set of the 20 notes of the first clip of the middle part, in the
--- piano roll.
local function twenty_notes()
  paw.keymap.feed("<Esc><Esc>")
  local clip = api.clip_list(middle.id)[1]
  paw.editor.open(paw.clip(clip.id))
  local refs = {}
  for _, n in ipairs(api.clip_notes(clip.id)) do
    refs[#refs + 1] = { kind = "note", id = n.id, owner = clip.id }
  end
  paw.frontend.choose("note", refs)
  api.ui_snapshot(120, 40)
end

measure("g/ on 3 clips", "g/name=c2<CR>", three_clips)
measure("s on a range of 4 bars", "svel>=60<CR>", a_range)
measure("g/ on 20 notes", "g/vel>=60<CR>", twenty_notes)

local times = {}
for i = 1, reps do
  local t = B.cpu_ms()
  run("note[vel>=60]")
  times[i] = B.cpu_ms() - t
end
table.sort(times)
B.emit({
  bench = "selection",
  key = "whole project: note[vel>=60]",
  clips = count,
  notes = count * NOTES,
  reps = reps,
  cpu_ms_median = times[math.ceil(#times / 2)],
  cpu_ms_min = times[1],
  cpu_ms_max = times[#times],
  clips_read = count,
  load = B.load(),
})
query.run = run
paw.keymap.feed("<Esc><Esc>")
