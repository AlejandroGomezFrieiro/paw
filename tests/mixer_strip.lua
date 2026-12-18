-- Tests of the mixer's strips (paw/views/mixer_strip.tl): where a part plays
-- into, four devices, the clip light and the peak a click clears, in the
-- terminal's cells and in a window's scene; and a mixer that plays sends
-- the window its meters as live values, never as a new scene.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, fresh = T.test, T.eq, T.fresh
local api = paw.api

local W, H = 120, 90
local mixer = paw.ui.views:get("mixer")

local function m(kind, x, y) paw.ui.mouse({ kind = kind, x = x, y = y, button = "left", mods = "" }) end
local function click(x, y)
  m("down", x, y)
  m("up", x, y)
  paw.mouse.forget()
end

-- The mixer's size in the layout before these tests, put back by the last.
local size

--- The mixer shown `height` rows tall in a terminal, with the cursor on
--- `part`: its first strip's pieces, a function from the strip's own cells
--- to the screen's, and the screen as text.
local function shown(part, height)
  paw.cursor.set_part(part)
  paw.ui.show("mixer")
  local node = T.mixer_window()
  if size == nil then size = node.size or false end
  node.size = height
  local lines = api.ui_snapshot(W, H)
  local rect
  for _, r in ipairs(paw.ui.rects) do
    if r.name == "mixer" then rect = r end
  end
  local s = mixer.geometry.strips[1]
  return s, function(x, y) return rect.x + x, rect.y + 1 + y end, table.concat(lines, "\n"), lines
end

local function done()
  paw.keymap.feed("<Esc><Esc>")
  while paw.ui.float do
    paw.ui.close()
  end
  T.mixer_window().size = size or nil
  paw.ui.hide("mixer")
end

local metered = T.metered

test("a mixer strip says where its part plays into, and a click there offers the parts to choose from", function()
  fresh()
  local a = paw.add_part({ name = "Alto" })
  local bus = paw.add_part({ name = "Bus" })
  a.output = bus
  local s, at = shown(a, 30)
  -- Each strip names the part it plays into: Bus, Master, out.
  T.expect_screen("outputs", W, H, { rows = { 59, 88 } })
  click(at(s.x + 2, s.output))
  local pick = paw.pick.state()
  eq(pick and pick.title, "Output of Alto", "a click offers where it could play into")
  done()
end)

test("a mixer strip names four devices, the last counting those it has no room for, and a click picks one", function()
  fresh()
  local a = paw.add_part({ name = "Alto" })
  for _ = 1, 6 do
    a:add_device("gain")
  end
  local s, at, screen = shown(a, 30)
  eq(s.slots, 4, "four rows for devices")
  eq(screen:find("+3 more", 1, true) ~= nil, true, "the fourth counts the three it has no room for")
  local _, _, short = shown(a, 18)
  eq(mixer.geometry.strips[1].slots, nil, "a short strip folds them into one row")
  eq(short:find("6 ", 1, true) ~= nil, true, "which counts them")
  s, at = shown(a, 30)
  click(at(s.x + 2, s.devices + 3))
  eq(paw.ui.focused, "inspector", "a click on the fourth row picks the fourth device")
  eq(paw.ui.views:get("inspector"):selected().id, a:get().devices[4], "in the device panel")
  -- The keyboard's cursor on the sixth device: the fourth row names it.
  paw.ui.focus("mixer")
  require("paw.mixer_rows").to(6)
  eq(require("paw.mixer_rows").current().index, 6, "the cursor on the sixth device")
  local _, _, named = shown(a, 30)
  eq(named:find("+3 more", 1, true), nil, "the fourth row names it instead of counting")
  done()
end)

