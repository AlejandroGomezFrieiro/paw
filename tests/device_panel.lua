-- Tests of the inspector (paw/views/inspector.tl) as one view for both
-- frontends: its buttons, menus, sliders and sends worked by the pointer in
-- the terminal's cells, and its scene as a window gets it, the widget roles
-- painted there, a press coming back in fractions of a cell, and a
-- parameter that a lane moves bound to the live values.
-- Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, near, fresh = T.test, T.eq, T.near, T.fresh
local api = paw.api
local panel = paw.ui.views:get("inspector")

local TPQ = paw.timegrid.TPQ
local W, H, CELL = 140, 44, { w = 8, h = 16 }
local ROLES = { "label", "button", "switch", "knob", "fader", "meter", "peak", "chip", "param", "power", "band" }

local function click(x, y, button, mods)
  T.mouse("down", x, y, button, mods)
  T.mouse("up", x, y, button, mods)
  paw.mouse.forget()
end

--- The panel shown with the cursor on `part`: its rectangle on the
--- screen, and the screen's lines.
local function shown(part)
  paw.cursor.set_part(part)
  paw.ui.show("devices")
  local lines = api.ui_snapshot(W, H)
  for _, r in ipairs(paw.ui.rects) do
    if r.name == "inspector" then return r, lines end
  end
end

--- The screen row of the panel's row `index`.
local function row_y(rect, index) return rect.y + 1 + index - 1 - panel.scroll end

