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
  eq(T.input("gg"), first, "the counts of gg")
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

test("visual mode gives Lua no event with no listener, and one a turn to a listener of selection.changed", function()
  two_parts()
  eq(T.input("vjj<Esc>").events, 0, "v j j Esc with no listener")
  local heard = {}
  local handle = paw.on("selection.changed", function(change) heard[#heard + 1] = change end)
  T.after(function() paw.off(handle) end)
  eq(T.input("vj<Esc>").events, 3, "v, j and Esc with a listener")
  eq({ heard[1].count, heard[1].family, heard[1].view }, { 1, "ranges", "arrange" }, "v opened a set of ranges")
  eq({ heard[3].count, heard[3].family }, { 0, nil }, "Esc closed it")
end)

test("u after a selection undoes the last edit and not the selection", function()
  local part = T.three_clips()
  T.input("x")
  T.input("vl<Esc>")
  T.input("u")
  eq(#part:clips(), 3, "u undid the delete")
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