test(
  "a meter at full scale lights the clip light, and a click on the peak or the light puts it out, in the terminal and in a window",
  function()
    fresh()
    local a = paw.add_part({ name = "Alto" })
    local s, at, _, lines
    metered(1.0, 0.5, function()
      paw.draw.part_peak(a.id)
      s, at, _, lines = shown(a, 30)
    end)
    local x, y = at(s.x + 1, s.fader)
    eq(lines[y + 1]:find("▀", 1, true) ~= nil, true, "the clip light on top of the meters")
    local _, clipped = select(3, paw.draw.part_peak(a.id))
    eq(clipped, true, "lit")
    eq(paw.scene.live().clips[tostring(a.id)], true, "and a window is told so with the live values")
    -- The peak readout, at the strip's right under the fader.
    click(at(s.x + s.w - 2, s.fader + s.rows))
    local hold, out = select(3, paw.draw.part_peak(a.id))
    eq(out, false, "a click on the peak puts it out")
    eq(hold, 0, "and the peak falls")
    metered(1.0, 1.0, function() paw.draw.part_peak(a.id) end)
    click(x, y)
    eq(select(4, paw.draw.part_peak(a.id)), false, "so does a click on the light")
    done()
    paw.cursor.set_part(a)
    api.scene_forget(0)
    api.scene_roles(0, { "label", "button", "switch", "knob", "fader", "meter", "peak", "chip" })
    metered(1.0, 1.0, function() paw.ui.render_scene("mixer", 80, 30, { w = 8, h = 16 }) end)
    api.scene_end(0, "mixer")
    s = mixer.geometry.strips[1]
    eq(select(4, paw.draw.part_peak(a.id)), true, "lit in a window")
    local held = {}
    eq(
      paw.roles.input(
        0,
        "mixer",
        mixer,
        nil,
        { kind = "down", x = s.x + s.w - 1.5, y = 1 + s.fader + s.rows + 0.5, button = "left" },
        held
      ),
      true,
      "the peak takes the click"
    )
    eq(select(4, paw.draw.part_peak(a.id)), false, "and puts out the light, as in the terminal")
    api.scene_forget(0)
  end
)

test("a meter reads on the scale of the fader's marks, and an idle strip shows no -inf", function()
  fresh()
  local a = paw.add_part({ name = "Alto" })
  local peak = 10 ^ (-19.5 / 20)
  local at = paw.draw.meter_position
  eq(at(peak) < paw.draw.fader_position(-12), true, "a peak of -19.5 dB stays under the -12 mark")
  eq(math.abs(at(10 ^ (-6 / 20)) - paw.draw.fader_position(-6)) < 1e-9, true, "a peak of -6 dB reaches the -6 mark")
  eq(at(1e-9), 0, "silence is the bottom")
  local text
  metered(0, 0, function()
    paw.draw.part_peak(a.id)
    local _, _, shown_text = shown(a, 30)
    text = shown_text
  end)
  eq(text:find("-inf", 1, true), nil, "no -inf under an idle strip")
  T.expect_screen("meter_idle", W, H, { rows = { 1, 40 }, styles = false })
  metered(peak, peak, function()
    paw.draw.part_peak(a.id)
    local _, _, shown_text = shown(a, 30)
    text = shown_text
  end)
  eq(text:find("-19.5", 1, true) ~= nil, true, "a level shows its dB")
  T.expect_screen("meter_level", W, H, { rows = { 1, 40 }, styles = false })
  done()
end)

test(":set strip_meter=rms makes the mixer's meters show the RMS level under their held peak", function()
  T.start({ engine = true })
  local a = T.tone("Alto", 16)
  shown(a, 30)
  paw.transport.play()
  T.advance(500)
  T.expect_screen("meter_peak_mode", W, H, { rows = { 59, 88 }, styles = false })
  local peak = api.part_meter(a.id)
  T.keys(":set strip_meter=rms<CR>")
  paw.draw.clear_peak(a.id)
  T.advance(500)
  local rms = api.part_meter(a.id)
  T.expect_screen("meter_rms_mode", W, H, { rows = { 59, 88 }, styles = false })
  eq(rms > 0.001 and rms < peak, true, "the meter reads the RMS level, under the peak")
  T.stop()
  done()
end)

test("a mixer that plays sends its meters, peaks and clip lights as live values and no new scene", function()
  fresh()
  local a = paw.add_part({ name = "Alto" })
  paw.cursor.set_part(a)
  api.scene_forget(0)
  api.scene_roles(0, { "label", "button", "switch", "knob", "fader", "meter", "peak", "chip" })
  local function frame(left, right)
    local patch
    metered(left, right, function()
      paw.ui.render_scene("mixer", 80, 30, { w = 8, h = 16 })
      patch = api.scene_end(0, "mixer")
    end)
    return patch
  end
  eq(frame(0.1, 0.1) ~= nil, true, "the first scene")
  eq(frame(0.5, 0.4), nil, "louder: nothing new in the scene")
  eq(frame(1.0, 1.0), nil, "clipping: nothing new either")
  local live = paw.scene.live()
  eq(live.clips[tostring(a.id)], true, "the clip light is a live value")
  eq(live.peaks[tostring(a.id)], 1, "so is the peak")
  -- A frontend that does not paint the roles is sent their cells, which move.
  api.scene_roles(0, {})
  api.scene_forget(0, "mixer")
  frame(0.1, 0.1)
  eq(frame(0.5, 0.4) ~= nil, true, "cells move with the meters")
  api.scene_forget(0)
end)

