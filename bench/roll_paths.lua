--- The two paths of a move and of an operator in the piano roll: the key
--- that the kernel runs (`j`, `l`, `dj`), and the same key through Lua
--- (a key mapped to a function that types it, visual mode, an operator of
--- Lua). Each key is one turn through the input of the kernel, with its
--- frame. Prints one JSON line for each key: the median, the smallest and
--- the largest count of instructions in user space of the kernel thread
--- over `reps` runs, and the calls of the kernel into Lua of the last run.
--- The count of instructions does not change with the load of the
--- machine (bench/profile/counter.lua).
---   paw --clean --no-plugins -l bench/roll_paths.lua [notes] [reps]
--- A clip of `notes` notes (default 10 000), four a beat on a scale, with
--- the roll alone in a screen of 120 by 40.
local paw = require("paw")
local api = paw.api
local here = debug.getinfo(1, "S").source:sub(2):match("(.*)/")
local B = dofile(here .. "/lib.lua")
local instructions = dofile(here .. "/profile/counter.lua")

local count, reps = ...
count, reps = tonumber(count) or 10000, tonumber(reps) or 25

local part = paw.add_part({ name = "Keys" })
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
api.ui_snapshot(120, 40)

paw.keymap.set("<F5>", function() paw.keymap.normal("j") end, { mode = { "n", "x" } })
paw.keymap.set("<F6>", function() paw.keymap.normal("l") end, { mode = { "n", "x" } })
paw.keymap.operator("gs", function() end, { view = "pianoroll", desc = "Nothing" })

local middle = count / 8
local function at_middle()
  if paw.keymap.mode ~= "n" then api.input_keys({ "<Esc>" }) end
  roll:set(64, middle)
end

--- The instructions of one turn of the keys `keys` through the input of
--- the kernel, `reps` times, each after `before`; `after` undoes an edit.
local function measure(name, keys, before, after)
  local counts, calls = {}, nil
  for i = 1, reps do
    before()
    api.input_keys({})
    local from = instructions()
    calls = api.input_keys(paw.keymap.parse(keys))
    counts[i] = instructions() - from
    if after then api.input_keys(paw.keymap.parse(after)) end
  end
  table.sort(counts)
  local lua = {}
  for entry, n in pairs(calls) do
    if type(n) == "number" and n > 0 then lua[#lua + 1] = entry .. "=" .. n end
  end
  table.sort(lua)
  B.emit({
    bench = "roll_paths",
    key = name,
    notes = count,
    reps = reps,
    minstr_median = counts[math.ceil(#counts / 2)] / 1e6,
    minstr_min = counts[1] / 1e6,
    minstr_max = counts[#counts] / 1e6,
    calls = table.concat(lua, " "),
  })
end

local function in_visual()
  at_middle()
  api.input_keys({ "v" })
end

measure("j (kernel)", "j", at_middle)
measure("j mapped to a function (Lua)", "<F5>", at_middle)
measure("j in visual mode (Lua)", "j", in_visual)
measure("l (kernel)", "l", at_middle)
measure("l mapped to a function (Lua)", "<F6>", at_middle)
measure("dj (kernel)", "dj", at_middle, "u")
measure("gsj, an operator of Lua", "gsj", at_middle)
os.exit(0)
