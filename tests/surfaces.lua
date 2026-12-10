local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local L = require("paw.layout")

local W, H = 80, 24

--- What the maker of the probe does: how many times it ran, the error it
--- gives, and whether it gives a surface over the caps.
local probe = { made = 0 }

--- A text node of the surface at `x`, `y`.
local function run(key, x, y, text) return { k = key, t = "run", text = text, r = { x, y, #text, 1 } } end

--- A surface of `rows` lines of text under a title that does not scroll,
--- with a box on each line.
local function page(title, rows)
  local nodes, root, boxes = { run("title", 0, 0, title) }, {}, {}
  for i = 1, rows do
    nodes[#nodes + 1] = run("line" .. i, 0, i - 1, "line " .. i)
    root[#root + 1] = "line" .. i
    boxes[#boxes + 1] = { id = i, kind = "line", rect = { 0, i - 1, 6, 1 } }
  end
  return {
    size = { 20, rows },
    root = root,
    pinned = { "title" },
    nodes = nodes,
    viewport = { 0, 1, 40, 7 },
    boxes = boxes,
  }
end

paw.ui.view("surface_probe", {
  title = "Probe",
  surface = function(_, ctx)
    probe.made = probe.made + 1
    if probe.fail then error(probe.fail, 0) end
    if probe.nested then paw.surface.ready(L.current()) end
    if probe.none then return nil end
    local surface = page("made for " .. ctx.width .. "x" .. ctx.height, 3)
    if probe.huge then
      for i = #surface.boxes + 1, 65537 do
        surface.boxes[i] = { id = i, kind = "line", rect = { 0, 0, 1, 1 } }
      end
    end
    return surface
  end,
})
paw.ui.view("surface_keys_late", {
  title = "Late",
  surface = function() return page("late", 6) end,
})
paw.ui.view("surface_pushed", { title = "Pushed" })

--- A layout of one window of the view `name`, with the keys, until the
--- test ends.
local function shown(name)
  T.start({})
  probe.made, probe.fail, probe.huge, probe.none, probe.nested = 0, nil, nil, nil, nil
  L.restore({ { layout = name } })
  paw.ui.focus(name)
  T.after(function()
    L.restore({ { layout = L.default_tree() } })
    paw.surface.forget(name)
  end)
end

--- The calls of the maker in a whole frame of `w` by `h` cells, and the
--- rows of the frame.
local function frame(w, h)
  local before = api.kernel_calls().surface
  local rows = api.ui_snapshot(w or W, h or H)
  return api.kernel_calls().surface - before, rows
end

test(
  "the maker of a surface runs at the first frame, at a new size and after a change, and not on another frame",
  function()
    shown("surface_probe")
    local rows = {
      { "the first frame", function() end, 1 },
      { "a frame with no change", function() end, 0 },
      { "paw.surface.changed", function() paw.surface.changed("surface_probe") end, 1 },
      { "a frame after it", function() end, 0 },
    }
    for _, row in ipairs(rows) do
      row[2]()
      eq(frame(), row[3], row[1])
    end
    eq(frame(W + 4, H), 1, "a new size")
  end
)

test("a surface window shows the nodes of the surface, with the pinned title over the part that scrolls", function()
  shown("surface_probe")
  local _, rows = frame()
  eq(
    { rows[1], rows[2], rows[3], rows[4] },
    { "made for 80x22", "line 1", "line 2", "line 3" },
    "the title, then the lines"
  )
end)

test("a maker that fails, or a surface over the caps, keeps the last good surface under the error", function()
  local cases = {
    { "a maker that fails", function() probe.fail = "no data" end, "surface_probe: no data" },
    {
      "a surface over the caps",
      function() probe.huge = true end,
      "surface_probe: the surface has 65537 boxes, more than 65536",
    },
    { "a maker that gives nothing", function() probe.none = true end, "surface_probe: the maker gave no surface" },
  }
  for _, case in ipairs(cases) do
    shown("surface_probe")
    frame()
    case[2]()
    paw.surface.changed("surface_probe")
    local made, rows = frame()
    eq({ made, rows[1], rows[2] }, { 1, case[3], "line 1" }, case[1])
    eq(frame(), 0, case[1] .. ": the maker does not run again before a change")
  end
end)

test("a maker that makes a surface is refused with a message, and it runs once", function()
  shown("surface_probe")
  probe.nested = true
  local made, rows = frame()
  eq(made, 1, "the maker runs once, and does not call itself")
  eq(
    rows[1]:find("make inside a make: a maker must not call view:go", 1, true) ~= nil,
    true,
    "the note of the window gives the reason: " .. rows[1]
  )
end)

test("a box action right after a view opens finds its boxes, and the frame does not make them again", function()
  shown("surface_keys_late")
  local win = L.current().id
  eq(api.surface_cursor(win), nil, "no surface before the first action")
  local before = api.kernel_calls().surface
  T.keys("G")
  eq({ api.surface_cursor(win), api.kernel_calls().surface - before }, { 6, 1 }, "the cursor on the last box, one make")
  eq(frame(), 0, "the frame of the same size does not call the maker")
end)

test(
  "paw.surface.set gives the windows of a view its surface, and a wrong one is an error that keeps the last good one",
  function()
    shown("surface_pushed")
    paw.surface.set("surface_pushed", page("pushed", 2))
    local _, rows = frame()
    eq({ rows[1], rows[2] }, { "pushed", "line 1" }, "the pushed surface")
    T.fails(
      function() paw.surface.set("surface_pushed", { size = { 0 / 0, 1 } }) end,
      "the size is not a finite number",
      "a size that is not a number"
    )
    _, rows = frame()
    eq(
      { rows[1], rows[2] },
      { "surface_pushed: the size is not a finite number", "line 1" },
      "the last good surface under the error"
    )
  end
)

paw.ui.view("surface_keys", {
  title = "Keys",
  surface = function()
    local surface = page("keys", 20)
    for i, b in ipairs(surface.boxes) do
      b.info = "the line " .. i
    end
    return surface
  end,
})

test("the keys of a surface move its cursor over the boxes in the kernel, with no whole frame", function()
  shown("surface_keys")
  local win = L.current().id
  local rows = {
    { "j", 2 },
    { "3j", 5 },
    { "k", 4 },
    { "G", 20 },
    { "gg", 1 },
    { "5G", 5 },
    { "w", 6 },
    { "b", 5 },
  }
  local got, want = {}, {}
  for _, row in ipairs(rows) do
    local moved = api.ui_frames().moved
    local calls = T.input(row[1])
    got[#got + 1] = { row[1], calls.render, calls.key, api.surface_cursor(win), api.ui_frames().moved - moved }
    want[#want + 1] = { row[1], 0, 0, row[2], 1 }
  end
  eq(got, want, "each key")
  local calls = T.input("jkhlwbGgg")
  eq({ calls.render, calls.key, calls.surface }, { 0, 0, 0 }, "jkhlwbGgg")
end)

test("a motion past the last box of a surface scrolls the least that shows the box", function()
  shown("surface_keys")
  T.input("G")
  local _, rows = frame()
  eq({ rows[2], rows[8] }, { "line 14", "line 20" }, "the last line at the bottom of the viewport")
end)

test("a scroll key of a surface moves the view in the kernel and leaves the cursor on its box", function()
  shown("surface_keys")
  local win = L.current().id
  T.input("G")
  local calls = T.input("<C-y><C-y>")
  local _, rows = frame()
  eq({ calls.render, calls.key, rows[2], api.surface_cursor(win) }, { 0, 0, "line 12", 20 }, "two rows up")
end)

test("K says what the box of the cursor of a surface is", function()
  shown("surface_keys")
  T.input("jK")
  eq(api.message_shown().text, "the line 2", "K")
end)

test("a key that a view maps wins over the same key of its surface", function()
  shown("surface_keys")
  local win = L.current().id
  local ran = 0
  paw.keymap.set("j", function() ran = ran + 1 end, { view = "surface_keys" })
  T.after(function() paw.keymap.del("j", { view = "surface_keys" }) end)
  T.input("j")
  eq({ ran, api.surface_cursor(win) }, { 1, 1 }, "the map of the view ran, and the cursor stayed")
end)

test("a wrong paw.surface.set on a view with no surface gives the view no surface", function()
  T.fails(
    function() paw.surface.set("arrange", { size = { 0 / 0, 1 } }) end,
    "the size is not a finite number",
    "the error"
  )
  eq(paw.surface.shows("arrange"), false, "the arrange view still draws itself")
end)

test("a window of a surface that closes takes its view state", function()
  shown("surface_keys")
  local win = L.current().id
  T.input("j")
  eq(api.surface_cursor(win), 2, "the cursor of the open window")
  L.restore({ { layout = L.default_tree() } })
  eq(api.surface_cursor(win), nil, "no cursor of the closed window")
end)

test("a key of a surface in a window with no good surface says nothing", function()
  shown("surface_probe")
  probe.fail = "no data"
  paw.surface.changed("surface_probe")
  frame()
  T.input("j")
  eq(api.message_shown(), nil, "no message")
end)

test("a move over a surface draws the whole frame when the hints of the keys showed over another window", function()
  shown("surface_keys")
  L.restore({ { layout = { dir = "v", L.leaf("surface_keys", { size = 3 }), L.leaf("arrange") } } })
  paw.ui.focus("surface_keys")
  paw.opt.hint_delay = 0
  T.input("j")
  T.input("g")
  T.advance(2)
  local moved = api.ui_frames().moved
  local calls = T.input("g")
  eq({ api.ui_frames().moved - moved, calls.render }, { 0, 1 }, "a whole frame, not a frame of a move")
  eq(table.concat(api.ui_screen_snapshot().text, "\n"):find("First box", 1, true), nil, "the hints went")
end)

test("a move over a surface takes the keys that waited off the bottom rows", function()
  shown("surface_keys")
  paw.opt.hints = false
  T.input("j")
  T.input("g")
  local moved = api.ui_frames().moved
  T.input("g")
  local text = api.ui_screen_snapshot().text
  eq({ api.ui_frames().moved - moved, text[#text]:match("g%s*$") }, { 1, nil }, "a frame of a move with no g")
end)

test("an operator with a motion of a surface moves the cursor and edits nothing", function()
  shown("surface_keys")
  local win = L.current().id
  local step = api.undo_current()
  T.input("dj")
  eq(
    { api.surface_cursor(win), api.undo_current() },
    { 2, step },
    "the motion moves the cursor, and makes no undo step"
  )
end)

--- The presses on boxes that the view `surface_boxes` heard: the id and
--- the kind of each.
local heard = {}

paw.ui.view("surface_boxes", {
  title = "Boxes",
  surface = function() return page("boxes", 20) end,
  on_box = function(_, id, e) heard[#heard + 1] = { id or false, e.kind } end,
})

paw.ui.view("surface_own_mouse", {
  title = "Own mouse",
  surface = function() return page("own", 20) end,
  on_mouse = function(_, e) heard[#heard + 1] = { false, e.kind } end,
})

--- An event of the mouse at the screen cell `x`, `y`.
local function mouse(kind, x, y, mods)
  return { kind = kind, button = kind:find("scroll") and "" or "left", x = x, y = y, mods = mods or "" }
end

--- The screen cell of the first `text` of the screen shown last: its
--- column and row, from 0.
local function cell_of(text)
  for y, row in ipairs(api.ui_screen_snapshot().text) do
    local x = row:find(text, 1, true)
    if x then return x - 1, y - 1 end
  end
end

--- The calls into Lua of `calls` for the mouse and for its frame.
local function lua_calls(calls)
  return { calls.mouse, calls.box_press, calls.render, calls.render_view, calls.moved, calls.close_turn }
end

test("the wheel over a surface scrolls it in the kernel, with no call into Lua", function()
  shown("surface_keys")
  T.input({})
  local x, y = cell_of("line 1 ")
  T.input({ mouse("scroll_down", x, y) })
  local calls = T.input({ mouse("scroll_down", x, y) })
  eq(lua_calls(calls), { 0, 0, 0, 0, 0, 0 }, "the calls into Lua")
  eq({ cell_of("line 7 ") }, { x, y }, "three lines a notch")
end)

test("a press on a box of a surface puts the cursor on it and calls on_box of the view once", function()
  shown("surface_boxes")
  heard = {}
  T.input({})
  local x, y = cell_of("line 3 ")
  local calls = T.input({ mouse("down", x, y), mouse("up", x, y) })
  eq(
    { calls.mouse, calls.box_press, api.surface_cursor(L.current().id), heard },
    { 0, 1, 3, { { 3, "down" } } },
    "one call"
  )
end)

test("a drag after a press on a box of a surface calls on_box for each move", function()
  shown("surface_boxes")
  heard = {}
  T.input({})
  local x, y = cell_of("line 2 ")
  local calls =
    T.input({ mouse("down", x, y), mouse("drag", x, y + 2), mouse("drag", x + 30, y + 2), mouse("up", x, y) })
  eq(
    { calls.mouse, calls.box_press, heard },
    { 0, 3, { { 2, "down" }, { 4, "drag" }, { false, "drag" } } },
    "the calls"
  )
end)

test("a view of a surface with on_mouse gets each event of the mouse", function()
  shown("surface_own_mouse")
  heard = {}
  T.input({})
  local x, y = cell_of("line 3 ")
  local calls = T.input({ mouse("down", x, y), mouse("up", x, y), mouse("scroll_down", x, y) })
  eq(
    { calls.mouse, calls.box_press, heard },
    { 3, 0, { { false, "down" }, { false, "up" }, { false, "scroll_down" } } },
    "the calls"
  )
end)

test("a listener of mouse hears an event over a surface that the kernel took", function()
  shown("surface_keys")
  T.input({})
  local kinds = {}
  local id = paw.on("mouse", function(e) kinds[#kinds + 1] = e.kind end)
  T.after(function() paw.off(id) end)
  local x, y = cell_of("line 2 ")
  local calls = T.input({ mouse("scroll_down", x, y) })
  eq({ calls.mouse, kinds }, { 0, { "scroll_down" } }, "the kernel took it, and the listener heard it")
end)

test("a wheel with Ctrl or Shift goes to Lua, and a plain wheel stays in the kernel", function()
  local rows = { { "", 0, "plain" }, { "C", 1, "Ctrl" }, { "S", 1, "Shift" }, { "A", 0, "Alt" } }
  for _, row in ipairs(rows) do
    shown("surface_keys")
    T.input({})
    local x, y = cell_of("line 1 ")
    local calls = T.input({ mouse("scroll_down", x, y, row[1]) })
    eq(calls.mouse, row[2], "the calls of Lua for a wheel with " .. row[3])
  end
end)

test("the kernel takes no mouse while a gate is shut", function()
  local function by_heap()
    local cap, ballast = paw.opt.lua_memory, {}
    T.after(function()
      ballast[1] = nil
      collectgarbage("collect")
      paw.opt.lua_memory = cap
    end)
    collectgarbage("collect")
    paw.opt.lua_memory = math.ceil(2 * collectgarbage("count") / 1024) + 12
    ballast[1] = string.rep("x", paw.opt.lua_memory * 1024 * 1024)
    eq(#ballast[1], paw.opt.lua_memory * 1024 * 1024, "the ballast is in the heap")
    return function()
      ballast[1] = nil
      collectgarbage("collect")
      paw.opt.lua_memory = cap
    end
  end
  local rows = {
    { "a command line takes the keys", function() T.input(":") end, function() T.input("<Esc>") end, 1 },
    { "a key waits in the kernel", function() T.input("g") end, function() T.input("<Esc>") end, 1 },
    { "the Lua heap is full", by_heap, function(release) release() end, 0, false },
    { "nothing shuts a gate", function() end, function() end, 0, true },
  }
  for _, row in ipairs(rows) do
    shown("surface_keys")
    T.input({})
    local x, y = cell_of("line 1 ")
    local release = row[2]()
    T.input({})
    local calls = T.input({ mouse("scroll_down", x, y) })
    local _, moved = cell_of("line 1 ")
    eq(calls.mouse, row[4], "the calls of Lua: " .. row[1])
    if row[5] ~= nil then eq(moved ~= y, row[5], "the kernel scrolled: " .. row[1]) end
    row[3](release)
  end
end)

test("a press on a surface of a window without the keyboard calls Lua once", function()
  shown("surface_keys")
  L.restore({ { layout = { dir = "h", L.leaf("surface_keys"), L.leaf("arrange") } } })
  paw.ui.focus("arrange")
  T.input({})
  local x, y = cell_of("line 3 ")
  local calls = T.input({ mouse("down", x, y), mouse("up", x, y) })
  eq({ calls.mouse, calls.box_press }, { 0, 1 }, "one call of box_press, and none of the mouse")
end)

test("a press after a lost release is judged again, and the focus lost lets the press go", function()
  shown("surface_boxes")
  heard = {}
  T.input({})
  local x, y = cell_of("line 3 ")
  T.input({ mouse("down", x, y) })
  local calls = T.input({ mouse("down", x, y + 1) })
  eq({ calls.box_press, heard }, { 1, { { 3, "down" }, { 4, "down" } } }, "the second press called the view")
  heard = {}
  T.input({ { kind = "focus_lost" } })
  calls = T.input({ mouse("drag", x, y + 1) })
  eq({ calls.box_press, calls.mouse, heard }, { 0, 1, {} }, "a drag after the focus was lost goes to Lua")
end)

test("a release gives the pointer back, so a move after it puts the hover on a box", function()
  shown("surface_keys")
  T.input({})
  local x, y = cell_of("line 2 ")
  local function row() return api.ui_screen_snapshot().cells[y + 1] end
  T.input({ mouse("down", x, y), mouse("up", x, y) })
  local plain = row()
  T.input({ mouse("move", x, y) })
  eq(row() ~= plain, true, "the hover shows after the release")
end)

test("the hover over a selected box of a surface keeps the style of the selection", function()
  shown("surface_keys")
  local win = L.current().id
  T.input({})
  local x, y = cell_of("line 2 ")
  local function row() return api.ui_screen_snapshot().cells[y + 1] end
  api.surface_select(win, { 2 })
  T.input({})
  local selected = row()
  T.input({ mouse("move", x, y) })
  local both = row()
  api.surface_select(win, {})
  T.input({})
  local hovered = row()
  eq(
    { both ~= selected, both ~= hovered },
    { true, true },
    "the hover adds its underline to the background of the selection"
  )
end)

--- The calls of `animate` of the view `surface_anim`: their count, the
--- processor time that each takes on the fake clock, and the turns of an
--- empty loop in each.
local anim = { calls = 0, cost = {}, spin = 0, clock = 0 }

paw.ui.view("surface_anim", {
  title = "Anim",
  surface = function() return page("anim", 3) end,
  animate = function(_, ctx)
    anim.calls, anim.t = anim.calls + 1, ctx.t
    anim.clock = anim.clock + (anim.cost[anim.calls] or 0)
    for _ = 1, anim.spin do
    end
    return { run("dot", 0, 2, "*") }
  end,
})

--- The view `surface_anim` in the layout `layout` (alone if not given),
--- animated at 60 frames a second, on the fake processor clock of `anim`.
local function animated(layout)
  shown("surface_anim")
  if layout then L.restore({ { layout = layout } }) end
  anim.calls, anim.cost, anim.spin, anim.clock, anim.t = 0, {}, 0, 0, nil
  local cpu = paw.surface.cpu_ms
  paw.surface.cpu_ms = function() return anim.clock end
  T.after(function()
    paw.surface.cpu_ms = cpu
    paw.surface.animate("surface_anim", { fps = 0 })
  end)
  T.input({})
  eq(paw.surface.animate("surface_anim", { fps = 60 }), true, "the animation starts")
end

paw.ui.view("surface_cover", { title = "Cover", render = function() end })

test("an animated surface draws its layer, and a window of it under a float gets no call", function()
  local middle = { dir = "v", L.leaf("arrange"), L.leaf("surface_anim", { size = 4 }), L.leaf("arrange") }
  local got = {}
  for _, covered in ipairs({ false, true }) do
    animated(not covered and "surface_anim" or { dir = "h", L.leaf("arrange"), middle, L.leaf("arrange") })
    if covered then
      paw.ui.open("surface_cover", { width = 200, height = 200 })
      T.after(function() paw.ui.close() end)
      T.input({})
    end
    local calls = api.ui_ticks(30)
    local drawn = table.concat(api.ui_screen_snapshot().text, "\n"):find("*ine 2", 1, true) ~= nil
    got[#got + 1] = { calls.animate > 0, drawn, calls.animate > 0 and type(anim.t) }
  end
  eq(got, { { true, true, "number" }, { false, false, false } }, "shown, then under a float")
end)

test("the strikes of an animated surface over its budget skip its frames, then stop it", function()
  local rows = {
    { "one call over the budget", { 10 }, 5, nil },
    { "three calls over the budget", { 10, 10, 10 }, 3, "three frames of thirty" },
    { "a call over four times the budget", { 20 }, 1, "four times" },
  }
  for _, row in ipairs(rows) do
    animated()
    anim.cost = row[2]
    api.ui_ticks(5)
    local message = api.message_shown()
    local said = message and message.text:match(row[4] or "^$") ~= nil or false
    eq({ anim.calls, said or (row[4] == nil and message == nil) }, { row[3], true }, row[1])
  end
end)

test("a runaway animation of a surface stops at once with a message", function()
  animated()
  paw.surface.cpu_ms = api.cpu_ms
  paw.opt.animate_ms = 1
  anim.spin = 1e12
  api.ui_ticks(5)
  eq(
    { anim.calls, (api.message_shown() or {}).text },
    { 1, "the animation of surface_anim stopped: a frame ran over four times paw.opt.animate_ms" },
    "one call, then the stop"
  )
end)

test("paw.surface.animate refuses an animation when no time limit holds it", function()
  shown("surface_anim")
  local limit, budget = paw.opt.lua_limit, paw.opt.animate_ms
  T.after(function()
    paw.opt.lua_limit, paw.opt.animate_ms = limit, budget
  end)
  for _, ms in ipairs({ 4, 0 }) do
    paw.opt.animate_ms, paw.opt.lua_limit = ms, 0
    local ok, err = paw.surface.animate("surface_anim", { fps = 60 })
    eq(
      { ok, err },
      { false, "paw.surface.animate: no time limit holds an animation: paw.opt.lua_limit is 0" },
      "the refusal with animate_ms " .. ms
    )
  end
  paw.opt.animate_ms, paw.opt.lua_limit = 4, limit
  eq(paw.surface.animate("surface_anim", { fps = 0 }), true, "fps 0 stops with no limit check")
end)

test("a frame of an animation when the time limit is off stops the animation with a message", function()
  animated()
  local limit = paw.opt.lua_limit
  T.after(function() paw.opt.lua_limit = limit end)
  paw.opt.lua_limit = 0
  anim.spin = 1e12
  api.ui_ticks(3)
  eq(
    { anim.calls, (api.message_shown() or {}).text },
    { 0, "the animation of surface_anim stopped: no time limit holds the animation: paw.opt.lua_limit is 0" },
    "no call, then the stop"
  )
end)

test("a listener of surface.cursor hears where the cursor of a surface went, once a turn", function()
  shown("surface_keys")
  local win = L.current().id
  local heard_at = {}
  local id = paw.on("surface.cursor", function(e) heard_at[#heard_at + 1] = { e.window, e.id } end)
  T.after(function() paw.off(id) end)
  T.input("3j")
  eq(heard_at, { { win, 4 } }, "one event")
end)
