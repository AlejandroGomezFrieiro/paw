-- Tests of `:clip.warp onsets`: warp markers at the hits of an audio clip
-- and the sensitivity in the adjust panel. Loaded by tests/suite.lua with
-- its helpers.
local T = ...
local test, eq, near, keys = T.test, T.eq, T.near, T.keys

local RATE = 48000

--- Eight clicks at 120 BPM, the first at 0.1 s: four loud, two 20 dB down
--- and two 33 dB down. The hits at sensitivity 0.5 (30 dB) are the first
--- six, and at 0.6 (36 dB) all eight.
local LEVELS = { 0.8, 0.8, 0.08, 0.8, 0.8, 0.08, 0.0179, 0.0179 }

local function drums()
  local s = {}
  for i = 1, RATE * 4 do
    s[i] = 0
  end
  for k, level in ipairs(LEVELS) do
    local start = math.floor((0.1 + 0.5 * (k - 1)) * RATE)
    for i = 0, RATE * 0.002 - 1 do
      local t = i / RATE
      s[start + i + 1] = level * math.cos(2 * math.pi * 3000 * t) * math.exp(-t / 0.0005)
    end
  end
  return T.write_wav(T.scratch .. "/drums.wav", s)
end

--- The clip of the drums under the cursor, in a new project.
local function drum_clip(path)
  T.start({ tempo = 120 })
  local part = paw.add_part({ name = "drums" })
  local clip = part:add_clip({ file = path or drums(), start = 0, length = 8 })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(1)
  paw.api.undo_checkpoint()
  return clip
end

local function beats(clip)
  local out = {}
  for _, marker in ipairs(clip.warp or {}) do
    out[#out + 1] = marker.beat
  end
  return out
end

local function states() return #paw.api.undo_tree().states end

local function last_message() return paw.ui.messages()[#paw.ui.messages()].text end

--- Type the command and wait for the measurement and the markers.
local function run_onsets(clip, line)
  keys(":" .. line .. "<CR>")
  T.advance_until(function() return #(clip.warp or {}) > 0 end, "the markers of the hits", 2000)
end

test("clip.warp onsets puts a marker at each hit, and u takes all of them off in one step", function()
  local clip = drum_clip()
  local before = states()
  run_onsets(clip, "clip.warp onsets 1")
  local got = beats(clip)
  eq(#got, 8, "one marker for each hit")
  for k = 1, 8 do
    near(got[k], 0.2 + (k - 1), 0.005, "the hit " .. k .. " at its beat")
  end
  eq(last_message(), "8 warp markers at the hits of " .. clip.name .. " (sensitivity 1)", "the message gives the count")
  eq(states(), before + 1, "one undo step")
  keys("u")
  eq(#(clip.warp or {}), 0, "u takes off all of them")
end)

test(
  "the adjust panel changes the sensitivity of clip.warp onsets from the kept hits, and Esc keeps the result",
  function()
    local clip = drum_clip()
    local before = states()
    run_onsets(clip, "clip.warp onsets")
    eq(#clip.warp, 6, "the default sensitivity finds the hits down to 30 dB")
    local runs = 0
    local id = paw.on("command.post", function(e)
      if e.name == "clip.warp" then runs = runs + 1 end
    end)
    T.after(function() paw.off(id) end)
    keys("<Space>.+")
    T.advance_until(function() return #clip.warp == 8 end, "the markers of the higher sensitivity", 1000)
    eq(runs, 1, "one run of the command, with no new measurement")
    eq(states(), before + 1, "the whole command is one undo step")
    keys("-")
    T.advance_until(function() return #clip.warp == 6 end, "the markers of the lower sensitivity", 1000)
    keys("+<Esc>")
    eq(#clip.warp, 8, "Esc runs the change that waits")
    eq(paw.ui.focused ~= "adjust", true, "and closes the panel")
    keys("u")
    eq(#(clip.warp or {}), 0, "u takes off the markers of all the changes")
  end
)

test("a count in the adjust panel multiplies the step of the sensitivity", function()
  local clip = drum_clip()
  run_onsets(clip, "clip.warp onsets 0.2")
  eq(#clip.warp, 4, "the four loud hits at 0.2")
  keys("<Space>.4+")
  T.advance_until(function() return #clip.warp == 8 end, "the markers of sensitivity 0.6", 1000)
  eq(last_message(), "8 warp markers at the hits of " .. clip.name .. " (sensitivity 0.6)", "4+ is 0.4 more")
  keys("<Esc>")
end)

test("K on the clip says how many warp markers it has and the sensitivity that placed them", function()
  local clip = drum_clip()
  keys("K")
  eq(T.hover_text():find("warp marker", 1, true), nil, "none to tell before")
  keys("<Esc>")
  run_onsets(clip, "clip.warp onsets")
  keys("K")
  eq(T.hover_text():find("6 warp markers, from the hits at sensitivity 0.5", 1, true) ~= nil, true, T.hover_text())
  keys("<Esc>")
  paw.stretch.warp_add(clip.id, 7.5)
  keys("K")
  eq(T.hover_text():find("7 warp markers, from the hits at sensitivity 0.5", 1, true) ~= nil, true, T.hover_text())
end)

test("clip.warp onsets says when a clip has no hits and when the sensitivity is out of range", function()
  local silent = {}
  for i = 1, RATE * 2 do
    silent[i] = 0
  end
  local clip = drum_clip(T.write_wav(T.scratch .. "/silence.wav", silent))
  local rows = {
    { line = "clip.warp onsets", says = clip.name .. " has no hits to put markers at" },
    { line = "clip.warp onsets 3", says = "the sensitivity goes from 0 to 1, not 3" },
  }
  for _, row in ipairs(rows) do
    keys(":" .. row.line .. "<CR>")
    T.advance_until(function() return last_message() == row.says end, row.says, 2000)
  end
  eq(#(clip.warp or {}), 0, "no marker")
end)

test("a second clip.warp onsets adds no marker and says that the hits have markers", function()
  local clip = drum_clip()
  run_onsets(clip, "clip.warp onsets")
  keys(":clip.warp onsets<CR>")
  eq(last_message(), "the hits of " .. clip.name .. " have warp markers already", "the message")
  eq(#clip.warp, 6, "the markers stay")
end)
