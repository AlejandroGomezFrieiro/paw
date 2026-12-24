-- Automation tests.
local T = ...
local test, eq, near, fails, fresh, render = T.test, T.eq, T.near, T.fails, T.fresh, T.render
local tone, scratch, channel_peaks = T.tone, T.scratch, T.channel_peaks
local paw = require("paw")
local api = paw.api

--- Left-channel peak 10 ms either side of `at` seconds, as a fraction of the
--- same window in `reference`.
local function relative(info, reference, at)
  return channel_peaks(info, at - 0.01, at + 0.01) / channel_peaks(reference, at - 0.01, at + 0.01)
end

test("lanes hold sorted points in their target's units", function()
  fresh()
  local t = paw.add_part()
  local lane = t:automate("volume")
  eq(t:automate("volume"), lane, "one lane per target")
  lane:add(8, 0)
  lane:add(0, -60)
  lane:add(8, -6)
  eq(
    paw.inspect(lane:points()),
    paw.inspect({ { 0, -60 }, { 8, -6 } }),
    "sorted, and a point at the same beat replaced"
  )
  eq(lane:value_at(4), -33, "linear between points")
  eq(lane:value_at(-1) .. "/" .. lane:value_at(20), "-60/-6", "held outside them")
  lane:set_points({ { beat = 2, value = 100 } })
  eq(lane:points()[1][2], 24, "clamped to the fader's range")
  eq(t.volume, 0, "the part's own volume is untouched")
  eq(t:value_at("volume", 0), 24, "value_at reads the lane")
  lane.enabled = false
  eq(t:value_at("volume", 0), 0, "and the part's own value when the lane is off")
  local pan = t:automate("pan")
  pan:add(0, -5)
  eq(pan:points()[1][2], -1, "pan is clamped")
  eq(#t:lanes(), 2, "two lanes")
  local synth = t:add_device("synth")
  local cutoff = synth:automate("cutoff")
  cutoff:add(0, 1e9)
  eq(cutoff:points()[1][2], 20000, "parameters are clamped to their range")
  eq(synth:lane("cutoff"), cutoff, "found again by parameter")
  eq(cutoff.target .. "/" .. cutoff.device .. "/" .. cutoff.param, "param/" .. synth.id .. "/cutoff", "fields")
  fails(function() t:automate("width") end, "width", "unknown target")
  fails(function() paw.add_part():add_device("gain"):automate("nope") end, "nope", "unknown parameter")
  pan:clear()
  eq(#pan:points(), 0, "cleared")
  pan:remove()
  eq(pan:exists(), false, "removed")
  eq(t:lane("pan"), nil, "gone from the part")
end)

test("a volume lane fades a part in, and a lane that is off or has no points does nothing", function()
  fresh()
  local t = tone("tone", 8)
  local reference = render({ tail = 0, bits = 16 })
  t:automate("volume"):set_points({ { 0, -60 }, { 8, 0 } })
  local faded = render({ tail = 0, bits = 16 })
  -- 8 beats are 4 seconds, so the level rises 15 dB a second.
  near(relative(faded, reference, 0.5), T.gain(-52.5), 0.002, "at 0.5 s")
  near(relative(faded, reference, 2), T.gain(-30), 0.005, "at 2 s")
  near(relative(faded, reference, 3), T.gain(-15), 0.02, "at 3 s")
  near(relative(faded, reference, 3.9), T.gain(-1.5), 0.04, "at 3.9 s")
  local lane = t:lane("volume")
  lane.enabled = false
  near(render({ tail = 0 }).peak, reference.peak, 0.005, "a lane that is off does nothing")
  lane.enabled = true
  lane:clear()
  near(render({ tail = 0 }).peak, reference.peak, 0.005, "a lane with no points does nothing either")
end)

test("pan automation moves the signal between channels", function()
  fresh()
  local t = tone("tone", 8)
  t:automate("pan"):set_points({ { 0, -1 }, { 8, 1 } })
  local info = render({ tail = 0, bits = 16 })
  local left, right = channel_peaks(info, 0.2, 0.3)
  eq(left > 0.05 and right < left * 0.2, true, "starts on the left")
  left, right = channel_peaks(info, 1.95, 2.05)
  near(left / right, 1, 0.05, "centred halfway")
  left, right = channel_peaks(info, 3.7, 3.8)
  eq(right > 0.05 and left < right * 0.2, true, "ends on the right")
end)

test("a device parameter lane changes the level at the right beats", function()
  fresh()
  local t = tone("tone", 8)
  local gain = t:add_device("gain")
  local reference = render({ tail = 0, bits = 16 })
  -- Two points on one beat make a step.
  local lane = gain:automate("gain")
  lane:set_points({ { 0, -12 }, { 4, -12 }, { 4, 0 }, { 5, 0 }, { 6, -60 } })
  local info = render({ tail = 0, bits = 16 })
  near(relative(info, reference, 1), T.gain(-12), 0.01, "before the step")
  near(relative(info, reference, 2.25), 1, 0.03, "after the step")
  near(relative(info, reference, 2.75), T.gain(-30), 0.01, "ramping down")
  eq(relative(info, reference, 3.5) < 0.002, true, "held at the last point")
  eq(gain.params.gain, 0, "the device's own value is untouched")
  eq(gain:value_at("gain", 5.5), -30, "value_at")
end)

test("lanes are undone, saved and loaded", function()
  fresh()
  local t = tone("tone", 8)
  local gain = t:add_device("gain")
  api.undo_checkpoint()
  local volume = t:automate("volume")
  volume:set_points({ { 0, -60 }, { 8, 0 } })
  api.undo_checkpoint()
  volume:add(4, -6)
  gain:automate("gain"):add(0, -20)
  api.undo_checkpoint()
  paw.flush()
  local seen = {}
  local id = paw.on("lane.*", function(event, name) seen[#seen + 1] = name .. ":" .. event.id end)
  T.after(function() paw.off(id) end)
  paw.undo()
  paw.flush()
  eq(#volume:points(), 2, "point undone")
  eq(gain:lane("gain"), nil, "lane undone")
  eq(seen[1], "lane.changed:" .. volume.id, "changes are reported")
  paw.undo()
  eq(volume:exists(), false, "lane gone")
  paw.redo()
  paw.redo()
  eq(#volume:points(), 3, "redone")
  volume.enabled = false
  local before = render({ tail = 0, bits = 16 })
  local path = paw.project.save(scratch .. "/lanes")
  fresh()
  paw.project.load(path)
  local loaded = paw.parts()[1]
  eq(#loaded:lanes(), 2, "lanes are back")
  eq(paw.inspect(loaded:lane("volume"):points()), paw.inspect({ { 0, -60 }, { 4, -6 }, { 8, 0 } }), "with their points")
  eq(loaded:lane("volume").enabled, false, "and whether they are on")
  eq(loaded:device("gain"):lane("gain"):value_at(0), -20, "parameter lanes too")
  near(render({ tail = 0, bits = 16 }).peak, before.peak, 0.001, "and they sound the same")
end)

test("removing a device drops its lanes", function()
  fresh()
  local t = tone("tone", 4)
  local gain = t:add_device("gain")
  gain:automate("gain"):add(0, -60)
  t:automate("volume"):add(0, -6)
  eq(render({ tail = 0 }).peak < 0.01, true, "the lane applies")
  api.undo_checkpoint()
  gain:remove()
  eq(#t:lanes(), 1, "only the device's lane went")
  eq(t:lanes()[1].target, "volume", "the part's lane stays")
  eq(render({ tail = 0 }).peak > 0.05, true, "and nothing is left of it in the engine")
  paw.undo()
  eq(#t:lanes(), 2, "undo brings both back")
  eq(render({ tail = 0 }).peak < 0.01, true, "and the lane applies again")
end)

test("automation applies the same when playback starts in the middle", function()
  fresh()
  local t = tone("tone", 8)
  local gain = t:add_device("gain")
  local function both() return render({ tail = 0, bits = 16 }), render({ start = 4, ["end"] = 8, tail = 0, bits = 16 }) end
  -- The note starts over when playback starts inside it, so each render is
  -- measured against the same render without automation.
  local full_ref, middle_ref = both()
  t:automate("volume"):set_points({ { 0, -60 }, { 8, 0 } })
  gain:automate("gain"):set_points({ { 0, 0 }, { 5, 0 }, { 5, -24 } })
  local full, middle = both()
  -- Beat 4 is 2 s into the full render and the start of the other.
  for _, at in ipairs({ 0.01, 0.25, 0.75, 1.5 }) do
    local want = T.gain(-30 + at * 15) * (at > 0.5 and T.gain(-24) or 1)
    near(relative(middle, middle_ref, at) / want, 1, 0.05, "from the middle, at beat " .. 4 + at * 2)
    near(
      relative(middle, middle_ref, at) / relative(full, full_ref, 2 + at),
      1,
      0.03,
      "the same as from the start, at beat " .. 4 + at * 2
    )
  end
end)

test("a lane point at a bar line keeps its cell where the playhead is", function()
  fresh()
  local part = paw.add_part({ name = "Keys" })
  api.lane_add(part.id, { target = "volume", points = { { 4.375, -6 }, { 13, -3 } } })
  paw.lanes.open(part.id, true)
  -- At zoom 2 the point of beat 4.375 is in the cell of the bar line of
  -- beat 4, where the playhead stands.
  paw.opt.zoom = 2
  T.keys("Wgp")
  T.eq(paw.cursor.beat, 4, "the cursor on bar 2")
  T.settle()
  T.expect_screen("point_on_bar_line", 60, 20, { rows = { 5, 6 }, styles = false })
  T.expect_screen("point_on_bar_line_shade", 60, 20, { rows = { 5, 6 }, cols = { 18, 28 } })
end)

--- A part Keys that sends to a part Bus at -12 dB.
local function keys_to_bus()
  fresh()
  local keys = paw.add_part({ name = "Keys" })
  local bus = paw.add_part({ name = "Bus" })
  api.part_set(keys.id, "sends", { { target = bus.id, level = -12 } })
  paw.cursor.set_part(keys)
  api.undo_checkpoint()
  return keys, bus
end

test("Space al offers the mute of the part and each send by the part it sends to", function()
  local keys = keys_to_bus()
  paw.keymap.feed("<leader>al")
  local state = require("paw.pick").state()
  eq(
    table.concat(state.matches, "\n"),
    "  Volume\n  Pan\n  Mute\n  Send to Bus › level\n  Send to Bus › mute",
    "what the picker offers"
  )
  paw.keymap.feed("level<CR>")
  local lane = api.lane_get(paw.cursor.lane_id())
  eq(lane.part .. " " .. lane.target .. " " .. lane.param, keys.id .. " send level", "the cursor is on the new lane")
end)

test("dd on the row of an automation lane removes the lane and keeps the part, and u brings it back", function()
  local parts = T.start({
    parts = { { name = "Horns", clips = { { start = 0, length = 4 } } }, { name = "Tuba" } },
    cursor = { part = 1, beat = 0 },
  })
  local horns = parts[1]
  local lane = horns:automate("volume")
  lane:set_points({ { 0, -12 }, { 4, 0 } })
  paw.flush()
  api.undo_checkpoint()
  T.keys("<Space>aajdd")
  eq(#horns:lanes(), 0, "the lane is gone")
  eq({ #paw.parts(), #horns:clips() }, { 2, 1 }, "the part and its clip stay")
  eq(paw.cursor.part_id(), horns.id, "the cursor is on the part")
  eq(T.message(), "deleted the lane Volume of Horns; the part and its clips stay")
  T.keys("u")
  eq(#horns:lanes()[1]:points(), 2, "one u brings the lane and its points back")
  T.keys("j2dd")
  eq(#paw.parts(), 0, "a count means whole parts, on a lane row too")
end)

test("in touch mode + on a send row of the mixer writes the send lane, and u takes the write back", function()
  local keys = keys_to_bus()
  api.engine_restart({})
  keys.automation = "touch"
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  paw.ui.instance("mixer").row = "send1"
  api.undo_checkpoint()
  paw.transport.play()
  T.until_beat(1)
  T.keys("+++")
  T.advance(1100)
  T.stop()
  paw.flush()
  local lane = api.lane_list(keys.id)[1]
  eq(lane and lane.target .. " " .. lane.param, "send level", "a lane of the level of the send")
  near(api.lane_value_at(lane.id, 1.5), -9, 0.001, "written while the send moved")
  T.keys("u")
  eq(#api.lane_list(keys.id), 0, "one undo takes the lane back")
end)

test("in touch mode a pass of + and - over a volume lane, let go between the keys, is one undo step", function()
  local keys = keys_to_bus()
  api.engine_restart({})
  keys.automation = "touch"
  api.lane_add(keys.id, { target = "volume", points = { { 0, -6 }, { 64, -6 } } })
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  paw.ui.instance("mixer").row = "volume"
  api.undo_checkpoint()
  paw.transport.play()
  T.until_beat(1)
  for _, key in ipairs({ "+", "+", "+", "-", "-", "-", "-", "-" }) do
    T.keys(key)
    T.advance(300)
    api.part_set(keys.id, { meta = { touched = key } })
    T.advance(2000)
  end
  T.stop()
  paw.flush()
  local lane = api.lane_list(keys.id)[1].id
  eq(api.lane_value_at(lane, 3) > -6, true, "the pass wrote into the volume lane: " .. api.lane_value_at(lane, 3))
  T.keys("u")
  eq(api.lane_value_at(lane, 3), -6, "one u takes back all of the pass")
end)

test("the arrange view draws a volume curve only on the part the cursor is on", function()
  fresh()
  local pad = paw.add_part({ name = "Pad" })
  local lead = paw.add_part({ name = "Lead" })
  lead:add_clip({ start = 0, length = 2, name = "tune", notes = { { pitch = 60, start = 0, length = 1 } } })
  pad:automate("volume"):set_points({ { beat = 0, value = -12 }, { beat = 8, value = 0 } })
  paw.cursor.set_part(lead)
  paw.ui.focus("arrange")
  local braille = "[\240][\159][\172-\175]"
  eq(T.screen(160, 48):find(braille) == nil, true, "no curve on a part the cursor is not on")
  paw.cursor.set_part(pad)
  eq(T.screen(160, 48):find(braille) ~= nil, true, "the curve of the part the cursor is on")
end)

--- The keys of a pass: play, three `+`, five `-`, stop.
local PLAY, MOVES = "<Space><Space>", "+++-----"

test(
  "a touch, latch or write pass of + and - from the keys writes a volume lane in one undo step, the stop with it",
  function()
    local each_key = { PLAY }
    for _, key in ipairs(paw.keymap.parse(MOVES)) do
      each_key[#each_key + 1] = key
    end
    each_key[#each_key + 1] = PLAY
    for _, case in ipairs({
      { what = "one key a second", turns = each_key, gap = 1000 },
      { what = "one key every 1.9 s, in one ride", turns = each_key, gap = 1900 },
      { what = "a fast pass, the stop in the touch of the last key", turns = each_key, gap = 50 },
      { what = "the moves typed while paw was busy, then the stop", turns = { PLAY, MOVES, PLAY }, gap = 50 },
      { what = "the last move in the turn of the stop", turns = { PLAY, "+++----", "-" .. PLAY }, gap = 50 },
      { what = "the whole pass typed while paw was busy", turns = { PLAY .. MOVES .. PLAY }, gap = 0 },
      { what = "latch, the whole pass typed while busy", mode = "latch", turns = { PLAY .. MOVES .. PLAY }, gap = 0 },
      { what = "write, the whole pass typed while busy", mode = "write", turns = { PLAY .. MOVES .. PLAY }, gap = 0 },
    }) do
      fresh()
      local lead = paw.add_part({ name = "Lead" })
      api.part_set(lead.id, { volume = -10 })
      api.engine_restart({})
      paw.cursor.set_part(lead)
      paw.ui.focus("arrange")
      T.input(":automation " .. (case.mode or "touch") .. "<CR>")
      T.input("<Space>mm")
      api.undo_checkpoint()
      local before = api.undo_current()
      for _, keys in ipairs(case.turns) do
        T.input(keys, { one_turn = true })
        T.advance(case.gap)
      end
      paw.flush()
      local lane = api.lane_list(lead.id)[1]
      eq(lane and lane.target, "volume", case.what .. ": the pass wrote a volume lane")
      eq(api.part_get(lead.id).volume, -10, case.what .. ": the fader has its value from before the pass")
      local said = T.last_message():gsub("[%d.]+ to [%d.]+, %d+ points?$", "A to B, N points")
      eq(
        said,
        (case.mode or "touch") .. " pass on Lead: volume, A to B, N points",
        case.what .. ": the message of the pass"
      )
      T.input("u")
      eq(api.undo_current(), before, case.what .. ": one u takes back the whole pass")
      eq(#api.lane_list(lead.id), 0, case.what .. ": and its lane")
    end
  end
)

test("in read mode a move of a fader or a pan under a lane says that the lane sets it", function()
  T.start()
  local pad = paw.add_part({ name = "Pad" })
  pad:automate("volume"):set_points({ { 0, -6 }, { 4, 0 } })
  pad:automate("pan"):set_points({ { 0, -0.5 } })
  paw.flush()
  local function note(value) return ", but its lane sets the " .. value .. ": :automation off" end
  for _, row in ipairs({
    { "arrange", ":volume -3<CR>", "Pad volume -3.0 dB" .. note("level") },
    { "arrange", ":pan 0.2<CR>", "Pad pan R20" .. note("pan") },
    { "arrange", ":part.volume -4<CR>", "Pad volume -4.0 dB" .. note("level") },
    { "arrange", "V+", "Pad volume -3.0 dB" .. note("level") },
    { "mixer", "+", "Pad volume -2.0 dB" .. note("level") },
  }) do
    paw.ui.focus(row[1])
    paw.cursor.set_part(pad.id)
    T.keys("<Esc>" .. row[2])
    eq(paw.ui.message.text, row[3], row[1] .. " " .. row[2])
  end
  paw.ui.focus("arrange")
  T.keys("<Esc>:automation touch<CR>:volume -3<CR>")
  eq(paw.ui.message.text, "Pad volume -3.0 dB", "in touch mode the move writes the lane")
end)

test("the command of the lane note, typed as written, turns off the lanes of the parts that it names", function()
  T.start()
  local parts = {}
  for _, name in ipairs({ "Strings", "Lead Vocal", "Choir", "Other" }) do
    parts[#parts + 1] = paw.add_part({ name = name })
  end
  for i = 1, 3 do
    parts[i]:automate("volume"):set_points({ { 0, -6 } })
  end
  paw.flush()
  paw.ui.focus("arrange")
  local function modes()
    local out = {}
    for i, part in ipairs(parts) do
      out[i] = paw.part(part.id).automation
    end
    return out
  end
  for _, row in ipairs({
    { ":t/Strings/ volume -3", ":t1 automation off", { "off", "read", "read", "read" } },
    { ":t2,t3 volume -3", ":t2,t3 automation off", { "read", "off", "off", "read" } },
  }) do
    paw.cursor.set_part(parts[4].id)
    T.keys("<Esc>" .. row[1] .. "<CR>")
    local said = paw.ui.message.text
    local command = said:match(": (:t.*)$")
    eq(command, row[2], said)
    local status = T.screen(80, 8):match("([^\n]*)\n?$")
    eq(status:find(command, 1, true) ~= nil, true, "80 columns show the command: " .. status)
    T.keys(command .. "<CR>")
    eq(modes(), row[3], command)
    T.keys("<Esc>:t* automation read<CR>")
  end
  T.keys("<Esc>:t/r/ volume -3<CR>")
  eq(paw.ui.message.text:find("automation off", 1, true), nil, "no range names Strings and Choir alone")
end)

test("automation takes the parts of a range or a selection, and refuses a time that is typed", function()
  T.start()
  local parts = {}
  for _, name in ipairs({ "Pad", "Keys" }) do
    parts[#parts + 1] = paw.add_part({ name = name })
  end
  paw.flush()
  paw.ui.focus("arrange")
  local refused = "`automation` takes parts: `:t2,t4 automation`"
  local changed = "2 parts: automation off (the lanes are kept but do not play)"
  for _, row in ipairs({
    { ":%automation latch<CR>", refused, { "read", "read" } },
    { ":1,2automation off<CR>", refused, { "read", "read" } },
    { ":99automation off<CR>", refused, { "read", "read" } },
    { ":t1 1,2automation touch<CR>", refused, { "read", "read" } },
    { ":t1,t2automation off<CR>", changed, { "off", "off" } },
    { "Vj:automation off<CR>", changed, { "off", "off" } },
  }) do
    for _, part in ipairs(parts) do
      paw.part(part.id).automation = "read"
    end
    paw.cursor.set_part(parts[1].id)
    T.keys("<Esc>" .. row[1])
    eq(paw.ui.message.text, row[2], row[1])
    eq({ paw.part(parts[1].id).automation, paw.part(parts[2].id).automation }, row[3], row[1])
  end
end)
