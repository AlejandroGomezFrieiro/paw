-- Media files and rendering: formats a render can write, media paths kept
-- relative to the project, relinking what went missing.
local T = ...
local advance = T.advance
local test, eq, fresh = T.test, T.eq, T.fresh
local paw = require("paw")
local api = paw.api

--- A file of `seconds` of a steady level, at 48 kHz.
local function steady(path, seconds, level)
  local s = {}
  for i = 1, math.floor(seconds * 48000) do
    s[i] = level
  end
  return T.write_wav(path, s)
end

--- The text of each file of the open project folder `dir`, as a save writes
--- them.
local function saved_text(dir)
  local out = {}
  for _, f in ipairs(api.project_files()) do
    out[#out + 1] = T.read_file(dir .. "/" .. f.path) or ""
  end
  return table.concat(out, "\n")
end

local function mkdir(path) os.execute("mkdir -p '" .. path .. "'") end

local function peak() return T.render({ tail = 0, bits = 16 }).peak end

local function missing_warnings()
  local n = 0
  for _, w in ipairs(api.warnings()) do
    if w:find("missing", 1, true) then n = n + 1 end
  end
  return n
end

--- A project in `dir` playing `media/a.wav` from inside its folder and
--- `outside` from elsewhere.
local function project_in(dir, outside)
  fresh()
  mkdir(dir .. "/media")
  local t = paw.add_part({ name = "inside" })
  t:add_clip({ file = steady(dir .. "/media/a.wav", 1, 0.25), start = 0, length = 2 })
  if outside then
    local u = paw.add_part({ name = "outside" })
    u:add_clip({ file = outside, start = 0, length = 2 })
  end
  paw.project.save(dir)
  return t
end

test("a project folder that is moved opens with every file", function()
  local root = T.scratch .. "/moved"
  mkdir(root)
  local outside = steady(root .. "/elsewhere.wav", 1, 0.5)
  project_in(root .. "/one", outside)
  local text = saved_text(root .. "/one")
  eq(text:find('"media/a.wav"', 1, true) ~= nil, true, "a file inside the folder is saved relative to it")
  eq(text:find(outside, 1, true) ~= nil, true, "one outside it by its full path")
  os.rename(root .. "/one", root .. "/two")
  api.warnings()
  paw.project.load(root .. "/two")
  eq(missing_warnings(), 0, "nothing is missing")
  local clip = paw.parts()[1]:clips()[1]
  eq(clip.file, root .. "/two/media/a.wav", "the clip plays the file in the folder's new place")
  eq(clip.offline, nil, "and is not offline")
  T.near(peak(), 0.75, 0.002, "both files play")
  eq(paw.project.modified, false, "and opening it changes nothing")
end)

test("a copy with full paths opens unchanged, and its folder moved finds them", function()
  local dir = T.scratch .. "/old"
  project_in(dir)
  local absolute = dir .. "/media/a.wav"
  api.project_recover(T.json_copy(T.scratch .. "/old-copy.json"), { as_path = dir .. "/project.toml" })
  eq(paw.parts()[1]:clips()[1].file, absolute, "the path is as it was")
  T.near(peak(), 0.25, 0.002, "and it plays")
  paw.project.save()
  -- Moved: found by its place in the folder.
  os.rename(dir, dir .. "-moved")
  paw.project.load(dir .. "-moved")
  eq(
    paw.parts()[1]:clips()[1].file,
    dir .. "-moved/media/a.wav",
    "a full path into the old folder is found in the new one"
  )
  T.near(peak(), 0.25, 0.002, "and plays")
end)

test("a clip whose file's folder gets a new name is offline within a second", function()
  -- inotify sends no event for a folder above the file: the kernel looks
  -- at the file again after a second (session/file_check.rs).
  local root = T.scratch .. "/folder-renamed"
  mkdir(root .. "/takes")
  fresh()
  local t = paw.add_part()
  t:add_clip({ file = steady(root .. "/takes/a.wav", 1, 0.25), start = 0, length = 2 })
  local id = t:clips()[1].id
  local function offline() return api.clip_list(t.id)[1].offline end
  eq(offline(), nil, "the file is there")
  os.rename(root .. "/takes", root .. "/takes-old")
  advance(1050)
  eq(offline(), true, "a second after the folder got a new name, the clip is offline")
  os.rename(root .. "/takes-old", root .. "/takes")
  advance(1050)
  eq(api.clip_get(id).offline, nil, "and online again when it is back")
end)

test("a renamed file is offline, reported once, kept on saving, and relinked", function()
  local dir = T.scratch .. "/renamed"
  project_in(dir)
  T.tone("synth", 2)
  paw.project.save()
  local away = T.scratch .. "/renamed-b.wav"
  os.rename(dir .. "/media/a.wav", away)
  api.warnings()
  paw.project.load(dir)
  eq(missing_warnings(), 1, "the missing file is reported once")
  local clip = paw.parts()[1]:clips()[1]
  eq(clip.offline, true, "its clip is offline")
  eq(#paw.media.missing(), 1, "and listed as missing")
  local state = paw.frontend.state(-1)
  local drawn
  for _, c in ipairs(state.clips) do
    if c.id == clip.id then drawn = c end
  end
  eq(drawn.offline, true, "the window is told")
  eq(drawn.name:find("offline", 1, true) ~= nil, true, "and draws it as offline")
  paw.flush()
  eq(missing_warnings(), 0, "playing the project does not warn again")
  paw.project.save()
  eq(saved_text(dir):find('"media/a.wav"', 1, true) ~= nil, true, "saving keeps the original path")

  local result = paw.media.relink(dir .. "/media/a.wav", away)
  eq(result.clips, 1, "one clip is relinked")
  clip = paw.parts()[1]:clips()[1]
  eq(clip.offline, nil, "it is online")
  T.near(T.channel_peaks(T.render({ tail = 0, bits = 16, parts = { paw.parts()[1].id } })), 0.25, 0.002, "and plays")
  api.undo_checkpoint()
  paw.undo()
  eq(paw.parts()[1]:clips()[1].offline, true, "undo puts the old path back")
  paw.redo()
  paw.project.save()
  eq(saved_text(dir):find(away, 1, true) ~= nil, true, "the new path is saved")
end)

test("a missing file is found by name in the project's folder and beside others found", function()
  local dir = T.scratch .. "/byname"
  project_in(dir)
  local u = paw.add_part()
  u:add_clip({ file = steady(dir .. "/media/c.wav", 1, 0.5), start = 0, length = 2 })
  paw.project.save()
  mkdir(dir .. "/deep/er")
  os.rename(dir .. "/media/a.wav", dir .. "/deep/er/a.wav")
  os.rename(dir .. "/media/c.wav", dir .. "/deep/er/c.wav")
  api.warnings()
  paw.project.load(dir)
  eq(missing_warnings(), 0, "nothing is reported missing")
  eq(paw.parts()[1]:clips()[1].file, dir .. "/deep/er/a.wav", "found where it went")
  eq(paw.project.modified, true, "the project is modified, so that saving keeps the new place")
  T.near(peak(), 0.75, 0.002, "both play")

  -- Elsewhere altogether: a directory to search.
  local away = T.scratch .. "/byname-away"
  mkdir(away .. "/sub")
  paw.project.save()
  os.rename(dir .. "/deep/er/a.wav", away .. "/sub/a.wav")
  paw.project.load(dir)
  eq(#paw.media.missing(), 1, "one is missing")
  local result = paw.media.search(away)
  eq(result.found, 1, "a directory search finds it")
  eq(#paw.media.missing(), 0, "and nothing is missing")
end)

test("collecting copies outside files into the project's media folder", function()
  local dir = T.scratch .. "/collect"
  mkdir(T.scratch .. "/loose")
  local outside = steady(T.scratch .. "/loose/x.wav", 1, 0.5)
  project_in(dir, outside)
  -- The same bytes as the project's own media/a.wav, from elsewhere.
  local twin = steady(T.scratch .. "/loose/twin.wav", 1, 0.25)
  paw.add_part({ name = "twin" }):add_clip({ file = twin, start = 4, length = 2 })
  api.undo_checkpoint()
  local result = paw.media.collect()
  eq(result.copied, 1, "the one outside file is copied")
  eq(paw.parts()[2]:clips()[1].file, dir .. "/media/x.wav", "its clip plays the copy")
  eq(result.same, 1, "a file with the bytes of one in the folder is not copied")
  eq(paw.parts()[3]:clips()[1].file, dir .. "/media/a.wav", "its clip plays that one")
  eq(T.read_file(outside) ~= nil, true, "the original stays")
  T.near(peak(), 0.75, 0.002, "and everything plays")
  api.undo_checkpoint()
  paw.undo()
  eq(paw.parts()[2]:clips()[1].file, outside, "one undo step")
  paw.redo()

  paw.opt.copy_imports = true
  local clip = paw.import_audio(steady(T.scratch .. "/loose/y.wav", 1, 0.5), { start = 0 })
  paw.opt.copy_imports = false
  eq(clip.file, dir .. "/media/y.wav", "with copy_imports, importing copies too")
end)

test("a project folder records the hash of each file in media.json, the same on each save", function()
  local dir = T.scratch .. "/hashes"
  project_in(dir)
  paw.project.save(dir)
  local first = T.read_file(dir .. "/media.json")
  local hash = paw.media.list()[1].hash
  eq(hash and hash:match("^b3:%x+$") ~= nil and #hash == 67, true, "paw.media.list gives the hash")
  eq(
    first:find('"media/a.wav"', 1, true) ~= nil and first:find(hash, 1, true) ~= nil,
    true,
    "media.json names the file as the clip does, with its hash"
  )
  paw.project.load(dir)
  paw.project.save()
  eq(T.read_file(dir .. "/media.json"), first, "saved again, the same bytes")
end)

test("a project with recordings, moved with its folder, plays them", function()
  api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
  local ok, err = xpcall(function()
    for _, saved_first in ipairs({ true, false }) do
      fresh()
      local dir = T.scratch .. "/recorded-" .. tostring(saved_first)
      mkdir(dir)
      if saved_first then paw.project.save(dir) end
      local t = paw.add_part({ name = "Mic" })
      t.input = "1/2"
      t.armed = true
      paw.flush()
      paw.transport.record()
      T.until_beat(paw.transport.position + 1)
      T.stop()
      paw.flush()
      t.armed = false
      paw.project.save(dir)
      local file = t:clips()[1].file
      eq(
        file:sub(1, #dir + 7),
        dir .. "/media/",
        "the take is in the project's folder (saved first: " .. tostring(saved_first) .. ")"
      )
      os.rename(dir, dir .. "-moved")
      paw.project.load(dir .. "-moved")
      local clip = paw.parts()[1]:clips()[1]
      eq(clip.offline, nil, "the take is found after the move")
      local info = T.render({ start = clip.start, ["end"] = clip.start + clip.length, tail = 0, bits = 16 })
      T.near(info.peak, 10 ^ (-12 / 20), 0.02, "and plays")
    end
  end, debug.traceback)
  api.engine_restart({})
  if not ok then error(err, 0) end
end)

-- Rendering ----------------------------------------------------------------

--- Adler-32 of a WAV file's samples, and how many bytes they are.
local function checksum(path)
  local d = T.read_file(path)
  local at = d:find("data", 1, true) + 8
  local a, b = 1, 0
  for i = at, #d do
    a = (a + d:byte(i)) % 65521
    b = (b + a) % 65521
  end
  return string.format("%d %08x", #d - at + 1, b * 65536 + a)
end

local function u16(s, at) return s:byte(at) + s:byte(at + 1) * 256 end
local function u32(s, at) return u16(s, at) + u16(s, at + 2) * 65536 end

test("a render gives the same samples as the renderer before it moved to a thread", function()
  -- The references were written by the renderer as it was when it ran on
  -- the main thread (commit 330df77), from the demo song: bit for bit.
  -- the frame-exact note starts changed them once: the play position is a count of frames,
  -- and 13 notes of the song (3 from beat 4) moved one frame, each onto
  -- the exact frame of its beat at 112 BPM.
  dofile("tests/fixtures/render-song.lua")
  local info = paw.render(T.scratch .. "/same32.wav", { bits = 32, tail = 1 })
  eq(info.frames, 870858, "as many frames")
  eq(checksum(info.path), "6966864 83a9c860", "the same float samples")
  info = paw.render(
    T.scratch .. "/same24.wav",
    { bits = 24, tail = 1, normalize = -1, dither = true, start = 4, ["end"] = 12 }
  )
  eq(checksum(info.path), "1522290 72bb1045", "and the same normalized, dithered 24-bit samples")
end)

--- The options of a render, each with what the rendered file holds. The
--- project plays a steady level of one half for eight seconds, at 120 bpm.
local RENDERS = {
  { "the loop is four beats", { range = "loop", tail = 0 }, { seconds = 2 } },
  { "between two beats, with a tail in seconds", { start = 2, ["end"] = 6, tail = 1.5 }, { seconds = 3.5 } },
  { "a range that an extension adds", { range = "chorus", tail = 0 }, { seconds = 1 } },
  {
    "one channel of 16 bits at the rate asked for",
    { channels = "mono", bits = 16, rate = 44100, ["end"] = 2, tail = 0 },
    { file_channels = 1, file_rate = 44100, file_bits = 16 },
  },
  { "FLAC of 16 bits in mono", { bits = 16, channels = "mono", ["end"] = 4, tail = 0, flac = true }, { length = 4 } },
  {
    "FLAC of 16 bits in stereo",
    { bits = 16, channels = "stereo", ["end"] = 4, tail = 0, flac = true },
    { length = 4 },
  },
  { "FLAC of 24 bits in mono", { bits = 24, channels = "mono", ["end"] = 4, tail = 0, flac = true }, { length = 4 } },
  {
    "FLAC of 24 bits in stereo comes back at its level",
    { bits = 24, channels = "stereo", ["end"] = 4, tail = 0, flac = true },
    { length = 4, level = 0.5 },
  },
  { "through the master's fader", { tail = 0, master_volume = -6 }, { peak = 0.25 } },
  { "without the master", { tail = 0, master = false, master_volume = -6 }, { peak = 0.5 } },
  { "brought to a loudness", { tail = 0, loudness = -20 }, { loudness = -20 } },
  {
    "a peak level is a ceiling the loudness gives way to",
    { tail = 0, loudness = -3, normalize = -6 },
    { peak = 10 ^ (-6 / 20) },
  },
}

--- Renders that are refused, and their message. From the row `FORMATS`
--- on, a format that cannot be written is refused before anything renders.
local FORMATS = 5
local REFUSED = {
  { "/sel.wav", { range = "selection" }, "selected", "no selection, no range" },
  { "/x.wav", { range = "verse" }, "loop", "an unknown range names the known ones" },
  { "/x.flac", { bits = 32 }, "16, 24", "FLAC has no float samples" },
  { "/x.wav", { channels = "quad" }, "mono", "only stereo, mono and auto" },
  { "/refused.m4a", {}, "AAC", "an AAC render" },
  { "/refused.m4a", {}, "%.wav", "the message names what can be written" },
  { "/refused.xyz", {}, "xyz", "an unknown extension" },
}

test("a render takes a range, a tail, a rate, channels, a sample size, a format, the master and a loudness", function()
  fresh()
  local t = paw.add_part()
  t:add_clip({ file = steady(T.scratch .. "/half.wav", 8, 0.5), start = 0, length = 16 })
  paw.transport.loop_start, paw.transport.loop_end = 4, 8
  paw.render.ranges.chorus = function() return 1, 3 end
  T.after(function() paw.render.ranges.chorus = nil end)
  for i, row in ipairs(RENDERS) do
    local what, opts, want = row[1], {}, row[3]
    for k, v in pairs(row[2]) do
      opts[k] = v
    end
    paw.master.volume = opts.master_volume or 0
    local flac = opts.flac
    opts.master_volume, opts.flac = nil, nil
    local path = string.format("%s/render-%d.%s", T.scratch, i, flac and "flac" or "wav")
    local info = paw.render(path, opts)
    if want.seconds then T.near(info.seconds, want.seconds, 1e-3, what) end
    if want.peak then T.near(info.peak, want.peak, 0.003, what) end
    if want.loudness then T.near(info.loudness, want.loudness, 0.1, what) end
    if want.file_channels then
      local head = T.read_file(info.path)
      eq({ u16(head, 23), u32(head, 25), u16(head, 35) }, { want.file_channels, want.file_rate, want.file_bits }, what)
    end
    if want.length then
      eq({ T.read_file(path):sub(1, 4), info.format }, { "fLaC", "FLAC" }, what .. ": a FLAC file")
      local back = paw.add_part()
      T.near(back:add_clip({ file = path, start = 0 }).length, 4, 1e-3, what .. ": as long as rendered")
      if want.level then
        t.mute = true
        T.near(T.render({ tail = 0, ["end"] = 3 }).peak, want.level, 0.0001, what)
        t.mute = false
      end
      back:remove()
    end
  end
  paw.master.volume = 0
  local heard = false
  local off = paw.on("render.before", function() heard = true end)
  T.after(function() paw.off(off) end)
  for i, row in ipairs(REFUSED) do
    if i == FORMATS then heard = false end
    T.fails(function() paw.render(T.scratch .. row[1], row[2]) end, row[3], row[4])
  end
  eq(heard, false, "nothing is rendered, not even what renders before")
  T.fails(function() paw.cmd("export", { T.scratch .. "/refused.m4a" }) end, "AAC", ":export refuses it too")
  eq(T.exists(T.scratch .. "/refused.m4a"), false, "no file is written")
  eq(api.render_formats()[1].name, "WAV", "the formats that can be written are listed")
end)

test("a mono render is (left + right) / 2, and auto is mono only when both sides are equal", function()
  fresh()
  local t = paw.add_part()
  t:add_clip({ file = steady(T.scratch .. "/same.wav", 2, 0.5), start = 0, length = 4 })
  local function file(channels)
    local info = paw.render(T.scratch .. "/" .. channels .. ".wav", { channels = channels, bits = 16, tail = 0 })
    return info, u16(T.read_file(info.path), 23)
  end
  -- A source that is the same on both sides, in the center.
  local info, count = file("mono")
  eq(count, 1, "mono writes one channel")
  T.near(info.peak, 0.5, 1e-4, "a mono source in the center keeps its level")
  info, count = file("auto")
  eq(count .. " " .. info.channels, "1 1", "auto: equal sides give one channel, and the result says so")
  T.near(info.peak, 0.5, 1e-4, "at the level of the source")
  -- Panned off center, the sides differ.
  t.pan = -1
  local left, right = T.channel_peaks(paw.render(T.scratch .. "/wide.wav", { bits = 16, tail = 0 }))
  T.eq(left > 0.6 and right < 1e-3, true, "hard left: " .. left .. " " .. right)
  T.near(file("mono").peak, (left + right) / 2, 1e-3, "mono is (left + right) / 2")
  info, count = file("auto")
  eq(count .. " " .. info.channels, "2 2", "auto keeps two channels for a source panned off center")
  -- In the center again, through a device that makes the sides differ.
  t.pan = 0
  t:add_device("utility", { invert_r = 1 })
  count = select(2, file("auto"))
  eq(count, 2, "and for a source through a stereo device")
  T.near(file("mono").peak, 0, 1e-4, "where opposite sides cancel in mono")
end)

--- Wait for the background render to end, gathering its events.
local function finish()
  T.until_(function() return not paw.render.status() end, "the render to end")
end

test("a render in the background reports progress, can be cancelled, and leaves no partial file", function()
  fresh()
  local t = paw.add_part()
  t:add_clip({ file = steady(T.scratch .. "/bg.wav", 4, 0.5), start = 0, length = 8 })
  local events = {}
  local handles = {}
  for _, name in ipairs({ "render.progress", "render.done", "render.cancelled", "render.failed" }) do
    handles[#handles + 1] = paw.on(name, function(e) events[#events + 1] = { name = name, e = e } end)
  end
  local path = T.scratch .. "/bg-out.wav"
  -- Long, so that there is time to look at it while it runs.
  eq(paw.render(path, { ["end"] = 4000, tail = 0, background = true }), nil, "it returns at once")
  eq(paw.render.status() ~= nil, true, "and is running")
  eq(T.exists(path), false, "nothing is under the final name while it runs")
  t.volume = -60
  paw.flush()
  T.fails(function() paw.render(T.scratch .. "/other.wav", {}) end, "being rendered", "one render at a time")
  advance(300)
  eq(paw.frontend.state(-1).modal.render ~= nil, true, "the window is told")
  paw.cmd("export.cancel")
  finish()
  eq(T.exists(path), false, "a cancelled render leaves no file")
  eq(T.exists(T.scratch .. "/.bg-out.wav.part"), false, "not even a partial one")
  local last = events[#events]
  eq(last and last.name, "render.cancelled", "it says it was cancelled")
  local progress = 0
  for _, ev in ipairs(events) do
    if ev.name == "render.progress" then progress = math.max(progress, ev.e.fraction) end
  end
  eq(progress > 0, true, "and reported progress before")

  events = {}
  paw.render(path, { ["end"] = 8, tail = 0, background = true })
  t.volume = 0
  t:clips()[1]:remove()
  paw.flush()
  finish()
  eq(events[#events].name, "render.done", "a render ends with render.done")
  T.near(events[#events].e.peak, 10 ^ (-60 / 20) * 0.5, 0.0005, "of the project as it was when the render started")
  eq(T.exists(path), true, "under its name")
  for _, h in ipairs(handles) do
    paw.off(h)
  end
end, { live = "it watches the render while it runs, and a settle waits for its end" })

test(":export takes its words and completes them", function()
  fresh()
  T.tone("Synth", 2)
  local path = T.scratch .. "/cmd.flac"
  paw.cmd("export", { path, tail = 0, bits = 16, channels = "mono", wait = true })
  eq(T.read_file(path):sub(1, 4), "fLaC", "the command writes FLAC")
  local spec = paw.commands.get("export")
  local words = table.concat(spec.complete("mix.wav ta"), " ")
  eq(words:find("mix.wav tap=", 1, true) ~= nil, true, "words complete")
  words = spec.complete("mix.wav channels=")
  eq(#words, 3, "and their values: stereo, mono, auto")
end)

-- Sample rates ----------------------------------------------------------------

--- A file of a tone at `freq` Hz, at `rate`, 16 bits.
local function tone_file(path, rate, freq, seconds, level)
  local s = {}
  for i = 1, math.floor(seconds * rate) do
    s[i] = level * math.sin(2 * math.pi * freq * (i - 1) / rate)
  end
  return T.write_wav(path, s, s, rate)
end

test("a file at another rate is converted without aliases, and again when the rate changes", function()
  fresh()
  local t = paw.add_part()
  -- 30 kHz at 96 kHz: above what 48 kHz holds. Linear interpolation folds it
  -- back to 18 kHz at nearly full level; band-limited conversion removes it.
  t:add_clip({ file = tone_file(T.scratch .. "/high96.wav", 96000, 30000, 1, 0.5), start = 0, length = 2 })
  local info = T.render({ tail = 0, bits = 16 })
  local left = T.channel_peaks(info, 0.2, 0.8)
  eq(left < 10 ^ (-70 / 20), true, "nothing above 24 kHz comes through at 48 kHz: peak " .. left)
  info = T.render({ tail = 0, bits = 32, sample_rate = 96000 })
  T.near(info.peak, 0.5, 0.01, "rendered at 96 kHz the tone is all there")
  t:clips()[1]:remove()
  -- 1 kHz at 44.1 kHz plays at its pitch and level.
  t:add_clip({ file = tone_file(T.scratch .. "/a44.wav", 44100, 1000, 1, 0.5), start = 0, length = 2 })
  info = T.render({ tail = 0, bits = 16 })
  T.near(info.peak, 0.5, 0.005, "a tone at 44.1 kHz keeps its level")
  T.near(T.frequency(info, 0.2, 0.8), 1000, 2, "and its pitch")
end)

-- Clip operations on audio -------------------------------------------------------

--- A file rising from 0 to `top` over `seconds`, at 48 kHz.
local function ramp(path, seconds, top)
  local s, n = {}, math.floor(seconds * 48000)
  for i = 1, n do
    s[i] = top * (i - 1) / n
  end
  return T.write_wav(path, s)
end

test(
  "an audio clip's edit list: a gain on a part and a pencil fix play through, are saved in the clip's file, and come back without the cache",
  function()
    fresh()
    T.after(function() api.media_store(0) end)
    -- Every version on the disk: the cache is where it is kept.
    api.media_store(0.0001)
    local _, store = api.media_store()
    local t = paw.add_part({ name = "Take" })
    local src = steady(T.scratch .. "/edit-steady.wav", 2, 0.5)
    local before = T.read_file(src)
    local clip = t:add_clip({ file = src, start = 0, length = 4 })
    paw.flush()
    api.undo_checkpoint()
    paw.cursor.set_part(t)
    paw.cursor.beat = 0
    T.keys(":clip.gain 0.5 1 -120<CR>")
    eq(paw.ui.message.text, clip.name .. ": -120 dB from 0.5 s to 1 s (1 edit in its list)", "said")
    local fix = {}
    for i = 1, 100 do
      fix[i] = 0.1
    end
    paw.media.pencil(clip, 1.5, fix, 0)
    api.undo_checkpoint()
    paw.flush()
    local function heard()
      local s = T.samples(T.render({ tail = 0, bits = 16, ["end"] = 4 }))
      return s
    end
    local s = heard()
    T.near(s[1000], 0.5, 0.01, "the sound before the part")
    T.near(s[36000], 0, 0.001, "the part is silent")
    T.near(s[72010], 0.1, 0.01, "the pencil fix in the left channel")
    T.near(s[60000], 0.5, 0.01, "and the sound after the part")
    eq(T.read_file(src) == before, true, "the file is as it was")
    -- Kept in the bake cache, by what it is made of (bake/store.rs).
    local bakes = assert(os.getenv("XDG_CACHE_HOME"), "a cache of the tests' own") .. "/paw/bakes"
    local found = io.popen('grep -rls \'"op": "edit"\' \'' .. bakes .. "'"):read("*a")
    eq(found ~= "", true, "the version is in the cache")
    -- Saved: the edit list is in the clip's own file.
    local dir = T.scratch .. "/edits-song"
    paw.project.save(dir)
    local name = clip.name
    local list = api.json_decode(T.read_file(dir .. "/parts/Take/lanes/Audio/takes/1/" .. name .. ".edits.json"))
    eq(#list .. " " .. list[1].kind .. " " .. list[2].kind, "2 gain pencil", "the clip's file holds its edit list")
    -- Without the cache, it is made again.
    os.execute("rm -rf '" .. store .. "' '" .. bakes .. "'")
    paw.project.load(dir)
    paw.flush()
    local again = heard()
    T.near(again[36000], 0, 0.001, "opened again without the cache, the part is silent")
    T.near(again[72010], 0.1, 0.01, "and the fix is there")
    T.keys(":clip.edits.clear<CR>")
    T.near(heard()[36000], 0.5, 0.01, ":clip.edits.clear plays the file again")
  end
)

test("an audio clip is reversed, normalized and glued without touching its file", function()
  fresh()
  local t = paw.add_part()
  local src = ramp(T.scratch .. "/ramp.wav", 2, 0.5)
  local before = T.read_file(src)
  -- Plays the second half of the file: from 0.25 rising to 0.5.
  local clip = t:add_clip({ file = src, start = 0, length = 2, offset = 1 })
  clip.fade_in = 0.5
  paw.flush()
  api.undo_checkpoint()
  T.keys(":clip.reverse<CR>")
  paw.flush()
  eq(paw.ui.message.text, "reversed " .. clip.name .. " (1 edit in its list; the file stays as it is)", "said")
  eq(clip.file, src, "the clip plays its file")
  eq(paw.media.edits(clip)[1].kind, "reverse", "with a reverse in its edit list")
  eq(clip.offset, 0, "from where the same part is, backwards")
  eq(clip.fade_out, 0.5, "and its fades change ends")
  local s = T.samples(T.render({ tail = 0, bits = 16, ["end"] = 2 }))
  T.near(s[48000 * 0 + 100], 0.5, 0.01, "it starts where it ended")
  T.near(s[30000], 0.5 - 0.25 * 30000 / 48000, 0.01, "and falls towards where it started")
  T.near(s[48000 - 10], 0, 0.01, "fading out at the end, where it faded in before")
  eq(T.read_file(src) == before, true, "the original file is unchanged")
  api.undo_checkpoint()
  paw.undo()
  eq(#paw.media.edits(clip), 0, "one undo step puts it back")
  eq(clip.offset, 1, "offset and all")

  local normalized
  paw.media.normalize(clip, -6, function(landed) normalized = landed end)
  T.until_(function() return normalized end, "the normalize to land")
  T.near(normalized.gain, -6 - 20 * math.log10(0.5), 0.01, "normalizing sets the clip's gain")
  T.near(T.render({ tail = 0, ["end"] = 2 }).peak, 10 ^ (-6 / 20), 0.01, "to bring its peak to the level")
  api.undo_checkpoint()
  paw.undo()

  -- Two clips side by side, and one apart that is left alone.
  t:add_clip({ file = steady(T.scratch .. "/g.wav", 1, 0.25), start = 2, length = 2 })
  local apart = t:add_clip({ file = steady(T.scratch .. "/h.wav", 1, 0.1), start = 8, length = 2 })
  paw.flush()
  local mix = T.render({ tail = 0, bits = 32 })
  api.undo_checkpoint()
  local result
  paw.media.glue(clip, function(landed) result = landed end)
  T.until_(function() return result end, "the glue to land")
  paw.flush()
  eq(result.glued, 2, "the clip and the one touching it are glued")
  eq(#t:clips(), 2, "into one clip, beside the one apart")
  local glued = paw.clip(result.id)
  eq(glued.start .. "/" .. glued.length, "0/4", "spanning both")
  eq(apart.start, 8, "the clip apart is left alone")
  local after = T.render({ tail = 0, bits = 32 })
  T.near(after.peak, mix.peak, 1e-4, "and it sounds the same")
  api.undo_checkpoint()
  paw.undo()
  eq(#t:clips(), 3, "one undo step brings the clips back")
  T.fails(function() paw.media.glue(apart) end, "nothing to glue", "a clip with nothing beside it")
end)

--- The label of the undo step that the project is at.
local function undo_label()
  local current = api.undo_current()
  for _, state in ipairs(api.undo_tree().states) do
    if state.id == current then return state.label end
  end
end

--- A part with two audio clips side by side, the cursor on the first, at
--- half and a quarter of full scale.
local function two_clips()
  T.start()
  paw.ui.focus("arrange")
  local t = paw.add_part({ name = "Vox" })
  local a = t:add_clip({ file = steady(T.scratch .. "/vox-a.wav", 1, 0.5), start = 0, length = 2 })
  t:add_clip({ file = steady(T.scratch .. "/vox-b.wav", 1, 0.25), start = 2, length = 2 })
  paw.flush()
  api.undo_checkpoint()
  paw.cursor.set_part(t)
  return t, a
end

test(
  ":clip.normalize and :clip.glue return before their work ends, and each result is one undo step with its message",
  function()
    local t, a = two_clips()
    T.keys(":clip.normalize -12<CR>")
    eq(paw.ui.message.text, "normalizing " .. a.name .. "…", "the key says what runs")
    eq(api.pending().in_flight.clip_jobs, 1, "the key did not wait: the work is in flight")
    eq(a.gain, 0, "and nothing changed yet")
    T.settle()
    eq(paw.ui.message.text, a.name .. ": clip gain -6.0 dB", "the result says what it did")
    eq(undo_label(), "normalize " .. a.name, "as one undo step")
    T.keys("u")
    eq(a.gain, 0, "that u undoes")

    local name = a.name
    T.keys(":clip.glue<CR>")
    eq(paw.ui.message.text, "gluing " .. name .. "…", "a glue says what runs")
    eq(api.pending().in_flight.clip_jobs, 1, "and does not wait for its render")
    eq(#t:clips(), 2, "the clips stay until it ends")
    T.settle()
    eq(#t:clips(), 1, "one clip in place of the two")
    eq(paw.ui.message.text:match("^glued 2 clips into "), "glued 2 clips into ", "said")
    eq(undo_label(), "glue " .. name, "one undo step")
    T.keys("u")
    eq(#t:clips(), 2, "that u undoes")
  end
)

test(
  "a normalize or a glue lands nowhere when it is stopped, or when what it depends on changes, and says so",
  function()
    local rows = {
      {
        "normalize",
        "the same key again",
        function() T.keys(":clip.normalize -12<CR>") end,
        "stopped normalizing Vox-a",
      },
      { "normalize", "Esc", function() T.keys("<Esc>") end, "stopped normalizing Vox-a" },
      {
        "normalize",
        "a trim",
        function(clip) clip.length = 1 end,
        "Vox-a changed before the normalize ended: nothing is changed",
      },
      { "normalize", "a delete", function(clip) clip:remove() end, "Vox-a is gone: the normalize is dropped" },
      { "glue", "the same key again", function() T.keys(":clip.glue<CR>") end, "stopped gluing Vox-a" },
      { "glue", "Esc", function() T.keys("<Esc>") end, "stopped gluing Vox-a" },
      {
        "glue",
        "a gain change",
        function(clip) clip.gain = -3 end,
        "Vox-a changed before the glue ended: nothing is changed, and its file went to unused/",
      },
      {
        "glue",
        "a delete",
        function(clip) clip:remove() end,
        "Vox-a is gone: the glue is dropped, and its file went to unused/",
      },
    }
    for _, row in ipairs(rows) do
      local command, what, during, said = row[1], row[2], row[3], row[4]
      local t, a = two_clips()
      a.name = "Vox-a"
      paw.flush()
      T.keys(":clip." .. command .. (command == "normalize" and " -12" or "") .. "<CR>")
      during(a)
      paw.flush()
      T.settle()
      eq(paw.ui.message.text, said, command .. ", " .. what)
      eq(#t:clips(), a:exists() and 2 or 1, command .. ", " .. what .. ": no glue lands")
      if a:exists() and command == "normalize" then eq(a.gain, 0, what .. ": no gain lands") end
    end
  end
)

test("a render that waits behind a glue starts and says what it wrote when the glue is stopped", function()
  two_clips()
  T.keys(":clip.glue<CR>")
  local path = T.scratch .. "/behind-the-glue.wav"
  paw.render(path, { background = true, tail = 0, ["end"] = 4 })
  eq(paw.render.status().queued, 1, "the render waits for the glue")
  T.keys(":clip.glue<CR>")
  T.settle()
  eq(
    paw.ui.message.text:match("^rendered behind%-the%-glue%.wav: "),
    "rendered behind-the-glue.wav: ",
    "the render ran"
  )
end)

test(
  "a rename while a normalize runs keeps it, and a script can start a job again after one that landed nothing",
  function()
    local _, a = two_clips()
    T.keys(":clip.normalize -12<CR>")
    a.name = "Lead"
    paw.flush()
    T.settle()
    T.near(a.gain, -5.9794, 1e-3, "the gain lands")
    a.gain = 0
    local first = api.clip_normalize(a.id, -12)
    T.settle()
    local again = api.clip_normalize(a.id, -12)
    eq(again.stopped, nil, "the job that ended is not stopped")
    eq(again.job ~= nil and again.job ~= first.job, true, "a new job starts")
    T.fails(function() api.clip_job_apply(first.job) end, "no clip job", "the result before is dropped")
    T.settle()
    eq(api.clip_job_apply(again.job).state, "done", "the new job lands")
    T.near(a.gain, -5.9794, 1e-3, "its gain")
  end
)

--- Thirty seconds at a level of one half: long enough to be decoded apart
--- from the kernel.
local function long_wav(name) return T.steady_wav(T.scratch .. "/" .. name, 30, 0.5) end

test(
  "a long sound file is decoded apart, a render plays it meanwhile, and its clips draw it once the decode ends",
  function()
    fresh()
    local path = long_wav("long.wav")
    T.keys(":import " .. path .. "<CR>")
    local part = paw.parts()[1]
    api.clip_add(part.id, { file = path, start = 64 })
    local clip, second = part:clips()[1], part:clips()[2]
    eq(clip:peaks(4)[2][2], 0, "the import does not wait for the decode: the waveform is flat")
    local rate = api.engine_get().sample_rate == 44100 and 32000 or 44100
    local peak = T.render({ tail = 0, bits = 16, sample_rate = rate, ["end"] = 8 }).peak
    eq(peak > 0.4, true, "a render at another rate than the engine's plays the file, not silence: peak " .. peak)
    T.settle()
    T.near(clip:peaks(4)[2][2], 0.5, 0.01, "its waveform")
    T.near(second:peaks(4)[2][2], 0.5, 0.01, "and the waveform of a second clip of the file, from the one decode")
    paw.transport.seek(0)
    T.keys("<leader><Space>")
    T.until_(function() return T.level(part) > 0.4 end, "the long file to sound")
    T.stop()
  end
)

--- The resident pages of mapped files of this paw, and the most resident
--- memory since the last reset of the peak, in MB.
local function resident()
  local status = T.read_file("/proc/self/status")
  local function mb(field) return tonumber(status:match(field .. ":%s*(%d+)")) / 1024 end
  return mb("RssFile"), mb("VmHWM")
end

test("a long file played from the disk is resident a few seconds at a time", function()
  fresh()
  T.after(function() api.media_store(tonumber(paw.opt.media_stream) or 0) end)
  api.media_store(1)
  local path = T.steady_wav(T.scratch .. "/resident.wav", 120, 0.5)
  paw.project.tempo = 120
  collectgarbage()
  local file_before = resident()
  T.write_file("/proc/self/clear_refs", "5")
  local _, peak_before = resident()
  paw.add_part({ name = "Long" }):add_clip({ file = path, start = 0 })
  T.settle()
  local info = T.render({ tail = 0, bits = 16, ["end"] = 240 })
  local file_after, peak = resident()
  T.near(info.seconds, 120, 0.01, "two minutes, 46 MB of decoded sound on the disk")
  eq(
    peak - peak_before < 24,
    true,
    "the peak of the decode and the render: " .. peak_before .. " MB, then " .. peak .. " MB"
  )
  eq(
    file_after - file_before < 8,
    true,
    "the file pages after them: " .. file_before .. " MB, then " .. file_after .. " MB"
  )
end)

test("a render gives back no page of a file that plays outside its span", function()
  fresh()
  T.after(function() api.media_store(tonumber(paw.opt.media_stream) or 0) end)
  api.media_store(1)
  paw.project.tempo = 120
  local part = paw.add_part({ name = "Two files" })
  local inside = T.steady_wav(T.scratch .. "/inside.wav", 40, 0.5)
  local outside = T.steady_wav(T.scratch .. "/outside.wav", 20, 0.25)
  part:add_clip({ file = inside, start = 0 })
  part:add_clip({ file = outside, start = 200 })
  T.render({ tail = 0, bits = 16, ["end"] = 1 })
  paw.transport.seek(200)
  T.keys("<leader><Space>")
  T.until_beat(204)
  T.stop()
  local played = api.media_releases(outside)
  local listed = {}
  for _, file in ipairs(api.media_list()) do
    listed[file.path] = file.on_disk
  end
  eq(listed[outside], true, "the file outside the span plays from the disk")
  T.render({ tail = 0, bits = 16, ["end"] = 80 })
  eq(api.media_releases(inside) > 0, true, "a render of the span gives back the pages of the file inside it")
  eq(api.media_releases(outside), played, "and no page of the file outside it")
end)

--- The MP3 fixture without the frame that tells its length, at `path`:
--- a file whose header gives no length.
local function mp3_with_no_length(path)
  local bytes = T.read_file("tests/fixtures/tone-stereo-44k.mp3")
  local info = assert(bytes:find("Info", 1, true), "a frame that tells the length")
  local frame, at = nil, 1
  while true do
    local found = bytes:find("\255\251", at, true)
    if not found or found > info then break end
    frame, at = found, found + 1
  end
  local next = assert(bytes:find("\255\251", info, true))
  T.write_file(path, bytes:sub(1, frame - 1) .. bytes:sub(next))
  return path
end

test("a render while a file with no length in its header is decoded has the file's true length", function()
  fresh()
  local path = mp3_with_no_length(T.scratch .. "/stream.mp3")
  T.keys(":import " .. path .. "<CR>")
  local during = T.render({ tail = 0, bits = 16 }).seconds
  T.settle()
  local after = T.render({ tail = 0, bits = 16 }).seconds
  eq(during < 0.9, true, "not the guessed second: " .. during)
  T.near(during, after, 1e-3, "the length that the decode found")
  local said = paw.ui.messages()[#paw.ui.messages()].text
  eq(said:find("stream.mp3: length set from the decoded file (was 0:01.0, now 0:00.", 1, true), 1, said)
end)

test("a long clip deleted while its file is decoded, then brought back by undo, plays its file", function()
  fresh()
  local path = long_wav("undo.wav")
  T.keys(":import " .. path .. "<CR>")
  local part = paw.parts()[1]
  api.clip_remove(part:clips()[1].id)
  paw.flush()
  api.undo_checkpoint()
  paw.undo()
  T.settle()
  local clip = part:clips()[1]
  T.near(clip:peaks(4)[2][2], 0.5, 0.01, "its waveform")
  paw.transport.seek(0)
  T.keys("<leader><Space>")
  T.until_(function() return T.level(part) > 0.4 end, "the long file to sound")
  T.stop()
end)
