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
paw.ui.view("surface_pushed", { title = "Pushed" })

--- A layout of one window of the view `name`, with the keys, until the
--- test ends.
local function shown(name)
  T.start({})
  probe.made, probe.fail, probe.huge, probe.none = 0, nil, nil, nil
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
