local T = ...
local test, eq, near, fails = T.test, T.eq, T.near, T.fails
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

test("measure_onsets finds the clicks of a file or of its clip, and measure_tempo their tempo", function()
  T.fresh()
  local path, at = clicks()
  local clip = paw.add_part({ name = "clicks" }):add_clip({ file = path, start = 0, length = 8 })
  for _, source in ipairs({ { file = path }, { clip = clip.id } }) do
    local what = source.file and "the file" or "the clip"
    local onsets = measured(api.measure_onsets, source).onsets
    eq(#onsets.onsets, #at, what .. ": one onset for each click")
    for i, onset in ipairs(onsets.onsets) do
      near(onset.at, at[i], 0.001, what .. ": click " .. i)
    end
    eq(onsets.clip, source.clip, what .. ": the clip that was measured")
    local tempo = measured(api.measure_tempo, source).tempo
    near(tempo.bpm, 120, 0.5, what .. ": the tempo")
    near(tempo.first_beat, 0.1, 0.001, what .. ": the first beat")
  end
end)

test("measure_onsets from a time of the file gives the onsets after it, in seconds of the file", function()
  T.fresh()
  local path, at = clicks()
  local onsets = measured(api.measure_onsets, { file = path, from = 2, to = 3 }).onsets.onsets
  eq(#onsets, 2, "the clicks at 2.1 s and 2.6 s")
  near(onsets[1].at, at[5], 0.001, "the first onset after 2 s")
end)

test("measure_onsets and measure_tempo say which option is wrong", function()
  T.fresh()
  local path = clicks()
  local midi = paw.add_part({ name = "notes" }):add_clip({ start = 0, length = 4 })
  local cases = {
    { api.measure_onsets, {}, "give the `file` or the `clip`" },
    { api.measure_onsets, { file = path, clip = midi.id }, "not both" },
    { api.measure_onsets, { clip = midi.id }, "is not an audio clip" },
    { api.measure_onsets, { file = path, sensitivity = 2 }, "`sensitivity` must be from 0 to 1" },
    { api.measure_onsets, { file = path, from = 2, to = 1 }, "`to` must be after `from`" },
    { api.measure_onsets, { file = path, min_bpm = 90 }, "options of measure_tempo" },
    { api.measure_tempo, { file = path, min_bpm = 150, max_bpm = 100 }, "must be above 0 and below `max_bpm`" },
  }
  for _, case in ipairs(cases) do
    fails(function() case[1](case[2]) end, case[3], case[3])
  end
end)
