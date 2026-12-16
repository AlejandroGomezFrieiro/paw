local T = ...
local test, eq, near = T.test, T.eq, T.near
local api = paw.api

local RATE = 48000

--- A WAV file of eight clicks at 120 BPM, the first at 0.1 s. Each click
--- is 2 ms of a 3 kHz tone that decays. Gives the path and the times of
--- the clicks in seconds.
local function clicks()
  local s, at = {}, {}
  for i = 1, RATE * 4 do
    s[i] = 0
  end
  for beat = 0, 7 do
    local start = math.floor((0.1 + 0.5 * beat) * RATE)
    at[#at + 1] = start / RATE
    for i = 0, RATE * 0.002 - 1 do
      local t = i / RATE
      s[start + i + 1] = 0.8 * math.cos(2 * math.pi * 3000 * t) * math.exp(-t / 0.0005)
    end
  end
  return T.write_wav(T.scratch .. "/clicks.wav", s), at
end

--- Start a measurement with `start` and give what `measure_poll` gives
--- when its job ends.
local function measured(start, opts)
  local id = start(opts)
  T.settle()
  local status = api.measure_poll(id)
  eq(status.done, true, "the job of the measurement ended")
  return status
end

--- The sources of the clicks: the file, and an audio clip of it.
local function sources()
  T.fresh()
  local path, at = clicks()
  local clip = paw.add_part({ name = "clicks" }):add_clip({ file = path, start = 0, length = 8 })
  return { { file = path }, { clip = clip.id } }, at
end

test("measure_onsets finds each click of a file or of its audio clip", function()
  local list, at = sources()
  for _, source in ipairs(list) do
    local what = source.file and "the file" or "the clip"
    local onsets = measured(api.measure_onsets, source).onsets
    eq(#onsets.onsets, #at, what .. ": one onset for each click")
    for i, onset in ipairs(onsets.onsets) do
      near(onset.at, at[i], 0.001, what .. ": click " .. i)
    end
    eq(onsets.clip, source.clip, what .. ": the clip that was measured")
  end
end)

test("measure_tempo finds the tempo of the clicks of a file or of its audio clip", function()
  for _, source in ipairs((sources())) do
    local what = source.file and "the file" or "the clip"
    local tempo = measured(api.measure_tempo, source).tempo
    near(tempo.bpm, 120, 0.5, what .. ": the tempo")
    near(tempo.first_beat, 0.1, 0.001, what .. ": the first beat")
    eq(#tempo.onsets, 8, what .. ": the onsets of the tempo")
  end
end)

test("measure_onsets from a time of the file gives the onsets after it, in seconds of the file", function()
  T.fresh()
  local path, at = clicks()
  local onsets = measured(api.measure_onsets, { file = path, from = 2, to = 3 }).onsets.onsets
  eq(#onsets, 2, "the clicks at 2.1 s and 2.6 s")
  near(onsets[1].at, at[5], 0.001, "the first onset after 2 s")
end)
