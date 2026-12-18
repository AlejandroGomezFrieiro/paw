-- Renders the songs of the render gate (tools/render-gate.sh) into the
-- folder OUT, one WAV file for each song. The shell script hashes the files.
--
--   paw --clean --no-plugins --audio null --no-listen -l tools/render-gate.lua OUT
--
-- A song is a Lua file that builds a project, or a saved project. A song
-- of the mix (tests/render-gate/songs) gets a folder for its audio files as
-- its argument. Every render has the same options, so that a hash changes
-- only when the sound changes: 24 bits, no tail, one thread. Each song
-- renders again on 16 threads, and that file must have the same bytes.
local paw = require("paw")
local out = ...

--- The songs: the file name in OUT, and the source.
local songs = {
  { name = "demo-song", lua = "examples/demo-song.lua" },
  { name = "render-song", lua = "tests/fixtures/render-song.lua" },
  { name = "demo-song-saved", load = "tests/fixtures/demo-song.json" },
  { name = "tutorial-1-first-song", lua = "examples/tutorials/make-music/1-first-song.lua" },
  { name = "tutorial-3-guitar", lua = "examples/tutorials/make-music/3-guitar.lua" },
  { name = "tutorial-4-arrange", lua = "examples/tutorials/make-music/4-arrange.lua" },
  { name = "tutorial-5-mix", lua = "examples/tutorials/make-music/5-mix.lua" },
}
for _, mix in ipairs({
  "1-groups",
  "2-vca",
  "3-sends",
  "4-keys",
  "5-lanes",
  "6-freeze",
  "7-nest",
  "8-solo",
  "9-muted-vca",
  "10-soloed-bus",
  "11-send-into-nest",
}) do
  songs[#songs + 1] = { name = "mix-" .. mix, lua = "tests/render-gate/songs/mix-" .. mix .. ".lua", media = true }
end

local media = out .. "/media"
paw.api.fs_mkdir(media)

--- The bytes of the file at `path`.
local function bytes(path)
  local file = assert(io.open(path, "rb"))
  local all = file:read("*a")
  file:close()
  return all
end

for _, song in ipairs(songs) do
  paw.project.new()
  if song.media then
    assert(loadfile(song.lua))(media)
  elseif song.lua then
    dofile(song.lua)
  else
    paw.api.project_recover(song.load)
  end
  local path = out .. "/" .. song.name .. ".wav"
  local info = paw.render(path, { tail = 0, bits = 24, threads = 1, quiet = true })
  local many = out .. "/" .. song.name .. "-16-threads.wav"
  paw.render(many, { tail = 0, bits = 24, threads = 16, quiet = true })
  if bytes(many) ~= bytes(path) then
    print(string.format("render-gate: %s: 16 threads give other bytes than one", song.name))
    paw.api.quit(3)
  end
  os.remove(many)
  print(string.format("render-gate: %s: %d frames", song.name, info.frames))
end
paw.api.quit(0)
