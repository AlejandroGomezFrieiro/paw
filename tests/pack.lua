local T = ...
local test, eq = T.test, T.eq
local paw = require("paw")
local api = paw.api

local n = 0
local function folder(name)
  n = n + 1
  return T.scratch .. "/pack" .. n .. "-" .. name
end

local function bytes(path)
  local f = io.open(path, "rb")
  if not f then return nil end
  local data = f:read("*a")
  f:close()
  return data
end

local function notes(at)
  return {
    { start = at, length = 0.5, pitch = 60, velocity = 100 },
    { start = at + 1, length = 1, pitch = 67, velocity = 80 },
  }
end

--- A project saved in `dir` with one part and its notes.
local function saved(dir, name, pitch)
  T.fresh()
  local part = api.part_add({ name = name })
  api.device_add(part, "synth", { params = { wave = 2 } })
  api.clip_add(part, { name = "hook", start = 0, length = 2, notes = { { start = 0, length = 1, pitch = pitch } } })
  api.undo_checkpoint()
  paw.project.save(dir)
  return part
end

--- A song that reads from outside its folder: a part folder, a chain
--- file, a MIDI clip file, a sound file and a subproject. Gives the song's
--- folder and the folders outside it.
local function song()
  local lib = folder("library")
  local lead = saved(lib, "Lead", 72)
  os.execute("mkdir -p '" .. lib .. "/chains/lead'")
  api.chain_write(lead, lib .. "/chains/lead/devices.json")
  api.midi2_write(lib .. "/riff.midi2", { notes = notes(0), length = 2 })
  local sub = folder("sub")
  saved(sub, "Pad", 48)
  T.fresh()
  local sound = T.render({ tail = 0, bits = 16, ["end"] = 0.5 })
  local loops = folder("loops")
  os.execute("mkdir -p '" .. loops .. "' && mv '" .. sound.path .. "' '" .. loops .. "/loop.wav'")
  T.fresh()
  api.project_set("tempo", 120)
  local keys = api.part_add({ name = "Keys" })
  api.clip_add(keys, { name = "own", start = 0, length = 2, notes = notes(0) })
  local dir = folder("song")
  paw.project.save(dir)
  paw.cursor.set_part(paw.part(keys))
  T.keys(":import " .. lib .. "/chains/lead/devices.json<CR>")
  T.keys(":import " .. lib .. "/parts/Lead<CR>")
  api.part_set(paw.part("Lead").id, "sends", { { target = keys, level = -3 } })
  paw.part("Keys"):add_clip({ file = lib .. "/riff.midi2", start = 2 })
  paw.part("Keys"):add_clip({ file = loops .. "/loop.wav", start = 4 })
  T.keys(":import " .. sub .. "<CR>")
  api.undo_checkpoint()
  return dir, { lib, sub, loops }
end

--- What a pack must leave as it was.
local function kept(dir)
  return {
    undo = api.undo_tree(),
    modified = api.project_get().modified,
    file = bytes(dir .. "/project.toml"),
    parts = #api.part_list(),
  }
end

test(":pack writes a copy that renders the same signal with the originals moved away", function()
  T.start({ engine = true })
  local dir, outside = song()
  local before = T.render({ tail = 0, bits = 16, ["end"] = 3 })
  local was = kept(dir)
  local dest = folder("copy")

  T.keys(":pack " .. dest .. "<CR>")
  local screen = T.screen()
  for _, line in ipairs({
    "Write the copy into",
    "part Lead from",
    "chain of Keys from",
    "MIDI clip riff from",
    "subproject",
    "sound file loop.wav from",
  }) do
    eq(screen:find(line, 1, true) ~= nil, true, "the plan shows: " .. line)
  end
  T.keys("<CR>")
  eq(T.screen():find("packing pack", 1, true) ~= nil, true, "the status line shows the pack")
  T.until_(function() return api.project_pack_last() ~= nil end, "the pack ends")
  T.settle()

  eq(paw.ui.message.text:match("^packed into .-: 1 sound file") ~= nil, true, paw.ui.message.text)
  eq(kept(dir), was, "the song, its undo history and its folder are as they were")
  for _, gone in ipairs(outside) do
    os.rename(gone, gone .. "-away")
  end
  T.keys(":e! " .. dest .. "<CR>")
  eq(api.media_missing(), {}, "the copy plays only its own files")
  eq(
    paw.part("Lead"):get().sends,
    { { target = paw.part("Keys").id, level = -3 } },
    "the send of the part from outside"
  )
  local after = T.render({ tail = 0, bits = 16, ["end"] = 3 })
  eq(bytes(after.path) == bytes(before.path), true, "the copy renders the same signal")
end)

