-- A project as a folder of files: project.toml, a folder per part, a MIDI
-- 2.0 clip file per clip, files no longer used moved to unused/.
local T = ...
local advance = T.advance
local test, eq, fresh = T.test, T.eq, T.fresh
local paw = require("paw")
local api = paw.api

local n = 0
local function folder(name)
  n = n + 1
  return T.scratch .. "/folder" .. n .. "-" .. name
end

local function notes(at)
  return {
    { start = at, length = 0.5, pitch = 60, velocity = 100 },
    { start = at + 0.5, length = 0.25, pitch = 64, velocity = 90 },
    { start = at + 1, length = 1, pitch = 67, velocity = 80, lyric = "la" },
  }
end

--- A small song: two parts, MIDI clips, a device, a lane.
local function song()
  fresh()
  api.project_set("tempo", 96)
  local keys = api.part_add({ name = "Keys", volume = -3 })
  local bass = api.part_add({ name = "Bass" })
  local synth = api.device_add(keys, "synth", { params = { wave = 1 } })
  api.device_add(keys, "delay")
  local riff = api.clip_add(keys, { name = "riff", start = 0, length = 4, notes = notes(0) })
  api.clip_set_controls(riff, { { start = 1, type = "cc", number = 1, value = 0.25 } })
  api.clip_add(bass, { name = "line", start = 4, length = 4, notes = { { start = 0, length = 2, pitch = 36 } } })
  api.lane_add(keys, { target = "volume", points = { { 0, -6 }, { 4, 0 } } })
  api.lane_add(keys, { target = "param", device = synth, param = "wave", points = { { 0, 0 } } })
  api.undo_checkpoint()
  paw.flush()
  return keys, bass, riff
end

