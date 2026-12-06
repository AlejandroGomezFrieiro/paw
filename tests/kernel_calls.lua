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
