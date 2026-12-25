-- Tests of not losing work: saving, opening a damaged project, recording
-- takes that end badly, devices that fail, the engine's counters.
local T = ...
local test, eq, fresh, render = T.test, T.eq, T.fresh, T.render
local paw = require("paw")
local api = paw.api

test("a JSON copy of a project saved before the safety work still opens", function()
  fresh()
  api.project_recover("tests/fixtures/demo-song.json")
  local names = {}
  for _, t in ipairs(paw.parts()) do
    names[#names + 1] = t.name
  end
  eq(table.concat(names, ","), "Drums,Bass,Keys,Lead,Reverb", "its parts")
  eq(paw.project.tempo, 112, "its tempo")
  eq(#paw.parts()[1]:clips(), 8, "its clips")
end)

test("a project folder that will not parse offers its newest safety copy, then its .bak", function()
  fresh()
  local autosave = paw.autosave
  local dir = T.scratch .. "/recovery-damaged"
  local old_dir = autosave.dir
  autosave.dir = dir
  local folder = T.scratch .. "/damaged"
  local path = folder .. "/project.toml"
  paw.add_part({ name = "Saved once" })
  paw.project.save(folder)
  paw.add_part({ name = "Saved twice" })
  api.undo_checkpoint()
  paw.project.save(folder)
  -- A safety copy of later work, from a session that ended badly.
  paw.add_part({ name = "Never saved" })
  api.project_backup(dir .. "/damaged-copy.json", { path = path, name = "damaged", time = os.time(), pid = 999999999 })
  -- project.toml is cut short, as a full disk or a bad copy would leave it.
  T.write_file(path, T.read_file(path):sub(1, 12))

  paw.project.new()
  local ok, err = pcall(paw.project.load, folder)
  eq(ok, false, "the damaged file does not open")
  eq(
    tostring(err):find(":recover", 1, true) ~= nil,
    true,
    "the error says what can be opened instead: " .. tostring(err)
  )
  local choices = autosave.choices()
  eq(#choices >= 2, true, "two stand-ins are offered")
  eq(
    choices[1].name .. "|" .. choices[2].name,
    "safety copy|backup (before the last save)",
    "the safety copy first, then the backup"
  )

  paw.commands.exec("recover 2")
  local names = {}
  for _, t in ipairs(paw.parts()) do
    names[#names + 1] = t.name
  end
  eq(table.concat(names, ","), "Saved once", "the backup is the file before the last save")
  eq(paw.project.path, path, "and opens as the damaged project's file")
  eq(paw.project.modified, true, "unsaved until saved over it")

  pcall(paw.project.load, folder)
  paw.commands.exec("recover! 1")
  eq(#paw.parts(), 3, "the safety copy has the later work")
  paw.project.save()
  eq(pcall(paw.project.load, folder), true, "and once saved, the project opens again")
  autosave.dir = old_dir
end)

local DEAD, LIVE = 999999999, 999999998
local real_alive = paw.autosave.alive

--- A folder of safety copies for the test, a fake of the sessions that
--- run (only LIVE), and a project saved with one part and changed with a
--- second. The project's name has quotes. Gives the folder and its file.
local function changed_project(name)
  fresh()
  local autosave = paw.autosave
  local old_dir, old_alive = autosave.dir, autosave.alive
  autosave.dir = T.scratch .. "/recovery-" .. name
  autosave.alive = function(pid) return pid == LIVE end
  T.after(function()
    autosave.dir, autosave.alive = old_dir, old_alive
  end)
  local dir = T.scratch .. "/" .. name .. ' "quoted"'
  os.execute("mkdir -p '" .. dir .. "'")
  paw.add_part({ name = "Saved" })
  paw.project.save(dir .. "/song")
  paw.add_part({ name = "Unsaved" })
  api.undo_checkpoint()
  return autosave.dir, dir .. "/song/project.toml"
end

--- A copy of the project as it is now, as the session `pid` left it.
local function left(dir, file, path, pid, time, session)
  local copy = dir .. "/" .. file
  api.project_backup(copy, { path = path, name = 'a "quoted" song', time = time or 100, pid = pid, session = session })
  return copy
end

local function exists(file)
  local handle = io.open(file)
  if handle then handle:close() end
  return handle ~= nil
end

local function part_names()
  local names = {}
  for _, t in ipairs(paw.parts()) do
    names[#names + 1] = t.name
  end
  return table.concat(names, ",")
end

test("no undo step of a recovered project counts as saved before a save", function()
  local function modified() return paw.project.modified end
  local rows = {
    { what = "a copy with a take", take = true },
    { what = "a copy of a project with an undo file", undofile = true },
    { what = "the file before the last save", bak = true },
  }
  T.after(function() paw.opt.undofile = nil end)
  for i, row in ipairs(rows) do
    paw.opt.undofile = row.undofile == true
    local dir, path = changed_project("never-saved-" .. i)
    if row.undofile then
      T.keys("u:w<CR>")
      api.undo_file_wait()
      T.keys("<C-r>")
    end
    if row.bak then T.keys(":w<CR>") end
    if row.take then
      local keys = paw.parts()[2]
      keys.midi_input, keys.armed = { port = "Keys A" }, true
      api.undo_checkpoint()
      T.keys("R")
      T.until_beat(1)
      paw.midi.inject({ type = "note_on", port = "Keys A", channel = 1, pitch = 60, velocity = 90 })
      T.until_beat(2)
    end
    left(dir, "song-copy.json", path, DEAD)
    T.stop()
    paw.project.new()
    if row.bak then
      paw.autosave.recover(path .. ".bak", { as_path = path })
    else
      T.keys(":recover 1<CR>")
    end
    paw.flush()
    local parts = row.bak and "Saved" or "Saved,Unsaved"
    eq({ part_names(), modified() }, { parts, true }, row.what .. ": the copy opens")
    if row.take then eq(#paw.parts()[2]:clips(), 1, "its take") end
    for _, keys in ipairs({ "u", ":q<CR>", ":new<CR>", "<C-r>", ":q<CR>", ":new<CR>" }) do
      T.keys(keys)
      eq({ part_names(), modified() }, { parts, true }, row.what .. ", after " .. keys)
    end
    T.keys(":w<CR>")
    eq(modified(), false, row.what .. ", after :w")
  end
end)

test("the copy that a project was recovered from stays until the project is saved", function()
  local rows = {
    { what = "a save that fails", keys = ":w %s/not-a-folder/song<CR>", error = "not%-a%-folder", kept = true },
    { what = ":q, which refuses", keys = ":q<CR>", kept = true },
    { what = ":e of another project, which refuses", keys = ":e %s/other<CR>", kept = true },
    { what = ":saveas, canceled at its prompt", keys = ":saveas<CR><Esc>", kept = true },
    { what = "a save", keys = ":w<CR>", kept = false },
  }
  for i, row in ipairs(rows) do
    local dir, path = changed_project("stays-" .. i)
    T.write_file(T.scratch .. "/not-a-folder", "a file")
    local copy = left(dir, "song-copy.json", path, DEAD)
    paw.project.new()
    T.keys(":recover 1<CR>")
    eq(part_names(), "Saved,Unsaved", row.what .. ": the copy opens")
    eq(paw.autosave.source(), copy, row.what .. ": and is the source of the project")
    local mine = paw.autosave.copy()
    paw.autosave.wait()
    if row.error then T.expect_error(row.error) end
    T.keys(row.keys:format(T.scratch))
    paw.flush()
    eq(exists(copy), row.kept, row.what .. ": the copy it came from")
    eq(exists(mine), row.kept, row.what .. ": the copy of this session")
  end
end)

test("a save removes only the copies of this session and the copy that the project came from", function()
  local dir, path = changed_project("only-right")
  local older = left(dir, "song-older.json", path, DEAD, 50)
  local newer = left(dir, "song-newer.json", path, DEAD, 100)
  local newer_before = left(dir, "song-newer.1.json", path, DEAD, 90)
  local running = left(dir, "song-running.json", path, LIVE, 200)
  local unnamed = left(dir, "song-12345678.json", path, DEAD, 10)
  local mine = paw.autosave.copy()
  paw.autosave.wait()
  T.keys(":w<CR>")
  paw.flush()
  eq(exists(mine), false, "this session's copy goes")
  eq(exists(older) and exists(newer) and exists(running) and exists(unnamed), true, "the others stay")
  paw.project.new()
  T.keys(":recover 1<CR>")
  eq(paw.autosave.source(), newer, ":recover 1 is the newest copy that a session which ended left")
  T.keys(":w<CR>")
  paw.flush()
  eq(exists(newer) or exists(newer_before), false, "saving it removes the copies of the session that it came from")
  eq(exists(older) and exists(running) and exists(unnamed), true, "and no other copy")
end)

test("the start offers the copies that sessions left, with the project, the time and a key without plugins", function()
  local dir, path = changed_project("offer")
  local copy = left(dir, "song-offer.json", path, DEAD, 4102448400)
  left(dir, "untitled-1.json", nil, DEAD, 60)
  local broken = dir .. "/broken.json"
  T.write_file(broken, '{"recovery":{"time":"noon"}}')
  paw.project.new()
  eq(paw.autosave.ask(false), 2, "two copies are offered")
  local said = {}
  for _, m in ipairs(paw.ui.messages()) do
    said[#said + 1] = m.text
  end
  eq(
    table.concat(said, "\n", #said - 1),
    "1 safety copy cannot be read: "
      .. dir
      .. "\n"
      .. 'a "quoted" song, 2100-01-01 01:00, was left unsaved by a session that ended badly (and 1 more): `:recover` opens it',
    "the message names the newest, after the copies that cannot be read"
  )
  eq(paw.ui.float, nil, "with no person at a terminal, no picker takes the keys")
  eq(exists(broken), true, "a copy that cannot be read stays")
  os.remove(broken)
  eq(paw.autosave.ask(true), 2, "the start in a terminal offers them")
  eq(paw.ui.float and paw.ui.float.title, "Recover", "in a picker")
  local screen = T.screen()
  eq(screen:find('a "quoted" song  song  (', 1, true) ~= nil, true, "with the name, the project folder and where it is")
  eq(screen:find("(never saved)", 1, true) ~= nil, true, "and the copy of a project never saved")
  eq(select(2, screen:gsub('a "quoted" song  song', "")), 1, "each copy once")
  eq(
    screen:find("<C-o> open with the plugins offline", 1, true) ~= nil,
    true,
    "and a key opens it with plugins offline"
  )
  T.keys("<Esc>")
  eq(paw.ui.float, nil, "Esc closes it")
  eq(part_names() .. tostring(exists(copy)), "true", "and opens nothing and keeps the copies")
  paw.autosave.ask(true)
  T.keys("<C-o>")
  eq(part_names(), "Saved,Unsaved", "Ctrl-o opens the copy")
  eq(paw.autosave.source(), copy, "and keeps it")
end)

test(
  "the start does not offer a copy older than the last save of its project, and :recover lists it as older",
  function()
    local dir, path = changed_project("stale")
    left(dir, "song-stale.json", path, DEAD, 100)
    paw.project.new()
    eq(paw.autosave.ask(true), 0, "the start offers nothing")
    eq(paw.ui.float, nil, "and opens no picker")
    eq(paw.autosave.left_behind()[1].stale, true, "the copy is older than the save")
    T.keys(":recover<CR>")
    eq(paw.ui.float ~= nil, true, ":recover still lists it")
    T.keys("<Esc>")
    eq(paw.ui.float, nil, "Esc closes the picker")
  end
)

test("a copy is told by its session, as process ids repeat after a reboot", function()
  local env = api.env()
  eq(real_alive(env.pid, env.started), true, "this process runs")
  eq(real_alive(env.pid, env.started + 1), false, "a process with this id that started at another time is another one")
  local dir, path = changed_project("token")
  local before = left(dir, "song-before-reboot.json", path, env.pid, 100, env.pid .. "-0")
  local in_the_way = paw.autosave.file()
  left(dir, in_the_way:match("[^/]+$"), path, env.pid, 50, env.pid .. "-1")
  local text = T.read_file(in_the_way)
  local offered = {}
  for _, choice in ipairs(paw.autosave.left_behind()) do
    offered[#offered + 1] = choice.file
  end
  eq(
    table.concat(offered, ","),
    before .. "," .. in_the_way,
    "the copies of a session with this id before a reboot are offered"
  )
  eq(paw.autosave.copy(), nil, "a copy that is not this session's is never written over")
  eq(
    paw.ui.messages()[#paw.ui.messages()].text,
    "a safety copy of another session is in the way, so none is written: " .. in_the_way,
    "paw says so"
  )
  eq(T.read_file(in_the_way), text, "and stays as it was")
end)

--- The texts of the messages since `from` (an index of `paw.ui.messages()`).
local function messages_since(from)
  local texts = {}
  for i, m in ipairs(paw.ui.messages()) do
    if i > from then texts[#texts + 1] = m.text end
  end
  return texts
end

--- A session with one safety copy, whose next copies fail as on a full
--- disk: a folder is where the copy is written first.
local function failing_copies(name)
  changed_project(name)
  paw.flush()
  paw.add_part({ name = "Copied" })
  api.undo_checkpoint()
  paw.opt.autosave = 1
  local file = paw.autosave.file()
  T.advance_until(function() return exists(file) end, "the first copy", 5000)
  os.execute("mkdir -p '" .. file .. ".tmp'")
  return file, T.read_file(file)
end

test("a safety copy that cannot be written is told once", function()
  local file, first = failing_copies("full")
  local from = #paw.ui.messages()
  for _, name in ipairs({ "Lost", "Lost again" }) do
    paw.add_part({ name = name })
    api.undo_checkpoint()
    T.advance(1000)
  end
  local said = table.concat(messages_since(from), "\n")
  eq(
    select(2, said:gsub("the safety copy was not written, and the copy before it is kept: writing ", "")),
    1,
    "paw says it once: " .. said
  )
  eq(T.read_file(file), first, "the copy before stays as it was")
end)

test("a safety copy that failed is written once the disk takes it, with no new edit", function()
  local file, first = failing_copies("full-again")
  paw.add_part({ name = "Lost" })
  api.undo_checkpoint()
  T.advance_until(function() return paw.api.project_backup_failing() end, "a failed copy", 5000)
  os.remove(file .. ".tmp")
  T.advance_until(function() return T.read_file(file) ~= first end, "a copy once the disk takes it", 5000)
  eq(T.read_file(file:gsub("%.json$", ".1.json")), first, "the copy before it is the older one")
end)

test("a session whose newest copy is damaged recovers from the copy before it", function()
  local dir, path = changed_project("damaged-newest")
  local newest = left(dir, "song-1-aa.json", path, DEAD, 300)
  local before = left(dir, "song-1-aa.1.json", path, DEAD, 200)
  left(dir, "song-2-bb.json", path, DEAD, 100)
  local text = T.read_file(newest)
  T.write_file(newest, text:sub(1, text:find('"project"', 1, true) + 12))
  paw.project.new()
  eq(#paw.autosave.left_behind(), 2, "one line for each session")
  local from = #paw.ui.messages()
  T.keys(":recover 1<CR>")
  eq(part_names(), "Saved,Unsaved", "the copy before it opens")
  eq(
    table.concat(messages_since(from), "\n"):find("the newest safety copy of " .. path .. " cannot be opened", 1, true)
      ~= nil,
    true,
    "paw says which"
  )
  eq(paw.autosave.source(), before, "it is the source of the project")
  eq(#paw.autosave.left_behind(), 1, "its session is not offered while it is open")
end)

-- Recording ------------------------------------------------------------------

--- The data size a WAV file's header gives, and the file's length.
local function wav_sizes(path)
  local data = T.read_file(path)
  local b1, b2, b3, b4 = data:byte(41, 44)
  return b1 + b2 * 256 + b3 * 65536 + b4 * 16777216, #data
end

test("a take's file is a valid WAV while it is recorded, and is in the safety copy from the start", function()
  T.with_test_input(function()
    fresh()
    local dir = T.scratch .. "/take-progress"
    os.execute("mkdir -p '" .. dir .. "'")
    paw.project.save(dir .. "/song")
    local mic = paw.add_part({ name = "mic" })
    mic.input, mic.armed = "1", true
    api.undo_checkpoint()
    local files
    local handle = paw.on("transport.record", function(e) files = e.files end)
    paw.transport.record()
    paw.flush()
    paw.off(handle)
    eq(files and #files, 1, "the take's file is named when it begins")
    -- A safety copy made now has the take in it.
    local copy = T.scratch .. "/take-copy.json"
    api.project_backup(copy, { path = dir .. "/song/project.toml", time = os.time(), pid = 999999999 })
    -- The header is written again as the take grows.
    T.advance_until(
      function() return wav_sizes(files[1]) > 48000 * 4 end,
      "the header to count a second of the take",
      10000
    )
    local size, length = wav_sizes(files[1])
    eq(size > 48000 * 4, true, "the header counts what was written a moment ago: " .. size)
    eq(size <= length - 44, true, "and no more than is in the file")
    T.stop()
    eq(#mic:clips(), 1, "stopping makes the clip")
    paw.project.new()
    api.project_recover(copy)
    local back = paw.parts()[1]:clips()
    eq(#back, 1, "recovering the copy puts the take back as a clip")
    eq(back[1].file, files[1], "from its file")
    eq(back[1].length > 4, true, "with what the file holds: " .. back[1].length .. " beats")
  end)
end)

--- A saved project with a part armed for the keyboard, or with `sound` for
--- the input, and the cursor on it at the start.
local function recorder(sound)
  T.start({
    engine = { test_input = { frequency = 440, level = -12, channels = 2 }, test_midi = { "Keys A" } },
    parts = { { name = "Take" } },
    opts = { midi_record = "new", count_in = 0 },
  })
  T.after(function()
    api.transport_set({ loop_enabled = false, punch_enabled = false })
    paw.transport.seek(0)
  end)
  local name = "/recorder-" .. T.scratch_id
  paw.project.save(T.scratch .. name)
  T.keys(sound and "Isignal 1<CR>" or "IKeys A<CR>")
  T.keys("r")
  return paw.cursor.part()
end

local function send(event)
  event.port, event.channel = "Keys A", 1
  paw.midi.inject(event)
end

local function strike(pitch, from, to, rounds)
  T.until_beat(from, rounds)
  send({ type = "note_on", pitch = pitch, velocity = 90 })
  if to then
    T.until_beat(to)
    send({ type = "note_off", pitch = pitch })
  end
end

--- Each clip of the part `part` with its takes, notes and controller moves,
--- without the ids that a recovery gives again.
local function whole_clips(part)
  local function plain(value)
    if type(value) ~= "table" then return value end
    local out = {}
    for key, item in pairs(value) do
      if key ~= "id" then out[key] = plain(item) end
    end
    return out
  end
  local out = {}
  for i, c in ipairs(api.clip_list(part)) do
    local midi = c.kind == "midi"
    out[i] = plain({ api.clip_get(c.id), midi and api.clip_notes(c.id), midi and api.clip_controls(c.id) })
  end
  return out
end

--- Check that `got` is `want`, where the end of the take can be `late` beats
--- off: the engine stops a block after the copy.
local function same(got, want, late, what)
  if type(want) == "number" and type(got) == "number" and what:find("length") then
    T.near(got, want, late, what)
  elseif type(want) == "table" and type(got) == "table" then
    for key, item in pairs(want) do
      same(got[key], item, late, what .. "." .. tostring(key))
    end
    for key in pairs(got) do
      eq(want[key] ~= nil, true, what .. "." .. tostring(key) .. " is only in the copy")
    end
  else
    eq(got, want, what)
  end
end

test("a take comes back from the safety copy as a stop leaves it, in one undo step", function()
  local function phrase()
    strike(60, 1, 1.5)
    send({ type = "cc", number = 1, value = 0.5 })
    send({ type = "bend", value = 0.25 })
    send({ type = "note_on", pitch = 67, velocity = 40 })
    send({ type = "pressure", key = "G4", value = 0.75 })
    strike(64, 2, 2.5)
    strike(72, 3)
    T.until_beat(5)
  end
  local function rounds()
    strike(60, 1, 1.5)
    strike(62, 1, 1.5, 1)
    strike(64, 1, nil, 1)
    T.until_beat(3)
  end
  local function stop() T.keys("<leader><Space>") end
  local function seek(beat)
    return function() paw.transport.seek(beat) end
  end
  local under = { start = 0, length = 8, notes = { { pitch = 48, start = 0, length = 1 } } }
  local wav = T.sine_wav(T.scratch .. "/under-take.wav", 10, 220)
  local rows = {
    { what = "notes", play = phrase, notes = 4 },
    { what = "notes that stopped and are not a clip yet", play = phrase, notes = 4, closing = stop },
    { what = "notes before a seek forward", play = phrase, notes = 4, closing = seek(12) },
    {
      what = "notes in a punch range before a seek back",
      punch = { 1.25, 4 },
      play = phrase,
      notes = 3,
      closing = seek(0),
    },
    { what = "notes in a loop", loop = { 0, 4 }, play = rounds, takes = 3 },
    { what = "notes in a punch range", punch = { 1.25, 4 }, play = phrase, notes = 3 },
    { what = "notes merged into a clip", under = under, mode = "merge", play = phrase, notes = 5 },
    { what = "notes over a clip", under = under, mode = "new", play = phrase, clips = 2 },
    {
      what = "sound of a take that closes and of the take after it",
      sound = true,
      play = function() T.until_beat(3) end,
      closing = seek(8),
      after = function() T.until_beat(11) end,
      clips = 2,
    },
    { what = "sound", sound = true, play = function() T.until_beat(5) end },
    { what = "sound in a loop", sound = true, loop = { 0, 4 }, play = function() T.until_beat(3, 2) end, takes = 3 },
    {
      what = "sound in a punch range in a loop",
      sound = true,
      loop = { 0, 4 },
      punch = { 1, 3 },
      play = function() T.until_beat(2.5, 1) end,
      takes = 2,
    },
    {
      what = "sound over a clip",
      sound = true,
      under = { start = 0, length = 8, file = wav },
      play = function() T.until_beat(5) end,
    },
  }
  for _, row in ipairs(rows) do
    local part = recorder(row.sound)
    if row.under then part:add_clip(row.under) end
    if row.loop then api.transport_set({ loop_enabled = true, loop_start = row.loop[1], loop_end = row.loop[2] }) end
    if row.punch then
      api.transport_set({ punch_enabled = true, punch_start = row.punch[1], punch_end = row.punch[2] })
    end
    api.undo_checkpoint()
    local before = whole_clips(part.id)
    local copy = T.scratch .. "/whole-take.json"
    local function copy_now() api.project_backup(copy, { path = paw.project.path, time = 100, pid = DEAD }) end
    T.keys("R")
    if row.mode then T.keys(":set midi_record " .. row.mode .. "<CR>") end
    row.play()
    if row.closing then
      row.closing()
      eq(api.transport_get().closing, 1, "the take that closes")
    end
    copy_now()
    if row.after then row.after() end
    T.stop()
    T.until_recorded()
    local want = whole_clips(part.id)
    if row.notes then eq(#want[1][2], row.notes, row.what .. ": the notes of the stop") end
    if row.takes then eq(#want[1][1].takes.list, row.takes, row.what .. ": the takes of the stop") end
    if row.clips then eq(#want, row.clips, row.what .. ": the clips of the stop") end
    paw.opt.midi_record = row.mode == "merge" and "new" or "merge"
    for time = 1, 2 do
      paw.project.new()
      api.project_recover(copy)
      paw.flush()
      same(whole_clips(part.id), want, 0.1, row.what .. ", recovered " .. time)
    end
    T.keys("u")
    same(whole_clips(part.id), before, 0, row.what .. ", after u")
  end
end)

test("notes that a take plays are in a safety copy after 'autosave' seconds, also after :w", function()
  local autosave = paw.autosave
  local old_dir = autosave.dir
  T.after(function() autosave.dir = old_dir end)
  autosave.dir = T.scratch .. "/recovery-notes"
  local part = recorder()
  T.keys(":w<CR>:set autosave 2<CR>R")
  local function pitches()
    autosave.wait()
    local copies = api.project_backup_list(autosave.dir).copies
    if not copies[1] then return "no copy" end
    local text = T.read_file(copies[1].file)
    local out = {}
    for pitch in text:gmatch('"NoteOn":{"key":(%d+)') do
      out[#out + 1] = pitch
    end
    return table.concat(out, " ")
  end
  strike(60, 1, 1.5)
  T.advance(2100)
  eq(pitches(), "60", "the first note")
  strike(62, 8, 8.5)
  T.advance(2100)
  eq(pitches(), "60 62", "both notes")
  strike(64, 16, 16.5)
  T.keys(":w<CR>")
  eq(pitches(), "60 62 64", "a save makes a copy with the notes of the take, which are not in the project")
  T.keys("<leader><Space>")
  T.until_recorded()
  T.keys(":w<CR>")
  eq(pitches(), "no copy", "a save with the take in the project")
  eq(#part:clips()[1]:notes(), 3, "the notes of the stop")
end)

test("a safety copy with a take that cannot be read opens without it, and says so", function()
  recorder()
  T.keys("R")
  strike(60, 1, 1.5)
  local copy = T.scratch .. "/bad-take.json"
  api.project_backup(copy, { path = paw.project.path, time = 100, pid = DEAD })
  T.stop()
  T.write_file(copy, (T.read_file(copy):gsub('"NoteOn"', '"NoteWhat"')))
  paw.project.new()
  api.project_recover(copy)
  paw.flush()
  eq({ paw.parts()[1].name, #paw.parts()[1]:clips() }, { "Take", 0 }, "the project")
  T.ok(T.said("a take of the safety copy could not be read"), "the message")
end)

test("starting to record with little room on the disk says how many minutes are left", function()
  T.with_test_input(function()
    fresh()
    os.execute("mkdir -p '" .. T.scratch .. "/take-disk'")
    paw.project.save(T.scratch .. "/take-disk/song")
    local mic = paw.add_part({ name = "mic" })
    mic.input, mic.armed = "1/2", true
    paw.opt.record_warn_minutes = 1e12
    paw.transport.record()
    paw.flush()
    paw.opt.record_warn_minutes = nil
    T.stop()
    local found
    for _, m in ipairs(paw.ui.messages()) do
      if m.text:find("minutes? of recording") then found = m.text end
    end
    eq(found ~= nil, true, "a warning names the minutes left")
  end)
end)

--- Two armed parts, `mic` on input 1 and `room` on input 2, in a saved
--- project in `dir`, with the cursor on `mic` at the start.
local function two_inputs(dir)
  T.start()
  os.execute("mkdir -p '" .. T.scratch .. "/" .. dir .. "'")
  paw.project.save(T.scratch .. "/" .. dir .. "/song")
  local mic = paw.add_part({ name = "mic" })
  local room = paw.add_part({ name = "room" })
  mic.input, mic.armed = "1", true
  room.input, room.armed = "2", true
  T.keys("gg0")
  return mic, room
end

test("a part that loses sound while it records says where it lost it", function()
  T.with_test_input(function()
    local mic, room = two_inputs("take-lost")
    api.record_faults({ part = mic.id, full = { from = 24576, to = 49152 } })
    local seen = #paw.ui.messages()
    T.keys("R")
    T.until_(
      function() return table.concat(messages_since(seen), "\n"):find("the disk falls behind: mic lost", 1, true) ~= nil end,
      "a warning while the take records"
    )
    eq(paw.transport.recording, true, "the take goes on")
    T.until_beat(3)
    T.keys("<Space><Space>")
    T.until_recorded()
    eq(#mic:clips(), 1, "the part that lost sound has its clip")
    eq(#room:clips(), 1, "and so has the other part")
    eq(room:clips()[1]:get().lost, nil, "which lost nothing")
    eq(T.screen():find("▂!!▂", 1, true) ~= nil, true, "the clip marks the lost columns with ! in the arrange view")
    local lost = "lost while recording mic: 1.2.02 to 1.3.05, silence in its place"
    T.keys("K")
    eq(T.hover_text():find(lost, 1, true) ~= nil, true, "K on the clip says where and on what part: " .. T.hover_text())
    T.keys("<Esc>")
    paw.project.save()
    paw.project.load(T.scratch .. "/take-lost/song")
    T.keys("gg0K")
    eq(T.hover_text():find(lost, 1, true) ~= nil, true, "and after the project opens again: " .. T.hover_text())
  end)
end)

test("a writer that does not finish leaves its file as it is for a copy that the clip plays", function()
  local rows = {
    { fault = { panic_after = 4800 }, why = "its thread stopped" },
    { fault = { no_final_header = true }, why = "a test stopped the final header" },
  }
  for _, row in ipairs(rows) do
    T.with_test_input(function()
      local mic, room = two_inputs("take-unfinished")
      local fault = { part = mic.id }
      for k, v in pairs(row.fault) do
        fault[k] = v
      end
      api.record_faults(fault)
      local seen = #paw.ui.messages()
      T.keys("R")
      T.advance_until(
        function() return paw.transport.position >= 2 or not paw.transport.recording end,
        "the take to reach beat 2, or to stop when its writer stops",
        30000
      )
      if paw.transport.recording then T.keys("<Space><Space>") end
      T.until_recorded()
      local said = messages_since(seen)
      local file = said[1] and said[1]:match("the recording of (%S+) did not finish") or ""
      eq(#said, 1, "one message: " .. table.concat(said, " | "))
      eq(said[1]:find("mic: the recording of ", 1, true) == 1, true, "it names the part: " .. said[1])
      eq(
        said[1]:find("(" .. row.why .. "). paw keeps the file as it is", 1, true) ~= nil,
        true,
        "why, and that the file stays: " .. said[1]
      )
      local size, length = wav_sizes(file)
      eq(size == 0 and length > 44, true, "the file is as the writer left it, its sound after a header that names none")
      local clip = mic:clips()[1]:get()
      eq(clip.file, (file:gsub("%.wav$", "-recovered.wav")), "the clip plays the copy")
      eq(clip.length > 0, true, "with the sound that the file holds")
      eq(room:clips()[1] ~= nil and room:clips()[1]:get().file ~= nil, true, "the other part has its clip")
    end)
  end
end)

test("a take that captured nothing leaves no file and no clip", function()
  T.with_test_input(function()
    local mic = two_inputs("take-empty")
    local seen = #paw.ui.messages()
    local files
    local handle = paw.on("transport.record", function(e) files = e.files end)
    T.keys("R")
    paw.flush()
    paw.off(handle)
    T.keys("<Space><Space>")
    T.until_recorded()
    eq(#mic:clips(), 0, "no clip")
    eq(io.open(files[1]), nil, "the empty file is removed")
    eq(messages_since(seen), {}, "and nothing is said")
  end)
end)

-- Devices that fail ---------------------------------------------------------

--- Largest difference between two lists of samples, from frame `from` on.
local function largest_difference(a, b, from)
  local worst = 0
  for i = from or 1, math.min(#a, #b) do
    worst = math.max(worst, math.abs(a[i] - b[i]))
  end
  return worst
end

test(
  "a plugin that hangs in processing is ended and reported, the rest plays on, and a render does not wait for it",
  function()
    local kind
    for _, info in ipairs(paw.device_types()) do
      if info.format == "clap" and info.name:find("Limiter Stereo$") then kind = info.kind end
    end
    if not kind then return "skipped: test plugins not found" end
    fresh()
    local steady = T.tone("steady", 16)
    local other = T.tone("other", 16, "E4")
    local fx = other:add_device(kind)
    if not pcall(api.device_call, fx.id, "sandbox.pid") then return "skipped: plugins are hosted in-process here" end
    -- One that is not told to hang, to tell the plugins of the kind made
    -- later to answer again.
    local helper = T.tone("helper", 1):add_device(kind)
    T.after(function()
      pcall(api.device_call, helper.id, "sandbox.hang", "0")
      pcall(api.device_call, helper.id, "sandbox.deadline", "0")
    end)
    local stopped
    local handler = paw.on("device.stopped", function(e)
      if e.device == fx.id then stopped = e end
    end)
    T.after(function() paw.off(handler) end)
    -- It hangs until the test ends it, and so do the instances that a
    -- render makes of it, for which the render waits one millisecond.
    api.device_call(fx.id, "sandbox.hang")
    api.device_call(fx.id, "sandbox.deadline", "1")
    paw.transport.play()
    T.until_(function() return stopped end, "the plugin that hangs to be reported")
    eq(stopped.device, fx.id, "the plugin is reported")
    eq(stopped.reason:find("stopped answering", 1, true) ~= nil, true, "as not answering: " .. stopped.reason)
    eq(paw.transport.playing and paw.transport.position > 1, true, "the transport kept running")
    T.stop()

    -- A render makes instances of its own, which hang too: it goes on
    -- without them. Its own part plays on, the effect passed through.
    steady.mute = true
    local last = paw.ui.messages()[#paw.ui.messages()]
    local info = render({ ["end"] = 8, tail = 0 })
    eq(info.peak > 0.05, true, "the render has the part of the plugin that hangs")
    paw.flush()
    -- The messages after the last one before the render: the list holds
    -- 500 messages at most, so a count would not do.
    local said
    for i = #paw.ui.messages(), 1, -1 do
      local m = paw.ui.messages()[i]
      if m == last then break end
      if m.text:find("stopped during the render", 1, true) then said = m.text end
    end
    local named = api.device_get(fx.id).name .. " on " .. other.name .. " stopped during the render"
    eq(said and said:find(named, 1, true) ~= nil, true, "the render names the plugin and its part: " .. tostring(said))
    eq(said:find("so the file lacks it from there on: export again", 1, true) ~= nil, true, said)

    api.device_call(helper.id, "sandbox.hang", "0")
    api.device_call(helper.id, "sandbox.deadline", "0")
    fx:restart()
    eq(api.device_get(fx.id).stopped, nil, "restarted, it works again")
    paw.transport.play()
    T.next_block(10, fx.id)
    T.settle()
    T.stop()
    eq(api.device_get(fx.id).stopped, nil, "and keeps answering")
  end
)

-- Long sessions and counters -------------------------------------------------

test("decoded audio no clip or undo step refers to is let go", function()
  fresh()
  local file = T.write_wav(T.scratch .. "/keep-me.wav", { 0.1, 0.2, 0.3, 0.4 })
  local t = paw.add_part()
  t:add_clip({ file = file, start = 0 })
  api.undo_checkpoint()
  eq(api.engine_get().audio_files, 1, "a file in use is held")
  paw.project.new()
  eq(api.engine_get().audio_files, 0, "a new project lets it go")
  t = paw.add_part()
  local clip = t:add_clip({ file = file, start = 0 })
  api.undo_checkpoint()
  clip:remove()
  api.undo_checkpoint()
  api.project_recover("tests/fixtures/demo-song.json")
  eq(api.engine_get().audio_files, 0, "opening a project lets go of what the last one used")
end)

test("the engine's counters of what went wrong are read in one call and shown by :engine.status", function()
  fresh()
  local e = api.engine_get()
  for _, key in ipairs({ "xruns", "late_blocks", "midi_dropped", "record_dropped", "devices_stopped" }) do
    eq(type(e[key]), "number", key .. " is a number")
  end
  local s = paw.frontend.state(-1)
  eq(type(s.xruns) .. type(s.late_blocks) .. type(s.midi_dropped), "numbernumbernumber", "and in the frontend's state")
  paw.commands.exec("engine.status")
  eq(
    paw.ui.messages()[#paw.ui.messages()].text:find("late plugin blocks", 1, true) ~= nil,
    true,
    ":engine.status prints them"
  )
end)

test("a device that panics is bypassed and reported, and the rest plays on", function()
  fresh()
  api.test_devices()
  T.tone("steady", 8)
  local other = T.tone("other", 8, "E4")
  local bad = other:add_device("test.panic")
  local before = render({ ["end"] = 2, tail = 0 })
  bad:set("fail", 1)
  local after = render({ ["end"] = 2, tail = 0 })
  eq(after.nonfinite or 0, 0, "the render is finite")
  -- The block it panicked in is silent on its part; after that it is passed over.
  local a, b = T.samples(before), T.samples(after)
  eq(#a, #b, "the same length")
  eq(largest_difference(a, b, 4097) < 1e-3, true, "everything else is as it was: " .. largest_difference(a, b, 4097))

  -- Playing: the device is reported as stopped.
  local stopped
  local handle = paw.on("device.stopped", function(e) stopped = e end)
  paw.transport.play()
  T.until_(function() return stopped end, "the device that panicked to be reported")
  paw.off(handle)
  eq(stopped and stopped.device, bad.id, "device.stopped names it")
  eq(
    stopped and stopped.reason:find("crashed", 1, true) ~= nil,
    true,
    "and says why: " .. tostring(stopped and stopped.reason)
  )
  eq(api.device_get(bad.id).stopped ~= nil, true, "the device shows it has stopped")
  T.stop()
  bad:set("fail", 0)
  bad:restart()
  eq(api.device_get(bad.id).stopped, nil, "restarted, it works again")
end)

test("a device that puts out NaN is silenced at its output and reported once", function()
  fresh()
  api.test_devices()
  T.tone("steady", 8)
  local alone = render({ ["end"] = 2, tail = 0 })
  local other = T.tone("other", 8, "E4")
  other:add_device("test.nan", { fail = 1 })
  local info = render({ ["end"] = 2, tail = 0 })
  eq(info.nonfinite or 0, 0, "nothing invalid reaches the master")
  eq(largest_difference(T.samples(alone), T.samples(info)) < 1e-3, true, "and the mix is the other part alone")

  local said = 0
  local handle = paw.on("device.invalid", function() said = said + 1 end)
  paw.transport.play()
  T.until_(function() return said > 0 end, "the device that puts out NaN to be reported")
  -- More blocks with NaN in them, each looked at.
  T.next_block(10)
  T.settle()
  T.stop()
  paw.off(handle)
  eq(said, 1, "said once, not every block")
end)

-- Relative media paths ------------------------------------------------------

test(
  "a project folder keeps its project.toml as .bak, and :recover opens it with the folder when project.toml is damaged",
  function()
    fresh()
    local autosave = paw.autosave
    local old_dir = autosave.dir
    autosave.dir = T.scratch .. "/recovery-damaged-folder"
    T.after(function() autosave.dir = old_dir end)
    local dir = T.scratch .. "/damaged-folder"
    local first = paw.add_part({ name = "First" })
    first:add_clip({ start = 0, length = 4, notes = { { start = 0, length = 1, pitch = 60 } } })
    paw.project.save(dir)
    eq(io.open(dir .. "/project.toml.bak"), nil, "a first save has nothing to keep")
    paw.add_part({ name = "Second" })
    api.undo_checkpoint()
    T.keys(":w<CR>")
    local bak = T.read_file(dir .. "/project.toml.bak")
    eq(
      bak:find('"First"', 1, true) ~= nil and bak:find('"Second"', 1, true) == nil,
      true,
      "the .bak is project.toml as it was"
    )
    -- project.toml is cut short.
    local text = T.read_file(dir .. "/project.toml")
    T.write_file(dir .. "/project.toml", text:sub(1, 12))
    T.expect_error("TOML parse error")
    T.keys(":e! " .. dir .. "<CR>")
    local said = {}
    for i = math.max(1, #paw.ui.messages() - 4), #paw.ui.messages() do
      said[#said + 1] = paw.ui.messages()[i].text
    end
    said = table.concat(said, "\n")
    eq(
      said:find("damaged-folder will not open; `:recover` opens its backup instead", 1, true) ~= nil,
      true,
      "says what opens instead: " .. said
    )
    eq(paw.autosave.choices()[1].name, "backup (before the last save)", ":recover lists project.toml.bak first")
    T.keys(":recover 1<CR>")
    local names = {}
    for _, t in ipairs(paw.parts()) do
      names[#names + 1] = t.name
    end
    eq(table.concat(names, ","), "First", "the parts of the project file before the last save")
    eq(#paw.parts()[1]:clips()[1]:notes(), 1, "with the clip read from its file")
    eq(paw.project.path, dir .. "/project.toml", "it opens as the damaged project")
    eq(paw.project.modified, true, "unsaved until saved over it")
    T.keys(":w<CR>")
    eq(pcall(paw.project.load, dir), true, "and once saved, the project opens again")
    eq(#paw.parts(), 1, "as it was recovered")
  end
)

test(
  "<CR> opens a project without the part that cannot be read, the screen says so, and :w keeps all of the part",
  function()
    T.start()
    local old_dir = paw.autosave.dir
    paw.autosave.dir = T.scratch .. "/recovery-broken-part"
    T.after(function() paw.autosave.dir = old_dir end)
    local dir = T.scratch .. "/broken-part"
    local ids = {}
    for i, name in ipairs({ "Bass", "Cellos", "Drums" }) do
      ids[i] = paw.add_part({ name = name }).id
    end
    paw.api.part_set(ids[1], "sends", { { target = ids[2], level = -9 } })
    paw.project.save(dir)
    local file = dir .. "/parts/Cellos/part.json"
    local whole = T.read_file(file)
    local cut = whole:sub(1, 20)
    T.write_file(file, cut)
    paw.project.new()
    paw.flush()

    T.expect_error("parts/Cellos/part.json")
    T.keys(":e " .. dir .. "<CR>")
    local screen = T.screen()
    for _, words in ipairs({ "broken-part did not open", "parts/Cellos/part.json", "<CR>", "Cellos cannot be read" }) do
      eq(screen:find(words, 1, true) ~= nil, true, "the page has " .. words .. ":\n" .. screen)
    end
    eq(paw.autosave.choices()[1].name, "the project without Cellos", ":recover lists it first")

    local function names()
      local out = {}
      for i, part in ipairs(paw.parts()) do
        out[i] = part.name
      end
      return table.concat(out, ",")
    end
    T.keys("<CR>")
    eq(names(), "Bass,Drums", "the rest of the project")
    eq(paw.project.modified, false, "nothing to save yet")
    local notice = "! Cellos is left out: `:checkhealth parts` tells why"
    eq(T.screen():find(notice, 1, true) ~= nil, true, "the last line of the arrange view:\n" .. T.screen())
    local checked = paw.health.run("parts").items
    eq(checked[1].text:match("^Cellos is left out of the project: .*parts/Cellos/part.json") ~= nil, true, "the check")
    local advice = table.concat(checked[1].advice, "\n")
    eq(advice:find("`:w` to keep your edits, then `:e!`", 1, true) ~= nil, true, "the advice: " .. advice)
    T.keys("o")
    T.keys("<Esc>:w<CR>")
    eq(T.last_message(), "saved without Cellos: " .. dir .. "/project.toml", "the message of the save")
    eq(T.read_file(file), cut, "the save leaves the broken file as it is")

    T.keys("gg+")
    local louder = paw.parts()[1].volume
    eq(louder > 0, true, "an edit that is not saved: " .. louder)
    T.write_file(file, whole)
    T.keys(":w<CR>")
    T.keys(":e!<CR>")
    eq(names():find("^Bass,Cellos,") ~= nil, true, "the part is back in its place: " .. names())
    eq(paw.parts()[1].volume, louder, "the edit is there")
    eq(paw.project.modified, false, "nothing to save after it")
    eq(paw.parts()[1].sends, { { target = ids[2], level = -9 } }, "the send of Bass to it")
    eq(T.screen():find("is left out", 1, true), nil, "no part is left out now")
  end
)

test(":checkhealth parts names a route that the open left out, until :w and :e! without the other route", function()
  fresh()
  local dir = T.scratch .. "/loop-in-files"
  local bass = paw.add_part({ name = "Bass" }).id
  local bus = paw.add_part({ name = "Bus" }).id
  paw.api.part_set(bus, "output", bass)
  paw.project.save(dir)
  local file = dir .. "/parts/Bus/devices.chain"
  T.write_file(file, T.read_file(file) .. '@"Bass" -> #' .. bus .. "\n")
  T.keys(":e!<CR>")
  local function checked() return paw.health.run("parts").items[1] end
  local said = "the output from Bass to Bus is left out, because it makes a loop: Bass > Bus > Bass. The files keep it. "
    .. "To have it back, remove another route of the loop, type `:w`, then `:e!`"
  eq({ checked().level, checked().text }, { "warn", said }, "the check after the open")
  paw.api.part_set(bus, "output", nil)
  T.keys(":w<CR>")
  T.keys(":e!<CR>")
  eq(checked().level, "ok", "the check with the route: " .. checked().text)
  eq(paw.api.part_get(bass).output, bus, "the output is back")
end)

test("a delete in a song with a part left out and a part from outside keeps the routes of both", function()
  T.start()
  local library, dir = T.scratch .. "/loop-library", T.scratch .. "/loop-left-out"
  paw.add_part({ name = "Strings" })
  paw.project.save(library)
  paw.project.new()
  local bass = paw.add_part({ name = "Bass" }).id
  local strings = api.part_import_folder(library .. "/parts/Strings")
  local hall = paw.add_part({ name = "Hall" }).id
  local cellos = paw.add_part({ name = "Cellos" }).id
  api.node_set(paw.graph.head(bass), { role = "bus" })
  api.part_set(strings, "parent", bass)
  api.part_set(strings, "output", hall)
  api.part_set(strings, "sends", { { target = cellos, level = -9 } })
  api.part_set(bass, "sends", { { target = strings, level = -6 } })
  paw.project.save(dir)
  local file = dir .. "/parts/Cellos/part.json"
  local whole = T.read_file(file)
  T.write_file(file, whole:sub(1, 20))
  paw.project.new()
  paw.flush()
  T.expect_error("parts/Cellos/part.json")
  T.keys(":e " .. dir .. "<CR>")
  T.keys("<CR>")

  local mark = T.message_mark()
  T.keys("gg2jdd")
  local texts = {}
  for i, m in ipairs(T.messages_since(mark)) do
    texts[i] = m.text
  end
  eq(texts, {
    "deleted part Hall",
    "Strings plays into Master now: into its group Bass it makes a loop: Bass, Strings, Bass",
  }, "the messages")
  T.keys("u")
  eq(api.part_get(strings).output, hall, "u brings the output back")
  T.keys("<C-r>")
  eq(api.part_get(strings).output, nil, "a redo moves it again")
  T.keys(":w<CR>")
  T.write_file(file, whole)
  mark = T.message_mark()
  T.keys(":e!<CR>")
  for _, m in ipairs(T.messages_since(mark)) do
    eq(m.text:find("a loop", 1, true), nil, "the open names no loop: " .. m.text)
  end
  local names = {}
  for i, part in ipairs(paw.parts()) do
    names[i] = part.name
  end
  eq(names, { "Bass", "Strings", "Cellos" }, "the parts")
  local now = api.part_get(strings)
  eq({ now.parent, now.output or "Master" }, { bass, "Master" }, "Strings is in Bass and plays past it")
  eq(now.sends, { { target = cellos, level = -9 } }, "its send to the part that is back")
  eq(api.part_get(bass).sends, { { target = strings, level = -6 } }, "the send of the group")
  eq(now.source, library .. "/parts/Strings", "Strings is from outside still")
end)

test("the .bak of a project folder opens with the media of the folder", function()
  fresh()
  local dir = T.scratch .. "/bak-relative"
  os.execute("mkdir -p '" .. dir .. "/media'")
  local file = T.write_wav(dir .. "/media/riff.wav", { 0.1, 0.2, 0.3, 0.4 })
  paw.add_part({ name = "Gtr" }):add_clip({ file = file, start = 0 })
  paw.project.save(dir)
  paw.add_part({ name = "Bass" })
  api.undo_checkpoint()
  paw.project.save(dir)
  T.write_file(dir .. "/project.toml", "{ broken")
  paw.project.new()
  pcall(paw.project.load, dir)
  local n
  for i, c in ipairs(paw.autosave.choices()) do
    if c.as_path then n = i end
  end
  paw.commands.exec("recover " .. n)
  local clip = paw.parts()[1]:clips()[1]
  eq(clip.file, file, "its clip is the file beside the project")
  eq(#api.media_missing(), 0, "and nothing is missing")
end)

test("takes in media/ that no clip refers to are offered on open", function()
  fresh()
  local dir = T.scratch .. "/take-orphans"
  paw.add_part({ name = "Guitar" })
  os.execute("mkdir -p '" .. dir .. "/media'")
  -- A take recorded and then undone before the last save is not offered.
  T.write_file(dir .. "/media/Guitar-take1.wav", T.read_file("tests/fixtures/shape.wav"))
  os.execute("touch -d '1 hour ago' '" .. dir .. "/media/Guitar-take1.wav'")
  paw.project.save(dir)
  os.execute("touch -d '1 minute ago' '" .. dir .. "/project.toml'")
  -- One written after it, by a session that never saved again, is.
  T.write_file(dir .. "/media/Guitar-take3.wav", T.read_file("tests/fixtures/shape.wav"))
  T.write_file(dir .. "/media/drums.wav", T.read_file("tests/fixtures/shape.wav"))
  paw.project.new()
  paw.project.load(dir)
  paw.flush()
  local found
  for _, m in ipairs(paw.ui.messages()) do
    if m.text:find("1 recorded take in media/", 1, true) then found = true end
  end
  eq(found, true, "opening the project says a take is not in it")
  local takes = paw.autosave.orphan_takes()
  eq(#takes .. takes[1].name, "1Guitar-take3.wav", "only the take, not other media")
  local choices = paw.autosave.choices()
  local n
  for i, c in ipairs(choices) do
    if c.take then n = i end
  end
  paw.commands.exec("recover " .. n)
  eq(#paw.parts(), 1, "it is brought in on the part it was recorded for")
  eq(#paw.parts()[1]:clips(), 1, "as a clip")
  eq(#paw.autosave.orphan_takes(), 0, "and is no longer offered")
end)

--- Save a project with what `build` adds to it, record one take from beat
--- 4, and open the project again without that take. Returns what `build`
--- gives.
local function lost_takes(dir, build)
  local path = T.scratch .. "/" .. dir .. "/song"
  os.execute("mkdir -p '" .. T.scratch .. "/" .. dir .. "'")
  T.start()
  local made = build()
  paw.project.save(path)
  os.execute("find '" .. path .. "' -type f -exec touch -d '1 hour ago' {} +")
  T.keys("gg0")
  paw.transport.position = 4
  T.keys("R")
  T.until_beat(5)
  T.keys("<Space><Space>")
  T.until_recorded()
  paw.project.new()
  paw.project.load(path)
  paw.flush()
  return made
end

local function armed(part, input)
  part.input, part.armed = input or "1", true
  return part
end

--- The name of a take file with 1 for the number of its take, which
--- counts the takes of the session.
local function first_take(name) return (name:gsub("%-take%d+(%-?%d*)%.wav$", "-take1%1.wav")) end

--- The number that `:recover` has for the take file `name`.
local function choice_of(name)
  for i, choice in ipairs(paw.autosave.choices()) do
    if choice.take and first_take(choice.path) == name then return i end
  end
  error(":recover does not offer " .. name)
end

--- Each clip of the project as `part/lane@beat`, by file name.
local function placed()
  local out = {}
  for _, id in ipairs(api.part_list({ all = true })) do
    local lane_of = {}
    for _, lane in ipairs(paw.lanes.clip_lanes(id)) do
      for _, take in ipairs(lane.takes) do
        lane_of[take.id] = lane.name
      end
    end
    for _, clip in ipairs(api.clip_list(id)) do
      if clip.file then
        local where = string.format("%s/%s@%g", api.part_get(id).name, lane_of[clip.take], clip.start)
        out[first_take(clip.file:match("([^/]+)$"))] = where
      end
    end
  end
  return out
end

test("a take that :recover adds from its file comes back on the part and lane that recorded it", function()
  T.with_test_input(function()
    lost_takes("take-names", function()
      for _, name in ipairs({ "Lead Vox", "Voz Ñandú", "AC/DC", "???", "Solo-take1", "...", "Drums" }) do
        armed(paw.add_part({ name = name }))
      end
      T.add_clip_lane("Drums", "audio", "Overhead", { armed = true, input = "2" })
      local nest = api.nest_add({ name = "Ballad", length = 32 })
      armed(paw.part(api.part_add({ name = "Choir", nest = nest })))
      api.clip_add(paw.add_part({ name = "Ballad" }).id, { nest = nest, start = 32 })
    end)
    local parts = #api.part_list({ all = true })
    local rows = {
      { "Lead-Vox-take1.wav", "Lead Vox/Audio@0", "on part “Lead Vox”. It is at the start of the song" },
      { "Voz-Ñandú-take1.wav", "Voz Ñandú/Audio@0", "on part “Voz Ñandú”." },
      { "AC-DC-take1.wav", "AC/DC/Audio@0", "on part “AC/DC”." },
      { "----take1.wav", "???/Audio@0", "on part “???”." },
      { "Solo-take1-take1.wav", "Solo-take1/Audio@0", "on part “Solo-take1”." },
      { "unnamed-take1.wav", ".../Audio@0", "on part “...”." },
      { "Drums-take1.wav", "Drums/Audio@0", "on part “Drums”." },
      { "Drums-Overhead-take1.wav", "Drums/Overhead@0", "on lane “Drums/Overhead”." },
      { "Choir-take1.wav", "Choir/Audio@0", "on part “Choir”. It is at the start of the subproject" },
    }
    for _, row in ipairs(rows) do
      local file, want, said = row[1], row[2], row[3]
      T.keys(":recover " .. choice_of(file) .. "<CR>")
      eq(placed()[file], want, "where " .. file .. " went")
      T.ok(T.said(said), "the message of " .. file .. ": " .. paw.ui.messages()[#paw.ui.messages()].text)
    end
    eq(#api.part_list({ all = true }), parts, "no new part")
    eq(paw.autosave.choices(), {}, "no take is offered a second time")
    T.ok(T.said("because paw does not know where it began"), "why it is not where it was played")
  end)
end)

test("a take whose name fits two parts, or none, says which part it went to and why", function()
  T.with_test_input(function()
    lost_takes("take-doubt", function()
      for _, name in ipairs({ "Lead Vox", "Lead-Vox", "Bass", "Keys" }) do
        armed(paw.add_part({ name = name }))
      end
    end)
    paw.parts()[3].name = "Sub"
    paw.parts()[4]:remove()
    api.undo_checkpoint()
    local two = "on part “Lead Vox”, one of 2 parts that give this file name (“Lead Vox”, “Lead-Vox”)."
    local none = "on the new part “%s”, because no part now gives this file name."
    local rows = {
      { "Lead-Vox-take1.wav", "Lead Vox/Audio@0", two },
      { "Bass-take1.wav", "%s/Audio@0", none },
      { "Keys-take1.wav", "%s/Audio@0", none },
    }
    for _, row in ipairs(rows) do
      local file, want, said = row[1], row[2], row[3]
      local parts, number = #paw.parts(), choice_of(file)
      local stem = paw.autosave.choices()[number].path:gsub("%.wav$", "")
      want, said = want:format(stem), said:format(stem)
      T.keys(":recover " .. number .. "<CR>")
      eq(placed()[file], want, "where " .. file .. " went")
      T.ok(T.said(said), "the message of " .. file .. ": " .. paw.ui.messages()[#paw.ui.messages()].text)
      T.keys("u")
      eq({ #paw.parts(), placed()[file] }, { parts }, "one u takes back the part and the clip of " .. file)
      T.keys("<C-r>")
    end
  end)
end)

test("of parts or lanes with one file name, the message says which got the take", function()
  T.with_test_input(function()
    lost_takes("take-alike", function()
      paw.add_part({ name = "Keys" })
      for _, name in ipairs({ "Keys", "Pad", "Pad", "Duo" }) do
        armed(paw.add_part({ name = name }))
      end
      T.add_clip_lane("Duo", "audio", "Mic 1", { armed = true, input = "1" })
      T.add_clip_lane("Duo", "audio", "Mic-1", { armed = true, input = "2" })
      local nest = api.nest_add({ name = "Ballad", length = 32 })
      for _, name in ipairs({ "one", "two" }) do
        api.part_add({ name = name, nest = nest })
      end
      armed(paw.part(api.part_add({ name = "Pad", nest = nest })))
      api.clip_add(paw.add_part({ name = "row" }).id, { nest = nest, start = 32 })
    end)
    local keys =
      "“Keys” (part 2), one of 2 parts that give this file name (“Keys” (part 2), “Keys” (part 1))."
    local pads = "“Pad” (part 3), one of 3 parts that give this file name "
      .. "(“Pad” (part 3), “Pad” (part 4), “Pad” (part 3 of the subproject Ballad))."
    local mics = "“Duo/Mic 1”, one of 2 lanes that give this file name (“Duo/Mic 1”, “Duo/Mic-1”)."
    local rows = {
      { "Keys-take1.wav", 2, "on part " .. keys },
      { "Pad-take1.wav", 3, "on part " .. pads },
      { "Duo-Mic-1-take1.wav", 5, "on lane " .. mics },
    }
    for _, row in ipairs(rows) do
      local file, part, said = row[1], row[2], row[3]
      T.keys(":recover " .. choice_of(file) .. "<CR>")
      eq(#paw.parts()[part]:clips(), 1, "the part that " .. file .. " went to")
      T.ok(T.said(said), "the message of " .. file .. ": " .. paw.ui.messages()[#paw.ui.messages()].text)
    end
  end)
end)

test("a part with a very long name records a take, and the file comes back on it", function()
  T.with_test_input(function()
    local long = string.rep("é", 150)
    T.start()
    armed(paw.add_part({ name = long }))
    T.keys("gg0R")
    T.until_beat(1)
    T.keys("<Space><Space>")
    T.until_recorded()
    local clip = paw.parts()[1]:clips()[1]
    T.ok(clip, "the take is a clip")
    local file = clip:get().file
    T.keys("u")
    T.eq(#paw.parts()[1]:clips(), 0, "without its clip")
    eq(api.project_take_owners(file:match("([^/]+)$"))[1].name, long, "the reader finds the part of " .. file)
  end)
end)

test("a copy of an older paw names the file of its take, and :recover brings it in", function()
  for _, saved in ipairs({ false, true }) do
    local dir, path = changed_project("older-take-" .. tostring(saved))
    paw.add_part({ name = "Guitar" })
    api.undo_checkpoint()
    local file = T.scratch .. "/older-take-" .. tostring(saved) .. "/Guitar-take3.wav"
    os.execute("mkdir -p '" .. file:match("^(.*)/") .. "'")
    T.write_file(file, T.read_file("tests/fixtures/shape.wav"))
    local copy = left(dir, "song-copy.json", saved and path or nil, DEAD)
    local take = string.format('"take":{"number":3,"start":4,"files":[{"part":3,"file":%q}]}', file)
    local text, count = T.read_file(copy):gsub('"takes":%[%]', function() return take end)
    eq(count, 1, "the copy has the form of an older paw")
    T.write_file(copy, text)
    paw.project.new()
    T.keys(":recover 1<CR>")
    T.ok(T.said(file), "the message names the file")
    T.ok(T.said("1 recorded take"), "the message tells of `:recover`")
    local choices = paw.autosave.choices()
    eq({ #choices, choices[1].take, choices[1].file }, { 1, true, file }, "what :recover offers")
    T.keys(":recover 1<CR>")
    eq({ part_names(), #paw.parts()[3]:clips() }, { "Saved,Unsaved,Guitar", 1 }, "the clip")
    eq(#paw.autosave.choices(), 0, "the take is no longer offered")
  end
end)

test("takes of a project whose folder moved are not offered when the project uses them", function()
  T.with_test_input(function()
    fresh()
    local dir = T.scratch .. "/take-moved"
    paw.project.save(dir)
    local mic = paw.add_part({ name = "mic" })
    mic.input, mic.armed = "1", true
    paw.transport.record()
    T.until_beat(1)
    T.stop()
    paw.project.save()
    paw.project.new()
    os.execute("mv '" .. dir .. "' '" .. dir .. "-moved'")
    paw.project.load(dir .. "-moved")
    paw.flush()
    eq(#paw.autosave.orphan_takes(), 0, "the take the project uses is not offered")
    local clip = paw.parts()[1]:clips()[1]
    eq(clip.file:find(dir .. "-moved/media/", 1, true) == 1, true, "and plays from the moved folder: " .. clip.file)
  end)
end)

test("autosave keeps a copy of an imported project that was never modified", function()
  T.start({ reset = T.restore_layout })
  local dir = T.scratch .. "/ux-autosave"
  os.execute("mkdir -p '" .. dir .. "'")
  local old = paw.autosave.dir
  paw.autosave.dir = dir
  T.after(function() paw.autosave.dir = old end)
  paw.commands.exec("open! " .. T.one_note_midi_file())
  paw.flush()
  eq(api.project_get().modified, false, "nothing was changed")
  eq(paw.project.unsaved(), true, "yet it is not on disk")
  eq(paw.autosave.copy() ~= nil, true, "a copy is written")
end)