test(":pack writes nothing when Esc stops it or the folder is there", function()
  T.start()
  local dir = folder("song")
  saved(dir, "Keys", 60)
  local there = folder("there")
  os.execute("mkdir -p '" .. there .. "'")
  local asked, stopped = folder("asked"), folder("stopped")
  local rows = {
    { keys = ":pack " .. asked .. "<CR><Esc>", message = nil },
    { keys = ":pack " .. there .. "<CR><CR>", message = "could not pack: " .. there .. " is there already" },
    { keys = ":pack " .. stopped .. "<CR><CR><Esc>", message = "stopped the pack: nothing is in" },
  }
  for _, row in ipairs(rows) do
    local was = kept(dir)
    local said = #paw.ui.messages()
    T.keys(row.keys)
    T.settle()
    local last = #paw.ui.messages() > said and paw.ui.messages()[#paw.ui.messages()].text or nil
    eq(last and last:sub(1, #row.message), row.message, row.keys .. ": the message")
    eq(api.project_pack_status(), nil, row.keys .. ": no pack runs")
    eq(kept(dir), was, row.keys .. ": the song is as it was")
  end
  eq({ bytes(asked .. "/project.toml"), bytes(stopped .. "/project.toml") }, {}, "no copy")
  local f = io.popen("ls -A '" .. there .. "' '" .. T.scratch .. "' | grep -c '^\\.pack'")
  eq(f:read("*a"), "0\n", "the folder that is there stays empty, and no staged folder is left")
  f:close()
end)

test(":pack names each part that the copy does not have", function()
  T.start()
  local dir, dest = folder("broken"), folder("copy")
  for _, name in ipairs({ "Bass", "Cellos", "Horns" }) do
    paw.add_part({ name = name })
  end
  paw.project.save(dir)
  for _, name in ipairs({ "Cellos", "Horns" }) do
    T.write_file(dir .. "/parts/" .. name .. "/part.json", "{")
  end
  paw.project.load(dir, { without_broken = true })
  T.keys(":pack " .. dest .. "<CR>")
  local screen = T.screen()
  for _, name in ipairs({ "Cellos", "Horns" }) do
    local line = "left out " .. name .. ": its files cannot be read"
    eq(screen:find(line, 1, true) ~= nil, true, "the plan shows " .. line .. ":\n" .. screen)
  end
  T.keys("<CR>")
  T.until_(function() return api.project_pack_last() ~= nil end, "the pack ends")
  T.settle()
  local message = paw.ui.message.text
  eq(message:match("; (.*)$"), "Cellos, Horns left out, so the copy is not complete", message)
end)

test("a save says once that files are outside the folder", function()
  T.start()
  local lib = folder("lib")
  os.execute("mkdir -p '" .. lib .. "'")
  api.midi2_write(lib .. "/riff.midi2", { notes = notes(0), length = 2 })
  T.fresh()
  local dir = folder("song")
  paw.project.save(dir)
  paw.add_part({ name = "Keys" }):add_clip({ file = lib .. "/riff.midi2", start = 0 })
  api.undo_checkpoint()
  T.keys(":w<CR>")
  eq(
    paw.ui.message.text,
    "1 file is outside the project's folder: `:collect` brings it in, `:pack` writes a copy that holds it",
    "the first save warns"
  )
  local said = #paw.ui.messages()
  T.keys(":w<CR>")
  for i = said + 1, #paw.ui.messages() do
    eq(paw.ui.messages()[i].text:find("outside", 1, true), nil, "the next save does not warn again")
  end
end)
