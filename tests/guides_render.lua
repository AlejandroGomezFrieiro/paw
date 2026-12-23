-- The how-to guides of the user guide about rendering and sharing, and about
-- projects and files, each driven with the keys and commands that it gives.
-- Loaded by tests/suite.lua with its helpers. The guides that load an
-- extension run last (`T.last`), so that its commands do not reach the other tests.
local T = ...
local test, eq, near = T.test, T.eq, T.near
local api = paw.api

local keys = T.keys

local start = T.start

--- Wait for a render started in the background.
local function rendered(path)
  T.until_(function() return not api.render_status() and T.exists(path) end, "the file " .. path)
end

test("guide: export a song as WAV, FLAC or MP3", function()
  start()
  T.tone("Lead", 8)
  local d = T.scratch_dir("export")
  paw.project.save(d .. "/song")
  keys(":export<CR>")
  rendered(d .. "/song/renders/song.wav")
  eq(paw.render.tags().title, nil, "no tags set")
  -- A name alone goes into the folder renders of the project.
  keys(":export guide-export-test.wav<CR>")
  rendered(d .. "/song/renders/guide-export-test.wav")
  keys(':export.tags artist=Ana album="First one" year=2026<CR>')
  eq(paw.render.tags().artist .. "/" .. paw.render.tags().album, "Ana/First one", ":export.tags sets the tags")
end)

test("guide: export stems", function()
  start()
  T.tone("Lead", 8)
  T.tone("Bass", 8)
  local d = T.scratch_dir("stems")
  paw.project.save(d .. "/song")
  keys(":export stems<CR>")
  eq(paw.ui.float and paw.ui.float.name, "export.plan", "paw shows the plan first")
  keys("y")
  rendered(d .. "/song/renders/stems/Lead.wav")
  rendered(d .. "/song/renders/stems/Bass.wav")
end)

--- The length of a WAV file in seconds.
local function seconds(path)
  local data = T.read_file(path)
  local function u32(at)
    local a, b, c, d = data:byte(at, at + 3)
    return a + b * 256 + c * 65536 + d * 16777216
  end
  local rate, bytes = u32(25), u32(29)
  local at = data:find("data", 37, true)
  return u32(at + 4) / bytes, rate
end

test("guide: export part of the song or a loop", function()
  start()
  paw.project.tempo = 120
  T.tone("Lead", 32)
  local d = T.scratch_dir("part")
  paw.project.save(d .. "/song")
  paw.ui.focus("arrange")
  paw.cursor.set_part(paw.parts()[1])
  keys("3|gl2W")
  eq(paw.transport.loop_start .. "-" .. paw.transport.loop_end, "8-16", "gl2W loops two bars")
  keys(":export " .. d .. "/loop.wav in=loop tail=0<CR>")
  rendered(d .. "/loop.wav")
  near(seconds(d .. "/loop.wav"), 4, 0.01, "in=loop exports the loop")
  keys("5|v2ib")
  -- `:` in visual mode types the range of the selection, '<,'>.
  keys(":export " .. d .. "/sel.wav tail=0<CR>")
  rendered(d .. "/sel.wav")
  near(seconds(d .. "/sel.wav"), 4, 0.01, ":'<,'>export exports the selection")
  keys("<Esc>5|v2ib")
  keys(":region Verse<CR>")
  local region = paw.regions.list()[1]
  eq(region.name .. " " .. region.beat .. "+" .. region.length, "Verse 16+8", ":region names the selection")
  keys("<Esc>")
  keys(":export " .. d .. "/verse.wav in=Verse tail=0<CR>")
  rendered(d .. "/verse.wav")
  near(seconds(d .. "/verse.wav"), 4, 0.01, "in=Verse exports the region")
  keys(":export regions " .. d .. "/regions/<CR>")
  rendered(d .. "/regions/01 Verse.wav")
end)

