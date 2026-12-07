local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local function two_parts() return T.start({ parts = { { name = "A" }, { name = "B" } } }) end

test("a motion typed through the kernel's input makes one call of the key and one frame", function()
  two_parts()
  local calls = T.input("j")
  eq(paw.cursor.part().name, "B", "j moved the cursor down one part")
  eq(calls.key, 1, "the key")
  eq(calls.render, 1, "the frame that the key asked for")
  eq(calls.render_live, 0, "no frame of the live parts")
  eq(calls.close_turn, 1, "the end of its turn")
  eq(calls.events, 0, "a motion changes no data")
end)

test("an edit typed through the kernel's input gives its change events to Lua and makes one undo step", function()
  local part = T.three_clips()
  local calls = T.input("x")
  eq(#part:clips(), 2, "x deleted the clip at the cursor")
  eq(calls.events, 14, "Lua took the change events of the edit")
  T.input("u")
  eq(#part:clips(), 3, "one u undoes it")
end)

test("a key gives the same counts after an earlier frame of another view with live parts", function()
  two_parts()
  T.input("gg")
  local first = T.input("gg")
  paw.ui.focus("mixer")
  T.input("l")
  two_parts()
  local again = T.input("gg")
  again.cursor_reads, again.scroll_reads, again.zoom_reads = first.cursor_reads, first.scroll_reads, first.zoom_reads
  eq(again, first, "the counts of the calls of gg: the reads depend on the copy of the view state")
  eq(
    { first.key, first.render, first.render_live },
    { 2, 1, 1 },
    "two keys: g waits and draws only the live parts, gg draws the whole frame"
  )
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
