local T = ...
local test, eq, keys = T.test, T.eq, T.keys
local api = paw.api

--- The last message paw gave.
local function said()
  local m = paw.ui.messages[#paw.ui.messages]
  return m and m.text or ""
end

--- Kick, Snare and Bass, each a synth with one note, and the cursor on
--- Kick in the arrange view.
local function song()
  T.start()
  paw.ui.focus("arrange")
  local p = {
    kick = T.tone("Kick", 2, "C2"),
    snare = T.tone("Snare", 2, "E3"),
    bass = T.tone("Bass", 2, "A1"),
  }
  paw.cursor.set_part(p.kick)
  api.undo_checkpoint()
  return p
end

--- The samples of a 16-bit WAV file that `paw.render` wrote.
local function samples(info)
  local data = T.read_file(info.path)
  return data:sub(data:find("data", 1, true) + 8)
end

test(":group.sum puts the selected parts or the cursor part in a folder in one step that u takes back", function()
  local cases = {
    { "V<Down>:group.sum Drums<CR>", "folder “Drums” holds 2 parts; they play straight into Master", true },
    { ":group.sum<CR><C-u>Drums<CR>", "folder “Drums” holds 1 part; it plays straight into Master", false },
  }
  for _, case in ipairs(cases) do
    local typed, message, snare_in = case[1], case[2], case[3]
    local p = song()
    keys(typed)
    local folder = paw.part("Drums")
    eq(folder ~= nil and paw.groups.is_folder(folder), true, typed .. " makes a folder")
    eq(said(), message, "it says what it did")
    eq(p.kick:get().parent, folder.id, "Kick is in the folder")
    eq(p.snare:get().parent == folder.id, snare_in, "Snare is in it when it was selected")
    eq(p.bass:get().parent, nil, "Bass stays out")
    eq(p.kick:get().output, nil, "Kick plays straight into the master")
    keys("u")
    eq(paw.part("Drums"), nil, "u takes the folder away")
    eq(p.kick:get().parent, nil, "and Kick is at the top again")
  end
end)

test("a folder of the parts renders the same samples as the parts with no folder", function()
  song()
  local alone = T.render({ bits = 16, tail = 0.1 })
  eq(alone.peak > 0.05, true, "the parts play")
  keys("V<Down><Down>:group.sum All<CR>")
  eq(paw.groups.is_folder(paw.part("All")), true, "a folder of the three parts")
  eq(samples(T.render({ bits = 16, tail = 0.1 })) == samples(alone), true, "the sum is the sum of the parts")
end)

test(":group.bus gives the folder a bus in one step that u takes back", function()
  local p = song()
  keys("V<Down>:group.sum Drums<CR>")
  local drums = paw.part("Drums")
  paw.cursor.set_part(p.kick)
  keys(":group.bus<CR>")
  eq(paw.graph.role(drums.id), "bus", "the folder of Kick has a bus")
  eq(said(), "“Drums” has a bus now; its fader and devices act on its 2 parts", "it says so")
  eq(p.kick:get().output, drums.id, "Kick plays through the bus")
  keys("u")
  eq(paw.groups.is_folder(drums), true, "u makes it a folder again")
  paw.cursor.set_part(p.bass)
  keys(":group.bus<CR>")
  eq(said(), "not in a folder: `:group.bus` gives a folder a bus", "a part in no folder")
end)

test("the keys of a strip on a folder say that it has none, and K says where its parts play", function()
  song()
  keys("V<Down>:group.sum Drums<CR>")
  local drums = paw.part("Drums")
  local cases = {
    { "M", "Drums is a folder: it has no mute, and `:group.bus` gives it a bus" },
    { "s", "Drums is a folder: it has no solo, and `:group.bus` gives it a bus" },
  }
  for _, case in ipairs(cases) do
    paw.cursor.set_part(drums)
    keys(case[1])
    eq(said(), case[2], case[1] .. " on the folder row")
  end
  keys("<Space>wm")
  paw.cursor.set_part(drums)
  keys("+")
  eq(said(), "Drums is a folder: it has no fader or pan, and `:group.bus` gives it a bus", "+ in the mixer")
  keys("]")
  eq(said(), "Drums is a folder: it has no fader or pan, and `:group.bus` gives it a bus", "] in the mixer")
  eq(api.part_get(drums.id).volume, 0, "nothing changed")
  T.expect_screen("mixer", 80, 24, { rows = { 1, 11 }, styles = false })
  paw.ui.focus("arrange")
  paw.cursor.set_part(drums)
  T.expect_screen("heads", 80, 24, { rows = { 1, 8 }, cols = { 1, 21 }, styles = false })
  keys("K")
  local text = T.hover_text()
  eq(text:find("no strip: its parts play straight into Master", 1, true) ~= nil, true, "K on the folder:\n" .. text)
end)
