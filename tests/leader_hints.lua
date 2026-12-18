-- The leader's list of keys in every view, Space Space to play, ghost examples in an empty popover,
-- panes that keep the arrange view its share, `,p` with no clip open, and
-- help that lands on a one-line entry for a key. Loaded by tests/suite.lua.
local T = ...
local advance = T.advance
local test, eq, fresh = T.test, T.eq, T.fresh
local paw = require("paw")
local api = paw.api
local L = paw.layout

local initial = L.capture()

--- A clip open as notation, the cursor in it.
local function song()
  fresh()
  while paw.ui.float do
    paw.ui.close()
  end
  -- A view another test left in a window of its own is not drawn in the terminal.
  for name in pairs(paw.canvas.open_views) do
    paw.canvas.close(name)
  end
  L.restore(initial)
  local view = T.extension("notation")
  local part = paw.add_part({ name = "Lead" })
  part:add_device("synth")
  local notes = {}
  for i, p in ipairs({ 60, 62, 64, 65 }) do
    notes[i] = { pitch = p, start = i - 1, length = 1, velocity = 80 }
  end
  local clip = part:add_clip({ start = 0, length = 4, name = "tune", notes = notes })
  paw.flush()
  paw.keymap.set_mode("n")
  view:edit(clip)
  return view
end

