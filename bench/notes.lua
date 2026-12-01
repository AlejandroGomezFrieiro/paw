--- The note tables of `paw.api`: what a read of the notes of one clip costs.
---   paw --clean --no-plugins -l bench/notes.lua [notes] [reps]
--- One MIDI clip of `notes` notes (default 10 000), each with an id. Then
--- `reps` reads (default 50) of each call that gives the notes as tables:
--- `clip_notes` (all notes), `clip_notes` with a range (half the notes, with
--- their places), and `clip_played`. Each call prints one JSON line with
--- `cpu_ms_median`, `cpu_ms_min` and `cpu_ms_max`: the processor time of the
--- kernel's thread for one read, with the load average.
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local count, reps = ...
count = tonumber(count) or 10000
reps = tonumber(reps) or 50

local part = api.part_add({ name = "Notes" })
local clip = api.clip_add(part, { start = 0, length = count / 4 })
local notes = {}
for i = 1, count do
  notes[i] = { start = (i - 1) / 4, length = 0.25, pitch = 36 + i % 48, velocity = 1 + i % 127 }
end
api.clip_set_notes(clip, notes)
paw.flush()

local range = { from = 0, to = count / 8, low = 0, high = 127 }
local cases = {
  { "clip_notes", function() return api.clip_notes(clip) end },
  { "clip_notes_range", function() return api.clip_notes(clip, range) end },
  { "clip_played", function() return api.clip_played(clip) end },
}

for _, case in ipairs(cases) do
  local name, read = case[1], case[2]
  read()
  local times = {}
  for i = 1, reps do
    local start = B.cpu_ms()
    read()
    times[i] = B.cpu_ms() - start
  end
  local s = B.stats(times)
  B.emit({
    bench = "notes",
    case = name,
    notes = count,
    reps = reps,
    cpu_ms_median = s.p50,
    cpu_ms_min = s.min,
    cpu_ms_max = s.max,
    load = B.load(),
  })
end
api.quit(0)
