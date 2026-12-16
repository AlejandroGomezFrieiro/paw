local T = ...
local test, eq, keys, layout = T.test, T.eq, T.keys, T.layout
local paw = require("paw")
local api = paw.api

--- Two parts in 4/4: A holds a clip at bar 1 and one at bar 4 and a volume
--- lane, B a clip at bar 4. The cursor is on A at bar 2.
local function song(mode)
  local parts = T.start({
    opts = { ripple = mode, grid = 1 },
    parts = {
      { name = "A", clips = { { name = "a", start = 0, length = 4 }, { name = "b", start = 12, length = 4 } } },
      { name = "B", clips = { { name = "c", start = 12, length = 4 } } },
    },
    cursor = { part = 1, beat = 4 },
  })
  local lane =
    api.lane_add(parts[1].id, { target = "volume", points = { { 2, -3 }, { 6, -9 }, { 14, 0 }, { 20, -12 } } })
  paw.flush()
  api.undo_checkpoint()
  return parts[1], parts[2], lane
end

local function points(lane)
  local out = {}
  for _, p in ipairs(api.lane_points(lane)) do
    out[#out + 1] = string.format("%g:%g", p[1], p[2])
  end
  return table.concat(out, " ")
end

--- The marks, the regions and the tempo and signature changes after beat 0.
local function timeline()
  local out = {}
  for _, m in ipairs(paw.marks.list()) do
    out[#out + 1] = string.format("mark %s@%g", m.name, m.beat)
  end
  for _, r in ipairs(paw.regions.list()) do
    out[#out + 1] = string.format("region %s@%g+%g", r.name, r.beat, r.length)
  end
  for _, p in ipairs(api.tempo_points().tempos) do
    if p.beat > 0 then out[#out + 1] = string.format("tempo %g@%g", p.bpm, p.beat) end
  end
  for _, p in ipairs(api.tempo_points().signatures) do
    if p.beat > 0 then out[#out + 1] = string.format("sig %d/%d@%g", p.num, p.den, p.beat) end
  end
  return table.concat(out, " ")
end

test("with ripple on the parts, d2ib moves the automation after it, and u puts all back", function()
  local a, b, lane = song("parts")
  keys("d2ib")
  eq(layout(a) .. " | " .. layout(b), "a@0+4 b@4+4 | c@12+4", "the clips of the part move, and the other part stays")
  eq(
    points(lane),
    "2:-3 4:-9 6:0 12:-12",
    "the points after the cut move back two bars, and the last in it goes to its start"
  )
  keys("u")
  eq(layout(a) .. " | " .. points(lane), "a@0+4 b@12+4 | 2:-3 6:-9 14:0 20:-12", "one undo step")
end)

test("with ripple on the parts, d2ib moves the points of a send level lane and of a mute lane", function()
  local a, b = song("parts")
  api.part_set(a.id, "sends", { { target = b.id, level = -6 } })
  local node
  for _, n in ipairs(api.part_get(a.id).graph.nodes) do
    if n.level then node = n.id end
  end
  local send = api.lane_add(a.id, { target = "send", node = node, points = { { 14, -20 } } })
  local mute = api.lane_add(a.id, { target = "mute", points = { { 2, 1 }, { 14, 0 } } })
  api.undo_checkpoint()
  keys("d2ib")
  eq(points(send) .. " | " .. points(mute), "6:-20 | 2:1 6:0", "the points after the cut move back two bars")
  keys("u")
  eq(points(send) .. " | " .. points(mute), "14:-20 | 2:1 14:0", "one undo step")
end)

test(
  "with ripple on all, a delete of time on one part moves every part, the marks, the regions and the tempo",
  function()
    local a, b = song("all")
    paw.marks.add(14, { name = "drop" })
    paw.regions.add(12, 4, "Chorus")
    api.tempo_set(16, 90)
    api.signature_set(12, 3, 4)
    paw.flush()
    api.undo_checkpoint()
    local before = timeline()
    keys("d2ib")
    eq(layout(a) .. " | " .. layout(b), "a@0+4 b@4+4 | c@4+4", "every part closes the gap")
    eq(timeline(), "mark drop@6 region Chorus@4+4 tempo 90@8 sig 3/4@4", "the timeline moves with them")
    keys("u")
    eq(layout(b) .. " " .. timeline(), "c@12+4 " .. before, "one undo step")
  end
)

test(":2,3d! ripples the automation of the parts as the operator does", function()
  local a, _, lane = song("off")
  keys(":2,3d!<CR>")
  eq(layout(a) .. " | " .. points(lane), "a@0+4 b@4+4 | 2:-3 4:-9 6:0 12:-12", "the clips and the points close the gap")
end)

test("a listener of edit.ripple gets the cut and the shift of each part and of the timeline", function()
  local a, b = song("all")
  local heard = {}
  local handle = paw.on(
    "edit.ripple",
    function(e)
      heard[#heard + 1] = string.format(
        "%s %g %g",
        e.part == a.id and "A" or e.part == b.id and "B" or e.part and "master" or "song",
        e.from,
        e.by
      )
    end
  )
  T.after(function() paw.off(handle) end)
  keys("d2ib")
  paw.flush()
  eq(
    table.concat(heard, ", "),
    "A 12 -8, B 12 -8, master 12 -8, song 12 -8",
    "one event for each part and one for the song"
  )
end)

test("\\r goes through the ripple modes off, parts and all, and the status line shows the mode", function()
  song("off")
  local function status()
    local lines = {}
    for line in T.screen(120, 40):gmatch("[^\n]+") do
      lines[#lines + 1] = line
    end
    return lines[#lines - 1]:match("ripple all") or lines[#lines - 1]:match("ripple") or "none"
  end
  local seen = {}
  for _ = 1, 3 do
    keys("\\r")
    seen[#seen + 1] = paw.opt.ripple .. " " .. status()
  end
  eq(table.concat(seen, ", "), "parts ripple, all ripple all, off none", "each press goes to the next mode")
  local broken = {}
  for _, line in ipairs(paw.keyrule.broken()) do
    if line:find("ripple", 1, true) then broken[#broken + 1] = line end
  end
  eq(broken, {}, "the key obeys the key rule")
end)
