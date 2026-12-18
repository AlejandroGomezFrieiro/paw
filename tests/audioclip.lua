local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local TPQ = paw.timegrid.TPQ

--- The bursts of `bursts_file`: from and to in samples at 48 kHz, and the level.
local BURSTS = { { 24000, 36000, 0.25 }, { 60000, 72000, 0.9 }, { 86400, 91200, 0.5 } }

--- A mono file of two seconds (four beats at 120 bpm): silence, a burst
--- at a quarter of full scale from 0.5 s to 0.75 s, a loud one from 1.25 s
--- to 1.5 s, and one at half of full scale from 1.8 s to 1.9 s.
local function bursts_file()
  local samples = {}
  for i = 1, 96000 do
    local level = 0
    for _, burst in ipairs(BURSTS) do
      if i > burst[1] and i <= burst[2] then level = burst[3] end
    end
    samples[i] = i % 2 == 0 and level or -level
  end
  return T.write_wav(T.scratch .. "/bursts.wav", samples, false)
end

--- A part with the clip of `bursts_file` at beat 2, three and a half
--- beats long so that the last burst is after its end, and the cursor on
--- it, and the clip opened with `<CR>` in the window of the arrange view.
local function opened()
  local parts = T.start({ parts = { { name = "drums" } }, opts = { grid = "auto" } })
  local clip = parts[1]:add_clip({ start = 2, length = 3.5, file = bursts_file(), name = "loop" })
  paw.cursor.set_part(parts[1])
  paw.cursor.set_tick(2 * TPQ)
  T.after(function() paw.ui.focus("arrange") end)
  T.keys("<CR>")
  T.screen(80, 20)
  return clip, parts[1]
end

test("<CR> on an audio clip opens it in the audio clip view, where l moves one line and $ goes to its end", function()
  local clip = opened()
  eq(paw.ui.focused, "audioclip", "the view has the keys")
  eq(paw.ui.instance("audioclip").clip_id, clip.id, "it shows the clip")
  T.keys("l")
  eq(paw.cursor.tick, 2 * TPQ + TPQ / 8, "l: one line of the grid, an eighth of a beat at the zoom that fits the clip")
  T.keys("$")
  eq(paw.cursor.tick, 5.5 * TPQ - TPQ / 8, "$: the last line of the clip, whose block ends at its end")
  T.keys("l")
  eq(paw.cursor.tick, 5.5 * TPQ - TPQ / 8, "l stays on the last line: the cursor does not leave the clip")
  T.keys("0")
  eq(paw.cursor.tick, 2 * TPQ, "0: the start of the clip")
  T.keys("zw")
  eq(paw.ui.focused, "arrange", "zw goes up to the arrange view")
end)

test("w b e ^ move over the slices of the sound: from the start of each burst to its end", function()
  local clip = opened()
  T.settle()
  eq(api.clip_slices(clip.id).measuring, false, "the onsets of the file are measured once the job ends")
  local rows = {
    { keys = "w", at = 3, what = "w: the start of the first burst, 0.5 s into the clip" },
    { keys = "w", at = 4.5, what = "w: the start of the loud burst" },
    { keys = "w", at = 4.5, what = "w stays: the last burst starts after the end of the clip" },
    { keys = "b", at = 3, what = "b: the start of the burst before" },
    {
      keys = "e",
      at = 3.5,
      near = TPQ / 100,
      what = "e: the end of the first burst, where silence starts, to a block of the overview",
    },
    { keys = "$^", at = 3, what = "^: the start of the first slice, the first sound of the clip" },
    { keys = "02w", at = 4.5, what = "a count: 2w goes two slices on" },
  }
  for _, row in ipairs(rows) do
    T.keys(row.keys)
    T.near(paw.cursor.tick, row.at * TPQ, row.near or 0, row.what)
  end
end)

test("a clip of :bounce has slices: <CR> opens it, and w goes from note to note", function()
  local parts = T.start({ engine = true, parts = { { name = "Keys" } }, opts = { grid = "auto" } })
  local keys = parts[1]
  keys:add_device("synth", { attack = 0.001, release = 0.05 })
  keys:add_clip({
    start = 0,
    length = 4,
    notes = { { pitch = 60, start = 0, length = 0.5 }, { pitch = 64, start = 2, length = 0.5 } },
  })
  paw.flush()
  api.undo_checkpoint()
  paw.cursor.set_part(keys)
  T.keys(":bounce<CR>")
  local bounced = paw.cursor.part()
  T.after(function()
    os.remove(bounced:clips()[1].file)
    paw.ui.focus("arrange")
  end)
  paw.cursor.set_tick(TPQ)
  T.keys("<CR>")
  eq(paw.ui.focused, "audioclip", "<CR> opens the bounced clip")
  T.screen(80, 20)
  T.settle()
  T.keys("w")
  T.near(paw.cursor.tick, 2 * TPQ, TPQ / 100, "w: the start of the second note")
  T.keys("b")
  T.near(paw.cursor.tick, 0, TPQ / 100, "b: the start of the first note")
end)