local function rows_with(text)
  local rows = {}
  for i, line in ipairs(api.ui_snapshot(140, 40)) do
    if line:find(text, 1, true) then rows[#rows + 1] = i end
  end
  return rows
end

test("leader: Space Space plays and stops at once, and Space alone lists the leader keys", function()
  fresh()
  paw.ui.focus("arrange")
  local hints, wait = paw.opt.hint_delay, paw.opt.timeoutlen
  T.after(function()
    paw.opt.hint_delay, paw.opt.timeoutlen = hints, wait
    paw.keymap.feed("<Esc>")
    paw.transport.stop()
  end)
  paw.opt.hint_delay, paw.opt.timeoutlen = 20, 10000
  paw.keymap.feed("<Space>")
  eq(paw.transport.playing, false, "one Space only waits")
  advance(100)
  eq(paw.keymap.pending(), "<Space>", "still waiting, the list is on")
  eq(T.hint_of("m") ~= nil and T.hint_of("<Space>") ~= nil, true, "the list has the mix and play")
  eq(T.hint_of("e"), "+export", "and the export domain")
  eq(T.hint_of("w"), "+workspaces", "and the workspaces")
  paw.keymap.feed("<Space>")
  eq(paw.transport.playing, true, "the second Space plays at once, with no wait")
  eq(paw.keymap.pending(), "", "nothing is left half typed")
  paw.keymap.feed("<Space><Space>")
  eq(paw.transport.playing, false, "and stops")
end)

test(
  "leader: in the notation view the local leader lists the popovers by name, and the leader the global keys",
  function()
    local view = song()
    local hints, wait = paw.opt.hint_delay, paw.opt.timeoutlen
    T.after(function()
      paw.opt.hint_delay, paw.opt.timeoutlen = hints, wait
      paw.keymap.feed("<Esc>")
    end)
    paw.opt.hint_delay, paw.opt.timeoutlen = 20, 100
    paw.keymap.feed("<localleader>")
    advance(400)
    eq(paw.keymap.pending(), paw.opt.localleader, "still waiting, the list is on")
    for _, key in ipairs({ "d", "t", "k", "m", "q", "l" }) do
      eq(
        (T.hint_of(key) or ""):match("^Popover: %a+") ~= nil,
        true,
        paw.opt.localleader .. key .. " is listed as a popover"
      )
    end
    eq(T.hint_of("d"):match("^Popover: dynamics") ~= nil, true, "with its name")
    paw.keymap.feed("<Esc>")
    eq(paw.keymap.pending(), "", "Escape drops it")
    -- The leader is the global one here: no popover on it.
    paw.keymap.feed("<Space>")
    advance(400)
    eq((T.hint_of("d") or ""):match("^Popover") == nil, true, "Space d is not a popover")
    eq(T.hint_of("m") ~= nil, true, "and the mix is on it")
    paw.keymap.feed("<Esc>")
    T.after(function() paw.ui.hide("mixer") end)
    paw.keymap.feed("<Space>mm")
    eq(paw.ui.visible("mixer"), true, "Space mm is the mixer in the notation view, as everywhere")
    eq(view.popover.active(), false, "and no popover opened")
  end
)

test("leader: , and ; repeat the last f the other way and the same way, at once", function()
  local view = song()
  local wait = paw.opt.timeoutlen
  T.after(function() paw.opt.timeoutlen = wait end)
  paw.opt.timeoutlen = 10000
  view:set(nil, 0)
  paw.keymap.feed("fe")
  local at_e = view.beat
  view:set(nil, 3)
  paw.keymap.feed(",")
  eq(paw.keymap.pending(), "", ", does not wait")
  eq(view.beat, at_e, ", goes back to the E")
  view:set(nil, 0)
  paw.keymap.feed(";")
  eq(view.beat, at_e, "; goes on to it")
end)

test("leader: a leader set in init.lua moves every key on it", function()
  fresh()
  paw.ui.focus("arrange")
  local leader = paw.opt.leader
  T.after(function()
    paw.opt.leader = leader
    paw.ui.hide("mixer")
  end)
  paw.ui.hide("mixer")
  paw.opt.leader = ","
  paw.keymap.feed(",mm")
  eq(paw.ui.visible("mixer"), true, ",mm is the mixer")
  paw.keymap.feed(",<Space>")
  eq(paw.transport.playing, true, ", Space plays")
  paw.keymap.feed(",<Space>")
end)

test("popover: an empty prompt shows examples, Tab fills the line, and it sits under the staff", function()
  song()
  local wait = paw.opt.timeoutlen
  T.after(function() paw.opt.timeoutlen = wait end)
  paw.opt.timeoutlen = 20
  paw.keymap.feed("<localleader>d")
  advance(150)
  eq(#rows_with("pp p mp mf f ff  mp<f  sfz") > 0, true, "dynamics examples")
  paw.keymap.feed("<Tab>")
  eq(#rows_with("pp p mp mf f ff  mp<f  sfz"), 0, "gone once the line has text")
  paw.keymap.feed("<Esc>")
  for key, ghost in pairs({
    t = "Allegro q=132  rit.  a tempo",
    k = "Eb  f#m  D dorian",
    m = "6/8  3+3+2/8",
    q = "Cmaj7  G/B  N.C.",
    l = "syllables, Space next, - hyphen",
  }) do
    paw.keymap.feed("<localleader>" .. key)
    -- An extension's longer mapping (the pattern's `,t…`) makes the popover wait out `timeoutlen`.
    advance(150)
    eq(#rows_with(ghost) > 0, true, "," .. key .. " shows " .. ghost .. " on\n" .. T.screen(140, 40))
    paw.keymap.feed("<Esc>")
  end
  paw.keymap.feed("<localleader>tAllegro q=132")
  eq(
    #rows_with("Allegro") >= 2,
    true,
    "the popover sits under the staff: the mark and the prompt are both on the screen"
  )
  paw.keymap.feed("<Esc>")
end)

test("panes: the arrange view keeps two fifths of a column with a roll, notation, quickfix and a curve", function()
  fresh()
  local tree = {
    dir = "v",
    L.leaf("arrange"),
    L.leaf("pianoroll", { weight = 2 }),
    L.leaf("notation", { weight = 2 }),
    L.leaf("qflist", { size = 10 }),
    L.leaf("curve", { size = 8 }),
  }
  local rects = paw.ui.place(tree, 0, 0, 100, 60)
  local arrange
  for _, r in ipairs(rects) do
    if r.name == "arrange" then arrange = r end
  end
  eq(arrange.h >= 24, true, "arrange has at least 24 of 60 rows, got " .. arrange.h)
  local sum = 0
  for _, r in ipairs(rects) do
    sum = sum + r.h
  end
  eq(sum, 60, "and the rows add up")
end)

test("roll.toggle: with no clip open it opens the clip under the cursor, or says there is none", function()
  fresh()
  paw.ui.hide("pianoroll")
  paw.ui.focus("arrange")
  local before = api.json_encode(paw.ui.arrange())
  paw.commands.exec("roll.toggle")
  eq(paw.ui.visible("pianoroll"), false, "no pane opened")
  eq(api.json_encode(paw.ui.arrange()), before, "the layout is as it was")
  eq((paw.ui.message and paw.ui.message.text or ""):match("no clip") ~= nil, true, "the message line says so")
  local part = paw.add_part({ name = "Lead" })
  part:add_clip({
    start = 0,
    length = 4,
    name = "tune",
    notes = { { pitch = 60, start = 0, length = 1, velocity = 80 } },
  })
  paw.flush()
  paw.cursor.set_part(part)
  paw.cursor.set_beat(1)
  paw.commands.exec("roll.toggle")
  eq(paw.ui.visible("pianoroll"), true, "with a clip under the cursor the roll is shown")
  eq(paw.ui.views:get("pianoroll"):clip() ~= nil, true, "on that clip")
  paw.commands.exec("roll.toggle")
  eq(paw.ui.visible("pianoroll"), false, "and again hides it")
end)

test("help: a key's entry is its row in the key table, and the help split takes half the screen", function()
  fresh()
  local initial = L.capture()
  T.after(function()
    for _, buf in ipairs(L.buffers_list()) do
      if buf.type == "textbuf" then L.buf_delete(buf) end
    end
    L.restore(initial)
    paw.ui.focus("arrange")
  end)
  paw.help.open("gL")
  local _, buf, t, s = paw.textbuf.here()
  eq(buf.name, "help://keys.md", "the key table's page")
  eq(t:line(s.row):match("^%s*|") ~= nil or t:line(s.row):match("gL") ~= nil, true, "on a line that names the key")
  eq(#t:line(s.row) < 120, true, "a one-line entry, not a paragraph")
  local _, height = paw.ui.size()
  for _, r in ipairs(paw.ui.arrange()) do
    if r.name == "textbuf" then
      eq(r.h >= math.floor(height / 2) - 1, true, "help has about half of " .. height .. ", got " .. r.h)
    end
  end
end)

test("the welcome page and the empty roll name the right keys", function()
  T.start({ engine = true, hide = { "pianoroll", "mixer", "devices" } })
  local lines = T.screen(140, 44)
  eq(
    lines:find("i<CR>%s+enter notes") ~= nil,
    true,
    "`i` `<CR>` enters notes (`I` in the arrange view chooses the input)"
  )
  paw.ui.show("pianoroll")
  local text = T.screen(140, 44)
  local at = text:find("press <CR>", 1, true)
  eq(at ~= nil, true, "the roll asks for <CR> after a space: " .. (text:match("press%S*") or "nothing"))
  paw.ui.hide("pianoroll")
end)

test("a named group shows its name in the hints, and an unnamed one how many keys it holds", function()
  T.start()
  paw.opt.hint_delay = 0
  paw.keymap.set("<leader>yq1", "noop", { desc = "one" })
  paw.keymap.set("<leader>yq2", "noop", { desc = "two" })
  -- The name of a group is no function of a test file: the runner does not
  -- take it away, and the key rule's check of named groups would find it.
  T.after(function()
    paw.keymap.del("<leader>yq1")
    paw.keymap.del("<leader>yq2")
    paw.keymap.group_registry:remove("global <leader>y")
  end)
  paw.keymap.feed("<leader>")
  eq(T.hint_of("y"), "+2 more", "counted until it has a name")
  paw.keymap.feed("<Esc>")
  paw.keymap.group("<leader>y", "test group")
  paw.keymap.feed("<leader>")
  eq(T.hint_of("y"), "+test group", "named")
  paw.keymap.feed("<Esc>")
  paw.keymap.feed("<leader>a")
  eq(T.hint_of("l"), "Choose what to automate, and show its lane", "the keys inside still say what they do")
  paw.keymap.feed("<Esc><leader>")
  eq(T.hint_of("a"), "+automation", "the built-in groups have names")
  eq(T.hint_of("c"), "+clip", "for what the prefix holds in this view")
  paw.keymap.feed("<Esc>")
end)
