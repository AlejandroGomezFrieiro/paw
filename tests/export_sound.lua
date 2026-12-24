-- `:export` of sound (paw/export.tl): the words turned into a plan of
-- files, their names, what a plan leaves out, the plan float, the queue,
-- the message at the end, and the <Space>e keys. Loaded by tests/suite.lua.
local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

local folders = 0

--- A saved song at 120 BPM, two bars long: Drums (a group of Kick and
--- Snare), Bass, and Keys, which is muted. Two regions, Verse (bar 1) and
--- Chorus (bar 2).
local function song()
  T.start()
  while paw.ui.float do
    paw.ui.close()
  end
  paw.ui.focus("arrange")
  folders = folders + 1
  local dir = T.scratch .. "/export" .. folders
  paw.project.tempo = 120
  local kick = T.tone("Kick", 8, "A4")
  local snare = T.tone("Snare", 8, "A4")
  local drums = paw.groups.make({ kick, snare }, "Drums")
  local bass = T.tone("Bass", 8, "A2")
  local keys_ = T.tone("Keys", 8, "C4")
  keys_.mute = true
  paw.regions.add(0, 4, "Verse")
  paw.regions.add(4, 4, "Chorus")
  paw.project.save(dir .. "/song")
  paw.flush()
  return { dir = dir .. "/song", drums = drums, kick = kick, snare = snare, bass = bass, keys = keys_ }
end

--- A plan in a line for each file: its name from the project's folder,
--- what it holds, when, where it listens and its channels.
local function shown(plan, s)
  local out = {}
  for i, r in ipairs(plan.renders) do
    out[i] = table.concat({
      (r.file:gsub("^" .. s.dir:gsub("%p", "%%%0") .. "/", "")),
      r.holds,
      r.when,
      tostring(r.from) .. "-" .. tostring(r.to),
      r.tap,
      r.channels,
    }, " | ")
  end
  return out
end

local function plan(words, range) return paw.export.plan(words, range and paw.ex.range(range)) end

