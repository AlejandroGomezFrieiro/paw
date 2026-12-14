--- The keys of a set of notes on a clip of many notes: `g/` on the set of
--- all notes, and `g/` on a set of one eighth of them.
---   paw --clean --no-plugins -l bench/note_set.lua [notes] [reps]
--- One clip of `notes` notes (default 10 000) in the piano roll, in a
--- screen of 120 by 40. Each turn is the key with its prompt, as the user
--- types it, and one frame. Prints one JSON line for each set: the median,
--- the smallest and the largest processor time of the kernel thread over
--- `reps` runs (default 25), `set_notes`, the notes of the set, and
--- `notes_read`, the notes that the query of one run reads (two counts that
--- do not change with the load of the machine).
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local count, reps = ...
count, reps = tonumber(count) or 10000, tonumber(reps) or 25

local notes = {}
for i = 1, count do
  notes[i] = {
    pitch = 36 + (i * 7) % 48,
    start = (i - 1) / 2,
    length = 0.25,
    velocity = 40 + (i * 13) % 80,
  }
end
local part = paw.add_part({ name = "Notes" })
local clip = part:add_clip({ name = "long", start = 0, length = math.ceil(count / 2), notes = notes })
paw.flush()
api.undo_checkpoint()
paw.ui.focus("arrange")
paw.cursor.set_part(part)
paw.editor.open(paw.clip(clip.id))
paw.keymap.feed("<C-w>o")
api.ui_snapshot(120, 40)

local query = paw.query
local run, notes_read = query.run, 0
query.run = function(q, opts)
  local result = run(q, opts)
  notes_read = type(result) == "table" and #result or 0
  return result
end

local all = api.clip_notes(clip.id)

--- A set of the notes `from` to `to` of the clip, in the piano roll.
local function choose(from, to)
  paw.keymap.feed("<Esc><Esc>")
  local refs = {}
  for i = from, to do
    refs[#refs + 1] = { kind = "note", id = all[i].id, owner = clip.id }
  end
  paw.frontend.choose("note", refs)
  api.ui_snapshot(120, 40)
  return #refs
end

local function measure(name, from, to)
  local times, size = {}, 0
  for i = 1, reps do
    size = choose(from, to)
    local t = B.cpu_ms()
    paw.keymap.feed("g/vel>=60<CR>")
    paw.flush()
    api.ui_snapshot(120, 40)
    times[i] = B.cpu_ms() - t
  end
  table.sort(times)
  B.emit({
    bench = "note_set",
    key = name,
    notes = count,
    set_notes = size,
    reps = reps,
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    notes_read = notes_read,
    load = B.load(),
  })
end

measure("g/ on the set of all notes", 1, #all)
measure("g/ on a set of one eighth of the notes", 1, math.max(1, #all // 8))
query.run = run
paw.keymap.feed("<Esc><Esc>")