test("a project saved to a folder name writes a folder of files and opens again the same", function()
  local keys = song()
  local dir = folder("song")
  local path = paw.project.save(dir)
  eq(path, dir .. "/project.toml", "the project's file is its project.toml")
  for _, file in ipairs({
    "project.toml",
    ".gitattributes",
    "parts/Keys/part.json",
    "parts/Keys/devices.chain",
    "parts/Keys/lanes/Notes/takes/1/riff.midi2",
    "parts/Bass/lanes/Notes/takes/1/line.midi2",
    "parts/Keys/lanes/Volume/lane.json",
    "parts/Keys/lanes/synth-wave/lane.json",
    "master/part.json",
  }) do
    eq(T.exists(dir .. "/" .. file), true, file)
  end
  local chain = T.read_file(dir .. "/parts/Keys/devices.chain")
  eq(
    chain:find('"Volume" -> #' .. keys .. ".gain", 1, true) ~= nil,
    true,
    "the wire of the volume lane feeds the gain of the head"
  )
  eq(T.read_file(dir .. "/parts/Keys/lanes/Notes/takes/1/riff.midi2"):sub(1, 8), "SMF2CLIP", "a MIDI 2.0 clip file")
  eq(T.read_file(dir .. "/.gitattributes"), "*.midi2 diff=paw-midi2\n", ".gitattributes")
  eq(T.read_file(dir .. "/project.toml"):match("tempo = ([%d.]+)"), "96.0", "the tempo is in project.toml")
  local was = {}
  for _, t in ipairs(api.part_list()) do
    for _, c in ipairs(api.clip_list(t)) do
      was[c.name] = api.clip_notes(c.id)
    end
  end
  api.project_new()
  api.project_load(dir)
  paw.flush()
  eq(api.project_get().path, dir .. "/project.toml", "opened by its folder")
  eq(api.project_get().tempo, 96, "tempo")
  eq(api.project_get().name, dir:match("[^/]+$"), "named after its folder")
  local parts = api.part_list()
  eq(#parts, 2, "two parts")
  local k = api.part_get(parts[1])
  eq(k.name, "Keys", "the order of the parts")
  eq(k.volume, -3, "the part's fields")
  eq(#k.devices, 2, "the chain")
  eq(api.device_get(k.devices[1]).params.wave, 1, "a parameter")
  eq(#api.lane_list(parts[1]), 2, "the lanes")
  for _, t in ipairs(parts) do
    for _, c in ipairs(api.clip_list(t)) do
      eq(api.clip_notes(c.id), was[c.name], c.name .. ": notes")
    end
  end
  local riff = api.clip_list(parts[1])[1]
  eq(api.clip_notes(riff.id)[3].lyric, "la", "a note's meta")
  eq(api.clip_controls(riff.id)[1].value, 0.25, "a controller move")
  eq(api.project_get().modified, false, "not changed by opening")
end)

test("saving a folder again changes no file, and the same project gives the same bytes", function()
  song()
  local dir = folder("same")
  paw.project.save(dir)
  local first = T.read_file(dir .. "/parts/Keys/part.json")
  paw.flush()
  local events = {}
  local off = paw.on("project.saved", function(e) events[#events + 1] = e end)
  paw.project.save()
  paw.flush()
  paw.off(off)
  eq(#events[1].written, 0, "nothing written: " .. table.concat(events[1].written, ", "))
  api.project_load(dir)
  paw.flush()
  local dir2 = folder("again")
  paw.project.save(dir2)
  eq(T.read_file(dir2 .. "/parts/Keys/part.json"), first, "the same bytes after a round trip")
  eq(
    T.read_file(dir2 .. "/parts/Keys/lanes/Notes/takes/1/riff.midi2"),
    T.read_file(dir .. "/parts/Keys/lanes/Notes/takes/1/riff.midi2"),
    "the same clip file"
  )
end)

test("repeats of a part share one file until one of them is edited", function()
  local keys = song()
  local copy = api.clip_add(keys, { name = "riff", start = 8, length = 4, notes = notes(0) })
  api.clip_set_controls(copy, { { start = 1, type = "cc", number = 1, value = 0.25 } })
  api.undo_checkpoint()
  local dir = folder("repeats")
  paw.project.save(dir)
  eq(T.exists(dir .. "/parts/Keys/lanes/Notes/takes/1/riff-2.midi2"), false, "one file for both")
  api.clip_note_set(copy, 1, { pitch = 61 })
  api.undo_checkpoint()
  paw.flush()
  local events = {}
  local off = paw.on("project.saved", function(e) events[#events + 1] = e end)
  paw.project.save()
  paw.flush()
  paw.off(off)
  eq(T.exists(dir .. "/parts/Keys/lanes/Notes/takes/1/riff-2.midi2"), true, "the edited one has its own file")
  local written = table.concat(events[1].written, " ")
  eq(written:find("riff.midi2", 1, true) ~= nil, false, "the first one's file stays: " .. written)
end)

test(":w after a part is removed says how many files went to unused/", function()
  local _, bass = song()
  local dir = folder("count-unused")
  paw.project.save(dir)
  api.part_remove(bass)
  api.undo_checkpoint()
  T.keys(":w<CR>")
  local said = T.last_message()
  eq(said:sub(1, 6), "saved ", "the save says where: " .. said)
  eq(said:match("; (.*)$"), "5 files that the project no longer uses went to unused/", "the files of Bass")
  eq(T.exists(dir .. "/unused/parts/Bass/part.json"), true, "kept in unused/")
end)

test("a save through another path to the project folder moves the files of a removed part to unused/", function()
  local _, bass = song()
  local dir = folder("other-path")
  paw.project.save(dir)
  os.execute("ln -s '" .. dir .. "' '" .. dir .. "-link'")
  api.part_remove(bass)
  api.undo_checkpoint()
  paw.project.save(dir .. "-link")
  eq(T.exists(dir .. "/unused/parts/Bass/part.json"), true, "the files of Bass are in unused/")
  eq(T.exists(dir .. "/parts/Bass"), false, "and not in parts/")
end)

test("a lane folder that no part.json names is a problem whose fix reads it into its part", function()
  local _, bass = song()
  local dir = folder("orphan")
  paw.project.save(dir)
  local notes, old = dir .. "/parts/Bass/lanes/Notes", dir .. "/parts/Bass/lanes/Old"
  os.execute("mkdir -p '" .. old .. "/takes/1'")
  for _, file in ipairs({ "lane.json", "takes/1/take.json", "takes/1/line.midi2" }) do
    T.write_file(old .. "/" .. file, T.read_file(notes .. "/" .. file))
  end
  paw.project.load(dir)
  paw.flush()
  local said =
    "Bass: parts/Bass/lanes/Old holds a lane that part.json does not name (3 files): `:cfix` reads it into the part"
  eq(T.last_message(), said, "the open says it")
  eq(#paw.qf.fed("orphans"), 1, "the Problems list has it")
  T.keys(":w<CR>")
  eq(T.exists(old .. "/takes/1/line.midi2"), true, "a save leaves it where it is")
  for _, path in ipairs({ "parts/Bass/lanes/Notes", "parts/Bass/lanes/../lanes/Old", "parts/Bass/lanes/Old/takes" }) do
    eq(pcall(api.lane_adopt, bass, path), false, "only a listed lane folder is read: " .. path)
  end
  T.keys(":cfix<CR>")
  eq(#api.clip_list(bass), 2, "its clip is in the part")
  eq(#paw.qf.fed("orphans"), 0, "no problem is left")
  T.keys("u")
  eq(#api.clip_list(bass), 1, "u takes it back")
  eq(#paw.qf.fed("orphans"), 1, "the folder is in the list again")
  api.part_set(bass, "volume", -3)
  api.undo_checkpoint()
  T.keys(":wa<CR>")
  for _, file in ipairs({ "lane.json", "takes/1/take.json", "takes/1/line.midi2" }) do
    eq(T.exists(old .. "/" .. file), true, "and a save leaves " .. file .. " where it is")
  end
end)

test("a renamed part's folder moves, and a removed clip's file goes to unused/", function()
  local _, bass = song()
  local dir = folder("unused")
  paw.project.save(dir)
  api.part_set(bass, "name", "Low")
  local line = api.clip_list(bass)[1]
  api.undo_checkpoint()
  paw.project.save()
  eq(T.exists(dir .. "/parts/Low/lanes/Notes/takes/1/line.midi2"), true, "the folder has the new name")
  eq(T.exists(dir .. "/parts/Bass"), false, "the old folder is gone")
  eq(T.exists(dir .. "/unused/parts/Bass/lanes/Notes/takes/1/line.midi2"), false, "a moved file is not unused")
  api.clip_remove(line.id)
  api.undo_checkpoint()
  paw.project.save()
  eq(T.exists(dir .. "/parts/Low/lanes/Notes/takes/1/line.midi2"), false, "not in the part any more")
  eq(T.exists(dir .. "/unused/parts/Low/lanes/Notes/takes/1/line.midi2"), true, "kept in unused/")
  -- A file of the same name in unused/ already stays, and the next goes beside it.
  api.clip_add(bass, { name = "line", start = 0, length = 1, notes = { { start = 0, length = 1, pitch = 40 } } })
  api.undo_checkpoint()
  paw.project.save()
  api.clip_remove(api.clip_list(bass)[1].id)
  api.undo_checkpoint()
  paw.project.save()
  eq(T.exists(dir .. "/unused/parts/Low/lanes/Notes/takes/1/line-2.midi2"), true, "never over a file in unused/")
end)

test("a project folder opens from its project.toml and from the command line name", function()
  song()
  local dir = folder("open")
  paw.project.save(dir)
  api.project_new()
  paw.open(dir .. "/project.toml")
  paw.flush()
  eq(#api.part_list(), 2, "opened from project.toml")
  eq(api.project_get().path, dir .. "/project.toml", "its path")
end)

test("a :w of one part keeps the sends of the parts and the edit", function()
  T.start()
  local dir = folder("sends")
  os.execute("cp -r tests/render-gate/folders/mix-3-sends '" .. dir .. "'")
  T.keys(":e! " .. dir .. "<CR>")
  local lead = paw.part("Lead")
  eq(#lead:get().sends, 3, "the folder gives Lead three sends")
  paw.ui.focus("arrange")
  paw.cursor.set_part(lead)
  T.keys("<Space>dd")
  lead:devices()[1]:set("cutoff", 1200)
  api.undo_checkpoint()
  T.keys(":w<CR>")
  T.keys(":e! " .. dir .. "<CR>")
  lead = paw.part("Lead")
  eq(#lead:get().sends .. " " .. lead:devices()[1].params.cutoff, "3 1200", "opened again: the sends and the edit")
end)

test("a plugin's state is a file of its own beside devices.chain", function()
  fresh()
  local t = api.part_add({ name = "Lead" })
  local d = api.device_add(t, "synth")
  api.device_set(d, "state", "aGVsbG8=")
  api.undo_checkpoint()
  local dir = folder("state")
  paw.project.save(dir)
  eq(T.read_file(dir .. "/parts/Lead/1-synth.state"), "hello", "the state's bytes")
  eq(
    T.read_file(dir .. "/parts/Lead/devices.chain"):find('state="1-synth.state"', 1, true) ~= nil,
    true,
    "named in devices.chain"
  )
  api.project_new()
  api.project_load(dir)
  local again = folder("state-again")
  paw.project.save(again)
  eq(T.read_file(again .. "/parts/Lead/1-synth.state"), "hello", "read back and written again")
end)

test(
  ":w in the piano roll writes the clip's file and what it needs, :ls shows each file, :wa writes them all",
  function()
    local _, bass, riff = song()
    local dir = folder("buffers")
    paw.project.save(dir)
    paw.flush()
    -- Two edits: a note of the riff, and the bass part's volume.
    api.clip_note_set(riff, 1, { velocity = 50 })
    api.part_set(bass, "volume", -10)
    api.undo_checkpoint()
    paw.ui.views:get("pianoroll"):edit(paw.clip(riff))
    paw.flush()
    T.keys(":ls<CR>")
    local files = {}
    for _, f in ipairs(api.project_files()) do
      files[f.path] = f.modified
    end
    eq(files["parts/Keys/lanes/Notes/takes/1/riff.midi2"], true, "the clip differs from the disk")
    eq(files["parts/Bass/devices.chain"], true, "the bass part too")
    eq(files["parts/Keys/devices.chain"], false, "the chain does not")
    T.keys("<Esc>:w<CR>")
    eq(
      paw.ui.message.text,
      "wrote riff.midi2; Bass has changes that are not saved: `:wa` saves it",
      "only the clip's file (its part.json and project.toml did not change), and the part that is not saved"
    )
    files = {}
    for _, f in ipairs(api.project_files()) do
      files[f.path] = f.modified
    end
    eq(files["parts/Keys/lanes/Notes/takes/1/riff.midi2"], false, "written")
    eq(files["parts/Bass/devices.chain"], true, "the bass part is still to write")
    eq(api.project_get().modified, true, "the project still has a change that is not saved")
    T.keys(":wa<CR>")
    eq(api.project_get().modified, false, "all saved")
    -- Undo of the volume makes the bass part's file differ again, and redo
    -- makes it the same as the disk.
    api.undo()
    paw.flush()
    files = {}
    for _, f in ipairs(api.project_files()) do
      files[f.path] = f.modified
    end
    eq(files["parts/Bass/devices.chain"], true, "undone: differs from the disk")
    api.redo()
    files = {}
    for _, f in ipairs(api.project_files()) do
      files[f.path] = f.modified
    end
    eq(files["parts/Bass/devices.chain"], false, "redone: as on the disk")
  end
)

test(":w in the piano roll of one part leaves each other part as it was saved until :wa", function()
  fresh()
  local horns = api.part_add({ name = "Horns" })
  local tuba = api.part_add({ name = "Tuba" })
  local riff =
    api.clip_add(api.part_add({ name = "Tromb" }), { name = "riff", start = 0, length = 4, notes = notes(0) })
  api.undo_checkpoint()
  local dir = folder("closed")
  paw.project.save(dir)
  api.clip_add(horns, { name = "h1", start = 4, length = 4, notes = notes(1) })
  api.clip_add(tuba, { name = "low", start = 0, length = 4, notes = notes(2) })
  api.clip_note_set(riff, 1, { velocity = 50 })
  api.undo_checkpoint()
  paw.ui.views:get("pianoroll"):edit(paw.clip(riff))
  paw.flush()
  local function clips_on_disk()
    local out = {}
    for _, part in ipairs(api.project_read(dir).parts) do
      out[part.name] = #part.clips
    end
    return out
  end
  T.keys(":w<CR>")
  eq(
    paw.ui.message.text,
    "wrote riff.midi2; 2 parts have changes that are not saved: `:wa` saves them",
    ":w counts the parts"
  )
  eq(T.exists(dir .. "/parts/Horns/lanes/Notes/takes/1/h1.midi2"), false, "no file of Horns is written")
  eq(clips_on_disk(), { Horns = 0, Tromb = 1, Tuba = 0 }, "the folder opens with Horns and Tuba as they were saved")
  local quits, real = 0, api.quit
  api.quit = function() quits = quits + 1 end
  T.after(function() api.quit = real end)
  T.keys(":q<CR>:q<CR>")
  eq(quits, 0, ":q closes the piano roll, and in the last window it refuses")
  eq(
    T.last_message(),
    "2 parts have changes that are not saved (Horns, Tuba): `:wa` saves them, `:q!` quits without them",
    ":q names the parts"
  )
  T.keys(":wa<CR>")
  eq(clips_on_disk(), { Horns = 1, Tromb = 1, Tuba = 1 }, ":wa writes them")
  T.keys(":q<CR>")
  eq(quits, 1, ":q quits")
end)

test("a clip file from outside is referred to until its first edit, which makes a copy that undo takes back", function()
  fresh()
  local lib = folder("library")
  os.execute("mkdir -p '" .. lib .. "'")
  api.midi2_write(lib .. "/riff.midi2", { notes = notes(0), length = 4 })
  local t = paw.add_part({ name = "Keys" })
  paw.cursor.set_part(t)
  paw.cursor.beat = 4
  T.keys(":import " .. lib .. "/riff.midi2<CR>")
  local clip = t:clips()[1]
  eq(clip.start, 4, "at the cursor")
  eq(clip.length, 4, "the file's length")
  eq(api.clip_get(clip.id).source, lib .. "/riff.midi2", "it refers to the file")
  eq(#api.clip_notes(clip.id), 3, "its notes")
  local dir = folder("refers")
  paw.project.save(dir)
  eq(T.exists(dir .. "/parts/Keys/lanes/Notes/takes/1/riff.midi2"), false, "no copy in the folder")
  eq(
    T.read_file(dir .. "/parts/Keys/lanes/Notes/takes/1/take.json"):find(lib .. "/riff.midi2", 1, true) ~= nil,
    true,
    "the take's take.json names the file"
  )
  api.project_load(dir)
  paw.flush()
  clip = paw.parts()[1]:clips()[1]
  eq(api.clip_get(clip.id).source, lib .. "/riff.midi2", "still referred to after opening")
  -- The first edit.
  local copied = 0
  local id = paw.on("clip.copied", function() copied = copied + 1 end)
  T.after(function() paw.off(id) end)
  api.clip_note_set(clip.id, 1, { pitch = 61 })
  api.undo_checkpoint()
  paw.flush()
  eq(paw.ui.message.text, "riff is now this project's own copy (was " .. lib .. "/riff.midi2)", "said once")
  eq(api.clip_get(clip.id).source, nil, "its own")
  eq(api.clip_get(clip.id).origin, lib .. "/riff.midi2", "it remembers where it came from")
  eq(api.midi2_read(lib .. "/riff.midi2").notes[1].pitch, 60, "the library's file did not change")
  api.clip_note_set(clip.id, 2, { pitch = 65 })
  api.undo_checkpoint()
  paw.flush()
  eq(copied, 1, "not said again")
  api.undo()
  api.undo()
  eq(api.clip_get(clip.id).source, lib .. "/riff.midi2", "undo returns to the reference")
  api.redo()
  paw.project.save()
  eq(T.exists(dir .. "/parts/Keys/lanes/Notes/takes/1/riff.midi2"), true, "the copy is in the folder")
end)

test(":collect makes every clip from outside the project's own", function()
  fresh()
  local lib = folder("library2")
  os.execute("mkdir -p '" .. lib .. "'")
  api.midi2_write(lib .. "/hook.midi2", { notes = notes(0), length = 2 })
  local t = paw.add_part({ name = "Keys" })
  t:add_clip({ file = lib .. "/hook.midi2", start = 0 })
  local dir = folder("collect")
  paw.project.save(dir)
  T.keys(":collect<CR>")
  eq(
    paw.ui.message.text,
    "1 clip and 0 sound files are now the project's own; `:w` writes them into its folder",
    "said"
  )
  T.keys(":wa<CR>")
  eq(T.exists(dir .. "/parts/Keys/lanes/Notes/takes/1/hook.midi2"), true, "copied in")
  eq(api.clip_get(t:clips()[1].id).origin, lib .. "/hook.midi2", "where it came from")
end)

test("a MIDI 1.0 file written, opened and written again is the same file", function()
  fresh()
  local t = paw.add_part({ name = "Keys" })
  t:add_clip({
    start = 0,
    length = 4,
    notes = notes(0),
    controls = { { start = 1, type = "cc", number = 64, value = 1 } },
  })
  local a, b = T.scratch .. "/same-a.mid", T.scratch .. "/same-b.mid"
  -- A MIDI file opened names the project after itself: the same name.
  api.project_set("name", "same-a")
  paw.midifile.export(a, {})
  paw.midifile.open(a)
  paw.midifile.export(b, {})
  local x, y = T.read_file(a), T.read_file(b)
  if x ~= y then
    local i = 1
    while x:byte(i) == y:byte(i) do
      i = i + 1
    end
    error(string.format("differ at byte %d of %d/%d: %q vs %q", i, #x, #y, x:sub(i - 8, i + 24), y:sub(i - 8, i + 24)))
  end
end)

--- Write `text` to `path` as an editor does: beside it, then renamed over it.
--- The text of the `devices.chain` of a part with the fader of its head
--- at `db`.
local function with_gain(text, db) return (text:gsub("\n(strip #%d+)[^\n]*", "\n%1 gain=" .. db .. "dB", 1)) end

local function save_outside(path, text)
  T.write_file(path .. ".swp", text)
  os.rename(path .. ".swp", path)
end

--- Let the clock move until paw has seen a change made outside it.
local function wait_for_change()
  T.advance_until(function() return #api.project_changed_files() > 0 end, "the change outside paw to be seen", 3000)
  paw.flush()
end

test("a file changed outside paw is asked about after the next key, read again as one undo step", function()
  local _, bass = song()
  local dir = folder("watch")
  paw.project.save(dir)
  advance(400)
  eq(#api.project_changed_files(), 0, "paw's own save is not a change from outside")
  local path = dir .. "/parts/Bass/devices.chain"
  local text = T.read_file(path)
  save_outside(path, with_gain(text, -12))
  wait_for_change()
  eq(api.project_changed_files()[1], "parts/Bass/devices.chain", "the change is seen")
  T.input("j")
  eq(
    require("paw.views.cmdline").state().prompt:match("^1 file changed outside paw") ~= nil,
    true,
    "asked after the next key"
  )
  T.keys("y")
  eq(api.part_get(bass).volume, -12, "read again")
  eq(api.project_get().modified, false, "as on the disk")
  eq(#api.project_changed_files(), 0, "acted on")
  api.undo()
  eq(api.part_get(bass).volume, 0, "one undo step")
end)

test("on_external_change keep says so once and the next save writes over the file", function()
  local _, bass = song()
  local dir = folder("keep")
  paw.project.save(dir)
  paw.opt.on_external_change = "keep"
  T.after(function() paw.opt.on_external_change = "ask" end)
  local path = dir .. "/parts/Bass/devices.chain"
  local text = T.read_file(path)
  save_outside(path, with_gain(text, -12))
  wait_for_change()
  T.input("j")
  eq(
    paw.ui.message.text:match("^kept paw.s version: 1 file changed outside paw") ~= nil,
    true,
    "said: " .. tostring(paw.ui.message.text) .. tostring(paw.external)
  )
  eq(api.part_get(bass).volume, 0, "paw's version")
  T.keys(":wa<CR>")
  eq(T.read_file(path), text, "written over")
  paw.opt.on_external_change = "ask"
end)

test("coming back to paw (the terminal's or the window's focus) asks at once about files changed outside it", function()
  local _, bass = song()
  local dir = folder("focus")
  paw.project.save(dir)
  local path = dir .. "/parts/Bass/devices.chain"
  paw._kernel.focus(false)
  save_outside(path, with_gain(T.read_file(path), -12))
  wait_for_change()
  eq(paw.external.asking(), false, "nothing asked while paw does not have the focus")
  paw._kernel.focus(true)
  eq(
    require("paw.views.cmdline").state().prompt:match("^1 file changed outside paw") ~= nil,
    true,
    "asked when paw gets the focus"
  )
  T.keys("y")
  eq(api.part_get(bass).volume, -12, "the first key answers")
  -- The window says the same through its action.
  save_outside(path, with_gain(T.read_file(path), -6))
  wait_for_change()
  paw.frontend.act.focus(true)
  T.keys("y")
  eq(api.part_get(bass).volume, -6, "the window's focus asks too")
end)

--- The question that the command line asks now, or "".
local function prompt()
  local state = require("paw.views.cmdline").state()
  return state and state.prompt or ""
end

local REFUSED = "nothing is saved: parts/Bass/devices.chain changed outside paw. `:wa!` writes over it, `:e!` reads it"

--- How often a message since `mark` starts with `text`.
local function said(mark, text)
  local count = 0
  for _, message in ipairs(T.messages_since(mark)) do
    if message.text:sub(1, #text) == text then count = count + 1 end
  end
  return count
end

--- Every file of a folder but the safety files of an open project, by its
--- path in it.
local function files_in(dir)
  local out = {}
  local function walk(at)
    for _, entry in ipairs(api.read_dir(dir .. at)) do
      local path = at .. "/" .. entry.name
      if entry.is_dir then
        walk(path)
      else
        out[path] = T.read_file(dir .. path)
      end
    end
  end
  walk("")
  return out
end

--- A saved song with a change of each part that is not saved, and
--- `devices.chain` of the Bass written outside paw just now: no clock moved,
--- so paw's watch of the files has not seen it. Gives the folder, the file
--- and its text from outside.
local function changed_unseen(name)
  local keys, bass = song()
  local dir = folder(name)
  paw.project.save(dir)
  api.part_set(keys, "pan", -0.5)
  api.part_set(bass, "pan", 0.5)
  api.undo_checkpoint()
  paw.flush()
  local path = dir .. "/parts/Bass/devices.chain"
  local outside = with_gain(T.read_file(path), -12)
  save_outside(path, outside)
  eq(#api.project_changed_files(), 0, "the watch has not seen the change")
  return dir, path, outside
end

local function count_quits(run)
  local quits, real = 0, api.quit
  api.quit = function() quits = quits + 1 end
  local ok, err = pcall(run)
  api.quit = real
  if not ok then error(err, 0) end
  return quits
end

test(
  "no save writes over a file that changed outside paw unseen: it writes nothing, says so, and does not quit",
  function()
    for _, keys in ipairs({ ":w<CR>", ":wa<CR>", ":wq<CR>", ":x<CR>", "ZZ", ":wqa<CR>" }) do
      local dir = changed_unseen("refused")
      local before = files_in(dir)
      local mark = T.message_mark()
      T.expect_error("nothing is saved")
      eq(count_quits(function() T.input(keys, { one_turn = true }) end), 0, keys .. ": paw stays")
      eq(files_in(dir), before, keys .. ": no file of the project is written")
      eq(said(mark, REFUSED), 1, keys .. ": it says why and the ways out")
      eq(api.project_get().modified, true, keys .. ": the changes wait to be saved")
    end
  end
)

test("the ! of a save writes over a file that changed outside paw, and says so", function()
  for keys, quits in pairs({ [":w!<CR>"] = 0, [":wa!<CR>"] = 0, [":wq!<CR>"] = 1, [":wqa!<CR>"] = 1 }) do
    local _, path, outside = changed_unseen("forced")
    local mark = T.message_mark()
    eq(count_quits(function() T.input(keys, { one_turn = true }) end), quits, keys .. ": the quits")
    eq(T.read_file(path) ~= outside, true, keys .. ": the file is written over")
    eq(
      said(mark, "the save wrote over 1 file changed outside paw (parts/Bass/devices.chain)"),
      1,
      keys .. ": it names the file"
    )
    eq(api.project_get().modified, false, keys .. ": the project is saved")
  end
end)

test(":e! after a refused save reads the version from outside", function()
  changed_unseen("read")
  T.expect_error("nothing is saved")
  T.input(":w<CR>")
  T.input(":e!<CR>")
  eq(paw.parts()[2].volume, -12, "the volume from outside")
  T.input(":w<CR>")
  eq(api.project_get().modified, false, "and the next save writes")
end)

test("a :w in the devices view writes no file of the part when one changed outside paw, and :w! writes them", function()
  local dir, path, outside = changed_unseen("buffer")
  paw.cursor.set_part(paw.parts()[2].id)
  T.input(":e devices<CR>")
  local before = files_in(dir)
  local mark = T.message_mark()
  T.input(":w<CR>")
  eq(files_in(dir), before, "nothing is written")
  eq(said(mark, (REFUSED:gsub(":wa!", ":w!"))), 1, "the way out is the same command with !")
  T.input(":w!<CR>")
  eq(T.read_file(path) ~= outside, true, "written over")
end)

test("a file kept as paw has it is written over by the next save, and a later change is not", function()
  local _, path, outside = changed_unseen("kept")
  wait_for_change()
  T.input("j")
  T.input("n")
  T.input(":w<CR>")
  local saved = T.read_file(path)
  eq(saved ~= outside, true, "the save writes with no second question")
  api.part_set(paw.parts()[2].id, "pan", 0.25)
  save_outside(path, outside)
  local mark = T.message_mark()
  T.expect_error("nothing is saved")
  T.input(":w<CR>")
  eq(said(mark, REFUSED), 1, "the next change from outside is refused again")
  eq(T.read_file(path), outside, "and stays")
end)

for _, key in ipairs({ "<Esc>", "<C-c>", "j", "<A-:>w<CR>", ":w<CR>" }) do
  test("a key that is no answer to the question about changed files decides nothing: " .. key, function()
    local _, path, outside = changed_unseen("undecided")
    wait_for_change()
    T.input("j")
    eq(prompt():match("^1 file changed outside paw") ~= nil, true, "the question shows")
    local mark = T.message_mark()
    T.expect_error("nothing is saved")
    T.input(key, { one_turn = true })
    eq(
      said(mark, "nothing is decided: 1 file changed outside paw (parts/Bass/devices.chain). No save writes over them"),
      1,
      "it says that nothing is decided"
    )
    T.input("j")
    T.input("k")
    eq(prompt(), "", "the question does not come back with each key")
    mark = T.message_mark()
    T.input(":w<CR>")
    eq(said(mark, REFUSED), 1, "the next save is refused, with the ways out")
    eq(T.read_file(path), outside, "the version from outside stays")
  end)
end

test(
  "the question about changed files that got no answer shows again at the focus and when another file changes",
  function()
    local dir = changed_unseen("again")
    local asks = "^1 file changed outside paw"
    local focus = { { kind = "focus_gained" } }
    wait_for_change()
    T.input(focus)
    eq(prompt():match(asks) ~= nil, true, "asked at the focus")
    T.input("<Esc>")
    eq(prompt(), "", "closed, also for the change that waited for the next key to ask")
    T.input(focus)
    eq(prompt():match(asks) ~= nil, true, "asked again at the next focus")
    T.input("<Esc>")
    local other = dir .. "/parts/Keys/devices.chain"
    save_outside(other, with_gain(T.read_file(other), -12))
    T.advance(1000)
    T.input("j")
    eq(prompt():match("^2 files changed outside paw") ~= nil, true, "asked about the files when another one changes")
  end
)

test("n to the question says that a save leaves the files of a part that is left out", function()
  song()
  local dir = folder("left-out")
  paw.project.save(dir)
  local broken, line = dir .. "/parts/Bass/part.json", dir .. "/parts/Keys/devices.chain"
  local whole = T.read_file(broken)
  T.write_file(broken, whole:sub(1, #whole / 2))
  paw.project.load(dir, { without_broken = true })
  eq(#paw.parts(), 1, "Bass is left out")
  T.advance(1000)
  for _, case in ipairs({
    { files = { broken }, want = "leaves them alone" },
    {
      files = { broken, line },
      want = "writes over parts/Keys/devices.chain, leaves parts/Bass/part.json alone",
    },
  }) do
    for _, file in ipairs(case.files) do
      save_outside(file, file == broken and whole or with_gain(T.read_file(file), -12))
    end
    T.advance(1000)
    eq(#api.project_changed_files(), #case.files, "the changes are seen")
    T.input("j")
    local mark = T.message_mark()
    T.input("<Esc>")
    local undecided = T.messages_since(mark)[1].text
    local writes = #case.files > 1 and ", `:wa!` writes paw's version over parts/Keys/devices.chain" or ""
    eq(undecided:match("No save writes over them: (.*)%. paw asks"), "`:e!` reads them" .. writes, undecided)
    T.input({ { kind = "focus_gained" } })
    mark = T.message_mark()
    T.input("n")
    local last = T.messages_since(mark)[1].text
    eq(last:match("the next save (.*), `:e!` reads them$"), case.want, last)
    T.input(":wa<CR>")
    eq(T.read_file(broken), whole, "the save leaves the file of Bass")
  end
end)

test("n to the question says that a save moves the file of a removed clip to unused/", function()
  local _, bass = song()
  local dir = folder("removed-clip")
  paw.project.save(dir)
  local clip = paw.part(bass):clips()[1]
  local rel
  for _, file in ipairs(api.project_files()) do
    if file.clip == clip.id then rel = file.path end
  end
  api.clip_remove(clip.id)
  api.undo_checkpoint()
  local outside = T.read_file(dir .. "/" .. rel) .. "\0"
  T.advance(1000)
  save_outside(dir .. "/" .. rel, outside)
  T.advance(1000)
  T.input("j")
  local mark = T.message_mark()
  T.input("n")
  local last = T.messages_since(mark)[1].text
  eq(last:match("the next save (.*), `:e!` reads them$"), "moves them to unused/", last)
  T.input(":w<CR>")
  eq(T.exists(dir .. "/" .. rel), false, "the file left its place")
  eq(T.read_file(dir .. "/unused/" .. rel), outside, "and is in unused/ as the other program left it")
end)

test("with on_external_change keep a save writes over a change that paw has not seen, and says so", function()
  local _, path, outside = changed_unseen("option")
  paw.opt.on_external_change = "keep"
  T.after(function() paw.opt.on_external_change = "ask" end)
  local mark = T.message_mark()
  T.input(":w<CR>")
  eq(T.read_file(path) ~= outside, true, "written over")
  eq(said(mark, "the save wrote over 1 file changed outside paw"), 1, "said once")
end)

test("an autosave writes its safety copy and leaves a file that changed outside paw as it is", function()
  local dir = changed_unseen("autosave")
  local before = files_in(dir)
  local place, every = paw.autosave.dir, paw.opt.autosave
  T.after(function()
    paw.autosave.dir, paw.opt.autosave = place, every
  end)
  paw.autosave.dir = T.scratch .. "/recovery-outside"
  paw.opt.autosave = 1
  api.part_set(paw.parts()[1].id, "pan", 0.25)
  api.undo_checkpoint()
  local copy = paw.autosave.file()
  T.advance_until(function() return os.rename(copy, copy) ~= nil end, "the safety copy", 5000)
  eq(files_in(dir), before, "no file of the project is written")
  eq(api.project_get().modified, true, "the changes wait to be saved")
end)

test("a file written again outside paw with the same bytes, or removed, stops no save", function()
  for _, how in ipairs({ "same", "removed" }) do
    local _, path = changed_unseen(how)
    paw.project.write(nil, true)
    api.part_set(paw.parts()[2].id, "pan", 0.25)
    if how == "same" then
      save_outside(path, T.read_file(path))
    else
      os.remove(path)
    end
    T.input(":w<CR>")
    eq(api.project_get().modified, false, how .. ": saved")
    eq(T.read_file(path) ~= nil, true, how .. ": the file is there")
  end
end)

test("the question about files changed outside paw takes no key that was typed before it showed", function()
  local question = "^1 file changed outside paw"
  local focus = { kind = "focus_gained" }
  for _, case in ipairs({
    { typed = { focus, "y", "y" } },
    { typed = { focus }, late = { "y", "y" } },
    { typed = { focus }, late = { "<CR>" } },
    { typed = { focus }, late = { ":", "w", "<CR>" }, refused = true },
    { typed = { "y", "y" } },
    { typed = { ":", "w", "<CR>" }, refused = true },
    { typed = { ":", "w", "<CR>" }, refused = true, slow = true },
    { typed = { ":", "w" }, late = { "<CR>" }, refused = true },
    { typed = { ":", "log dump", "<CR>" } },
    { typed = { "j" }, cursor = "Bass" },
  }) do
    local _, bass = song()
    local dir = folder("unseen")
    paw.project.save(dir)
    api.part_set(bass, "pan", 0.5)
    paw.flush()
    local path = dir .. "/parts/Bass/devices.chain"
    local outside = with_gain(T.read_file(path), -12)
    save_outside(path, outside)
    wait_for_change()
    local words = {}
    for _, keys in ipairs({ case.typed, case.late or {} }) do
      for _, key in ipairs(keys) do
        words[#words + 1] = key.kind or key
      end
    end
    local what = table.concat(words, " ")
      .. (case.late and ", the last " .. #case.late .. " late" or "")
      .. (case.slow and ", one in each turn" or "")
    local listener
    if case.late then
      listener = paw.on(case.typed[1] == focus and "ui.focus" or "key.pre", function(event)
        if event.key and event.key ~= "w" then return end
        paw.off(listener)
        api.input_send(case.late)
      end)
    end
    local mark = T.message_mark()
    if case.refused then T.expect_error("nothing is saved") end
    T.input(case.typed, { one_turn = not case.slow })
    T.input({}, { one_turn = true })
    eq(prompt():match(question) ~= nil, true, what .. ": the question shows")
    eq(said(mark, REFUSED) == 1, case.refused == true, what .. ": only a save is refused")
    eq(T.read_file(path), outside, what .. ": the version from outside stays")
    eq(api.part_get(bass).volume, 0, what .. ": nothing is read again")
    eq(api.part_get(bass).pan, 0.5, what .. ": the change that is not saved stays")
    eq(api.project_get().modified, true, what .. ": nothing is saved")
    eq(paw.cursor.part().name, case.cursor or "Keys", what .. ": the cursor")
    T.input("n")
    eq(prompt(), "", what .. ": a key typed after the question showed answers it")
  end
end)

--- A project saved as a folder, with an armed part on the test input's
--- channel 1 and an armed synth on the MIDI port `Keys A`, at 240 bpm: a
--- beat is a quarter of a second.
local function studio_folder(name)
  fresh()
  api.engine_restart({
    test_input = { frequency = 440, level = -12, channels = 2 },
    test_midi = { "Keys A" },
  })
  T.after(function() api.engine_restart({}) end)
  T.keys("<Esc><Esc>")
  paw.ui.focus("arrange")
  paw.project.tempo = 240
  T.keys("o")
  T.keys("grnMic<CR>")
  T.keys("Isignal 1<CR>")
  T.keys("r")
  T.keys("o")
  T.keys("grnKeys<CR>")
  T.keys("aSynth<CR>")
  T.keys("IKeys A<CR>")
  T.keys("r")
  local dir = folder(name)
  paw.project.save(dir)
  return dir
end

--- Record from the cursor until the playhead is at `beat`, `rounds` times
--- round the loop, with a note on the keyboard, and stop with the keys.
local function take(beat, rounds)
  advance(1000)
  T.keys("<Esc>")
  eq(prompt(), "", "no question before the take")
  T.keys("R")
  T.until_(function() return paw.transport.recording and paw.transport.playing end, "the recording")
  paw.midi.inject({ type = "note_on", pitch = 60, velocity = 100, port = "Keys A", channel = 1 })
  T.until_beat(beat, rounds)
  paw.midi.inject({ type = "note_off", pitch = 60, port = "Keys A", channel = 1 })
  T.keys("<leader><Space>")
  T.until_recorded()
end

test(
  "takes of audio and MIDI round a loop and in a punch, then Esc, <leader><Space> and :w, ask nothing about files changed outside paw",
  function()
    studio_folder("takes")
    T.keys("3|")
    take(9, 0)
    T.keys(":w<CR>")
    T.keys("5|")
    T.keys("gl1W")
    take(16.8, 2)
    T.keys("gL")
    T.keys(":punch 6 6<CR>")
    T.after(function() paw.cmd("punch", { "off" }) end)
    T.keys("6|")
    take(21.5, 0)
    T.keys("<Esc>")
    T.keys("<leader><Space>")
    T.until_beat(paw.transport.position + 1)
    T.keys("<leader><Space>")
    T.keys(":w<CR>")
    advance(1000)
    T.keys("<Esc>")
    eq(prompt(), "", "no question after the takes and the save")
    eq(table.concat(api.project_changed_files(), ", "), "", "paw's own files are not changes from outside")
  end
)

test("a file changed outside paw while a take records is asked about once, after the transport stops", function()
  local dir = studio_folder("held")
  T.keys("5|")
  T.keys("R")
  T.until_(function() return paw.transport.recording and paw.transport.playing end, "the recording")
  local path = dir .. "/parts/Keys/devices.chain"
  save_outside(path, with_gain(T.read_file(path), -12))
  T.until_beat(paw.transport.position + 4)
  T.keys("j")
  eq(prompt(), "", "nothing asked while the take records")
  eq(#api.project_changed_files(), 0, "the change waits for the stop")
  eq(paw.transport.recording, true, "the key did not end the take")
  T.keys("<leader><Space>")
  T.until_recorded()
  wait_for_change()
  T.input("j")
  eq(prompt():match("^1 file changed outside paw") ~= nil, true, "asked after the stop: " .. prompt())
  T.keys("n")
  advance(1000)
  T.keys("<Esc>")
  eq(prompt(), "", "asked once")
end)

--- A WAV file of half a second at a steady `level`, written as an editor
--- writes it: beside the path, then renamed over it.
local function steady(path, level)
  local samples = {}
  for i = 1, 24000 do
    samples[i] = level
  end
  T.write_wav(path .. ".swp", samples)
  os.rename(path .. ".swp", path)
end

--- The loudest point of the waveform of the clip `id`.
local function loudest(id)
  local top = 0
  for _, point in ipairs(api.clip_peaks(id, 8)) do
    top = math.max(top, point[2])
  end
  return top
end

--- What paw said since the message `from`, as one text.
local function said_since(from)
  local out = {}
  for i = from + 1, #paw.ui.messages() do
    out[#out + 1] = paw.ui.messages()[i].text
  end
  return table.concat(out, " | ")
end

--- A project folder whose clip plays `stems/kick.wav` at 0.25, relinked
--- there from `media/kick.wav` and saved, with its waveform made. Gives
--- the folder, the part and the clip.
local function stems_project()
  fresh()
  local dir = folder("stems")
  os.execute("mkdir -p '" .. dir .. "/media' '" .. dir .. "/stems' '" .. dir .. "/bounces'")
  local drums = api.part_add({ name = "Drums" })
  steady(dir .. "/media/kick.wav", 0.25)
  local clip = api.clip_add(drums, { file = dir .. "/media/kick.wav", start = 0, length = 1 })
  paw.project.save(dir)
  steady(dir .. "/stems/kick.wav", 0.25)
  advance(1000)
  T.keys(":media.relink " .. dir .. "/media/kick.wav " .. dir .. "/stems/kick.wav<CR>")
  eq(api.clip_get(clip).file, dir .. "/stems/kick.wav", "relinked")
  T.keys(":w<CR>")
  advance(1000)
  eq(table.concat(api.project_changed_files(), ", "), "", "the relink and the save change no file")
  T.until_(function() return loudest(clip) > 0.2 end, "the waveform of the old sound")
  return dir, drums, clip
end

local READ_AGAIN = "stems/kick.wav changed outside paw: read again"

--- How loud the engine plays the part `id`: its level in the first block
--- that sounds, as the song plays from its start.
local function engine_level(id)
  local part
  for _, p in ipairs(paw.parts()) do
    if p.id == id then part = p end
  end
  paw.transport.position = 0
  paw.transport.play()
  local heard = 0
  T.until_(function()
    heard = T.level(part)
    return heard > 0.1
  end, "the engine to play the part")
  T.stop()
  return heard
end

test(
  "a sound file that a clip plays from outside media/ is read again without a question, and plays the new sound",
  function()
    local dir, drums, clip = stems_project()
    local from = #paw.ui.messages()
    steady(dir .. "/stems/kick.wav", 0.5)
    T.advance_until(function() return loudest(clip) > 0.4 end, "the waveform of the new sound", 3000)
    T.keys("j")
    eq(prompt(), "", "no question")
    eq(said_since(from), READ_AGAIN, "said once")
    T.near(T.render({ tail = 0, bits = 16 }).peak, 0.5, 0.002, "a render plays the new sound")
    T.near(engine_level(drums), 0.5, 0.01, "the engine plays the new sound")
  end
)

test("the sound file of a frozen part is read again when it changes, and the part plays the new sound", function()
  fresh()
  local dir = folder("frozen")
  os.execute("mkdir -p '" .. dir .. "/stems'")
  local bus = api.part_add({ name = "Bus" })
  steady(dir .. "/stems/bus.wav", 0.25)
  api.clip_add(bus, { start = 0, length = 4, notes = { { pitch = 60, start = 0, length = 1 } } })
  paw.freeze.freeze(bus, { wait = true })
  api.clip_set(api.clip_list(bus)[1].id, { file = dir .. "/stems/bus.wav" })
  paw.project.save(dir)
  advance(1000)
  T.near(engine_level(bus), 0.25, 0.01, "the engine plays the frozen file")
  local from = #paw.ui.messages()
  steady(dir .. "/stems/bus.wav", 0.5)
  T.advance_until(function() return said_since(from) ~= "" end, "paw to read the file again", 3000)
  eq(said_since(from), "stems/bus.wav changed outside paw: read again", "said once")
  T.near(engine_level(bus), 0.5, 0.01, "the engine plays the new sound")
end)

test("a sound file changed while the song plays is read again once, after the transport stops", function()
  local dir, _, clip = stems_project()
  local from = #paw.ui.messages()
  T.keys("<leader><Space>")
  T.until_(function() return paw.transport.playing end, "the song to play")
  steady(dir .. "/stems/kick.wav", 0.5)
  advance(1000)
  eq(said_since(from), "", "nothing said while the song plays")
  eq(loudest(clip) < 0.3, true, "the old sound while the song plays")
  T.keys("<leader><Space>")
  T.advance_until(function() return loudest(clip) > 0.4 end, "the waveform of the new sound", 3000)
  advance(1000)
  T.keys("j")
  eq(prompt(), "", "no question")
  eq(said_since(from):find(READ_AGAIN, 1, true) ~= nil, true, "said: " .. said_since(from))
  eq(select(2, said_since(from):gsub("changed outside paw", "")), 1, "said once: " .. said_since(from))
end)

test("a long sound file that changes while it is decoded is read again and plays the new sound", function()
  fresh()
  local dir = folder("long")
  os.execute("mkdir -p '" .. dir .. "/stems'")
  local drums = api.part_add({ name = "Drums" })
  local path = T.steady_wav(dir .. "/stems/long.wav", 30, 0.25)
  local clip = api.clip_add(drums, { file = path, start = 0 })
  paw.project.save(dir)
  T.steady_wav(path, 30, 0.5)
  T.advance_until(function() return loudest(clip) > 0.4 end, "the waveform of the new sound", 3000)
  T.near(engine_level(drums), 0.5, 0.01, "the engine plays the new sound")
end)

test("two armed parts of one name record a take each, into two files", function()
  studio_folder("twins")
  T.keys("o")
  T.keys("grnMic<CR>")
  T.keys("Isignal 1<CR>")
  T.keys("r")
  T.keys("3|")
  take(9, 0)
  local files = {}
  for _, id in ipairs(api.part_list()) do
    local part = api.part_get(id)
    if part.name == "Mic" then
      local clips = api.clip_list(id)
      eq(#clips, 1, "a take on each Mic")
      files[#files + 1] = clips[1].file
    end
  end
  eq(#files, 2, "two parts are named Mic")
  eq(files[1] ~= files[2], true, "two files: " .. table.concat(files, ", "))
end)

test("a sound file that no clip plays any more after a relink is not watched", function()
  local dir, _, clip = stems_project()
  steady(dir .. "/bounces/kick.wav", 0.25)
  advance(1000)
  T.keys(":media.relink " .. dir .. "/stems/kick.wav " .. dir .. "/bounces/kick.wav<CR>")
  eq(api.clip_get(clip).file, dir .. "/bounces/kick.wav", "relinked away")
  local from = #paw.ui.messages()
  steady(dir .. "/stems/kick.wav", 0.75)
  advance(1000)
  T.keys("j")
  eq(prompt(), "", "no question")
  eq(said_since(from):find("stems/kick.wav", 1, true), nil, "nothing said of the old file: " .. said_since(from))
  eq(table.concat(api.project_changed_files(), ", "), "", "no change is seen")
end)

test("a clip file that paw writes into the project folder is not a change from outside", function()
  song()
  local dir = folder("midi2")
  paw.project.save(dir)
  advance(1000)
  api.midi2_write(dir .. "/riff.midi2", { notes = { { pitch = 60, start = 0, length = 1 } }, length = 4 })
  advance(1000)
  eq(table.concat(api.project_changed_files(), ", "), "", "the clip file is paw's")
end)

test("a file that a command of paw writes where the user points it is not a change from outside", function()
  song()
  local dir = folder("export-into")
  paw.project.save(dir)
  advance(1000)
  T.keys(":export media/song.mid<CR>")
  eq(T.exists(dir .. "/media/song.mid"), true, "the export is in media/")
  eq(paw.util.write_file(dir .. "/maps/strings.art.toml", "[map]\n"), nil, "no folder: " .. dir)
  api.fs_mkdir(dir .. "/maps")
  eq(paw.util.write_file(dir .. "/maps/strings.art.toml", "[map]\n"), true, "a map file")
  advance(1000)
  eq(table.concat(api.project_changed_files(), ", "), "", "both files are paw's")
end)

test(":export to a MIDI 1.0 file says what it rounded and what it left out", function()
  fresh()
  local t = paw.add_part({ name = "Keys" })
  t:add_clip({
    start = 0,
    length = 4,
    notes = { { start = 1 / 7, length = 1, pitch = 60 } },
    controls = {
      { start = 0, type = "cc", number = 1, value = 0.123 },
      { start = 1, type = "bend", key = 60, value = 0.5 },
    },
  })
  local path = T.scratch .. "/lost.mid"
  T.keys(":export " .. path .. "<CR>")
  eq(
    paw.ui.message.text,
    "exported 1 note to "
      .. path
      .. "; :copen lists what it leaves out: 1 warning, 2 notes "
      .. "(1 move of a controller of one note or of an RPN/NRPN: MIDI 1.0 has no event for it)",
    "said"
  )
  local texts = {}
  for i, e in ipairs(paw.qf.current().entries) do
    texts[i] = e.text
  end
  eq(texts, {
    "1 move of a controller of one note or of an RPN/NRPN: MIDI 1.0 has no event for it",
    "1 note time: rounded to a tick (960 to a beat)",
    "1 controller value: rounded to 7 bits",
  }, "each in the quickfix list, the warning first")
end)

test(":e of one JSON file says that a project opens as a folder, and opens nothing", function()
  song()
  local dir = folder("open-json")
  os.execute("mkdir -p '" .. dir .. "'")
  T.json_copy(dir .. "/old.json")
  paw.project.new()
  T.expect_error("is not a project folder")
  T.keys(":e " .. dir .. "/old.json<CR>")
  eq(
    paw.ui.message.text,
    dir
      .. "/old.json is not a project folder: paw opens a project as a folder, such as "
      .. dir
      .. "/old, and `paw.api.project_recover` opens a JSON copy of a project",
    "said"
  )
  eq(#paw.parts(), 0, "nothing opened")
end)

test("a JSON copy recovered under its old file name is saved by :w as a folder beside it, and says so", function()
  song()
  local dir = folder("from-json")
  os.execute("mkdir -p '" .. dir .. "'")
  local before = T.read_file(T.json_copy(dir .. "/old.json"))
  api.project_recover(dir .. "/old.json", { as_path = dir .. "/old.json" })
  T.keys(":w<CR>")
  eq(
    paw.ui.message.text,
    "a project is a folder: saved it in old/ (old.json stays as it was): " .. dir .. "/old/project.toml",
    "said"
  )
  eq(T.exists(dir .. "/old/parts/Keys/lanes/Notes/takes/1/riff.midi2"), true, "the folder has the clips")
  eq(T.read_file(dir .. "/old.json"), before, "the JSON file did not change")
  eq(api.project_get("path"), dir .. "/old/project.toml", "the project is the folder now")
  eq(api.project_get().modified, false, "and saved")
end)

--- A library to take parts from: a project folder with the part Lead (a
--- synth and a delay, a clip, a volume lane).
local function library()
  fresh()
  local lead = api.part_add({ name = "Lead" })
  api.device_add(lead, "synth", { params = { wave = 2 } })
  api.device_add(lead, "delay")
  api.clip_add(lead, { name = "hook", start = 0, length = 4, notes = notes(0) })
  api.lane_add(lead, { target = "volume", points = { { 0, -6 }, { 4, 0 } } })
  api.undo_checkpoint()
  local dir = folder("library")
  paw.project.save(dir)
  os.execute("mkdir -p '" .. dir .. "/chains/lead'")
  api.chain_write(lead, dir .. "/chains/lead/devices.json")
  return dir
end

--- Whether no two parts, clips or devices have one id.
local function ids_unique()
  local seen = {}
  local function new(id)
    if seen[id] then return false end
    seen[id] = true
    return true
  end
  for _, t in ipairs(paw.parts()) do
    if not new(t.id) then return false end
    for _, c in ipairs(t:clips()) do
      if not new(c.id) then return false end
    end
    for _, d in ipairs(t:devices()) do
      if not new(d.id) then return false end
    end
  end
  return true
end

test("the output and a send of a part from a folder outside are there after :w and :e!", function()
  local lib = library()
  T.start({ parts = { { name = "Bus" }, { name = "Hall" } }, checkpoint = true })
  local bus, hall = paw.part("Bus").id, paw.part("Hall").id
  local dir = folder("with-routes")
  paw.project.save(dir)
  T.keys(":import " .. lib .. "/parts/Lead<CR>")
  paw.cursor.set_part(paw.part("Lead"))
  T.keys(":part.output Bus<CR>:send Hall -7<CR>:w<CR>:e!<CR>")
  local lead = paw.part("Lead"):get()
  eq({ lead.output, lead.sends }, { bus, { { target = hall, level = -7 } } }, "the routes")
  eq(lead.source, lib .. "/parts/Lead", "it refers to the folder")
end)

test(
  "a part folder from outside is imported as a part that refers to it, and the first edit makes it the project's own",
  function()
    local lib = library()
    local before = T.read_file(lib .. "/parts/Lead/part.json")
    song()
    local dir = folder("with-lead")
    paw.project.save(dir)
    T.keys(":import " .. lib .. "/parts/Lead<CR>")
    eq(
      paw.ui.message.text,
      "imported the part “Lead” from " .. lib .. "/parts/Lead; it refers to the folder until you edit it",
      "said"
    )
    local lead = paw.part("Lead")
    eq(lead:get().source, lib .. "/parts/Lead", "it refers to the folder")
    eq(
      #lead:devices() .. " " .. #lead:clips()[1]:notes() .. " " .. #api.lane_list(lead.id),
      "2 3 1",
      "with its devices, notes and lane"
    )
    eq(ids_unique(), true, "the ids of the library are made the project's own where they meet")
    T.keys(":wa<CR>")
    eq(T.exists(dir .. "/parts/Lead"), false, "a save writes nothing of it")
    eq(
      T.read_file(dir .. "/project.toml"):find(lib .. "/parts/Lead", 1, true) ~= nil,
      true,
      "project.toml names the folder"
    )
    -- Opened again, it is read from the library.
    T.keys(":e! " .. dir .. "<CR>")
    lead = paw.part("Lead")
    eq(lead:get().source, lib .. "/parts/Lead", "opened again, it refers to the folder")
    eq(#lead:clips()[1]:notes(), 3, "with its notes")
    eq(ids_unique(), true, "with ids of its own")
    paw.cursor.set_part(lead)
    T.keys(":info<CR>")
    -- The float breaks a long path across rows at any character, and the
    -- length of the path depends on the folder of the run. Take the text of
    -- the float box with no borders and no spaces, so the path reads the
    -- same at each length.
    local flat = table.concat(api.ui_snapshot(120, 40), "\n"):gsub("[│%s]", "")
    eq(flat:find("refersto" .. (lib .. "/parts/Lead"):gsub("%s", ""), 1, true) ~= nil, true, ":info names the folder")
    T.keys("q")
    -- The first edit.
    lead.volume = -3
    api.undo_checkpoint()
    paw.flush()
    eq(paw.ui.message.text, "the part Lead is now this project's own copy (was " .. lib .. "/parts/Lead)", "said once")
    eq(lead:get().origin, lib .. "/parts/Lead", "it keeps where it came from")
    T.keys(":wa<CR>")
    eq(
      T.exists(dir .. "/parts/Lead/part.json") and T.exists(dir .. "/parts/Lead/lanes/Notes/takes/1/hook.midi2"),
      true,
      "now saved in the project, its clips too"
    )
    eq(T.read_file(lib .. "/parts/Lead/part.json"), before, "the library is as it was")
    api.undo()
    eq(paw.part("Lead"):get().source, lib .. "/parts/Lead", "an undo refers to the folder again")
  end
)

test(
  "a chain file from outside refers to it until the chain's first edit; :collect makes parts and chains the project's own",
  function()
    local lib = library()
    local keys = song()
    local dir = folder("with-chain")
    paw.project.save(dir)
    paw.cursor.set_part(paw.part(keys))
    local chain = lib .. "/chains/lead/devices.json"
    T.keys(":import " .. chain .. "<CR>")
    eq(
      paw.ui.message.text,
      "the chain of " .. chain .. " (2 devices) is on part “Keys”; it refers to the file until you edit it",
      "said"
    )
    eq(#paw.part(keys):devices(), 2, "the devices of the file")
    eq(ids_unique(), true, "with ids of their own")
    T.keys(":wa<CR>")
    local entry = T.read_file(dir .. "/parts/Keys/part.json")
    eq(entry:find('"devices_file": "' .. chain .. '"', 1, true) ~= nil, true, "part.json names the chain file")
    eq(T.read_file(dir .. "/parts/Keys/devices.chain"):find("synth", 1, true), nil, "and devices.chain holds no device")
    T.keys(":e! " .. dir .. "<CR>")
    local t = paw.part("Keys")
    eq(t:get().chain_source .. " " .. #t:devices(), chain .. " 2", "opened again, from the file")
    t:devices()[1]:set("wave", 3)
    api.undo_checkpoint()
    paw.flush()
    eq(paw.ui.message.text, "the devices of Keys are now this project's own copy (was " .. chain .. ")", "said")
    T.keys(":wa<CR>")
    eq(
      T.read_file(dir .. "/parts/Keys/devices.chain"):find("\n  synth #", 1, true) ~= nil,
      true,
      "the chain is written into the project"
    )
    -- :collect: a part from outside.
    T.keys(":import " .. lib .. "/parts/Lead<CR>")
    T.keys(":collect<CR>")
    eq(
      paw.ui.message.text,
      "1 part, 1 clip and 0 sound files are now the project's own; `:w` writes them into its folder",
      "said"
    )
    T.keys(":wa<CR>")
    eq(T.exists(dir .. "/parts/Lead/lanes/Notes/takes/1/hook.midi2"), true, "copied in")
  end
)

test("a clip file opens alone in the piano roll, plays on a part of its own, and :w writes it back", function()
  local lib = folder("alone")
  os.execute("mkdir -p '" .. lib .. "'")
  local path = lib .. "/riff.midi2"
  api.midi2_write(path, { notes = notes(0), length = 4 })
  fresh()
  T.keys(":e " .. path .. "<CR>")
  eq(paw.ui.message.text, "opened riff.midi2 alone: `:w` writes it back, `:w song` saves a project of it", "said")
  eq(#paw.parts(), 1, "one part")
  eq(paw.parts()[1]:devices()[1].kind, "synth", "the default instrument")
  eq(paw.ui.views:get("pianoroll"):clip().name, "riff", "the piano roll shows it")
  eq(api.project_get().modified, false, "nothing changed yet")
  local clip = paw.parts()[1]:clips()[1]
  api.clip_note_set(clip.id, 1, { pitch = 72 })
  api.undo_checkpoint()
  T.keys(":w<CR>")
  eq(paw.ui.message.text, "wrote " .. path, "written back")
  eq(api.midi2_read(path).notes[1].pitch, 72, "the file has the edit")
  eq(api.project_get().modified, false, "saved")
  eq(api.midi2_text(path):match("^# 3 notes") ~= nil, true, "as text: " .. api.midi2_text(path))
end)

test("a chain file opens alone, on a part of its own, and :w writes it back", function()
  local lib = library()
  local chain = lib .. "/chains/lead/devices.json"
  fresh()
  T.keys(":e " .. chain .. "<CR>")
  eq(
    paw.ui.message.text,
    "opened the chain " .. chain .. " alone: `:w` writes it back, `:w song` saves a project of it",
    "said"
  )
  eq(#paw.parts() .. " " .. #paw.parts()[1]:devices(), "1 2", "one part with the chain")
  eq(api.project_get().modified, false, "nothing changed yet")
  paw.parts()[1]:add_device("eq")
  api.undo_checkpoint()
  T.keys(":w<CR>")
  eq(paw.ui.message.text, "wrote " .. chain, "written back")
  eq(#api.json_decode(T.read_file(chain)), 3, "the file has the new device")
  eq(api.project_get().modified, false, "saved")
end)

test("a subproject made through the API has its own parts, and they route only inside it", function()
  fresh()
  local reverb = api.part_add({ name = "Reverb" })
  local bridge = api.nest_add({ name = "Bridge", length = 24 })
  local keys = api.part_add({ name = "Keys", nest = bridge })
  local nest = paw.nest.get(bridge)
  eq(nest.name .. " " .. nest.length .. " " .. #nest.parts, "Bridge 24 1", "made with its part")
  eq(api.part_get(keys).nest, bridge, "the part belongs to it")
  eq(#paw.nest.list(), 1, "listed")
  T.fails(
    function() api.part_set(keys, "sends", { { target = reverb, level = 0 } }) end,
    "of the subproject Bridge cannot send to part " .. reverb .. " %(Reverb%) of the song",
    "the boundary is closed"
  )
  api.nest_set(bridge, { name = "Ballad" })
  eq(paw.nest.get(bridge).name, "Ballad", "renamed")
end)

test("a part keeps its clips on a lane for each clip kind, which a folder saves and opens again", function()
  fresh()
  local part = api.part_add({ name = "Mixed" })
  local riff = api.clip_add(part, { name = "riff", start = 0, length = 4, notes = notes(0) })
  local samples = {}
  for i = 1, 4800 do
    samples[i] = 0
  end
  local wav = T.write_wav(T.scratch .. "/lanes-hit.wav", samples)
  local hit = api.clip_add(part, { name = "hit", start = 4, file = wav })
  local lanes = api.part_get(part).lanes
  eq(#lanes, 2, "a lane for the MIDI clip and one for the sound")
  eq(lanes[1].name .. " " .. lanes[1].kind .. ", " .. lanes[2].name .. " " .. lanes[2].kind, "Notes midi, Audio audio")
  eq(api.clip_get(riff).take, lanes[1].active, "the MIDI clip is on the playing take of the Notes lane")
  eq(api.clip_get(hit).take, lanes[2].active, "the sound is on the Audio lane")
  local dir = folder("lanes")
  paw.project.save(dir)
  for _, file in ipairs({
    "parts/Mixed/lanes/Notes/lane.json",
    "parts/Mixed/lanes/Notes/takes/1/take.json",
    "parts/Mixed/lanes/Notes/takes/1/riff.midi2",
    "parts/Mixed/lanes/Audio/takes/1/take.json",
  }) do
    eq(T.exists(dir .. "/" .. file), true, file)
  end
  api.project_load(dir)
  paw.flush()
  local back = api.part_list()[1]
  eq(api.part_get(back).lanes, lanes, "the same lanes and takes")
  eq(api.clip_get(api.part_get(back).clips[1]).take, lanes[1].active, "each clip on its take")
end)

test("a project whose lane has no take, or plays a take it does not have, is refused and the open one stays", function()
  fresh()
  local part = api.part_add({ name = "Keys" })
  api.clip_add(part, { name = "riff", start = 0, length = 4, notes = notes(0) })
  api.undo_checkpoint()
  for _, case in ipairs({
    { "takes", api.json_decode("[]"), "lane Notes of Keys has no take" },
    { "active", 7, "lane Notes of Keys plays take 7, which it does not have" },
  }) do
    local project = api.undo_project()
    project.parts[1].lanes[1][case[1]] = case[2]
    T.fails(function() api.project_replace(project) end, case[3], case[1])
    eq(#api.part_get(part).lanes[1].takes, 1, "the open project as it was")
  end
end)

test(
  ":w with a folder of other files says to name a project folder in it, and an empty folder becomes the project",
  function()
    T.start({ engine = true })
    local folder = T.scratch .. "/a-folder"
    os.execute("mkdir -p '" .. folder .. "' && touch '" .. folder .. "/notes.txt'")
    T.keys(":w " .. folder .. "<CR>")
    eq(
      paw.ui.message.text,
      folder .. " has files and is not a project: `:w " .. folder .. "/song` makes a project folder in it",
      "the message"
    )
    eq(paw.ui.message.level, "warn", "a warning, not an error with a trace")
    local empty = T.scratch .. "/an-empty-folder"
    os.execute("mkdir -p '" .. empty .. "'")
    T.keys(":w " .. empty .. "<CR>")
    eq(paw.ui.message.text, "saved " .. empty .. "/project.toml", "saved into it")
  end
)

test(":w with the folder of another project refuses, and :w! replaces it", function()
  T.start()
  local other = T.scratch .. "/w-other-project"
  paw.add_part({ name = "Old" })
  paw.project.save(other)
  T.fresh()
  paw.add_part({ name = "New" })
  T.keys(":w " .. other .. "<CR>")
  eq(paw.ui.message.text, other .. " is another project: `:w! " .. other .. "` replaces it", "the refusal")
  T.keys(":w! " .. other .. "<CR>")
  eq(paw.ui.message.text:find("saved " .. other .. "/project.toml", 1, true), 1, ":w! replaces it")
  T.keys(":w " .. other .. "<CR>")
  eq(paw.ui.message.text:find("another project", 1, true), nil, "and :w of its own folder saves")
end)

test("opening a project puts the cursor back at its start", function()
  T.start({ reset = T.restore_layout })
  paw.add_part({ name = "A" })
  paw.add_part({ name = "B" })
  paw.cursor.set_part(paw.parts()[2])
  paw.cursor.set_beat(7)
  paw.commands.exec("open! " .. T.one_note_midi_file())
  paw.flush()
  eq(paw.cursor.beat, 0, "at the start")
  eq(paw.cursor.index(), 1, "on the first part")
end)

test("a path that is not there opens a new project there, and :w makes its folder", function()
  local path = folder("not-yet") .. "/song"
  fresh()
  T.keys(":e " .. path .. "<CR>")
  eq(paw.ui.message.text, "new project song: `:w` makes the folder", "said")
  eq(api.fs_exists(path), false, "no folder yet")
  T.keys(":w<CR>")
  eq(api.fs_exists(path .. "/project.toml"), true, "the folder of the project")
end)
