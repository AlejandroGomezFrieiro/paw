local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- The last message paw gave.
local function said()
  local m = paw.ui.messages[#paw.ui.messages]
  return m and m.text or ""
end

--- A MIDI clip of `length` beats with a note on each beat.
local function midi(part, name, start, length, pitch)
  local notes = {}
  for beat = 0, length - 1 do
    notes[#notes + 1] = { pitch = pitch, start = beat, length = 0.5, velocity = 90 }
  end
  return part:add_clip({ name = name, start = start, length = length, notes = notes })
end

--- The song of the screens of the mix: a group Drums over Kick and Snare,
--- Bass with a MIDI lane and an audio lane and a send to Reverb, Vocal
--- with two takes and a send to Reverb, Pad frozen, Reverb a bus, and
--- Rhythm a VCA over Kick, Snare and Bass. With `bridge`, also a
--- subproject Bridge. The cursor is on Kick.
local function song(bridge)
  T.start()
  paw.ui.focus("arrange")
  local p = {}
  p.kick = paw.add_part({ name = "Kick" })
  p.kick:add_device("drums")
  midi(p.kick, "kick", 0, 32, 36)
  p.snare = paw.add_part({ name = "Snare" })
  p.snare:add_device("drums")
  midi(p.snare, "snare", 0, 32, 38)
  p.bass = paw.add_part({ name = "Bass" })
  p.bass:add_device("synth")
  p.bass:add_device("compressor")
  midi(p.bass, "bass line", 0, 16, 36)
  p.bass.input = "1"
  api.part_set(p.bass.id, "armed", false)
  local lanes = paw.lanes.clip_lanes(p.bass.id)
  api.clip_add(p.bass.id, { file = "tests/fixtures/shape.wav", start = 16, name = "bass DI", lane = lanes[2].id })
  p.vocal = paw.add_part({ name = "Vocal" })
  p.vocal.input = "1"
  api.part_set(p.vocal.id, "armed", false)
  local vocal_lanes = paw.lanes.clip_lanes(p.vocal.id)
  local vox = api.clip_add(
    p.vocal.id,
    { file = "tests/fixtures/shape.wav", start = 0, name = "verse vox", lane = vocal_lanes[#vocal_lanes].id }
  )
  paw.takes.new(vox)
  p.pad = paw.add_part({ name = "Pad" })
  p.pad:add_device("synth")
  midi(p.pad, "pad", 0, 32, 60)
  p.reverb = paw.add_part({ name = "Reverb" })
  api.node_set(paw.graph.head(p.reverb.id), { role = "bus" })
  p.reverb:add_device("delay")
  p.bass:send(p.reverb, -9)
  p.vocal:send(p.reverb, -12)
  p.drums = paw.groups.make({ p.kick, p.snare }, "Drums")
  p.rhythm = paw.vca.make({ p.kick, p.snare, p.bass }, "Rhythm")
  if bridge then
    paw.cursor.set_part(p.vocal)
    keys("9|:nest.new Bridge 4<CR>zw")
  end
  paw.freeze.freeze(p.pad, { wait = true })
  api.undo_checkpoint()
  T.settle()
  paw.cursor.set_part(p.kick)
  keys("<Esc>")
  return p
end

test("the heads show the kind of each head: a bus has M S and bus, a VCA vca and its parts", function()
  song()
  T.expect_screen("heads_80", 80, 24, { rows = { 1, 22 }, cols = { 1, 21 }, styles = false })
  T.expect_screen("heads_120", 120, 40, { rows = { 1, 30 }, cols = { 1, 29 }, styles = false })
end)

test("za on a part with two lanes opens them as rows, each with its input and M R, and za folds them", function()
  local p = song()
  paw.cursor.set_part(p.bass)
  keys("za")
  eq(paw.lanes.is_open(p.bass.id), true, "za opens the lanes of Bass")
  eq(said(), "2 lanes of Bass: `j` goes down to one, `za` folds them", "and says how to go on")
  paw.cursor.set_part(p.kick)
  T.expect_screen("lanes_open_120", 120, 40, { rows = { 1, 30 }, cols = { 1, 29 }, styles = false })
  paw.cursor.set_part(p.bass)
  keys("jza")
  eq(paw.lanes.is_open(p.bass.id), false, "za on a lane row folds them")
  eq(paw.cursor.source(), nil, "and the cursor goes back onto the part")
  eq(said(), "folded the lanes of Bass", "and says so")
end)

test("K on a part tells its head, what it feeds, its lanes, its sends and its VCAs, and no meta keys", function()
  local p = song()
  paw.cursor.set_part(p.bass)
  keys("0K")
  T.expect_screen("k_bass", 80, 24, { rows = { 1, 22 }, styles = false })
  local text = T.hover_text()
  eq(text:find("meta", 1, true), nil, "no raw meta key")
  eq(text:find("16 notes, lane Notes", 1, true) ~= nil, true, "the clip names its lane:\n" .. text)
  keys("<Esc>")
  paw.cursor.set_part(p.reverb)
  keys("K")
  text = T.hover_text()
  eq(text:find("sent by Bass, Vocal", 1, true) ~= nil, true, "a bus names the sends that feed it:\n" .. text)
  keys("<Esc>")
  paw.cursor.set_part(p.rhythm)
  keys("K")
  text = T.hover_text()
  eq(text:find("moves   Kick, Snare, Bass", 1, true) ~= nil, true, "a VCA names the parts it moves:\n" .. text)
  keys("<Esc>")
end)

test("a lane that feeds no strip shows the silent sign, and K on it says that it is silent", function()
  T.start()
  paw.ui.focus("arrange")
  local bass = paw.add_part({ name = "Bass" })
  midi(bass, "bass line", 0, 16, 36)
  bass.input = "1"
  api.part_set(bass.id, "armed", false)
  local lanes = paw.lanes.clip_lanes(bass.id)
  api.clip_add(bass.id, { file = "tests/fixtures/shape.wav", start = 16, name = "bass DI", lane = lanes[2].id })
  api.node_set(paw.graph.head(bass.id), { role = "vca" })
  T.settle()
  paw.cursor.set_part(bass)
  keys("zajK")
  local text = T.hover_text()
  eq(
    text:find("feeds nothing and is silent: Bass has no strip", 1, true) ~= nil,
    true,
    "K on the lane row says that it is silent:\n" .. text
  )
  keys("<Esc>")
  local rows = T.screen(80, 24)
  eq(rows:find("Notes  " .. paw.draw.g.silent .. " R", 1, true) ~= nil, true, "the lane row shows it:\n" .. rows)
end)

test(
  "the mixer shows strips, buses, a bracket over a group, the VCAs before the master, and more to the right",
  function()
    song(true)
    keys("<Space>wm")
    T.expect_screen("mixer_80", 80, 24, { rows = { 1, 11 }, styles = false })
    T.expect_screen("mixer_120", 120, 40, { rows = { 1, 19 }, styles = false })
  end
)

test("za on the bus column of a group folds it in the mixer, and h l skip its parts", function()
  local p = song(true)
  keys("<Space>wm")
  keys("0za")
  eq(said(), "folded the group Drums", "za on the bus folds the group")
  T.expect_screen("mixer_folded", 80, 24, { rows = { 1, 3 }, styles = false })
  keys("l")
  eq(paw.cursor.part_id(), p.bass.id, "l goes past Kick and Snare to Bass")
  keys("h")
  eq(paw.cursor.part_id(), p.drums.id, "h comes back to Drums")
  keys("za")
  eq(said(), "opened the group Drums", "za again opens it")
  keys("l")
  eq(paw.cursor.part_id(), p.kick.id, "l goes to Kick again")
  keys("za")
  eq(said(), "`za` folds a group: put the cursor on the column of its bus", "za on a strip says what it does")
end)

test("[ on a VCA in the mixer says that a VCA has no pan", function()
  local p = song()
  keys("<Space>wm")
  paw.cursor.set_part(p.rhythm)
  keys("[")
  eq(said(), "Rhythm is a VCA: a VCA has no pan", "the message")
  eq(api.part_get(p.rhythm.id).pan, 0, "and the pan stays")
end)

test("a fader key draws one column of the mixer again, and u puts the fader back", function()
  local p = song(true)
  keys("<Space>wm")
  T.screen(120, 40)
  local mixer = paw.ui.views:get("mixer")
  T.screen(120, 40)
  local before = mixer.draws()
  keys("+")
  T.screen(120, 40)
  eq(mixer.draws() - before, 1, "only the column of Kick is drawn again")
  eq(api.part_get(p.kick.id).volume, 1, "+ moves the fader a dB")
  keys("u")
  eq(api.part_get(p.kick.id).volume, 0, "u puts it back")
end)

--- The cells of one line of the screen, each a character.
local function cells(line)
  local out = {}
  for ch in line:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    out[#out + 1] = ch
  end
  return out
end

--- The three rows of names under the head of the column of `name` in the
--- mixer, each cut to the width of a column, as one text.
local function column_names(name)
  local lines = {}
  for line in (T.screen(120, 40) .. "\n"):gmatch("(.-)\n") do
    lines[#lines + 1] = cells(line)
  end
  for y, row in ipairs(lines) do
    local text = table.concat(row)
    local at = text:find(" " .. name .. " ", 1, true)
    if at then
      local x = #cells(text:sub(1, at))
      local names = {}
      for r = y + 1, y + 3 do
        local row = lines[r]
        names[#names + 1] = table.concat(row, "", x + 1, math.min(x + 8, #row)):match("^(.-)%s*$")
      end
      return table.concat(names, " ")
    end
  end
  error("no column " .. name)
end

test("the column of a VCA names its parts again after <leader>ta in the arrange view, a rename and u", function()
  local p = song()
  keys("<Space>wm")
  eq(column_names("Rhythm"), "Kick Snare Bass", "the VCA names its three parts")
  keys("<Space>we")
  paw.cursor.set_part(p.pad)
  keys("<Space>ta<CR><Space>wm")
  eq(column_names("Rhythm"), "Kick Snare +2 more", "<leader>ta puts Pad under it")
  keys("<Space>we")
  paw.cursor.set_part(p.kick)
  keys("grn<C-u>Kik<CR><Space>wm")
  eq(column_names("Rhythm"), "Kik Snare +2 more", "a rename of Kick shows in the VCA")
  keys("<Space>weu<Space>wm")
  eq(column_names("Rhythm"), "Kick Snare +2 more", "u gives back the name")
  keys("<Space>weu<Space>wm")
  eq(column_names("Rhythm"), "Kick Snare Bass", "u takes Pad out again")
end)

test("the mixer draws its columns again with the glyphs of :set ascii", function()
  song()
  keys("<Space>wm")
  eq(T.screen(120, 40):find(paw.draw.g.out .. " Master", 1, true) ~= nil, true, "the arrow of the output")
  keys(":set ascii<CR>")
  local rows = T.screen(120, 40)
  eq(rows:find(paw.draw.g.out .. " Master", 1, true) ~= nil, true, "the arrow of ascii:\n" .. rows)
  eq(rows:find("→", 1, true), nil, "no arrow of the unicode glyphs:\n" .. rows)
end)
