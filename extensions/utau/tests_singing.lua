-- Singing tests.
local T = ...
local test, eq, near, fresh, render, scratch, read_file =
  T.test, T.eq, T.near, T.fresh, T.render, T.scratch, T.read_file
local channel_peaks = T.channel_peaks
local paw = require("paw")
local api = paw.api
local fixtures = "tests/fixtures/"

-- extensions/utau sings with paw-utau-engine; its own device and what it plays
-- are tested in its tests.lua. The tests that sing need the engine
-- (PAW_UTAU_ENGINE or paw-utau-engine on the PATH) and the voicebank below in
-- OpenUtau's folder, and are skipped without them.

local SINGER = os.getenv("PAW_UTAU_TEST_SINGER") or "Kitane sno act5 VCV"
local SYLLABLES = { "- あ", "- い", "- う", "- え", "- お" }

--- The pitch of the left channel of a 16-bit render between two times, by
--- autocorrelation: the shortest lag that correlates nearly as well as the best.
local function pitch(info, from, to)
  local data = read_file(info.path)
  local at = data:find("data", 1, true) + 8
  local rate = info.sample_rate
  local x = {}
  local first = at + math.floor(from * rate) * 4
  for i = 0, math.floor((to - from) * rate) - 1 do
    local lo, hi = data:byte(first + i * 4, first + i * 4 + 1)
    local v = lo + hi * 256
    if v >= 32768 then v = v - 65536 end
    x[i + 1] = v / 32768
  end
  local min_lag, max_lag = math.floor(rate / 1000), math.floor(rate / 60)
  local w = math.min(#x - max_lag - 1, 4096)
  local r = {}
  local best = 0
  for lag = min_lag, max_lag do
    local s, e1, e2 = 0, 0, 0
    for i = 1, w do
      local a, b = x[i], x[i + lag]
      s, e1, e2 = s + a * b, e1 + a * a, e2 + b * b
    end
    r[lag] = s / math.sqrt(e1 * e2 + 1e-12)
    best = math.max(best, r[lag])
  end
  for lag = min_lag + 1, max_lag - 1 do
    if r[lag] >= 0.9 * best and r[lag] >= r[lag - 1] and r[lag] >= r[lag + 1] then return rate / lag end
  end
end

local function midi_hz(note) return 440 * 2 ^ ((note - 69) / 12) end

local utau

local function load_utau()
  if not utau then
    paw.ext.load("extensions/utau")
    utau = require("utau")
  end
  return utau
end

--- A vocal part with a clip of `pitches`, a beat each, sung on SYLLABLES.
local function vocal(pitches)
  local part = paw.add_part({ name = "Vocal" })
  part:add_device(load_utau().DEVICE)
  local list = {}
  for i, p in ipairs(pitches) do
    list[i] = { pitch = p, start = i - 1, length = 1, lyric = SYLLABLES[(i - 1) % #SYLLABLES + 1] }
  end
  local clip = part:add_clip({ start = 0, length = #pitches + 1, notes = list })
  return part, clip
end

test("vocal parts keep lyrics, properties and curves through undo and saving", function()
  fresh()
  load_utau()
  local notes = require("utau.notes")
  local part, clip = vocal({ 60, 62, 64 })
  local other = vocal({ 60 })
  paw.flush()
  local device = utau.device_of(part.id)
  local voice = api.device_get(device).params.voice
  eq(voice >= 1, true, "the device gets a voice of its own")
  eq(api.device_get(utau.device_of(other.id)).params.voice ~= voice, true, "each device its own")
  other:remove()
  utau.configure(part.id, { singer = "Someone", phonemizer = "Some.Phonemizer" })
  eq(utau.config(part.id).phonemizer, "Some.Phonemizer", "config")
  utau.configure(part.id, { singer = "Someone else" })
  eq(utau.config(part.id).phonemizer, nil, "a new singer starts from its own defaults")
  api.undo_checkpoint()
  notes.set_lyric(clip.id, 2, "ら")
  api.undo_checkpoint()
  notes.change_props(clip.id, function(p)
    require("utau.shapes").set_vb(p, { 75, 175, 25, 10, 10, 0, 0, 0 })
    return true
  end, { [1] = true })
  notes.bend(part.id, device, "pitd", 1.5, 50, 0.25)
  api.undo_checkpoint()
  eq(clip:notes()[2].lyric, "ら", "lyric")
  eq(require("utau.shapes").vb(clip:notes()[1])[2], 175, "vibrato")
  eq(notes.curve_at(part.id, device, "pitd", 1.5), 50, "pitch bend")
  eq(notes.curve_at(part.id, device, "pitd", 1), 0, "only where it was bent")
  -- The engine sees all of it.
  local snap = utau.snapshot()
  eq(#snap.vparts, 1, "one part")
  eq(snap.vparts[1].notes[2].payload:find("ら", 1, true) ~= nil, true, "the lyric is in the payload")
  eq(snap.vparts[1].notes[1].payload:find("vb", 1, true) ~= nil, true, "and the vibrato")
  local pitd
  for _, c in ipairs(snap.vparts[1].curves) do
    if c.abbr == "pitd" then pitd = c end
  end
  local peak = 0
  for _, k in ipairs(pitd.knots) do
    peak = math.max(peak, k[2])
  end
  eq(peak, 50, "and the curve")
  paw.undo()
  eq(notes.lane(part.id, device, "pitd"), nil, "undo takes the curve away")
  eq(clip:notes()[1].meta and clip:notes()[1].meta.utau, nil, "and the vibrato")
  eq(clip:notes()[2].lyric, "ら", "but not the lyric before them")
  paw.undo()
  eq(clip:notes()[2].lyric, "- い", "and then the lyric")
  paw.redo()
  paw.redo()
  local path = paw.project.save(scratch .. "/vocal")
  fresh()
  paw.project.load(path)
  part = paw.parts()[1]
  device = utau.device_of(part.id)
  clip = part:clips()[1]
  eq(clip:notes()[2].lyric, "ら", "the lyric is loaded")
  eq(require("utau.shapes").vb(clip:notes()[1])[1], 75, "the vibrato is loaded")
  eq(utau.config(part.id).singer, "Someone else", "the singer is loaded")
  eq(notes.lane(part.id, device, "pitd") ~= nil, true, "the curve is loaded")
  eq(notes.curve_at(part.id, device, "pitd", 1.5), 50, "with its points")
end)

test("OpenUtau projects import as vocal parts", function()
  fresh()
  load_utau()
  if not utau.engine.find() then return "skipped: paw-utau-engine not found (set PAW_UTAU_ENGINE)" end
  local ok, ids = pcall(require("utau.import").file, fixtures .. "vocal.ustx")
  eq(ok, true, "imported: " .. tostring(ids))
  local part = paw.part(ids[1])
  eq(part.name, "Imported vocal", "a vocal part per OpenUtau part")
  eq(utau.config(part.id).singer, "Kitane sno act5 VCV", "with its singer")
  eq(paw.project.tempo, 100, "the tempo")
  local clip = part:clips()[1]
  eq(clip.start .. "/" .. clip.length, "2/5", "a clip per part")
  local notes = clip:notes()
  eq(#notes, 3, "notes")
  eq(
    notes[2].lyric .. "/" .. notes[2].start .. "/" .. notes[2].length .. "/" .. notes[2].pitch,
    "- い/1/2/64",
    "a note"
  )
  eq(notes[1].meta.utau.tu, 15, "tuning")
  eq(require("utau.shapes").vb(notes[2])[1], 60, "vibrato")
  local n = require("utau.notes")
  eq(n.curve_at(part.id, utau.device_of(part.id), "dyn", 3), -60, "curves become lanes")
end, { tier = "release" })

test("a phrase with lyrics is sung at the notes' pitch, and offline renders wait for it", function()
  fresh()
  local why = T.utau_need_singer()
  if why then return why end
  paw.project.tempo = 120
  local part = vocal({ 57, 60, 64 })
  utau.configure(part.id, { singer = SINGER })
  -- Rendering waits until the singing is final, so no waiting here.
  local info = render({ bits = 16, tail = 0 })
  eq(utau.rendered(part.id), true, "the render waited for the engine")
  eq(channel_peaks(info, 0.1, 0.4) > 0.05, true, "the vocal is in the render")
  for i, note in ipairs({ 57, 60, 64 }) do
    local f = pitch(info, (i - 1) * 0.5 + 0.15, (i - 1) * 0.5 + 0.45)
    near(f or 0, midi_hz(note), midi_hz(note) * 0.03, "note " .. i .. " is sung at its pitch")
  end
  -- The same project renders the same audio.
  local again = render({ bits = 16, tail = 0 })
  eq(read_file(again.path) == read_file(info.path), true, "offline renders are deterministic")
  -- And it sounds while the song plays.
  paw.transport.seek(0)
  paw.transport.play()
  local loudest = 0
  T.until_(function()
    loudest = math.max(loudest, T.meter(part))
    return paw.transport.position >= 1.5
  end, "the playhead at beat 1.5")
  paw.transport.stop()
  eq(loudest > 0.05, true, "heard while playing")
end, { tier = "release" })

test("changing a lyric or a note sings it again", function()
  fresh()
  local why = T.utau_need_singer()
  if why then return why end
  paw.project.tempo = 120
  local part, clip = vocal({ 60, 60 })
  local device = utau.device_of(part.id)
  utau.configure(part.id, { singer = SINGER })
  local function hashes()
    eq(utau.finish(120), true, "the engine finished")
    local out = {}
    for _, p in ipairs(utau.voices.list(device)) do
      out[#out + 1] = p.hash
    end
    table.sort(out)
    return table.concat(out, " ")
  end
  local first = hashes()
  eq(first ~= "", true, "phrases are with the device")
  local notes = require("utau.notes")
  notes.set_lyric(clip.id, 2, "- お")
  paw.flush()
  local second = hashes()
  eq(second ~= first, true, "a new lyric is sung again")
  local list = clip:notes()
  list[2].pitch = 67
  clip:set_notes(list)
  paw.flush()
  eq(hashes() ~= second, true, "so is a new pitch")
  local info = render({ bits = 16, tail = 0 })
  near(pitch(info, 0.65, 0.95) or 0, midi_hz(67), midi_hz(67) * 0.03, "at the new pitch")
end, { tier = "release" })

test("a vocal clip in the piano roll shows the phonemes that the engine sang, and + moves one 5 ticks", function()
  fresh()
  local why = T.utau_need_singer()
  if why then return why end
  paw.project.tempo = 120
  local part, clip = vocal({ 60, 62, 64 })
  utau.configure(part.id, { singer = SINGER })
  eq(utau.finish(120), true, "the engine sang the clip")
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  paw.keymap.feed("<CR>")
  local roll = paw.ui.views:get("pianoroll")
  roll:set(62, 1)
  local function second()
    local of = require("utau.singer").controls[4].of
    return of(clip:notes()[2], clip:get())
  end
  local sang, waits = second()
  eq(#sang > 0 and not waits, true, "the roll shows the phonemes of the engine")
  local last = sang[#sang]
  paw.keymap.feed("]p" .. string.rep("]p", #sang - 1) .. "+")
  eq(clip:notes()[2].meta.utau.phonemes[#sang].tick, last.tick + paw.timegrid.TPQ / 96, "the roll keeps 5 ticks later")
  eq(utau.finish(120), true, "the engine sang it again")
  local now = second()
  eq(now[#now].tick, last.tick + paw.timegrid.TPQ / 96, "the engine sings the phoneme 5 ticks of 480 later")
  paw.ui.focus("arrange")
end, { tier = "release" })

test(
  "a classic English voicebank with no phonemizer of its own sings English lyrics with an English phonemizer",
  function()
    fresh()
    load_utau()
    local english = os.getenv("PAW_UTAU_TEST_EN_SINGER")
    if not english then
      return "skipped: set PAW_UTAU_TEST_EN_SINGER to a classic English voicebank that names no phonemizer"
    end
    local why = T.utau_need_singer()
    if why then return why end
    if not utau.find_singer(english) then return "skipped: voicebank " .. english .. " is not installed" end
    local part = paw.add_part({ name = "Lead" })
    part:add_device(utau.DEVICE)
    local list = {}
    for i, word in ipairs({ "the", "love", "is", "mine" }) do
      list[i] = { pitch = 60, start = i - 1, length = 1, lyric = word }
    end
    part:add_clip({ start = 0, length = 5, notes = list })
    utau.configure(part.id, { singer = english })
    eq(utau.finish(120), true, "the engine sang the clip")
    eq(
      require("utau.sung").language(utau.chosen[part.id] or "", utau.phonemizers),
      "EN",
      "an English phonemizer sang it"
    )
  end,
  { tier = "release" }
)

--- How far the pitch of `info` swings between two times, in cents.
local function heard_swing(info, from, to)
  local low, high = math.huge, 0
  for at = from, to, 0.03 do
    local f = pitch(info, at, at + 0.045)
    low, high = math.min(low, f or low), math.max(high, f or high)
  end
  return 1200 * math.log(high / low) / math.log(2)
end

--- How far the pitch that the engine sang for `clip` swings between two
--- beats, in cents.
local function sung_swing(clip, from, to)
  local got = utau.pitch[clip.id]
  local low, high = math.huge, -math.huge
  for tick = from * 480, to * 480, got.step do
    low, high = math.min(low, got.ticks[tick]), math.max(high, got.ticks[tick])
  end
  return high - low
end

test("a DiffSinger voice sings what the notes of a line show", function()
  fresh()
  load_utau()
  local italian = os.getenv("PAW_UTAU_TEST_IT_SINGER")
  if not italian then
    return "skipped: set PAW_UTAU_TEST_IT_SINGER to a DiffSinger voicebank that sings Italian and has a pitch model"
  end
  local why = T.utau_need_singer(italian)
  if why then return why end
  paw.project.tempo = 120
  local part = paw.add_part({ name = "Marina" })
  part:add_device(utau.DEVICE)
  local lyrics = { "u-", "-", "no_ad", "la" }
  local list = {}
  for i, lyric in ipairs(lyrics) do
    list[i] = { pitch = 57, start = i - 1, length = i == #lyrics and 2 or 1, lyric = lyric }
  end
  list[5] = { pitch = 57, start = 6, length = 1, lyric = "-" }
  local clip = part:add_clip({ start = 0, length = 7, notes = list })
  utau.configure(part.id, {
    singer = italian,
    phonemizer = "OpenUtau.Core.DiffSinger.DiffSingerItalianPhonemizer",
  })
  eq(utau.finish(180), true, "the engine sang the clip")
  local sang = {}
  for i in ipairs(lyrics) do
    local names = {}
    for k, p in ipairs(utau.phonemes[clip.id].notes[i] or {}) do
      names[k] = p.phoneme:match("[^/]+$")
    end
    sang[i] = table.concat(names, " ")
  end
  eq(sang, { "u", "", "n o a d", "l a" }, "the vowels that the notes show")
  local marks = {}
  for i, d in ipairs(paw.diagnostic.get(clip.id)) do
    marks[i] = d.rule .. " " .. d.notes[1]
  end
  eq(marks, { "phonemes 5" }, "only the `-` after a rest has no vowel to hold")

  local function sung_with(change)
    change()
    paw.flush()
    eq(utau.finish(180), true, "the engine sang it again")
    return sung_swing(clip, 3.5, 4.5)
  end
  local model = sung_swing(clip, 3.5, 4.5)
  eq(model > 0, true, "the pitch model sings the held note")
  local plain = sung_with(function() require("utau.renderer").ai_pitch(part.id, false) end)
  eq(plain, 0, "with AI pitch off, the voice sings the note alone")
  local vibrato = sung_with(function()
    require("utau.renderer").ai_pitch(part.id, true)
    local notes = clip:notes()
    notes[5] = nil
    notes[4].meta = { utau = { vb = { on = true, length = 90, period = 185, depth = 80 } } }
    clip:set_notes(notes)
  end)
  eq(vibrato > model + 80, true, "the pitch swings " .. model .. " c, and " .. vibrato .. " c with a vibrato of 160 c")
  local heard = heard_swing(render({ bits = 16, tail = 0 }), 1.75, 2.25)
  eq(heard > 80, true, "the vibrato is heard: " .. heard .. " c")
end, { tier = "release" })
