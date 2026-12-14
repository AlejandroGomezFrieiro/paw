-- Resident memory.
--   paw --clean --no-plugins -l bench/memory.lua project <parts> <clips per part> <undo steps>
--       a large project (as in saveload.lua), then a long undo history of
--       one-note edits on its first clip, as in the Tracktion driver's `memory`
--   paw --clean --no-plugins -l bench/memory.lua churn <rounds>
--       build, edit, render, undo and clear the same project over and over:
--       resident memory should level off rather than keep growing
--   paw --clean --no-plugins -l bench/memory.lua bigclip <notes> <steps> <adds>
--       one clip of many notes, `steps` one-note edits as undo steps (what
--       each costs the undo history, and how long it takes), undo and redo
--       them all, then `adds` notes added one at a time
--   paw --clean --no-plugins -l bench/memory.lua play <frames> [width] [height]
--       the demo song plays in a loop while the terminal frame is drawn
--       `frames` times, each a frame of the live parts only (the playhead,
--       the meters, the status line), as the terminal draws it while a song
--       plays: resident memory should stay flat
--   paw --clean --no-plugins --audio null -l bench/memory.lua longclip <seconds>
--       one stereo clip of `seconds` (1500 is 25 minutes), decoded into the
--       media store, then rendered: the resident memory at idle, the peak of
--       the decode, the peak of the render and the resident memory after it
local paw = require("paw")
local api = paw.api
local B = dofile(debug.getinfo(1, "S").source:sub(2):match("(.*)/") .. "/lib.lua")

local mode, a, b, c = ...

if mode == "bigclip" then
  local count, steps, adds = tonumber(a) or 200000, tonumber(b) or 100, tonumber(c) or 2000
  local part = api.part_add({ name = "T" })
  local clip = api.clip_add(part, { start = 0, length = count / 4 })
  local notes = {}
  for i = 1, count do
    notes[i] = { start = (i - 1) / 4, length = 0.25, pitch = 36 + i % 48, velocity = 90 }
  end
  api.clip_set_notes(clip, notes)
  notes = nil -- luacheck: ignore 311 (dropped for the collector)
  paw.flush()
  api.undo_checkpoint()
  collectgarbage()
  local bytes_before = api.undo_tree().bytes
  local rss_before = B.rss()
  local times = {}
  for i = 1, steps do
    local t = api.real_ms()
    api.clip_note_set(clip, 1 + (i * 7919) % count, { velocity = 1 + i % 126 })
    paw.flush()
    api.undo_checkpoint()
    times[i] = api.real_ms() - t
  end
  collectgarbage()
  local tree = api.undo_tree()
  local rss_after = B.rss()
  local undo_ms = B.time(function()
    for _ = 1, steps do
      api.undo()
      paw.flush()
    end
  end)
  local redo_ms = B.time(function()
    for _ = 1, steps do
      api.redo()
      paw.flush()
    end
  end)
  local add_ms = B.time(function()
    for i = 1, adds do
      api.clip_note_add(clip, { start = (i * 7919) % count / 4, length = 0.25, pitch = 100, velocity = 90 })
      paw.flush()
      api.undo_checkpoint()
    end
  end)
  local s = B.stats(times)
  B.emit({
    workload = "bigclip",
    notes = count,
    steps = steps,
    -- Builds from before the history told its size leave this out.
    history_bytes_per_step = tree.bytes and (tree.bytes - bytes_before) / steps,
    rss_kb_per_step = (rss_after - rss_before) / steps,
    edit_p50_ms = s.p50,
    edit_max_ms = s.max,
    undo_ms_per_step = undo_ms / steps,
    redo_ms_per_step = redo_ms / steps,
    adds_per_second = adds / (add_ms / 1000),
  })
