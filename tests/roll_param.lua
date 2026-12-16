local T = ...
local test, eq = T.test, T.eq
local roll = paw.ui.views:get("pianoroll")

--- The part Keys with a synth and the clip riff, and the roll open on its
--- first note at beat 2, the keys on the notes. `before(part, synth)` runs
--- before the roll opens. The riff has the moves `controls`.
local function keys_part(before, controls)
  T.start()
  paw.opt.note_grid, paw.opt.note_zoom = "1/4", 4
  local part = paw.add_part({ name = "Keys" })
  local synth = part:add_device("synth")
  part:add_clip({
    name = "riff",
    start = 0,
    length = 8,
    controls = controls,
    notes = {
      { pitch = 60, start = 2, length = 1, velocity = 90 },
      { pitch = 64, start = 4, length = 1, velocity = 90 },
    },
  })
  if before then before(part, synth) end
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  paw.flush()
  paw.api.undo_checkpoint()
  T.keys("<CR>")
  roll:set(60, 2)
  T.settle()
  return part, synth
end

--- The lanes of the roll's window: kind, and the parameter of a lane of a
--- parameter; `>` before the lane that has the keys.
local function lanes_text()
  local state = roll:lanes(roll:clip())
  local out = {}
  for i, lane in ipairs(state.list) do
    out[i] = (state.focus == i and ">" or "") .. (lane.param or lane.kind .. (lane.number or ""))
  end
  return table.concat(out, " ")
end

--- The points of the lane of the synth's `key`, as "beat:value" in the
--- parameter's own text.
local function points(synth, key)
  local t = paw.curves.target(paw.address.param(synth.id, key))
  local out = {}
  for _, q in ipairs(t.points()) do
    out[#out + 1] = string.format("%g:%s", q.beat, t.format(q.value))
  end
  return table.concat(out, " ")
end

test("param lane: \\l shows a parameter of a device of the part, whose curve the curve keys edit", function()
  local part, synth = keys_part()
  T.keys("\\lsynth › cutoff<CR>")
  eq(lanes_text(), "velocity >cutoff", "the lane of the parameter, with the keys")
  eq(paw.ui.message.text, "lane added: Synth › cutoff", "it says so")
  eq(#paw.api.lane_list(part.id), 0, "no lane of the part moves it yet")
  T.keys("A")
  eq(points(synth, "cutoff"), "2:4 kHz", "A adds a point at the cursor, at the value of the device")
  eq(paw.ui.message.text, "Synth › cutoff: 4 kHz at 1.3.00", "and says so")
  T.keys("10+")
  eq(points(synth, "cutoff"), "2:7.98 kHz", "10+ raises the point ten steps")
  T.keys("u")
  eq(points(synth, "cutoff"), "2:4 kHz", "u takes back the raise, one step")
  T.keys("u")
  eq(points(synth, "cutoff"), "", "and then the point")
  eq(lanes_text(), "velocity >cutoff", "the lane stays: the set of lanes is no undo step")
end)

test("param lane: ]e and [e show the next and the previous curve of the lane's kind", function()
  keys_part()
  T.keys("\\lsynth › cutoff<CR>")
  local function shown() return lanes_text():match(">(%S+)") end
  local first = shown()
  T.keys("]e")
  local second = shown()
  eq(second ~= first, true, "]e shows another parameter: " .. second)
  eq(paw.ui.message.text:match("^lane Synth › ") ~= nil, true, "and says so: " .. paw.ui.message.text)
  T.keys("[e")
  eq(shown(), first, "[e shows the parameter before")
  T.keys("2]e[e")
  eq(shown(), second, "with a count")
  eq(select(2, lanes_text():gsub(" ", "")), 1, "the lane shows the curve in its place: no lane is added")
  T.keys("k")
  T.keys("]e")
  eq(lanes_text():match(">(%S+)"), "velocity", "the velocity lane has no other curve")
  eq(paw.ui.message.text, "no other curve of this kind: `\\l` lists the lanes", "and says so")
end)

test("param lane: a clip shows first the lanes of the parameters that a lane of its part moves", function()
  keys_part(function(_, synth) synth:automate("cutoff") end)
  eq(lanes_text(), "velocity cutoff", "the lane of the cutoff")
end)

test("param lane: a MIDI part keeps its lanes of velocity and controllers first, then the parameters", function()
  keys_part(function(_, synth) synth:automate("cutoff") end, { { start = 1, type = "cc", number = 1, value = 0.5 } })
  eq(lanes_text(), "velocity cc1 cutoff", "velocity, the controller, then the parameter")
end)

test("param lane: a project saved and opened again shows the lane of the parameter", function()
  keys_part()
  T.keys("\\lsynth › cutoff<CR>")
  local path = T.scratch .. "/param-lane"
  T.keys(":w " .. path .. "<CR>")
  T.keys(":e " .. path .. "<CR>")
  T.settle()
  local win = paw.vzoom.window("pianoroll")
  local lane = win.lanes.list[#win.lanes.list]
  eq(paw.editor.lanes.label(lane), "Synth › cutoff", "the lane names the parameter of the synth")
end)

test("param lane: the lane of a device that is gone says so", function()
  local _, synth = keys_part()
  T.keys("\\lsynth › cutoff<CR>")
  paw.api.device_remove(synth.id)
  paw.flush()
  T.screen(120, 40)
  eq(lanes_text(), "velocity >cutoff", "the lane stays")
  T.keys("K")
  eq(
    T.hover_text(),
    "A parameter that is gone (cutoff)\n  the device or the parameter is gone: `\\l` chooses another lane",
    "K says why"
  )
end)

test("param lane: a frame or a move of the cursor reads no device again", function()
  local _, synth = keys_part()
  local list = {}
  for i, key in ipairs({ "cutoff", "resonance", "attack", "decay" }) do
    list[i] = { kind = "param", number = synth.id, param = key }
  end
  paw.vzoom.window("pianoroll").lanes = { list = list, focus = 0, custom = true }
  local reads, device_get = 0, paw.api.device_get
  T.after(function() paw.api.device_get = device_get end)
  paw.api.device_get = function(id)
    reads = reads + 1
    return device_get(id)
  end
  T.screen(120, 40)
  eq(#roll.geometry.lanes, 4, "the window shows the four lanes")
  local first = reads
  eq(first > 0, true, "the first frame reads the device")
  T.keys("l")
  T.screen(120, 40)
  T.keys("h")
  T.screen(120, 40)
  eq(reads, first, "the next frames read it no more")
end)