--- The character in a cell of the screen of `w` by `h`.
local function cell(x, y, w, h)
  local col = 0
  for ch in (api.ui_snapshot(w, h)[y + 1] or ""):gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    if col == x then return ch end
    col = col + api.str_width(ch)
  end
end

test("the mixer's fader scale labels the rows its cap takes", function()
  T.start({ engine = true, hide = { "pianoroll", "mixer", "devices" } })
  paw.add_part({ name = "A" })
  paw.ui.show("mixer")
  local mixer = paw.ui.views:get("mixer")
  api.undo_checkpoint()
  api.ui_snapshot(160, 60)
  local rect
  for _, r in ipairs(paw.ui.rects) do
    if r.name == "mixer" then rect = r end
  end
  local s = mixer.geometry.strips[#mixer.geometry.strips]
  local fx = s.x + math.floor(s.w / 2) + 1
  for _, mark in ipairs({ 6, 0, -6, -12, -24, -48 }) do
    paw.master.volume = mark
    local y = rect.y + 1 + s.y + s.rows - 1 - mixer.fader_row(mark, s.rows)
    eq(cell(rect.x + fx, y, 160, 60), paw.draw.g.fader, mark .. " dB: the cap is on its row")
    local label = (mark > 0 and "+" or "") .. mark
    eq(cell(rect.x + 3 - #label, y, 160, 60), label:sub(1, 1), mark .. " dB: and the scale names it there")
  end
  paw.master.volume = 0
end)

test("the mixer's scale and every strip's fader cap agree, whatever the strip holds", function()
  fresh()
  local plain = paw.add_part({ name = "Plain" })
  local with_fx = paw.add_part({ name = "Fx" })
  with_fx:add_device("synth")
  with_fx.volume = -6
  plain.volume = 0
  paw.flush()
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  local lines = api.ui_snapshot(160, 45)
  local function caps(line) return select(2, line:gsub("━━━", "")) end
  local zero, minus6
  for _, line in ipairs(lines) do
    if line:find("^%s*0%s") and line:find("━━━", 1, true) then zero = line end
    if line:find("^%s*%-6%s") and line:find("━━━", 1, true) then minus6 = line end
  end
  eq(zero ~= nil and caps(zero), 2, "the 0 dB caps (the plain part, the master) are on the row the scale calls 0")
  eq(minus6 ~= nil and caps(minus6), 1, "the -6 dB cap is on the row the scale calls -6")
  paw.ui.hide("mixer")
end)

test(
  "} and { act at once in the mixer and on velocity, also pressed fast, and z[ after them changes only the grid",
  function()
    T.start({ read_errors = true })
    local t = paw.add_part({ name = "A" })
    paw.cursor.set_part(t)
    paw.ui.focus("mixer")
    T.after(function()
      paw.ui.hide("mixer")
      paw.ui.focus("arrange")
    end)
    paw.keymap.feed("{")
    T.near(t.pan, -0.1, 1e-9, "one { pans at once, with no wait")
    paw.keymap.feed("{{")
    T.near(t.pan, -0.3, 1e-9, "{ pressed fast three times is three steps")
    paw.keymap.feed("}}}")
    T.near(t.pan, 0, 1e-9, "and } the same")
    paw.ui.hide("mixer")
    local c = t:add_clip({ start = 0, length = 8, notes = { { "C4", 0, 1 }, { "C4", 3, 1 } } })
    local roll = paw.ui.views:get("pianoroll")
    roll:edit(c)
    T.after(function()
      roll.clip_id = nil
      paw.ui.hide("pianoroll")
    end)
    paw.ui.focus("pianoroll")
    roll:set(60, 0)
    api.undo_checkpoint()
    T.input("}")
    eq(c:notes()[1].velocity, 110, "} is louder at once")
    T.input("}")
    eq(c:notes()[1].velocity, 120, "a second } is louder again")
    local function grids() return paw.opt.note_grid .. " " .. paw.opt.note_grid_density end
    local before = grids()
    T.input("z[")
    eq(c:notes()[1].velocity, 120, "z[ leaves the velocity as it is")
    eq(grids() ~= before, true, "and z[ made the grid finer")
    paw.undo()
    eq(c:notes()[1].velocity, 110, "each press is one undo step")
  end
)