elseif mode == "project" then
  local parts, clips, steps = tonumber(a) or 100, tonumber(b) or 8, tonumber(c) or 1000
  local rss_start = B.rss()
  local first
  for i = 0, parts - 1 do
    local id = api.part_add({ name = "T" .. i })
    api.device_add(id, "synth", { params = { wave = 1 } })
    api.device_add(id, "delay")
    for k = 0, clips - 1 do
      local clip = api.clip_add(id, { start = k * 4, length = 4, notes = B.bar_notes(0, i) })
      first = first or clip
    end
  end
  api.undo_checkpoint()
  paw.flush()
  -- Let the engine run for a moment so that device buffers are touched.
  api.sleep(500)
  local rss_built = B.rss()
  for i = 1, steps do
    local notes = api.clip_notes(first)
    local n = notes[(i - 1) % #notes + 1]
    n.velocity = 1 + i % 126
    api.clip_set_notes(first, notes)
    paw.flush()
    api.undo_checkpoint()
  end
  local rss_undo = B.rss()
  B.emit({
    workload = "memory",
    parts = parts,
    clips_per_part = clips,
    undo_steps = steps,
    rss_start_kb = rss_start,
    rss_built_kb = rss_built,
    rss_undo_kb = rss_undo,
  })
elseif mode == "churn" then
  local rounds = tonumber(a) or 20
  local samples = {}
  for round = 1, rounds do
    api.project_new()
    paw.flush()
    B.build({ parts = 20, kind = "midi", fx = true, automation = true, bars = 4 })
    for _, id in ipairs(api.part_list()) do
      api.part_set(id, "volume", -3)
      paw.flush()
      api.undo_checkpoint()
    end
    for _ = 1, 10 do
      api.undo()
    end
    paw.flush()
    paw.render(B.tmp .. "/churn.wav", { tail = 0 })
    api.project_save(B.tmp .. "/churn.json")
    api.project_load(B.tmp .. "/churn.json")
    paw.flush()
    samples[round] = B.rss()
  end
  os.remove(B.tmp .. "/churn.wav")
  os.remove(B.tmp .. "/churn.json")
  local half = math.floor(rounds / 2)
  B.emit({
    workload = "churn",
    rounds = rounds,
    rss_first_kb = samples[1],
    rss_mid_kb = samples[half],
    rss_last_kb = samples[rounds],
    -- Growth per round over the second half, in kB: near 0 when nothing leaks.
    growth_kb_per_round = (samples[rounds] - samples[half]) / math.max(1, rounds - half),
  })
elseif mode == "play" then
  local frames, width, height = tonumber(a) or 2000, tonumber(b) or 187, tonumber(c) or 56
  api.engine_restart({ backend = "null" })
  dofile(B.dir .. "/../examples/demo-song.lua")
  paw.flush()
  api.transport_set("loop_enabled", true)
  api.transport_play()
  api.ui_frame_snapshot(width, height)
  local samples, live = {}, 0
  for frame = 1, frames do
    api.sleep(5)
    if api.ui_frame_snapshot(width, height, true) then
      live = live + 1
    else
      api.ui_frame_snapshot(width, height)
    end
    if frame % 10 == 0 then collectgarbage() end
    if frame % math.max(1, math.floor(frames / 10)) == 0 then samples[#samples + 1] = B.rss() end
  end
  api.transport_stop()
  local half = math.max(1, math.floor(#samples / 2))
  B.emit({
    workload = "play",
    frames = frames,
    live_frames = live,
    size = width .. "x" .. height,
    rss_samples_kb = samples,
    rss_first_kb = samples[1],
    rss_last_kb = samples[#samples],
    growth_kb_per_1000_frames = (samples[#samples] - samples[half]) * 1000 / ((#samples - half) * frames / 10),
  })
elseif mode == "longclip" then
  local seconds = tonumber(a) or 1500
  local function reset_peak()
    local f = assert(io.open("/proc/self/clear_refs", "w"))
    f:write("5")
    f:close()
  end
  local path = B.tmp .. "/longclip.wav"
  B.steady_stereo_wav(path, seconds)
  api.engine_restart({ backend = "null" })
  collectgarbage()
  local idle = B.rss()
  reset_peak()
  local part = paw.add_part({ name = "Long" })
  part:add_clip({ file = path, start = 0 })
  paw.project.tempo = 120
  paw.flush()
  paw.render(B.tmp .. "/longclip-first.wav", { tail = 0, ["end"] = 1 })
  local decoded, decode_peak = B.rss()
  reset_peak()
  local info = paw.render(B.tmp .. "/longclip-out.wav", { tail = 0 })
  local after, render_peak = B.rss()
  for _, name in ipairs({ "longclip.wav", "longclip-first.wav", "longclip-out.wav" }) do
    os.remove(B.tmp .. "/" .. name)
  end
  B.emit({
    workload = "longclip",
    seconds = info.seconds,
    rss_idle_kb = idle,
    rss_decoded_kb = decoded,
    peak_decode_kb = decode_peak,
    peak_render_kb = render_peak,
    rss_after_kb = after,
    render_ms = info.elapsed,
  })
else
  error(
    "usage: memory.lua project <parts> <clips> <steps> | churn <rounds> | bigclip <notes> <steps> <adds> | play <frames> [width] [height] | longclip <seconds>"
  )
end
api.quit(0)
