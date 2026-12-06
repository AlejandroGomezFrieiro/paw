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

test("@a and :normal run at each member, stop at a failure, and count warnings, also through a message sink", function()
  local start_options = paw.option.snapshot()
  do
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
  end
  do
    paw.option.restore(start_options)
    local t = two_parts()
    map_mute_key()
    keys("vmwwm:normal gX<CR>")
    eq(said(), "typed `gX` at 2 clips", "")
    eq(T.layout(t), "a@0+4m b@4+4 c@8+4m", "")
    keys("u")
    eq(T.layout(t), "a@0+4 b@4+4 c@8+4", "in one undo step")
  end
  do
    paw.option.restore(start_options)
    local t = two_parts()
    paw.keymap.set("gW", function()
      api.clip_set(paw.cursor.clip().id, { muted = true })
      paw.notify("muted, and clamped", "warn")
    end, { view = "arrange", desc = "Mute and warn for the test" })
    T.after(function() paw.keymap.del("gW", { view = "arrange" }) end)
    paw.keymap.registers.a = { kind = "keys", keys = "gW" }
    T.after(function() paw.keymap.registers.a = nil end)
    keys("vmwmwm@a")
    eq(said(), "played @a at 3 clips, 3 warnings", "")
    eq(T.layout(t), "a@0+4m b@4+4m c@8+4m", "every member ran")
  end
  do
    paw.option.restore(start_options)
    T.fresh()
    local counts = paw.messages.counts
    local before = counts.warn or 0
    paw.messages.push_sink(function() end)
    T.after(function() paw.messages.pop_sink() end)
    paw.notify("taken by the sink", "warn")
    eq((counts.warn or 0) - before, 1, "the count of warnings")
    eq(paw.messages.last_text.warn, "taken by the sink", "and its text")
  end
end)

test(". repeats a change of ranges or of a set at the cursor, on each member, and refuses in another view", function()
  local start_options = paw.option.snapshot()
  do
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
  end
  do
    paw.option.restore(start_options)
    local t, u = two_parts()
    keys("vmwm")
    keys("gc")
    eq(T.layout(t), "a@0+4m b@4+4m c@8+4", "gc mutes both clips of the set")
    paw.cursor.set_part(u)
    paw.cursor.set_beat(8)
    keys(".")
    eq(T.layout(u), "d@0+4 e@4+4 f@8+4m", "only the clip under the cursor")
  end
  do
    paw.option.restore(start_options)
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
  end
  do
    paw.option.restore(start_options)
    local t = T.three_clips()
    keys("<CR>")
    local clip = paw.clip(api.clip_list(t.id)[1].id)
    keys("v4m<C-a>")
    eq(T.melody(clip), "61@0+1 62@1+1 63@2+1 64@3+1", "Ctrl-a moves the four notes up")
    keys("0v7l.")
    eq(T.melody(clip), "62@0+1 63@1+1 63@2+1 64@3+1", ". moves the notes of the range of two beats up")
    keys("u")
    eq(T.melody(clip), "61@0+1 62@1+1 63@2+1 64@3+1", "one u takes it back")
  end
  do
    paw.option.restore(start_options)
    local t = two_parts()
    keys("vmwm")
    keys("gc")
    keys("<CR>")
    eq(paw.ui.focused, "pianoroll", "the roll is open")
    keys(".")
    eq(said(), "the last change was in the arrange view: press `.` there to do it again", "the message names the view")
    eq(T.layout(t), "a@0+4m b@4+4m c@8+4", "and nothing changes")
  end
end)

test(":registers shows pieces as count and span, and p of pieces that do not fit says how many did", function()
  local start_options = paw.option.snapshot()
  do
    T.three_clips()
    keys("vemwwve")
    keys("y")
    keys(":registers<CR>")
    local screen = T.screen(120, 40)
    eq(
      screen:find("pieces  2 pieces over 12 beats, 2 clips", 1, true) ~= nil,
      true,
      "the count, the span and the clips"
    )
    keys("q")
  end
  do
    paw.option.restore(start_options)
    local _, u = two_parts()
    keys("vemj0ve")
    keys("y")
    eq(paw.keymap.getreg().pieces[2].row, 1, "the second piece is one part lower")
    paw.cursor.set_part(u)
    paw.cursor.set_beat(8)
    keys("P")
    eq(said(), "pasted 1 of 2 pieces over 4 beats: the others do not fit", "")
    eq(T.layout(u), "d@0+4 e@4+4 a@8+4", "the piece that fits")
    keys("u")
    eq(T.layout(u), "d@0+4 e@4+4 f@8+4", "one u takes it back")
  end
end)
