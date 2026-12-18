--- The keys of the audio clip view on a clip of ten minutes: the time of
--- one key with its frame, and the spread over the runs. The bound of the
--- design is well under 100 ms for each key.
---   paw --clean --no-plugins --audio null -l bench/audioclip.lua [seconds] [reps]
--- A stereo file of `seconds` (default 600) with a hit every quarter of a
--- second, one clip of all of it, and the view alone in a screen of 120 by
--- 40. The script waits for the job that measures the onsets of the file
--- first, as a user waits for the slices to show, and gives the peak of the
--- resident memory from the clip to the slices: the decode apart and the
--- job that measures the onsets, each bounded for a file of any length (as
--- in `memory.lua longclip`). Each key is one turn: the
--- key, the sync, the undo step and one frame. Prints one JSON line for
--- each key, with the median, the smallest and the largest processor time
--- of the kernel thread over `reps` runs.
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local seconds, reps = ...
seconds, reps = tonumber(seconds) or 600, tonumber(reps) or 25

--- Write a 16-bit stereo WAV file of `seconds` at 48 kHz: a hit of a
--- decaying 200 Hz tone every quarter of a second, one second at a time.
local function hits_wav(path)
  local function u32(v)
    return string.char(v % 256, math.floor(v / 256) % 256, math.floor(v / 65536) % 256, math.floor(v / 16777216))
  end
  local frames = seconds * 48000
  local f = assert(io.open(path, "wb"))
  f:write("RIFF" .. u32(36 + frames * 4) .. "WAVEfmt " .. u32(16) .. "\1\0\2\0" .. u32(48000) .. u32(192000))
  f:write("\4\0\16\0" .. "data" .. u32(frames * 4))
  local second = {}
  for i = 0, 47999 do
    local t = (i % 12000) / 48000
    local s = math.floor(math.sin(t * 2 * math.pi * 200) * math.exp(-t * 30) * 20000) % 65536
    local frame = string.char(s % 256, math.floor(s / 256))
    second[#second + 1] = frame .. frame
  end
  second = table.concat(second)
  for _ = 1, seconds do
    f:write(second)
  end
  f:close()
end

local path = B.tmp .. "/audioclip-hits.wav"
hits_wav(path)
collectgarbage()
local idle = B.rss()
local refs = assert(io.open("/proc/self/clear_refs", "w"))
refs:write("5")
refs:close()
local part = paw.add_part({ name = "Drums" })
local beats = seconds * 2
local clip = part:add_clip({ name = "long", start = 0, length = beats, file = path })
paw.flush()
api.undo_checkpoint()

paw.cursor.set_part(part.id)
paw.cursor.set_tick(0)
paw.ui.focus("arrange")
paw.keymap.feed("<C-w>o")
paw.keymap.feed("<CR>")
api.ui_snapshot(120, 40)
local waited, waits = B.cpu_ms(), 0
while api.clip_slices(clip.id).measuring and waits < 600 do
  api.wait(100)
  waits = waits + 1
end
local _, peak = B.rss()
B.emit({
  bench = "audioclip",
  key = "the onsets of the file",
  seconds = seconds,
  slices = #api.clip_slices(clip.id).slices,
  waited_s = waits / 10,
  cpu_ms = B.cpu_ms() - waited,
  rss_idle_kb = idle,
  peak_kb = peak,
})

--- One turn of `keys`: the keys, the sync, the undo step and a frame.
local function turn(keys)
  paw.keymap.feed(keys)
  paw.flush()
  api.undo_checkpoint()
  api.ui_snapshot(120, 40)
end

local middle = paw.timegrid.tick(beats / 2)

--- The processor time of the turns `keys`, `reps` times, each from the
--- middle of the clip, at `zoom` columns a beat, or at the zoom that fits
--- the clip in the window.
local function measure(name, keys, zoom)
  local times = {}
  for i = 1, reps do
    paw.cursor.set_tick(middle)
    paw.ui.instance("audioclip").zoom = zoom
    api.ui_snapshot(120, 40)
    local t = B.cpu_ms()
    for _, k in ipairs(keys) do
      turn(k)
    end
    times[i] = B.cpu_ms() - t
  end
  table.sort(times)
  B.emit({
    bench = "audioclip",
    key = name,
    seconds = seconds,
    reps = reps,
    cpu_ms_median = times[math.ceil(#times / 2)],
    cpu_ms_min = times[1],
    cpu_ms_max = times[#times],
    load = B.load(),
  })
end

measure("l", { "l" })
measure("w", { "w" })
measure("b", { "b" })
measure("$", { "$" })
measure("zi then zo, the whole clip in sight", { "zi", "zo" })
measure("l at 16 columns a beat", { "l" }, 16)
measure("w at 16 columns a beat", { "w" }, 16)
measure("+ then u", { "+", "u" })