--- The column of the first `text` on screen line `y` at or after the
--- panel's left edge, in cells.
local function column(lines, rect, y, text)
  local line = lines[y + 1]
  local cells, x = {}, 0
  for ch in line:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    cells[#cells + 1] = { ch = ch, x = x }
    x = x + api.str_width(ch)
  end
  local want = {}
  for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    want[#want + 1] = ch
  end
  for i = 1, #cells - #want + 1 do
    if cells[i].x >= rect.x then
      local same = true
      for j = 1, #want do
        if cells[i + j - 1].ch ~= want[j] then
          same = false
          break
        end
      end
      if same then return cells[i].x end
    end
  end
end

--- The row of the panel that is device `id`'s heading.
local function heading_of(id)
  for i, row in ipairs(panel:rows()) do
    if row.device.id == id and not row.param and not row.picture then return i end
  end
end

local function done()
  paw.keymap.feed("<Esc><Esc>")
  while paw.ui.float do
    paw.ui.close()
  end
  require("paw.menu").close(0)
  paw.mouse.forget()
  api.scene_forget(0)
  paw.ui.hide("devices")
end

test("the device panel's buttons move a device along the chain and remove it, in the terminal", function()
  fresh()
  T.after(done)
  local t = paw.add_part({ name = "Keys" })
  local synth, delay = t:add_device("synth"), t:add_device("delay")
  local rect, lines = shown(t)
  local y = row_y(rect, heading_of(delay.id))
  local up = column(lines, rect, y, paw.draw.g.move_up)
  eq(up ~= nil, true, "the heading has its buttons: " .. lines[y + 1])
  click(up, y)
  eq(t:get().devices[1], delay.id, "↑ moves the delay before the synth")
  rect, lines = shown(t)
  y = row_y(rect, heading_of(synth.id))
  click(column(lines, rect, y, paw.draw.g.remove), y)
  eq(#t:get().devices, 1, "× removes the synth")
  eq(t:get().devices[1], delay.id, "and leaves the delay")
end)

test("a click on a device's preset caret opens its presets; + add a device opens the picker", function()
  fresh()
  T.after(done)
  local t = paw.add_part({ name = "Keys" })
  local synth = t:add_device("synth")
  local rect, lines = shown(t)
  local y = row_y(rect, heading_of(synth.id))
  -- The caret after its name: no preset is loaded.
  click(column(lines, rect, y, "Synth " .. paw.draw.g.open) + 6, y)
  local items = require("paw.menu").shown()
  local labels = {}
  for _, item in ipairs(items or {}) do
    labels[#labels + 1] = type(item) == "table" and item.label or item
  end
  eq(
    table.concat(labels, "|"):find("Save as a preset…", 1, true) ~= nil,
    true,
    "the menu of presets: " .. table.concat(labels, "|")
  )
  require("paw.menu").close(0)
  rect, lines = shown(t)
  local foot = rect.y + 1 + panel.geometry.foot
  eq(lines[foot + 1]:find("+ add a device", 1, true) ~= nil, true, "the add line under the chain")
  click(column(lines, rect, foot, "+ add"), foot)
  local pick = paw.pick.state()
  eq(pick and pick.title, "Add a device", "the picker of devices")
end)

test("the panel's foot: where the part plays into, its sends with their level, pre and remove", function()
  fresh()
  T.after(done)
  local a = paw.add_part({ name = "Alto" })
  local verb = paw.add_part({ name = "Verb" })
  a:add_device("synth")
  a:send(verb, -10)
  local rect, lines = shown(a)
  local foot = rect.y + 1 + panel.geometry.foot
  local out_y, send_y = foot + 1, foot + 2
  eq(lines[out_y + 1]:find("→ Master", 1, true) ~= nil, true, "the output: " .. lines[out_y + 1])
  click(column(lines, rect, out_y, "→"), out_y)
  local items = require("paw.menu").shown()
  eq(items and items[1].label, "Master", "a click offers where it could play into")
  require("paw.menu").close(0)
  click(column(lines, rect, out_y, "+ send"), out_y)
  items = require("paw.menu").shown()
  eq(items ~= nil and #items >= 2, true, "+ send offers the parts to send to")
  require("paw.menu").close(0)
  -- The send's slider: its last cell is nearly the top of its travel.
  local name_w = math.min(10, math.max(4, rect.w - 26))
  local bar = math.max(3, math.max(4, rect.w - name_w - 9) - 9)
  click(rect.x + name_w + 2 + bar - 1, send_y)
  near(a:get().sends[1].level, (1 - 0.5 / bar) * 66 - 60, 0.01, "the last cell of the send's slider")
  rect, lines = shown(a)
  click(column(lines, rect, send_y, "pre"), send_y)
  eq(a:get().sends[1].pre, true, "pre takes the send before the fader")
  rect, lines = shown(a)
  click(column(lines, rect, send_y, paw.draw.g.remove), send_y)
  eq(#a:get().sends, 0, "× removes the send")
end)

test("on another part, j goes from the panel's first device to its first parameter", function()
  fresh()
  T.after(done)
  local a, b = paw.add_part({ name = "A" }), paw.add_part({ name = "B" })
  a:add_device("synth")
  b:add_device("saturation")
  shown(a)
  paw.ui.focus("inspector")
  T.keys("jjj")
  paw.cursor.set_part(b)
  T.keys("j")
  local row = panel:rows()[panel.row]
  eq(row.param and row.param.key, "drive", "the row under the first device of B, not one below the row on A")
end)

test("Ctrl and the wheel nudge a parameter, the wheel alone moves the row; A automates it and L learns it", function()
  fresh()
  T.after(function() paw.learn.cancel() end)
  T.after(done)
  local t = paw.add_part({ name = "Keys" })
  local synth = t:add_device("synth")
  local rect = shown(t)
  local index = heading_of(synth.id) + 1
  local row = panel:rows()[index]
  local p, y = row.param, row_y(rect, index)
  local lay = panel.layout(rect.w)
  local before = api.device_get(synth.id).params[p.key]
  T.mouse("scroll_up", rect.x + lay.bar_at + 1, y, "", "C")
  eq(api.device_get(synth.id).params[p.key] ~= before, true, "Ctrl and the wheel up change it")
  eq(panel.row, index, "on the row under the pointer")
  T.mouse("scroll_down", rect.x + 1, y, "", "")
  eq(panel.row, index + 1, "the wheel alone moves the row")
  eq(lay.tools ~= nil, true, "a wide panel has its automate and learn buttons")
  local _, lines = shown(t)
  paw.ui.focus("inspector")
  lines = api.ui_snapshot(W, H)
  y = row_y(rect, index)
  eq(lines[y + 1]:sub(-6):find("[AL]") == nil, true, "no A and L on a row that is not the cursor row: " .. lines[y + 1])
  local here = lines[row_y(rect, index + 1) + 1]:sub(-6)
  eq(here:find("A", 1, true) ~= nil and here:find("L", 1, true) ~= nil, true, "both on the cursor row: " .. here)
  T.expect_screen("params_buttons", W, H, { rows = { 1, 20 }, styles = false })
  click(rect.x + lay.tools, y)
  local lane
  for _, l in ipairs(api.lane_list(t.id)) do
    if l.target == "param" and l.param == p.key then lane = l end
  end
  eq(lane ~= nil, true, "A gives the parameter a lane")
  click(rect.x + lay.tools + 2, y)
  eq(paw.learn.learning ~= nil and paw.learn.learning.param, p.key, "L waits for a controller for it")
end)

test(
  "a parameter that a controller moves keeps its L off the cursor row, and loses it when the binding goes",
  function()
    fresh()
    T.after(function() paw.learn.clear() end)
    T.after(done)
    local t = paw.add_part({ name = "Keys" })
    local synth = t:add_device("synth")
    local rect = shown(t)
    local index = heading_of(synth.id) + 1
    local p = panel:rows()[index].param
    paw.learn.bind({ cc = 74 }, { part = t.id, target = "param", device = synth.id, param = p.key })
    paw.ui.focus("inspector")
    api.ui_snapshot(W, H)
    eq(paw.ui.focused, "inspector", "the keys are in the panel")
    T.keys("jj")
    eq(panel.row, 3, "the cursor went down two rows")
    local lines = api.ui_snapshot(W, H)
    local mine = lines[row_y(rect, index) + 1]:sub(-6)
    eq(mine:find("L", 1, true) ~= nil, true, "L stays on the bound row: " .. mine)
    eq(mine:find("A", 1, true), nil, "and A stays hidden: " .. mine)
    local other = lines[row_y(rect, index + 2) + 1]:sub(-6)
    eq(other:find("L", 1, true), nil, "a row with no binding shows no L: " .. other)
    paw.learn.unbind(1)
    lines = api.ui_snapshot(W, H)
    eq(lines[row_y(rect, index) + 1]:sub(-6):find("L", 1, true), nil, "the binding goes and L goes")
  end
)

test("a device's name dragged down the panel moves it after the device it is let go on", function()
  fresh()
  T.after(done)
  local t = paw.add_part({ name = "Keys" })
  local gain = t:add_device("gain")
  local delay = t:add_device("delay")
  local rect = shown(t)
  local from = row_y(rect, heading_of(gain.id))
  local to = row_y(rect, heading_of(delay.id))
  T.mouse("down", rect.x + 4, from)
  T.mouse("drag", rect.x + 4, from + 1)
  T.mouse("drag", rect.x + 4, to)
  T.mouse("up", rect.x + 4, to)
  eq(t:get().devices[2], gain.id, "the gain after the delay")
end)

-- In a window ------------------------------------------------------------------------------

--- The panel's scene for a window that paints the widget roles, `w` by
--- `h` cells, as the kernel sends it; the patch, decoded.
local function scene(w, h)
  paw.ui.render_scene("inspector", w or 50, h or 40, CELL)
  local patch = api.scene_end(0, "inspector")
  return patch and api.json_decode(patch)
end

local function nodes(patch, role)
  local out = {}
  for _, n in ipairs(patch and patch.set or {}) do
    if n.role == role then out[#out + 1] = n end
  end
  return out
end

test("in a window the panel is its scene: a band, a name and a power button a device, a slider a parameter", function()
  fresh()
  T.after(done)
  local t = paw.add_part({ name = "Keys" })
  local synth = t:add_device("synth")
  paw.cursor.set_part(t)
  api.scene_forget(0)
  api.scene_roles(0, ROLES)
  local patch = scene()
  eq(panel:title_of(), "Inspector · Synth", "the window's title over it names the device")
  eq(#nodes(patch, "band"), 1, "the device's heading is a band")
  eq(#nodes(patch, "power"), 1, "with its power button")
  local params = nodes(patch, "param")
  eq(#params, #api.device_get(synth.id).param_info, "a slider for each parameter")
  eq(params[1].hit.kind, "param", "which takes the pointer")
  -- A press in the middle of the first slider, in a window's fractions of a cell.
  local index = heading_of(synth.id) + 1
  local p = panel:rows()[index].param
  local r = params[1].r
  local bar = params[1].hit.bar
  local held = {}
  eq(
    paw.roles.input(
      0,
      "inspector",
      panel,
      nil,
      { kind = "down", x = r[1] + bar / 2, y = r[2] + 0.5, button = "left" },
      held
    ),
    true,
    "the slider takes the press"
  )
  paw.roles.input(
    0,
    "inspector",
    panel,
    nil,
    { kind = "up", x = r[1] + bar / 2, y = r[2] + 0.5, button = "left" },
    held
  )
  near(
    paw.params.fraction(p, api.device_get(synth.id).params[p.key]),
    0.5,
    0.01,
    "halfway along it, halfway along the range"
  )
  eq(panel.row, index, "and the row is chosen")
  -- The power button bypasses the device.
  local power = nodes(patch, "power")[1]
  paw.mouse.forget()
  paw.roles.input(
    0,
    "inspector",
    panel,
    nil,
    { kind = "down", x = power.r[1] + 1, y = power.r[2] + 0.5, button = "left" },
    held
  )
  paw.roles.input(
    0,
    "inspector",
    panel,
    nil,
    { kind = "up", x = power.r[1] + 1, y = power.r[2] + 0.5, button = "left" },
    held
  )
  eq(api.device_get(synth.id).bypass, true, "the power button bypasses it")
end)

test("a parameter a lane moves is bound to the live values: the song moves it with no new scene", function()
  fresh()
  T.after(function() api.transport_seek(0) end)
  T.after(done)
  local t = paw.add_part({ name = "Keys" })
  local synth = t:add_device("synth")
  paw.cursor.set_part(t)
  local p
  for _, row in ipairs(panel:rows()) do
    if row.param and row.device.id == synth.id and #row.param.choices == 0 and not row.host then
      p = row.param
      break
    end
  end
  local lane = paw.device(synth.id):automate(p.key)
  lane:add(0, p.min)
  lane:add(4, p.max)
  api.transport_seek(0)
  api.scene_forget(0)
  api.scene_roles(0, ROLES)
  local bind = "param:" .. synth.id .. ":" .. p.key
  local patch = scene()
  local found
  for _, n in ipairs(nodes(patch, "param")) do
    if n.bind == bind then found = n end
  end
  eq(found ~= nil, true, "the slider is bound to its parameter")
  eq(found.props.fraction, nil, "and is sent without where it sits")
  eq(found.props.bar ~= nil, true, "but with its slider's length")
  near(paw.scene.live().params[bind].fraction, 0, 1e-3, "the live values say where the lane has it")
  api.transport_seek(2)
  local at = paw.scene.live().params[bind]
  near(paw.params.fraction(p, api.lane_value_at(lane.id, 2)), at.fraction, 1e-3, "two beats on, where the lane is then")
  eq(at.text, paw.params.format(p, api.lane_value_at(lane.id, 2)), "with its value as text")
  eq(scene(), nil, "and the scene is the same")
  -- The terminal shows the lane's value too.
  local _, lines = shown(t)
  local screen = table.concat(lines, "\n")
  eq(screen:find(at.text, 1, true) ~= nil, true, "the terminal reads " .. at.text)
end)

test("the inspector: w, b and e on the rows of a branch go from group to group, and say nothing wrong", function()
  T.start()
  local t = paw.add_part({ name = "Drums" })
  t:add_device("drums")
  local comp = t:add_device("compressor")
  paw.cursor.set_part(t)
  api.undo_checkpoint()
  local h = paw.chain.of({ part = t.id })
  paw.chain.wrap(h, { comp.id }, "layer")
  T.keys("<Space>dd<C-w>kjzol<CR>")
  eq(paw.ui.focused, "inspector", "Enter goes to the inspector")
  local rows = panel:rows()
  eq(rows[panel.row].branch ~= nil, true, "the row is the heading of a branch")
  T.keys("w")
  eq(panel:rows()[panel.row].device.kind, "compressor", "w goes to the next device")
  T.keys("b")
  eq(panel:rows()[panel.row].branch ~= nil, true, "b goes back to the branch")
  local row = panel.row
  T.keys("e")
  eq(panel.row > row and panel:rows()[panel.row].branch ~= nil, true, "e goes to the last row of the branch")
  T.keys("dd")
  eq(#api.part_get(t.id).devices, 2, "dd on the rows of a branch cuts nothing else")
end)

test("the device panel's cursor starts on the first device of another part and of another project", function()
  T.start({ read_errors = true })
  local a = paw.add_part({ name = "A" })
  a:add_device("synth")
  a:add_device("delay")
  local b = paw.add_part({ name = "B" })
  b:add_device("synth")
  b:add_device("delay")
  local path = paw.project.save(T.scratch .. "/panel-row")
  paw.cursor.set_part(a)
  paw.ui.focus("inspector")
  T.after(function()
    paw.ui.hide("devices")
    paw.ui.focus("arrange")
  end)
  local panel = paw.ui.views:get("inspector")
  paw.keymap.feed("G")
  eq(panel.row > 1, true, "G goes down the chain of A")
  paw.cursor.set_part(b)
  local _, row = panel:selected()
  eq(panel.row, 1, "on B the cursor is on the first row")
  eq(row.param, nil, "a device's own row")
  paw.keymap.feed("w")
  _, row = panel:selected()
  eq(row.param == nil and row.device.kind, "delay", "w goes to the next device")
  paw.cursor.set_part(a)
  paw.keymap.feed("G")
  eq(panel.row > 1, true, "G goes down the chain of A again")
  paw.project.load(path)
  paw.flush()
  paw.cursor.set_part(paw.parts()[1])
  _, row = panel:selected()
  eq(panel.row .. " " .. tostring(row.param), "1 nil", "the same part id in the project opened: the first row")
end)

--- A part with a synth, a delay and a gain, shown in the inspector,
--- which has the keys.
local function three_devices()
  T.start()
  T.after(done)
  local keys = paw.add_part({ name = "Keys" })
  local devices = { keys:add_device("synth"), keys:add_device("delay"), keys:add_device("gain") }
  shown(keys)
  paw.ui.focus("inspector")
  return keys, devices
end

test(
  "in the inspector w goes to the heading of the next node, at the top of the list, past its series into a rack",
  function()
    T.start()
    T.after(done)
    local t = paw.add_part({ name = "Vox Bus" })
    t:add_device("synth")
    local comp = t:add_device("compressor")
    local rect, lines = shown(t)
    paw.ui.focus("inspector")
    T.keys("w")
    rect, lines = shown(t)
    local first = lines[rect.y + 2]
    eq(first:find("Compressor", rect.x + 1, true) ~= nil, true, "the first row is its heading: " .. first)
    eq(panel.scroll + 1, heading_of(comp.id), "scrolled to it")
    paw.chain.wrap(paw.chain.of({ part = t.id }), { comp.id }, "layer")
    T.keys("gg")
    T.keys("w")
    eq(panel:node().node.kind, "split", "w after the last device of the series goes to the rack")
    T.keys("20w")
    eq(T.message(), "the last device of the part", "and at the end it says so")
    local graph = paw.ui.views:get("devices")
    local win = paw.layout.find(paw.ui.layout, "devices", true)
    local function close_on_comp()
      for _, id in ipairs(graph:stops()) do
        graph.open[id] = false
      end
      graph.cursor = comp.id
    end
    if win then
      paw.layout.within(win, close_on_comp)
    else
      close_on_comp()
    end
    panel:show(comp.id)
    T.keys("w")
    eq(
      T.message():find("in a closed rack", 1, true) ~= nil,
      true,
      "a cursor inside a closed rack says so: " .. T.message()
    )
  end
)

test("in the inspector x removes the device whose heading the cursor is on", function()
  local keys, devices = three_devices()
  T.keys("wx")
  eq(
    table.concat(keys:get().devices, " "),
    devices[1].id .. " " .. devices[3].id,
    "x removes the delay, whose heading w went to"
  )
end)

test("a jump or an editor from a panel goes to the window with time, never into the panel", function()
  local keys = three_devices()
  keys:add_clip({ start = 0, length = 8, notes = { { pitch = 60, start = 0, length = 1 } } })
  for _, case in ipairs({
    { panel = "inspector", keys = ":t1<CR>", focused = "arrange", what = ":t1 moves the arrange cursor" },
    { panel = "devices", keys = ":t1<CR>", focused = "arrange", what = ":t1 from the devices" },
    { panel = "devices", keys = ":3<CR>", focused = "arrange", tick = 8 * TPQ, what = ":3 moves the time" },
    { panel = "inspector", keys = ":3<CR>", focused = "arrange", tick = 8 * TPQ, what = ":3 from the inspector" },
    { panel = "devices", keys = ":3,4<CR>", focused = "arrange", tick = 8 * TPQ, what = "a range of bars alone" },
    { panel = "devices", keys = ":+4<CR>", focused = "arrange", tick = 16 * TPQ, what = "a relative jump of 4 bars" },
    {
      panel = "devices",
      page = true,
      keys = ":3<CR>",
      focused = "arrange",
      tick = 8 * TPQ,
      what = ":3 typed over a page closes the page",
    },
    {
      panel = "devices",
      keys = ":clip.edit<CR>",
      focused = "pianoroll",
      windows = "pianoroll devices inspector",
      what = "the editor of a clip takes the arrange window",
    },
    { panel = "devices", keys = ":clip.edit<CR>zw", focused = "arrange", what = "zw goes up to the arrange view" },
  }) do
    if paw.ui.visible("pianoroll") then paw.ui.hide("pianoroll") end
    paw.cursor.set_tick(0)
    paw.ui.focus(case.panel)
    if case.page then paw.ui.page("Notes", { "a page over the panel" }) end
    T.keys(case.keys)
    eq(paw.ui.float, nil, case.what .. ": no float is left open")
    eq(paw.ui.focused, case.focused, case.what .. ": the view that has the keys")
    eq(T.windows(W, H), case.windows or "arrange devices inspector", case.what .. ": the panels keep their views")
    if case.tick then eq(paw.cursor.tick, case.tick, case.what .. ": the cursor of the song") end
  end
end)

test("a plugin played by MIDI only tells why it shows no parameters", function()
  local built = (os.getenv("PAW_TEST_BIN") or "") .. "/examples/libstub_vst3.so"
  if not io.open(built) then return "skipped: `cargo test -p paw-plugins` builds the test plugin" end
  fresh()
  T.after(done)
  local dir = T.scratch .. "/stub-vst3-midi"
  local library = dir .. "/stub.vst3/Contents/x86_64-linux"
  os.execute("mkdir -p '" .. library .. "' && cp '" .. built .. "' '" .. library .. "/stub.so'")
  paw.plugins.add_dir(dir, "stubs")
  T.after(function() paw.plugins.remove_dir(dir) end)
  local bass = paw.add_part({ name = "Bass" })
  bass:add_device("vst3:Paw Stub MIDI")
  T.until_(function() return bass:devices()[1]:get().status == "running" end, "the plugin to run")
  local _, lines = shown(bass)
  local screen = table.concat(lines, "\n")
  eq(
    screen:find("Played by MIDI: its 2080 parameters", 1, true) ~= nil,
    true,
    "the row under the plugin says why it shows none: " .. screen
  )
  paw.ui.focus("inspector")
  T.keys("jK")
  local said = T.hover_text()
  eq(said:find("hidden   2080 MIDI controllers", 1, true) ~= nil, true, "K counts them: " .. said)
  eq(said:find("hidden   by the plugin: Bypass", 1, true) ~= nil, true, "and names what the plugin hides: " .. said)
  eq(said:find("Send CC from a lane, or use its window (ge).", 1, true) ~= nil, true, "and what to do: " .. said)
end)

--- Keys of an operator in the inspector: the devices of Bass, the one in a
--- rack or in a branch of a layer, the node under the cursor and what is
--- off after the keys.
local OPERATED = {
  { "gcw on a device before a rack", { wrap = 2, kind = "chain" }, 1, "gcw", "d1" },
  { "gcw on a device before a device", { wrap = 3, kind = "chain" }, 1, "gcw", "d1" },
  { "2gcw on two devices", { wrap = 3, kind = "chain" }, 1, "2gcw", "d1 d2" },
  { "gcw on a rack before a device", { wrap = 1, kind = "chain" }, "made", "gcw", "d1" },
  { "gcc on a rack", { wrap = 2, kind = "chain" }, "made", "gcc", "d2" },
  { "gcw on a branch row", { wrap = 1, kind = "layer" }, "branch", "gcw", "branch" },
  { "gcG on a branch row", { wrap = 1, kind = "layer" }, "branch", "gcG", "d1 branch" },
}

test("an operator in the inspector acts on the thing at the cursor, a rack and a branch too", function()
  for _, case in ipairs(OPERATED) do
    T.start()
    local part = paw.add_part({ name = "Bass" })
    local devices = { part:add_device("delay"), part:add_device("reverb"), part:add_device("eq") }
    local chain = paw.chain.of({ part = part.id })
    local made = paw.chain.wrap(chain, { devices[case[2].wrap].id }, case[2].kind)
    local branch = paw.chain.find(api.chain_get({ part = part.id }), made.id).split.branches[1].id
    local at = case[3] == "made" and made.id or case[3] == "branch" and branch or devices[case[3]].id
    paw.cursor.set_part(part.id)
    paw.ui.show("devices")
    paw.ui.views:get("devices"):go(at)
    paw.ui.focus("inspector")
    T.input(case[4])
    local off = {}
    for i, d in ipairs(devices) do
      if api.device_get(d.id).bypass then off[#off + 1] = "d" .. i end
    end
    if paw.chain.find(api.chain_get({ part = part.id }), branch).branch.mute then off[#off + 1] = "branch" end
    eq(table.concat(off, " "), case[5], case[1])
  end
end)
