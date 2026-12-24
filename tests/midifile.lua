-- Tests of Standard MIDI Files: reading them (paw.midifile), opening one as
-- a project, bringing one into a project, and writing one. The files are
-- made here, byte by byte. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq, near = T.test, T.eq, T.near
local api = paw.api
local smf = paw.midifile

-- The tabs and windows the suite started with: `:e roll` and the piano roll
-- opened here change them, and the tests after these expect them as they were.
local initial = paw.layout.capture()

local function start()
  return T.start({ reset = function() paw.layout.restore(initial) end })
end

-- Bytes ------------------------------------------------------------------------

local function vlq(n)
  local bytes = { string.char(n % 128) }
  n = math.floor(n / 128)
  while n > 0 do
    table.insert(bytes, 1, string.char(128 + n % 128))
    n = math.floor(n / 128)
  end
  return table.concat(bytes)
end
local function u16(n) return string.char(math.floor(n / 256) % 256, n % 256) end
local function u32(n) return u16(math.floor(n / 65536)) .. u16(n % 65536) end
local function chunk(id, body) return id .. u32(#body) .. body end
local function header(format, ntracks, division) return chunk("MThd", u16(format) .. u16(ntracks) .. u16(division)) end
--- An event: its delta time, then its bytes (a status byte left out is running status).
local function ev(delta, ...) return vlq(delta) .. string.char(...) end
local function meta(delta, kind, body) return vlq(delta) .. "\255" .. string.char(kind) .. vlq(#body) .. body end
local function tempo(delta, bpm)
  local us = math.floor(60000000 / bpm + 0.5)
  return meta(delta, 0x51, string.char(math.floor(us / 65536), math.floor(us / 256) % 256, us % 256))
end
local function track(...) return chunk("MTrk", table.concat({ ... }) .. "\0\255\47\0") end

local folder = 0
local function file(name, bytes)
  folder = folder + 1
  local dir = T.scratch .. "/midifile" .. folder
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/" .. name, bytes)
  return dir .. "/" .. name
end

--- Format 0 at 96 ticks a beat: a melody on channel 1 and drums on channel
--- 10, in one track, with running status, controllers, a tempo change, a
--- time signature, a marker, a lyric and a sysex.
local function format0()
  return header(0, 1, 96)
    .. track(
      meta(0, 0x03, "Demo song"),
      tempo(0, 100),
      meta(0, 0x58, string.char(3, 2, 24, 8)), -- 3/4
      meta(0, 0x06, "Verse"),
      ev(0, 0xC0, 5), -- program 5 on channel 1
      ev(0, 0xB0, 7, 100), -- volume
      meta(0, 0x05, "la"),
      ev(0, 0x90, 60, 100), -- C4 on
      ev(0, 64, 90), -- E4 on, running status
      ev(0, 0x99, 36, 120), -- kick on channel 10
      ev(48, 0x89, 36, 0),
      ev(0, 0xE0, 0, 96), -- bend up, 0x3000
      ev(0, 0xD0, 64), -- channel pressure
      vlq(0) .. "\240\3\65\16\247", -- sysex
      ev(48, 0x80, 60, 0), -- C4 off: a beat long
      ev(0, 0x90, 64, 0), -- E4 off by velocity 0
      tempo(96, 150), -- at beat 2
      ev(0, 0x90, 67, 80),
      ev(192, 0x80, 67, 0)
    ) -- G4: two beats
end

--- Format 1 at 480 ticks a beat: a conductor track and two named tracks,
--- one striking a key again before letting it go.
local function format1()
  return header(1, 3, 480)
    .. track(meta(0, 0x03, "Conductor"), tempo(0, 90), meta(0, 0x58, string.char(4, 2, 24, 8)), tempo(1920, 120))
    .. track(
      meta(0, 0x03, "Bass"),
      ev(0, 0x91, 40, 100),
      ev(240, 0x91, 40, 90), -- struck again half a beat in
      ev(240, 0x81, 40, 0),
      ev(480, 0x81, 40, 0), -- the first ends at 1, the second at 2
      ev(0, 0xB1, 1, 64)
    ) -- mod wheel at beat 2
    .. track(meta(0, 0x03, "Lead"), ev(1920, 0x92, 72, 110), ev(960, 0x82, 72, 0)) -- bar 2, two beats
end

local function names()
  local out = {}
  for _, t in ipairs(paw.parts()) do
    out[#out + 1] = t.name
  end
  return table.concat(out, ",")
end

local function control(list, kind, number)
  for _, c in ipairs(list) do
    if c.type == kind and (number == nil or c.number == number) then return c end
  end
end

-- Reading ----------------------------------------------------------------------

--- The value at a dotted path of a parsed file: "tracks.1.notes.2.pitch". A
--- path "skipped.<what>" names a count of what the reader left out.
local function field(f, path)
  if path:sub(1, 8) == "skipped." then return f.skipped[path:sub(9)] end
  local v = f
  for key in path:gmatch("[^.]+") do
    if type(v) ~= "table" then return nil end
    v = v[tonumber(key) or key]
  end
  return v
end

local function key_bytes(delta, sharps, minor) return meta(delta, 0x59, string.char(sharps % 256, minor and 1 or 0)) end

local function key_file()
  return header(1, 2, 96)
    .. track(meta(0, 0x03, "Conductor"), key_bytes(0, 2, false), key_bytes(384, -3, true), key_bytes(96, 0, false))
    .. track(meta(0, 0x03, "Lead"), ev(0, 0x90, 60, 100), ev(96, 0x80, 60, 0))
end

local function all_keys()
  local keys = {}
  for sharps = -7, 7 do
    for _, minor in ipairs({ false, true }) do
      keys[#keys + 1] = key_bytes(#keys == 0 and 0 or 96, sharps, minor)
    end
  end
  return keys
end

local cut = format1()

--- Byte fixtures of the reader: each row is the bytes, then `path=value`
--- pairs that the parsed file must give, split by "; ". A path ends in `#`
--- for the length of a list. A value is compared as text.
local READS = {
  {
    "format 0 with running status, controllers, tempo, metre, a marker, a lyric and a sysex",
    format0(),
    "format=0; ppq=96; tracks.#=1; tracks.1.name=Demo song; tracks.1.notes.#=4; tracks.1.notes.1.channel=9; "
      .. "tracks.1.notes.2.pitch=60; tracks.1.notes.2.length=96; tracks.1.notes.2.lyric=la; "
      .. "tracks.1.notes.3.pitch=64; tracks.1.notes.3.length=96; tempos.#=2; tempos.2.bpm=150; tempos.2.tick=192; "
      .. "signatures.1.num=3; signatures.1.den=4; markers.1.text=Verse; skipped.sysex=1; "
      .. "tracks.1.controls.1.program=5; tracks.1.controls.2.number=7; tracks.1.controls.2.value=100; "
      .. "tracks.1.controls.3.type=bend; tracks.1.controls.3.value=12288",
  },
  {
    "format 1 pairs a key struck again first on, first off",
    format1(),
    "tracks.#=3; tracks.2.notes.#=2; tracks.2.notes.1.length=480; tracks.2.notes.2.tick=240; "
      .. "tracks.2.notes.2.length=720; tempos.#=2",
  },
  {
    "format 2 tracks follow one another",
    header(2, 2, 96)
      .. track(ev(0, 0x90, 60, 100), ev(96, 0x80, 60, 0))
      .. track(ev(0, 0x90, 62, 100), ev(96, 0x80, 62, 0)),
    "tracks.2.notes.1.tick=96",
  },
  {
    "frame timing of 25 frames a second and 40 ticks a frame is a second of two beats at 120",
    header(0, 1, 0xE728) .. track(tempo(0, 60), ev(0, 0x90, 60, 100), ev(1000, 0x80, 60, 0)),
    "tempos.1.bpm=120; beats of note 1=2",
  },
  { "a file cut short reads what is there", cut:sub(1, #cut - 7), "skipped.a track cut short=1" },
  {
    "key signatures with their sharps or flats and their mode",
    key_file(),
    "keys.#=3; keys.1.sharps=2; keys.1.minor=false; keys.2.tick=384; keys.2.sharps=-3; keys.2.minor=true; "
      .. "keys.3.tick=480; keys.3.sharps=0; skipped.key signatures=nil",
  },
  {
    "every key signature from 7 flats to 7 sharps in both modes",
    header(0, 1, 96) .. track(unpack(all_keys())),
    "keys.#=30; keys.1.sharps=-7; keys.30.sharps=7; keys.30.minor=true",
  },
  {
    "a key signature with no mode byte is left out and counted",
    header(0, 1, 96) .. track(meta(0, 0x59, string.char(1)), ev(0, 0x90, 60, 100)),
    "keys.#=0; skipped.other meta events=1",
  },
  {
    "a lyric goes on the note at its tick or the next one, and the report names each moved or dropped",
    header(0, 1, 96) .. track(
      meta(0, 0x05, "a"),
      ev(0, 0x90, 60, 100),
      meta(48, 0x05, "b"),
      ev(48, 0x80, 60, 0),
      ev(0, 0x90, 62, 100),
      ev(96, 0x80, 62, 0),
      meta(96, 0x05, "c")
    ),
    'tracks.1.notes.1.lyric=a; tracks.1.notes.2.lyric=b; skipped.lyric "b" of beat 1.5 moved to the next note, '
      .. 'at beat 2=1; skipped.lyric "c" of beat 4 dropped: no note at or after it=1',
  },
}

test("the reader gives the notes, controls, tempo map, metre, keys and markers of each byte fixture", function()
  for _, row in ipairs(READS) do
    local name, f = row[1], assert(smf.parse(row[2]))
    for pair in (row[3] .. "; "):gmatch("(.-); ") do
      local path, want = pair:match("^(.*)=(.-)$")
      local got
      if path == "beats of note 1" then
        got = f.tracks[1].notes[1].length / f.ppq
      elseif path:sub(-1) == "#" then
        got = #field(f, path:sub(1, -3))
      else
        got = field(f, path)
      end
      eq(tostring(got), want, name .. ": " .. path)
    end
  end
  local none, why = smf.parse("RIFF....WAVEfmt ")
  eq({ none, why }, { nil, "not a MIDI file" }, "a wav is refused in words")
end)

test("a MIDI file written and read again keeps its notes, controls, tempo map and markers", function()
  local f = assert(smf.parse(format0()))
  local again = assert(smf.parse(smf.encode({
    format = 1,
    ppq = f.ppq,
    tempos = f.tempos,
    signatures = f.signatures,
    markers = f.markers,
    tracks = { {}, f.tracks[1] },
  })))
  eq(#again.tracks[2].notes, 4, "the notes")
  for i, n in ipairs(f.tracks[1].notes) do
    local m = again.tracks[2].notes[i]
    eq(
      m.tick .. ":" .. m.length .. ":" .. m.pitch .. ":" .. m.velocity .. ":" .. m.channel .. ":" .. tostring(m.lyric),
      n.tick .. ":" .. n.length .. ":" .. n.pitch .. ":" .. n.velocity .. ":" .. n.channel .. ":" .. tostring(n.lyric),
      "note " .. i
    )
  end
  eq(#again.tracks[2].controls, #f.tracks[1].controls, "the controls")
  eq(#again.tempos, 2, "the tempos")
  eq(again.signatures[1].num, 3, "the metre")
  eq(again.markers[1].text, "Verse", "the marker")
end)

test("a MIDI file with key signatures opens with them as key changes, and :import adds them at the start", function()
  start()
  local path = file("keys.mid", key_file())
  smf.open(path)
  local list = paw.harmony.key_changes()
  eq(#list, 3, "three key changes")
  eq(list[1].key, "D major", "two sharps")
  eq(list[2].key, "C minor", "three flats, minor")
  eq(list[3].key, "C major", "none")
  near(list[2].beat, 4, 1e-9, "bar two")
  start()
  paw.harmony.set_key("A minor", 4)
  paw.harmony.set_key("E minor", 8)
  smf.import(path, { start = 4 })
  list = paw.harmony.key_changes()
  local names = {}
  for i, k in ipairs(list) do
    names[i] = k.beat .. " " .. k.key
  end
  eq(
    names,
    { "4 D major", "8 C minor", "9 C major" },
    "the beats of the file from the start, and the one at 4 and 8 replaced"
  )
  paw.keymap.feed("u")
  eq(#paw.harmony.key_changes(), 0, "one undo takes back the key changes with the notes")
  eq(#paw.parts(), 0, "and the parts")
end)

test("key changes are written as key signatures and read back, by the nearest signature of their spelling", function()
  start()
  local read = assert(smf.parse(header(0, 1, 96) .. track(unpack(all_keys()))))
  local path = file(
    "all-keys.mid",
    header(1, 2, 96) .. track(unpack(all_keys())) .. track(ev(0, 0x90, 60, 100), ev(96, 0x80, 60, 0))
  )
  smf.open(path)
  smf.export(T.scratch .. "/all-keys-out.mid")
  local again = assert(smf.read(T.scratch .. "/all-keys-out.mid"))
  local got, want = {}, {}
  for i, k in ipairs(again.keys) do
    got[i] = k.sharps .. ":" .. tostring(k.minor)
    want[i] = read.keys[i].sharps .. ":" .. tostring(read.keys[i].minor)
  end
  eq(#got, 30, "all the signatures are written")
  eq(got, want, "each of the 30 signatures comes back as it was read")
  start()
  paw
    .add_part({ name = "Lead" })
    :add_clip({ start = 0, length = 8, notes = { { start = 0, length = 1, pitch = 60, velocity = 90 } } })
  local cases = {
    { beat = 0, key = "Db minor", want = "0:4:true" },
    { beat = 2, key = "G# major", want = "1920:-4:false" },
    { beat = 4, key = "Gb major", want = "3840:-6:false" },
    { beat = 5, key = "F# minor", want = "4800:3:true" },
    { beat = 6, key = "D dorian" },
  }
  for _, c in ipairs(cases) do
    paw.harmony.set_key(c.key, c.beat)
  end
  local out = T.scratch .. "/keys-out.mid"
  smf.export(out)
  local f = assert(smf.read(out))
  got, want = {}, {}
  for i, k in ipairs(f.keys) do
    got[i] = k.tick .. ":" .. k.sharps .. ":" .. tostring(k.minor)
  end
  for _, c in ipairs(cases) do
    want[#want + 1] = c.want
  end
  eq(got, want, "the nearest signature that exists, flats for a flat name, at 960 ticks a beat")
  local keys_lost
  for _, l in ipairs(smf.last_export.losses) do
    if l.what == "1 key change" then keys_lost = l.level .. " " .. l.why end
  end
  eq(keys_lost, "warning a key signature is major or minor only", "the dorian key is said to be left out")
  smf.open(out)
  local list = paw.harmony.key_changes()
  eq({ #list, list[4].key, list[4].beat }, { 4, "F# minor", 5 }, "the round trip")
end)

test(":export writes the lyric of each note, and the file opens with it on the note", function()
  start()
  paw.add_part({ name = "Voice" }):add_clip({
    start = 0,
    length = 2,
    notes = { { pitch = 60, start = 0, length = 1, lyric = "la" }, { pitch = 62, start = 1, length = 1, lyric = "li" } },
  })
  local path = T.scratch .. "/lyrics.mid"
  T.keys(":export " .. path .. "<CR>")
  local f = assert(smf.read(path))
  eq(f.tracks[2].notes[1].lyric .. " " .. f.tracks[2].notes[2].lyric, "la li", "a lyric event at each note")
  smf.open(path)
  local notes = paw.parts()[1]:clips()[1]:notes()
  eq(notes[1].lyric .. " " .. notes[2].lyric, "la li", "and back on the notes")
end)

test(
  ":export writes the keyswitches of a part's attribute map before its notes, and notes=source leaves them out",
  function()
    start()
    local bass = paw.add_part({ name = "Bass" })
    bass:add_clip({
      start = 0,
      length = 4,
      notes = {
        { pitch = 40, start = 0, length = 1 },
        { pitch = 43, start = 2, length = 1, attr = paw.attr.m2("17.C") },
      },
      controls = { { type = "cc", number = 1, start = 1, value = 0.5 } },
    })
    bass.attr_map = {
      default = "10.0",
      chase = { 1 },
      arts = { ["10.0"] = { out = "ks=C#1" }, ["17.C"] = { out = "ks=F#1 cc65=0" } },
    }
    local function written(words)
      local path = T.scratch .. "/keyswitched" .. #words .. ".mid"
      T.keys(":export " .. path .. words .. "<CR>")
      local got = assert(smf.read(path)).tracks[2]
      local out = {}
      for _, n in ipairs(got.notes) do
        out[#out + 1] = n.tick .. ":" .. n.pitch
      end
      for _, c in ipairs(got.controls) do
        out[#out + 1] = c.tick .. ":cc" .. c.number .. "=" .. math.floor(c.value + 0.5)
      end
      return table.concat(out, " ")
    end
    eq(
      written(""),
      "0:25 0:40 1920:30 1920:43 960:cc1=64 1920:cc65=0 1920:cc1=64",
      "finger before the first note, slap, its controller and the chased wheel before the second"
    )
    eq(paw.ui.message.text:match("%d+ notes?"), "2 notes", "the keyswitches are not counted as notes")
    eq(written(" notes=source"), "0:40 1920:43 960:cc1=64", "the notes as they are kept")
  end
)

test(":export starts a note that a negative delay moves before the song at the start of the file", function()
  start()
  local bass = paw.add_part({ name = "Bass" })
  bass:add_clip({
    start = 0,
    length = 4,
    notes = { { pitch = 40, start = 0, length = 1 }, { pitch = 43, start = 2, length = 1 } },
  })
  bass.attr_map = { default = "10.0", arts = { ["10.0"] = { out = "ks=C#1", delay = -30 } } }
  local path = T.scratch .. "/early.mid"
  T.keys(":export " .. path .. "<CR>")
  local out = {}
  for _, n in ipairs(assert(smf.read(path)).tracks[2].notes) do
    out[#out + 1] = n.tick .. ":" .. n.pitch .. "+" .. n.length
  end
  eq(
    table.concat(out, " "),
    "0:25+2822 0:40+902 1862:43+960",
    "the first note and its keyswitch at 0, the second 30 ms early"
  )
end)

-- Opening ----------------------------------------------------------------------

test(
  ":open with a MIDI file makes a project of it: a part a channel, clips, controls, tempo map, nothing to undo",
  function()
    start()
    paw.add_part({ name = "Old" })
    api.undo_checkpoint()
    local path = file("demo.mid", format0())
    T.keys(":open! " .. path .. "<CR>")
    eq(names(), "Channel 1,Channel 10", "a format 0 file is split by channel")
    local p = api.project_get()
    eq(p.path, nil, "the project has no file: saving asks for one")
    eq(p.name, "demo", "it is named after the file")
    eq(p.modified, false, "nothing is changed yet")
    eq(paw.undo(), false, "and nothing is to be undone")
    local melody, drums = paw.parts()[1], paw.parts()[2]
    eq(#melody:devices(), 0, "a melody part has no instrument, as a new part has none")
    eq(drums:devices()[1].kind, "drums", "channel 10 plays the drum kit")
    local clip = melody:clips()[1]
    eq(clip.start, 0, "the clip starts at the bar of its first note")
    near(clip.length, 6, 1e-9, "and spans whole 3/4 bars")
    local notes = clip:notes()
    eq(#notes, 3, "the melody's notes")
    near(notes[3].start, 2, 1e-9, "G4 at beat 2")
    near(notes[3].length, 2, 1e-9, "for two beats")
    eq(notes[1].lyric, "la", "the lyric stays with its note")
    local controls = clip:controls()
    near(control(controls, "cc", 7).value, 100 / 127, 1e-9, "the volume controller as a clip control")
    near(control(controls, "bend").value, 0.5, 1e-9, "the pitch bend, -1 to 1")
    near(control(controls, "pressure").value, 64 / 127, 1e-9, "the channel pressure")
    eq(control(controls, "program").program, 5, "the program change")
    near(paw.tempo.at(0), 100, 0.01, "the first tempo")
    near(paw.tempo.at(3), 150, 0.01, "the tempo change")
    eq(table.concat({ paw.tempo.signature_at(0) }, "/"), "3/4", "the time signature")
    eq(paw.marks.list()[1].name, "Verse", "the marker")
    eq(
      paw.ui.message.text:find("4 notes on 2 parts", 1, true) ~= nil,
      true,
      "the status line says what came: " .. paw.ui.message.text
    )
    eq(paw.ui.message.text:find("1 sysex", 1, true) ~= nil, true, "and what was left out")
  end
)

test("a format 1 file opens with a part each, named, and the arrange view and piano roll show the notes", function()
  start()
  local path = file("song.mid", format1())
  T.keys(":e " .. path .. "<CR>")
  eq(names(), "Bass,Lead", "parts with notes, by their names; the conductor has none")
  local lead = paw.parts()[2]:clips()[1]
  eq(lead.start, 4, "the lead's clip starts at bar 2")
  near(lead:notes()[1].start, 0, 1e-9, "its note at the clip's start")
  near(paw.tempo.at(5), 120, 0.01, "the conductor's tempo change")
  local bass = paw.parts()[1]:clips()[1]
  near(control(bass:controls(), "cc", 1).value, 64 / 127, 1e-9, "the mod wheel")
  local arrange = T.screen(120, 30)
  eq(
    arrange:find("Bass", 1, true) ~= nil and arrange:find("Lead", 1, true) ~= nil,
    true,
    "the arrange view shows the parts:\n" .. arrange
  )
  paw.cursor.set_part(paw.parts()[1])
  paw.cursor.beat = 0
  paw.ui.views:get("pianoroll"):edit(bass)
  paw.ui.focus("pianoroll")
  local roll = T.screen(120, 30)
  eq(roll:find("E2", 1, true) ~= nil, true, "the piano roll shows the bass notes' key:\n" .. roll)
end)

test(":e names a buffer before a file, saving over a MIDI file is refused, and a bad file changes nothing", function()
  start()
  T.keys(":e roll<CR>")
  eq(paw.ui.focused, "pianoroll", "a buffer's name still shows the buffer")
  paw.ui.focus("arrange")
  T.keys(":w " .. T.scratch .. "/x.mid<CR>")
  eq(io.open(T.scratch .. "/x.mid") == nil, true, "nothing written")
  eq(paw.ui.message.text:find(":export", 1, true) ~= nil, true, "it points to :export")
  paw.add_part({ name = "Keep" })
  api.undo_checkpoint()
  T.keys(":open! " .. file("bad.mid", "not midi at all") .. "<CR>")
  eq(names(), "Keep", "the project is as it was")
  eq(paw.ui.message.text:find("not a MIDI file", 1, true) ~= nil, true, "and says why")
end)

-- Importing --------------------------------------------------------------------

test(":import brings a MIDI file's parts in at the cursor in one undo step, leaving the tempo map", function()
  start()
  paw.project.tempo = 128
  paw.add_part({ name = "Drums" })
  paw.add_part({ name = "Last" })
  api.undo_checkpoint()
  paw.cursor.set_part(paw.parts()[1])
  paw.cursor.beat = 8
  T.keys(":import " .. file("in.mid", format1()) .. "<CR>")
  eq(names(), "Drums,Bass,Lead,Last", "new parts below the cursor's")
  eq(paw.parts()[2]:clips()[1].start, 8, "the file's start at the cursor")
  eq(paw.parts()[3]:clips()[1].start, 12, "and its bars after it")
  near(paw.tempo.at(20), 128, 1e-9, "the tempo map is not the file's")
  eq(paw.undo(), true, "undo")
  eq(names(), "Drums,Last", "takes the whole import back in one step")
end)

test(":import tempo=yes takes the file's tempo map from the cursor on, and clip.import makes one clip", function()
  start()
  paw.project.tempo = 128
  paw.add_part({ name = "A" })
  paw.cursor.set_part(paw.parts()[1])
  paw.cursor.beat = 4
  api.undo_checkpoint()
  T.keys(":import " .. file("t.mid", format1()) .. " tempo=yes<CR>")
  near(paw.tempo.at(0), 128, 1e-9, "the project's before the cursor")
  near(paw.tempo.at(4), 90, 0.01, "the file's from it")
  near(paw.tempo.at(9), 120, 0.01, "and its change")
  paw.cursor.set_part(paw.parts()[1])
  paw.cursor.beat = 32
  local clip = paw.cmd("clip.import", { file("riff.mid", format1()) })
  eq(clip:part().name, "A", "on the cursor's part")
  eq(#clip:notes(), 3, "every note of the file in one clip")
  eq(clip.name, "riff", "named after the file")
end)

test("import completes and lists MIDI files beside sound files, and a dropped MIDI file is imported", function()
  start()
  local path = file("drop.mid", format1())
  local dir = path:match("^(.*)/")
  local found = false
  for _, c in ipairs(paw.commands.complete("import " .. dir .. "/dr")) do
    if c.text:find("drop.mid", 1, true) then found = true end
  end
  eq(found, true, "import offers the MIDI file")
  found = false
  for _, c in ipairs(paw.commands.complete("e " .. dir .. "/dr")) do
    if c.text:find("drop.mid", 1, true) then found = true end
  end
  eq(found, true, ":e offers it too")
  T.after(function() paw.files.cd(false) end)
  paw.files.cd(dir)
  T.keys(":import<CR>")
  eq(paw.ui.float ~= nil, true, "the list is open")
  eq(T.screen(120, 30):find("drop.mid", 1, true) ~= nil, true, "and shows the MIDI file")
  paw.keymap.feed("<Esc>")
  while paw.ui.float do
    paw.ui.close()
  end
  local out = paw.frontend.act.drop({ path }, nil, 0)
  eq(#out.clips, 2, "the dropped file's clips")
  eq(names(), "Bass,Lead", "on parts of their own")
end)

-- Writing ----------------------------------------------------------------------

test(":export writes the project as a format 1 MIDI file with its tempo map, and a clip alone", function()
  start()
  paw.project.tempo = 100
  paw.tempo.set_signature(1, 6, 8)
  paw.tempo.set(6, 140)
  local t = paw.add_part({ name = "Keys" })
  t:add_clip({
    start = 3,
    length = 6,
    notes = { { pitch = 60, start = 0, length = 1, velocity = 90 }, { pitch = 64, start = 2, length = 0.5 } },
    controls = { { start = 1, type = "cc", number = 64, value = 1 } },
  })
  local d = paw.add_part({ name = "Beat" })
  d:add_device("drums")
  d:add_clip({ start = 0, length = 3, notes = { { pitch = 36, start = 0, length = 0.25 } } })
  paw.marks.add(3, { name = "In" })
  paw.marks.add(6, { name = "Door", kind = "cue" })
  local path = T.scratch .. "/export.mid"
  T.keys(":export " .. path .. "<CR>")
  local f = assert(smf.read(path))
  eq(f.format, 1, "format 1")
  eq(#f.tracks, 3, "a conductor and a track for each part")
  eq(f.tracks[2].name, "Keys", "named")
  eq(f.tracks[2].notes[1].tick, 3 * f.ppq, "at the clip's place")
  eq(f.tracks[2].notes[2].length, f.ppq / 2, "lengths")
  eq(f.tracks[2].controls[1].value, 127, "the pedal")
  eq(f.tracks[3].notes[1].channel, 9, "the drum kit's part on channel 10")
  near(f.tempos[2].bpm, 140, 0.01, "the tempo change")
  eq(f.signatures[1].num .. "/" .. f.signatures[1].den, "6/8", "the metre")
  eq(f.markers[1].text .. " " .. tostring(f.markers[1].cue), "In nil", "a mark as a marker event, FF 06")
  eq(f.markers[2].text .. " " .. tostring(f.markers[2].cue), "Door true", "a cue mark as a cue point, FF 07")
  smf.open(path)
  eq(names(), "Keys,Beat", "opened again")
  local kinds = {}
  for _, m in ipairs(paw.marks.list()) do
    kinds[#kinds + 1] = m.name .. ":" .. tostring(m.kind)
  end
  eq(table.concat(kinds, " "), "In:nil Door:cue", "the cue point comes back as a cue mark")
  local again = paw.parts()[1]:clips()[1]:notes()
  near(paw.parts()[1]:clips()[1].start + again[2].start, 5, 1e-9, "the notes where they were")
  paw.cursor.set_part(paw.parts()[1])
  paw.cursor.beat = paw.parts()[1]:clips()[1].start
  T.keys(":export clip " .. T.scratch .. "/clip.mid<CR>")
  f = assert(smf.read(T.scratch .. "/clip.mid"))
  eq(#f.tracks, 2, "a clip alone")
end)

test(
  "the file has the key that paw gives at each beat, with regions that touch and a change inside a region",
  function()
    start()
    paw
      .add_part({ name = "Keys" })
      :add_clip({ start = 0, length = 12, notes = { { pitch = 60, start = 0, length = 1 } } })
    paw.harmony.set_key("D minor")
    paw.harmony.set_key("E minor", 6)
    paw.regions.add(0, 4, "Intro", { key = "G major" })
    paw.regions.add(4, 4, "Verse", { key = "F major" })
    local path = T.scratch .. "/touching-keys.mid"
    smf.export(path)
    local f = assert(smf.read(path))
    local keys = {}
    for _, k in ipairs(f.keys) do
      keys[#keys + 1] = k.tick / f.ppq .. ":" .. k.sharps .. ":" .. tostring(k.minor)
    end
    eq(table.concat(keys, " "), "0:1:false 4:-1:false 6:1:true", "G major, F major, then the change inside Verse")
    local signature =
      { ["G major"] = "1:false", ["F major"] = "-1:false", ["E minor"] = "1:true", ["D minor"] = "-1:true" }
    for beat = 0, 11.5, 0.5 do
      local in_file
      for _, k in ipairs(f.keys) do
        if k.tick <= beat * f.ppq then in_file = k.sharps .. ":" .. tostring(k.minor) end
      end
      local name = paw.harmony.key(beat).name
      eq(in_file, signature[name], "beat " .. beat .. ": the file and paw agree on " .. name)
    end
  end
)

test(
  ":export of a song puts each part on a channel of its own and drums on 10, with the keys and sections of the song",
  function()
    start()
    for _, name in ipairs({ "Strings", "Brass", "Drums" }) do
      local part = paw.add_part({ name = name })
      part:add_device("synth")
      part:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
    end
    T.sine_wav(T.scratch .. "/toll.wav", 1, 440)
    paw.add_part({ name = "Toll" }):add_clip({ start = 4, file = T.scratch .. "/toll.wav" })
    paw.harmony.set_key("D minor")
    paw.harmony.set_key("E minor", 8)
    paw.regions.add(4, 4, "Verse")
    paw.regions.add(12, 4, "Bridge", { key = "G major" })
    local path = T.scratch .. "/song-channels.mid"
    T.keys(":export " .. path .. "<CR>")
    local f = assert(smf.read(path))
    local channels = {}
    for i = 2, #f.tracks do
      channels[#channels + 1] = f.tracks[i].name .. ":" .. f.tracks[i].notes[1].channel
    end
    eq(table.concat(channels, " "), "Strings:0 Brass:1 Drums:9", "a channel for each part, drums on 10")
    local keys = {}
    for _, k in ipairs(f.keys) do
      keys[#keys + 1] = k.tick / f.ppq .. ":" .. k.sharps .. ":" .. tostring(k.minor)
    end
    eq(
      table.concat(keys, " "),
      "0:-1:true 8:1:true 12:1:false 16:1:true",
      "the key of the song from the start, its changes, the key of a region"
    )
    local markers = {}
    for _, m in ipairs(f.markers) do
      markers[#markers + 1] = m.tick / f.ppq .. ":" .. m.text
    end
    eq(table.concat(markers, " "), "4:Verse 12:Bridge", "the sections as markers")
    local lost = {}
    for _, l in ipairs(smf.last_export.losses) do
      lost[#lost + 1] = l.level .. " " .. l.what
    end
    table.sort(lost)
    eq(
      table.concat(lost, "; "),
      "info Brass: Synth; info Drums: Synth; info Strings: Synth; warning Toll: 1 audio clip",
      "what the file leaves out"
    )
    eq(
      paw.ui.message.text,
      "exported 3 notes to "
        .. path
        .. "; :copen lists what it leaves out: 1 warning, 3 notes (Toll: 1 audio clip: not written, a MIDI file holds notes only)",
      "the message counts what the file leaves out"
    )
    local list = paw.qf.current()
    eq(list.title, "what song-channels.mid leaves out", "the quickfix list")
    eq(
      { list.entries[1].level, list.entries[1].address },
      { "warning", paw.address.part(paw.part("Toll").id) },
      "the warning first, at the address of its part"
    )
  end
)

test(
  "a MIDI file has the notes of a subproject where each block plays them, at its own tempo, and the programs",
  function()
    start()
    paw.tempo.set(0, 120)
    T.keys(":nest.new Toll 1<CR>")
    local bell = paw.part(paw.scope.parts()[1])
    api.part_set(bell.id, { name = "Bell" })
    local clip = bell:add_clip({
      start = 0,
      length = 4,
      notes = { { pitch = 57, start = 1, length = 1 }, { pitch = 59, start = 3, length = 4 } },
    })
    api.clip_set_controls(clip.id, { { start = 0, type = "program", program = 14, value = 0 } })
    T.keys("zw")
    local block = paw.part("Toll"):clips()[1]
    api.clip_set(block.id, { start = 8, length = 3.5 })
    local function bell_of(from, to)
      local path = T.scratch .. "/toll.mid"
      smf.export(path, { from = from, to = to })
      local f = assert(smf.read(path))
      for _, t in ipairs(f.tracks) do
        if t.name == "Toll: Bell" then
          local notes = {}
          for _, n in ipairs(t.notes) do
            notes[#notes + 1] = { n.pitch, n.tick / f.ppq, n.length / f.ppq }
          end
          return notes, t.controls[1]
        end
      end
    end
    local notes, program = bell_of()
    eq(notes, { { 57, 9, 1 }, { 59, 11, 0.5 } }, "the notes at the block, cut at its end")
    eq({ program.type, program.program, program.tick / 960 }, { "program", 14, 8 }, "the program at the block")
    eq(#smf.last_export.losses, 0, "nothing of the block is left out")
    local trimmed = paw.part("Toll"):add_clip({ nest = block:get().nest, start = 20, length = 1.5, offset = 2 })
    notes, program = bell_of(20, 22)
    eq(notes, { { 59, 21, 0.5 } }, "a block that is trimmed at its start")
    eq({ program.program, program.tick / 960 }, { 14, 20 }, "the program in effect there, at the start of the block")
    trimmed:remove()
    eq(bell_of(10, 12), { { 59, 11, 0.5 } }, "a range takes what starts in it")
    paw.nest.set_time(block:get().nest, "own", 60)
    eq(bell_of()[1], { 57, 10, 2 }, "a beat at 60 bpm lasts two of the song at 120")
  end
)

test(
  ":export of MIDI takes the range, each=part and each=clip, writes .midi2 as kept, and refuses words of sound",
  function()
    start()
    local dir = T.scratch .. "/midi-grammar"
    paw.project.save(dir .. "/song")
    local keys_ = paw.add_part({ name = "Keys" })
    keys_:add_clip({ start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
    keys_:add_clip({
      start = 8,
      length = 4,
      notes = { { pitch = 62, start = 1, length = 1 }, { pitch = 64, start = 2, length = 1 } },
    })
    local bass = paw.add_part({ name = "Bass" })
    bass:add_clip({ start = 0, length = 8, notes = { { pitch = 36, start = 4, length = 2 } } })
    paw.flush()
    --- The tracks of a file and their notes: "Keys:3 Bass:1".
    local function held(path)
      local out = {}
      for _, part in ipairs(smf.parts(assert(smf.read(path)))) do
        out[#out + 1] = part.name .. ":" .. #part.notes
      end
      return table.concat(out, " ")
    end
    local renders = dir .. "/song/renders/"
    -- One file of type 1, one track of the file for each part of the range.
    T.keys(":export song.mid<CR>")
    eq(held(renders .. "song.mid"), "Keys:3 Bass:1", "the song, a part each, in renders/")
    eq(smf.read(renders .. "song.mid").format, 1, "type 1")
    T.keys(":t/Bass/export bass.mid<CR>")
    eq(held(renders .. "bass.mid"), "Bass:1", "a range of parts")
    T.keys(":3,4export later.mid<CR>")
    eq(held(renders .. "later.mid"), "Keys:2", "a range of time: the notes that start in bars 3 and 4")
    T.keys(":export parts.mid each=part<CR>")
    eq(held(renders .. "parts Keys.mid") .. " " .. held(renders .. "parts Bass.mid"), "Keys:3 Bass:1", "each=part")
    T.keys(":t/Keys/export riff.mid each=clip<CR>")
    eq(held(renders .. "riff Keys 01.mid") .. " " .. held(renders .. "riff Keys 02.mid"), "Keys:1 Keys:2", "each=clip")
    -- A clip file holds the clip as the project keeps it.
    paw.cursor.set_part(keys_)
    paw.cursor.set_beat(9)
    T.keys(":export clip riff.midi2<CR>")
    local kept = api.midi2_read(renders .. "riff.midi2")
    eq(
      #kept.notes .. " " .. kept.notes[1].start .. " " .. kept.length,
      "2 1 4",
      "the clip at the cursor, in its own beats"
    )
    -- A word of sound on a MIDI file is refused by name.
    T.expect_error("is MIDI")
    T.keys(":export song.mid tap=post<CR>")
    eq(paw.ui.message.text, "tap= is for sound; song.mid is MIDI", "tap=")
    T.expect_error("holds one clip")
    T.keys(":export song.midi2<CR>")
    eq(paw.ui.message.text:find("holds one clip", 1, true) ~= nil, true, "a clip file takes one clip")
    T.keys(":export " .. dir .. "/out.mid<CR>")
    local written = T.read_file(dir .. "/out.mid")
    T.write_file(dir .. "/out.mid", "old")
    T.keys(":export " .. dir .. "/out.mid<CR>")
    eq(paw.ui.float and paw.ui.float.name, "export.plan", "a file outside renders/ that is there: the plan first")
    eq(
      paw.export.lines(paw.ui.views:get("export.plan").plan)[2]:find("(replaces it)", 1, true) ~= nil,
      true,
      "it says so"
    )
    T.keys("n")
    eq(T.read_file(dir .. "/out.mid"), "old", "n keeps the file")
    T.keys(":export " .. dir .. "/out.mid<CR>y")
    eq(T.read_file(dir .. "/out.mid"), written, "y replaces it, as for a sound file")
  end
)
