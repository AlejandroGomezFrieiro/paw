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

test("each key of T.input takes a turn of its own and the frame after it", function()
  two_parts()
  local calls = T.input("jk")
  eq(paw.cursor.part().name, "A", "j then k")
  eq(calls.key, 2, "two keys")
  eq(calls.close_turn, 2, "a turn for each key")
  eq(calls.render + calls.render_live, 2, "a frame after each turn")
end)

test("an edit typed through the kernel's input gives its change events to Lua and makes one undo step", function()
  local part = T.three_clips()
  local calls = T.input("x")
  eq(#part:clips(), 2, "x deleted the clip at the cursor")
  eq(calls.events > 0, true, "Lua took the change events of the edit")
  T.input("u")
  eq(#part:clips(), 3, "one u undoes it")
end)

test("a key typed inside a turn is an error", function()
  two_parts()
  paw.keymap.set("n", "<F9>", function() api.input_keys({ "j" }) end)
  T.after(function() paw.keymap.del("n", "<F9>") end)
  T.expect_error("between turns")
  T.input("<F9>")
  eq(paw.cursor.part().name, "A", "the cursor did not move")
end)
