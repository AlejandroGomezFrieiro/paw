local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local paw = require("paw")
local api = paw.api

local function said() return paw.ui.messages[#paw.ui.messages].text end

--- The part of `T.three_clips`, and a second part U below it with the
--- clips d, e and f at the same beats. The cursor is on part T at beat 0.
local function two_parts()
  local t = T.three_clips()
  local u = paw.add_part({ name = "U" })
  for i, name in ipairs({ "d", "e", "f" }) do
    u:add_clip({ name = name, start = (i - 1) * 4, length = 4 })
  end
  paw.cursor.set_part(t)
  paw.cursor.set_beat(0)
  api.undo_checkpoint()
  return t, u
end

--- A key of the arrange view, for the test, that mutes the clip at the
--- cursor, and warns with "no notes" on the clip named `b`.
local function map_mute_key()
  paw.keymap.set("gX", function()
    local clip = paw.cursor.clip()
    if clip.name == "b" then return paw.notify("no notes", "warn") end
    api.clip_set(clip.id, { muted = true })
  end, { view = "arrange", desc = "Mute for the test" })
  T.after(function() paw.keymap.del("gX", { view = "arrange" }) end)
end

test(". in normal mode puts the shape of a change of ranges at the cursor", function()
  local t, u = two_parts()
  keys("vemwwve")
  keys("gc")
  eq(T.layout(t), "a@0+4m b@4+4 c@8+4m", "gc mutes the clips of both ranges")
  keys("<Esc>j0ww")
  keys(".")
  eq(T.layout(u), "d@0+4m e@4+4 f@8+4m", "the primary member goes to the cursor, and the other keeps its offset")
  eq(T.layout(t), "a@0+4m b@4+4 c@8+4m", "the first set stays as it was")
  keys("u")
  eq(T.layout(u), "d@0+4 e@4+4 f@8+4", "one u takes back the change of .")
end)

test(". in normal mode after a change of a set of clips acts on the clip under the cursor", function()
  local t, u = two_parts()
  keys("vmwm")
  keys("gc")
  eq(T.layout(t), "a@0+4m b@4+4m c@8+4", "gc mutes both clips of the set")
  paw.cursor.set_part(u)
  paw.cursor.set_beat(8)
  keys(".")
  eq(T.layout(u), "d@0+4 e@4+4 f@8+4m", "only the clip under the cursor")
end)

test(". in visual mode does the last change on each member of the set", function()
  local t, u = two_parts()
  keys("vmwm")
  keys("gc")
  paw.cursor.set_part(u)
  paw.cursor.set_beat(0)
  keys("vmwwm.")
  eq(T.layout(u), "d@0+4m e@4+4 f@8+4m", "the change of a set acts on the set that is open")
  eq(paw.keymap.mode, "n", "and visual mode ends, as after an operator")
  keys("u")
  eq(T.layout(u), "d@0+4 e@4+4 f@8+4", "in one undo step")
  paw.cursor.set_part(t)
  paw.cursor.set_beat(4)
  keys("x")
  eq(T.layout(t), "a@0+4m c@8+4", "x deletes the clip at the cursor")
  paw.cursor.set_part(u)
  paw.cursor.set_beat(0)
  keys("vmwwm.")
  eq(said(), "repeated at 2 clips", "a change of keys runs at each member")
  eq(T.layout(u), "e@4+4", "")
  keys("u")
  eq(T.layout(u), "d@0+4 e@4+4 f@8+4", "and one u takes all of it back")
end)

test("@a in visual mode plays the macro at each member, and a run that fails stops the rest", function()
  local t = two_parts()
  map_mute_key()
  paw.keymap.registers.a = { kind = "keys", keys = "gX" }
  T.after(function() paw.keymap.registers.a = nil end)
  keys("vmwwm@a")
  eq(said(), "played @a at 2 clips", "")
  eq(T.layout(t), "a@0+4m b@4+4 c@8+4m", "at each member")
  keys("u")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "one u takes all the runs back")
  keys("0vmwmwm@a")
  eq(said(), "played @a at 1 of 3 clips: stopped at b: no notes", "from the last member to the first")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4m", "the member that ran stays changed")
  keys("u")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "")
end)

test(":'<,'>normal types the keys at each member of a set", function()
  local t = two_parts()
  map_mute_key()
  keys("vmwwm:normal gX<CR>")
  eq(said(), "typed `gX` at 2 clips", "")
  eq(T.layout(t), "a@0+4m b@4+4 c@8+4m", "")
  keys("u")
  eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "in one undo step")
end)

test(":registers shows a register of pieces as its count and span", function()
  T.three_clips()
  keys("vemwwve")
  keys("y")
  keys(":registers<CR>")
  local screen = T.screen(120, 40)
  eq(screen:find("pieces  2 pieces over 12 beats, 2 clips", 1, true) ~= nil, true, "the count, the span and the clips")
  keys("q")
end)

test(". in visual mode in the piano roll does Ctrl-a of a set again on the set that is open", function()
  local t = T.three_clips()
  keys("<CR>")
  local clip = paw.clip(api.clip_list(t.id)[1].id)
  keys("v4m<C-a>")
  eq(T.melody(clip), "61@0+1 62@1+1 63@2+1 64@3+1", "Ctrl-a moves the four notes up")
  keys("0v7l.")
  eq(T.melody(clip), "62@0+1 63@1+1 63@2+1 64@3+1", ". moves the notes of the range of two beats up")
  keys("u")
  eq(T.melody(clip), "61@0+1 62@1+1 63@2+1 64@3+1", "one u takes it back")
end)