test("guide: export MIDI for another program", function()
  start()
  local lead = T.tone("Lead", 8, "A4")
  T.tone("Bass", 8, "A2")
  local d = T.scratch_dir("midiout")
  paw.ui.focus("arrange")
  paw.cursor.set_part(lead)
  keys(":export " .. d .. "/song.mid<CR>")
  eq(T.exists(d .. "/song.mid"), true, ":export writes the song")
  keys(":open! " .. d .. "/song.mid<CR>")
  eq(tostring(paw.project.path) .. " " .. #paw.parts(), "nil 2", "the MIDI file opens as a new project, with its parts")
  paw.ui.focus("arrange")
  paw.cursor.set_part(paw.parts()[2])
  paw.cursor.set_beat(0)
  keys(":export clip " .. d .. "/riff.mid<CR>")
  eq(T.exists(d .. "/riff.mid"), true, ":export clip writes the clip at the cursor")
  keys("ggVj")
  -- `:` in visual mode types the range of the selection, '<,'>.
  keys(":export " .. d .. "/part.mid<CR>")
  keys("<Esc>")
  eq(T.exists(d .. "/part.mid"), true, ":'<,'>export writes the selected parts")
end)

--- The list that `:copen` shows after a message that counts what a file
--- leaves out. `q` closes it and gives the keys back.
local function left_out(title)
  local message = paw.ui.message.text
  eq(message:find(":copen lists what it leaves out: ", 1, true) ~= nil, true, message)
  local from = paw.ui.focused
  keys(":copen<CR>")
  local shown = T.screen(120, 40)
  eq(paw.qf.current().title, title, ":copen shows the list of the file")
  keys("q")
  eq(paw.ui.focused, from, "q closes the list")
  return shown
end

T.last("guide: move a song between paw and REAPER, many times", function()
  start()
  T.tone("Lead", 8)
  local d = T.scratch_dir("reaper")
  paw.project.save(d .. "/song")
  keys(":ext.load interop<CR>")
  keys(":w " .. d .. "/song.rpp<CR>")
  local listed = left_out("what song.rpp leaves out")
  eq(
    listed:find("Lead: Synth: only paw has it, bounce=true writes its sound", 1, true) ~= nil,
    true,
    "the list names what REAPER cannot take"
  )
  eq(paw.project.path, d .. "/song/project.toml", "the project stays where it was")
  keys(":e " .. d .. "/song.rpp<CR>")
  eq(
    tostring(paw.project.path) .. " " .. #paw.parts(),
    "nil 1",
    ":e song.rpp opens the REAPER project as a new project"
  )
  keys(":w " .. d .. "/from-reaper<CR>")
  eq(T.exists(d .. "/from-reaper/project.toml"), true, ":w saves it as a project of paw")
  keys(":import " .. d .. "/song.rpp<CR>")
  eq(#paw.parts(), 2, ":import adds the parts to the project")
  keys(":w<CR>")
  keys(":e " .. d .. "/song.rpp instrument=synth<CR>")
  eq(paw.parts()[1]:devices()[1].kind, "synth", "instrument=synth gives the MIDI part an instrument")
  T.write_file(d .. "/placeholders.rpp", T.read_file("extensions/interop/fixtures/rpp/render.rpp"))
  keys(":e! " .. d .. "/placeholders.rpp<CR>")
  left_out("what paw leaves out of placeholders.rpp")
  keys(":w " .. d .. "/again.rpp<CR>")
  local text = T.read_file(d .. "/again.rpp")
  eq(text:find("VSTi: ReaSynth (Cockos)", 1, true) ~= nil, true, "the plugin paw could not use returns for REAPER")
end)

T.last("guide: move a song between paw and other DAWs", function()
  start()
  T.tone("Lead", 8)
  local d = T.scratch_dir("dawproject")
  paw.project.save(d .. "/song")
  keys(":ext.load interop<CR>")
  T.write_file(d .. "/from-bitwig.dawproject", T.read_file("extensions/interop/fixtures/dawproject/studio.dawproject"))
  keys(":e " .. d .. "/from-bitwig.dawproject<CR>")
  eq(
    T.exists(d .. "/from-bitwig media/loop.wav"),
    true,
    ":e opens the song, and the audio goes into a folder beside it"
  )
  local listed = left_out("what paw leaves out of from-bitwig.dawproject")
  eq(listed:find("Nowhere Synth (not installed here)", 1, true) ~= nil, true, "the list names the missing plugin")
  keys(":w " .. d .. "/from-bitwig<CR>")
  eq(T.exists(d .. "/from-bitwig/project.toml"), true, ":w song keeps it as a project of paw")
  keys(":import " .. d .. "/from-bitwig.dawproject<CR>")
  eq(#paw.parts(), 8, ":import adds the parts to the project")
  keys(":e! " .. d .. "/song<CR>")
  keys(":w " .. d .. "/song.dawproject<CR>")
  eq(T.read_file(d .. "/song.dawproject"):sub(1, 2), "PK", ":w song.dawproject writes one file")
  listed = left_out("what song.dawproject leaves out")
  eq(listed:find("Lead: synth", 1, true) ~= nil, true, "the list names the built-in device")
  eq(paw.project.path, d .. "/song/project.toml", "the project stays the folder song")
  local wav = d .. "/take.wav"
  T.write_file(wav, T.read_file("extensions/interop/fixtures/dawproject/studio/audio/loop.wav"))
  paw.parts()[1]:add_clip({ start = 8, file = wav })
  keys(":export " .. d .. "/small.dawproject embed=false<CR>")
  eq(paw.zip.read(T.read_file(d .. "/small.dawproject"))["audio/take.wav"], nil, "embed=false keeps the audio outside")
end)
