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

test("M and s on a folder mute and solo its parts in one step that u takes back", function()
  for _, view in ipairs({ "arrange", "mixer" }) do
    local p = song()
    keys("V<Down>:group.sum Drums<CR>")
    if view == "mixer" then keys("<Space>wm") end
    local drums = paw.part("Drums")
    local function flags(field) return { p.kick:get()[field], p.snare:get()[field], p.bass:get()[field] } end
    paw.cursor.set_part(drums)
    keys("M")
    eq(said(), "muted the 2 parts of Drums", view .. ": M on the folder")
    eq(flags("mute"), { true, true, false }, view .. ": Kick and Snare are muted, Bass is not")
    keys("u")
    eq(flags("mute"), { false, false, false }, view .. ": one u unmutes both")
    keys("s")
    eq(said(), "soloed the 2 parts of Drums", view .. ": s on the folder")
    eq(flags("solo"), { true, true, false }, view .. ": Kick and Snare are soloed")
    keys("s")
    eq(said(), "unsoloed the 2 parts of Drums", view .. ": s again, when all are soloed")
    eq(flags("solo"), { false, false, false }, view .. ": no part is soloed")
  end
end)

test("the row of a folder and its mixer header show whether all, some or none of its parts are muted", function()
  local p = song()
  keys("V<Down>:group.sum Drums<CR>")
  local drums = paw.part("Drums")
  paw.cursor.set_part(p.kick)
  keys("M")
  T.expect_screen("heads_some", 80, 24, { rows = { 1, 4 }, cols = { 1, 21 }, styles = false })
  paw.cursor.set_part(drums)
  keys("M")
  eq(said(), "muted the 2 parts of Drums", "M with some muted mutes them all")
  T.expect_screen("heads_all", 80, 24, { rows = { 1, 2 }, cols = { 1, 21 } })
  keys("M")
  eq(said(), "unmuted the 2 parts of Drums", "M with all muted unmutes them")
  paw.cursor.set_part(p.snare)
  keys("M<Space>wm")
  T.expect_screen("mixer_some", 80, 24, { rows = { 1, 4 }, styles = false })
end)

test("the value keys on a folder say that it has none, and K says where its parts play", function()
  song()
  keys("V<Down>:group.sum Drums<CR>")
  local drums = paw.part("Drums")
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

test("a folder is not frozen, renders as its parts, and takes no clip", function()
  local p = song()
  keys("V<Down>:group.sum Drums<CR>")
  local drums = paw.part("Drums")
  T.expect_error("Drums is a folder, which plays nothing of its own: freeze the parts in it, or give it a bus")
  keys("<Space>tf")
  eq(#drums:clips(), 0, "no frozen clip lands on the folder")
  local folder = samples(T.render({ bits = 16, tail = 0.1, parts = { drums.id } }))
  local parts = samples(T.render({ bits = 16, tail = 0.1, parts = { p.kick.id, p.snare.id } }))
  eq(folder == parts, true, "a render of the folder is the render of its parts")
  T.fails(
    function() api.clip_add(drums.id, { name = "x", start = 0, length = 1, notes = {} }) end,
    "Drums is a folder, which holds parts and no clips",
    "a clip on a folder"
  )
end)

test("a command over every part skips a folder or acts on its parts", function()
  local p = song()
  paw.cursor.set_part(p.snare)
  keys(":group.sum Drums<CR>")
  local drums = paw.part("Drums")
  local function each(field) return { p.kick:get()[field], p.snare:get()[field], p.bass:get()[field] } end
  paw.cursor.set_part(p.kick)
  keys(":automation touch all<CR>")
  eq(each("automation"), { "touch", "touch", "touch" }, "automation all goes past the folder")
  keys(":t* volume -3<CR>")
  eq(each("volume"), { -3, -3, -3 }, ":t* volume sets each part once, the part in the folder too")
  keys(":t* mute<CR>")
  eq(each("mute"), { true, true, true }, ":t* mute mutes each part")
  eq(paw.groups.share(drums, "mute"), "all", "and the folder shows them all muted")
  keys("ggVGM")
  eq(each("mute"), { false, false, false }, "M on a selection of every row unmutes each part once")
end)

test("a copy of a folder inside a group is a folder in the same group, and u takes it back", function()
  for _, typed in ipairs({ "yyp", ":part.duplicate<CR>" }) do
    song()
    keys("V<Down>:group.sum Drums<CR>")
    local drums = paw.part("Drums")
    keys("V<Down><Down><Down>:part.group Band<CR>")
    local band = paw.part("Band")
    eq(drums:get().parent, band.id, "Drums is in Band")
    local count = #api.part_list({ all = true })
    paw.cursor.set_part(drums)
    keys(typed)
    local copy = paw.cursor.part()
    eq(copy.id ~= drums.id and paw.groups.is_folder(copy), true, typed .. " makes a folder")
    eq(copy:get().parent, band.id, typed .. ": in Band")
    eq(#api.part_list({ all = true }), count + 1, typed .. ": one part more, and no stray strip")
    keys("u")
    eq(#api.part_list({ all = true }), count, typed .. ": u takes it back")
  end
end)