test(
  "export plan: the range, in=, each= and the fields of a name give the files, their time, tap and channels",
  function()
    local s = song()
    paw.transport.loop_start, paw.transport.loop_end = 2, 6
    local rows = {
      {
        "",
        nil,
        { "renders/song.wav | the mix | song | nil-nil | master | stereo" },
        "no words: the mix of the song",
      },
      {
        "",
        "t/Bass/",
        { "renders/Bass.wav | Bass | song | nil-nil | master | stereo" },
        "an Ex range of parts",
      },
      {
        "bridge.wav",
        "2,2",
        { "renders/bridge.wav | the mix | bar 2 | 4-8 | master | stereo" },
        "an Ex range of time",
      },
      { "in=loop", nil, { "renders/song.wav | the mix | loop | 2-6 | master | stereo" }, "in=loop" },
      { "in=Chorus", nil, { "renders/song.wav | the mix | Chorus | 4-8 | master | stereo" }, "in=<region>" },
      {
        "each=group",
        nil,
        {
          "renders/song Drums.wav | Kick, Snare | song | nil-nil | master | stereo",
          "renders/song Bass.wav | Bass | song | nil-nil | master | stereo",
        },
        "each=group: the groups at the top, and the parts outside a group",
      },
      {
        "each=part",
        nil,
        {
          "renders/song Kick.wav | Kick | song | nil-nil | master | stereo",
          "renders/song Snare.wav | Snare | song | nil-nil | master | stereo",
          "renders/song Bass.wav | Bass | song | nil-nil | master | stereo",
        },
        "each=part",
      },
      {
        "each=region",
        "t/Bass/",
        {
          "renders/Bass 01 Verse.wav | Bass | Verse | 0-4 | master | stereo",
          "renders/Bass 02 Chorus.wav | Bass | Chorus | 4-8 | master | stereo",
        },
        "each=region",
      },
      {
        "each=clip",
        "t/Bass/",
        { "renders/Bass Bass 01.wav | Bass | midi | 0-8 | master | stereo" },
        "each=clip",
      },
      {
        "each=region,group",
        nil,
        {
          "renders/song 01 Verse - Drums.wav | Kick, Snare | Verse | 0-4 | master | stereo",
          "renders/song 01 Verse - Bass.wav | Bass | Verse | 0-4 | master | stereo",
          "renders/song 02 Chorus - Drums.wav | Kick, Snare | Chorus | 4-8 | master | stereo",
          "renders/song 02 Chorus - Bass.wav | Bass | Chorus | 4-8 | master | stereo",
        },
        "two each= joined: the region matrix",
      },
      {
        "parts format=flac channels=stereo tap=groups",
        nil,
        {
          "renders/parts/Kick.flac | Kick | song | nil-nil | groups | stereo",
          "renders/parts/Snare.flac | Snare | song | nil-nil | groups | stereo",
          "renders/parts/Bass.flac | Bass | song | nil-nil | groups | stereo",
        },
        "the words after a preset win",
      },
    }
    for _, row in ipairs(rows) do
      local words, range, want, what = row[1], row[2], row[3], row[4]
      local p = plan(words, range)
      local got = shown(p, s)
      eq(got, want, what)
    end
    local function files(words, range)
      local out = {}
      for i, r in ipairs(plan(words, range).renders) do
        out[i] = r.file:sub(#s.dir + 2)
      end
      return table.concat(out, ", ")
    end
    local names = {
      { '"{project} - {parts}.wav"', "t/Bass/", "renders/song - Bass.wav", "{project} and {parts}" },
      {
        '"{n} {group}.flac" each=group',
        nil,
        "renders/01 Drums.flac, renders/02 Bass.flac",
        "{n} and {group}, the ending gives the format",
      },
      { "{part}.wav each=part", "t/Drums/", "renders/Kick.wav, renders/Snare.wav", "{part}" },
      { '"{region}.wav" each=region', nil, "renders/Verse.wav, renders/Chorus.wav", "{region}" },
      { "all each=group", nil, "renders/all Drums.wav, renders/all Bass.wav", "each= adds its field to a name" },
      { "out/ each=part", "t/Drums/", "out/Kick.wav, out/Snare.wav", "and to a folder, which is beside the project" },
      { "mix.mp3", nil, "renders/mix.mp3", "a name with no folder goes into renders/" },
    }
    for _, row in ipairs(names) do
      eq(files(row[1], row[2]), row[3], row[4])
    end
    eq(files('"{date}.wav"'):match("^renders/%d%d%d%d%-%d%d%-%d%d%.wav$") ~= nil, true, "{date}")
    T.tone("Bass", 8, "A2")
    eq(
      files("each=part", "t/Bass/"),
      "renders/Bass+Bass Bass.wav, renders/Bass+Bass Bass 2.wav",
      "two files of one name get a number"
    )
    eq(
      files("stems format=flac"),
      "renders/stems/Drums.flac, renders/stems/Bass.flac, renders/stems/Bass 2.flac",
      "format= changes the ending of a preset"
    )
    T.fails(function() plan("song.flac format=mp3") end, "song.flac and format=mp3 say two formats", "two formats")
    T.fails(function() plan("{who}.wav") end, "{who}: not a field of a name", "a field that is not one")
    T.fails(function() plan("in=Verse", "2,2") end, "in= and a range of time say the same", "in= and a range")
    T.fails(function() plan("tap=pre") end, "tap=pre is the sound of parts", "the mix has no tap before its fader")
    T.fails(function() plan("each=bar") end, "each=bar: use group, part, region or clip", "each= of a wrong word")
    T.fails(function() plan("loud=yes") end, "loud=: not a word of :export", "a word that :export does not know")
  end
)

test(
  "export plan: a muted part is left out and named, a range of only muted parts says so, a compressor gives a note",
  function()
    local s = song()
    local p = plan("stems")
    eq(p.left_out, { "Keys, muted" }, "the muted part is named")
    eq(paw.export.lines(p)[4], "left out: Keys, muted", "in the plan")
    T.fails(function() plan("", "t/Keys/") end, "t/Keys/ holds only muted parts: nothing to export", "only muted parts")
    eq(plan("each=part").notes, {}, "no note without a compressor")
    s.drums:add_device("compressor")
    eq(
      plan("each=part").notes,
      { "Drums has Compressor: it hears each file alone, so each file is louder than its share of the mix" },
      "a compressor on a group that two files pass"
    )
    eq(plan("stems").notes, {}, "a group that one file holds whole needs no note")
    paw.part(0):add_device("limiter")
    eq(plan("stems").notes, {}, "the stems leave out the master")
    eq(plan("stems tap=master").notes, {
      "the master has Limiter: it hears each file alone, so each file is louder than its share of the mix;"
        .. " tap=groups takes each file before the master",
    }, "a limiter on the master that the stems pass")
  end
)

--- Wait for the export that the keys started to end, and give what it did.
local function exported(before)
  return T.until_(function()
    local last = paw.export.last()
    return last ~= before and not paw.export.running() and last
  end, "the export to end")
end

--- The length of a WAV file in seconds.
local function seconds(path)
  local data = T.read_file(path)
  local function u32(at)
    local a, b, c, d = data:byte(at, at + 3)
    return a + b * 256 + c * 65536 + d * 16777216
  end
  local bytes = u32(29)
  local at = data:find("data", 37, true)
  return u32(at + 4) / bytes
end

test(":export writes renders/<project>.wav, :2export a bar, :t/Drums/export the group through the master", function()
  local s = song()
  local before = paw.export.last()
  keys(":export<CR>")
  local done = exported(before)
  eq(done.results[1].path, s.dir .. "/renders/song.wav", ":export writes the mix into renders/")
  T.near(seconds(s.dir .. "/renders/song.wav"), 6, 0.01, "the song and a tail of 2 s")
  eq(done.message:match("^wrote renders/song.wav %(0:06, peak [-+]%d+%.%d dB%)$") ~= nil, true, done.message)
  eq(paw.ui.messages()[#paw.ui.messages()].text, done.message, ":messages keeps the message")

  keys(":2export bridge.wav tail=0<CR>")
  done = exported(done)
  T.near(seconds(s.dir .. "/renders/bridge.wav"), 2, 0.01, ":2export: bar 2 alone")

  paw.part(0).volume = -6
  paw.flush()
  keys(":t/Drums/export drums.wav bits=16<CR>")
  done = exported(done)
  local drums = done.results[1]
  T.near(T.frequency(drums, 0.5, 1.5), 440, 5, "the drums alone: no bass in it")
  local groups = T.render({ parts = { s.drums.id }, tap = "groups", bits = 16 })
  T.near(drums.peak / groups.peak, 0.5, 0.01, "through the master's fader")
end)

test(":export shows the plan before several files or a file it replaces outside renders/; :export! does not", function()
  local s = song()
  keys(":export stems channels=stereo<CR>")
  eq(paw.ui.float and paw.ui.float.name, "export.plan", "several files: the plan first")
  T.expect_screen("stems_plan", 90, 24, { styles = false, rows = { 9, 15 }, cols = { 7, 84 } })
  keys("n")
  eq(paw.ui.float, nil, "n goes back")
  eq(io.open(s.dir .. "/renders/stems/Bass.wav"), nil, "and writes nothing")
  keys(":export stems channels=stereo<CR><Esc>")
  eq(paw.ui.float, nil, "Esc goes back")
  local before = paw.export.last()
  keys(":export stems channels=stereo<CR>y")
  local done = exported(before)
  eq(#done.results, 2, "y writes the files")
  eq(
    done.message:match("^wrote 2 files to renders/stems %(0:06 each, peak [-+]%d+%.%d dB%)$") ~= nil,
    true,
    done.message
  )

  local outside = s.dir .. "/mix.wav"
  T.write_file(outside, "old")
  keys(":export " .. outside .. "<CR>")
  eq(paw.ui.float and paw.ui.float.name, "export.plan", "a file outside renders/ that is there: the plan first")
  keys("<CR>")
  done = exported(done)
  eq(T.read_file(outside) ~= "old", true, "Enter replaces it")
  T.write_file(outside, "old")
  keys(":export! " .. outside .. "<CR>")
  eq(paw.ui.float, nil, ":export! shows no plan")
  exported(done)
  eq(T.read_file(outside) ~= "old", true, "and replaces the file")
end)

test("the plan of an export to a folder with a long path still shows what each file holds", function()
  song()
  local long = T.scratch .. "/" .. string.rep("x", 100)
  keys(":export " .. long .. "/ each=part channels=stereo<CR>")
  eq(paw.ui.float and paw.ui.float.name, "export.plan", "several files: the plan first")
  T.expect_screen("long_path_plan", 124, 24, { styles = false, rows = { 9, 15 }, cols = { 3, 123 } })
  keys("n")
  eq(paw.ui.float, nil, "n goes back")
end)

test(
  "exports run in one queue with their progress on the status line; Esc asks before it stops it all, :export.cancel stops at once",
  function()
    local s = song()
    for _, cancel in ipairs({ "<Esc>y", ":export.cancel<CR>" }) do
      local before = paw.export.last()
      keys(":export! parts channels=stereo tail=600<CR>")
      eq(paw.export.running(), true, "the export runs")
      keys(":export mix.wav<CR>")
      eq(
        T.screen(140, 10):find("exporting 1/4 Kick.wav %d+%% · <Esc> asks to stop") ~= nil,
        true,
        "a second export waits in the same queue, and the status line says which file"
      )
      if cancel == "<Esc>y" then
        keys("<Esc>")
        eq(
          T.screen(140, 10)
            :find("0 of 4 files are written, and they stay. Stop the export? y stops it, n lets it go on", 1, true)
            ~= nil,
          true,
          "Esc asks before it stops the export"
        )
        keys("n")
        eq(paw.export.running(), true, "n keeps the export")
      end
      keys(cancel)
      local done = exported(before)
      eq(done.cancelled, true, cancel .. " cancels the queue")
      eq(io.open(s.dir .. "/renders/mix.wav"), nil, "the last file is not written")
      eq(done.message:match("^export cancelled; %d of 4 files written$") ~= nil, true, done.message)
    end
  end
)

--- Hold each render that starts until the test ends: its sound is not
--- ready. The function that it gives lets the render that is held go.
local function hold_renders()
  local started, released = 0, 0
  local count = paw.on("render.before", function() started = started + 1 end)
  paw.render.provide("test", {
    pending = function() return started > released and { { what = "Pad: 1 phrase", state = "working" } } or {} end,
  })
  T.after(function()
    paw.render.cancel()
    paw.render.provide("test", nil)
    paw.off(count)
  end)
  return function() released = started end
end

for _, case in ipairs({
  {
    what = "an export of one file",
    start = function() keys(":export! mix.wav<CR>") end,
    question = "Stop the export of renders/mix.wav? y stops it with no file written, n lets it go on",
    goes_on = "the export goes on",
    status = "exporting mix.wav getting ready 0/1 · <Esc> asks to stop",
  },
  {
    what = "a render that a script started",
    start = function(dir) paw.render(dir .. "/renders/mix.wav", { background = true }) end,
    question = "Stop the render of mix.wav? y stops it with no file written, n lets it go on",
    goes_on = "the render goes on",
    status = "rendering mix.wav getting ready 0/1 · <Esc> asks to stop",
  },
}) do
  test("<Esc> asks before it stops " .. case.what, function()
    local s = song()
    hold_renders()
    case.start(s.dir)
    eq(T.screen(140, 10):find(case.status, 1, true) ~= nil, true, "the status line says so")
    T.input("<Esc>")
    eq(T.screen(140, 10):find(case.question, 1, true) ~= nil, true, "it asks: " .. T.screen(140, 10))
    T.input("n")
    eq(T.said(case.goes_on), true, "n says so")
    T.input("<Esc>")
    local mark = T.message_mark()
    local typed_unseen = api.typed_unseen
    T.after(function() api.typed_unseen = typed_unseen end)
    api.typed_unseen = function() return true end
    T.input("j")
    api.typed_unseen = typed_unseen
    T.input({ { kind = "focus_gained" } })
    local closed = T.messages_since(mark)
    eq(
      closed[1] and closed[1].text,
      case.goes_on .. ": <Esc> asks to stop",
      "a key typed before the question showed closes it, and says so"
    )
    mark = T.message_mark()
    T.input("<A-:>lua typed_in_export = true<CR>", { one_turn = true })
    T.after(function() rawset(_G, "typed_in_export", nil) end)
    eq(rawget(_G, "typed_in_export"), true, "<Esc> and a command run the command")
    eq(paw.render.status() ~= nil, true, "and what runs goes on")
    eq(paw.ui.prompt(), nil, "with no question after it")
    local said = T.messages_since(mark)
    eq(said[1] and said[1].text, case.goes_on .. ": <Esc> asks to stop", "and <Esc> says so")
    T.input("<Esc>yy", { one_turn = true })
    eq(paw.render.status() ~= nil, true, "a y typed before the question showed stops nothing")
    T.input("<A-y>")
    eq(paw.render.status() ~= nil, true, "nor a y in one Alt key with Escape")
    T.input("y")
    eq(paw.render.status(), nil, "y stops it")
    eq(io.open(s.dir .. "/renders/mix.wav"), nil, "and no file is written")
  end)
end

--- Start a render in the background of each name, and give its files.
local function render_each(dir, names, opts)
  local files = {}
  for i, name in ipairs(names) do
    files[i] = dir .. "/renders/" .. name .. ".wav"
    paw.render(files[i], { background = true, internal = opts and opts.internal })
  end
  return files
end

test("y stops the renders that still run or wait, also when the first ended while <Esc> asked", function()
  local s = song()
  local release = hold_renders()
  local files = render_each(s.dir, { "one", "two", "three" })
  T.input("<Esc>")
  local asks = "3 renders run or wait, first one.wav. Stop them? y stops them, n lets them go on"
  eq(T.screen(140, 10):find(asks, 1, true) ~= nil, true, "it asks about them all: " .. T.screen(140, 10))
  release()
  T.advance_until(function() return (paw.render.status() or {}).path == files[2] end, "the first render to end", 60000)
  T.input("y")
  eq(paw.render.status(), nil, "none runs or waits")
  eq({ T.exists(files[1]), T.exists(files[2]), T.exists(files[3]) }, { true, false, false }, "the files written")
end)

test("<Esc> neither asks about a render that paw makes for itself nor stops it", function()
  local s = song()
  hold_renders()
  local own = render_each(s.dir, { "own" }, { internal = true })[1]
  T.input("<Esc>")
  eq(paw.ui.prompt(), nil, "no question")
  eq(paw.render.status().path, own, "it goes on")
  eq(T.screen(140, 10):find("asks to stop", 1, true), nil, "and the status line names no key")
  render_each(s.dir, { "mine" })
  T.input("<Esc>")
  eq(T.screen(140, 10):find("Stop the render of mine.wav?", 1, true) ~= nil, true, "it asks about the one that waits")
  T.input("y")
  local left = paw.render.status()
  eq({ left.path, left.queued }, { own, 0 }, "only that one is stopped")
  local before = paw.export.last()
  keys(":export! mix.wav<CR>")
  T.input("<Esc>")
  T.input("y")
  eq(exported(before).cancelled, true, "an export that waits after it stops too")
  left = paw.render.status()
  eq({ left.path, left.queued }, { own, 0 }, "alone")
end)

test(":export.cancel stops an export of one file at once", function()
  song()
  hold_renders()
  local before = paw.export.last()
  keys(":export! mix.wav<CR>")
  keys(":export.cancel<CR>")
  eq(exported(before).cancelled, true, "stopped with no question")
end)

test("<Esc> asks again after its question closes, and the answer after the export ended stops nothing", function()
  song()
  local function asks()
    return T.screen(140, 10):find("0 of 3 files are written, and they stay. Stop the export?", 1, true) ~= nil
  end
  local before = paw.export.last()
  keys(":export! parts channels=stereo tail=600<CR>")
  keys("<Esc>")
  keys("<Esc>")
  eq({ paw.export.running(), asks() }, { true, false }, "a second <Esc> closes the question, and the export goes on")
  keys("<Esc>")
  eq(asks(), true, "the next <Esc> asks again")
  eq(exported(before).cancelled == true, false, "the export ends while the question shows")
  keys("y")
  eq(paw.ui.messages()[#paw.ui.messages()].text, "the export ended already", "the answer stops nothing")
  before = paw.export.last()
  keys(":export! parts channels=stereo tail=600<CR>")
  keys("<Esc>")
  keys("y")
  eq(exported(before).cancelled, true, "<Esc> y stops the next export")
end)

test("an export of many files says which file it writes as each one starts", function()
  song()
  local before = paw.export.last()
  local seen = #paw.ui.messages()
  keys(":export! parts channels=stereo<CR>")
  exported(before)
  local said = {}
  for i, m in ipairs(paw.ui.messages()) do
    if i > seen and m.text:find("^exporting ") then said[#said + 1] = m.text end
  end
  eq(said, {
    "exporting 1 of 3: renders/parts/Kick.wav · <Esc> asks to stop",
    "exporting 2 of 3: renders/parts/Snare.wav · <Esc> asks to stop",
    "exporting 3 of 3: renders/parts/Bass.wav · <Esc> asks to stop",
  }, "one message for each file")
end)

test("an export names a part that plays clips and has no sound, in its message and the quickfix list", function()
  local s = song()
  s.bass:devices()[1].bypass = true
  paw.add_part({ name = "Rests" }):add_clip({ name = "rests", start = 0, length = 4, notes = {} })
  local before = paw.export.last()
  keys(":export! mix.wav channels=stereo<CR>")
  local done = exported(before)
  eq(
    done.message:match(
      "; :copen lists what it leaves out: 1 error %(Bass: plays 1 clip and has no sound in the file%)$"
    ) ~= nil,
    true,
    done.message
  )
  local list = paw.qf.current()
  eq(list.title, "what renders/mix.wav leaves out", "the quickfix list of what the file leaves out")
  local where = {}
  for i, e in ipairs(list.entries) do
    where[i] = e.address
  end
  eq(
    where,
    { paw.address.part(s.bass.id) },
    "it holds the part with its address, not the muted Keys or a clip of rests"
  )
end)

--- The song of `song()`, with a plugin that this machine lacks on Bass and
--- on the muted Keys, and a part Shaker whose clip plays a sound file that
--- is not there, in bar `bar` (2 by default). Saved again in a folder of
--- its own.
local function song_with_missing_things(bar)
  local s = song()
  s.bass:add_device("gain")
  s.keys:add_device("gain")
  local wav = T.sine_wav(T.scratch .. "/shaker" .. folders .. ".wav", 2, 440)
  local shaker = paw.add_part({ name = "Shaker" })
  shaker:add_clip({ file = wav, start = ((bar or 2) - 1) * 4, length = 4 })
  local path = T.json_copy(T.scratch .. "/missing" .. folders .. ".json")
  local text = T.read_file(path)
    :gsub('"kind": "gain"', '"kind": "clap:com.example.gone", "name": "Ghost Synth"')
    :gsub("shaker%d+%.wav", "shaker-gone.wav")
  T.write_file(path, text)
  api.project_recover(path)
  local dir = T.scratch .. "/missing" .. folders .. "/song"
  paw.project.save(dir)
  paw.flush()
  return { dir = dir, bass = paw.part("Bass"), shaker = paw.part("Shaker") }
end

test(
  "a plugin that is not installed and a sound file that is not there stop an export; missing=skip names each",
  function()
    local s = song_with_missing_things()
    local ghost = s.bass:devices()[2]
    eq({ s.bass.name, s.shaker.name, ghost:get().status }, { "Bass", "Shaker", "missing" }, "the song")
    local before = paw.export.last()
    keys(":export! stop.wav channels=stereo<CR>")
    local done = exported(before)
    eq(io.open(s.dir .. "/renders/stop.wav"), nil, "no file")
    eq(
      done.message,
      "stop.wav: render not started: Ghost Synth on Bass did not load (it is not installed), and 1 more:"
        .. " missing=skip renders without them; 0 files written",
      "the message names the first, not the plugin of the muted Keys"
    )
    local list = paw.qf.current()
    local where = {}
    for i, e in ipairs(list.entries) do
      where[i] = { e.address, e.text }
    end
    eq(where, {
      { paw.address.device(ghost.id), "Ghost Synth on Bass: it is not installed" },
      { paw.address.part(s.shaker.id), "shaker-gone.wav on Shaker: the file is not there" },
    }, "the quickfix list has each need at its address")

    keys(":export! skip.wav channels=stereo missing=skip<CR>")
    done = exported(done)
    eq(#done.results, 1, "missing=skip writes the file")
    eq(
      done.message:match(
        "; :copen lists what it leaves out: 2 errors %(Ghost Synth on Bass: it is not installed: the file plays without it%)$"
      ) ~= nil,
      true,
      done.message
    )
    list = paw.qf.current()
    eq({ list.title, #list.entries }, { "what renders/skip.wav leaves out", 2 }, "and lists each")
  end
)

test("an export waits only for the parts and the time of its file", function()
  local s = song_with_missing_things(2)
  local before = paw.export.last()
  keys(":t/Drums/export! drums.wav channels=stereo<CR>")
  local done = exported(before)
  eq(
    { #done.results, #done.failed },
    { 1, 0 },
    "Ghost Synth on Bass and the file of Shaker are not in it: " .. done.message
  )
  s.bass.mute = true
  keys(":1export! bar1.wav channels=stereo<CR>")
  done = exported(done)
  eq(
    { #done.results, #done.failed },
    { 1, 0 },
    "a muted Bass and the clip of Shaker in bar 2 are not in bar 1: " .. done.message
  )
end)

test(
  "a muted part that keys a side-chain is in the render: its plugin that is not installed stops the export",
  function()
    local s = song_with_missing_things()
    s.bass.mute = true
    s.shaker.mute = true
    paw.part("Kick"):add_device("compressor"):set_sidechain(paw.part("Keys"), { pre = true })
    paw.flush()
    local before = paw.export.last()
    keys(":export! key.wav channels=stereo<CR>")
    local done = exported(before)
    eq(
      done.message,
      "key.wav: render not started: Ghost Synth on Keys did not load (it is not installed):"
        .. " missing=skip renders without them; 0 files written",
      "the muted Keys keys the compressor on Kick"
    )
    keys(":export! key.wav channels=stereo missing=skip<CR>")
    done = exported(done)
    eq(
      done.message:match("; :copen lists what it leaves out: (.*)$"),
      "1 error (Ghost Synth on Keys: it is not installed: the file plays without it)",
      done.message
    )
  end
)

test("a frozen part whose file is stale is named in the plan and when the export ends", function()
  local s = song()
  local clip = s.bass:clips()[1]
  clip:set_notes({ { pitch = 45, start = 0, length = 1 } })
  paw.freeze.freeze(s.bass, { wait = true })
  local stale = "Bass is frozen and its file is stale: :freeze renders it again, :unfreeze plays the clips"
  eq(plan("stems").notes, {}, "a freeze that is up to date is not named")
  clip:set_notes({ { pitch = 45, start = 5, length = 2 } })
  paw.flush()
  local notes = plan("stems").notes
  eq(notes[#notes], stale, "the plan names the stale freeze")
  local before = paw.export.last()
  keys(":2export! bar2.wav channels=stereo<CR>")
  local done = exported(before)
  eq(done.message:match("; :copen lists what it leaves out: 1 error %((.*)%)$"), stale, done.message)
  eq(done.message:find("silent", 1, true), nil, "it does not say that Bass plays clips and is silent")
  eq(paw.qf.current().entries[1].address, paw.address.part(s.bass.id), "the quickfix list goes to the part")
end)

test("a part with no sound for bars where its clips play notes is named when the export ends", function()
  local s = song()
  local bars_1_to_4 = { { 0, -48 }, { 15.99, -48 }, { 16, 0 } }
  for _, part in ipairs({ s.bass, s.snare }) do
    part:add_clip({ start = 8, length = 16, notes = { { pitch = 45, start = 0, length = 16 } } })
  end
  for _ = 1, 2 do
    s.bass:add_device("gain"):automate("gain"):set_points(bars_1_to_4)
  end
  s.snare:automate("volume"):set_points({ { 0, -150 }, { 15.99, -150 }, { 16, 0 } })
  s.kick:add_device("gain", { gain = -40 })
  local flute = T.tone("Flute", 8, "A4")
  flute:clips()[1].start = 16
  flute:add_device("gain"):automate("gain"):set_points({ { 0, -48 }, { 16.2, -48 }, { 16.3, 0 } })
  flute:add_device("gain"):automate("gain"):set_points({ { 0, -48 }, { 16.2, -48 }, { 16.3, 0 } })
  paw.flush()
  local before = paw.export.last()
  keys(":export! quiet.wav channels=stereo<CR>")
  exported(before)
  local texts = {}
  for _, e in ipairs(paw.qf.current().entries) do
    texts[#texts + 1] = e.text
  end
  eq(
    texts,
    { "Bass: has no sound in bars 1-4, where its clips play notes" },
    "the devices of Bass silence it; the fader of Snare, the quiet Kick and the rest of Flute before a slow note are not named"
  )
end)

--- A part named `name` with an instrument that rings for `release`
--- seconds and rises for `attack` seconds, and a clip of `length` beats at beat `start` with `notes`.
local function played(name, start, length, notes, release, attack)
  local part = paw.add_part({ name = name })
  part:add_device("synth", { attack = attack or 0.002, release = release or 0.05 })
  part:add_clip({ start = start, length = length, notes = notes })
  return part
end

--- The texts of the quickfix list after `:export!` of bars 1 to 12, and the
--- messages of the mix check of the same bars about parts with no sound.
local function silences_said()
  local before = paw.export.last()
  keys(":1,12export! " .. T.scratch .. "/rests.wav channels=stereo<CR>")
  local done = exported(before)
  local exports, checks = {}, {}
  for _, e in ipairs(done.message:find(":copen", 1, true) and paw.qf.current().entries or {}) do
    exports[#exports + 1] = e.text
  end
  paw.ext.load("extensions/mixdiag")
  T.after(function() paw.ext.unload("mixdiag") end)
  paw.transport.loop_start, paw.transport.loop_end = 0, 48
  for _, finding in ipairs(require("mixdiag").analyze("loop", { wait = true, quiet = true })) do
    if finding.rule == "no_sound" or finding.rule == "quiet_stretch" then checks[#checks + 1] = finding.message end
  end
  return exports, checks
end

test("a rest, a release, a soft note, a clip of rests or a clip of another time is not a part with no sound", function()
  T.start()
  paw.project.tempo = 120
  played("One hit", 0, 48, { { pitch = 40, start = 16, length = 16 } }, 0.05, 8)
  played("Rests", 0, 48, {
    { pitch = 60, start = 16, length = 2 },
    { pitch = 60, start = 44, length = 4 },
  })
  played("Long release", 0, 48, { { pitch = 60, start = 0, length = 1 } }, 4)
  local soft = played("Soft", 0, 48, {
    { pitch = 60, start = 0, length = 4 },
    { pitch = 60, start = 30, length = 4, velocity = 1 },
  })
  soft:add_device("gain", { gain = -24 })
  played("Before", 0, 48, { { pitch = 60, start = 0, length = 4 } })
  played("Muted", 0, 48, { { pitch = 60, start = 0, length = 4 } }).mute = true
  paw.add_part({ name = "Audio" }):add_clip({ file = "tests/fixtures/shape.wav", start = 24 })
  local nest = api.nest_add({ name = "Toll", length = 8 })
  local bells = api.part_add({ name = "Bells", nest = nest })
  api.device_add(bells, "synth")
  api.clip_set_notes(api.clip_add(bells, { start = 0, length = 4 }), { { pitch = 60, start = 0, length = 4 } })
  api.clip_add(api.part_add({ name = "Row" }), { nest = nest, start = 64 })
  paw.flush()
  local exports, checks = silences_said()
  eq(exports, {}, "the export")
  eq(checks, {}, "the mix check")
end)

test("a part whose notes make no sound is named with the bars of those notes, as in the mix check", function()
  T.start()
  paw.project.tempo = 120
  local lead = played("Lead", 0, 64, {
    { pitch = 60, start = 0, length = 4 },
    { pitch = 60, start = 12, length = 4 },
    { pitch = 62, start = 16, length = 4 },
    { pitch = 60, start = 32, length = 2 },
    { pitch = 60, start = 40, length = 24 },
  })
  for _ = 1, 2 do
    lead:add_device("gain"):automate("gain"):set_points({ { 0, 0 }, { 8, 0 }, { 8.01, -48 } })
  end
  paw.flush()
  local exports, checks = silences_said()
  local said = "has no sound in bars 4-5, 9 and 11-12, where its clips play notes"
  eq(exports, { "Lead: " .. said }, "the export")
  eq(checks, { "Lead " .. said }, "the mix check: the render ends with bar 12")
end)

test("one half note with no sound between notes that sound is named with its bar", function()
  T.start()
  paw.project.tempo = 120
  local notes = {}
  for i = 0, 7 do
    notes[i + 1] = { pitch = 60 + i, start = i * 2, length = 2 }
  end
  local lead = played("Lead", 0, 16, notes)
  for _ = 1, 2 do
    lead:add_device("gain"):automate("gain"):set_points({ { 0, 0 }, { 5.99, 0 }, { 6, -48 }, { 7.99, -48 }, { 8, 0 } })
  end
  paw.flush()
  local exports, checks = silences_said()
  eq(exports, { "Lead: has no sound in bar 2, where its clips play notes" }, "the export")
  eq(checks, { "Lead has no sound in bar 2, where its clips play notes" }, "the mix check")
end)

--- The kind of a new Lua instrument that sounds without end, and tells that
--- A3 has no region and that each second B1 has none.
local function telling_kit()
  local dir = T.scratch .. "/telling"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(
    dir .. "/telling_kit.lua",
    [[
local dev = require("paw.dsp").device { category = "instrument" }
function dev.process(b)
  for i = 0, b.frames - 1 do b.left[i], b.right[i] = 0.25, 0.25 end
end
function dev.call(method, data)
  if method ~= "silent-notes" then return end
  local told, place, low = {}, 0, 0
  for key in data:gmatch('"key":(%d+)') do
    local silent, why
    if key == "57" then
      silent, why = "always", "has no region"
    elseif key == "35" then
      low = low + 1
      silent = low % 2 == 0 and "turn" or "sometimes"
      why = "has no region in 1 of the 2 turns of its round robin"
    end
    if silent then
      told[#told + 1] = ('{"note":%d,"silent":"%s","why":"%s"}'):format(place, silent, why)
    end
    place = place + 1
  end
  return "[" .. table.concat(told, ",") .. "]"
end
return dev
]]
  )
  paw.luadev.add_dir(dir)
  return "lua:telling_kit"
end

test("a note that the instrument says it does not sound is named under the sound of others, with the cause", function()
  local gap = "has no region in 1 of the 2 turns of its round robin"
  local rows = {
    { "a kit", {}, ": A3 has no region and B1 " .. gap },
    { "an effect after it", { "gain" }, ": A3 has no region and B1 " .. gap },
    { "a second instrument", { "synth" }, nil },
  }
  for _, row in ipairs(rows) do
    T.start()
    paw.project.tempo = 120
    local kit = paw.add_part({ name = "Kit" })
    kit:add_device(telling_kit())
    for _, kind in ipairs(row[2]) do
      kit:add_device(kind)
    end
    kit:add_clip({
      start = 0,
      length = 24,
      notes = {
        { pitch = 35, start = 0, length = 1 },
        { pitch = 57, start = 4, length = 1 },
        { pitch = 35, start = 16, length = 1 },
        { pitch = 60, start = 20, length = 1 },
      },
    })
    paw.flush()
    local said = "has no sound in bars 2 and 5, where its clips play notes"
    local exports, checks = silences_said()
    eq(exports, { row[3] and "Kit: " .. said .. row[3] }, row[1] .. ": the export")
    eq(checks, { row[3] and "Kit " .. said .. row[3] }, row[1] .. ": the mix check")
  end
end)

test("a frozen part whose notes make no sound is named as the live part is", function()
  T.start()
  paw.project.tempo = 120
  local silent = played("Silent", 0, 48, { { pitch = 60, start = 0, length = 16 } })
  silent:devices()[1].bypass = true
  local half = played("Half", 0, 48, { { pitch = 60, start = 0, length = 4 }, { pitch = 60, start = 16, length = 16 } })
  for _ = 1, 2 do
    half:add_device("gain"):automate("gain"):set_points({ { 0, 0 }, { 8, 0 }, { 8.01, -48 } })
  end
  paw.flush()
  local want = {
    "Silent: plays 1 clip and has no sound in the file",
    "Half: has no sound in bars 5-8, where its clips play notes",
  }
  eq((silences_said()), want, "live")
  for _, name in ipairs({ "Silent", "Half" }) do
    keys("/" .. name .. "<CR>:freeze<CR>")
  end
  T.until_(
    function() return paw.freeze.state(silent) == "frozen" and paw.freeze.state(half) == "frozen" end,
    "the freezes"
  )
  eq((silences_said()), want, "frozen")
end)

test("a keyswitch that the attribute map of a part holds or strikes is not a note with no sound", function()
  for _, map in ipairs({ "hold=D1", "ks=D1" }) do
    T.start()
    paw.project.tempo = 120
    local flute = played("Flute", 0, 48, {
      { pitch = 60, start = 0, length = 4 },
      { pitch = "D1", start = 20, length = 4 },
      { pitch = 60, start = 47, length = 1 },
    })
    flute.attr_map = { default = "11.0", arts = { ["11.0"] = map } }
    for _ = 1, 3 do
      flute
        :add_device("gain")
        :automate("gain")
        :set_points({ { 0, 0 }, { 5, 0 }, { 5.01, -60 }, { 46, -60 }, { 46.01, 0 } })
    end
    paw.flush()
    eq((silences_said()), {}, map)
  end
end)

test("a solo in a window narrowed to a group is the sound of the export, and the plan names it", function()
  local s = song()
  s.snare:devices()[1].bypass = true
  paw.flush()
  keys(":narrow Drums<CR>")
  T.after(function() paw.scope.widen(true) end)
  eq(shown(plan("mix.wav"), s), { "renders/mix.wav | Kick, Snare | song | nil-nil | master | stereo" }, "with no solo")
  keys("/Snare<CR>s")
  eq({ s.kick.solo, s.snare.solo }, { false, true }, "s solos the part at the cursor")
  eq(
    shown(plan("mix.wav"), s),
    { "renders/mix.wav | Snare | song | nil-nil | master | stereo" },
    "the soloed part alone"
  )
  local before = paw.export.last()
  keys(":export! solo.wav channels=stereo<CR>")
  local done = exported(before)
  eq(done.results[1].peak < 1e-4, true, "the Kick is not in the file: " .. done.results[1].peak)
  s.snare.solo, s.bass.solo = false, true
  local outside = plan("mix.wav")
  eq(
    shown(outside, s),
    { "renders/mix.wav | Kick, Snare | song | nil-nil | master | stereo" },
    "a solo outside the group"
  )
  eq(outside.left_out, { "Bass, soloed outside Drums" }, "is named as left out")
  s.drums.solo = true
  local both = plan("mix.wav")
  eq(both.left_out, { "Bass, soloed outside Drums" }, "also when the group itself is soloed")
end)

test("four short exports typed one after the other all end, also after an export of the song", function()
  song()
  local before = paw.export.last()
  keys(":export! full.wav channels=stereo<CR>")
  before = exported(before)
  local typed = {}
  for i = 1, 4 do
    typed[i] = string.format(":2,2export! short-%d.wav channels=stereo<CR>", i)
  end
  keys(table.concat(typed))
  local done = exported(before)
  eq({ #done.results, #done.failed, done.cancelled or false }, { 4, 0, false }, done.message)
  eq(paw.render.status(), nil, "no render is left")
end)

test("a file over full scale is said to clip with what helps, and a 32-bit float file is not", function()
  local s = song()
  s.bass:devices()[1]:set("gain", 24)
  s.bass.volume = 12
  paw.flush()
  for _, row in ipairs({
    { ":export! loud.wav", "clips: bits=32 keeps the peaks, or lower the master" },
    { ":export! loud.flac", "clips: normalize=-1 or a lower master stops it" },
    { ":export! float.wav bits=32", nil },
    { ":t/Bass/export! pre.wav tap=pre", "clips: bits=32 keeps the peaks, or normalize=-1 lowers them" },
    { ":t/Bass/export! pre.flac tap=pre", "clips: normalize=-1 stops it" },
    { ":t/Bass/export! post.wav tap=post", "clips: bits=32 keeps the peaks, or lower the fader" },
  }) do
    local before = paw.export.last()
    keys(row[1] .. " channels=stereo<CR>")
    local done = exported(before)
    eq(done.results[1].peak > 1, true, row[1] .. " is over full scale")
    eq(done.message:match("%((clips[^)]*)%)"), row[2], done.message)
  end
end)

test("the message of a render of some parts gives their count, and the first names", function()
  song()
  for _, name in ipairs({ "Sub Bass", "Bass DI", "Bass 4", "Bass 5" }) do
    T.tone(name, 8, "A2")
  end
  paw.flush()
  for _, row in ipairs({
    { "^Bass$", "with 1 part: Bass (" },
    { "Bass$", "with 2 parts: Bass and Sub Bass (" },
    { "Bass", "with 5 parts: Bass, Sub Bass, Bass DI, Bass 4 and 1 more (" },
  }) do
    local before = paw.export.last()
    keys(":t/" .. row[1] .. "/export! some.wav channels=stereo<CR>")
    local done = exported(before)
    eq(done.message:sub(1, #row[2] + 23), "wrote renders/some.wav " .. row[2], done.message)
  end
end)

test("each line of a queue of exports names its files", function()
  local s = song()
  s.bass.volume = 12
  s.bass:devices()[1]:set("gain", 24)
  s.kick:devices()[1]:set("gain", -48)
  s.kick.volume = -60
  paw.flush()
  local before = paw.export.last()
  keys(":export! a.wav channels=stereo<CR>:export! b.wav channels=stereo<CR>")
  local done = exported(before)
  eq(#done.results, 2, done.message)
  eq(done.message:match("%((a%.wav and b%.wav clip):"), "a.wav and b.wav clip", done.message)
  local texts = {}
  for _, e in ipairs(paw.qf.current().entries) do
    texts[#texts + 1] = e.text
  end
  eq(texts, { "a.wav and b.wav: Kick: plays 1 clip and has no sound in the file" }, "the silent part")
end)

test("the parts that a render names are those whose sound is in the file", function()
  local s = song()
  local verb = paw.add_part({ name = "Verb" })
  verb:add_device("reverb")
  s.bass:send(verb, -6)
  s.snare.mute = true
  local late = T.tone("Late", 4, "E4")
  late:clips()[1].start = 32
  late.output = s.drums
  paw.flush()
  for _, row in ipairs({
    { ":t/Drums/1export! a.wav", "with 1 part: Kick (" },
    { ":t/Drums/export! a.wav", "with 2 parts: Kick and Late (" },
    { ":t/Bass/export! a.wav", "with 2 parts: Bass and Verb (" },
  }) do
    local before = paw.export.last()
    keys(row[1] .. " channels=stereo<CR>")
    local done = exported(before)
    eq(done.message:match("with %d+ parts?: [^(]*%("), row[2], row[1] .. ": " .. done.message)
  end
  s.drums.mute = true
  paw.flush()
  local before = paw.export.last()
  keys(":t/^Kick$/export! a.wav channels=stereo<CR>")
  local done = exported(before)
  eq(done.message:find("with ", 1, true), nil, "the muted group holds Kick: " .. done.message)
end)

test("the plan of an export holds no muted member, and holds a return of the range", function()
  local s = song()
  local verb = paw.add_part({ name = "Verb" })
  s.bass:send(verb, -6)
  s.snare.mute = true
  paw.flush()
  eq(plan("", "t/Drums/").renders[1].holds, "Kick")
  eq(plan("", "t*").renders[1].holds, "Kick, Bass, Verb")
end)

test("a queue gives each advice for a clipped file with the files that it fits", function()
  local s = song()
  s.bass.volume = 12
  s.bass:devices()[1]:set("gain", 24)
  paw.flush()
  local before = paw.export.last()
  keys(
    ":t/Bass/export! c.wav channels=stereo<CR>:t/Bass/export! d.wav tap=pre channels=stereo<CR>"
      .. ":t/Bass/export! e.flac channels=stereo<CR>"
  )
  local done = exported(before)
  local said = {}
  for advice in done.message:gmatch("%([^()]*clips?:[^)]*%)") do
    said[#said + 1] = advice
  end
  eq(said, {
    "(c.wav clips: bits=32 keeps the peaks, or lower the master)",
    "(d.wav clips: bits=32 keeps the peaks, or normalize=-1 lowers them)",
    "(e.flac clips: normalize=-1 or a lower master stops it)",
  }, done.message)
end)

test("files of one name in a queue are named with their folders, and a file that failed by its name", function()
  local s = song()
  s.bass.volume = 12
  s.bass:devices()[1]:set("gain", 24)
  s.kick:devices()[1]:set("gain", -48)
  s.kick.volume = -60
  paw.flush()
  os.execute("mkdir -p '" .. s.dir .. "/one' '" .. s.dir .. "/two'")
  local before = paw.export.last()
  keys(":export! one/y.wav channels=stereo<CR>:export! two/y.wav channels=stereo<CR>")
  local done = exported(before)
  eq(done.message:match("%(([^()]*) clip:"), "one/y.wav and two/y.wav", done.message)
  local texts = {}
  for _, e in ipairs(paw.qf.current().entries) do
    texts[#texts + 1] = e.text
  end
  eq(texts, { "one/y.wav and two/y.wav: Kick: plays 1 clip and has no sound in the file" })
  paw.render.provide("test", {
    pending = function(span)
      for _, id in ipairs(span.parts or {}) do
        if id == s.snare.id then
          return { { part = id, what = "Snare: 1 phrase", state = "failed", why = "no singer" } }
        end
      end
      return {}
    end,
  })
  T.after(function() paw.render.provide("test", nil) end)
  before = paw.export.last()
  keys(":t/Drums/export! {part}.wav each=part channels=stereo<CR><CR>")
  done = exported(before)
  eq({ #done.results, #done.failed }, { 1, 1 }, done.message)
  eq(done.message:find("Snare.wav: ", 1, true) ~= nil, true, done.message)
end)

test("a part just under -60 dB is named as having no sound, a part just over is not", function()
  local s = song()
  local info = paw.render(T.scratch .. "/level.wav", { start = 0, ["end"] = 8 })
  local level
  for _, p in ipairs(info.parts) do
    if p.id == s.kick.id then level = p.peak end
  end
  for part, offset in pairs({ [s.kick] = -3, [s.snare] = 3 }) do
    part:add_clip({ start = 8, length = 8, notes = { { pitch = "A4", start = 0, length = 8 } } })
    local gain = -60 + offset - level
    part:add_device("gain", { gain = math.max(gain, -48) })
    part:add_device("gain", { gain = gain - math.max(gain, -48) })
  end
  paw.flush()
  local before = paw.export.last()
  keys(":export! level.wav channels=stereo<CR>")
  exported(before)
  local texts = {}
  for _, e in ipairs(paw.qf.current().entries) do
    texts[#texts + 1] = e.text
  end
  eq(texts, { "Kick: has no sound in bars 1-4, where its clips play notes" }, "Kick at -63 dB, Snare at -57 dB")
end)

test(
  "a provider whose work stalls for a minute is asked once to start it again, and the stop names its remedy",
  function()
    T.start()
    local asked = 0
    paw.render.provide("test", {
      pending = function() return { { what = "Pad: 1 phrase", state = "working" } } end,
      limit = function() return 120 end,
      remedy = ":test.restart starts it again",
      stalled = function()
        asked = asked + 1
        return "test: started it again", true
      end,
    })
    T.after(function() paw.render.provide("test", nil) end)
    local message
    local wait = paw.render.when_ready({ start = 0, ["end"] = 4 }, function(m) message = m end)
    T.after(function() wait:cancel() end)
    T.advance(60100)
    local said = paw.ui.messages()
    eq({ asked, said[#said].text }, { 1, "test: started it again" }, "a minute without progress")
    T.advance(70000)
    eq(message, nil, "a provider that started its work again has its whole limit again")
    T.advance(50100)
    eq(
      message,
      "render not started: Pad: 1 phrase is not ready (no progress for 120 s: :test.restart starts it again): missing=skip renders without it",
      "its limit after the start"
    )
    eq(asked, 1, "once in a wait")
  end
)

test("a render in the foreground measures a stall by the clock of the test", function()
  T.start()
  local asked = 0
  paw.render.provide("test", {
    pending = function() return { { what = "Pad: 1 phrase", state = "working" } } end,
    limit = function() return 120 end,
    stalled = function()
      asked = asked + 1
      return "test: started it again", true
    end,
  })
  T.after(function() paw.render.provide("test", nil) end)
  local ok, err = pcall(paw.render, T.scratch .. "/foreground.wav", { start = 0, ["end"] = 4 })
  eq({ ok, err, asked }, {
    false,
    "render not started: Pad: 1 phrase is not ready (no progress for 120 s): missing=skip renders without it",
    1,
  }, "the stop comes in the time of the test, not of the wall")
end)

--- A provider of sound that is ready after `looks` looks.
local function slow_provider(looks)
  local asked = 0
  paw.render.provide("test", {
    pending = function()
      asked = asked + 1
      if asked > looks then return {} end
      return { { what = "Pad: 1 phrase", state = "working" } }
    end,
  })
  T.after(function() paw.render.provide("test", nil) end)
end

test("a command that edits, renders in the foreground and edits again is one undo step", function()
  local s = song()
  slow_provider(5)
  local volume, pan = s.bass.volume, s.bass.pan
  paw.command("test.edit_render", function()
    s.bass.volume = volume - 6
    paw.render(T.scratch .. "/one-step.wav", { start = 0, ["end"] = 4 })
    s.bass.pan = 0.5
  end, { desc = "test" })
  T.after(function() paw.commands.specs:remove("test.edit_render") end)
  T.input(":test.edit_render<CR>")
  eq({ s.bass.volume, s.bass.pan }, { volume - 6, 0.5 }, "the command edits")
  T.input("u")
  eq({ s.bass.volume, s.bass.pan }, { volume, pan }, "one u takes back both edits")
end)

test("a command that says a line, then exports in the foreground, shows the line of the export", function()
  song()
  slow_provider(5)
  paw.command("test.say_export", function()
    paw.notify("the mix is checked")
    paw.export.run(paw.export.plan("said.wav tail=0 wait=true"))
  end, { desc = "test" })
  T.after(function() paw.commands.specs:remove("test.say_export") end)
  T.input(":test.say_export<CR>")
  local shown = api.message_shown().text
  eq(shown:match("^wrote renders/said%.wav %(") ~= nil, true, "the command row: " .. shown)
end)

test("a timer changes the project only after a render in the foreground has played it", function()
  local s = song()
  slow_provider(50)
  paw.defer(function() s.bass.mute = true end, 100)
  local info = paw.render(T.scratch .. "/held.wav", { start = 0, ["end"] = 4 })
  local heard
  for _, p in ipairs(info.parts) do
    if p.id == s.bass.id then heard = p.heard end
  end
  eq({ heard, s.bass.mute }, { true, false }, "the render plays Bass as it was when it was asked for")
  T.advance(10)
  eq(s.bass.mute, true, "the timer runs after the render")
end)

test("an export plays only when each provider of sound is ready", function()
  local s = song()
  local rows = {
    { asks = 3, ok = true, what = "the export waits three looks, then writes the file" },
    { fails = "the engine is missing", what = "the provider fails: no file, and the part in the quickfix list" },
    { fails = "the engine is missing", skip = true, what = "missing=skip writes the file without the part" },
  }
  for i, row in ipairs(rows) do
    local asked, ensured = 0, 0
    paw.render.provide("test", {
      ensure = function() ensured = ensured + 1 end,
      pending = function()
        asked = asked + 1
        if row.fails then return { { part = s.bass.id, what = "Bass", state = "failed", why = row.fails } } end
        if asked > row.asks then return {} end
        return { { part = s.bass.id, what = "Bass: 2 phrases", state = "working" } }
      end,
    })
    T.after(function() paw.render.provide("test", nil) end)
    local file = "voice" .. i .. ".wav"
    local before = paw.export.last()
    keys(":export! " .. file .. " channels=stereo" .. (row.skip and " missing=skip" or "") .. "<CR>")
    if row.ok then
      local status = paw.render.status()
      eq({ status.stage, status.needs.waiting[1].what }, { "preparing", "Bass: 2 phrases" }, "it gets ready")
    end
    T.advance_until(function()
      local last = paw.export.last()
      return last ~= before and not paw.export.running()
    end, "the export to end", 5000)
    local done = paw.export.last()
    eq(ensured, 1, row.what .. ": the provider starts its work once")
    if row.ok then
      eq(#done.results, 1, row.what)
    elseif row.skip then
      eq(#done.results, 1, row.what)
      eq(
        done.message:match(
          "; :copen lists what it leaves out: 1 error %(Bass: the engine is missing: the file plays without that sound%)$"
        ) ~= nil,
        true,
        row.what .. ": " .. done.message
      )
      eq(paw.qf.current().entries[1].address, paw.address.part(s.bass.id), row.what .. ": the part in the list")
    else
      eq(io.open(s.dir .. "/renders/" .. file), nil, row.what .. ": no file")
      eq(
        done.message,
        file
          .. ": render not started: Bass is not ready (the engine is missing): missing=skip renders without it; 0 files written",
        row.what
      )
      local list = paw.qf.current()
      eq(
        { list.title, list.entries[1].address },
        { "what renders/" .. file .. " needs", paw.address.part(s.bass.id) },
        row.what
      )
    end
    paw.render.provide("test", nil)
  end
end)

test("<Space>e exports the mix, stems, parts and regions, and again; in visual mode for the selection", function()
  local s = song()
  local before = paw.export.last()
  keys("<Space>em")
  local done = exported(before)
  eq(done.results[1].path, s.dir .. "/renders/song.wav", "<Space>em: the mix")
  keys("<Space>ee")
  done = exported(done)
  eq(done.results[1].path, s.dir .. "/renders/song.wav", "<Space>ee: the last export again")
  for _, k in ipairs({ { "es", "stems/Drums.wav" }, { "et", "parts/Kick.wav" }, { "er", "regions/01 Verse.wav" } }) do
    keys("<Space>" .. k[1])
    eq(paw.ui.float and paw.ui.float.name, "export.plan", "<Space>" .. k[1] .. " shows the plan")
    eq(T.screen(120, 20):find(k[2], 1, true) ~= nil, true, "<Space>" .. k[1] .. " plans " .. k[2])
    keys("<Esc>")
  end
  paw.cursor.set_part(s.bass)
  keys("V<Space>em")
  done = exported(done)
  eq(done.results[1].path, s.dir .. "/renders/Bass.wav", "visual <Space>em: the selected part")
end)

-- Presets ------------------------------------------------------------------------------

--- Open the list of presets on a screen of `width` by `height`: the float
--- is as tall as the rows that it needs at that width.
local function list_presets(width, height)
  local size = paw.api.ui_size
  paw.api.ui_size = function() return width, height end
  T.after(function() paw.api.ui_size = size end)
  keys(":export.preset<CR>")
end

--- The text of the file of a preset in the template store.
local function preset_file(value) return paw.api.json_encode({ data = value }) end

--- Give the project presets, as files of templates/export/ in its folder.
local function project_presets(presets)
  for name, value in pairs(presets) do
    paw.api.section_set("templates/export/" .. name .. ".json", preset_file(value))
  end
end

test("export presets: paw's have their words, by the plan of each", function()
  local s = song()
  local rows = {
    { "mix", { "renders/song.wav | the mix | song | nil-nil | master | stereo" }, {} },
    {
      "review",
      { "renders/song.mp3 | the mix | song | nil-nil | master | stereo" },
      { quality = "high", loudness = -14 },
    },
    {
      "stems",
      {
        "renders/stems/Drums.wav | Kick, Snare | song | nil-nil | groups | auto",
        "renders/stems/Bass.wav | Bass | song | nil-nil | groups | auto",
      },
      {},
    },
    {
      "parts",
      {
        "renders/parts/Kick.wav | Kick | song | nil-nil | post | auto",
        "renders/parts/Snare.wav | Snare | song | nil-nil | post | auto",
        "renders/parts/Bass.wav | Bass | song | nil-nil | post | auto",
      },
      {},
    },
    {
      "regions",
      {
        "renders/regions/01 Verse.wav | the mix | Verse | 0-4 | master | stereo",
        "renders/regions/02 Chorus.wav | the mix | Chorus | 4-8 | master | stereo",
      },
      {},
    },
  }
  for _, row in ipairs(rows) do
    local name, want, words = row[1], row[2], row[3]
    local p = plan(name)
    eq(shown(p, s), want, name)
    for key, value in pairs(words) do
      eq(p.renders[1].options[key], value, name .. " " .. key)
    end
  end
  local project = paw.export.find("project")
  eq({ project.source, project.preset.target, project.preset.words }, {
    "bundled",
    "{project}-export/",
    { format = "project" },
  }, "project: a project folder")
  T.fails(function() plan("project") end, "writes a project folder, which has no plan", "it has no plan of files")
  keys(":export project<CR>")
  eq(io.open(s.dir .. "/renders/song-export/project.toml") ~= nil, true, ":export project writes it in renders/")
end)

test(
  "export presets: the project's wins, then the user's, then paw's, and :export.preset lists each with its layer",
  function()
    local s = song()
    local user = paw.store.user_dir() .. "/export"
    paw.api.fs_mkdir(user)
    T.after(function()
      os.remove(user .. "/stems.json")
      os.remove(user .. "/club.json")
    end)
    T.write_file(user .. "/club.json", preset_file("stems bits=16"))
    local function files(words)
      local out = {}
      for i, r in ipairs(plan(words).renders) do
        out[i] = r.file:sub(#s.dir + 2)
      end
      return table.concat(out, ", ")
    end
    eq(files("stems"), "renders/stems/Drums.wav, renders/stems/Bass.wav", "paw's")
    T.write_file(user .. "/stems.json", preset_file({ target = "mine/{group}.wav", words = { each = "group" } }))
    eq(files("stems"), "renders/mine/Drums.wav, renders/mine/Bass.wav", "the user's comes before paw's")
    eq(paw.export.find("stems").source, "user", "and says where it comes from")
    project_presets({ stems = "stems format=flac" })
    eq(files("stems"), "renders/mine/Drums.flac, renders/mine/Bass.flac", "the project's comes first")
    eq(files("stems out/"), "out/Drums.flac, out/Bass.flac", "a target typed after it takes the place of the preset's")
    eq(paw.export.find("stems").source, "project", "and says where it comes from")
    list_presets(100, 24)
    T.expect_screen("preset_layers", 100, 24, { styles = false, rows = { 7, 17 }, cols = { 7, 94 } })
    keys("q")
    os.remove(user .. "/stems.json")
    eq(files("stems"), "renders/stems/Drums.flac, renders/stems/Bass.flac", "then paw's under it")
  end
)

test("export presets: a file that does not parse shows as broken with its file, and the other presets work", function()
  song()
  local user = paw.store.user_dir() .. "/export"
  paw.api.fs_mkdir(user)
  T.after(function()
    os.remove(user .. "/bad.json")
    os.remove(user .. "/nothing.json")
    os.remove(user .. "/broken.json")
  end)
  T.write_file(user .. "/bad.json", "{ not json")
  T.write_file(user .. "/nothing.json", "null")
  list_presets(80, 24)
  T.settle()
  T.expect_screen("preset_broken", 80, 24, { styles = false, rows = { 3, 21 }, cols = { 1, 80 } })
  keys("q")
  T.write_file(user .. "/broken.json", "{}")
  local broken = {
    { "bad", "bad.json is not JSON", "using it names the file and why" },
    { "nothing", "nothing.json is not a preset", "text that is null is not a preset" },
    { "broken", "templates/export/broken%.json is not a preset", "an object with no words names the file" },
  }
  for _, row in ipairs(broken) do
    T.fails(function() plan(row[1]) end, row[2], row[3])
  end
  eq(#plan("stems").renders, 2, "a good preset still works")
end)

test(":export.preset saves the words of the last export in the project, ! replaces, alone lists, u undoes", function()
  local s = song()
  local function saved()
    local text = paw.api.section_get("templates/export/mine.json")
    return text and paw.api.json_decode(text).data
  end
  keys(":export stems format=flac<CR><Esc>")
  keys(":export.preset mine<CR>")
  eq(saved(), "stems format=flac", ":export.preset saves the words")
  eq(
    paw.ui.messages()[#paw.ui.messages()].text,
    "saved the preset mine in the project: stems format=flac",
    "and says so"
  )
  T.expect_error("the project has a preset mine")
  keys(":export.preset mine<CR>")
  eq(saved(), "stems format=flac", "a preset of that name stays")
  keys(":export parts<CR><Esc>:export.preset! mine<CR>")
  eq(saved(), "parts", "! replaces it")
  list_presets(100, 24)
  T.expect_screen("preset_list", 100, 24, { styles = false, rows = { 7, 17 }, cols = { 7, 94 } })
  keys("q")
  keys("u")
  eq(saved(), "stems format=flac", "u takes the replace back")
  keys("u")
  eq(saved(), nil, "and the save")
  keys(":export.preset mine<CR>:w<CR>")
  local file = T.read_file(s.dir .. "/templates/export/mine.json")
  eq(paw.api.json_decode(file).data, "parts", "the project folder keeps it in templates/export/: " .. file)
  eq(T.read_file(s.dir .. "/project.toml"):find("export", 1, true), nil, "and project.toml does not")
end)

test("a preset that is a list of exports gives one plan, one confirm and one queue", function()
  local s = song()
  project_presets({ delivery = { "mix format=flac", "stems channels=stereo" } })
  eq(shown(plan("delivery tail=0"), s), {
    "renders/song.flac | the mix | song | nil-nil | master | stereo",
    "renders/stems/Drums.wav | Kick, Snare | song | nil-nil | groups | stereo",
    "renders/stems/Bass.wav | Bass | song | nil-nil | groups | stereo",
  }, "one plan of the files of each export")
  local before = paw.export.last()
  keys(":export delivery tail=0<CR>")
  eq(paw.ui.float and paw.ui.float.name, "export.plan", "one plan to confirm")
  eq(T.screen(120, 30):find("Export 3 files", 1, true) ~= nil, true, "of the three files")
  keys("y")
  local done = exported(before)
  eq(#done.results, 3, "one queue writes them all")
  eq(done.message:match("^wrote 3 files %(0:04 each, peak [-+]%d+%.%d dB%)$") ~= nil, true, done.message)
  T.fails(
    function() plan("delivery out/") end,
    "delivery is a list of exports: it takes words, not a target",
    "a target"
  )
end)

test("<Space>ep picks a preset, shows its plan, and exports it", function()
  local s = song()
  local before = paw.export.last()
  keys("<Space>ep")
  keys("stems")
  T.expect_screen("preset_picker", 80, 24, { styles = false, rows = { 3, 22 } })
  keys("<CR>")
  eq(paw.ui.float and paw.ui.float.name, "export.plan", "Enter shows the plan of its files")
  keys("y")
  local done = exported(before)
  eq(done.results[1].path, s.dir .. "/renders/stems/Drums.wav", "and y exports them")
end)

test("normalize= on stems gives each file the gain of the mix, so they still add up to the mix", function()
  local s = song()
  local before = paw.export.last()
  keys(":export stems channels=stereo bits=32 tail=0 normalize=-1 wait=true<CR>")
  T.expect_screen("stems_gain_plan", 90, 24, { styles = false, rows = { 9, 16 } })
  keys("y")
  local done = exported(before)
  local mix = T.render({ bits = 32, tail = 0, normalize = -1 })
  eq(#done.results, 2, "the two stems, and no file of the mix")
  eq(io.open(s.dir .. "/renders/.mix for the gain.wav"), nil, "paw removes the mix that it measured")
  for _, r in ipairs(done.results) do
    T.near(r.gain, mix.gain, 1e-4, r.path:match("[^/]+$") .. " has the gain of the mix")
  end
  local m, n = T.float_samples(mix.path)
  local x, k = T.float_samples(done.results[1].path)
  local y = T.float_samples(done.results[2].path)
  local worst = 0
  for i = 0, math.min(n, k) - 1 do
    worst = math.max(worst, math.abs(x[i] + y[i] - m[i]))
  end
  eq(worst < 1e-5, true, "the stems add up to the normalized mix: " .. worst)
  eq(plan("stems loudness=-14").renders[2].set ~= nil, true, "loudness= makes a set too")
  eq(plan("in=Verse normalize=-1").renders[1].set, nil, "one file keeps its own gain")
end)

--- `song()` with built-in devices that do not add up when a stem misses
--- a part: a compressor on the group Drums, a side-chain of Kick on Bass,
--- Arp that plays into Drums from outside it, and two returns, Verb and
--- Echo (with a limiter), fed by a part in the group, by the group itself,
--- and before the fader of Bass.
local function mixed_song()
  local s = song()
  s.drums:add_device("compressor", { threshold = -30, ratio = 8, attack = 1, release = 80 })
  s.bass:add_device("compressor", { threshold = -30, ratio = 8, attack = 2, release = 120 }):set_sidechain(s.kick)
  local arp = T.tone("Arp", 8, "E5")
  arp:add_device("saturation")
  arp.output = s.drums
  local verb = paw.add_part({ name = "Verb" })
  verb:add_device("reverb")
  local echo = paw.add_part({ name = "Echo" })
  echo:add_device("delay")
  echo:add_device("limiter")
  s.kick:send(verb, -6)
  s.drums:send(echo, -8)
  s.bass.sends = { { target = verb.id, level = -3, pre = true }, { target = echo.id, level = -10 } }
  s.bass.volume = -6
  paw.flush()
  return s
end

test(
  "the stems add up to the mix with each returns=, through a group, a side-chain and a part that plays into a group",
  function()
    local s = mixed_song()
    eq(shown(plan("stems returns=own"), s), {
      "renders/stems/Drums.wav | Kick, Snare, Arp | song | nil-nil | groups | auto",
      "renders/stems/Bass.wav | Bass | song | nil-nil | groups | auto",
      "renders/stems/Verb.wav | Verb (from Kick, Bass) | song | nil-nil | groups | auto",
      "renders/stems/Echo.wav | Echo (from Drums, Bass) | song | nil-nil | groups | auto",
    }, "a file for each return, after the groups, and Arp in the file of the group it plays into")
    local m, n = T.float_samples(T.render({ bits = 32, tail = 0 }).path)
    for _, row in ipairs({ { "returns=own", 4 }, { "returns=in", 2 } }) do
      local before = paw.export.last()
      keys(":export stems " .. row[1] .. " channels=stereo bits=32 tail=0 wait=true<CR>")
      keys("y")
      local done = exported(before)
      eq(#done.results, row[2], row[1] .. " writes its files")
      local sum = {}
      for _, r in ipairs(done.results) do
        local x, k = T.float_samples(r.path)
        eq(k, n, r.path:match("[^/]+$") .. " is as long as the mix")
        for i = 0, k - 1 do
          sum[i] = (sum[i] or 0) + x[i]
        end
      end
      local worst = 0
      for i = 0, n - 1 do
        worst = math.max(worst, math.abs(sum[i] - m[i]))
      end
      eq(worst < 1e-5, true, "the files of " .. row[1] .. " add up to the mix: " .. worst)
    end
    T.fails(function() plan("parts returns=own") end, "tap=post hears no returns", "a tap before the returns")
  end
)

test("each=group puts a part that plays into another part in the file of that part, or names it as left out", function()
  local s = song()
  local empty = paw.add_part({ name = "Empty" })
  local sub = T.tone("Sub", 8, "A1")
  local rows = {
    {
      "into a part with no clips",
      function() s.bass.output = empty end,
      { "Drums | Kick, Snare", "Empty | Bass", "Sub | Sub" },
      { "Keys, muted" },
    },
    {
      "into a part with clips",
      function() s.bass.output = sub end,
      { "Drums | Kick, Snare", "Sub | Sub, Bass" },
      { "Keys, muted" },
    },
    {
      "into a muted part",
      function()
        s.bass.output = sub
        sub.mute = true
      end,
      { "Drums | Kick, Snare" },
      { "Keys, muted", "Sub, muted", "Bass, plays into Sub" },
    },
    {
      "from a narrowed group into a part outside it",
      function()
        s.kick.output = s.bass
        paw.scope.narrow("Drums")
      end,
      { "Kick | Kick", "Snare | Snare" },
      {},
    },
  }
  for _, row in ipairs(rows) do
    row[2]()
    local p = plan("stems")
    local files = {}
    for i, r in ipairs(p.renders) do
      files[i] = r.file:match("([^/]+)%.wav$") .. " | " .. r.holds
    end
    eq(files, row[3], row[1] .. ": the files")
    eq(p.left_out, row[4], row[1] .. ": what is left out")
    paw.scope.widen(true)
    s.bass.output, s.kick.output, sub.mute = 0, 0, false
  end
end)

test("two renders of one range with built-in devices are the same to the bit", function()
  mixed_song()
  local a, n = T.float_samples(T.render({ bits = 32, tail = 0.5, start = 2, ["end"] = 6 }).path)
  local b, k = T.float_samples(T.render({ bits = 32, tail = 0.5, start = 2, ["end"] = 6 }).path)
  eq(k, n, "the same length")
  local differ = 0
  for i = 0, n - 1 do
    if a[i] ~= b[i] then differ = differ + 1 end
  end
  eq(differ, 0, "samples that differ")
end)

test("an export that waits for a freeze ends with its message when the freeze is done", function()
  local s = song()
  local before = paw.export.last()
  paw.freeze.freeze(s.keys)
  keys(":export! parts channels=stereo<CR>")
  local done = exported(before)
  eq(#done.results, 3, "each file is written")
  eq(done.message:match("^wrote 3 files to renders/parts ") ~= nil, true, done.message)
end)

test("the status line counts the files of an export only while one of them renders", function()
  song()
  local long = T.scratch .. "/long.wav"
  paw.render(long, { background = true, tail = 600 })
  T.after(function()
    paw.render.batch = nil
    paw.render.cancel()
  end)
  for _, row in ipairs({
    { T.scratch .. "/other.wav", "rendering long.wav", "a render of another file, such as a freeze" },
    { long, "exporting 2/3 long.wav", "a file of the export" },
  }) do
    paw.render.batch = { index = 2, total = 3, file = row[1] }
    local status = T.screen(140, 10)
    eq(status:find(row[2], 1, true) ~= nil, true, row[3] .. ": " .. status)
  end
end)

test("the plan of stems names the plugins, which can play differently in each render, and those that did", function()
  local built = os.getenv("PAW_TEST_STUB")
  if not (built and io.open(built)) then return "skipped: `cargo test -p paw-plugins` builds the test plugin" end
  local s = song()
  local dir = T.scratch .. "/stub-export"
  os.execute("mkdir -p '" .. dir .. "' && cp '" .. built .. "' '" .. dir .. "/stub.clap'")
  paw.plugins.add_dir(dir, "stubs")
  T.after(function() paw.plugins.remove_dir(dir) end)
  eq(plan("stems").notes, {}, "built-in devices play the same in each render")
  s.bass:add_device("clap:dev.paw.stub")
  T.settle()
  local notes = plan("stems").notes
  eq(#notes, 1, "one note")
  eq(notes[1]:match("^plugins in the files: .+ %(Bass%)%. A plugin can play at random") ~= nil, true, notes[1])
  keys(":narrow Drums<CR>")
  eq(plan("stems each=part").notes, {}, "the Bass is in no file of a window narrowed to Drums")
  s.kick:add_device("clap:dev.paw.stub")
  T.settle()
  local narrowed = plan("stems each=part").notes[1]
  eq(narrowed:match("^plugins in the files: .+ %(Kick%)%. A plugin") ~= nil, true, narrowed)
  s.kick:devices()[2]:remove()
  paw.scope.widen(true)
  local kernel = require("paw.events.kernel")
  paw.events.emit(
    kernel.render_done,
    { path = "mix.wav", seconds = 1, peak = 0.5, parts = {}, unrepeated = { s.bass.id } }
  )
  notes = plan("stems").notes
  eq(
    notes[1]:match("%. These sounded different in two renders of the same time: .+ %(Bass%)%. A plugin") ~= nil,
    true,
    "a part that sounded different in two renders names its plugin: " .. notes[1]
  )
  s.bass:devices()[2]:remove()
  s.bass:add_device("clap:dev.paw.stub")
  T.settle()
  notes = plan("stems").notes
  eq(notes[1]:find("sounded different", 1, true), nil, "a plugin put in its place did not play then: " .. notes[1])
end)

test(
  "a part that sounded different in two renders is named with the devices it had then, and not in another project",
  function()
    local kernel = require("paw.events.kernel")
    T.start()
    local bass = T.tone("Bass", 8, "A2")
    local device = bass:devices()[1]
    local kind = api.device_get(device.id).kind
    paw.events.emit(
      kernel.render_done,
      { path = "mix.wav", seconds = 1, peak = 0.5, parts = {}, unrepeated = { bass.id } }
    )
    eq(paw.render.sounded_different(bass.id, device.id, kind), true, "in the project of the render")
    device:remove()
    local new = bass:add_device(kind)
    eq(paw.render.sounded_different(bass.id, new.id, kind), false, "a device put in its place did not play then")
    api.project_new()
    T.settle()
    eq(paw.render.sounded_different(bass.id, device.id, kind), false, "in another project")
  end
)

test("<Space>tf freezes the part at the cursor and <Space>tF unfreezes it, one undo step each", function()
  local s = song()
  paw.cursor.set_part(s.bass)
  keys("<Space>tf")
  T.until_(function() return paw.freeze.frozen(s.bass.id) end, "<Space>tf to freeze")
  keys("<Space>tF")
  eq(paw.freeze.frozen(s.bass.id), nil, "<Space>tF unfreezes")
  keys("u")
  eq(paw.freeze.frozen(s.bass.id) ~= nil, true, "u gives the freeze back")
end)

test("a warning of what a render leaves out names its file", function()
  T.start()
  paw.render.provide("test", {
    pending = function() return { { what = "Pad: 1 phrase", state = "failed", why = "no singer" } } end,
  })
  T.after(function() paw.render.provide("test", nil) end)
  paw.render(T.scratch .. "/skipped.wav", { start = 0, ["end"] = 4, missing = "skip" })
  local said = paw.ui.messages()
  eq(said[#said].text, "skipped.wav: Pad: 1 phrase is not ready (no singer): the render plays without that sound")
end)
