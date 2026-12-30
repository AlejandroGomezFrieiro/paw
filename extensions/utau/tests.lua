-- Tests of the utau extension: the vocal clip in the piano roll, curves that follow
-- their clips, export, freezing, singer presets, installing singers,
-- harmony and doubling, and the renderer's own features. Loaded by
-- tests/suite.lua with its helpers. Tests that sing need paw-utau-engine and
-- the test voicebank, and are skipped without them.
local T = ...
io.stdout:setvbuf("line")
local api = paw.api
local eq, near, test, fails = T.eq, T.near, T.test, T.fails

local SINGER = os.getenv("PAW_UTAU_TEST_SINGER") or "Kitane sno act5 VCV"

local utau
local function load()
  if not (paw.ext.loaded.utau and paw.ext.loaded.utau.ok) then paw.ext.load("extensions/utau") end
  utau = require("utau")
  return utau
end

--- Skip unless the engine runs and has the voicebank `singer`, or the test
--- voicebank.
local function need_singer(singer)
  singer = singer or SINGER
  load()
  -- The voicebanks are read where PAW_UTAU_OPENUTAU_DIR says, never from
  -- a home folder the test did not name.
  if paw.opt.utau_openutau_dir == "" and not os.getenv("PAW_UTAU_OPENUTAU_DIR") then
    return "skipped: set PAW_UTAU_OPENUTAU_DIR to the OpenUtau folder with the test voicebank"
  end
  if not utau.engine.find() then return "skipped: paw-utau-engine not found (set PAW_UTAU_ENGINE)" end
  utau.engine.start()
  if not utau.wait(function() return #utau.singers > 0 end, 60) then
    return "skipped: paw-utau-engine did not start: " .. tostring(utau.engine.reason)
  end
  if not utau.find_singer(singer) or utau.find_singer(singer).id ~= singer then
    return "skipped: voicebank " .. singer .. " is not installed"
  end
end

T.utau_need_singer = need_singer

local SYLLABLES = { "- あ", "- い", "- う", "- え", "- お" }

--- A vocal part with a clip of `pitches` from `at`, a beat each.
local function vocal(name, pitches, at)
  local part = paw.add_part({ name = name or "Vocal" })
  part:add_device(load().DEVICE)
  local list = {}
  for i, p in ipairs(pitches or { 60, 62, 64, 65 }) do
    list[i] = { pitch = p, start = i - 1, length = 1, lyric = SYLLABLES[(i - 1) % #SYLLABLES + 1] }
  end
  local clip = part:add_clip({ start = at or 0, length = #list, notes = list, name = "verse" })
  return part, clip
end

local function curve(part, abbr, beat)
  return require("utau.notes").curve_at(part.id, utau.device_of(part.id), abbr, beat)
end

--- The part's dynamics and pitch at some beats, as text: "dyn@4=-50 ...".
local function curves(part, beats)
  local out = {}
  for _, b in ipairs(beats) do
    local function r(v) return math.floor(v * 10 + 0.5) / 10 end
    out[#out + 1] = string.format("%g:%g/%g", b, r(curve(part, "dyn", b)), r(curve(part, "pitd", b)))
  end
  return table.concat(out, " ")
end

--- A vocal part with a clip at beats 4..8 and curves drawn under it.
local function sung()
  T.fresh()
  load()
  local part, clip = vocal("Lead", { 60, 62, 64, 65 }, 4)
  local n = require("utau.notes")
  local device = utau.device_of(part.id)
  n.stroke(part.id, device, "dyn", { { 4, -50 }, { 6, 30 }, { 8, -20 } })
  n.stroke(part.id, device, "pitd", { { 5, 100 }, { 7, -100 } })
  paw.flush()
  api.undo_checkpoint()
  return part, clip
end

-- The device -----------------------------------------------------------------------

local ffi = require("ffi")

--- A sine of `freq` Hz lasting `seconds` at `rate`, as 32-bit floats.
local function sine(freq, seconds, rate)
  local n = math.floor(seconds * rate)
  local buf = ffi.new("float[?]", n)
  for i = 0, n - 1 do
    buf[i] = 0.5 * math.sin(2 * math.pi * freq * i / rate)
  end
  return ffi.string(buf, n * 4)
end

--- The left channel of a 32-bit render, as a float array counted from 0
--- (kept alive with the string it points into), and its length.
local function floats(info)
  local data = T.read_file(info.path)
  local at = data:find("data", 1, true) + 8
  local frames = math.floor((#data - at + 1) / 8)
  local all = ffi.cast("const float *", ffi.cast("const char *", data) + at - 1)
  local left = ffi.new("float[?]", frames)
  for i = 0, frames - 1 do
    left[i] = all[i * 2]
  end
  return left, frames
end

--- A vocal part with a clip and no notes: what it plays is what it is given.
local function voice_part(name)
  local part = paw.add_part({ name = name })
  part:add_device(load().DEVICE)
  part:add_clip({ start = 0, length = 8 })
  utau.assign_voices()
  return part, utau.device_of(part.id)
end

--- Run `fn` with the engine kept off, so that it does not sing over the
--- phrases a test gives a device itself.
local function without_engine(fn)
  load()
  local start = utau.engine.start
  utau.engine.stop()
  utau.engine.start = function() return false end
  local ok, err = pcall(fn)
  utau.engine.start = start
  if not ok then error(err, 0) end
end

test("utau: the device plays the phrases it is given, in time", function()
  T.fresh()
  load()
  paw.project.tempo = 120
  local t, device = voice_part("Voice")
  local v = utau.voices
  v.put(device, "11", 1.0, 44100, 1, 1, sine(330, 1.0, 44100))
  v.put(device, "12", 2.5, 44100, 1, 1, sine(440, 0.5, 44100))
  eq(#v.list(device), 2, "two phrases")
  v.put(device, "12", 2.5, 44100, 1, 0, sine(220, 0.5, 44100))
  eq(v.list(device)[2].quality, 1, "a draft does not replace final audio")
  fails(function() v.put(device, "1", 0, 44100, 1, 1, "abc") end, "whole frames", "bad audio")
  fails(function() api.device_call(device, "nothing") end, "no method", "unknown call")
  local info = T.render({ bits = 16, ["end"] = 8, tail = 0 })
  eq(T.channel_peaks(info, 0.1, 0.9) < 0.001, true, "silent before the first phrase")
  near(T.channel_peaks(info, 1.1, 1.9), 0.5, 0.02, "the first phrase plays at its time")
  near(T.frequency(info, 1.1, 1.9), 330, 5, "at its pitch")
  near(T.frequency(info, 2.55, 2.95), 440, 6, "the second at its own")
  eq(T.channel_peaks(info, 3.1, 3.9) < 0.001, true, "silent after")
  v.keep(device, { "12" })
  eq(#v.list(device), 1, "one kept")
  info = T.render({ bits = 16, ["end"] = 8, tail = 0 })
  eq(T.channel_peaks(info, 1.1, 1.9) < 0.001, true, "a phrase that is not kept is gone")
  -- And while the song plays.
  paw.transport.seek(5)
  paw.transport.play()
  local loudest = 0
  T.until_(function()
    loudest = math.max(loudest, T.meter(t))
    return paw.transport.position >= 5.9
  end, "the playhead at beat 5.9")
  paw.transport.stop()
  eq(loudest > 0.2, true, "heard while playing")
  v.clear(device)
  eq(#v.list(device), 0, "cleared")
end)

test("utau: a device made later, a render's own and the one playing live sound exactly the same", function()
  without_engine(function()
    T.fresh()
    load()
    paw.project.tempo = 120
    local first, device = voice_part("First")
    local voice = utau.voices.voice_of(device)
    local rate = T.render({ bits = 32, ["end"] = 1, tail = 0 }).sample_rate
    -- At the project's rate, so that what is played is the samples as given.
    local raw = sine(523.25, 1.5, rate)
    utau.voices.put(device, "7", 0.5, rate, 1, 1, raw)
    -- The part that was given the phrase goes; a new one takes its voice.
    first:remove()
    local part = paw.add_part({ name = "Later" })
    local later = part:add_device(utau.DEVICE, { voice = voice })
    part:add_clip({ start = 0, length = 8 })
    paw.flush()
    eq(utau.voices.voice_of(later.id), voice, "the new device has the voice")
    eq(#utau.voices.list(later.id), 1, "and knows its phrase, given before it was made")
    local given = ffi.cast("const float *", raw)
    local at = math.floor(0.5 * rate + 0.5)
    local count = math.floor(1.5 * rate)
    -- Live: what the device plays while the song plays, kept by the device.
    api.device_call(later.id, "capture", "0.25 2.25")
    paw.transport.seek(0)
    paw.transport.play()
    T.until_(function() return paw.transport.position > 4.6 end, "the song to play past 2.25 s", 10000)
    paw.transport.stop()
    local captured = api.device_call(later.id, "captured")
    local live = ffi.cast("const float *", captured)
    local from = math.floor(0.25 * rate + 0.5)
    local differ = 0
    for i = 0, count - 1 do
      if live[at - from + i] ~= given[i] then differ = differ + 1 end
    end
    eq(differ, 0, "live, the device plays the samples bit for bit as they were given")
    eq(live[at - from - 1], 0, "and nothing before them")
    -- The render's own device, through the part's fader and the master's:
    -- the render must be the samples given times the gain a fader has at its
    -- centre, twice, rounded as the mixer rounds.
    local left, frames = floats(T.render({ bits = 32, ["end"] = 6, tail = 0 }))
    eq(frames > at + count, true, "the render is long enough")
    local loudest = 0
    for i = 0, count - 1 do
      if math.abs(given[i]) > math.abs(given[loudest]) then loudest = i end
    end
    local g = ffi.new("union { float f; int32_t i; }")
    g.f = math.sqrt(left[at + loudest] / given[loudest])
    local base, matched = g.i, false
    local product = ffi.new("float[1]")
    for ulps = -4, 4 do
      g.i = base + ulps
      local all = true
      for i = 0, count - 1 do
        product[0] = given[i] * g.f
        product[0] = product[0] * g.f
        if product[0] ~= left[at + i] then
          all = false
          break
        end
      end
      matched = matched or all
    end
    eq(matched, true, "offline, the render's own device plays the same samples, bit for bit")
    eq(left[at - 1], 0, "and nothing before them")
  end)
end)

test("utau: a vocal part is a kind of part: made, shown, described and opened as one", function()
  T.fresh()
  load()
  paw.ui.focus("arrange")
  T.keys("<localleader>Vt")
  while paw.ui.float do
    paw.ui.close()
  end
  local part = paw.parts()[#paw.parts()]
  eq(paw.part_kinds.of(part.id), "vocal", "the key makes a vocal part")
  eq(utau.device_of(part.id) ~= nil, true, "with the singing device")
  utau.configure(part.id, { singer = "Someone" })
  eq(paw.part_kinds.describe(part.id), "Vocal part · Someone", "described with its singer")
  local screen = table.concat(api.ui_snapshot(120, 30), "\n")
  eq(screen:find(" V Vocal", 1, true) ~= nil, true, "the header shows V before the name, a column clear of it")
  local clip = part:add_clip({ start = 0, length = 2, notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0.5)
  paw.cmd("clip.edit")
  eq(paw.ui.focused, "pianoroll", "clip.edit opens the piano roll")
  eq(paw.ui.views:get("pianoroll"):clip().id, clip.id, "on the clip")
  paw.ui.focus("arrange")
  -- A vocal part from before there were kinds of part: it has the device.
  local old = paw.add_part({ name = "Old vocal" })
  old:add_device(utau.DEVICE)
  eq(paw.part_kinds.of(old.id), "vocal", "a part with the device is a vocal part")
  -- utau.voice makes the cursor part one, without asking for a singer.
  local plain = paw.add_part({ name = "Plain" })
  paw.cursor.set_part(plain)
  paw.cmd("utau.voice")
  eq(
    plain:get().kind .. " " .. tostring(utau.device_of(plain.id) ~= nil),
    "vocal true",
    "utau.voice makes it a vocal part"
  )
end)

--- The lyric that the engine reads for each note, for a phonemizer of
--- words, one of words that takes them apart, and one of syllables. A row
--- gives the lyrics of the notes, a beat each: `.` is a note with no lyric,
--- and `|` a rest of two beats, which ends a phrase. A note whose words the
--- engine takes apart shows each word with the place of its syllable.
local PAYLOAD = {
  { "twin- kle", "twinkle +", "twinkle +", "twin kle" },
  { "twin- - kle", "twinkle +~ +", "twinkle +~ +", "twin + kle" },
  { "twin- . kle", "twinkle +~ +", "twinkle +~ +", "twin + kle" },
  { "la - _ +~", "la +~ +~ +~", "la +~ +~ +~", "la + + +" },
  {
    "u- no_ad - la",
    "unoad + +~ la",
    "u<u.no:1> noad<u.no:2,ad:1> +~ la",
    "u noad + la",
  },
  {
    "dón- de_es- tás",
    "dóndeestás + +",
    "dón<dón.de:1> dees<dón.de:2,es.tás:1> tás<es.tás:2>",
    "dón dees tás",
  },
  { "u- no[n] ad", "uno[n] + ad", "u<u.no:1> no[n] ad", "u no[n] ad" },
  { "my dar- | ling", "my dar ling", "my dar ling", "my dar ling" },
  { "twin- R kle", "twin R kle", "twin R kle", "twin R kle" },
  { "read[r iy d] me", "read[r iy d] me", "read[r iy d] me", "read[r iy d] me" },
  { "さ く ら", "さ く ら", "さ く ら", "さ く ら" },
  { "la . la", "la a la", "la a la", "la a la" },
}

test("utau: a held vowel is +~ and a syllable + for a phonemizer of words, and _ keeps two words apart", function()
  load()
  local sung = require("utau.sung")
  for _, row in ipairs(PAYLOAD) do
    for i, reads in ipairs({ { mode = "words" }, { mode = "words", apart = true }, { mode = "syllables" } }) do
      local notes, at = {}, 0
      for word in row[1]:gmatch("%S+") do
        if word == "|" then
          at = at + 2
        else
          local lyric = word ~= "." and word or nil
          notes[#notes + 1] = { start = at, length = 1, lyric = lyric, mode = reads.mode, apart = reads.apart }
          at = at + 1
        end
      end
      local lyrics, pieces = sung.lyrics(notes, 0.5, "a")
      for n, list in pairs(pieces) do
        local words = {}
        for k, piece in ipairs(list) do
          words[k] = table.concat(piece.syllables, ".") .. ":" .. piece.index
        end
        lyrics[n] = lyrics[n] .. "<" .. table.concat(words, ",") .. ">"
      end
      eq(table.concat(lyrics, " "), row[i + 1], row[1] .. " for reader " .. i)
    end
  end
end)

--- The mode of a phonemizer: by the language that the engine lists, else
--- by its name.
local MODES = {
  { "OpenUtau.Core.DiffSinger.DiffSingerItalianPhonemizer", {}, "words apart" },
  { "OpenUtau.Core.DiffSinger.DiffSingerJapanesePhonemizer", {}, "syllables" },
  { "OpenUtau.Plugin.Builtin.JapaneseVCVPhonemizer", {}, "syllables" },
  { "OpenUtau.Plugin.Builtin.ArpasingPhonemizer", {}, "words" },
  { "Some.Kana", { { id = "Some.Kana", language = "ja" } }, "syllables" },
  { "Some.Spanish", { { id = "Some.Spanish", language = "ES" } }, "words" },
  { "", {}, "words" },
}

test("utau: a phonemizer reads words or syllables by its language, else by its name", function()
  load()
  local sung = require("utau.sung")
  for _, row in ipairs(MODES) do
    local reads = sung.mode(row[1], row[2]) .. (sung.apart(row[1], row[2]) and " apart" or "")
    eq(reads, row[3], row[1] .. " reads " .. row[3])
  end
end)

local ENGLISH = "OpenUtau.Plugin.Builtin.ArpasingPhonemizer"
local JAPANESE = "OpenUtau.Plugin.Builtin.JapaneseVCVPhonemizer"

--- The lyric of each note that the engine reads, from its payload.
local function sent_lyrics(clip)
  local mp = require("utau.msgpack")
  local vpart
  for _, v in ipairs(utau.snapshot().vparts) do
    if v.clip == clip.id then vpart = v end
  end
  local out = {}
  for i, n in ipairs(vpart.notes) do
    out[i] = mp.decode(n.payload, 1).ly
  end
  return table.concat(out, " ")
end

--- A vocal part Lead, its phonemizer English, with the clip Words of three
--- notes C4 D4 E4 with no lyric from beat 0, open in the piano roll on its
--- first note.
local function lead_in_roll()
  T.start()
  load()
  paw.opt.note_grid, paw.opt.note_zoom = "1/16", 4
  local part = paw.add_part({ name = "Lead" })
  part:add_device(utau.DEVICE)
  utau.configure(part.id, { phonemizer = ENGLISH })
  local list = {}
  for i, pitch in ipairs({ 60, 62, 64 }) do
    list[i] = { pitch = pitch, start = i - 1, length = 1, velocity = 90 }
  end
  local clip = part:add_clip({ name = "Words", start = 0, length = 4, notes = list })
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(0)
  paw.flush()
  api.undo_checkpoint()
  T.keys("<CR>")
  paw.ui.views:get("pianoroll"):set(60, 0)
  T.settle()
  return part, clip
end

--- Make the engine look connected, with no Hello of it yet, until the test
--- ends. A real engine that an earlier test started is not heard. Gives the
--- list that takes the frames sent to the engine.
local function fake_engine()
  local engine = utau.engine
  local was = {
    connected = engine.connected,
    send = engine.send,
    pump = engine.pump,
    state = engine.state,
    info = engine.info,
  }
  local frames = {}
  engine.connected, engine.state = function() return true end, "ready"
  engine.send = function(frame)
    frames[#frames + 1] = frame
    return true
  end
  engine.pump = function() end
  engine.info = nil
  T.after(function()
    for name in pairs({ connected = true, send = true, pump = true, state = true, info = true }) do
      engine[name] = was[name]
    end
    engine.on_connect()
  end)
  engine.on_connect()
  return frames
end

--- Let the fake engine say that part `part` has the phrases `list`, each
--- `{ hash, start, stop, state }`, with half a second of sound for each
--- final one: a tone, or silence with `silent`.
local function engine_sings(part, list)
  local proto = require("utau.proto")
  local handlers = utau.engine.handlers
  local phrases = {}
  for i, p in ipairs(list) do
    phrases[i] = { hash = p[1], start = p[2], stop = p[3], state = proto.state[p[4] or "final"] }
  end
  handlers.PhraseLayout({ part = tostring(part.id), seq = 1000000, phrases = phrases })
  for _, p in ipairs(list) do
    if (p[4] or "final") == "final" then
      local raw = p.silent and ("\0"):rep(22050 * 4) or sine(330, 0.5, 44100)
      handlers.PhraseAudio({
        part = tostring(part.id),
        hash = p[1],
        start = p[2],
        rate = 44100,
        channels = 1,
        quality = 1,
        frames = 22050,
        seq = 1000000,
        purpose = 0,
      }, { raw = raw })
    end
  end
end

--- The count of frames of the message `name` in `frames`.
local function frames_of(frames, name)
  local kind, count = require("utau.proto").type[name], 0
  for _, frame in ipairs(frames) do
    if frame:byte(5) == kind then count = count + 1 end
  end
  return count
end

test(
  "utau: lyrics typed with \\w in the piano roll go to the engine as words, or as syllables by the phonemizer",
  function()
    local _, clip = lead_in_roll()
    eq(paw.ui.focused, "pianoroll", "Enter opens the vocal clip in the piano roll")
    T.keys("\\wtwin-kle star<CR>")
    eq(sent_lyrics(clip), "twinkle + star", "a phonemizer of words gets the word, then +")
    local listed = utau.phonemizers
    T.after(function() utau.phonemizers = listed end)
    utau.phonemizers = { { id = ENGLISH, language = "EN" }, { id = JAPANESE, language = "JA" } }
    T.keys(":note.set po=" .. JAPANESE .. "<CR>")
    eq(sent_lyrics(clip), "twin kle star", "a note with a phonemizer of syllables starts a word of syllables")
  end
)

--- Two notes of a beat with a rest between them, the lyric of the second, and
--- the ticks that the engine gets for the first: a lyric that goes on fills
--- a rest up to `paw.opt.phrase_rest`, and a longer one is silent.
local RESTS = {
  { 0, "-", 480 },
  { 0.4, "-", 672 },
  { 0.5, "-", 720 },
  { 0.6, "-", 480 },
  { 4, "-", 480 },
  { 0.5, "mor", 720 },
  { 4, "mor", 480 },
}

test("utau: a held vowel fills a short rest, and a rest that ends the phrase is silent", function()
  local _, clip = lead_in_roll()
  paw.opt.phrase_rest = 0.5
  for _, row in ipairs(RESTS) do
    clip:set_notes({
      { pitch = 60, start = 0, length = 1, lyric = "a-" },
      { pitch = 60, start = 1 + row[1], length = 1, lyric = row[2] },
    })
    eq(utau.snapshot().vparts[1].notes[1].dur, row[3], row[2] .. " after a rest of " .. row[1])
  end
end)

test("utau: \\w with no note at the cursor takes the typed text, changes nothing and says why", function()
  local _, clip = lead_in_roll()
  paw.ui.views:get("pianoroll"):set(72, 0)
  T.keys("\\wCdd<CR>")
  eq(#clip:notes(), 3, "the text does not run as keys")
  eq(clip:notes()[1].lyric, nil, "no note gets a lyric")
  eq(paw.ui.message.text, "no note at the cursor: `w` goes to the next note: no lyric typed")
end)

test("utau: ~ in the piano roll switches the vibrato that the engine sings on and off, one undo step each", function()
  local _, clip = lead_in_roll()
  local mp = require("utau.msgpack")
  local function vibrato()
    local note = utau.snapshot().vparts[1].notes[1]
    return mp.decode(note.payload, 1).vb ~= nil
  end
  T.keys("~")
  eq(clip:notes()[1].meta.utau.vb, { on = true }, "the note keeps the switch")
  eq(vibrato(), true, "the engine sings the vibrato")
  T.keys("~")
  eq(vibrato(), false, "~ again switches it off")
  T.keys("u")
  eq(vibrato(), true, "one u takes back the switch")
end)

test(
  "utau: + on a phoneme in the piano roll moves its start 5 ticks of 480, which the engine gets as an offset",
  function()
    local _, clip = lead_in_roll()
    local sent_vpart = utau.sent_vpart
    T.after(function()
      utau.sent_vpart = sent_vpart
      utau.phonemes[clip.id], utau.own[clip.id] = nil, nil
    end)
    utau.sent_vpart = function(id) return id == clip.id and { ids = { ["0:60"] = 1 } } or sent_vpart(id) end
    utau.phonemes[clip.id] =
      { seq = 1, notes = { { { phoneme = "t", alias = "", start = -30 }, { phoneme = "ih", alias = "", start = 0 } } } }
    utau.own[clip.id] = { ["0:60"] = { { phoneme = "t", tick = -30 * 128 }, { phoneme = "ih", tick = 0 } } }
    T.keys("\\wtin<CR>]p]p+")
    eq(clip:notes()[1].meta.utau.phonemes[2].tick, paw.timegrid.TPQ / 96, "the vowel starts 5/480 of a beat later")
    eq(utau.snapshot().vparts[1].notes[1].offsets, { { index = 1, offset = 5 } }, "the engine moves it 5 ticks")
    T.keys("u")
    eq(utau.snapshot().vparts[1].notes[1].offsets, nil, "one u gives back the phonemes of the phonemizer")
  end
)

test("utau: a phoneme start that moved is sent again when the phonemes arrive, also after its note moved", function()
  local _, clip = lead_in_roll()
  local engine = utau.engine
  fake_engine()
  T.after(function()
    utau.phonemes[clip.id], utau.own[clip.id] = nil, nil
  end)
  local function sang(pos)
    engine.handlers.Phonemes({
      vpart = tostring(clip.id),
      seq = 1000000,
      notes = {
        {
          id = 1,
          phonemes = {
            { phoneme = "t", alias = "", start = pos - 30 },
            { phoneme = "ih", alias = "", start = pos },
          },
        },
      },
    })
    T.settle()
  end
  local function sent_offsets() return utau.sent_vpart(clip.id).notes[1].offsets end
  T.keys("\\wtin<CR>")
  T.settle()
  sang(utau.sent_vpart(clip.id).notes[1].pos)
  T.keys("]p]p+")
  T.settle()
  eq(sent_offsets(), { { index = 1, offset = 5 } }, "the engine gets the offset of the phoneme that moved")
  T.keys(">in")
  T.settle()
  eq(sent_offsets()[1].offset, nil, "a note that moved has a new key, and its offset waits for its phonemes")
  sang(utau.sent_vpart(clip.id).notes[1].pos)
  eq(sent_offsets(), { { index = 1, offset = 5 } }, "it is sent when the phonemes of the new place come")
end)

--- The entries of the Problems list about the notes of utau, by rule.
local function utau_problems(rule)
  local out = {}
  for _, e in ipairs(paw.qf.fed("diagnostic") or {}) do
    if e.text:find("^" .. rule .. ": ") then out[#out + 1] = e.text end
  end
  return out
end

test("utau: English lyrics on a Japanese phonemizer give a warning and one quickfix entry per note", function()
  local part, clip = lead_in_roll()
  local listed = utau.phonemizers
  T.after(function() utau.phonemizers = listed end)
  utau.phonemizers = {
    { id = ENGLISH, name = "EN ARPA", language = "EN" },
    { id = JAPANESE, name = "JA VCV", language = "JA" },
  }
  T.keys(":utau.phonemizer " .. JAPANESE .. "<CR>\\wlove zón ka<CR>")
  T.settle()
  local entries = utau_problems("lyric%-language")
  eq(#entries, 2, "love and zón (Latin letters with an accent) have an entry, ka reads as kana")
  eq(
    entries[1],
    "lyric-language: `love` is in Latin letters, and the phonemizer reads Japanese: select its notes and type"
      .. " `:note.set po=ArpasingPhonemizer`, or `:utau.phonemizer` for the part"
  )
  eq(
    paw.ui.message.text:match("^utau: Lead: 2 notes cannot be sung") ~= nil,
    true,
    "a message says it: " .. paw.ui.message.text
  )
  local d = paw.diagnostic.get({ namespace = "utau" })[1]
  paw.diagnostic.apply(d)
  T.settle()
  eq(utau.config(part.id).phonemizer, ENGLISH, "the fix gives the part the English phonemizer of its family")
  eq(#utau_problems("lyric%-language"), 0, "and the notes have no problem then")
  eq(clip:notes()[1].lyric, "love", "the lyrics stay")
end)

test("utau: a note with its own phonemizer (po) is read by that phonemizer, not by the part's", function()
  lead_in_roll()
  local listed = utau.phonemizers
  T.after(function() utau.phonemizers = listed end)
  utau.phonemizers =
    { { id = ENGLISH, name = "EN ARPA", language = "EN" }, { id = JAPANESE, name = "JA VCV", language = "JA" } }
  T.keys(":utau.phonemizer " .. JAPANESE .. "<CR>\\wlove night<CR>")
  T.keys(":note.set po=" .. ENGLISH .. "<CR>")
  T.settle()
  eq(
    #utau_problems("lyric%-language"),
    1,
    "only night is a problem: love sings with the English phonemizer of its note"
  )
end)

test("utau: a sync reads again only the vocal clips whose notes or voice changed", function()
  local part, clip = lead_in_roll()
  local chorus =
    part:add_clip({ name = "Chorus", start = 8, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
  local listed = utau.phonemizers
  utau.phonemizers =
    { { id = ENGLISH, name = "EN ARPA", language = "EN" }, { id = JAPANESE, name = "JA VCV", language = "JA" } }
  T.settle()
  local problems = require("utau.problems")
  local refresh, notes_of = problems.refresh, api.clip_notes
  local reads = {}
  problems.refresh = function()
    api.clip_notes = function(id, ...)
      reads[#reads + 1] = id
      return notes_of(id, ...)
    end
    local ok, err = pcall(refresh)
    api.clip_notes = notes_of
    if not ok then error(err, 0) end
  end
  T.after(function()
    problems.refresh, utau.phonemizers = refresh, listed
  end)
  T.keys("\\wlove night<CR>")
  T.settle()
  eq(reads, { clip.id }, "the lyrics read the clip they changed, and not the chorus")
  reads = {}
  T.keys(":utau.phonemizer " .. JAPANESE .. "<CR>")
  T.settle()
  table.sort(reads)
  eq(reads, { clip.id, chorus.id }, "a new phonemizer reads each clip of the part")
  eq(#utau_problems("lyric%-language"), 2, "and finds the lyrics it cannot read")
end)

test("utau: a note whose phonemes the voicebank lacks, or that gets none, is a problem in the Problems list", function()
  local _, clip = lead_in_roll()
  local engine = utau.engine
  fake_engine()
  T.after(function() utau.phonemes[clip.id] = nil end)
  T.keys("\\wwe go now<CR>")
  T.settle()
  engine.handlers.Phonemes({
    vpart = tostring(clip.id),
    seq = 1000000,
    notes = {
      {
        id = 1,
        phonemes = {
          { phoneme = "ja/w", alias = "", start = 0, flags = 1 },
          { phoneme = "ja/e", alias = "", start = 30, flags = 0 },
        },
      },
      { id = 2, phonemes = { { phoneme = "g", alias = "", start = 480, flags = 0 } } },
      { id = 3, phonemes = {} },
    },
  })
  T.settle()
  eq(utau_problems("phonemes"), {
    "phonemes: `we` sings `ja/w ja/e`, which the voicebank does not have",
    "phonemes: `now` sings nothing: the phonemizer gives it no phonemes",
  }, "one entry for each note that does not sing")
end)

--- The phonemes that the engine sings on the notes C4 D4 E4 for a lyric, note
--- by note between `|`, and the notes and vowels that no phoneme sings.
local VOWELS = {
  { "u- no_ad u", "it/u | it/n it/o it/d | it/u", { "2 a" } },
  { "u- no_ad u", "it/u | it/n it/o it/a it/d | it/u", {} },
  { "u- - no", "it/u it/n it/o | |", {} },
  { "u- - no", "it/u it/n | |", { "3 o" } },
  { "love is mi-", "en/l en/ah en/v | en/ih en/z | en/m en/ay", {} },
  { "no[n]_ad la la", "it/n it/d | it/l it/a | it/l it/a", {} },
  { "br mm la", "AP | it/m | it/l it/a", {} },
  { "lit- tle la", "it/l it/i it/t it/l | | it/l it/a", { "2 e" } },
  { "lit- tle la", "en/l en/ih en/t en/l | | en/l en/aa", {}, "English" },
  { "mi_a- mor la_al", "it/m it/j it/a | it/m it/o it/r | it/l it/a it/l", {} },
  { "cuo- re_è gli_oc", "it/k it/w it/o | it/r it/E | it/L it/O it/k", {} },
  { "la_ha e- u-", "es/l es/a | es/e | es/w", {}, "Spanish" },
}

test("utau: a vowel of the lyric that no phoneme sings is a problem at its note", function()
  local part, clip = lead_in_roll()
  fake_engine()
  T.after(function() utau.phonemes[clip.id] = nil end)
  for _, row in ipairs(VOWELS) do
    local phonemizer = "OpenUtau.Core.DiffSinger.DiffSinger" .. (row[4] or "Italian") .. "Phonemizer"
    utau.configure(part.id, { phonemizer = phonemizer })
    T.keys(":lyrics " .. row[1] .. "<CR>")
    T.settle()
    local notes, id = {}, 0
    for sounds in (row[2] .. "|"):gmatch("([^|]*)|") do
      id = id + 1
      notes[id] = { id = id, phonemes = {} }
      for name in sounds:gmatch("%S+") do
        table.insert(notes[id].phonemes, { phoneme = name, alias = "", start = (id - 1) * 480, flags = 0 })
      end
    end
    utau.engine.handlers.Phonemes({ vpart = tostring(clip.id), seq = 1000000, notes = notes })
    T.settle()
    local got = {}
    for _, d in ipairs(paw.diagnostic.get(clip.id)) do
      if d.rule == "vowel" then got[#got + 1] = d.notes[1] .. " " .. d.message:match("the `(.-)`") end
    end
    eq(got, row[3], row[1] .. " sung as " .. row[2])
  end
end)

--- The clip of `lead_in_roll` as the Italian voice of a DiffSinger engine
--- sings "u- no ad": `it/u`, `it/n it/o`, `en/ae it/d`.
local function italian_in_roll()
  local part, clip = lead_in_roll()
  fake_engine()
  local listed = utau.phonemizers
  T.after(function()
    utau.phonemizers, utau.phonemes[clip.id] = listed, nil
  end)
  utau.phonemizers = {
    { id = "OpenUtau.Core.DiffSinger.DiffSingerItalianPhonemizer", name = "DiffSinger Italian", language = "IT" },
    { id = "OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer", name = "DiffSinger Spanish", language = "ES" },
  }
  utau.configure(part.id, { phonemizer = utau.phonemizers[1].id })
  T.keys(":lyrics u- no ad<CR>")
  T.settle()
  utau.engine.handlers.Phonemes({
    vpart = tostring(clip.id),
    seq = 1000000,
    notes = {
      { id = 1, phonemes = { { phoneme = "it/u", alias = "", start = 0, flags = 0 } } },
      {
        id = 2,
        phonemes = {
          { phoneme = "it/n", alias = "", start = 440, flags = 0 },
          { phoneme = "it/o", alias = "", start = 480, flags = 0 },
        },
      },
      {
        id = 3,
        phonemes = {
          { phoneme = "en/ae", alias = "", start = 960, flags = 0 },
          { phoneme = "it/d", alias = "", start = 1400, flags = 0 },
        },
      },
    },
  })
  T.settle()
  T.keys("0w")
  return clip
end

--- What the README's `:note.set` commands keep in the second note.
local README_SETS = {
  ["vb=on,depth=40"] = { vb = { on = true, depth = 40 } },
  ["po=Spanish"] = { po = "OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer" },
  ["po=DiffSingerSpanishPhonemizer"] = { po = "OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer" },
  ["phonemes=k,u"] = { phonemes = { { phoneme = "it/k", tick = -40 * 128 }, { phoneme = "it/u", tick = 0 } } },
}

test("utau: each :note.set of the README runs as it is written", function()
  local clip = italian_in_roll()
  local seen = {}
  for given in T.read_file("extensions/utau/README.md"):gmatch("`:note%.set ([^`]*[^=`])`") do
    if not seen[given] then
      seen[given] = true
      T.keys(":note.set " .. given .. "<CR>")
      eq(clip:notes()[2].meta and clip:notes()[2].meta.utau, README_SETS[given], ":note.set " .. given)
      T.keys("u")
    end
  end
  for given in pairs(README_SETS) do
    eq(seen[given], true, "the README has :note.set " .. given)
  end
end)

test("utau: the phoneme row leaves out the language of the phonemizer, and a typed name gets it", function()
  local clip = italian_in_roll()
  T.keys("]p")
  local screen = T.screen(120, 40)
  eq(screen:find("it/", 1, true), nil, "no language on the screen")
  eq(screen:find("en/ae", 1, true) ~= nil, true, "a sound of another language keeps its name")
  for typed, kept in pairs({ m = "it/m", ["it/m"] = "it/m", ["en/ah"] = "en/ah", SP = "SP" }) do
    T.keys("c<C-u>" .. typed .. "<CR>")
    eq(clip:notes()[2].meta.utau.phonemes[1].phoneme, kept, "the name kept for " .. typed)
    T.keys("u")
  end
end)

--- What `:utau.ai_pitch on` says for a voice with and without a pitch model.
local AI_PITCH = {
  [true] = "AI pitch on (the pitch model of the voice sings, with the vibrato and the drawn pitch on top)",
  [false] = "AI pitch is on, but Milk has no pitch model: the voice sings the notes, their vibrato and the drawn pitch",
}

test("utau: :utau.ai_pitch says when the voice has no pitch model", function()
  local part = lead_in_roll()
  local singers = utau.singers
  T.after(function() utau.singers = singers end)
  utau.configure(part.id, { singer = "Milk" })
  for sings, message in pairs(AI_PITCH) do
    utau.singers = { { id = "Milk", name = "Milk", type = "utau", sings_pitch = sings } }
    T.keys(":utau.ai_pitch on<CR>")
    eq(paw.ui.message.text, message, "a voice with sings_pitch " .. tostring(sings))
  end
end)

test("utau: a note that holds the vowel of a note before a short gap touches it for the engine", function()
  local _, clip = lead_in_roll()
  clip:edit_notes({
    set = {
      { index = 1, lyric = "la", length = 0.75 },
      { index = 2, lyric = "-", length = 0.75 },
      { index = 3, lyric = "la" },
    },
  })
  T.settle()
  local spans = {}
  for _, v in ipairs(utau.snapshot().vparts) do
    for i, n in ipairs(v.notes) do
      spans[i] = n.pos .. "+" .. n.dur
    end
  end
  eq(spans, { "0+480", "480+360", "960+480" }, "the first note ends where the held one starts")
end)

--- What the engine says when a phrase of the clip `clip` of `part` did
--- not render, with the fields of `with`.
local function render_failed(part, clip, with)
  local m = {
    code = 6,
    message = "render failed: cutoff",
    fatal = false,
    ref_seq = 0,
    part = tostring(part.id),
    vpart = tostring(clip.id),
    start = 0,
    stop = 2,
  }
  for k, v in pairs(with or {}) do
    m[k] = v
  end
  utau.engine.handlers.Error(m)
end

test("utau: a note that does not render names its alias and the line of oto.ini, and ]q goes to it", function()
  local part, clip = lead_in_roll()
  fake_engine()
  utau.configure(part.id, { singer = "Milk" })
  T.keys("\\wwe love now<CR>")
  T.settle()
  render_failed(part, clip, {
    note = 2,
    lyric = "love",
    alias = "l ah",
    kind = "CutOffBeforeOffsetError",
    oto_set = "B4",
    oto_line = 212,
  })
  T.settle()
  eq(
    paw.ui.message.text,
    "utau: Lead, bar 1.2, `love`: the alias `l ah` ends before it starts (cutoff before offset), "
      .. "oto.ini line 212 of Milk/B4. Change the lyric, or fix the line in the voicebank",
    "the message names the note, its alias and the line"
  )
  eq(utau_problems("render"), {
    "render: `love`: the alias `l ah` ends before it starts (cutoff before offset), oto.ini line 212 of Milk/B4",
  }, "the note is in the Problems list")
  T.keys("]q")
  local roll = paw.ui.views:get("pianoroll")
  eq(roll:beat() .. " " .. roll.pitch, "1 62", "]q goes to the note")
  local notify, told = paw.notify, 0
  T.after(function() paw.notify = notify end)
  paw.notify = function(...)
    told = told + 1
    return notify(...)
  end
  render_failed(
    part,
    clip,
    { note = 2, lyric = "love", alias = "l ah", kind = "CutOffBeforeOffsetError", oto_set = "B4", oto_line = 212 }
  )
  T.settle()
  paw.notify = notify
  eq(#utau_problems("render") .. " " .. told, "1 0", "the same failure again, after gR: one entry, no second message")
  T.keys("\\wglove<CR>")
  T.settle()
  eq(utau_problems("render"), {}, "notes sent again forget it")
  render_failed(part, clip)
  T.settle()
  eq(paw.ui.message.text, "utau: Lead, bars 1.1 to 2.1: render failed: cutoff", "another failure names its bars")
  render_failed(part, clip, { note = 1, lyric = "we", alias = "w e", kind = "CutOffExceedDurationError", oto_line = 3 })
  render_failed(
    part,
    clip,
    { note = 3, lyric = "now", alias = "n aw", kind = "CutOffExceedDurationError", oto_line = 9 }
  )
  T.settle()
  eq(
    paw.ui.message.text,
    "utau: Lead: 2 phrases cannot be sung. The first: bar 1.1, `we`: the alias `w e` ends after the end of its sound file "
      .. "(cutoff past its end), oto.ini line 3 of Milk. ]q lists them",
    "many failures in one turn: one message for the part"
  )
end)

test(
  "utau: a phrase that the engine cannot render names the bar, lyric and alias of its note in ]q and in a render",
  function()
    local part, clip = lead_in_roll()
    local proto = require("utau.proto")
    fake_engine()
    utau.configure(part.id, { singer = "Milk" })
    T.settle()
    local key = tostring(part.id)
    utau.engine.handlers.PhraseLayout({
      part = key,
      seq = 1000000,
      phrases = {
        { state = proto.state.final, hash = "h1", start = 0, stop = 0.5 },
        { state = proto.state.error, hash = "h2", start = 0.5, stop = 1 },
      },
    })
    utau.received[key] = { h1 = { quality = 1 } }
    render_failed(part, clip, { note = 2, lyric = "love", alias = "l ah", start = 0.5 })
    T.settle()
    local words = "bar 1.2, `love`: the alias `l ah`, render failed: cutoff"
    eq(paw.ui.message.text, "utau: Lead, " .. words, "the message names the note, its lyric and its alias")
    eq(utau_problems("render"), { "render: `love`: the alias `l ah`, render failed: cutoff" }, "]q lists the note")
    T.fails(
      function() paw.render.ready({}) end,
      "render not started: Lead is not ready %(1 phrase cannot be sung, the first at "
        .. words:gsub("%p", "%%%0")
        .. "%): missing=skip renders without it$",
      "a render that needs the phrase names it"
    )
    paw.render.ready({ missing = "skip" })
    eq(
      paw.ui.message.text,
      "Lead is not ready (1 phrase cannot be sung, the first at " .. words .. "): the render plays without that sound",
      "with missing=skip the part plays without the phrase"
    )
  end
)

test("utau: a failed phrase stops only a render that hears it, and a repaired phrase is not named", function()
  local part, clip = lead_in_roll()
  local proto = require("utau.proto")
  local error_state, final = proto.state.error, proto.state.final
  local late =
    part:add_clip({ name = "Late", start = 80, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
  fake_engine()
  utau.configure(part.id, { singer = "Milk" })
  utau.sync()
  for _, sung in ipairs({ clip, late }) do
    T.after(function() utau.phonemes[sung.id] = nil end)
    utau.engine.handlers.Phonemes({ vpart = tostring(sung.id), seq = 1000000, notes = {} })
  end
  local key = tostring(part.id)
  local function bars(first, second, third)
    utau.engine.handlers.PhraseLayout({
      part = key,
      seq = 1000000,
      phrases = {
        { state = first, hash = "h1", start = 0, stop = 0.5 },
        { state = second, hash = "h2", start = 1, stop = 1.5 },
        { state = third, hash = "h3", start = 40, stop = 40.5 },
      },
    })
    utau.received[key] = { h1 = { quality = 1 }, h2 = { quality = 1 }, h3 = { quality = 1 } }
  end
  local we = "1 phrase cannot be sung, the first at bar 1.1, `we`: the alias `w e`, render failed: cutoff"
  local now = "1 phrase cannot be sung, the first at bar 1.3, `now`: the alias `n ow`, render failed: cutoff"
  local rows = {
    { "the phrase at 40 s failed: a render of the first bar", { final, final, error_state }, { 0, 4 }, nil },
    { "and a render of its bar", { final, final, error_state }, { 80, 84 }, "1 phrase cannot be sung" },
    { "the first phrase failed: a render from the middle of it", { error_state, final, final }, { 0.5, 1 }, we },
    { "a render from its end", { error_state, final, final }, { 1, 1.5 }, nil },
    { "a phrase in the tail of the render", { final, error_state, final }, { 0, 1, 0.6 }, now },
    { "a phrase past the tail", { final, error_state, final }, { 0, 1, 0.5 }, nil },
    { "`we` failed again, and is sung now: only `now` is named", { final, error_state, final }, { 0, 4 }, now },
    {
      "each phrase failed: the render hears one",
      { error_state, error_state, error_state },
      { 80, 84 },
      "1 phrase cannot be sung",
    },
  }
  local provider = paw.render.providers:get("utau")
  for _, row in ipairs(rows) do
    local what, states, span, why = row[1], row[2], row[3], row[4]
    render_failed(part, clip, { note = 1, lyric = "we", alias = "w e", start = 0 })
    render_failed(part, clip, { note = 3, lyric = "now", alias = "n ow", start = 1 })
    bars(states[1], states[2], states[3])
    local got = provider.pending({ start = span[1], ["end"] = span[2], tail = span[3] })
    eq(got, why and { { part = part.id, what = "Lead", state = "failed", why = why } } or {}, what)
  end
  bars(final, final, final)
  provider.pending()
  bars(error_state, final, final)
  eq(provider.pending()[1].why, "1 phrase cannot be sung", "a failure of a phrase that was sung since is forgotten")
end)

test("utau: a note whose own phonemizer the engine does not know is a problem that names both phonemizers", function()
  local _, clip = lead_in_roll()
  local engine = utau.engine
  fake_engine()
  local listed = utau.phonemizers
  T.after(function()
    utau.phonemes[clip.id], utau.phonemizers = nil, listed
  end)
  utau.phonemizers = {
    { id = ENGLISH, name = "EN ARPA", language = "EN" },
    { id = "OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer", name = "DiffSinger Spanish", language = "ES" },
  }
  T.keys("\\wsol mar<CR>")
  T.keys("0w:note.set po=OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer<CR>")
  T.settle()
  local function sang(fallback)
    engine.handlers.Phonemes({
      vpart = tostring(clip.id),
      seq = 1000000,
      notes = {
        { id = 1, phonemes = { { phoneme = "s", alias = "", start = 0, flags = 0 } } },
        { id = 2, phonemes = { { phoneme = "a", alias = "", start = 480, flags = 0 } } },
      },
      fallback = fallback,
    })
    T.settle()
  end
  sang({ 2 })
  eq(utau_problems("phonemizer"), {
    "phonemizer: `mar` asks for DiffSinger Spanish and sings with EN ARPA: the engine does not know DiffSinger Spanish",
  }, "the note that the part's phonemizer sang")
  sang({})
  eq(utau_problems("phonemizer"), {}, "an engine that knows it sings it with its own")
end)

test("utau: when the last note of a part that could not be sung can be, a message says so", function()
  local _, clip = lead_in_roll()
  local engine = utau.engine
  fake_engine()
  T.after(function() utau.phonemes[clip.id] = nil end)
  T.keys("\\wwe<CR>")
  T.settle()
  local function sang(flags)
    engine.handlers.Phonemes({
      vpart = tostring(clip.id),
      seq = 1000000,
      notes = { { id = 1, phonemes = { { phoneme = "w", alias = "", start = 0, flags = flags } } } },
    })
    T.settle()
  end
  sang(1)
  eq(paw.ui.message.text:match("^utau: Lead: 1 note cannot be sung") ~= nil, true, paw.ui.message.text)
  sang(0)
  eq(paw.ui.message.text, "utau: Lead: each note can be sung now", "the count fell to 0")
end)

test("utau: the provider of a render lists a vocal part until its final phrases have audio", function()
  local part, clip = lead_in_roll()
  local engine = utau.engine
  local proto = require("utau.proto")
  fake_engine()
  local frames = {}
  engine.send = function(frame)
    frames[#frames + 1] = frame
    return true
  end
  local reason = engine.reason
  T.after(function() engine.reason = reason end)
  utau.configure(part.id, { phonemizer = ENGLISH, singer = "test" })
  utau.sync()
  local key = tostring(part.id)
  T.after(function() utau.phonemes[clip.id] = nil end)
  engine.handlers.Phonemes({ vpart = tostring(clip.id), seq = 1000000, notes = {} })
  engine.handlers.PhraseLayout({ part = key, seq = 1000000, phrases = { { state = proto.state.final, hash = "h1" } } })
  local provider = paw.render.providers:get("utau")
  eq(
    provider.pending(),
    { { part = part.id, what = "Lead: 1 phrase", state = "working" } },
    "a final phrase with no audio"
  )
  local before = #frames
  provider.ensure()
  eq(frames[before + 1], proto.encode.invalidate(key, ""), "ensure asks the engine to sing the part again, as gR does")
  local info = engine.info
  T.after(function() engine.info = info end)
  engine.info = { version = proto.VERSION }
  provider.ensure()
  eq(frames[#frames], proto.encode.audio_wanted(key, { "h1" }), "an engine of protocol 1.1 is asked for the audio")
  engine.info = info
  utau.received[key] = { h1 = { quality = 1 } }
  eq(provider.pending(), {}, "the audio came: the render waits for nothing")
  engine.handlers.PhraseLayout({
    part = key,
    seq = 1000000,
    phrases = { { state = proto.state.error, hash = "h2", start = 0, stop = 1 } },
  })
  eq(
    provider.pending(),
    { { part = part.id, what = "Lead", state = "failed", why = "1 phrase cannot be sung" } },
    "a part whose phrases all failed fails at once"
  )
  engine.state, engine.reason = "missing", "no engine is installed"
  utau.received[key] = {}
  eq(
    provider.pending(),
    { { part = part.id, what = "Lead", state = "failed", why = "no engine is installed" } },
    "with no engine the part fails, with the reason"
  )
end)

test("utau: a render waits only for the singing of the vocal parts and the time in its file", function()
  T.start()
  load()
  local early = vocal("Early", { 60 }, 0)
  local late = vocal("Late", { 60 }, 8)
  local engine = utau.engine
  local was = { state = engine.state, reason = engine.reason }
  T.after(function()
    engine.state, engine.reason = was.state, was.reason
  end)
  engine.state, engine.reason = "missing", "no engine is installed"
  local provider = paw.render.providers:get("utau")
  local function names(span)
    local out = {}
    for i, p in ipairs(provider.pending(span)) do
      out[i] = p.what
    end
    return table.concat(out, " ")
  end
  local rows = {
    { span = { start = 0 }, want = "Early Late" },
    { span = { start = 0, ["end"] = 4 }, want = "Early" },
    { span = { start = 0, parts = { late.id } }, want = "Late" },
    { span = { start = 8, parts = { early.id } }, want = "" },
  }
  for _, row in ipairs(rows) do
    eq(names(row.span), row.want, row.want)
  end
  early.mute = true
  eq(names({ start = 0 }), "Late", "a muted part is not in the song")
end)

test("utau: a stalled render starts the engine again at most once in a few minutes", function()
  T.start()
  load()
  vocal("Lead", { 60 }, 0)
  local engine = utau.engine
  local was = { state = engine.state, stop = engine.stop, sync = utau.sync }
  T.after(function()
    engine.state, engine.stop, utau.sync = was.state, was.stop, was.sync
  end)
  local stops = 0
  local provider = paw.render.providers:get("utau")
  local function stall()
    engine.state, engine.stop, utau.sync = "ready", function() stops = stops + 1 end, function() end
    local said, again = provider.stalled({ start = 0 })
    engine.state, engine.stop, utau.sync = was.state, was.stop, was.sync
    return { stops, again, said:match("so paw started it again") ~= nil }
  end
  eq(stall(), { 1, true, true }, "the first stall starts the engine again")
  T.advance(60000)
  eq(stall(), { 1, false, false }, "a stall a minute later gives up and says so")
  T.advance(utau.RESTART_EVERY)
  eq(stall(), { 2, true, true }, "a stall after a few minutes starts it again")
end)

--- Phonemizers as the engine lists them: two of DiffSinger and two of
--- the classic family.
local LISTED = {
  {
    id = "OpenUtau.Core.DiffSinger.DiffSingerEnglishPhonemizer",
    name = "DiffSinger English",
    tag = "DIFFS EN",
    language = "EN",
  },
  {
    id = "OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer",
    name = "DiffSinger Spanish",
    tag = "DIFFS ES",
    language = "ES",
  },
  { id = ENGLISH, name = "EN ARPA", tag = "EN ARPA", language = "EN" },
  { id = "OpenUtau.Plugin.Builtin.SpanishVCVPhonemizer", name = "ES VCV", tag = "ES VCV", language = "ES" },
}

local function list_phonemizers()
  local listed = utau.phonemizers
  T.after(function() utau.phonemizers = listed end)
  utau.phonemizers = LISTED
end

test(
  "utau: Spanish words on an English phonemizer are a problem until their notes get a Spanish one (po=Spanish)",
  function()
    local _, clip = lead_in_roll()
    list_phonemizers()
    for i = 0, 3 do
      clip:add_note({ pitch = 65, start = 3 + i / 4, length = 0.25 })
    end
    api.undo_checkpoint()
    T.keys(":utau.phonemizer DiffSingerEnglishPhonemizer<CR>\\wte a-mor de co-ra-zon<CR>")
    T.settle()
    local function says(word)
      return "lyric-language: `"
        .. word
        .. "` is Spanish, and the phonemizer reads English: select its notes and type"
        .. " `:note.set po=DiffSingerSpanishPhonemizer`, or `:utau.phonemizer` for the part"
    end
    eq(
      utau_problems("lyric%-language"),
      { says("te"), says("amor"), says("de"), says("corazon") },
      "one entry for each word"
    )
    T.keys("0v$:note.set po=Spanish<CR>")
    T.settle()
    eq(
      (clip:notes()[2].meta or {}).utau,
      { po = LISTED[2].id },
      "Spanish means the Spanish phonemizer of the family of the part: " .. paw.ui.message.text
    )
    eq(#utau_problems("lyric%-language"), 0, "and the words have no problem then")
    T.keys("u")
    T.settle()
    eq((clip:notes()[2].meta or {}).utau, nil, "one u takes the phonemizers of the notes back")
    eq(#utau_problems("lyric%-language"), 4, "and the problems")
  end
)

--- The language that the words of a clip give, or nil when they do not
--- tell for sure: songs of one language often have words of the other.
local LANGUAGE_GUESSES = {
  { "la la la", nil },
  { "do re mi", nil },
  { "na na na na", nil },
  { "my café", nil },
  { "José", nil },
  { "Beyoncé is all I want", nil },
  { "hoy soy muy", "ES" },
  { "somos la marea", "ES" },
  { "una idea", nil },
  { "y", nil },
  { "te amor de corazón", "ES" },
  { "amor corazón", "ES" },
  { "niño", "ES" },
  { "¿qué", "ES" },
  { "the café is mine", nil },
  { "el amor es para siempre", "ES" },
  { "the night is all we have", "EN" },
}

test("utau: the words of a clip tell Spanish from English only when they are sure", function()
  load()
  local sung = require("utau.sung")
  for _, row in ipairs(LANGUAGE_GUESSES) do
    local words = {}
    for word in row[1]:gmatch("%S+") do
      words[#words + 1] = word
    end
    eq(sung.latin_language(words), row[2], row[1])
  end
end)

--- The words that the problems flag on an English part: its lyrics, the
--- keys that select the notes that get the Spanish phonemizer, and the
--- words.
local WORD_GROUPS = {
  { "te amor", nil, { "te", "amor" } },
  { "niño", nil, { "niño" } },
  { "the café is", nil, {} },
  { "yes amor corazón", "0wv$", {} },
  { "fade amor corazón", nil, { "amor", "corazón" } },
}

test("utau: the words that one phonemizer sings tell their language apart from the words of another", function()
  for _, row in ipairs(WORD_GROUPS) do
    lead_in_roll()
    list_phonemizers()
    T.keys("\\w" .. row[1] .. "<CR>")
    if row[2] then T.keys(row[2] .. ":note.set po=" .. LISTED[4].id .. "<CR><Esc>") end
    T.settle()
    local words = {}
    for _, text in ipairs(utau_problems("lyric%-language")) do
      words[#words + 1] = text:match("`([^`]+)`")
    end
    eq(words, row[3], row[1])
  end
end)

--- What `:utau.phonemizer` says and sets for a typed name, on a part with
--- the phonemizer of English of DiffSinger: the message, the phonemizer
--- that it sets when not that one, and the engine's list when not LISTED.
local PHONEMIZER_NAMES = {
  { "DIFFS ES", "^phonemizer: DiffSinger Spanish$", LISTED[2].id },
  { "spanish", "^phonemizer: DiffSinger Spanish$", LISTED[2].id },
  { "SpanishVCVPhonemizer", "^phonemizer: ES VCV$", LISTED[4].id },
  {
    "Phonemizer",
    "^`Phonemizer` names 2 phonemizers: DiffSingerEnglishPhonemizer, DiffSingerSpanishPhonemizer: give more",
  },
  { "Klingon", "^no phonemizer matches `Klingon`: `:utau.phonemizer` lists them$" },
  { "Spanish", "^the engine has listed no phonemizers yet, so `Spanish` names none", nil, {} },
}

test("utau: :utau.phonemizer finds a phonemizer by a part of its name: listed, completed or typed", function()
  local part = lead_in_roll()
  list_phonemizers()
  local completed = {}
  for _, c in ipairs(paw.commands.complete("utau.phonemizer DiffSinger")) do
    completed[#completed + 1] = c.text
  end
  eq(
    completed,
    { "utau.phonemizer DiffSingerEnglishPhonemizer", "utau.phonemizer DiffSingerSpanishPhonemizer" },
    "Tab completes the short names"
  )
  for _, row in ipairs(PHONEMIZER_NAMES) do
    utau.configure(part.id, { phonemizer = LISTED[1].id })
    utau.phonemizers = row[4] or LISTED
    T.keys(":utau.phonemizer " .. row[1] .. "<CR>")
    eq(paw.ui.message.text:find(row[2]) ~= nil, true, row[1] .. " says: " .. paw.ui.message.text)
    eq(utau.config(part.id).phonemizer, row[3] or LISTED[1].id, row[1] .. " sets")
  end
end)

test("utau: :utau.phonemizer with no name lists the phonemizers in a pager, with tags and names", function()
  local part = lead_in_roll()
  list_phonemizers()
  utau.configure(part.id, { phonemizer = LISTED[1].id })
  T.keys(":utau.phonemizer<CR>")
  eq(paw.ui.focused, "pager", "a pager opens")
  local pager = paw.ui.views:get("pager")
  local lines = {}
  for _, line in ipairs(pager.lines) do
    lines[#lines + 1] = line.text
  end
  eq(paw.ui.float.title, "Phonemizers for Lead: DiffSinger English", "the title names the phonemizer of the part")
  eq(lines[1], "● DIFFS EN  DiffSinger English  en", "the line of the phonemizer that sings, marked")
  eq(lines[4], "  ES VCV    ES VCV              es", "a line has the tag, the name and the language")
  local rows = {
    { nil, "Phonemizers for Lead: OpenUtau's default, which sings each lyric as an alias of the voicebank" },
    { LISTED[1].id, "Phonemizers for Lead: DiffSinger English (a test of the voicebank chose it)" },
  }
  for _, row in ipairs(rows) do
    paw.ui.close()
    utau.configure(part.id, { phonemizer = false })
    utau.chosen[part.id] = row[1]
    T.keys(":utau.phonemizer<CR>")
    eq(paw.ui.float.title, row[2], "a part with no phonemizer of its own")
  end
  utau.chosen[part.id] = nil
end)

--- Which notes of two vocal clips have a vibrato, as text: `11 00`.
local function vibrato_marks(clips)
  local shapes = require("utau.shapes")
  local out = {}
  for i, clip in ipairs(clips) do
    local marks = {}
    for k, note in ipairs(clip:notes()) do
      marks[k] = (shapes.vb(note) or {})[2] == 180 and "1" or "0"
    end
    out[i] = table.concat(marks)
  end
  return table.concat(out, " ")
end

--- The keys that select, the notes that get the preset, and the message.
local PRESET_TARGETS = {
  { "V", "11 11", "preset vib_gentle on 2 clips of Vocal: 4 notes" },
  { "<CR>vw", "11 00", "preset vib_gentle on 1 clip of Vocal: 2 notes" },
  { "<CR>", "10 00", "preset vib_gentle on 1 clip of Vocal: 1 note" },
}

test("utau: :utau.preset changes the selected clips or notes, else the note or clip at the cursor", function()
  for _, row in ipairs(PRESET_TARGETS) do
    T.start()
    load()
    local part, first = vocal("Vocal", { 60, 62 }, 0)
    local second = part:add_clip({
      start = 4,
      length = 2,
      notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 62, start = 1, length = 1 } },
    })
    paw.cursor.set_part(part)
    paw.cursor.set_beat(0)
    paw.flush()
    api.undo_checkpoint()
    T.keys(row[1] .. ":utau.preset vib_gentle<CR>")
    eq(vibrato_marks({ first, second }), row[2], row[1] .. " changes these notes")
    eq(paw.ui.message.text, row[3], row[1] .. " says")
    T.keys("<Esc>u")
    eq(vibrato_marks({ first, second }), "00 00", row[1] .. ": one u takes it back")
  end
end)

--- A song of 51 parts: 45 parts that play a clip through two devices, and
--- six vocal parts of 36 clips of eight notes each.
local function big_song()
  T.start()
  load()
  for i = 1, 45 do
    local part = paw.add_part({ name = "Inst " .. i })
    part:add_device("eq")
    part:add_device("compressor")
    part:add_clip({ start = 0, length = 4, notes = { { pitch = 40, start = 0, length = 1 } } })
  end
  local vocals = {}
  for v = 1, 6 do
    local part = paw.add_part({ name = "Vox " .. v })
    part:add_device(utau.DEVICE)
    for c = 1, 36 do
      local notes = {}
      for n = 1, 8 do
        notes[n] = { pitch = 60 + n, start = n - 1, length = 1, lyric = "la" }
      end
      part:add_clip({ start = (c - 1) * 9, length = 8, notes = notes })
    end
    vocals[v] = part
  end
  paw.flush()
  api.undo_checkpoint()
  fake_engine()
  T.settle()
  return api.part_list()[1], vocals
end

test("utau: on a song of 51 parts an edit costs the singing only what it touched", function()
  local inst, vocals = big_song()
  local whole, snapshots = 0, 0
  local get, snapshot = api.device_get, utau.snapshot
  T.after(function()
    api.device_get, utau.snapshot = get, snapshot
  end)
  api.device_get = function(id, key)
    if key == nil and debug.getinfo(2, "S").source:find("extensions/utau", 1, true) then whole = whole + 1 end
    return get(id, key)
  end
  utau.snapshot = function()
    snapshots = snapshots + 1
    return snapshot()
  end
  api.part_set(inst, "volume", -3)
  paw.flush()
  api.undo_checkpoint()
  T.settle()
  eq(snapshots, 0, "the volume of an instrument does not sync the singing")
  local clip = api.clip_list(vocals[2].id)[1]
  api.clip_set(clip.id, "start", 400)
  paw.flush()
  api.undo_checkpoint()
  T.settle()
  eq(snapshots, 1, "a vocal clip that moves syncs it once")
  T.keys("uu")
  T.settle()
  eq(api.part_get(inst, "volume"), 0, "two u take both edits back")
  eq(whole, 0, "and no handler or timer of the extension read a whole device")
end)

test("utau: the phonemes of many clips that arrive in one turn publish the problems once", function()
  local _, clip = lead_in_roll()
  fake_engine()
  local problems = require("utau.problems")
  local refresh = problems.refresh
  local refreshes = 0
  T.after(function()
    problems.refresh = refresh
    utau.phonemes[clip.id] = nil
  end)
  problems.refresh = function()
    refreshes = refreshes + 1
    refresh()
  end
  for seq = 1, 5 do
    utau.engine.handlers.Phonemes({ vpart = tostring(clip.id), seq = 1000000 + seq, notes = {} })
  end
  T.settle()
  eq(refreshes, 1, "one refresh after five messages")
end)

--- The frames that the extension sends to a fake engine of protocol 1.1,
--- by their type: `{ [type] = { body, ... } }`.
local function sent_frames()
  load()
  fake_engine()
  local engine, proto = utau.engine, require("utau.proto")
  local was = { send = engine.send, info = engine.info }
  local sent = {}
  engine.send = function(frame)
    local kind = frame:byte(5)
    sent[kind] = sent[kind] or {}
    table.insert(sent[kind], (require("utau.msgpack").decode(frame:sub(6), 1)))
    return true
  end
  engine.info = { version = proto.VERSION }
  T.after(function()
    engine.send, engine.info = was.send, was.info
  end)
  return sent
end

test(
  "utau: audio that comes before its device plays when the device comes, and audio that never came is asked for",
  function()
    T.fresh()
    local sent = sent_frames()
    local proto = require("utau.proto")
    local part = paw.add_part({ name = "Lead" })
    part:add_clip({ start = 0, length = 8 })
    local key = tostring(part.id)
    local raw = sine(330, 0.5, 44100)
    local audio = { purpose = 0, part = key, hash = "5", start = 0.5, rate = 44100, channels = 1, quality = 1 }
    audio.frames = #raw / 4
    utau.engine.handlers.PhraseAudio(audio, { raw = raw })
    local device = part:add_device(utau.DEVICE)
    T.settle()
    eq(#utau.voices.list(device.id), 1, "the audio goes to the device when it comes")
    utau.engine.handlers.PhraseLayout({
      part = key,
      seq = 1,
      phrases = {
        { hash = "5", state = proto.state.final, start = 0.5, stop = 1 },
        { hash = "9", state = proto.state.final, start = 2, stop = 3 },
        { hash = "12", state = proto.state.rendering, start = 4, stop = 5 },
      },
    })
    eq(sent[proto.type.AudioWanted], { { key, { 9 } } }, "the final phrase with no audio is asked for")
  end
)

test("utau: audio that waits for its device is dropped when an edit makes its phrase old", function()
  T.fresh()
  sent_frames()
  local proto = require("utau.proto")
  local part = paw.add_part({ name = "Lead" })
  part:add_clip({ start = 0, length = 8 })
  local key = tostring(part.id)
  local raw = sine(330, 0.5, 44100)
  local audio = { purpose = 0, part = key, hash = "5", start = 0.5, rate = 44100, channels = 1, quality = 1 }
  audio.frames = #raw / 4
  utau.engine.handlers.PhraseAudio(audio, { raw = raw })
  utau.engine.handlers.PhraseLayout({
    part = key,
    seq = 2,
    phrases = { { hash = "7", state = proto.state.final, start = 0.5, stop = 1 } },
  })
  local device = part:add_device(utau.DEVICE)
  T.settle()
  eq(#utau.voices.list(device.id), 0, "the old version of the phrase does not play")
  eq(utau.missing_audio(key), { "7" }, "the new version is still missing")
end)

test(
  "utau: a part with no phonemizer tells the engine the language of its lyrics, and says what the engine chose",
  function()
    local part, clip = lead_in_roll()
    sent_frames()
    utau.configure(part.id, { phonemizer = "", singer = "Milk" })
    local function language()
      for _, p in ipairs(utau.snapshot().parts) do
        if p.id == tostring(part.id) then return p.config.options.language end
      end
    end
    eq(language(), nil, "notes with no lyrics tell no language")
    T.keys("\\wthe love is mine<CR>")
    T.settle()
    eq(language(), "en", "English words tell English")
    local chosen = {
      part = tostring(part.id),
      phonemizer = "OpenUtau.Plugin.Builtin.ArpasingPhonemizer",
      matched = 41,
      total = 44,
    }
    local listed = utau.phonemizers
    T.after(function() utau.phonemizers = listed end)
    utau.phonemizers = { { id = chosen.phonemizer, name = "English Arpasing Phonemizer", language = "EN" } }
    utau.engine.handlers.PhonemizerChosen(chosen)
    eq(
      paw.ui.message.text,
      "utau: Lead: Milk has no phonemizer of its own, and the lyrics are English. It sings with English Arpasing "
        .. "(41 of 44 test phonemes in the voicebank). :utau.phonemizer changes it.",
      "the message names the phonemizer and its count"
    )
    paw.notify("")
    utau.engine.handlers.PhonemizerChosen(chosen)
    eq(paw.ui.message.text, "", "once for each part")
    eq(clip:notes()[1].lyric, "the", "the project does not change")
  end
)

test("utau: a pump hands the frames of the engine to their handlers in order, as many as its time allows", function()
  load()
  local engine, proto, mp = utau.engine, require("utau.proto"), require("utau.msgpack")
  local handler = engine.handlers.Progress
  T.after(function() engine.handlers.Progress = handler end)
  local got = {}
  engine.handlers.Progress = function(m)
    got[#got + 1] = m.label
    if m.label == "b" then error("the handler of b failed") end
  end
  local function frame(label)
    return {
      type = proto.type.Progress,
      body = mp.array(4) .. mp.str("t") .. mp.str(label) .. mp.double(0) .. mp.uint(0),
    }
  end
  T.expect_error("the handler of b failed")
  engine.receive({ frame("a"), frame("b"), frame("c") })
  eq(engine.dispatch(0), true, "a pump with no time left hands one frame")
  eq(got, { "a" }, "and the others wait")
  engine.dispatch(60000)
  eq(got, { "a", "b", "c" }, "the frame after a handler that fails reaches its handler, in order")
  eq(engine.dispatch(60000), false, "and no frame waits then")
end)

test("utau: the errors that the engine logs in one turn are told in one message, by their first lines", function()
  T.fresh()
  load()
  local log = utau.log
  T.after(function() utau.log = log end)
  utau.log = {}
  for i = 1, 3 do
    utau.engine.handlers.Log({
      level = 4,
      source = "openutau",
      message = "phonemizer failed " .. i .. "\n  /lib/libcuda.so: no such file\n  /lib64/libcuda.so: no such file",
    })
  end
  utau.engine.handlers.Log({ level = 4, source = "render", message = "told by the failed render" })
  utau.engine.handlers.Log({ level = 4, source = "openutau", message = "[CUDA DETECTOR] libcuda.so not found" })
  T.settle()
  eq(paw.ui.message.text, "utau: the engine logged 3 errors, the last: phonemizer failed 3 (:utau.status lists them)")
end)

--- Where the engine is looked for, and what a vocal part that needs it
--- says: the option, `$PAW_UTAU_ENGINE` and `$PATH`.
local ENGINE_PLACES = {
  {
    "/no-such-engine",
    nil,
    "utau: the option utau_engine names /no-such-engine, and no file is there: set it to the path of paw-utau-engine",
  },
  {
    "",
    nil,
    "utau: paw-utau-engine not found. Looked at: the option utau_engine (not set), $PAW_UTAU_ENGINE (not set), "
      .. "extensions/utau/bin/paw-utau-engine (no file), PATH (no match)",
  },
  {
    "",
    "/no-such-engine",
    "utau: paw-utau-engine not found. Looked at: the option utau_engine (not set), $PAW_UTAU_ENGINE "
      .. "/no-such-engine (no file), extensions/utau/bin/paw-utau-engine (no file), PATH (no match)",
  },
}

test("utau: a vocal part that needs an engine that is not there names each place where paw looked", function()
  T.fresh()
  load()
  local engine = utau.engine
  utau.engine.stop()
  local state, reason, getenv = engine.state, engine.reason, engine.getenv
  T.after(function()
    engine.state, engine.reason, engine.getenv = state, reason, getenv
  end)
  vocal("Lead")
  for _, row in ipairs(ENGINE_PLACES) do
    engine.state = "off"
    paw.opt.utau_engine = row[1]
    engine.getenv = function(name)
      if name == "PAW_UTAU_ENGINE" then return row[2] end
      if name == "PATH" then return T.scratch end
    end
    utau.sync()
    eq(paw.ui.message.text, row[3], "the message with " .. row[1] .. " and " .. tostring(row[2]))
    eq(engine.state, "missing", "the engine is not started")
  end
end)

--- The Hello of an engine that speaks protocol `version`.
local function engine_hello(version)
  local proto, mp = require("utau.proto"), require("utau.msgpack")
  return {
    type = proto.type.Hello,
    body = mp.array(6)
      .. mp.uint(version)
      .. mp.uint(1)
      .. mp.str("0.1.0")
      .. mp.str("0.1.1")
      .. mp.uint(0)
      .. mp.list({ "classic", "note-phonemizer" }, mp.str),
  }
end

--- What the extension says of the Hello of an engine of each protocol.
local HELLOS = {
  {
    0x00010000,
    "ready",
    "utau: the engine at /old/paw-utau-engine speaks protocol 1.0, and this extension needs 1.3. "
      .. "Notes with their own phonemizer sing with the part's, and a phrase whose audio did not arrive stays silent. "
      .. "A phrase that comes twice in a part sounds only at its first place, "
      .. "and a note that the phonemizer refuses gives no reason. "
      .. "The vibrato of a note is lost while a pitch model sings, a change of `:utau.ai_pitch` is not heard, "
      .. "and a note with syllables of two words can lose a vowel. "
      .. "Build the engine again (nix build .#utau-engine) "
      .. "or set utau_engine to a new one.",
  },
  {
    0x00020000,
    "failed",
    "utau: the engine at /old/paw-utau-engine speaks protocol 2.0, and this extension speaks 1.3. "
      .. "Build the engine again (nix build .#utau-engine) or set utau_engine to a new one.",
  },
  { 0x00010003, "ready", "before" },
  { 0x00010004, "ready", "before" },
}

test("utau: an engine of an older protocol runs with a warning, and one of another major is refused", function()
  T.fresh()
  load()
  local engine = utau.engine
  fake_engine()
  local path, reason = engine.path, engine.reason
  T.after(function()
    engine.path, engine.reason = path, reason
  end)
  engine.path = "/old/paw-utau-engine"
  for _, row in ipairs(HELLOS) do
    engine.state = "starting"
    paw.notify("before")
    engine.receive({ engine_hello(row[1]) })
    engine.dispatch(60000)
    eq(engine.state, row[2], string.format("the state after a Hello of %x", row[1]))
    eq(paw.ui.message.text, row[3], string.format("the message after a Hello of %x", row[1]))
  end
end)

test("utau: :utau.status names the path of the engine, its protocol, what it can do and the GPU", function()
  T.fresh()
  load()
  local engine = utau.engine
  fake_engine()
  local path = engine.path
  T.after(function()
    engine.path, engine.info = path, nil
  end)
  engine.path = "/nix/store/x/bin/paw-utau-engine"
  engine.receive({ engine_hello(0x00010001) })
  engine.dispatch(60000)
  local log = utau.log
  T.after(function() utau.log = log end)
  utau.log = {}
  engine.handlers.Log({ level = 2, source = "openutau", message = "[CUDA DETECTOR] libcuda.so not found: no file" })
  T.keys(":utau.status<CR>")
  local lines = {}
  for line in paw.ui.message.text:gmatch("[^\n]+") do
    lines[#lines + 1] = line
  end
  eq(lines[2], "path: /nix/store/x/bin/paw-utau-engine", "the path")
  eq(lines[3], "paw-utau-engine 0.1.0, OpenUtau 0.1.1, protocol 1.1, can: classic, note-phonemizer", "the engine")
  eq(lines[4], "no CUDA GPU: DiffSinger renders on the processor", "a machine with no CUDA GPU")
end)

test("utau: gR in the piano roll says why the engine cannot sing the clip again", function()
  lead_in_roll()
  T.keys("gR")
  eq(paw.ui.message.text, "the engine is " .. tostring(utau.engine.state), "gR says the state of the engine")
end)

test("utau: a project saved when the device was built in sings with the Lua device", function()
  T.fresh()
  load()
  paw.project.tempo = 120
  local part = paw.add_part({ name = "Old" })
  local old = part:add_device(utau.voices.OLD_DEVICE)
  part:add_clip({ start = 0, length = 8 })
  eq(old:get().kind, "utau", "the device keeps the kind it was saved with")
  eq(utau.device_of(part.id), old.id, "and is the part's vocal device")
  utau.assign_voices()
  utau.voices.put(old.id, "31", 0.5, 44100, 1, 1, sine(440, 1, 44100))
  near(
    T.channel_peaks(T.render({ bits = 16, ["end"] = 4, tail = 0 }), 0.6, 1.4),
    0.5,
    0.02,
    "it sings what it is given"
  )
end)

test("utau: a vocal device that crashes is stopped alone, and started again sings its voice", function()
  T.fresh()
  load()
  paw.project.tempo = 120
  local _, device = voice_part("Voice")
  utau.voices.put(device, "21", 0.5, 44100, 1, 1, sine(440, 1, 44100))
  local pid = tonumber(api.device_call(device, "sandbox.pid"))
  eq(pid ~= api.env().pid, true, "the device runs in a process of its own")
  local stopped = {}
  local handler = paw.on("device.stopped", function(e) stopped[#stopped + 1] = e end)
  paw.transport.play()
  T.next_block(10)
  os.execute("kill -KILL " .. pid)
  T.until_(function() return #stopped > 0 end, "the crash to be told", 5000)
  paw.transport.stop()
  paw.off(handler)
  eq(stopped[1].device, device, "the vocal device is the one stopped")
  eq(#paw.parts(), 1, "the session goes on")
  paw.device(device):restart()
  eq(paw.device(device):get().stopped, nil, "started again")
  eq(#utau.voices.list(device), 1, "it was given its voice again")
  near(T.channel_peaks(T.render({ bits = 16, ["end"] = 4, tail = 0 }), 0.6, 1.4), 0.5, 0.02, "and sings it")
end)

test("utau: where phrases overlap, the vocal device sounds them together", function()
  load()
  -- The device's own code, run here on a block of its own.
  local dev = assert(loadfile("extensions/utau/devices/utau.lua"))()
  local rate, frames = 48000, 512
  dev.init(rate)
  local lines = {}
  for k = 0, 7 do
    local path = utau.voices.dir() .. "/overlap-" .. k .. ".f32"
    T.write_file(path, sine(220 + k * 30, 2, 44100))
    lines[#lines + 1] = string.format("b%d %g 44100 1 1 %s", k, k * 0.25, path)
  end
  dev.call("voice.1", table.concat(lines, "\n"))
  T.after(function() dev.call("voice.1", "") end)
  local b = {
    left = ffi.new("float[?]", frames),
    right = ffi.new("float[?]", frames),
    frames = frames,
    params = { voice = 1 },
    sample_rate = rate,
    playing = true,
    tempo = 120,
    -- Five phrases sound at 1.1 s: those that start at 0, 0.25, 0.5, 0.75 and 1 s.
    seconds = 1.1,
  }
  dev.process(b)
  local peak = 0
  for i = 0, frames - 1 do
    peak = math.max(peak, math.abs(b.left[i]))
  end
  -- One phrase alone peaks at 0.5.
  eq(peak > 0.5, true, "the phrases sound together: the peak is " .. peak)
end)

-- Curves that follow their clip ------------------------------------------------

local UNDER = { 4, 5, 6, 7, 7.9 }

local contract = dofile("tests/tools/editor_contract.lua")(T)

contract.open_in_place(
  "utau: Enter on a vocal clip opens the piano roll in place, Ctrl-^ returns, and editor_open split opens it below",
  {
    {
      what = "the piano roll of a vocal clip",
      view = "pianoroll",
      open = function()
        T.start()
        local part = voice_part("Lead")
        paw.cursor.set_part(part)
        paw.cursor.set_beat(0.5)
      end,
    },
  }
)

local roll = paw.ui.views:get("pianoroll")

--- Open `clip` of `part` in the piano roll, with the cursor in the clip.
local function open_roll(part, clip)
  paw.ui.focus("arrange")
  paw.cursor.set_part(part)
  paw.cursor.set_beat(clip.start + 0.5)
  paw.flush()
  api.undo_checkpoint()
  T.keys("<CR>")
  eq(paw.ui.focused, "pianoroll", "Enter opens the piano roll")
end

local contract_clip
local function pitches()
  local out = {}
  for i, n in ipairs(contract_clip:notes()) do
    out[i] = n.pitch
  end
  return table.concat(out, " ")
end

local function on(pitch, beat)
  return function() roll:set(pitch, beat) end
end

contract.sets("utau: in the piano roll m makes a set of notes apart, and d deletes each in one undo step", {
  {
    what = "a vocal clip in the piano roll",
    open = function()
      T.start()
      local part
      part, contract_clip = vocal("Lead", { 60, 62, 64, 65 }, 0)
      open_roll(part, contract_clip)
    end,
    first = on(60, 0),
    second = on(64, 2),
    first_said = "added C4: 1 note",
    second_said = "added E4: 2 notes",
    act = "d",
    state = pitches,
    after = "62 65",
  },
})

local function meter(grid, timesig, swing)
  return function()
    T.start()
    paw.opt.note_grid, paw.opt.swing = grid, swing or 50
    if timesig then paw.commands.exec(timesig) end
    local part
    part, contract_clip = vocal("Lead", { 60, 62 }, 0)
    contract_clip.length = 12
    open_roll(part, contract_clip)
    return function() return roll.tick end
  end
end

local function at(beat)
  return function() roll:set(roll.pitch, beat) end
end

contract.song_lines(
  "utau: in the piano roll a short bar of the song's meter and swing move the lines of a vocal clip",
  {
    { what = "7/8 from bar 2", open = meter(1, "timesig 7/8 at 2"), from = at(6), keys = "ll", want = 7.5 },
    { what = "after the short cell", open = meter(1, "timesig 7/8 at 2"), from = at(7), keys = "ll", want = 8.5 },
    {
      what = "swing 60 %: the second eighth is later",
      open = meter(0.5, nil, 60),
      from = at(0),
      keys = "l",
      want = 0.6,
    },
    { what = "swing 60 %: then the beat", open = meter(0.5, nil, 60), from = at(0), keys = "ll", want = 1 },
  }
)

local model_keys = dofile("tests/tools/model_keys.lua")(T)

test(
  "utau: 200 keys from a fixed seed: each motion keeps the notes, each edit of a vocal clip in the roll is one undo step",
  function()
    local clip
    model_keys({
      what = "the piano roll on a vocal clip",
      seed = 13,
      open = function()
        T.start()
        paw.opt.note_grid = 0.25
        local part
        part, clip = vocal("Lead", { 60, 62, 64, 65 }, 1.312)
        open_roll(part, clip)
      end,
      state = function()
        local out = {}
        for _, n in ipairs(clip:notes()) do
          out[#out + 1] = string.format("%d@%.17g+%.17g:%s", n.pitch, n.start, n.length, n.lyric or "-")
        end
        table.sort(out)
        return table.concat(out, " ")
      end,
      motions = { "h", "l", "j", "k", "w", "b", "0", "$", "3l", "2j" },
      changes = { "<CR>", "x", "+", "-", ">in", "<lt>in" },
    })
  end
)

--- `text` of `curves` with each beat moved by `shift`.
local function shifted(text, shift)
  return (text:gsub("(%d+%.?%d*):", function(b) return (tonumber(b) + shift) .. ":" end))
end

--- Each beat of `beats` moved by `shift`.
local function moved(beats, shift)
  local out = {}
  for i, b in ipairs(beats) do
    out[i] = b + shift
  end
  return out
end

test("utau: an edit of the notes of many vocal clips reads the vocal clips no more often than of one", function()
  T.start()
  local part = vocal("Lead", { 60, 62 }, 0)
  local clips = { part:clips()[1] }
  for i = 1, 5 do
    clips[#clips + 1] =
      part:add_clip({ start = 4 * i, length = 2, notes = { { pitch = 60, start = 0, length = 1, lyric = "la" } } })
  end
  paw.flush()
  local follow = require("utau.follow")
  local function scans(list)
    local before = follow.scans
    for _, clip in ipairs(list) do
      clip:add_note({ pitch = 64, start = 1, length = 1, lyric = "lo" })
    end
    paw.flush()
    return follow.scans - before
  end
  eq(scans(clips), scans({ clips[1] }), "six clips with a new note each, and one")
end)

test("utau: the curves follow each edit of their clip, and undo and redo move them with it", function()
  local function other(name, at)
    local part = vocal(name, { 48 }, at)
    paw.flush()
    api.undo_checkpoint()
    return part
  end
  local rows = {
    {
      what = "a clip moved later",
      act = function(part, clip)
        clip.start = 12
        return part, 8, part, { 5, 6 }
      end,
    },
    {
      what = "a clip moved earlier, over its own old place",
      act = function(part, clip)
        clip.start = 2
        return part, -2, part, { 9 }
      end,
    },
    {
      what = "a clip moved to another vocal part, as a drag in the window moves it",
      act = function(part, clip)
        local to = other("Harmony", 20)
        paw.frontend.act.move_clip(clip.id, 4, to.id)
        return to, 0, part, { 5, 6 }
      end,
    },
    {
      what = "a duplicated clip, and the original keeps its own",
      keeps = true,
      act = function(part)
        paw.cursor.set_part(part)
        paw.cursor.set_beat(5)
        paw.cmd("clip.duplicate")
        return part, 4
      end,
    },
    {
      what = "a copy dropped with the pointer onto another vocal part",
      keeps = true,
      act = function(_, clip)
        local to = other("Double", 30)
        paw.frontend.act.move_clip(clip.id, 16, to.id, true)
        return to, 12
      end,
    },
    {
      what = "a split clip leaves the curves in place",
      act = function(part)
        paw.cursor.set_part(part)
        paw.cursor.set_beat(6)
        paw.cmd("clip.split")
        return part, 0
      end,
    },
    {
      what = "a ripple delete before the clip moves the curves with it",
      act = function(part)
        paw.opt.ripple = "parts"
        paw.edit.arrange.delete({ kind = "char", r0 = 1, r1 = 1, c0 = 0, c1 = 2 })
        paw.opt.ripple = "off"
        return part, -2
      end,
    },
    {
      what = "a clip trimmed at its start moves its start but not its notes",
      beats = { 5, 6, 7 },
      act = function(part)
        paw.edit.arrange.clear(part.id, 4, 5)
        return part, 0
      end,
    },
    {
      what = "a deleted clip takes its curves, and pasting it brings them back",
      undos = 2,
      first = function(part)
        paw.cursor.set_part(part)
        paw.cursor.set_beat(4)
        return paw.edit.arrange.delete({ kind = "char", r0 = 1, r1 = 1, c0 = 4, c1 = 8 })
      end,
      between = { beats = { 5, 6 }, want = "5:0/0 6:0/0" },
      act = function(part, _, value)
        paw.cursor.set_beat(16)
        paw.edit.arrange.paste(value, true)
        return part, 12
      end,
    },
  }
  for _, row in ipairs(rows) do
    local part, clip = sung()
    local beats = row.beats or UNDER
    local before = curves(part, beats)
    local value
    if row.first then
      value = row.first(part)
      paw.flush()
      api.undo_checkpoint()
      eq(curves(part, row.between.beats), row.between.want, row.what .. ": the first step takes the curves")
    end
    local owner, shift, left, gone = row.act(part, clip, value)
    paw.flush()
    api.undo_checkpoint()
    local after = shifted(before, shift)
    eq(curves(owner, moved(beats, shift)), after, row.what .. ": the curves are under the clip")
    if row.keeps then eq(curves(part, beats), before, row.what .. ": the first clip keeps its curves") end
    if gone then
      local zeros = {}
      for i, b in ipairs(gone) do
        zeros[i] = string.format("%g:0/0", b)
      end
      eq(curves(left, gone), table.concat(zeros, " "), row.what .. ": nothing is left behind")
    end
    for _ = 1, row.undos or 1 do
      paw.undo()
    end
    paw.flush()
    eq(curves(part, beats), before, row.what .. ": undo puts the curves back")
    for _ = 1, row.undos or 1 do
      paw.redo()
    end
    paw.flush()
    eq(curves(owner, moved(beats, shift)), after, row.what .. ": redo moves them again, once")
  end
end)

test("utau: a rearrange of the song moves the curves once with their clip, and one u puts them back", function()
  local after = { 8, 9, 10, 11, 11.9 }
  local rows = {
    {
      what = "a move of the clip's bars before the bars before it",
      plan = { from = 0, to = 8, pieces = { { from = 4, to = 8 }, { from = 0, to = 4 } } },
      clips = "0+4",
      at = moved(UNDER, -4),
      shift = -4,
    },
    {
      what = "a copy of the clip's bars after them",
      plan = { from = 8, to = 8, pieces = { { from = 4, to = 8 } } },
      clips = "4+4 8+4",
      at = after,
      shift = 4,
    },
    {
      what = "a delete of the clip's bars",
      plan = { from = 4, to = 8, pieces = {} },
      clips = "",
      at = UNDER,
      from = after,
    },
  }
  for _, row in ipairs(rows) do
    local part = sung()
    local before = curves(part, UNDER)
    local want = row.from and shifted(curves(part, row.from), -4) or shifted(before, row.shift)
    paw.time.rearrange(row.plan)
    paw.flush()
    api.undo_checkpoint()
    local clips = {}
    for _, c in ipairs(part:clips()) do
      clips[#clips + 1] = string.format("%g+%g", c.start, c.length)
    end
    table.sort(clips)
    eq(table.concat(clips, " "), row.clips, row.what .. ": the clips")
    eq(curves(part, row.at), want, row.what .. ": the curves are where the time put them, once")
    if row.shift == 4 then eq(curves(part, UNDER), before, row.what .. ": the first clip keeps its curves") end
    paw.undo()
    paw.flush()
    eq(curves(part, UNDER), before, row.what .. ": one u puts the curves back")
  end
end)

-- Getting the work out ------------------------------------------------------------

--- A vocal clip with every kind of note property, and curves under it.
local function rich()
  T.fresh()
  load()
  local part, clip = vocal("Lead", { 57, 60, 64, 62 }, 2)
  utau.configure(part.id, { singer = SINGER })
  local notes = require("utau.notes")
  notes.change_props(clip.id, function(p, _, i)
    if i == 1 then p.tu = 15 end
    if i == 2 then require("utau.shapes").set_vb(p, { 60, 175, 30, 10, 20, 0, 0, 0 }) end
    if i == 3 then p.pp = { snap = true, pts = { { -40, 0, 2 }, { 20, 5, 2 }, { 80, 0, 2 } } } end
    if i == 4 then p.ex = { { "vel", 140, -1 } } end
    return true
  end)
  local device = utau.device_of(part.id)
  notes.stroke(part.id, device, "dyn", { { 2, -40 }, { 4, 20 }, { 6, 0 } })
  paw.flush()
  return part, clip
end

--- The notes of a clip as text: pitch, place, lyric and properties.
local function describe(clip)
  local out = {}
  for _, n in ipairs(clip:notes()) do
    local p = n.meta and n.meta.utau or {}
    local pieces = { n.pitch, n.start, n.length, n.lyric or "" }
    if p.tu then pieces[#pieces + 1] = "tu" .. p.tu end
    local vb = require("utau.shapes").vb_of(p)
    if vb then pieces[#pieces + 1] = "vb" .. table.concat(vb, ",") end
    if p.ex then pieces[#pieces + 1] = "ex" .. p.ex[1][1] .. p.ex[1][2] end
    out[#out + 1] = table.concat(pieces, "/")
  end
  return table.concat(out, " ")
end

--- Stand in for `paw-utau-engine --export`: it writes the files that `made`
--- names beside the one asked for. Gives the descriptions that it read.
local function fake_export(made)
  local engine = require("utau.engine")
  local tool = engine.tool
  T.after(function() engine.tool = tool end)
  local read = {}
  engine.tool = function(args)
    read[#read + 1] = require("utau.json").decode(T.read_file(args[2]))
    local out = {}
    for i, name in ipairs(made) do
      out[i] = args[4]:match("^.*/") .. name
      T.write_file(out[i], name)
    end
    return 0, table.concat(out, "\n") .. "\n"
  end
  return read
end

test("utau: :utau.export writes the two vocal parts and names the files in one line", function()
  rich()
  vocal("Alto", { 60, 62 }, 2)
  local dir = T.scratch .. "/out/"
  for _, row in ipairs({
    { "song.ustx", { "song.ustx" } },
    { "song.ust", { "song.ust", "song-2.ust" } },
    { "song.mid", { "song.mid" } },
  }) do
    local read = fake_export(row[2])
    T.keys(":utau.export " .. dir .. row[1] .. " all=1<CR>")
    eq(paw.ui.message.text, "exported " .. dir .. table.concat(row[2], ", " .. dir), row[1])
    eq(#read[1].tracks, 2, row[1] .. ": the engine reads both parts")
  end
end)

test("utau: :utau.openutau writes into the project folder, and a later save keeps the file", function()
  rich()
  fake_export({ "song.ustx" })
  local folder = T.scratch .. "/proj/song"
  paw.project.save(folder)
  paw.opt.utau_openutau = "true"
  T.keys(":utau.openutau<CR>")
  eq(paw.ui.message.text, "opening " .. folder .. "/song.ustx in OpenUtau (true)")
  paw.project.save()
  eq(T.exists(folder .. "/song.ustx"), true, "still there")
end)

test("utau: :utau.export with no vocal part says so", function()
  T.fresh()
  load()
  T.keys(":utau.export " .. T.scratch .. "/none.ustx all=1<CR>")
  eq(paw.ui.message.text, "utau.export: no vocal part to export")
end)

--- The names that the engine's `--export` reads, by the level of the
--- description that holds them, from its source.
local function export_reads()
  local source = T.read_file("extensions/utau/engine/PawUtau.Engine/Export.cs")
  local build = source:sub((source:find("static UProject Build", 1, true)))
  local levels = { root = "root", jt = "tracks", jp = "parts", jn = "notes", jc = "curves" }
  local reads = {}
  for line in build:gmatch("[^\n]+") do
    levels.t = line:match('Arr%(root, "(%a+)"') or levels.t
    for _, pattern in ipairs({ '%((%a+), "(%a+)"', '(%a+)%.TryGetProperty%("(%a+)"' }) do
      for var, name in line:gmatch(pattern) do
        local level = levels[var]
        if level then
          reads[level] = reads[level] or {}
          reads[level][name] = true
        end
      end
    end
  end
  return reads
end

test("utau: the export description has each name that the engine reads, and no other", function()
  local part = rich()
  local desc = require("utau.export").describe({ parts = { part.id } })
  local track = desc.tracks[1]
  local vpart = track.parts[1]
  local written = {}
  for level, record in pairs({
    root = desc,
    tempos = desc.tempos[1],
    timesigs = desc.timesigs[1],
    tracks = track,
    parts = vpart,
    notes = vpart.notes[1],
    curves = vpart.curves[1],
  }) do
    written[level] = {}
    for name in pairs(record) do
      written[level][name] = true
    end
  end
  eq(written, export_reads(), "export.lua writes what Export.cs reads")
  eq(#vpart.curves[1].knots[1], 4, "a knot is tick, value, shape and tension")
end)

test("utau: a vocal part exported to .ustx imports back the same", function()
  local part, clip = rich()
  if not utau.engine.find() then return "skipped: paw-utau-engine not found (set PAW_UTAU_ENGINE)" end
  local export = require("utau.export")
  local desc = export.describe({ parts = { part.id } })
  eq(#desc.tracks, 1, "one part described")
  eq(desc.tracks[1].singer, SINGER, "with its singer")
  eq(#desc.tracks[1].parts[1].notes, 4, "and its notes")
  local path = T.scratch .. "/out/song.ustx"
  local files = export.write(path, { parts = { part.id } })
  eq(files[1], path, "the file written")
  eq(T.exists(path), true, "is there")
  local text = T.read_file(path)
  eq(text:find("ustx_version", 1, true) ~= nil, true, "an OpenUtau project: " .. text:sub(1, 200))
  local want = describe(clip)
  local ids = require("utau.import").file(path, { at = 0 })
  local back = paw.part(ids[1])
  local got = back:clips()[1]
  eq(got.start, clip.start, "the part where the clip was")
  -- OpenUtau decides how long a part is; it covers the notes.
  eq(got.length >= clip.length, true, "and as long, at least")
  eq(describe(got), want, "the same notes, lyrics and properties")
  local pp = got:notes()[3].meta.utau.pp
  eq(#pp.pts .. "/" .. pp.pts[2][1] .. "/" .. pp.pts[2][2], "3/20/5", "and pitch points")
  eq(utau.config(back.id).singer, SINGER, "the singer")
  local notes = require("utau.notes")
  for _, b in ipairs({ 2, 3, 4, 5 }) do
    near(
      notes.curve_at(back.id, utau.device_of(back.id), "dyn", b),
      notes.curve_at(part.id, utau.device_of(part.id), "dyn", b),
      1,
      "dynamics at beat " .. b
    )
  end
end, { tier = "release" })

test("utau: an import writes the word of a + of OpenUtau syllable by syllable, and a +~ as a held vowel", function()
  load()
  local import = require("utau.import")
  for _, row in ipairs({
    { "twinkle + star", "twin- kle star" },
    { "twinkle +~ + +", "twin- - kle -" },
    { "corazón + + +", "co- ra- zón -" },
    { "nylon +", "ny- lon" },
    { "молоко + +", "мо- ло- ко" },
    { "la +", "la -" },
    { "さ + R +~", "さ - R -" },
    { "read[r iy d] +", "read[r iy d] -" },
    { "+ la", "- la" },
    { "love + time + home + la", "love - time - home - la" },
    { "loved + times + tree +", "loved - times - tree -" },
    { "little + wanted + houses +", "lit- tle wan- ted hou- ses" },
    { "amore + +", "a- mo- re", "IT" },
    { "the love el amor noche +", "the love el amor noche -" },
    { "que noche + de amor", "que no- che de amor" },
  }) do
    local list = {}
    for lyric in row[1]:gsub("%[.-%]", function(s) return (s:gsub(" ", "~")) end):gmatch("%S+") do
      list[#list + 1] = lyric:find("[", 1, true) and lyric:gsub("~", " ") or lyric
    end
    eq(table.concat(import.lyrics(list, row[3]), " "), row[2], row[1])
  end
end)

test("utau: an import splits a word by the language of its phonemizer", function()
  load()
  for name, want in pairs({ Italian = "a- mo- re", English = "a- more -" }) do
    T.fresh()
    local notes = {}
    for i, lyric in ipairs({ "amore", "+", "+" }) do
      notes[i] = { lyric = lyric, tone = 60, pos = i * 480 - 480, dur = 480 }
    end
    local ids = require("utau.import").add({
      tracks = {
        {
          name = "Lead",
          singer = "",
          renderer = "",
          phonemizer = "OpenUtau.Core.DiffSinger.DiffSinger" .. name .. "Phonemizer",
          parts = { { name = "", pos = 0, dur = 1440, notes = notes } },
        },
      },
    })
    local got = {}
    for i, note in ipairs(paw.part(ids[1]):clips()[1]:notes()) do
      got[i] = note.lyric
    end
    eq(table.concat(got, " "), want, name)
  end
end)

test("utau: a clip exports to UTAU's .ust and to MIDI with lyrics", function()
  local part, clip = rich()
  if not utau.engine.find() then return "skipped: paw-utau-engine not found (set PAW_UTAU_ENGINE)" end
  local export = require("utau.export")
  local function plain(c)
    -- MIDI has no parts: the notes come back where they were in the song.
    local out, first = {}, c:notes()[1].start
    for _, n in ipairs(c:notes()) do
      out[#out + 1] = n.pitch .. "/" .. (n.start - first) .. "/" .. n.length .. "/" .. (n.lyric or "")
    end
    return table.concat(out, " ")
  end
  local want = plain(clip)
  for _, ext in ipairs({ "ust", "mid" }) do
    local path = T.scratch .. "/out/clip." .. ext
    local files = export.write(path, { clip = clip.id })
    eq(#files, 1, ext .. ": one file")
    local ids = require("utau.import").file(path, { at = 0 })
    local back = paw.part(ids[#ids]):clips()[1]
    eq(plain(back), want, ext .. ": the same notes and lyrics")
  end
  -- Through the command, on the clip under the cursor.
  paw.cursor.set_part(part)
  paw.cursor.set_beat(3)
  paw.cmd("utau.export", { T.scratch .. "/out/cmd.ustx", clip = true })
  eq(T.exists(T.scratch .. "/out/cmd.ustx"), true, "utau.export writes the file")
end, { tier = "release" })

test("utau: opening in OpenUtau writes a .ustx in the project folder and says what it would run", function()
  local part = rich()
  if not utau.engine.find() then return "skipped: paw-utau-engine not found (set PAW_UTAU_ENGINE)" end
  local export = require("utau.export")
  os.execute("mkdir -p '" .. T.scratch .. "/proj'")
  paw.project.save(T.scratch .. "/proj/song")
  eq(export.open_path(), T.scratch .. "/proj/song/song.ustx", "in the project folder, named after it")
  paw.opt.utau_openutau = ""
  local path, argv = export.open({ dry = true })
  eq(T.exists(path), true, "the file is written")
  eq(argv[#argv], path, "and OpenUtau is to be started on it")
  eq(argv[1], os.getenv("PAW_UTAU_OPENUTAU") or "OpenUtau", "as the extension starts it")
  paw.opt.utau_openutau = "env FOO=1 OpenUtau"
  eq(table.concat(export.open_command("/x.ustx"), " "), "env FOO=1 OpenUtau /x.ustx", "a command of one's own")
  paw.opt.utau_openutau = ""
  eq(part ~= nil, true, "")
end, { tier = "release" })

-- Freezing ----------------------------------------------------------------------------

test("utau: a frozen part plays the same audio as the sung one, and unfreezes", function()
  T.fresh()
  local why = need_singer()
  if why then return why end
  paw.project.tempo = 120
  local part = vocal("Lead", { 57, 60, 64 }, 0)
  utau.configure(part.id, { singer = SINGER })
  local sung = T.render({ bits = 16, tail = 0, ["end"] = 4 })
  local before = #paw.parts()
  paw.cursor.set_part(part)
  paw.cmd("utau.freeze")
  eq(utau.frozen(part.id), true, "the part is frozen")
  eq(#paw.parts(), before + 1, "with an audio part")
  local audio = paw.parts()[before + 1]
  eq(audio.name, "Lead (frozen)", "named after it, right below it")
  eq(audio:clips()[1].kind, "audio", "holding audio")
  eq(part.mute, true, "the vocal part is muted")
  eq(utau.status(part.id), "frozen", "and the engine leaves it")
  local found = false
  for _, t in ipairs(utau.snapshot().parts) do
    found = found or t.id == tostring(part.id)
  end
  eq(found, false, "it is not sent to the engine")
  local frozen = T.render({ bits = 16, tail = 0, ["end"] = 4 })
  local a, b = T.samples(sung), T.samples(frozen)
  eq(#a, #b, "renders of one length")
  local diff, energy = 0, 0
  for i = 1, #a do
    diff = math.max(diff, math.abs(a[i] - b[i]))
    energy = math.max(energy, math.abs(a[i]))
  end
  eq(energy > 0.05, true, "the sung part sounds")
  eq(diff < 0.002, true, "the frozen part sounds the same (largest difference " .. diff .. ")")
  paw.cmd("utau.unfreeze")
  eq(utau.frozen(part.id), false, "unfrozen")
  eq(#paw.parts(), before, "the audio part is gone")
  eq(part.mute, false, "the vocal part sounds again")
  local again = T.render({ bits = 16, tail = 0, ["end"] = 4 })
  eq(T.read_file(again.path) == T.read_file(sung.path), true, "and sings as it did")
end, { tier = "release" })

-- Singer presets -----------------------------------------------------------------------

test("utau: a part's voice is saved as a singer preset and given to another part", function()
  T.fresh()
  load()
  paw.opt.utau_presets_dir = T.scratch .. "/presets"
  local a = vocal("Lead")
  local b = vocal("Harmony")
  utau.configure(a.id, {
    singer = "Someone",
    phonemizer = "Some.Phonemizer",
    renderer = "CLASSIC",
    resampler = "moresampler",
    voice_color = "soft",
    options = { pitchmode = "manual", unison = "3" },
  })
  local device = utau.device_of(a.id)
  api.device_set_param(device, "brec", 30)
  api.device_set_param(device, "genc", -10)
  utau.configure(b.id, { singer = "Other", options = { keyshift = "12" } })
  api.device_set_param(utau.device_of(b.id), "tenc", 50)
  paw.cursor.set_part(a)
  paw.cmd("utau.singer_save", { "Soft", "lead" })
  local path = T.scratch .. "/presets/Soft lead.json"
  eq(T.exists(path), true, "the preset is a file in the presets folder")
  local text = T.read_file(path)
  eq(text:find('"singer": "Someone"', 1, true) ~= nil, true, "JSON, as the engine reads it")
  eq(#require("utau.singer_presets").list(), 1, "listed")
  paw.flush()
  api.undo_checkpoint()
  paw.cursor.set_part(b)
  paw.cmd("utau.singer_preset", { "soft" })
  local c = utau.config(b.id)
  eq(
    table.concat({ c.singer, c.phonemizer, c.renderer, c.resampler, c.voice_color }, " "),
    "Someone Some.Phonemizer CLASSIC moresampler soft",
    "the other part has the whole voice"
  )
  eq(
    c.options.pitchmode .. "/" .. c.options.unison .. "/" .. tostring(c.options.keyshift),
    "manual/3/nil",
    "with the preset's options and none of its own"
  )
  local params = api.device_get(utau.device_of(b.id)).params
  eq(params.brec .. "/" .. params.genc .. "/" .. params.tenc, "30/-10/0", "and the values its curves hold")
  paw.undo()
  eq(utau.config(b.id).singer, "Other", "one undo puts the old voice back")
  paw.cmd("utau.singer_delete", { "Soft", "lead" })
  eq(T.exists(path), false, "a preset is deleted")
  paw.opt.utau_presets_dir = ""
end)

-- Installing singers ------------------------------------------------------------------

--- A zip file (stored, not compressed) of `files` = { { name, data } }.
local function zip(path, files)
  local crc_table = {}
  for i = 0, 255 do
    local c = i
    for _ = 1, 8 do
      if c % 2 == 1 then
        c = bit.bxor(bit.rshift(c, 1), 0xEDB88320)
      else
        c = bit.rshift(c, 1)
      end
    end
    crc_table[i] = c
  end
  local function crc32(s)
    local c = 0xFFFFFFFF
    for i = 1, #s do
      c = bit.bxor(crc_table[bit.band(bit.bxor(c, s:byte(i)), 0xFF)], bit.rshift(c, 8))
    end
    c = bit.bxor(c, 0xFFFFFFFF)
    return c < 0 and c + 4294967296 or c
  end
  local function u16(v) return string.char(v % 256, math.floor(v / 256) % 256) end
  local function u32(v) return u16(v % 65536) .. u16(math.floor(v / 65536) % 65536) end
  local body, central, offset = {}, {}, 0
  for _, f in ipairs(files) do
    local name, data = f[1], f[2]
    local crc = crc32(data)
    local head = "PK\3\4"
      .. u16(20)
      .. u16(0x0800)
      .. u16(0)
      .. u16(0)
      .. u16(0x21)
      .. u32(crc)
      .. u32(#data)
      .. u32(#data)
      .. u16(#name)
      .. u16(0)
      .. name
    body[#body + 1] = head .. data
    central[#central + 1] = "PK\1\2"
      .. u16(20)
      .. u16(20)
      .. u16(0x0800)
      .. u16(0)
      .. u16(0)
      .. u16(0x21)
      .. u32(crc)
      .. u32(#data)
      .. u32(#data)
      .. u16(#name)
      .. u16(0)
      .. u16(0)
      .. u16(0)
      .. u16(0)
      .. u32(0)
      .. u32(offset)
      .. name
    offset = offset + #head + #data
  end
  local cd = table.concat(central)
  T.write_file(
    path,
    table.concat(body)
      .. cd
      .. "PK\5\6"
      .. u16(0)
      .. u16(0)
      .. u16(#files)
      .. u16(#files)
      .. u32(#cd)
      .. u32(offset)
      .. u16(0)
  )
end

test("utau: singers install from an archive or a folder, and are listed", function()
  T.fresh()
  load()
  local to = T.scratch .. "/openutau"
  local install = require("utau.install")
  eq(#install.installed({ to = to }), 0, "nothing installed yet")
  -- A folder.
  local folder = T.scratch .. "/Tiny Folder Bank"
  os.execute("mkdir -p '" .. folder .. "'")
  T.write_file(folder .. "/character.txt", "name=Tiny Folder\n")
  T.write_file(folder .. "/oto.ini", "a.wav=- a,0,100,-200,50,20\n")
  local got = install.install(folder, { to = to })
  eq(got[1].path, to .. "/Singers/Tiny Folder Bank", "a folder is copied into Singers")
  eq(T.exists(to .. "/Singers/Tiny Folder Bank/oto.ini"), true, "with its files")
  fails(function() install.install(folder, { to = to }) end, "installed already", "a second time")
  -- An archive, by the engine.
  if not utau.engine.find() then return "skipped (archives): paw-utau-engine not found (set PAW_UTAU_ENGINE)" end
  local archive = T.scratch .. "/tiny.zip"
  zip(archive, {
    { "Tiny Zip Bank/character.txt", "name=Tiny Zip\n" },
    { "Tiny Zip Bank/oto.ini", "a.wav=- a,0,100,-200,50,20\n" },
  })
  got = install.install(archive, { to = to })
  eq(#got, 1, "the engine reports what it installed")
  eq(got[1].kind .. " " .. got[1].path, "classic " .. to .. "/Singers/Tiny Zip Bank", "a classic voicebank in Singers")
  eq(T.exists(to .. "/Singers/Tiny Zip Bank/oto.ini"), true, "unpacked")
  local names = {}
  for _, s in ipairs(install.installed({ to = to })) do
    names[#names + 1] = s.name .. ":" .. s.type
  end
  eq(table.concat(names, " "), "Tiny Folder:classic Tiny Zip:classic", "both are listed")
  fails(function() install.install(T.scratch .. "/nothing.zip", { to = to }) end, "no such file", "a missing file")
end, { tier = "release" })

-- Harmony and doubling -----------------------------------------------------------------

test("utau: a harmony part sings the melody a diatonic interval away in the key", function()
  T.fresh()
  load()
  local h = require("utau.harmony")
  -- C major: C D E F G -> E F G A B a third above.
  eq(h.transpose(60, 2, h.parse_key("C")), 64, "C up a third is E")
  eq(h.transpose(62, 2, h.parse_key("C")), 65, "D up a third is F (a minor third)")
  eq(h.transpose(71, 2, h.parse_key("C")), 74, "B up a third is D, over the octave")
  eq(h.transpose(61, 2, h.parse_key("C")), 65, "C# keeps its distance from C")
  eq(h.transpose(69, -2, h.parse_key("A minor")), 65, "A down a third in A minor is F")
  eq(
    h.key_name(h.detect_key({ { 62, 1 }, { 64, 1 }, { 66, 1 }, { 67, 1 }, { 69, 2 }, { 71, 1 }, { 73, 1 }, { 74, 2 } })),
    "D major",
    "a D major scale is in D major"
  )
  local part, clip = vocal("Lead", { 60, 62, 64, 65, 67 }, 0)
  require("utau.notes").set_lyric(clip.id, 3, "ら")
  require("utau.notes").stroke(part.id, utau.device_of(part.id), "dyn", { { 1, -30 }, { 3, 10 } })
  utau.configure(part.id, { singer = "Someone" })
  paw.flush()
  paw.cursor.set_part(part)
  paw.cmd("utau.harmony", { "3up" })
  local made = paw.cursor.part()
  eq(made.name, "Lead (third above)", "a new part, named for the interval")
  eq(api.part_list()[2], made.id, "right under the lead")
  local pitches = {}
  for _, n in ipairs(made:clips()[1]:notes()) do
    pitches[#pitches + 1] = n.pitch
  end
  eq(table.concat(pitches, " "), "64 65 67 69 71", "the notes a third up in C major")
  eq(made:clips()[1]:notes()[3].lyric, "ら", "with the lyrics")
  eq(utau.config(made.id).singer, "Someone", "the voice")
  near(curve(made, "dyn", 2), curve(part, "dyn", 2), 1e-6, "and the curves")
  near(made.volume, part.volume - 3, 1e-6, "a little quieter")
  -- The project's key wins over the melody's.
  paw.harmony.set_key("A minor")
  paw.flush()
  api.undo_checkpoint()
  local _, info = h.create(part.id, { interval = "3down" })
  eq(h.key_name(info.key) .. " " .. info.key_source, "A minor project", "the project's key is used")
  paw.undo()
  eq(#paw.parts(), 2, "one undo removes a harmony part")
end)

test("utau: a harmony follows the key written at each note: a key change wins over the project's key", function()
  T.start()
  load()
  local part = vocal("Lead", { 60, 62, 64, 65, 62, 66 }, 0)
  paw.harmony.set_key("C major")
  paw.harmony.set_key("B minor", 4)
  paw.flush()
  paw.cursor.set_part(part)
  T.keys(":utau.harmony 3up<CR>")
  local pitches = {}
  for _, n in ipairs(paw.cursor.part():clips()[1]:notes()) do
    pitches[#pitches + 1] = n.pitch
  end
  eq(table.concat(pitches, " "), "64 65 67 69 66 69", "a third up in C major, then in B minor from beat 4")
  eq(paw.ui.message.text, "Lead (third above): 6 notes, a third above in C major, B minor (the key at each note)")
end)

test("utau: a double sings the same notes, a little apart in timing and tuning", function()
  T.fresh()
  load()
  local part, clip = vocal("Lead", { 60, 62, 64, 65, 67, 69 }, 0)
  paw.flush()
  paw.cursor.set_part(part)
  paw.cmd("utau.double")
  local made = paw.cursor.part()
  eq(made.name, "Lead (double)", "a double")
  local moved, tuned, same = 0, 0, true
  for i, n in ipairs(made:clips()[1]:notes()) do
    local src = clip:notes()[i]
    same = same and n.pitch == src.pitch and n.start == src.start
    local p = (n.meta or {}).utau or {}
    if p.tu then
      tuned = tuned + 1
      eq(math.abs(p.tu) <= 8, true, "tuning within 8 cents")
    end
    if p.ph and p.ph[1].index == 0 and p.ph[1].offset then
      moved = moved + 1
      eq(math.abs(p.ph[1].offset) <= 18, true, "onset within 18 ticks")
    end
  end
  eq(same, true, "the same notes")
  eq(moved > 0 and tuned > 0, true, "some notes start a little apart, some are tuned a little apart")
  local first = made:clips()[1]:notes()[1].meta.utau
  paw.cursor.set_part(part)
  paw.cmd("utau.double")
  local again = paw.cursor.part():clips()[1]:notes()[1].meta.utau
  eq(paw.inspect(again), paw.inspect(first), "a double of the same take is the same")
end)

-- What depends on the renderer ------------------------------------------------------------

--- Stand in for the engine: what is sent is kept, decoded, instead of sent.
local function stand_in()
  local proto = require("utau.proto")
  local mp = require("utau.msgpack")
  local sent = {}
  local real_send, real_connected = utau.engine.send, utau.engine.connected
  utau.engine.send = function(frame)
    for _, f in ipairs((proto.split(frame))) do
      sent[#sent + 1] = { name = proto.name[f.type], body = mp.decode(f.body, 1) }
    end
    return true
  end
  utau.engine.connected = function() return true end
  local function restore()
    utau.engine.send, utau.engine.connected = real_send, real_connected
  end
  return sent, restore
end

test("utau: AI pitch, takes and the renderer's curves send what the protocol says", function()
  T.fresh()
  load()
  local proto = require("utau.proto")
  local mp = require("utau.msgpack")
  local r = require("utau.renderer")
  local part, clip = vocal("Lead", { 60, 62, 64 }, 0)
  paw.flush()
  local sent, restore = stand_in()
  local ok, err = pcall(function()
    paw.cursor.set_part(part)
    paw.cursor.set_beat(0)
    -- AI pitch is a part option the engine reads.
    paw.cmd("utau.ai_pitch", { "off" })
    eq(utau.config(part.id).options.pitchmode, "manual", "off is pitchmode=manual")
    paw.cmd("utau.ai_pitch", { "on" })
    eq(utau.config(part.id).options, nil, "on is the engine's default")
    -- A retake is RunBatchEdit "retake" for the clip's part.
    local id = r.retake(clip.id, "new", { kind = "timbre", notes = { [2] = true } })
    local m = sent[#sent]
    eq(m.name, "RunBatchEdit", "a batch edit is sent")
    eq(
      m.body[1] .. " " .. m.body[2] .. " " .. m.body[3][1] .. " " .. m.body[4][1],
      id .. " retake " .. clip.id .. " 2",
      "request, name, part and note"
    )
    local args = require("utau.json").decode(m.body[5])
    eq(args.action .. " " .. args.kind .. " " .. args.notes[1], "new timbre 2", "and the arguments the engine reads")
    -- The answer, as the engine frames it.
    local answer =
      '{"error":null,"changed":1,"phrases":[{"hash":"77","start":0,"current":1,"count":2,"vcurrent":0,"vcount":1,"notes":[1,2,3]}]}'
    local frame = proto.frame(
      proto.type.BatchEditResult,
      mp.array(5) .. mp.uint(id) .. mp.bool(true) .. mp.str(answer) .. mp.array(0) .. mp.array(0)
    )
    local f = proto.split(frame)[1]
    utau.engine.handlers.BatchEditResult(proto.message(f), f)
    eq(r.take_info(clip.id, 2).current .. "/" .. r.take_info(clip.id, 2).count, "1/2", "the take each note is on")
    eq(r.last.changed, 1, "and how many phrases changed")
    for _, action in ipairs({ "prev", "next", "info" }) do
      r.retake(clip.id, action)
      eq(require("utau.json").decode(sent[#sent].body[5]).action, action, action .. " is sent")
    end
    -- A curve of the renderer's own, drawn on a slot of the device.
    utau.renderers = {
      renderers = {
        {
          id = "DIFFSINGER",
          name = "DIFFSINGER",
          singer_types = { "diffsinger" },
          expressions = {
            { abbr = "dyn", name = "dynamics", min = -240, max = 120, default = 0, kind = 1 },
            { abbr = "ene", name = "energy", min = -100, max = 100, default = 0, kind = 1 },
            { abbr = "spk1", name = "voice colour 1", min = 0, max = 100, default = 100, kind = 1 },
          },
        },
      },
      resamplers = {},
      wavtools = {},
    }
    utau.configure(part.id, { renderer = "DIFFSINGER" })
    local names = {}
    for _, e in ipairs(r.extra_expressions(part.id)) do
      names[#names + 1] = e.abbr
    end
    eq(table.concat(names, " "), "ene spk1", "the renderer's own curves are offered")
    paw.cmd("utau.curve", { "ene" })
    paw.cmd("utau.curve", { "spk1" })
    eq(r.slot_of(part.id, "ene") .. " " .. r.slot_of(part.id, "spk1"), "x1 x2", "each on a slot")
    eq(api.device_get(utau.device_of(part.id)).params.x2, 100, "starting at the curve's default")
    require("utau.notes").stroke(part.id, utau.device_of(part.id), "x1", { { 0, 40 }, { 2, -20 } })
    paw.flush()
    local vpart = utau.snapshot().vparts[1]
    local by = {}
    for _, c in ipairs(vpart.curves) do
      by[c.abbr] = c
    end
    eq(by.ene ~= nil and by.ene.knots[1][2], 40, "the engine gets the curve by its own name, in its units")
    eq(by.spk1 ~= nil and #by.spk1.knots, 0, "an untouched curve is at its default")
    -- Unison and shifts are options too.
    paw.cmd("utau.unison", { 4, spacing = 50 })
    paw.cmd("utau.shift", { 12, cents = -20 })
    local o = utau.config(part.id).options
    eq(
      o.unison .. " " .. o.unison_spacing .. " " .. o.keyshift .. " " .. o.pitchshift,
      "4 50 12 -20",
      "unison and shift options"
    )
    local snap = utau.snapshot()
    local opts = snap.parts[1].config.options
    eq(opts.unison .. " " .. opts.keyshift, "4 12", "and the engine is given them")
  end)
  restore()
  if not ok then error(err, 0) end
end)

test("utau: a timing take moves note onsets, and take 0 puts them back", function()
  T.fresh()
  load()
  local r = require("utau.renderer")
  local part, clip = vocal("Lead", { 60, 62, 64, 65, 67, 69, 71, 72 }, 0)
  paw.flush()
  local n = r.timing(clip.id, 1)
  eq(n > 0, true, "notes moved")
  local offsets = {}
  for _, note in ipairs(clip:notes()) do
    local ph = note.meta.utau and note.meta.utau.ph
    offsets[#offsets + 1] = ph and ph[1].offset or 0
  end
  for _, o in ipairs(offsets) do
    eq(math.abs(o) <= r.TIMING_RANGE, true, "within the range")
  end
  r.timing(clip.id, 1)
  local same = {}
  for _, note in ipairs(clip:notes()) do
    local ph = note.meta.utau and note.meta.utau.ph
    same[#same + 1] = ph and ph[1].offset or 0
  end
  eq(table.concat(same, " "), table.concat(offsets, " "), "the same take is the same")
  r.timing(clip.id, 0)
  for _, note in ipairs(clip:notes()) do
    eq(((note.meta or {}).utau or {}).ph, nil, "take 0 takes the offsets away")
  end
  eq(part ~= nil, true, "")
end)

test("Enter typed before the picker of singers showed chooses only a singer that typed text names", function()
  load()
  T.start({ parts = { { name = "Vocal" } } })
  local part = paw.parts()[1].id
  local picker = require("utau.singer_picker")
  local singers, configure, chosen = utau.singers, utau.configure, {}
  utau.singers = { { name = "Alto", id = "a", type = "x" }, { name = "Tenor", id = "t", type = "x" } }
  utau.configure = function(_, how) chosen[#chosen + 1] = how.singer end
  paw.keymap.set("<F6>", function() picker:open(part) end, { mode = "n" })
  T.after(function()
    utau.singers, utau.configure = singers, configure
    paw.keymap.del("<F6>", { mode = "n" })
  end)
  T.input("<F6><CR>", { one_turn = true })
  eq(chosen, {}, "an unseen Enter chooses no singer")
  T.input("<Esc>")
  T.input("<F6>ten<CR>", { one_turn = true })
  eq(chosen, { "t" }, "Enter after a name chooses that singer")
end)

--- The voice of each vocal part, by the name of the part.
local function voice_numbers()
  local out = {}
  for _, vocal in ipairs(utau.vocal_parts()) do
    out[api.part_get(vocal.part, "name")] = utau.voices.voice_of(vocal.device)
  end
  return out
end

--- What gives a song of three sung parts one more vocal part above the
--- last two, and the voices of the parts then.
local NEW_PARTS = {
  { ":utau.harmony 3up<CR>", { Lead = 1, Choir = 2, Low = 3, ["Lead (third above)"] = 4 } },
  { ":utau.double<CR>", { Lead = 1, Choir = 2, Low = 3, ["Lead (double)"] = 4 } },
  { ":part.duplicate<CR>", { Lead = 1, Choir = 2, Low = 3, ["Lead copy"] = 4 } },
}

test("utau: a new vocal part between others leaves the voice and the sound of each other part", function()
  for _, row in ipairs(NEW_PARTS) do
    T.start()
    load()
    local parts = {}
    for i, name in ipairs({ "Lead", "Choir", "Low" }) do
      parts[i] = vocal(name, { 60, 62 }, 0)
    end
    local frames = fake_engine()
    utau.engine.info = { version = require("utau.proto").VERSION }
    T.settle()
    for i, part in ipairs(parts) do
      engine_sings(part, { { "h" .. i, 0, 0.5 } })
    end
    paw.cursor.set_part(parts[1])
    T.keys(row[1])
    T.settle()
    eq(voice_numbers(), row[2], row[1])
    local asked = frames_of(frames, "AudioWanted")
    for i, part in ipairs(parts) do
      eq(utau.missing_audio(tostring(part.id)), {}, "the sound of " .. part.name .. " is still there")
      eq(#utau.voices.list(utau.device_of(part.id)), 1, "and its device has it")
      utau.engine.handlers.PhraseLayout(utau.layouts[tostring(part.id)])
      eq(frames_of(frames, "AudioWanted"), asked, "nothing of phrase " .. i .. " is asked for again")
    end
  end
end)

--- Let the fake engine answer with the phonemes of `clip`, as a frame of the
--- protocol. Each of `list` is a note: true sings, false is a phoneme that
--- the voicebank does not have, and a text is the reason of a refusal. Each
--- note is one beat. `old` leaves out the reasons, as an engine before 1.2.
local function engine_phonemes(clip, list, old)
  local proto, mp = require("utau.proto"), require("utau.msgpack")
  local refused = {}
  local function note(id)
    local answer = list[id]
    if type(answer) == "string" then refused[#refused + 1] = { id, answer } end
    local name = type(answer) == "string" and "error" or "l"
    return mp.array(2)
      .. mp.uint(id)
      .. mp.array(1)
      .. mp.array(7)
      .. mp.str(name)
      .. mp.str("")
      .. mp.int((id - 1) * 480)
      .. mp.int(id * 480)
      .. mp.float(0)
      .. mp.float(0)
      .. mp.uint(answer == true and 0 or 1)
  end
  local ids = {}
  for id in ipairs(list) do
    ids[id] = id
  end
  local body = mp.str(tostring(clip.id)) .. mp.uint(1000000) .. mp.list(ids, note) .. mp.list({}, mp.uint)
  if not old then
    body = body .. mp.list(refused, function(x) return mp.array(2) .. mp.uint(x[1]) .. mp.str(x[2]) end)
  end
  T.after(function() utau.phonemes[clip.id] = nil end)
  utau.engine.receive({ { type = proto.type.Phonemes, body = mp.array(old and 4 or 5) .. body } })
  utau.engine.dispatch(60000)
end

--- The line of `:utau.status` about the part `name`.
local function status_line(name)
  T.keys(":utau.status<CR>")
  for line in paw.ui.message.text:gmatch("[^\n]+") do
    if line:find(name .. ": ", 1, true) == 1 then return line end
  end
end

--- A part Lead of the singer Milk with the words `we the tide` on three
--- notes, open in the piano roll, on a fake engine. Gives the part, its
--- clip and the frames that the engine gets.
local function sung_words()
  local part, clip = lead_in_roll()
  local frames = fake_engine()
  utau.configure(part.id, { singer = "Milk", phonemizer = ENGLISH })
  T.keys("\\wwe the tide<CR>")
  T.settle()
  return part, clip, frames
end

--- The reason of a refused note as each engine gives it: with its words,
--- and before protocol 1.2 with none.
local REFUSALS = {
  { false, 'Unrecognized phoneme "tide"' },
  { true, "it gives no reason" },
}

test("utau: a note that the phonemizer refuses is an error with its bar, lyric and reason, not a ready part", function()
  for _, row in ipairs(REFUSALS) do
    local part, clip = sung_words()
    engine_phonemes(clip, { true, true, 'Unrecognized phoneme "tide"\n  at OpenUtau' }, row[1])
    engine_sings(part, { { "h1", 0, 1 } })
    T.settle()
    eq(utau_problems("phonemes"), {
      "phonemes: `tide` is silent, the phonemizer refuses it ("
        .. row[2]
        .. "): change the lyric, or choose another phonemizer with `:utau.phonemizer`",
    }, "the note is in the Problems list")
    local why = "1 note cannot be sung, bar 1.3, `tide`: the phonemizer refuses it (" .. row[2] .. ")"
    eq(status_line("Lead"), "Lead: failed 1 final (" .. why .. ")", "the part is not ready, and says why")
    local provider = paw.render.providers:get("utau")
    eq(
      provider.pending({ start = 0 }),
      { { part = part.id, what = "Lead", state = "failed", why = why } },
      "a render that hears the note names it"
    )
    eq(provider.pending({ start = 0, ["end"] = 2 }), {}, "a render that ends before it does not")
    T.keys(":copen<CR>")
    local screen = T.screen(160, 40)
    eq(screen:find("1.3[^\n]*`tide` is silent") ~= nil, true, "`:copen` gives its bar and its lyric:\n" .. screen)
    engine_phonemes(clip, { true, true, true }, row[1])
    T.settle()
    eq(status_line("Lead"), "Lead: ready 1 final", "a lyric that it reads makes the part ready")
  end
end)

test("utau: the log line of a refused note has no message of its own when the note has one", function()
  sung_words()
  local log = utau.log
  T.after(function() utau.log = log end)
  local line = { level = 4, source = "openutau", message = "phonemizer error tide System.Exception: Unrecognized" }
  for _, row in ipairs({ { 0x00010002, "before" }, { 0x00010001, "utau: the engine logged 1 error" } }) do
    utau.engine.info = { version = row[1] }
    paw.notify("before")
    utau.engine.handlers.Log(line)
    T.settle()
    eq(paw.ui.message.text:find(row[2], 1, true), 1, paw.ui.message.text)
  end
end)

--- The informations of the notes of `clip`: the places and the words.
local function informations(clip)
  local out = {}
  for _, d in ipairs(paw.diagnostic.get({ clip = clip.id }, { severity = "info" })) do
    out[#out + 1] = { paw.diagnostic.places(d)[1], d.message }
  end
  return out
end

test("utau: a phrase that the user made silent says so, and the part is ready and renders", function()
  local part, clip = sung_words()
  engine_phonemes(clip, { true, true, true })
  local quiet = "silent by the `dyn` curve or the volume of the notes"
  paw.notify("before")
  engine_sings(part, { { "h1", 0, 0.9 }, { "h2", 1, 1.5, silent = true } })
  T.settle()
  eq(informations(clip), { { 3, "the phrase from `tide` on is " .. quiet } }, "its first note has a mark")
  eq(utau_problems("silent"), {}, "which is no problem")
  eq(paw.ui.message.text, "before", "no message says that a note cannot be sung")
  local phrases = require("utau.singer").phrases(clip:get())
  eq({ phrases[1].state, phrases[1].message }, { "sung" }, "the phrase with sound says nothing more")
  eq({ phrases[2].state, phrases[2].message }, { "sung", quiet }, "the row says why the other is not heard")
  eq(status_line("Lead"), "Lead: ready 1 final, 1 silent (" .. quiet .. ")", "the status counts it apart")
  eq(paw.render.providers:get("utau").pending({ start = 0 }), {}, "a render does not stop for it")
  engine_sings(part, { { "h1", 0, 0.9 }, { "h2", 1, 1.5 } })
  T.settle()
  eq(informations(clip), {}, "the phrase has sound now")
  eq(status_line("Lead"), "Lead: ready 2 final", "and the status says nothing more")
end)

--- Where a silent phrase starts and stops in seconds, and the place and the
--- lyric of the note that has its mark. The notes `we the tide` are half a second each.
local SILENT_PHRASES = {
  { 0.02, 0.5, 1, "we" },
  { 0.52, 1, 2, "the" },
  { 0.52, 1.5, 2, "the" },
  { 0.4, 1, 2, "the" },
  { 0.4, 1.5, 2, "the" },
}

test("utau: a silent phrase marks its first note, also when it starts a little after or before it", function()
  local part, clip = sung_words()
  engine_phonemes(clip, { true, true, true })
  for i, row in ipairs(SILENT_PHRASES) do
    local phrases = { { "s" .. i, row[1], row[2], silent = true } }
    if row[1] > 0.1 then table.insert(phrases, 1, { "h" .. i, 0, 0.55 }) end
    engine_sings(part, phrases)
    T.settle()
    eq(
      informations(clip),
      { { row[3], "the phrase from `" .. row[4] .. "` on is silent by the `dyn` curve or the volume of the notes" } },
      "a phrase from " .. row[1] .. " to " .. row[2]
    )
  end
end)

test("utau: gR asks the engine for a failed phrase again, and its problem goes when it is sung", function()
  local part, clip, frames = sung_words()
  engine_phonemes(clip, { true, true, true })
  engine_sings(part, { { "h1", 0, 0.9 }, { "h2", 1, 1.5, "error" } })
  render_failed(part, clip, { note = 3, lyric = "tide", alias = "t ay", start = 1, stop = 1.5 })
  T.settle()
  eq(#utau_problems("render"), 1, "the phrase failed")
  T.keys("gR")
  eq(frames[#frames], require("utau.proto").encode.invalidate(tostring(part.id), ""), "gR asks for the part again")
  engine_sings(part, { { "h1", 0, 0.9, "rendering" }, { "h2", 1, 1.5, "rendering" } })
  eq(#utau_problems("render"), 1, "the problem stays while the phrase renders")
  engine_sings(part, { { "h1", 0, 0.9 }, { "h2", 1, 1.5 } })
  T.settle()
  eq(utau_problems("render"), {}, "the phrase is sung, and its problem is gone")
end)

test("utau: a transpose says nothing of the notes until the engine has their new phonemes", function()
  local _, clip = sung_words()
  engine_phonemes(clip, { true, true, false })
  T.settle()
  eq(paw.ui.message.text:find("^utau: Lead: 1 note cannot be sung") ~= nil, true, paw.ui.message.text)
  local notify, told = paw.notify, {}
  T.after(function() paw.notify = notify end)
  paw.notify = function(text, ...)
    if text:find("^utau: ") then told[#told + 1] = text end
    return notify(text, ...)
  end
  T.keys("0v$2+<Esc>")
  T.settle()
  eq(clip:notes()[3].pitch, 66, "the notes are two semitones higher")
  eq(told, {}, "the engine still works on the phonemes")
  engine_phonemes(clip, { true, true, false })
  T.settle()
  eq(told, {}, "and the same note has the same problem")
  engine_phonemes(clip, { true, true, true })
  T.settle()
  eq(told, { "utau: Lead: each note can be sung now" }, "the news comes with the phonemes")
end)

--- What `:utau.phonemizer` says on a part of an English singer.
local VOICE_LANGUAGES = {
  { "ARPA", "phonemizer: EN ARPA" },
  {
    "DE VCCV",
    "phonemizer: DE VCCV reads German, and Milk is a voice of English: it can lack the sounds. "
      .. "`:utau.phonemizer default` gives back its own",
  },
}

test("utau: :utau.phonemizer warns when the phonemizer reads another language than the voice", function()
  local part = sung_words()
  local listed, singers = utau.phonemizers, utau.singers
  T.after(function()
    utau.phonemizers, utau.singers = listed, singers
  end)
  utau.phonemizers = {
    { id = ENGLISH, name = "EN ARPA", tag = "EN ARPA", language = "EN" },
    { id = "OpenUtau.Plugin.Builtin.GermanVCCVPhonemizer", name = "DE VCCV", tag = "DE VCCV", language = "DE" },
  }
  utau.singers = { { id = "Milk", name = "Milk", phonemizer = ENGLISH } }
  for _, row in ipairs(VOICE_LANGUAGES) do
    T.keys(":utau.phonemizer " .. row[1] .. "<CR>")
    eq(paw.ui.message.text, row[2], row[1])
  end
  eq(utau.config(part.id).phonemizer, utau.phonemizers[2].id, "the part has the phonemizer that was asked for")
end)

test("utau: of two parts with one voice, the copy gets a new voice also when it stands first", function()
  T.start()
  load()
  vocal("Source", { 60 }, 0)
  local copy = vocal("Copy", { 60 }, 0)
  T.settle()
  api.device_set_param(utau.device_of(copy.id), "voice", 1)
  api.part_move(copy.id, 1)
  eq(api.part_list()[1], copy.id, "the copy stands above its source")
  utau.assign_voices()
  eq(voice_numbers(), { Source = 1, Copy = 2 }, "the source keeps its voice")
end)
