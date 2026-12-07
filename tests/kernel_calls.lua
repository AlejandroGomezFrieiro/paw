local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local function two_parts() return T.start({ parts = { { name = "A" }, { name = "B" } } }) end

local function song()
  return T.start({
    parts = {
      { name = "A", clips = { { name = "one", start = 4, length = 4 }, { name = "two", start = 12, length = 2 } } },
      { name = "B" },
      { name = "C" },
    },
  })
end

test("the motions of the arrange view run in the kernel with no call of the key", function()
  song()
  local calls = T.input("jkwbGgg")
  eq(calls.key, 0, "no key went to Lua")
  eq(calls.events, 0, "a motion changes no data")
  eq(paw.cursor.part().name, "A", "gg went back to the first part")
end)

test("a key that the kernel takes moves the cursor as its command does", function()
  local TPQ = paw.timegrid.TPQ
  for _, case in ipairs({
    { "2j", "C", 0 },
    { "jjk", "B", 0 },
    { "w", "A", 4 * TPQ },
    { "2w", "A", 12 * TPQ },
    { "3w", "A", 14 * TPQ },
    { "ww2b", "A", 0 },
    { "G", "C", 0 },
    { "2G", "B", 0 },
    { "Ggg", "A", 0 },
    { "3gg", "C", 0 },
    { "g<Esc>j", "B", 0 },
    { "2<Esc>j", "B", 0 },
  }) do
    local parts = song()
    local calls = T.input(case[1])
    eq(
      { paw.cursor.part().name, paw.cursor.tick, #parts[1]:clips(), calls.key },
      { case[2], case[3], 2, 0 },
      "the keys " .. case[1]
    )
  end
end)

test("a count that waits in the kernel goes to the key that Lua runs", function()
  song()
  local heard = {}
  local handle = paw.on("view.scrolled", function(scroll) heard[#heard + 1] = scroll.left end)
  T.after(function() paw.off(handle) end)
  local calls = T.input("3zl")
  eq({ calls.key, heard[#heard] }, { 1, 12 }, "3zl scrolled three bars of four beats")
end)

test("a listener of key.pre makes each key a call of the key", function()
  song()
  local heard = 0
  local handle = paw.on("key.pre", function() heard = heard + 1 end)
  T.after(function() paw.off(handle) end)
  eq(T.input("jk").key, 2, "one call for each key")
  eq(heard, 2, "the listener heard each key")
end)

test("a jump that the kernel runs goes on the jump list", function()
  song()
  T.input("G")
  eq(paw.cursor.part().name, "C", "G went to the last part")
  T.input("<C-o>")
  eq(paw.cursor.part().name, "A", "<C-o> went back to where G jumped from")
end)

test("a key that waits in the kernel draws the keys that can follow it when the hint is due", function()
  song()
  local redraw, asked = api.ui_redraw, 0
  T.after(function() api.ui_redraw = redraw end)
  api.ui_redraw = function()
    asked = asked + 1
    redraw()
  end
  T.input("g")
  api.ui_redraw = redraw
  T.advance(paw.opt.hint_delay)
  eq({ paw.keymap.pending(), asked }, { "g", 0 }, "g waits, and the hint is not due yet")
  T.advance(2)
  eq(asked, 1, "the kernel asked for one frame when the hint is due")
  eq(T.screen():find("First part", 1, true) ~= nil, true, "the frame lists gg")
end)

test("a key after a key of Lua in the same turn goes to Lua", function()
  song()
  T.input("dj", { one_turn = true })
  eq({ #api.part_list(), paw.cursor.part().name, paw.keymap.pending() }, { 1, "C", "" }, "dj deleted A and B")
end)

test("a key of the user wins over the key of an extension that loads after it", function()
  local dir = T.scratch .. "/keyorigin"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/init.lua", 'paw.keymap.set("<F8>", function() paw.notify("extension") end)')
  local said
  paw.keymap.set("<F8>", function() said = "user" end)
  T.after(function() paw.keymap.del("<F8>") end)
  eq(paw.ext.load(dir).ok, true, "the extension loaded")
  T.after(function() paw.ext.unload("keyorigin") end)
  song()
  T.input("<F8>")
  eq(said, "user", "the key of the user ran")
end)

test("an edit typed through the kernel's input gives its change events to Lua and makes one undo step", function()
  local part = T.three_clips()
  local calls = T.input("x")
  eq(#part:clips(), 2, "x deleted the clip at the cursor")
  eq(calls.events, 3, "Lua took the change events of the edit")
  T.input("u")
  eq(#part:clips(), 3, "one u undoes it")
end)

test("a key after a click in the same turn goes to Lua", function()
  T.start({ parts = { { name = "A" }, { name = "B" } }, opts = { mouse = true } })
  T.after(function() require("paw.menu").close(0) end)
  T.input({})
  local a = paw.cursor.part()
  local y
  for _, row in ipairs(paw.ui.views:get("arrange").geometry.layout.rows) do
    if row.id == a.id and row.kind == "part" then y = row.y + 1 end
  end
  local right = { kind = "down", button = "right", x = 3, y = y }
  local calls = T.input({ right, { kind = "up", button = "right", x = 3, y = y }, "j" }, { one_turn = true })
  eq({ calls.key, paw.cursor.part().name }, { 1, "A" }, "j went to the menu that the click opened")
  eq(T.screen():find("Bounce to audio", 1, true) ~= nil, true, "the menu of the part is open")
end)

test("a key gives the same counts after an earlier frame of another view with live parts", function()
  for _, case in ipairs({
    {
      "arrange",
      { 0, 1, 1 },
      "the kernel takes both keys: g waits and draws only the live parts, gg draws the whole frame",
    },
    { "mixer", { 2, 1, 1 }, "Lua takes both keys in the mixer" },
  }) do
    local view, want, what = case[1], case[2], case[3]
    two_parts()
    paw.ui.focus(view)
    T.input("gg")
    local first = T.input("gg")
    paw.ui.focus(view == "mixer" and "arrange" or "mixer")
    T.input("l")
    two_parts()
    paw.ui.focus(view)
    local again = T.input("gg")
    again.cursor_reads, again.scroll_reads, again.zoom_reads = first.cursor_reads, first.scroll_reads, first.zoom_reads
    eq(
      again,
      first,
      "the counts of the calls of gg in the " .. view .. ": the reads depend on the copy of the view state"
    )
    eq({ first.key, first.render, first.render_live }, want, what)
  end
end)

test("a key typed inside a turn is an error", function()
  two_parts()
  paw.keymap.set("<F9>", function() api.input_keys({ "j" }) end)
  T.after(function() paw.keymap.del("<F9>") end)
  T.expect_error("between turns")
  T.input("<F9>")
  eq(paw.cursor.part().name, "A", "the cursor did not move")
end)

test("a move gives Lua no event with no listener, and one event to a listener of cursor.moved", function()
  local parts = two_parts()
  eq(T.input("j").events, 0, "j with no listener")
  local heard = {}
  local handle = paw.on("cursor.moved", function(place) heard[#heard + 1] = place end)
  T.after(function() paw.off(handle) end)
  local calls = T.input("k")
  eq(calls.events, 1, "k with a listener")
  eq(#heard, 1, "the listener heard the move once")
  eq({ heard[1].part, heard[1].beat, heard[1].seat }, { parts[1].id, 0, 0 }, "where the cursor went")
  paw.off(handle)
  eq(T.input("j").events, 0, "j after the listener went")
end)

test("a scroll gives Lua no event with no listener, and one event to a listener of view.scrolled", function()
  two_parts()
  eq(T.input("zl").events, 0, "zl with no listener")
  local heard = {}
  local handle = paw.on("view.scrolled", function(scroll) heard[#heard + 1] = scroll end)
  T.after(function() paw.off(handle) end)
  eq(T.input("zl").events, 1, "zl with a listener")
  eq({ heard[1].view, heard[1].left }, { "arrange", 8 }, "the arrange view scrolled two bars from the start")
end)

test("selection.changed reaches Lua only when a listener hears it", function()
  two_parts()
  eq(T.input("vjj<Esc>").events, 0, "v j j Esc with no listener")
  local heard = {}
  local handle = paw.on("selection.changed", function(change) heard[#heard + 1] = change end)
  T.after(function() paw.off(handle) end)
  eq(T.input("vk<Esc>").events, 3, "v, k and Esc with a listener")
  eq({ heard[1].count, heard[1].family, heard[1].view }, { 1, "ranges", "arrange" }, "v opened a set of ranges")
  eq({ heard[3].count, heard[3].family }, { 0, nil }, "Esc closed it")
end)

test("u after a selection undoes the last edit", function()
  local part = T.three_clips()
  T.input("x")
  T.input("vl<Esc>")
  T.input("u")
  eq(#part:clips(), 3, "u undid the delete")
end)

test("a key that changes the scope gives Lua its event only when a listener of scope.changed exists", function()
  local parts = two_parts()
  local function next_then_up()
    T.input("ggznn")
    return { T.input("]z").events, T.input("zw").events }
  end
  local quiet = next_then_up()
  eq(quiet[2], 0, "zw with no listener")
  local heard = {}
  local handle = paw.on("scope.changed", function(scope) heard[#heard + 1] = scope end)
  T.after(function() paw.off(handle) end)
  eq(
    next_then_up(),
    { quiet[1] + 1, 1 },
    "]z and zw with a listener: one event more each, over the pan of the eager ] that z takes back"
  )
  eq(heard[2].levels[1].id, parts[2].id, "]z: the window shows the next part")
  eq(#heard[3].levels, 0, "zw: the window shows the song")
end)

test("a move of the cursor is no undo step", function()
  local part = T.three_clips()
  T.input("x")
  T.input("l")
  local beat = paw.cursor.beat
  T.input("u")
  eq(#part:clips(), 3, "u undid the delete, not the move")
  eq(paw.cursor.beat, beat, "and the cursor stayed")
end)

test("j in the arrange view reads the cursor and the scroll of the kernel at most twice each", function()
  two_parts()
  local calls = T.input("j")
  eq(paw.cursor.part().name, "B", "j moved the cursor down one part")
  eq(
    calls.cursor_reads <= 2 and calls.scroll_reads <= 2,
    true,
    ("at most 2 reads each: %d of the cursor, %d of the scroll"):format(calls.cursor_reads, calls.scroll_reads)
  )
end)

test("Lua's copy of the view state sees a change that the kernel made without it", function()
  local rows = {
    { "a change of the kernel", function() end },
    { "then a scroll through the copy", function() paw.ui.views:get("arrange").scroll = 8 end },
  }
  for _, row in ipairs(rows) do
    two_parts()
    local win = paw.layout.current()
    eq(paw.vzoom.part_rows(), nil, row[1] .. ": no zoom")
    api.view_zoom_set(win.id, { part_rows = 5 })
    T.after(function() api.view_zoom_set(win.id, {}) end)
    row[2]()
    eq(paw.vzoom.part_rows(), 5, row[1])
  end
end)
