--- The keys of the graph view on a large song, against the budgets of its
--- design: a motion 15 ms, an edit 60 ms with its undo step.
---   paw --clean --no-plugins -l bench/graph.lua [parts] [reps]
--- A song of `parts` parts (default 200): groups of eight parts, a bus
--- with a send from every fourth part, a VCA over every tenth part, and a
--- side-chain from the first part of each group into its fourth. The
--- graph view is alone in a screen of 120 by 40. Each key is one turn as
--- the user makes it: the key, the sync, the undo step and one frame.
--- Prints one JSON line for each key, with the median, the smallest and
--- the largest processor time of the kernel thread over `reps` runs.
--- The last rows are in the part graph of the middle part, with its text
--- pane.
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local count, reps = ...
count, reps = tonumber(count) or 200, tonumber(reps) or 25

local bus = paw.add_part({ name = "Verb" })
api.node_set(paw.graph.head(bus.id), { role = "bus" })
local parts, group = {}, {}
for i = 1, count do
  local part = paw.add_part({ name = "P" .. i })
  parts[i] = part
  group[#group + 1] = part
  if i % 4 == 0 then part:send(bus, -12) end
  if i % 8 == 4 then part:add_device("compressor"):set_sidechain(group[1]) end
  if #group == 8 then
    paw.groups.make(group, "G" .. math.floor(i / 8))
    group = {}
  end
end
local members = {}
for i = 10, count, 10 do
  members[#members + 1] = parts[i]
end
paw.vca.make(members, "Lift")
paw.flush()
api.undo_checkpoint()

paw.cursor.set_part(parts[math.floor(count / 2)])
paw.keymap.feed("<Space>mg")
api.ui_snapshot(120, 40)

--- One turn of `keys`: the keys, the sync, the undo step and a frame.
local function turn(keys)
  paw.keymap.feed(keys)
  paw.flush()
  api.undo_checkpoint()
  api.ui_snapshot(120, 40)
end

local view = paw.ui.views:get("graph")
local middle = paw.graph.head(parts[math.floor(count / 2)].id)

--- The processor time of the turns `keys` (a list), `reps` times, with the
--- cursor on the middle part first.
local function measure(name, keys, budget)
  local times = {}
  for i = 1, reps do
    view:go(middle)
    local t = B.cpu_ms()
    for _, k in ipairs(keys) do
      turn(k)
    end
    times[i] = B.cpu_ms() - t
  end
  table.sort(times)
  B.emit({
    bench = "graph",
    key = name,
    parts = count,
    reps = reps,
    budget_ms = budget,
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    load = B.load(),
  })
end

measure("<Space>mg twice (close and open)", { "<Space>mg", "<Space>mg" }, 120)
measure("j", { "j" }, 15)
measure("l", { "l" }, 15)
measure("+ then -", { "+", "-" }, 120)
measure("\\w, G, Enter, then u (a wire and its undo)", { "\\w", "G", "<CR>", "u" }, 240)
measure("za twice (fold and open a group)", { "za", "za" }, 120)
turn(":graph P" .. math.floor(count / 2) .. "<CR>")
measure("j in the part graph", { "j" }, 15)
measure("+ then - in the part graph", { "+", "-" }, 120)
os.exit(0)
