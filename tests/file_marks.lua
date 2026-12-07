local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local function have(program)
  local ok = os.execute("command -v " .. program .. " >/dev/null 2>&1")
  return ok == true or ok == 0
end

local function sh_quote(s) return "'" .. tostring(s):gsub("'", "'\\''") .. "'" end

local function fresh_dir(name)
  local dir = T.scratch .. "/file-marks-" .. name
  os.execute("rm -rf " .. sh_quote(dir) .. " && mkdir -p " .. sh_quote(dir))
  return dir
end

local function le(s, at, n)
  local v = 0
  for i = n, 1, -1 do
    v = v * 256 + s:byte(at + i - 1)
  end
  return v
end

local function be(s, at, n)
  local v = 0
  for i = 1, n do
    v = v * 256 + s:byte(at + i - 1)
  end
  return v
end

local function message()
  local last = paw.ui.messages()[#paw.ui.messages()]
  return last and last.text or ""
end

--- The cue points of a WAV file, in the order of the `cue ` chunk, each as
--- "seconds name [note] [length]", and whether the RIFF size is right.
local function wav_cues(data)
  local rate, points, texts, lengths = nil, {}, {}, {}
  local at = 13
  while at + 8 <= #data + 1 do
    local id, size = data:sub(at, at + 3), le(data, at + 4, 4)
    local body = data:sub(at + 8, at + 7 + size)
    if id == "fmt " then
      rate = le(body, 5, 4)
    elseif id == "cue " then
      for i = 1, le(body, 1, 4) do
        local p = 5 + (i - 1) * 24
        points[#points + 1] = { id = le(body, p, 4), offset = le(body, p + 20, 4) }
      end
    elseif id == "LIST" and body:sub(1, 4) == "adtl" then
      local p = 5
      while p < #body do
        local sub, n = body:sub(p, p + 3), le(body, p + 4, 4)
        local cue = le(body, p + 8, 4)
        if sub == "ltxt" then
          lengths[cue] = le(body, p + 12, 4)
        else
          texts[cue] = texts[cue] or {}
          texts[cue][sub] = body:sub(p + 12, p + 8 + n - 2)
        end
        p = p + 8 + n + n % 2
      end
    end
    at = at + 8 + size + size % 2
  end
  local out = {}
  for _, point in ipairs(points) do
    local t = texts[point.id] or {}
    local text = string.format("%g %s", point.offset / rate, t.labl or "-")
    if t.note then text = text .. " [" .. t.note .. "]" end
    if lengths[point.id] then text = text .. string.format(" for %g", lengths[point.id] / rate) end
    out[#out + 1] = text
  end
  return out, le(data, 5, 4) == #data - 8
end

--- The Vorbis comments of a FLAC file, by key.
local function flac_comments(data)
  assert(data:sub(1, 4) == "fLaC", "not a FLAC file")
  local out, at = {}, 5
  while true do
    local head = data:byte(at)
    local size = be(data, at + 1, 3)
    if head % 128 == 4 then
      local body = data:sub(at + 4, at + 3 + size)
      local p = 5 + le(body, 1, 4)
      for _ = 1, le(body, p, 4) do
        local n = le(body, p + 4, 4)
        local pair = body:sub(p + 8, p + 7 + n)
        out[pair:match("^([^=]+)")] = pair:match("=(.*)$")
        p = p + 4 + n
      end
    end
    if head >= 128 then break end
    at = at + 4 + size
  end
  return out
end

--- The chapters that ffprobe reads in a file, each as "start title", in
--- the order of time.
local function probe_chapters(path)
  local p = io.popen("ffprobe -v error -show_chapters -of default=nw=1 " .. sh_quote(path))
  local text = p:read("*a")
  p:close()
  local out = {}
  for line in text:gmatch("[^\n]+") do
    local start = line:match("^start_time=(.*)$")
    local title = line:match("^TAG:title=(.*)$")
    if start then out[#out + 1] = string.format("%g", tonumber(start)) end
    if title then out[#out] = out[#out] .. " " .. title end
  end
  table.sort(out, function(x, y) return tonumber(x:match("^%S+")) < tonumber(y:match("^%S+")) end)
  return out
end

--- A song of 8 beats (4 s at 120 bpm) with a chapter Intro at beat 0, the
--- mark a with a note at beat 2, a region Pick over beats 1 to 3 and a
--- chapter with no name at beat 4.
local function song(name)
  T.fresh()
  api.engine_restart({})
  T.tone("Synth", 8)
  paw.project.tempo = 120
  paw.marks.add(0, { name = "Intro", kind = "chapter" })
  paw.marks.add(2, { letter = "a", note = "door slam" })
  paw.regions.add(1, 2, "Pick")
  paw.marks.add(4, { kind = "chapter" })
  return fresh_dir(name)
end

test("an export with marks=true writes a cue point for each mark and region into the WAV", function()
  local dir = song("wav")
  paw.cmd("export", { dir .. "/marked.wav", wait = true, tail = 0, marks = true })
  local cues, size_ok = wav_cues(T.read_file(dir .. "/marked.wav"))
  eq(cues, { "0 Intro", "1 a [door slam]", "2 -", "0.5 Pick for 1" }, "the marks, then the region with its length")
  eq(size_ok, true, "the RIFF size covers the chunks")
  paw.cmd("export", { dir .. "/plain.wav", wait = true, tail = 0 })
  eq(#wav_cues(T.read_file(dir .. "/plain.wav")), 0, "without the word, a WAV has no cue points")
  if not have("ffprobe") then return "skipped the read of ffprobe: ffprobe not found" end
  eq(
    probe_chapters(dir .. "/marked.wav"),
    { "0 Intro", "0.5 Pick", "1 a", "2" },
    "ffprobe reads the cue points and their labels"
  )
end)

test("an export to FLAC, MP3, Ogg and Opus writes the chapter marks as chapters", function()
  local dir = song("chapters")
  paw.cmd("export", { dir .. "/song.flac", wait = true, tail = 0 })
  local comments = flac_comments(T.read_file(dir .. "/song.flac"))
  eq(
    { comments.CHAPTER001, comments.CHAPTER001NAME, comments.CHAPTER002, comments.CHAPTER002NAME, comments.CHAPTER003 },
    { "00:00:00.000", "Intro", "00:00:02.000", "Chapter 2", nil },
    "a FLAC has a pair of Vorbis comments for each chapter mark, and none for the other marks"
  )
  paw.cmd("export", { dir .. "/none.flac", wait = true, tail = 0, marks = false })
  eq(flac_comments(T.read_file(dir .. "/none.flac")).CHAPTER001, nil, "marks=false leaves them out")
  if not (have("ffmpeg") and have("ffprobe")) then return "skipped MP3, Ogg and Opus: ffmpeg and ffprobe not found" end
  for _, ext in ipairs({ "flac", "mp3", "ogg", "opus" }) do
    local path = dir .. "/song." .. ext
    if ext ~= "flac" then paw.cmd("export", { path, wait = true, tail = 0 }) end
    eq(probe_chapters(path), { "0 Intro", "2 Chapter 2" }, ext .. ": ffprobe reads the chapters")
  end
end)

--- A WAV of 2 seconds of silence at 8000 Hz with a cue point at each
--- sample offset of `offsets`, and the `adtl` chunks `texts`. Another
--- program wrote it.
local function cue_wav(path, offsets, texts)
  local function u32(n)
    return string.char(n % 256, math.floor(n / 256) % 256, math.floor(n / 65536) % 256, math.floor(n / 16777216) % 256)
  end
  local function u16(n) return string.char(n % 256, math.floor(n / 256) % 256) end
  local function chunk(id, body) return id .. u32(#body) .. body .. (#body % 2 == 1 and "\0" or "") end
  local points = {}
  for i, offset in ipairs(offsets) do
    points[i] = u32(i) .. u32(offset) .. "data" .. u32(0) .. u32(0) .. u32(offset)
  end
  local adtl = "adtl"
  for _, t in ipairs(texts or {}) do
    adtl = adtl .. chunk(t[2], u32(t[1]) .. t[3] .. "\0")
  end
  local fmt = u16(1) .. u16(1) .. u32(8000) .. u32(16000) .. u16(2) .. u16(16)
  local body = "WAVE"
    .. chunk("fmt ", fmt)
    .. chunk("data", string.rep("\0", 32000))
    .. chunk("cue ", u32(#offsets) .. table.concat(points))
    .. chunk("LIST", adtl)
  T.write_file(path, "RIFF" .. u32(#body) .. body)
end

local function marks_text()
  local out = {}
  for _, m in ipairs(paw.marks.list()) do
    out[#out + 1] = string.format("%g %s %s %s", m.beat, m.kind, m.name or "-", m.note or "-")
  end
  return out
end

test(":import puts a cue mark at each cue point of a WAV, at the place of the clip, as one undo step", function()
  T.start({ tempo = 120, checkpoint = true })
  local dir = fresh_dir("import")
  cue_wav(dir .. "/cues.wav", { 4000, 12000, 20000 }, {
    { 1, "labl", "Intro" },
    { 1, "note", "count in" },
    { 2, "labl", "Drop" },
    { 3, "labl", "After" },
  })
  paw.cursor.set_beat(4)
  keys(":import " .. dir .. "/cues.wav<CR>")
  eq(message(), "imported cues.wav: 4.0 beats on part “cues”, 2 cue points as marks", "the message counts them")
  eq(
    marks_text(),
    { "5 cue Intro count in", "7 cue Drop -" },
    "0.5 s and 1.5 s after the clip's start at beat 4; the point at 2.5 s is past the end of the clip"
  )
  keys("u")
  eq(#paw.marks.list() .. " " .. #paw.parts(), "0 0", "one u takes the part, the clip and the marks back")
end)

test(":import of a WAV with more cue points than the limit writes the marks once and names the limit", function()
  T.start({ tempo = 120, checkpoint = true })
  local dir = fresh_dir("many")
  local offsets = {}
  for i = 1, 1005 do
    offsets[i] = i * 10
  end
  cue_wav(dir .. "/many.wav", offsets)
  local writes, set = 0, api.project_set
  T.after(function() api.project_set = set end)
  api.project_set = function(changes, ...)
    if type(changes) == "table" and changes.marks then writes = writes + 1 end
    return set(changes, ...)
  end
  keys(":import " .. dir .. "/many.wav<CR>")
  api.project_set = set
  eq(
    message(),
    "imported many.wav: 4.0 beats on part “many”, 1000 cue points as marks; paw reads at most 1000 cue points, and left out 5",
    "the message names the limit and how many it left out"
  )
  eq(#paw.marks.list(), 1000, "a mark for each point that paw read")
  eq(writes, 1, "one write of the list of marks")
end)
