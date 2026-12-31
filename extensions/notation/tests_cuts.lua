-- The drawn score of a song of several parts is the same before and after
-- its clips are cut and joined. Loaded by tests/suite.lua.
local T = ...
local test, keys = T.test, T.keys
local paw = require("paw")
local api = paw.api

local LEVELS = { "p", "mf", "f", "fp" }
local METERS = { { 3, 4 }, { 4, 4 }, { 2, 4 }, { 6, 8 } }

--- Whole numbers from a seed, the same on each machine.
local function dice(seed)
  local state = seed
  return function(from, to)
    state = (state * 1103515245 + 12345) % 2147483648
    return from + math.floor(state / 65536) % (to - from + 1)
  end
end

--- A song from a seed: the bars of a meter that changes, and parts that come
--- in at a later bar, each lower than the one before, with rests of whole bars, slurs, hairpins,
--- octave lines, levels, keys, a text and a tempo mark. Gives its parts and the beats of its barlines.
local function song(seed)
  local roll = dice(seed)
  T.fresh()
  if not paw.ext.loaded.notation then paw.ext.load("extensions/notation") end
  paw.opt.ripple = "off"
  local bars, beat, meter = {}, 0, { 4, 4 }
  for i = 1, 12 do
    if i > 1 and roll(1, 4) == 1 then
      meter = METERS[roll(1, #METERS)]
      keys(string.format(":timesig %d/%d at %d<CR>", meter[1], meter[2], i))
    end
    bars[i] = beat
    beat = beat + meter[1] * 4 / meter[2]
  end
  bars[13] = beat
  local parts = {}
  for p = 1, 3 do
    local first = p == 1 and 1 or roll(1, 5)
    local start = bars[first]
    local notes, marks, signs = {}, {}, {}
    for i = first, 12 do
      if i == first or roll(1, 3) > 1 then
        for at = bars[i], bars[i + 1] - 1 do
          notes[#notes + 1] = T.note(72 - 12 * p + roll(0, 14), at - start, 1)
        end
      end
    end
    local function mark(kind, value, from, to)
      marks[#marks + 1] =
        { id = "k" .. #marks + 1, kind = kind, value = value, at = bars[from] - start, to = to and bars[to] - start }
    end
    for i = first, 11 do
      if roll(1, 3) == 1 then mark("dynamic", LEVELS[roll(1, #LEVELS)], i) end
      if roll(1, 5) == 1 then mark("text", "dolce", i) end
      if roll(1, 6) == 1 then signs[#signs + 1] = { at = bars[i] - start, key = { fifths = roll(-3, 3) } } end
    end
    for _, span in ipairs({ { "slur" }, { "hairpin", "cresc" }, { "hairpin", "dim" }, { "line", "ottava" } }) do
      local from = roll(first, 11)
      mark(span[1], span[2], from, roll(from + 1, 12))
    end
    if p == 1 then mark("tempo", "rit.", roll(1, 6), roll(7, 12)) end
    parts[p] = paw.add_part({ name = "Part " .. p })
    parts[p]:add_clip({
      start = start,
      length = bars[13] - start,
      notes = notes,
      meta = { notation = { version = 1, marks = marks, bars = signs } },
    })
  end
  paw.flush()
  paw.keymap.set_mode("n")
  paw.ui.focus("arrange")
  api.undo_checkpoint()
  return parts, bars, roll
end

--- The full score as MusicXML, by lines, the signs of one beat sorted.
local function drawn()
  local path = T.scratch .. "/drawn.musicxml"
  require("notation.parts").musicxml(path)
  local out, signs = {}, {}
  for line in T.read_file(path):gmatch("[^\n]+") do
    if line:match("^%s*<direction ") then
      signs[#signs + 1] = line
    else
      table.sort(signs)
      for _, sign in ipairs(signs) do
        out[#out + 1] = sign
      end
      out[#out + 1], signs = line, {}
    end
  end
  return out
end

--- Fail at the first line of the score that is not as before, with its bar.
local function same_score(before, what)
  local now = drawn()
  local bar, part = "", ""
  for i = 1, math.max(#before, #now) do
    local line = before[i] or ""
    part, bar = line:match('<part id="(.-)"') or part, line:match('<measure number="(.-)"') or bar
    if before[i] ~= now[i] then
      error(string.format("%s: %s, bar %s: got %s, want %s", what, part, bar, tostring(now[i]), tostring(before[i])), 0)
    end
  end
end

for seed = 1, 6 do
  test("the score of the song of seed " .. seed .. " is the same with its clips cut at barlines", function()
    local parts, bars = song(seed)
    local before = drawn()
    for p, part in ipairs(parts) do
      for i = 2, 12 do
        if bars[i] > part:clips()[1]:get().start then
          paw.cursor.set_part(part)
          paw.cursor.set_beat(bars[i])
          keys("S")
          same_score(before, string.format("seed %d, part %d, S at bar %d", seed, p, i))
          if i % 3 > 0 then keys("u") end
        end
      end
    end
  end)

  test("the score of the song of seed " .. seed .. " is the same after a cut and a join at any beat", function()
    local parts, bars, roll = song(seed)
    local before = drawn()
    for p, part in ipairs(parts) do
      local start = part:clips()[1]:get().start
      for _ = 1, 6 do
        local beat = roll(start + 1, bars[13] - 1)
        paw.cursor.set_part(part)
        paw.cursor.set_beat(beat)
        keys("S")
        paw.cursor.set_beat(start)
        keys("J")
        same_score(before, string.format("seed %d, part %d, S and J at beat %d", seed, p, beat))
      end
    end
  end)
end