test(":e audioclip://loop opens the audio clip named loop in the window", function()
  local parts = T.start({ parts = { { name = "drums" } } })
  local clip = parts[1]:add_clip({ start = 2, length = 3.5, file = bursts_file(), name = "loop" })
  T.after(function() paw.ui.focus("arrange") end)
  T.keys(":e audioclip://loop<CR>")
  eq(paw.ui.focused, "audioclip", "the window shows the audio clip view")
  eq(paw.ui.instance("audioclip").clip_id, clip.id, "on the clip of that name")
end)

test("the keys of the audio clip view edit the clip at the point, each one undo step", function()
  local rows = {
    { keys = "04lS", what = "S splits at the point", read = function(c) return c:get().length end, after = 0.5 },
    {
      keys = "04l\\fi",
      what = "\\fi fades in to the point",
      read = function(c) return c:get().fade_in end,
      after = 0.5,
    },
    { keys = "3+", what = "3+ raises the gain 3 dB", read = function(c) return c:get().gain end, after = 3 },
    { keys = "<C-x>", what = "<C-x> lowers the gain 1 dB", read = function(c) return c:get().gain end, after = -1 },
  }
  local clip = opened()
  for _, row in ipairs(rows) do
    local before = row.read(clip)
    T.keys(row.keys)
    eq(row.read(clip), row.after, row.what)
    T.keys("u")
    eq(row.read(clip), before, row.what .. ", and one u undoes it")
  end
end)

test("while the hand holds the clip, S + and \\fi wait until it lets go: the grab stays one undo step", function()
  local clip = opened()
  T.keys("2lil")
  for _, keys in ipairs({ "S", "+", "\\fi" }) do
    T.keys(keys)
    eq(
      paw.ui.message.text,
      "the hand holds loop: <Esc> lets go first, <C-u> puts it back",
      keys .. " says why it waits"
    )
  end
  local c = clip:get()
  eq(string.format("%g+%g %+g %g", c.start, c.length, c.gain, c.fade_in), "2.125+3.5 +0 0", "only the grab moved it")
  T.keys("<Esc>u")
  eq(clip:get().start, 2, "one u undoes the grab")
end)

test("in visual mode + raises the gain of the range alone: a split at each edge, one undo step", function()
  local clip, part = opened()
  T.keys("04lv3l+")
  local pieces = {}
  for _, c in ipairs(part:clips()) do
    pieces[#pieces + 1] = string.format("%g+%g %+g", c.start, c.length, c.gain)
  end
  eq(table.concat(pieces, ", "), "2+0.5 +0, 2.5+0.5 +1, 3+2.5 +0", "the piece of the range has its own gain")
  eq(paw.keymap.mode, "n", "visual mode ends")
  T.keys("u")
  eq(#part:clips(), 1, "one u joins the clip again")
  eq(clip:get().length, 3.5, "as long as before")
  eq(clip:get().gain, 0, "with its gain")
end)

test("i holds the clip at the point: l moves it, <Esc> keeps the move as one undo step", function()
  local clip = opened()
  T.keys("2li")
  eq(paw.ui.instance("audioclip").hand.handle, "clip", "the hand holds the clip")
  T.keys("l")
  T.keys("l")
  eq(clip:get().start, 2.25, "two lines on, the clip moved with the point")
  T.keys("<Esc>")
  eq(paw.ui.instance("audioclip").hand, nil, "Esc lets go")
  eq(clip:get().start, 2.25, "and keeps the move")
  T.keys("u")
  eq(clip:get().start, 2, "one u undoes the whole move")
end)

test("the audio clip view draws the two halves of the sound over its scale, under the band of fades", function()
  opened()
  T.keys("4l\\fi")
  T.settle()
  T.expect_screen("bursts", 80, 20)
end)

test("while the hand holds the clip, the sound of its file outside it shows dim and z+ cuts the loud peaks", function()
  opened()
  T.keys("4l\\fi$iz+")
  T.settle()
  T.expect_screen("held", 80, 20)
end)
